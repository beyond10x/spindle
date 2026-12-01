//! `play --component` and `run --component`: one component of a specification in this process,
//! its bindings carried over TCP to the processes that run the others, as the process launcher
//! starts it. The set-up and the links are shared; `play` adds the rally match on top.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::net::{SocketAddr, TcpListener};
use std::ops::ControlFlow;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Map, Value, json};
use spindle_capability::Environment;
use spindle_host::{Cause, Clock, Host, HostError, LinkSettings, Report, SystemClock, rally};
use spindle_target::{
    ENV_INGRESS_FD, ENV_LISTEN, ENV_LISTEN_FD, ENV_PEER_PREFIX, ENV_SETTING_PREFIX, env_name,
};

use crate::scaled::Scaled;
use crate::{MATCH_STATE, OPEN_MATCH, REFUSED, SIGNALLED, signals, ticks};

/// How long between two attempts to reach a peer that does not listen yet.
const RETRY: Duration = Duration::from_millis(10);
/// How long the table, having won, waits for its peers to close their links.
const END_WITHIN: Duration = Duration::from_secs(5);
/// How often the loop looks for arrivals, ticks and signals.
const POLL: Duration = Duration::from_millis(1);

/// What `play --component` and `run --component` share: the component and how it links.
pub(crate) struct Linking<'a> {
    pub spec: &'a Path,
    pub environment: &'a Path,
    pub component: &'a str,
    pub listen: Option<SocketAddr>,
    /// How long the component waits, in all, for its peers to listen and to link to it.
    pub link_within: Duration,
    /// The directory the component keeps its `sqlite` state in across runs (`run --component
    /// --state`); `None` for a temporary one.
    pub state: Option<&'a Path>,
    /// How long a command waits for what it led to on the peers to settle ([`settle_within`]).
    pub settle_within: Duration,
    /// Whether and from what the component's external causes are answered.
    pub causes: Causes<'a>,
    /// The caller header its ingress trusts beside a proxy's secret, as a front sends both
    /// (`run --component --trusted-caller-header`, `story:front-ingress`, D2); `None` for an
    /// ingress that proves no caller.
    pub trusting: Option<Trusting>,
    /// What the component process observes (`run --component --observe`,
    /// `story:component-process-observe`); `None` where it answers no reserved route but the
    /// probes.
    pub observe: Option<Observing>,
}

/// `run --component --observe`: the surface the process serves records its requests and answers
/// the reserved routes for the component it runs (`story:component-process-observe`).
pub(crate) struct Observing {
    /// How many request records it keeps (`--observe-requests`).
    pub capacity: usize,
    /// How its metrics write the labels taken from the specification (`--observe-series`).
    pub series: spindle_ingress::SeriesMode,
    /// Where a component reached in process only answers them (`--observe-listen`, D2).
    pub listen: Option<SocketAddr>,
}

/// The one surface a component process serves, built before its host opens so the decider notes
/// each external answer on its recorder (`story:component-process-observe`, D6), and where its
/// listener is bound.
struct Surfaced {
    surface: spindle_ingress::Surface,
    on: Serving,
}

/// Where a component process's one surface listens.
enum Serving {
    /// Its ingress, at the setting `ingress` (`SPINDLE_SETTING_INGRESS`) or handed over.
    Ingress,
    /// `--observe-listen`: the reserved routes of a component reached in process only.
    Observe(SocketAddr),
}

/// What a component's ingress proves each request's caller by (`story:front-ingress`, D2): the
/// header a front sends the caller in, and the secret it presents beside it, in
/// [`spindle_ingress::Surface::SECRET_HEADER`], the one header a front sends it in.
#[derive(Clone)]
pub(crate) struct Trusting {
    pub header: String,
    pub secret: String,
}

/// What `run --component`'s ingress trusts, from `--trusted-caller-header` (`header`) and the file
/// of `--trusted-caller-secret` (`secret`); `None` where neither is given.
/// `--trusted-caller-secret-header` is refused with `--component` before this runs.
///
/// # Errors
/// One of the header and the secret without the other, and a secret file the served run would
/// refuse ([`crate::serve::proxy_secret`]).
pub(crate) fn trusting(header: Option<&str>, secret: Option<&Path>) -> Result<Option<Trusting>> {
    match (header, secret) {
        (Some(header), Some(path)) => Ok(Some(Trusting {
            header: header.to_owned(),
            secret: crate::serve::proxy_secret(path)?,
        })),
        (Some(header), None) => bail!(
            "--trusted-caller-header {header} needs --trusted-caller-secret <FILE>: the front is \
             trusted only by the secret it presents on every request"
        ),
        (None, Some(path)) => bail!(
            "--trusted-caller-secret {} is given without --trusted-caller-header, so it would be \
             ignored",
            path.display()
        ),
        (None, None) => Ok(None),
    }
}

/// What answers a component's external causes.
pub(crate) enum Causes<'a> {
    /// None: `play --component` refuses every external cause and a `[decisions]` table.
    Refused,
    /// What a served `run` answers them from (`story:run-component-answers-external-causes`):
    /// the `[http.<name>]` calls they are bound to, `--decisions` (`decisions`), the
    /// environment's `[decisions]` file and `--answer-default`.
    Answered {
        decisions: Option<&'a Path>,
        answer_default: bool,
    },
}

/// The arguments of `play --component`.
pub(crate) struct Playing<'a> {
    pub linking: Linking<'a>,
    pub target_score: i64,
    pub match_id: &'a str,
    pub speed: u32,
}

/// The exit status of a signal recorded in `signalled`, if one was.
fn signalled_status(signalled: &AtomicUsize) -> Option<u8> {
    match signalled.load(Ordering::SeqCst) {
        0 => None,
        signal => {
            Some(SIGNALLED.saturating_add(u8::try_from(signal).unwrap_or(u8::MAX - SIGNALLED)))
        }
    }
}

/// A component admitted on its own, before it listens: its host, what keeps its state, whether
/// that state outlives the run, where it listens and where each peer its events lead to listens.
struct Admitted {
    host: Host,
    state: Kept,
    /// Whether the store outlives the run, so it replays what its peers did not acknowledge
    /// before the last run ended ([`Host::replay_unsent`]).
    replays: bool,
    listen: SocketAddr,
    addresses: BTreeMap<String, SocketAddr>,
    /// The surface it serves, taken by [`link`] when it binds its listener; `None` where it
    /// serves none.
    surfaced: Option<Surfaced>,
}

/// What keeps a component's state while it runs, released when the run ends.
enum Kept {
    /// A temporary directory, removed: `sqlite` without `--state`, `memory`, and `postgres`,
    /// whose tables keep the state.
    Temporary { _directory: tempfile::TempDir },
    /// The `--state` directory, locked (`story:committed-events-survive-restart`, D1).
    Locked { _lock: crate::state_lock::StateLock },
}

/// The implementation admission binds `store.durable` of `component` to on `environment`;
/// `None` where it needs none, or where the component is not admitted, which the host reports.
fn durable(ir: &spindle_spec::EssIr, environment: &Environment, component: &str) -> Option<String> {
    let requirements = spindle_capability::derive(ir, Some(component))?;
    let spindle_capability::Admission::Admitted { bindings } =
        spindle_capability::admit(&requirements, environment)
    else {
        return None;
    };
    bindings
        .into_iter()
        .find(|binding| {
            binding.capability.as_str() == spindle_capability::Capability::STORE_DURABLE
        })
        .map(|binding| binding.implementation.as_str().to_owned())
}

/// Refuses, naming each, the external causes `component` requires: `play --component` answers
/// none, from a call or otherwise.
fn refuse_external_causes(ir: &spindle_spec::EssIr, component: &str, command: &str) -> Result<()> {
    let causes = spindle_capability::derive(ir, Some(component))
        .unwrap_or_default()
        .into_keys()
        .filter(|capability| {
            capability
                .as_str()
                .starts_with(spindle_capability::Capability::EXTERNAL_PREFIX)
        })
        .map(|capability| capability.to_string())
        .collect::<Vec<_>>();
    if !causes.is_empty() {
        bail!(
            "{component} has external causes {}; {command} answers no external cause, from a \
             call or otherwise: run the specification served by `run` instead",
            causes.join(", ")
        );
    }
    Ok(())
}

/// The decider of `component`'s external causes, built as a served run builds its own
/// ([`crate::answering`], [`crate::decisions::deciding`]) over the bindings the component is
/// admitted with on `environment`, read from `path`: a call another component's cause is bound
/// to is neither checked nor its secret read here. Each answer is noted on `recorder`, the
/// recorder of the surface the process observes on, where it observes one
/// (`story:component-process-observe`, D6). `None` where nothing answers a cause, and where the
/// component is not admitted, which [`Host::component`] then reports. A call under way is given
/// up once `signalled` is set, its command failing as undecided, so the run exits on the signal
/// within the launcher's grace.
///
/// # Errors
/// As [`crate::answering`] refuses.
#[allow(clippy::too_many_arguments)]
fn answered(
    ir: &spindle_spec::EssIr,
    environment: &Environment,
    path: &Path,
    component: &str,
    decisions: Option<&Path>,
    answer_default: bool,
    signalled: &Arc<AtomicUsize>,
    recorder: Option<&spindle_ingress::Recorder>,
) -> Result<Option<Box<dyn spindle_kernel::Decider + Send>>> {
    let Some(requirements) = spindle_capability::derive(ir, Some(component)) else {
        return Ok(None);
    };
    let spindle_capability::Admission::Admitted { bindings } =
        spindle_capability::admit(&requirements, environment)
    else {
        return Ok(None);
    };
    let crate::Answering {
        answers,
        calls,
        decides,
    } = crate::answering(ir, environment, path, &bindings, decisions, answer_default)?;
    let watched = Arc::clone(signalled);
    let calls = calls.giving_up_when(move || watched.load(Ordering::SeqCst) != 0);
    let run = answers.calling(calls);
    Ok(decides.then(|| crate::decisions::deciding(&run, None, recorder).boxed()))
}

/// Admits `linking.component` on its own on `clock`, as `command` (`play --component`,
/// `run --component`) names itself; `Break` with the exit status where admission refused it.
/// The host gives up waiting once `signalled` is set. Refused before anything listens: no address
/// to listen on, a `[seed]` table, a peer without its address, and where `linking.causes` is
/// [`Causes::Refused`] a `[decisions]` table and an external cause. Where it is
/// [`Causes::Answered`], the causes are answered as a served run answers them ([`answered`]); one
/// nothing answers is refused by the host, opened without a decider.
///
/// Where `keeping` holds (`run --component`), the component keeps its state: in `linking.state`
/// where `store.durable` is bound to `sqlite`, the directory locked, or in its PostgreSQL tables
/// where it is bound to `postgres`; `--state` on any other binding is refused. Otherwise, and
/// without `--state` on `sqlite`, it is kept in a temporary directory
/// (`story:committed-events-survive-restart`, D1).
fn admit(
    linking: &Linking<'_>,
    clock: Arc<dyn Clock>,
    command: &str,
    keeping: bool,
    signalled: &Arc<AtomicUsize>,
) -> Result<ControlFlow<ExitCode, Admitted>> {
    let component = linking.component;
    let listen = linking.listen.with_context(|| {
        format!("--component {component} needs the address to listen on: --listen or {ENV_LISTEN}")
    })?;
    let loaded = spindle_spec::load(linking.spec)?;
    let text = std::fs::read_to_string(linking.environment)
        .with_context(|| format!("reading {}", linking.environment.display()))?;
    let parsed = Environment::parse(&text)
        .with_context(|| format!("in {}", linking.environment.display()))?;
    crate::refuse_seed(&parsed, linking.environment, command)?;
    let surfaced = surfaced(&loaded.ir, linking)?;
    let recorder = surfaced
        .as_ref()
        .and_then(|surfaced| surfaced.surface.recorder());
    let decider = match linking.causes {
        Causes::Refused => {
            crate::refuse_decisions(&parsed, linking.environment, command)?;
            refuse_external_causes(&loaded.ir, component, command)?;
            None
        }
        Causes::Answered {
            decisions,
            answer_default,
        } => answered(
            &loaded.ir,
            &parsed,
            linking.environment,
            component,
            decisions,
            answer_default,
            signalled,
            recorder,
        )?,
    };
    let bound = durable(&loaded.ir, &parsed, component);
    let (state, directory, stores, replays) = match (bound.as_deref(), linking.state) {
        (Some("sqlite"), Some(directory)) => {
            spindle_kernel::private::create_dir_all(directory)
                .with_context(|| format!("creating the state directory {}", directory.display()))?;
            let lock = crate::state_lock::directory(directory)?;
            (
                Kept::Locked { _lock: lock },
                directory.to_owned(),
                spindle_host::Stores::new(),
                true,
            )
        }
        (Some(crate::database::POSTGRES), None) if keeping => {
            let stores = match crate::database::component_stores(&loaded.ir, component) {
                Ok(stores) => stores,
                Err(error) => {
                    return crate::database::misfit_refused(error).map(ControlFlow::Break);
                }
            };
            let scratch = tempfile::tempdir().context("creating an empty state directory")?;
            let directory = scratch.path().to_owned();
            (
                Kept::Temporary {
                    _directory: scratch,
                },
                directory,
                stores,
                true,
            )
        }
        (bound, Some(directory)) => bail!(
            "--state {} keeps a component's state in a file, and {} has {component}'s \
             store.durable {}: --state with --component needs it bound to sqlite",
            directory.display(),
            parsed.name,
            bound.map_or_else(
                || "bound to nothing".to_owned(),
                |bound| format!("bound to {bound}")
            )
        ),
        (_, None) => {
            let scratch = tempfile::tempdir().context("creating the state directory")?;
            let directory = scratch.path().to_owned();
            (
                Kept::Temporary {
                    _directory: scratch,
                },
                directory,
                spindle_host::Stores::new(),
                false,
            )
        }
    };
    let opened = Host::component_supplied(
        loaded.ir, &parsed, clock, &directory, component, decider, stores,
    );
    let mut host = match opened {
        Ok(host) => host,
        Err(HostError::Refused(refusal)) => {
            println!("{refusal}");
            return Ok(ControlFlow::Break(ExitCode::from(REFUSED)));
        }
        Err(misfit @ HostError::Misfit { .. }) => {
            println!("{misfit}");
            return Ok(ControlFlow::Break(ExitCode::from(REFUSED)));
        }
        Err(error) => return Err(error.into()),
    };
    for unrecorded in host.unrecorded() {
        eprintln!("b10x-spindle: {}", crate::database::unrecorded(unrecorded));
    }
    let watched = Arc::clone(signalled);
    host.stop_when(move || watched.load(Ordering::SeqCst) != 0);
    host.set_link_settings(LinkSettings {
        settle_within: linking.settle_within,
        ..LinkSettings::DEFAULT
    });
    let addresses = peer_addresses(&host, component)?;
    Ok(ControlFlow::Continue(Admitted {
        host,
        state,
        replays,
        listen,
        addresses,
        surfaced,
    }))
}

/// The one surface the process serves, built from the specification and the flags alone before
/// its host opens (`story:component-process-observe`, D6): where the setting `ingress`
/// (`SPINDLE_SETTING_INGRESS`) is given, its ingress's ([`ingress_surface`]); else, where
/// `--observe-listen` is, a surface of no component, which routes no operation (D2); else none.
/// With `--observe` it is made observing, with the flags' capacity and series mode, as a served
/// run makes its own.
///
/// # Errors
/// A surface the ingress cannot route, naming the component.
fn surfaced(ir: &spindle_spec::EssIr, linking: &Linking<'_>) -> Result<Option<Surfaced>> {
    let component = linking.component;
    let listen = linking.observe.as_ref().and_then(|observe| observe.listen);
    let (surface, on) = if ingress_given() {
        (
            ingress_surface(ir, component, linking.trusting.as_ref())?,
            Serving::Ingress,
        )
    } else if let Some(listen) = listen {
        (
            spindle_ingress::Surface::new(ir, &[], None)
                .map_err(|error| anyhow!("the observe listener of {component}: {error}"))?,
            Serving::Observe(listen),
        )
    } else {
        return Ok(None);
    };
    let surface = match &linking.observe {
        Some(observe) => surface.observing_series(observe.capacity, observe.series),
        None => surface,
    };
    Ok(Some(Surfaced { surface, on }))
}

/// The surface of `component`'s ingress: its routes served as `run` serves them, reaching the
/// component alone ([`spindle_ingress::Surface::reaching`]), so a view that reads another
/// component's entity is refused by its host (`story:cross-component-view-refused`). Where
/// `trusting` is given, each request proves its caller in its header beside its secret
/// ([`spindle_ingress::Surface::proving_callers`]), as a front sends them
/// (`story:front-ingress`, D2).
///
/// # Errors
/// A surface the ingress cannot route, naming the component.
fn ingress_surface(
    ir: &spindle_spec::EssIr,
    component: &str,
    trusting: Option<&Trusting>,
) -> Result<spindle_ingress::Surface> {
    let components = [component.to_owned()];
    let reached = BTreeSet::from([component.to_owned()]);
    let reaching = spindle_ingress::Surface::reaching(&reached);
    match trusting {
        None => reaching.fixing_callers(ir, &components, None, &[]),
        Some(trusting) => {
            reaching.proving_callers(ir, &components, None, &trusting.header, &trusting.secret)
        }
    }
    .map_err(|error| anyhow!("the ingress of {component}: {error}"))
}

/// Runs `body` on `admitted`, then stops its host and removes its state. Whatever ends the run
/// once SIGINT or SIGTERM arrived, the exit status is the signal's: a peer that went down with
/// the same signal is not this component's failure.
fn ending(
    mut admitted: Admitted,
    signalled: &AtomicUsize,
    body: impl FnOnce(&mut Admitted) -> Result<ExitCode>,
) -> Result<ExitCode> {
    let result = body(&mut admitted);
    admitted.host.stop();
    let status = match (result, signalled_status(signalled)) {
        (Ok(status), _) => Ok(status),
        (Err(_), Some(status)) => Ok(ExitCode::from(status)),
        (Err(error), None) => Err(error),
    };
    drop(admitted.state);
    status
}

/// Plays `playing.linking.component` alone; see the `play` command's help.
pub(crate) fn play(playing: &Playing<'_>) -> Result<ExitCode> {
    let signalled = signals()?;
    let clock = Scaled::new(playing.speed);
    let mut admitted = match admit(
        &playing.linking,
        Arc::new(clock),
        "play --component",
        false,
        &signalled,
    )? {
        ControlFlow::Continue(admitted) => admitted,
        ControlFlow::Break(status) => return Ok(status),
    };
    let component = playing.linking.component;
    let opener = admitted
        .host
        .ir()
        .components()
        .values()
        .find(|declared| {
            declared
                .accepts
                .iter()
                .any(|accepted| accepted.to_string() == OPEN_MATCH)
        })
        .map(|declared| declared.name.as_str().to_owned());
    let opens = opener.as_deref() == Some(component);
    if let Some(opener) = opener.as_deref().filter(|opener| *opener != component) {
        admitted.host.accept_end_from(opener);
    }
    ending(admitted, &signalled, |admitted| {
        played(admitted, playing, opens, &clock, &signalled)
    })
}

/// Runs `linking.component` alone until a link fails or a signal arrives; see the `run`
/// command's help. Where `ticking` holds, each periodic binding the component hosts starts once
/// every link is up, its host context read from the settings `host_context_<field>`, and fires on
/// the wall clock (`story:periodic-bindings-in-run`).
pub(crate) fn run(linking: &Linking<'_>, ticking: bool) -> Result<ExitCode> {
    let signalled = signals()?;
    let admitted = match admit(
        linking,
        Arc::new(SystemClock),
        "run --component",
        true,
        &signalled,
    )? {
        ControlFlow::Continue(admitted) => admitted,
        ControlFlow::Break(status) => return Ok(status),
    };
    let component = linking.component;
    let variable = ingress_variable();
    let networked = crate::serve::networked(admitted.host.ir())
        .iter()
        .any(|networked| networked == component);
    if let Some(trusting) = linking.trusting.as_ref().filter(|_| !networked) {
        bail!(
            "--trusted-caller-header {} is given, and {component} is not reached over the \
             network (ingress.network), so it has no ingress to read a caller on",
            trusting.header
        );
    }
    if networked && std::env::var_os(&variable).is_none() {
        bail!(
            "{component} is reached over the network (ingress.network) and has no ingress: \
             {variable} is not set; give the setting {} a loopback address, with {}, as deploy \
             does",
            spindle_control::INGRESS_SETTING,
            spindle_control::INGRESS_TOKEN_SETTING
        );
    }
    if let Some(observe) = &linking.observe {
        observed_where(component, networked, ingress_given(), observe.listen)?;
    }
    ending(admitted, &signalled, |admitted| {
        let linked = match link(admitted, component, linking.link_within, false, &signalled)? {
            ControlFlow::Continue(linked) => linked,
            ControlFlow::Break(status) => return Ok(status),
        };
        let host = &mut admitted.host;
        if ticking {
            for not_started in ticks::start_hosted(host, ticks::environment) {
                eprintln!("b10x-spindle: {}", not_started.line);
            }
        }
        let stdout = std::io::stdout();
        let mut out = stdout.lock();
        loop {
            if let Some(status) = signalled_status(&signalled) {
                return Ok(ExitCode::from(status));
            }
            step(host, &linked, &mut out)?;
            if let Some(report) = ticks::due(host, Instant::now())? {
                print(&mut out, &report)?;
            }
            std::thread::sleep(ticks::wait(host.next_deadline(), Instant::now(), POLL));
        }
    })
}

/// Whether the setting `ingress` (`SPINDLE_SETTING_INGRESS`) is given, so the component serves an
/// ingress, whatever its reach; [`surfaced`] and [`observed_where`] both read it here.
fn ingress_given() -> bool {
    std::env::var(ingress_variable()).is_ok()
}

/// Checks where `run --component --observe` answers the reserved routes of `component`, before
/// anything listens (`story:component-process-observe`, D2, D3), as [`surfaced`] chooses its one
/// surface: a component with no ingress (not `networked`, no setting `ingress`, `ingress`)
/// needs `--observe-listen` (`listen`); one with an ingress takes none, since its ingress answers
/// them, whether it is reached over the network or only given the setting; the address is a
/// loopback one; and the setting `ingress_token` guards it. Refused in that order, each naming the
/// flag or the variable.
///
/// # Errors
/// The first of those that fails.
fn observed_where(
    component: &str,
    networked: bool,
    ingress: bool,
    listen: Option<SocketAddr>,
) -> Result<()> {
    let Some(listen) = listen else {
        if !networked && !ingress {
            bail!(
                "--observe on {component}, which is not reached over the network \
                 (ingress.network) and so has no ingress to answer on, needs --observe-listen \
                 <ADDR>, a loopback address"
            );
        }
        return Ok(());
    };
    if networked {
        bail!(
            "--observe-listen {listen} is given, and {component} is reached over the network \
             (ingress.network): its ingress at {} answers the reserved routes",
            ingress_variable()
        );
    }
    if ingress {
        bail!(
            "--observe-listen {listen} is given, and {component} has an ingress at {}: its \
             ingress answers the reserved routes, and a process answers them in one place; give \
             --observe-listen or the setting {}, not both",
            ingress_variable(),
            spindle_control::INGRESS_SETTING
        );
    }
    if !listen.ip().is_loopback() {
        bail!("--observe-listen {listen}: the observe listener listens on a loopback address only");
    }
    if ingress_token().is_none() {
        bail!(
            "--observe-listen {listen} needs the setting {}, which guards it as it guards an \
             ingress: {} is not set",
            spindle_control::INGRESS_TOKEN_SETTING,
            token_variable()
        );
    }
    Ok(())
}

/// What a linked component serves on: its link listener, its ingress, and its telemetry sender,
/// which sends while it is held.
struct Linked {
    listener: TcpListener,
    ingress: Ingress,
    _telemetry: Option<spindle_telemetry::Sender>,
}

/// How long a component's ingress, closing, waits for its connections to take their answers, as
/// a served run's does.
const CLOSE_GRACE: Duration = Duration::from_secs(2);

/// A component's ingress, or its observe listener (`--observe-listen`), if it has one, closed
/// when dropped, whatever ends the run (the link bound, a link that closes, a signal, an error):
/// it stops taking work, so the readiness reads `503`, and each request it holds or that waits
/// in its backlog is answered `503` instead of being cut off with the process.
struct Ingress(Option<spindle_ingress::Listener>);

impl Ingress {
    fn get(&self) -> Option<&spindle_ingress::Listener> {
        self.0.as_ref()
    }
}

impl Drop for Ingress {
    fn drop(&mut self) {
        if let Some(listener) = self.0.take() {
            listener.stopping().store(true, Ordering::SeqCst);
            listener.close(CLOSE_GRACE);
        }
    }
}

/// Listens, prints `{"component", "listening", "peers"}` (and `"observing"`, the address the
/// `--observe-listen` listener bound, where it binds one), connects to every peer and waits for a
/// link from each component whose events lead here, all within `link_within`; `Break` with the
/// signal's exit status where one arrived. Where `serving` holds, the ingress is answered while
/// the links are awaited; otherwise a request waits for every link, and the ingress reads not
/// ready (`linking: true`) until then.
fn link(
    admitted: &mut Admitted,
    component: &str,
    link_within: Duration,
    serving: bool,
    signalled: &AtomicUsize,
) -> Result<ControlFlow<ExitCode, Linked>> {
    let host = &mut admitted.host;
    // Where the launcher says its collector reads `queues`, each frame carries what waits in the
    // component, read through a reader of the host; otherwise no reader holds the snapshot and
    // the host builds none (`story:deployed-queue-gauges` D1).
    let telemetry = match host.shared_counters(component) {
        Some(counters) => {
            match spindle_telemetry::SenderOptions::from_env().map_err(|error| anyhow!(error))? {
                Some(mut options) => {
                    if options.reads_queues {
                        options = options.with_queues(spindle_host::queue_source(host.reader()));
                    }
                    Some(
                        spindle_telemetry::Sender::start(counters, options)
                            .map_err(|error| anyhow!("starting the telemetry sender: {error}"))?,
                    )
                }
                None => None,
            }
        }
        None => None,
    };
    let listen = admitted.listen;
    let listener = match inherited_listener(ENV_LISTEN_FD, listen)? {
        Some(listener) => listener,
        None => TcpListener::bind(listen).with_context(|| format!("listening on {listen}"))?,
    };
    let observes = matches!(
        admitted.surfaced,
        Some(Surfaced {
            on: Serving::Observe(_),
            ..
        })
    );
    let ingress = Ingress(ingress(admitted.surfaced.take(), component, !serving)?);
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let mut line = json!({
        "component": component,
        "listening": listener.local_addr()?.to_string(),
        "peers": admitted.addresses.iter().map(|(peer, address)| (peer.clone(), json!(address.to_string()))).collect::<Map<_, _>>(),
    });
    // The address the observe listener bound, a port the system chose for `:0` among them
    // (`story:component-process-observe`, adversary round 1 F4).
    if let Some(observing) = ingress.get().filter(|_| observes) {
        line["observing"] = json!(observing.local_addr().to_string());
    }
    writeln!(out, "{line}")?;
    out.flush()?;

    // A bound too large for the clock sets none.
    let deadline = Instant::now().checked_add(link_within);
    let late = || deadline.is_some_and(|deadline| Instant::now() >= deadline);
    for (peer, address) in &admitted.addresses {
        loop {
            if let Some(status) = signalled_status(signalled) {
                return Ok(ControlFlow::Break(ExitCode::from(status)));
            }
            match host.connect(peer, *address) {
                Ok(()) => break,
                Err(error) if late() => {
                    return Err(error).with_context(|| {
                        format!("{peer} did not listen at {address} within {link_within:?}")
                    });
                }
                Err(_) => std::thread::sleep(RETRY),
            }
        }
    }
    loop {
        let unlinked = host.unlinked();
        if unlinked.is_empty() {
            break;
        }
        if let Some(status) = signalled_status(signalled) {
            return Ok(ControlFlow::Break(ExitCode::from(status)));
        }
        if late() {
            bail!(
                "{component} has no link from {} within {link_within:?}",
                unlinked.join(", ")
            );
        }
        host.accept(&listener)?;
        if serving {
            serve(ingress.get(), host);
        }
        refused(host);
        std::thread::sleep(POLL);
    }
    // What the peers did not acknowledge before the last run ended settles before the ingress
    // reads ready or a tick starts (`story:committed-events-survive-restart`).
    if admitted.replays {
        let report = host.replay_unsent()?;
        print(&mut out, &report)?;
    }
    if let Some(ingress) = ingress.get() {
        ingress.linked();
    }
    Ok(ControlFlow::Continue(Linked {
        listener,
        ingress,
        _telemetry: telemetry,
    }))
}

/// One turn of a linked component: takes the links that arrive, answers the requests waiting at
/// its ingress and delivers what its peers sent, printing what ran.
fn step(host: &mut Host, linked: &Linked, out: &mut impl Write) -> Result<()> {
    host.accept(&linked.listener)?;
    serve(linked.ingress.get(), host);
    refused(host);
    let report = host.deliver()?;
    print(out, &report)
}

/// Links `admitted` to its peers and plays until the match ends, a link fails or a signal arrives.
fn played(
    admitted: &mut Admitted,
    playing: &Playing<'_>,
    opens: bool,
    clock: &Scaled,
    signalled: &AtomicUsize,
) -> Result<ExitCode> {
    let linked = match link(
        admitted,
        playing.linking.component,
        playing.linking.link_within,
        true,
        signalled,
    )? {
        ControlFlow::Continue(linked) => linked,
        ControlFlow::Break(status) => return Ok(status),
    };
    let host = &mut admitted.host;
    let stdout = std::io::stdout();
    let mut out = stdout.lock();

    if opens {
        let report = host.submit(
            OPEN_MATCH,
            Map::from_iter([
                ("match_id".to_owned(), json!(playing.match_id)),
                ("target_score".to_owned(), json!(playing.target_score)),
            ]),
        )?;
        print(&mut out, &report)?;
        let context = Map::from_iter([("match_id".to_owned(), json!(playing.match_id))]);
        for binding in host.periodic() {
            ticks::start(host, &binding, context.clone())?;
        }
    }

    loop {
        if let Some(status) = signalled_status(signalled) {
            return Ok(ExitCode::from(status));
        }
        step(host, &linked, &mut out)?;
        if host.ended() {
            writeln!(out, "{}", json!({ "ended": "a peer ended the match" }))?;
            out.flush()?;
            return Ok(ExitCode::SUCCESS);
        }
        if let Some(report) = ticks::due(host, clock.now())? {
            print(&mut out, &report)?;
            if opens {
                let view = host
                    .view_uncounted(MATCH_STATE, &json!(playing.match_id))?
                    .with_context(|| format!("no match {}", playing.match_id))?;
                let won = rally::winner(&view).is_some();
                writeln!(out, "{}", json!({ "view": Value::Object(view) }))?;
                out.flush()?;
                if won {
                    host.end(END_WITHIN);
                    writeln!(out, "{}", json!({ "ended": "the match has a winner" }))?;
                    out.flush()?;
                    return Ok(ExitCode::SUCCESS);
                }
            }
        }
        std::thread::sleep(POLL);
    }
}

/// The setting a component reads its settle bound from (`story:test-step-headroom`).
const SETTLE_WITHIN_SETTING: &str = "settle_within";

/// How long a command of this component waits for what it led to on its peers to settle, read
/// from the setting `settle_within` (`SPINDLE_SETTING_SETTLE_WITHIN`) in whole seconds, at least
/// 1, as the setting `ingress` is read; without it [`spindle_host::SETTLE_WITHIN`], 10 s. A
/// command that waits longer fails, as a request answered `501` or a tick that ends the run.
///
/// # Errors
/// A value that is not a whole number of seconds, at least 1, naming the variable.
pub(crate) fn settle_within() -> Result<Duration> {
    let variable = format!("{ENV_SETTING_PREFIX}{}", env_name(SETTLE_WITHIN_SETTING));
    settle_within_of(&variable, std::env::var_os(&variable))
}

/// [`settle_within`] of the value `raw` of the variable `variable`, `None` where it is unset.
fn settle_within_of(variable: &str, raw: Option<std::ffi::OsString>) -> Result<Duration> {
    let Some(raw) = raw else {
        return Ok(spindle_host::SETTLE_WITHIN);
    };
    let raw = raw.to_string_lossy();
    match raw.parse::<u64>() {
        Ok(seconds) if seconds >= 1 => Ok(Duration::from_secs(seconds)),
        _ => bail!("{variable}={raw}: the settle bound is a whole number of seconds, at least 1"),
    }
}

/// `SPINDLE_SETTING_INGRESS`: the variable the setting `ingress` arrives in.
fn ingress_variable() -> String {
    format!(
        "{ENV_SETTING_PREFIX}{}",
        env_name(spindle_control::INGRESS_SETTING)
    )
}

/// `SPINDLE_SETTING_INGRESS_TOKEN`: the variable the setting `ingress_token` arrives in.
fn token_variable() -> String {
    format!(
        "{ENV_SETTING_PREFIX}{}",
        env_name(spindle_control::INGRESS_TOKEN_SETTING)
    )
}

/// The token of the setting `ingress_token`, where it is set and not empty.
fn ingress_token() -> Option<String> {
    std::env::var(token_variable())
        .ok()
        .filter(|token| !token.is_empty())
}

/// The listener of the one surface `surfaced` the process serves, every request refused unless it
/// carries the token in `ingress_token` and names the listener's address as its `Host`; `None`
/// where it serves none. Where `linking` holds, it reads not ready from its first request until
/// [`spindle_ingress::Listener::linked`].
///
/// The component's ingress, where the control process gave it an address as the setting
/// `ingress` (`SPINDLE_SETTING_INGRESS`), or handed it over: its routes served there as `run`
/// serves them ([`ingress_surface`]); before the listener is taken, one `not served` line is
/// printed on stderr for each view that reads an entity another component owns, which this host
/// refuses by name (`story:cross-component-view-refused`, D3). The observe listener of
/// `--observe-listen`, for a component reached in process only: bound at that address, it routes
/// no operation and answers the reserved routes of `--observe` alone
/// (`story:component-process-observe`, D2, D3).
fn ingress(
    surfaced: Option<Surfaced>,
    component: &str,
    linking: bool,
) -> Result<Option<spindle_ingress::Listener>> {
    let Some(Surfaced { surface, on }) = surfaced else {
        return Ok(None);
    };
    if let Serving::Observe(address) = on {
        let token = ingress_token().with_context(|| {
            format!(
                "--observe-listen {address} is given but {} is not",
                token_variable()
            )
        })?;
        let observing = || format!("serving the observe listener of {component} on {address}");
        let socket = TcpListener::bind(address).with_context(observing)?;
        return if linking {
            spindle_ingress::Listener::serve_guarded_linking(socket, surface, &token)
        } else {
            spindle_ingress::Listener::serve_guarded(socket, surface, &token)
        }
        .with_context(observing)
        .map(Some);
    }
    let variable = ingress_variable();
    let Ok(address) = std::env::var(&variable) else {
        return Ok(None);
    };
    let address: SocketAddr = address
        .parse()
        .with_context(|| format!("{variable}={address} is not an address"))?;
    if !address.ip().is_loopback() {
        bail!("{variable}={address}: the ingress listens on 127.0.0.1 only");
    }
    let token = ingress_token()
        .with_context(|| format!("{variable} is set but {} is not", token_variable()))?;
    for route in surface.unserved() {
        if matches!(route.operation, ess_http::Operation::View(_))
            && matches!(route.unserved(), Some(spindle_ingress::Unserved::Host(_)))
            && let Some(line) = route.not_served()
        {
            eprintln!("b10x-spindle: {line}");
        }
    }
    let serving = || format!("serving the ingress of {component} on {address}");
    let listener = match (inherited_listener(ENV_INGRESS_FD, address)?, linking) {
        (Some(socket), false) => spindle_ingress::Listener::serve_guarded(socket, surface, &token),
        (None, false) => spindle_ingress::Listener::bind_guarded(address.port(), surface, &token),
        (Some(socket), true) => {
            spindle_ingress::Listener::serve_guarded_linking(socket, surface, &token)
        }
        // As `bind_guarded` binds: `127.0.0.1` at the address's port.
        (None, true) => {
            let socket = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, address.port()))
                .with_context(serving)?;
            spindle_ingress::Listener::serve_guarded_linking(socket, surface, &token)
        }
    }
    .with_context(serving)?;
    Ok(Some(listener))
}

/// The listener the launcher handed this process on the descriptor named by `variable`, checked
/// to listen at `planned`; `None` where it handed none, and the caller binds `planned` itself.
fn inherited_listener(variable: &str, planned: SocketAddr) -> Result<Option<TcpListener>> {
    spindle_target::inherited_listener(variable, planned)
        .with_context(|| format!("taking the listener for {planned}"))
}

/// Answers every request waiting at `ingress` on `host`; a command a binding invoked on the way
/// that did not run is reported on stderr.
fn serve(ingress: Option<&spindle_ingress::Listener>, host: &mut Host) {
    let Some(ingress) = ingress else {
        return;
    };
    while let Some(exchange) = ingress.next(Duration::ZERO) {
        for failed in exchange.serve(host) {
            eprintln!(
                "b10x-spindle: {} did not run {}: {}",
                failed.component, failed.command, failed.error
            );
        }
    }
}

/// Reports every connection the host refused on stderr.
fn refused(host: &mut Host) {
    for refusal in host.refused() {
        eprintln!("b10x-spindle: refused {refusal}");
    }
}

/// The address of every peer `component`'s events lead to, read from `SPINDLE_PEER_<PEER>`;
/// refused, naming each peer and variable, when one is unset or not one address.
fn peer_addresses(host: &Host, component: &str) -> Result<BTreeMap<String, SocketAddr>> {
    let mut addresses = BTreeMap::new();
    let mut missing = Vec::new();
    for (peer, bindings) in host.peers() {
        let variable = format!("{ENV_PEER_PREFIX}{}", env_name(&peer));
        let bindings = bindings.into_iter().collect::<Vec<_>>().join(", ");
        match std::env::var(&variable) {
            Err(std::env::VarError::NotPresent) => {
                missing.push(format!(
                    "{peer} (bindings {bindings}): {variable} is not set"
                ));
            }
            Err(std::env::VarError::NotUnicode(_)) => {
                missing.push(format!(
                    "{peer} (bindings {bindings}): {variable} is not UTF-8"
                ));
            }
            Ok(value) => {
                let parsed = value
                    .split(',')
                    .map(|address| address.trim().parse::<SocketAddr>())
                    .collect::<Result<Vec<_>, _>>();
                match parsed.as_deref() {
                    Ok([address]) => {
                        addresses.insert(peer, *address);
                    }
                    Ok(_) => missing.push(format!(
                        "{peer} (bindings {bindings}): {variable}={value} names more than one \
                         address, and this build links one instance per component"
                    )),
                    Err(error) => missing.push(format!(
                        "{peer} (bindings {bindings}): {variable}={value} is not an address: {error}"
                    )),
                }
            }
        }
    }
    if !missing.is_empty() {
        bail!(
            "{component} sends to peers it has no address for:\n  {}",
            missing.join("\n  ")
        );
    }
    Ok(addresses)
}

/// One JSON line per command `report` ran; refusals and failures on stderr, as `play` reports
/// them.
fn print(out: &mut impl Write, report: &Report) -> Result<()> {
    for ran in &report.ran {
        let cause = match &ran.cause {
            Cause::Submitted => "submitted",
            Cause::Tick { .. } => "tick",
            Cause::Delivered { .. } => "delivered",
        };
        writeln!(
            out,
            "{}",
            json!({"ran": ran.command, "cause": cause, "outcome": ran.executed.outcome})
        )?;
    }
    out.flush()?;
    for failed in &report.failed {
        eprintln!(
            "b10x-spindle: {} did not run {}: {}",
            failed.component, failed.command, failed.error
        );
    }
    for refused in &report.refused {
        eprintln!(
            "b10x-spindle: {} refused {} ({}) with {} {}",
            refused.component,
            refused.command,
            refused.outcome,
            refused.error.name,
            Value::Object(refused.error.fields.clone())
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without the setting a component waits the production settle bound, 10 s; with it, the
    /// whole seconds it names (`story:test-step-headroom`).
    #[test]
    fn the_settle_bound_without_the_setting_is_ten_seconds() {
        let variable = "SPINDLE_SETTING_SETTLE_WITHIN";
        assert_eq!(
            settle_within_of(variable, None).expect("the default"),
            Duration::from_secs(10)
        );
        assert_eq!(
            settle_within_of(variable, Some("3".into())).expect("3 s"),
            Duration::from_secs(3)
        );
        for refused in ["0", "-1", "1.5", "ten"] {
            let error = settle_within_of(variable, Some(refused.into()))
                .expect_err("refused")
                .to_string();
            assert!(
                error.contains(variable) && error.contains("at least 1"),
                "{error}"
            );
        }
    }
}
