//! `run` where a component is reached over the network: every component in one host, the
//! components that require `ingress.network` served over HTTP on 127.0.0.1.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use ess_gen::http::Binding;
use spindle_capability::{Capability, Environment};
use spindle_host::{
    Cause, Clock, Escalated, Escalation, Failed, Host, HostError, ManualClock, RefusedCommand,
    Retries, SystemClock,
};
use spindle_ingress::console::{self, Worlds};
use spindle_ingress::{
    Answer, Caller, Console, Exchange, Listener, Recorder, SeedState, Surface, Unfixed,
};
use spindle_spec::EssIr;

use crate::decisions::{self, Run};
use crate::log;
use crate::seed::Seeding;
use crate::{REFUSED, SIGNAL_POLL, SIGNALLED, signals, stopping_on, ticks};

/// The components of `ir` that require `ingress.network` when each runs on its own.
pub(crate) fn networked(ir: &EssIr) -> Vec<String> {
    ir.components()
        .values()
        .map(|component| component.name.as_str().to_owned())
        .filter(|name| {
            spindle_capability::derive(ir, Some(name)).is_some_and(|requirements| {
                requirements
                    .keys()
                    .any(|capability| capability.as_str() == Capability::INGRESS_NETWORK)
            })
        })
        .collect()
}

/// The `ess-http/1` binding at `path`, read and compiled against `ir` by ESS as `ess specify http
/// validate` compiles it, and held to a path on every route; `Ok(None)` when ESS refused it, the
/// refusals printed on stderr.
pub(crate) fn binding(path: &Path, ir: &EssIr) -> Result<Option<Binding>> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let spec = if path
        .extension()
        .is_some_and(|extension| extension == "json")
    {
        ess_http::HttpSpec::from_json(&text)
            .with_context(|| format!("reading {} as HTTP binding JSON", path.display()))?
    } else {
        ess_http::HttpSpec::from_yaml(&text)
            .with_context(|| format!("reading {} as HTTP binding YAML", path.display()))?
    };
    let compiled = match ess_http::compile(&spec, ir, &ess_gen::http::derived(ir)) {
        Ok(compiled) => compiled,
        Err(diagnostics) => {
            log::error(format!("{} was refused:\n{diagnostics}", path.display()))
                .bare()
                .write();
            return Ok(None);
        }
    };
    match Binding::new(compiled) {
        Ok(binding) => Ok(Some(binding)),
        Err(open) => {
            log::error(format!("{} cannot be served:\n{open}", path.display()))
                .bare()
                .write();
            Ok(None)
        }
    }
}

/// Everything [`serve`] runs on.
pub(crate) struct Serving<'a> {
    /// The environment the host is admitted on.
    pub environment: &'a Environment,
    /// What `store.durable` is bound to, if anything requires it.
    pub durable: Option<&'a str>,
    /// `--state`: the directory of the state files.
    pub state: Option<&'a Path>,
    /// The components to serve.
    pub components: Vec<String>,
    /// The compiled `ess-http/1` binding, if one was given.
    pub binding: Option<Binding>,
    /// The port, `0` for one the system chooses.
    pub port: u16,
    /// `--address`: the IP address the listener binds, 127.0.0.1 by default; off loopback only
    /// with `caller_header`, every request without the proxy's secret refused before it is read
    /// ([`Listener::bind_reading_on`]), or with `tokens` over `tls`, every request without a
    /// valid token refused before it is read.
    pub address: std::net::IpAddr,
    /// What `ingress.network` is bound to; `http-loopback` adds the console routes where
    /// `console` holds.
    pub ingress: &'a str,
    /// `--console` (`SPINDLE_SETTING_CONSOLE`), decided with `address` where not given
    /// ([`spindle_cli::cli::console_served`]): without it no console route exists, and each
    /// answers `404` as an unrouted path does; a route at a console path is refused at start
    /// ([`Surface::with_console`]) either way.
    pub console: bool,
    /// `--drop-retries`: run each `on_failure: retry` binding as a `drop` binding.
    pub drop_retries: bool,
    /// With `--decisions` or `--answer-default`, or where every external cause is bound to an
    /// HTTP call: `answers` and their calls answer every request's external causes
    /// ([`decisions::deciding`]); otherwise the host answers none and refuses a specification
    /// that declares one.
    pub decides: bool,
    /// The run's own answers, beneath the decision table a reset's world carries, and the HTTP
    /// calls the environment binds causes to above both ([`Run::calling`]).
    pub answers: Run,
    /// `--fixed-actor` with `--fixed-caller`, in the order given: each served operation is sent
    /// or read as the first its grant names ([`Surface::fixing_callers`]), a test-backend switch,
    /// not authentication; with none, as no caller.
    pub callers: Vec<Caller>,
    /// `--observe`, with how many request records to keep: the surface records every request
    /// outside `/__spindle/` and answers `GET /__spindle/requests` ([`Surface::observing`]) and
    /// `GET /__spindle/metrics`, beside this thread as every read is, and
    /// `GET /__spindle/ui` with the panel this build embeds ([`PANEL`]).
    pub observe: Option<usize>,
    /// `--observe-series`: how `GET /__spindle/metrics` writes the labels whose values come from
    /// the specification ([`Surface::observing_series`]).
    pub observe_series: spindle_ingress::SeriesMode,
    /// `--observe-traces`: each request the surface records keeps its span tree, named by the
    /// record's `trace_id` and answered at `GET /__spindle/traces/{trace_id}`
    /// ([`Surface::tracing`]); only with `observe`.
    pub observe_traces: bool,
    /// `--trusted-caller-header`: each request proves its caller in this header, which a proxy in
    /// front of the listener sets ([`Surface::proving_callers`]); never with `callers`.
    pub caller_header: Option<&'a str>,
    /// `--trusted-caller-secret`, or `CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN` where it is not given:
    /// where the secret was read, and the secret ([`proxy_secret`], [`secret`]), that the proxy
    /// presents in its secret header; given exactly when `caller_header` is.
    pub proxy_secret: Option<(SecretSource<'a>, String)>,
    /// `--trusted-caller-secret-header` (`CLOUDSPEC_ESS_SECRET_HEADER`): the header the proxy
    /// presents its secret in ([`Surface::secret_header`]), [`Surface::SECRET_HEADER`] without
    /// it; only with `caller_header`.
    pub secret_header: Option<&'a str>,
    /// `--caller-token`: the mapping file, and the verifier of each request's bearer token its
    /// key set was fetched for ([`crate::token::Verifier::start`], [`Surface::verifying_tokens`]);
    /// never with `callers` or `caller_header`.
    pub tokens: Option<(&'a Path, Arc<crate::token::Verifier>)>,
    /// `--tls-cert` with `--tls-key`, and `--tls-client-ca`: the TLS every connection is served
    /// over, a client certificate required where it verifies clients
    /// ([`Listener::bind_reading_on_tls`]); plain HTTP without it.
    pub tls: Option<std::sync::Arc<rustls::ServerConfig>>,
    /// The seed file read and checked before listening ([`crate::seed::load`]): its entries are
    /// submitted once listening, one between each two exchanges ([`crate::seed::Seeding`]), and
    /// again, all before the answer, after each reset with no world ([`reset_seeded`]).
    pub seed: Option<crate::seed::Seed>,
    /// `--drain`: how long, once a signal arrives, the run goes on answering the requests already
    /// waiting for it.
    pub drain: Duration,
    /// `--max-connections`, `--max-head-bytes` and `--request-timeout`: the bounds the listener
    /// serves within ([`Surface::limited`], `story:listener-limits`).
    pub limits: spindle_ingress::Limits,
    /// `--clock`: the host runs on a manual clock starting at this instant, which it steps forward
    /// between commands on `POST /api/clock` and on a reset world's `clock`
    /// ([`Host::stepping`]); the system clock without it, which steps on neither.
    pub clock: Option<std::time::SystemTime>,
    /// `--mint-seed`: the host mints from this seed from its first command, and again after each
    /// reset whose world carries no mint ([`Host::seeded`]).
    pub mint_seed: Option<u64>,
    /// The environment's `[egress]`, checked and its calls resolved: each bound event is posted
    /// to its call beside the run's thread once the host is open ([`crate::egress`]).
    pub egress: Option<crate::egress::Plan>,
    /// The call `[observe] otlp_traces` names, resolved, where the run traces
    /// (`observe_traces`): each trace the surface records is exported to it over OTLP from a
    /// thread of its own once the host is open ([`crate::otlp`]).
    pub otlp: Option<crate::calls::Call>,
    /// Whether the run starts the periodic bindings it hosts ([`ticks::starts_bindings`]): each
    /// whose host context the settings `host_context_<field>` give in full starts once the host
    /// opens, and fires on the wall clock (`story:periodic-bindings-in-run`).
    pub ticking: bool,
}

/// The secret in the file `path` (`--trusted-caller-secret`), one trailing newline (`\n` or
/// `\r\n`) dropped. No message names the secret or any of the file's text.
///
/// # Errors
/// A file that cannot be read as UTF-8, is empty once the newline is dropped, or holds a byte
/// that is no visible ASCII character, which no header could carry.
pub(crate) fn proxy_secret(path: &Path) -> Result<String> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading --trusted-caller-secret {}", path.display()))?;
    secret(
        &text,
        &format!("--trusted-caller-secret {}", path.display()),
    )
}

/// The proxy's secret in `text`, one trailing newline (`\n` or `\r\n`) dropped, as `source` (the
/// flag and its file, or the variable) holds it. No message names the secret or any of `text`.
///
/// # Errors
/// A `text` that is empty once the newline is dropped, or holds a byte that is no visible ASCII
/// character, which no header could carry; the message names `source`.
pub(crate) fn secret(text: &str, source: &str) -> Result<String> {
    let secret = text
        .strip_suffix('\n')
        .map_or(text, |line| line.strip_suffix('\r').unwrap_or(line));
    if secret.is_empty() {
        bail!("{source} is empty: the proxy must present a secret");
    }
    if !secret.bytes().all(|byte| byte.is_ascii_graphic()) {
        bail!("{source} holds a byte that is no visible ASCII character, which no header carries");
    }
    Ok(secret.to_owned())
}

/// Where a run read the proxy's secret from.
#[derive(Debug, Clone, Copy)]
pub enum SecretSource<'a> {
    /// `--trusted-caller-secret <FILE>`.
    File(&'a Path),
    /// `CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN` ([`crate::cloudspec::TOKEN`]).
    Variable,
}

impl std::fmt::Display for SecretSource<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::File(path) => write!(formatter, "{} (--trusted-caller-secret)", path.display()),
            Self::Variable => formatter.write_str(crate::cloudspec::TOKEN),
        }
    }
}

// `PANEL`: the observe panel, `ui/dist-panel/panel.html`, where it was built before this crate
// (`build.rs`).
include!(concat!(env!("OUT_DIR"), "/panel.rs"));

/// The fixed callers `run` was given: the n-th `--fixed-caller` is the n-th `--fixed-actor`'s.
/// One actor may leave its caller out (the empty caller, which [`fixed`] then binds); with several
/// each needs its own, and no actor is given twice, since the second would never be sent as.
pub(crate) fn callers(
    actors: Vec<String>,
    attributes: Vec<serde_json::Map<String, serde_json::Value>>,
) -> Result<Vec<Caller>> {
    let paired = actors.len() == attributes.len() || (actors.len() == 1 && attributes.is_empty());
    if !paired {
        bail!(
            "{} --fixed-actor and {} --fixed-caller: give each --fixed-actor its own \
             --fixed-caller, in the same order (`{{}}` for an actor with no attribute)",
            actors.len(),
            attributes.len()
        );
    }
    let mut attributes = attributes.into_iter();
    let callers: Vec<Caller> = actors
        .into_iter()
        .map(|actor| Caller {
            actor,
            attributes: attributes.next().unwrap_or_default(),
        })
        .collect();
    if let Err(twice) = Caller::repeated(&callers) {
        bail!("--fixed-actor {} {twice}", twice.actor());
    }
    Ok(callers)
}

/// Refuses a fixed caller `ir` would refuse on the first command sent as it ([`Caller::fixed`]):
/// an actor it does not declare, or a caller that is not one of that actor's, by the kernel's own
/// binding ([`spindle_kernel::caller_binds`]).
pub(crate) fn fixed(ir: &EssIr, caller: &Caller) -> Result<()> {
    match caller.fixed(ir) {
        Ok(()) => Ok(()),
        Err(unbound @ Unfixed::Unbound { .. }) => Err(anyhow::Error::new(unbound)
            .context(format!("--fixed-caller for --fixed-actor {}", caller.actor))),
        Err(refused) => bail!("--fixed-actor {}: {refused}", caller.actor),
    }
}

/// What the startup line says a fixed caller carries: the names of its attributes, in order, never
/// their values (`story:private-local-state`), so a log of the run holds no identity it was fixed
/// with: `the caller attributes owner_id, tenant`, or `no caller attributes`.
fn carried(caller: &Caller) -> String {
    if caller.attributes.is_empty() {
        return "no caller attributes".to_owned();
    }
    let names: Vec<&str> = caller.attributes.keys().map(String::as_str).collect();
    format!("the caller attributes {}", names.join(", "))
}

/// Runs every component of `ir` in one host and serves `serving.components` on
/// `<serving.address>:<port>`, `127.0.0.1` by default, until SIGINT or SIGTERM, exiting 130 or
/// 143.
///
/// Prints one JSON line once listening, `{"listening": "<address>", "components": [...]}`, then
/// runs each command and reset on this thread in arrival order, and answers each read beside it
/// through the host's reader ([`spindle_ingress::Listener::bind_reading`]): a view,
/// `GET /api/model`, `GET /api/events` and every `GET /__spindle/` route, so none waits for a
/// command, a slow external call included. Beside the routes ESS publishes it serves the console
/// routes ([`spindle_ingress::Console`]) where `ingress.network` is bound to `http-loopback` and
/// [`Serving::console`] holds. State
/// bound to `sqlite` is kept in the directory `state`, one file per component, or without one in
/// a temporary directory, printed on stderr and removed when the run ends; state bound to
/// `memory` takes none, and state bound to `postgres` is kept in the database the `database_*`
/// settings name, each component in its own tables, opened before anything else is printed
/// ([`crate::database::stores`]).
///
/// Before listening it prints on stderr one line per operation it does not serve
/// ([`Surface::unserved`]), one per outcome of a served command it refuses where a request
/// selects it ([`spindle_ingress::Route::refused`]) and, with `drop_retries`, one per binding
/// whose retries it drops. A run that would serve no operation, one of them one the ingress
/// cannot route, is refused. Each
/// command a binding invoked that did not execute is printed on stderr as it is dropped, after
/// its last attempt where the binding retries it ([`spindle_host::RETRY_ATTEMPTS`]).
///
/// The `external:` causes of every request are answered where `serving.decides`: a cause the
/// environment binds to an HTTP call by one request to it ([`Run::calling`]), any other by
/// `serving.answers`; otherwise a specification that declares an external outcome is refused
/// before listening.
///
/// A `POST /api/reset` may carry a world ([`crate::world`]): rows written once every store is
/// empty, a decision table answering external causes before `serving.answers` do, and a seed
/// identities are minted from, each until the next reset.
///
/// With `serving.observe`, and only then, the decider is wrapped so that each external cause it
/// answers is noted on the surface's recorder with what answered it ([`decisions::deciding`]).
///
/// With `serving.callers`, each command is sent as the first of them its grant names, each bound
/// against the model and printed on stderr, in order, before listening: its actor and the names of
/// its attributes, never their values ([`carried`]); a caller the model refuses stops the run
/// first. With `serving.caller_header` instead, each request proves its own caller
/// in that header beside the proxy's secret, `serving.proxy_secret` ([`Surface::proving_callers`]);
/// the header's name and the secret's file, never a value, are printed on stderr before
/// listening, and a name that is no HTTP field name stops the run.
///
/// Where `serving.ticking` holds, each periodic binding starts once the host opens, its host
/// context read from the settings `host_context_<field>` ([`ticks::contexts`]), and one whose
/// context is not given in full is named on stderr and not started; the ticks due run on this
/// thread between two exchanges, and a refused one is named on stderr ([`ticked`]).
///
/// With `serving.seed`, its entries are submitted once listening, on this thread, one before each
/// wait for the next exchange, so a request never waits for the whole seed; while one is left the
/// wait does not block ([`Seeding`]). A reset drops the entries not yet sent; one with no world
/// then submits them again, all of them, before it answers, and one that gives a world does not
/// ([`reset_seeded`]). A signal stops a reset's seed between two entries, and the reset still
/// answers. Once a seed run ends having rejected an entry ([`Seeding::failed`]), the run exits 1
/// (`story:run-fails-on-rejected-line`). The seed's state is answered beside this thread, with or
/// without `--observe`: `GET /__spindle/seed` and `GET /__spindle/ready`, `200` only once the seed
/// run under way has ended, and from the first request on a run without a seed
/// ([`Surface::with_seed`], `story:seed-readiness`).
///
/// Once a signal arrives the run drains (`story:health-and-graceful-drain`): the listener's
/// stopping flag is set by the signal itself ([`Listener::stopping`]), so `GET /__spindle/ready`
/// answers `503` and every request that arrives from then on is answered `503` at once, while this
/// thread finishes the exchange it is answering; it then answers the exchanges already queued, in
/// arrival order, until none is left or `serving.drain` has passed since it finished (a bound past
/// what the clock can name sets no deadline). A reset it takes in the drain is answered `503`, the
/// stores left as they are. Once that is done, or a seed that rejected an entry ends, the loop
/// takes no further exchange: every answer handed back is written, each request still queued is
/// answered `503`, and only then does the run exit ([`Listener::close`],
/// `story:serve-loop-signal-exit-answers`). `GET /__spindle/live` answers `200` while this thread
/// answers an exchange it took or asks the listener for one within [`spindle_ingress::LIVENESS`].
pub(crate) fn serve(ir: EssIr, serving: Serving<'_>) -> Result<ExitCode> {
    for caller in &serving.callers {
        fixed(&ir, caller)?;
    }
    let signalled = signals()?;
    let environment = serving.environment;
    let scratch;
    let _lock;
    let directory = match (serving.durable, serving.state) {
        (Some("sqlite"), Some(directory)) => {
            spindle_kernel::private::create_dir_all(directory)
                .with_context(|| format!("creating the state directory {}", directory.display()))?;
            _lock = crate::state_lock::directory(directory)?;
            directory
        }
        (Some("sqlite"), None) => {
            scratch = tempfile::tempdir().context("creating a temporary state directory")?;
            log::info(format!(
                "state is kept in {}, removed when the run ends",
                scratch.path().display()
            ))
            .write();
            scratch.path()
        }
        (None | Some("memory" | "postgres"), Some(path)) => bail!(
            "nothing on {} keeps state in a file, so --state {} would be ignored",
            environment.name,
            path.display()
        ),
        (None | Some("memory" | "postgres"), None) => {
            scratch = tempfile::tempdir().context("creating an empty state directory")?;
            scratch.path()
        }
        (Some(other), _) => bail!("this build has no `{other}` store for store.durable"),
    };
    // On PostgreSQL with `database_lease` the run leads only under the lease of every component's
    // tables (`story:several-writers-one-postgres`): it opens the stores once it holds them all,
    // here where it took them at once, or later, standing by, where another process holds one.
    // Without `database_lease` it takes no lease and opens them as before (D9 C).
    let mut standby = None;
    let mut kept = None;
    let stores = match serving.durable {
        Some(crate::database::POSTGRES) => {
            let leases = crate::database::Leases::connect(&ir, environment)?;
            let held = match leases {
                Some(mut leases) => match leases.take()? {
                    None => {
                        kept = Some(leases.keep()?);
                        None
                    }
                    Some(held) => Some((leases, held)),
                },
                None => None,
            };
            if held.is_some() {
                standby = held;
                spindle_host::Stores::new()
            } else {
                match crate::database::stores(&ir, environment) {
                    Ok(stores) => stores,
                    Err(error) => return crate::database::misfit_refused(error),
                }
            }
        }
        _ => spindle_host::Stores::new(),
    };
    match serving.callers.as_slice() {
        [] => {}
        [caller] => log::warn(format!(
            "every command is sent as {} with {} (--fixed-actor, --fixed-caller): a test \
             backend, not authentication",
            caller.actor,
            carried(caller)
        ))
        .write(),
        callers => {
            for (position, caller) in callers.iter().enumerate() {
                log::warn(format!(
                    "fixed actor {} of {}: {} with {}; an operation is sent as the first fixed \
                     actor its grant names (--fixed-actor, --fixed-caller): a test backend, not \
                     authentication",
                    position + 1,
                    callers.len(),
                    caller.actor,
                    carried(caller)
                ))
                .write();
            }
        }
    }
    // Every component runs in the one host below, so a command reads each entity from its
    // owner's store (`story:cross-component-related-reads`).
    let reached: BTreeSet<String> = ir
        .components()
        .values()
        .map(|component| component.name.as_str().to_owned())
        .collect();
    let reaching = Surface::reaching(&reached);
    let surface = match (
        serving.caller_header,
        &serving.proxy_secret,
        &serving.tokens,
    ) {
        (None, _, Some((_, verifier))) => reaching.verifying_tokens(
            &ir,
            &serving.components,
            serving.binding.as_ref(),
            Arc::clone(verifier) as Arc<dyn spindle_ingress::CallerToken>,
        )?,
        (Some(header), Some((_, secret)), _) => {
            // A caller header refused here is named beside the secret header the run is given,
            // not the default one (D3).
            let proving = reaching
                .proving_callers(
                    &ir,
                    &serving.components,
                    serving.binding.as_ref(),
                    header,
                    secret,
                )
                .map_err(|refused| match (refused, serving.secret_header) {
                    (spindle_ingress::SurfaceError::Header { header, .. }, Some(name)) => {
                        spindle_ingress::SurfaceError::Header {
                            header,
                            secret_header: name.to_owned(),
                        }
                    }
                    (refused, _) => refused,
                })?;
            match serving.secret_header {
                Some(name) => proving.secret_header(name).map_err(|refused| {
                    anyhow::anyhow!(
                        "--trusted-caller-secret-header {name} and --trusted-caller-header \
                         {header}: {refused}"
                    )
                })?,
                None => proving,
            }
        }
        (Some(header), None, _) => {
            bail!("--trusted-caller-header {header} needs --trusted-caller-secret <FILE>")
        }
        (None, _, None) => reaching.fixing_callers(
            &ir,
            &serving.components,
            serving.binding.as_ref(),
            &serving.callers,
        )?,
    };
    // The shadow check runs with the console on or off: a route at a console path exits 1
    // before listening either way, so turning the console on later never changes which route a
    // path reaches.
    let consoled = surface.clone().with_console(serving.ingress)?;
    let surface = if serving.console { consoled } else { surface };
    if let (Some(header), Some((source, _))) = (serving.caller_header, &serving.proxy_secret) {
        log::info(format!(
            "each request's caller is read from its {header} header (--trusted-caller-header) \
             where it carries the proxy's secret, read from {source}, in its {} header; both are \
             trusted only because a proxy in front of this listener sets them: nothing may reach \
             the listener but that proxy, and the proxy must remove both headers from every \
             client request",
            surface.proxy_secret_header()
        ))
        .write();
    }
    if let Some((_, verifier)) = &serving.tokens {
        log::info(verifier.describe()).write();
    }
    let surface = match (serving.observe, PANEL) {
        (Some(capacity), Some(page)) => surface
            .observing_series(capacity, serving.observe_series)
            .with_panel(page),
        (Some(capacity), None) => surface.observing_series(capacity, serving.observe_series),
        (None, _) => surface,
    };
    let surface = if serving.observe_traces {
        surface.tracing(&ir)
    } else {
        surface
    };
    // Where the environment names a call for traces, each trace the surface records is handed to
    // a queue as long as the ring, which the exporter drains (`story:otlp-trace-export`, D5).
    let (surface, exports) = match (&serving.otlp, serving.observe) {
        (Some(_), Some(capacity)) => surface.exporting_traces(capacity),
        _ => (surface, None),
    };
    let system = ir.system().to_string();
    let surface = surface.limited(serving.limits);
    // The seed's state, published by `Seeding` on this thread and answered by the listener at
    // `GET /__spindle/seed` and `GET /__spindle/ready`, with or without `--observe`.
    let published = serving
        .seed
        .as_ref()
        .map(|seed| SeedState::new(u64::try_from(seed.len()).unwrap_or(u64::MAX)));
    let surface = match &published {
        Some(published) => surface.with_seed(published.clone()),
        None => surface,
    };
    for (line, operation) in reported(&surface) {
        let line = log::warn(line);
        match operation {
            Some(operation) => line.field(operation.kind(), operation.name()),
            None => line,
        }
        .write();
    }
    if surface
        .unserved()
        .iter()
        .any(|route| !route.reads_caller().is_empty())
    {
        log::info(
            "a command that reads caller attributes is served where the run fixes its caller \
             (--fixed-actor with --fixed-caller), a test backend, or where each request proves \
             its caller through a trusted proxy (--trusted-caller-header with \
             --trusted-caller-secret) or by a verified bearer token (--caller-token)",
        )
        .write();
    }
    if surface.serves_nothing() {
        bail!(Surface::serves_nothing_reason(&serving.components));
    }
    let retried = spindle_host::retried(&ir);
    let retries = if serving.drop_retries {
        Retries::Dropped
    } else {
        Retries::Retried
    };
    let answers = serving.answers;
    let recorder = surface.recorder().cloned();
    let decider = serving
        .decides
        .then(|| decisions::deciding(&answers, None, recorder.as_ref()).boxed());
    // With `--clock` the host steps its manual clock forward on `POST /api/clock` and on a reset
    // world's `clock`, between commands (`story:served-clock-steps`).
    let stepping = serving.clock.map(|at| Arc::new(ManualClock::at(at)));
    let clock: Arc<dyn Clock> = match &stepping {
        Some(manual) => Arc::clone(manual) as Arc<dyn Clock>,
        None => Arc::new(SystemClock),
    };
    // Standing by, the run listens before any host exists, and opens the stores once it holds
    // every lease (`story:several-writers-one-postgres`).
    let mut stores = stores;
    let mut surface = Some(surface);
    let mut standing = None;
    if let Some((leases, held)) = standby {
        let waiting = Listener::bind_standing_by_on(
            serving.address,
            serving.port,
            surface.take().context("the surface")?,
            serving.tls.clone(),
        )
        .context("binding the HTTP listener")?;
        stopping_on(&waiting.stopping())?;
        listening(&waiting, &serving.components)?;
        match stand_by(&waiting, leases, &held, &signalled)? {
            Ok(leading) => {
                kept = Some(leading);
                stores = match crate::database::stores(&ir, environment) {
                    Ok(stores) => stores,
                    Err(error) => {
                        waiting.close(CLOSE_GRACE);
                        return crate::database::misfit_refused(error);
                    }
                };
                standing = Some(waiting);
            }
            Err(code) => {
                waiting.close(CLOSE_GRACE);
                return Ok(code);
            }
        }
    }
    let opened = Host::with_stores(ir, environment, clock, directory, decider, retries, stores)
        .map(|host| match stepping {
            Some(manual) => host.stepping(manual),
            None => host,
        })
        .and_then(|host| match serving.mint_seed {
            Some(seed) => host.seeded(seed),
            None => Ok(host),
        });
    let mut host = match opened {
        Ok(host) => host,
        Err(HostError::Refused(refusal)) => {
            println!("{refusal}");
            return Ok(ExitCode::from(REFUSED));
        }
        Err(misfit @ HostError::Misfit { .. }) => {
            println!("{misfit}");
            return Ok(ExitCode::from(REFUSED));
        }
        Err(error) => return Err(error.into()),
    };
    for component in host.unrecorded() {
        log::info(crate::database::unrecorded(component)).write();
    }
    // The periodic bindings start once the host opens: a run standing by opens it only once it
    // leads, so only the leader ticks (`story:periodic-bindings-in-run`, D4).
    if serving.ticking {
        for not_started in ticks::start_hosted(&mut host, ticks::environment) {
            let mut line =
                log::warn(not_started.line).field("binding", not_started.binding.as_str());
            if let Some(missing) = &not_started.missing {
                let named = |each: fn(&ticks::Unset) -> &str| {
                    missing
                        .fields
                        .iter()
                        .map(each)
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                line = line
                    .field("field", named(|unset| unset.field.as_str()))
                    .field("variable", named(|unset| unset.variable.as_str()));
            }
            line.write();
        }
    }
    // Each bound event is posted beside this thread; the cursors are saved on it, between two
    // exchanges and once more as the run ends (`story:event-egress-webhook`).
    let mut egress = serving
        .egress
        .map(|plan| crate::egress::Egress::start(plan, directory))
        .transpose()?;
    // Each trace is exported beside this thread, which never waits on it.
    let exporter = match (serving.otlp, exports) {
        (Some(call), Some(exports)) => Some(crate::otlp::Exporter::start(call, exports, system)?),
        _ => None,
    };
    if serving.drop_retries {
        for binding in &retried {
            log::info(format!(
                "binding {binding} retries on failure; --drop-retries: a failed invocation is \
                 dropped, not retried"
            ))
            .field("binding", binding.to_string())
            .write();
        }
    }
    // Where a `--state` records the seed applied to it (`seed.json`), or a leading run on
    // PostgreSQL records it in the store under its lease whatever token it took
    // (`story:seed-under-a-lease`), a seed it does not record stops the run here, before it
    // serves a request.
    let record = match (&kept, serving.state) {
        (Some(kept), _) => crate::seed::Record::Store(kept.seed_row()),
        (None, Some(state)) => crate::seed::Record::State(state),
        (None, None) => crate::seed::Record::Nowhere,
    };
    let mut seeding = match (serving.seed, published) {
        (Some(seed), Some(published)) => Some(crate::seed::begin(
            seed,
            record,
            &mut host,
            recorder.clone(),
            published,
        )?),
        _ => None,
    };
    // Only a run that writes metrics reads the host's queue snapshot: without `--observe` the
    // listener's reader holds none, and the host builds none (`story:queue-families`).
    let reader = || {
        let reader = host.reader();
        if recorder.is_some() {
            reader
        } else {
            reader.without_queues()
        }
    };
    let listener = match (standing, surface) {
        (Some(standing), _) => {
            // The listener standing by leads: it reads through the host from now on.
            standing.lead(reader());
            standing
        }
        (None, surface) => {
            let surface = surface.context("the surface")?;
            let listener = match serving.tls {
                Some(tls) => Listener::bind_reading_on_tls(
                    serving.address,
                    serving.port,
                    surface,
                    reader(),
                    tls,
                ),
                None => Listener::bind_reading_on(serving.address, serving.port, surface, reader()),
            }
            .context("binding the HTTP listener")?;
            // The signal itself stops the listener taking work, while a command may hold this
            // thread.
            stopping_on(&listener.stopping())?;
            listening(&listener, &serving.components)?;
            listener
        }
    };
    let stopping = listener.stopping();
    let worlds = |ir: &EssIr, body: &serde_json::Value| {
        crate::world::read(ir, body, |table| {
            decisions::deciding(&answers, Some(table), recorder.as_ref()).boxed()
        })
        .map_err(|error| format!("{error:#}"))
    };
    // The exit status a signal asks for, once one arrived.
    let signal_exit = || {
        let signal = signalled.load(Ordering::SeqCst);
        (signal != 0).then(|| {
            let signal = u8::try_from(signal).unwrap_or(u8::MAX - SIGNALLED);
            ExitCode::from(SIGNALLED.saturating_add(signal))
        })
    };
    // Once a signal arrived: the exit status it asks for, and until when the exchanges already
    // queued are taken (`story:health-and-graceful-drain`). A bound past what the clock can name
    // sets no deadline: the drain then ends once no exchange is queued.
    let mut draining: Option<(ExitCode, Option<Instant>)> = None;
    // The signal is checked wherever the loop would otherwise take more work: before a seed
    // entry, and before the wait for an exchange. From then on the loop takes only the exchanges
    // already queued, none once the drain bound has passed, and sends no seed entry.
    let code = loop {
        if let Some(egress) = egress.as_mut() {
            egress.tend();
        }
        // A leader that lost a lease writes nothing more: every request still queued is answered
        // `503` below and the run exits 1, for its supervisor to start it again
        // (`story:several-writers-one-postgres`, D4).
        if let Some(lost) = kept.as_ref().and_then(crate::database::Kept::confirmed) {
            log::error(lost).write();
            break ExitCode::FAILURE;
        }
        match draining {
            Some((code, Some(until))) if Instant::now() >= until => break code,
            Some(_) => {}
            None => {
                if let Some(code) = signal_exit() {
                    stopping.store(true, Ordering::SeqCst);
                    draining = Some((code, Instant::now().checked_add(serving.drain)));
                    continue;
                }
            }
        }
        if draining.is_none()
            && let Some(seeding) = seeding.as_mut()
        {
            seeding.step(&mut host);
            if seeding.failed() {
                log::error(format!(
                    "seed {} rejected an entry, so the run exits 1",
                    seeding.path().display()
                ))
                .write();
                break ExitCode::FAILURE;
            }
            if signal_exit().is_some() {
                continue;
            }
        }
        // A tick due runs between two exchanges, never once the run drains (D5); the wait for
        // the next exchange ends at the next tick's deadline.
        if draining.is_none() {
            match ticks::due(&mut host, Instant::now()) {
                Ok(Some(report)) => ticked(&mut host, report),
                Ok(None) => {}
                Err(error) => {
                    log::error(format!("a periodic tick did not complete: {error}")).write()
                }
            }
        }
        let wait = if draining.is_some() || seeding.as_ref().is_some_and(Seeding::pending) {
            Duration::ZERO
        } else {
            ticks::wait(host.next_deadline(), Instant::now(), SIGNAL_POLL)
        };
        let Some(exchange) = listener.next(wait) else {
            match draining {
                Some((code, _)) => break code,
                None => continue,
            }
        };
        // The wait for the exchange may have outlasted the lease, as in a process paused: the
        // exchange runs only once the leases are known still held, and is answered `503` where
        // one was lost (D4).
        if let Some(lost) = kept.as_ref().and_then(crate::database::Kept::confirmed) {
            exchange.respond(Answer::refusal(503, LEASE_LOST));
            log::error(lost).write();
            break ExitCode::FAILURE;
        }
        if exchange.console() == Some(Console::Reset)
            && (draining.is_some() || stopping.load(Ordering::SeqCst))
        {
            // A reset is no command the drain finishes: it would empty the stores of a run that is
            // stopping, so it is refused as a request queued past the drain is, the stores left as
            // they are (`story:health-and-graceful-drain`).
            exchange.respond(Answer::refusal(503, "the run is stopping on a signal"));
            continue;
        }
        if exchange.console() == Some(Console::Reset)
            && let Some(egress) = egress.as_mut()
        {
            // The egress reads the stores the reset empties: it stops before, and starts again
            // on the emptied stores at the top of the next turn.
            egress.pause();
        }
        if exchange.console() == Some(Console::Reset)
            && let Some(seeding) = seeding.as_mut()
        {
            let stopped = || signalled.load(Ordering::SeqCst) != 0;
            reset_seeded(
                exchange,
                &mut host,
                &worlds,
                seeding,
                recorder.as_ref(),
                stopped,
            );
            continue;
        }
        if exchange.console() == Some(Console::Reset)
            && let Some(state) = serving.state
        {
            // A run without a seed on a `--state`: a reset that empties the state or loads a world
            // leaves no seed's entries done, so the marker goes (story:seed-once-on-durable-state).
            let answer = console::reset(&mut host, exchange.body(), Some(&worlds));
            if answer.status == 200 {
                if let Some(recorder) = recorder.as_ref() {
                    recorder.count_reset();
                }
                crate::seed::forget(state);
            }
            exchange.respond(answer);
            continue;
        }
        if exchange.console() == Some(Console::Reset)
            && let Some(held) = kept.as_ref()
        {
            // A leased run without a seed: a reset that empties the store or loads a world leaves
            // no seed's entries done, so the store's record goes (`story:seed-under-a-lease`,
            // D6 A). A reset the lease's fence refused answers `503`, as any write does (D4).
            // A record in the lease table of a component this specification no longer has is
            // removed first, under that table's lease, taken before any store is emptied and kept
            // until the reset has answered: where another process holds it, or the record cannot
            // be removed, the reset is refused and no store is emptied. The refusals of the world
            // body and its clock come before any record is touched. A reset that then changed no
            // store's rows, whatever it answers (a row of its world refused, the fence, a store
            // that refused its first removal or was busy before any row changed, answered `503`
            // and kept, `story:reset-on-a-busy-store-keeps-the-store`), puts the record back
            // before it answers; where that fails, the answer says the record is lost, naming its
            // table
            // (`story:seed-record-after-a-component-is-removed`, adversary rounds 1 to 4).
            if let Some(refusal) = crate::seed::refused_world(&host, exchange.body(), &worlds) {
                exchange.respond(refusal);
                continue;
            }
            let row = held.seed_row();
            let tables = match crate::seed::claimed(&row) {
                Ok(tables) => tables,
                Err(refusal) => {
                    exchange.respond(refusal);
                    continue;
                }
            };
            let mut answer = console::reset(&mut host, exchange.body(), Some(&worlds));
            let restore = answer.status != 200 && !host.reset_changed_rows();
            if answer.status == 200 {
                if let Some(recorder) = recorder.as_ref() {
                    recorder.count_reset();
                }
                crate::seed::forget_row(&row);
            } else if crate::database::Kept::fenced().is_some() {
                answer = Answer::refusal(503, LEASE_LOST);
            }
            let answer = crate::seed::unclaimed(&row, answer, restore, tables);
            exchange.respond(answer);
            continue;
        }
        // A write the lease's fence refused, as once the session holding the lease ended and
        // another process took it, answers `503`; so does a write that failed committing nothing
        // where the lease is then found lost, as one whose database session a process taking
        // over ended. The loop then exits 1 (D4).
        let failures = if let Some(held) = kept.as_ref() {
            exchange.serve_with_unless(&mut host, &worlds, |uncommitted| {
                crate::database::Kept::fenced()
                    .or_else(|| uncommitted.then(|| held.confirmed()).flatten())
                    .map(|_| Answer::refusal(503, LEASE_LOST))
            })
        } else {
            exchange.serve_with(&mut host, &worlds)
        };
        not_taken(&mut host, failures, "the request");
    };
    // The run ends in this order, within the bound `run --help` names after a signal
    // (`story:leader-exits-promptly-on-sigterm`):
    // 1. the listener writes every answer handed back and answers each request still queued
    //    `503`, readiness reading `503` meanwhile;
    // 2. the egress halts: each lane leaves after its post under way, at most the call's
    //    `timeout_ms`, or gives up its read of the feed at once; so does the trace exporter, the
    //    traces still queued not sent;
    // 3. the cursors the lanes handed back are saved in the components' stores;
    // 4. the host closes its stores;
    // 5. the leases are released, each release waiting at most 1 s, so a standby takes over only
    //    once nothing of this run writes, and posts nothing this run posted.
    stopping.store(true, Ordering::SeqCst);
    listener.close(CLOSE_GRACE);
    drop(egress);
    drop(exporter);
    drop(host);
    drop(kept);
    Ok(code)
}

/// Prints the line a served run prints once it listens:
/// `{"listening": "<address>", "components": [...]}`.
pub(crate) fn listening(listener: &Listener, components: &[String]) -> Result<()> {
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    writeln!(
        out,
        "{}",
        serde_json::json!({
            "listening": listener.local_addr().to_string(),
            "components": components,
        })
    )?;
    out.flush()?;
    Ok(())
}

/// Stands by on `listener` until this run holds every lease of `leases`
/// (`story:several-writers-one-postgres`): it asks for them every [`crate::database::Leases::poll`],
/// a third of the lease, answering each request handed to it meanwhile `503`, and prints one line
/// per component once it took them all. Answers the leases kept from then on, or the exit status a
/// signal asks for, which stops the standby.
///
/// # Errors
/// A lease that cannot be read or written, or the lease thread that cannot start.
fn stand_by(
    listener: &Listener,
    mut leases: crate::database::Leases,
    held: &str,
    signalled: &std::sync::atomic::AtomicUsize,
) -> Result<std::result::Result<crate::database::Kept, ExitCode>> {
    log::info(format!(
        "standing by: another process holds the lease of {held}, so this run serves nothing \
         until it takes the leases of {}",
        leases.components().join(", ")
    ))
    .field("component", held)
    .write();
    let mut asked = Instant::now();
    loop {
        let signal = signalled.load(Ordering::SeqCst);
        if signal != 0 {
            let signal = u8::try_from(signal).unwrap_or(u8::MAX - SIGNALLED);
            return Ok(Err(ExitCode::from(SIGNALLED.saturating_add(signal))));
        }
        let wait = leases
            .poll()
            .saturating_sub(asked.elapsed())
            .min(SIGNAL_POLL);
        if let Some(exchange) = listener.next(wait) {
            exchange.respond(Answer::refusal(
                503,
                "the run is on standby: another process holds the lease of its store",
            ));
            continue;
        }
        if asked.elapsed() < leases.poll() {
            continue;
        }
        asked = Instant::now();
        if leases.take()?.is_none() {
            for component in leases.components() {
                log::info(format!("took the lease of {component}"))
                    .field("component", component.as_str())
                    .write();
            }
            return Ok(Ok(leases.keep()?));
        }
    }
}

/// Each line of [`Surface::report`], as it is written, with the operation it names: the route of
/// each operation not served ([`Route::not_served`](spindle_ingress::Route::not_served)), in the
/// order of [`Surface::unserved`], then the route of each outcome refused
/// ([`Route::refused`](spindle_ingress::Route::refused)), route by route, the order `report`
/// writes them in. A line gets its operation only where it names it, in backticks, so a line
/// `report` adds or reorders is still written, without one.
fn reported(surface: &Surface) -> Vec<(String, Option<&ess_http::Operation>)> {
    let unserved = surface
        .unserved()
        .into_iter()
        .filter(|route| route.not_served().is_some())
        .map(|route| &route.operation);
    let refused = surface
        .routes()
        .iter()
        .flat_map(|route| route.refused().iter().map(move |_| &route.operation));
    let mut operations = unserved.chain(refused);
    surface
        .report()
        .into_iter()
        .map(|line| {
            let operation = operations
                .next()
                .filter(|operation| line.contains(&format!("`{}", operation.name())));
            (line, operation)
        })
        .collect()
}

/// What a served run says an escalation did: published its event, or, unmet, published nothing,
/// naming the binding, the event and what the command's input lacks.
/// The line a served run prints for `failed`, a command `binding` invoked that did not execute:
/// its escalation where its binding escalated it (`escalated`), else the dead letter its store
/// kept it as (story:dead-letters-kept-and-replayed), else dropped, naming why its store did not
/// keep it where it is one the store could not keep. One whose store could not say whether its
/// commit landed is printed as one that may have run, not sent again, and its dead letter marked
/// unknown (story:unknown-commit-in-seed-and-retries).
fn did_not_run(failed: &Failed, binding: &str, escalated: Option<&Escalated>) -> String {
    let attempts = if failed.attempts > 1 {
        format!(" after {} attempts", failed.attempts)
    } else {
        String::new()
    };
    let fate = match (escalated, failed.dead_letter) {
        (Some(escalated), _) => escalation(escalated),
        (None, Some(id)) => format!("kept as dead letter {id}"),
        (None, None) => "dropped".to_owned(),
    };
    let unkept = match (escalated, &failed.not_kept) {
        (None, Some(why)) => format!(", not kept as a dead letter: {why}"),
        _ => String::new(),
    };
    // Its store could not say whether the commit landed: it may have run, and was not sent again
    // (story:unknown-commit-in-seed-and-retries).
    if failed.unknown {
        let marked = if escalated.is_none() && failed.dead_letter.is_some() {
            ", marked unknown"
        } else {
            ""
        };
        return format!(
            "{} may have run {} ({binding}): its outcome is unknown, so it was not sent again; \
             {fate}{marked}{attempts}{unkept}: {}",
            failed.component, failed.command, failed.error
        );
    }
    format!(
        "{} did not run {} ({binding}), {fate}{attempts}{unkept}: {}",
        failed.component, failed.command, failed.error
    )
}

/// Writes what `report`, the ticks one turn of a served run ran, says went wrong: one line per
/// command a tick invoked that its model refused, naming the binding and the refusal, and then
/// what did not take effect as a request's turn writes it ([`not_taken`]), so a tick's
/// escalations and unkept refusals are written on its own turn, not left for the next request's. A
/// tick that ran writes nothing; its effect shows in the views and metrics
/// (`story:periodic-bindings-in-run`, D6).
fn ticked(host: &mut Host, report: spindle_host::Report) {
    for refused in &report.refused {
        let Cause::Tick { binding } = &refused.cause else {
            continue;
        };
        // One its store could not keep is written by `not_taken`, naming the binding and the
        // refusal too.
        if refused.not_kept.is_some() {
            continue;
        }
        log::warn(format!(
            "{} refused {} ({binding}) with {}: {}",
            refused.component, refused.command, refused.outcome, refused.error.name
        ))
        .field("component", refused.component.as_str())
        .field("command", refused.command.as_str())
        .field("binding", binding.as_str())
        .field("outcome", refused.outcome.as_str())
        .field("error", refused.error.name.as_str())
        .write();
    }
    not_taken(host, report.failed, "the tick");
}

/// Writes what one turn of a served run ran that did not take effect: each of `failures`, the
/// commands of a request or of the ticks due that did not run, with the escalation of its binding
/// where one escalated it; each refused command since the last turn whose dead letter its store
/// could not keep ([`Host::take_unkept`]); and each escalation left ([`Host::take_escalated`]).
/// `unbound` names what ran a command no binding invoked. A request's turn and a tick's write
/// alike, each emptying what the host holds for it.
fn not_taken(host: &mut Host, failures: Vec<Failed>, unbound: &str) {
    let mut escalations = host.take_escalated();
    for failed in failures {
        let bound = match &failed.cause {
            Cause::Delivered { binding } | Cause::Tick { binding } => Some(binding.as_str()),
            Cause::Submitted => None,
        };
        let binding = bound.unwrap_or(unbound);
        // The escalation of this attempt, where its binding escalated it rather than drop it.
        let escalated = escalations
            .iter()
            .position(|escalated| {
                escalated.outcome.is_none()
                    && Some(escalated.binding.as_str()) == bound
                    && escalated.component == failed.component
                    && escalated.command == failed.command
            })
            .map(|at| escalations.remove(at));
        let mut line = log::warn(did_not_run(&failed, binding, escalated.as_ref()))
            .field("component", failed.component.as_str())
            .field("command", failed.command.as_str());
        if let Some(binding) = bound {
            line = line.field("binding", binding);
        }
        if let Some(id) = failed.dead_letter {
            line = line.field("dead_letter", id);
        }
        if let Some(why) = &failed.not_kept {
            line = line.field("not_kept", why.as_str());
        }
        if failed.unknown {
            line = line.field("committed", "unknown");
        }
        line.field("attempts", failed.attempts)
            .field("error", failed.error.as_str())
            .write();
    }
    // A refused command its store kept as a dead letter prints nothing, as before; one its
    // store could not keep prints why (story:dead-letters-kept-and-replayed).
    for refused in host.take_unkept() {
        let bound = match &refused.cause {
            Cause::Delivered { binding } | Cause::Tick { binding } => Some(binding.as_str()),
            Cause::Submitted => None,
        };
        let mut line = log::warn(refused_not_kept(&refused, bound.unwrap_or(unbound)))
            .field("component", refused.component.as_str())
            .field("command", refused.command.as_str());
        if let Some(binding) = bound {
            line = line.field("binding", binding);
        }
        if let Some(why) = &refused.not_kept {
            line = line.field("not_kept", why.as_str());
        }
        line.field("outcome", refused.outcome.as_str())
            .field("attempts", refused.attempts)
            .field("error", refused.error.name.as_str())
            .write();
    }
    for escalated in escalations {
        let refusal = escalated.outcome.as_deref().unwrap_or("a failure");
        log::warn(format!(
            "{} refused {} ({}) with {refusal}, {}",
            escalated.component,
            escalated.command,
            escalated.binding,
            escalation(&escalated)
        ))
        .field("component", escalated.component.as_str())
        .field("command", escalated.command.as_str())
        .field("binding", escalated.binding.as_str())
        .write();
    }
}

/// The line a served run prints for `refused`, a command `binding` invoked that its model refused
/// and whose dead letter its store could not keep: dropped, naming the store's reason.
fn refused_not_kept(refused: &RefusedCommand, binding: &str) -> String {
    let attempts = if refused.attempts > 1 {
        format!(" after {} attempts", refused.attempts)
    } else {
        String::new()
    };
    let why = refused.not_kept.as_deref().unwrap_or("no reason given");
    format!(
        "{} refused {} ({binding}) with {}, dropped{attempts}, not kept as a dead letter: {why}: {}",
        refused.component, refused.command, refused.outcome, refused.error.name
    )
}

fn escalation(escalated: &Escalated) -> String {
    match &escalated.escalation {
        Escalation::Published(_) => format!("escalated into {}", escalated.event),
        Escalation::Unmet(why) => format!(
            "escalation into {} unmet, nothing published: {why}",
            escalated.event
        ),
    }
}

/// How long the run waits, once it stops, for the answers it handed back to be written.
pub(crate) const CLOSE_GRACE: Duration = Duration::from_secs(2);

/// The refusal of a request taken by a leader that lost a lease of its store (D4).
const LEASE_LOST: &str = "the run lost the lease of its store to another process and exits";

/// Answers `exchange`, a `POST /api/reset` on a run with a seed: every store emptied and the world
/// its body carries loaded, as [`console::reset`] answers it, and the reset counted on `recorder`
/// where it succeeded. A reset that succeeded drops the entries of the seed run under way not yet
/// sent ([`Seeding::cut`]), so a world is loaded alone, and on a `--state` records every entry done
/// ([`Seeding::loaded`]), so a restart sends none. Where the body gives no world
/// ([`console::carries_world`]), `seeding` is then submitted again from its first entry to its
/// end ([`Seeding::restart`], [`Seeding::finish`]) before the answer is sent, so the reset answers
/// with the seed's effects in place (`story:reset-reapplies-seed`).
///
/// Where `stopped` answers `true` between two entries, a signal arrived: nothing more is
/// submitted, the reset is answered all the same, with the entries done in place and the marker
/// counting them, and the serve loop then exits as the signal asks
/// (`story:serve-loop-signal-exit-answers`).
fn reset_seeded(
    exchange: Exchange,
    host: &mut Host,
    worlds: Worlds<'_>,
    seeding: &mut Seeding,
    recorder: Option<&Recorder>,
    stopped: impl Fn() -> bool,
) {
    let plain = !console::carries_world(exchange.body());
    if plain {
        // No request reads the run ready while the reset empties its stores and seeds them again
        // (`story:seed-readiness`).
        seeding.resetting();
    }
    let answer = console::reset(host, exchange.body(), Some(worlds));
    if answer.status != 200 && plain {
        seeding.unreset();
    }
    if answer.status == 200 {
        if let Some(recorder) = recorder {
            recorder.count_reset();
        }
        if console::carries_world(exchange.body()) {
            seeding.loaded();
        } else {
            seeding.cut();
            seeding.restart();
            seeding.finish(host, stopped);
        }
    }
    exchange.respond(answer);
}

#[cfg(test)]
mod tests {
    use spindle_host::{Cause, Failed, RefusedCommand};
    use spindle_kernel::DeclaredError;

    use super::{did_not_run, refused_not_kept};

    fn failed(dead_letter: Option<u64>, not_kept: Option<&str>) -> Failed {
        Failed {
            component: "shipping".to_owned(),
            command: "depot.shipping.Ship".to_owned(),
            cause: Cause::Delivered {
                binding: "ship-on-order".to_owned(),
            },
            caused_by: Some("depot.orders.PlaceOrder".to_owned()),
            error: "the cause is undecided".to_owned(),
            kind: Some("undecided"),
            attempts: 5,
            dead_letter,
            not_kept: not_kept.map(str::to_owned),
            unknown: false,
        }
    }

    /// A dead letter its store could not keep is printed dropped, with the store's reason
    /// (story:dead-letters-kept-and-replayed).
    #[test]
    fn a_dead_letter_its_store_could_not_keep_is_printed_dropped_with_why() {
        assert_eq!(
            did_not_run(
                &failed(None, Some("store: the disk is full")),
                "ship-on-order",
                None
            ),
            "shipping did not run depot.shipping.Ship (ship-on-order), dropped after 5 attempts, \
             not kept as a dead letter: store: the disk is full: the cause is undecided"
        );
        assert_eq!(
            did_not_run(&failed(Some(3), None), "ship-on-order", None),
            "shipping did not run depot.shipping.Ship (ship-on-order), kept as dead letter 3 \
             after 5 attempts: the cause is undecided"
        );
        assert_eq!(
            did_not_run(&failed(None, None), "ship-on-order", None),
            "shipping did not run depot.shipping.Ship (ship-on-order), dropped after 5 attempts: \
             the cause is undecided"
        );
    }

    /// A command whose store could not say whether its commit landed is printed as one that may
    /// have run, kept marked unknown and not sent again, never as one that did not run
    /// (story:unknown-commit-in-seed-and-retries).
    #[test]
    fn the_line_of_a_command_whose_outcome_is_unknown_says_it_may_have_run() {
        let unknown = Failed {
            error: "store: commit outcome unknown".to_owned(),
            kind: Some("store"),
            attempts: 1,
            unknown: true,
            ..failed(Some(3), None)
        };
        let line = did_not_run(&unknown, "ship-on-order", None);
        assert_eq!(
            line,
            "shipping may have run depot.shipping.Ship (ship-on-order): its outcome is unknown, so \
             it was not sent again; kept as dead letter 3, marked unknown: store: commit outcome \
             unknown"
        );
        assert!(!line.contains("did not run"), "{line}");
    }

    /// A refused command whose dead letter its store could not keep is printed dropped, with the
    /// store's reason (story:dead-letters-kept-and-replayed).
    #[test]
    fn a_refused_command_its_store_could_not_keep_is_printed_dropped_with_why() {
        let refused = RefusedCommand {
            component: "shipping".to_owned(),
            command: "depot.shipping.Ship".to_owned(),
            cause: Cause::Delivered {
                binding: "ship-on-order".to_owned(),
            },
            caused_by: Some("depot.orders.PlaceOrder".to_owned()),
            outcome: "busy".to_owned(),
            error: DeclaredError {
                name: "depot.shipping.Busy".to_owned(),
                fields: serde_json::Map::new(),
                unknown_instance: false,
            },
            attempts: 5,
            dead_letter: None,
            not_kept: Some("store: the disk is full".to_owned()),
        };
        assert_eq!(
            refused_not_kept(&refused, "ship-on-order"),
            "shipping refused depot.shipping.Ship (ship-on-order) with busy, dropped after 5 \
             attempts, not kept as a dead letter: store: the disk is full: depot.shipping.Busy"
        );
    }
}
