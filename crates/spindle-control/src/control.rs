//! Launch, collect and serve: the control process of one deployment.

use std::collections::BTreeMap;
use std::net::{SocketAddr, TcpListener};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use ess_compiler::EssIr;
use spindle_capability::{Capability, Environment};
use spindle_target::{
    Artifact, EnvironmentAdmission, LaunchPlan, Launcher, Peer, Placement, ProcessLauncher,
    Running, Target, TargetKind, TargetState, place,
};
use spindle_telemetry::Frame;

use crate::answer::{self, DeployedInstance, Deployment, InstanceState};
use crate::collect::{Counts, Limits, collect};
use crate::history::{Clock, SystemClock, WINDOW};
use crate::hub::Hub;
use crate::placement::{InstanceEntry, PlacementDocument};
use crate::server::{Served, Server, ViewPaths};

/// The setting the control process gives an instance of a component reached over the network:
/// the address its ingress listens on (`SPINDLE_SETTING_INGRESS` for a process).
pub const INGRESS_SETTING: &str = "ingress";

/// The setting beside [`INGRESS_SETTING`]: the token every request to that ingress carries, one per
/// deployment (`SPINDLE_SETTING_INGRESS_TOKEN` for a process). The ingress also refuses a `Host`
/// other than `127.0.0.1:<port>` or `localhost:<port>`, as the control process does.
pub const INGRESS_TOKEN_SETTING: &str = "ingress_token";

/// How often the supervisor looks for frames, exits and the stop flag.
const POLL: Duration = Duration::from_millis(10);

/// What a component's instances run, by component.
pub type Artifacts = Box<dyn Fn(&str) -> Artifact + Send>;

/// How the control process runs.
pub struct Options {
    /// The port to serve on, on `127.0.0.1`; `0` lets the system choose.
    pub port: u16,
    /// Where consoles and, when its path is short enough, the telemetry socket go.
    pub work: PathBuf,
    /// How long samples are kept.
    pub window: Duration,
    /// The clock samples are stamped with.
    pub clock: Arc<dyn Clock>,
}

impl Options {
    /// Port `0`, the last [`WINDOW`] of samples on the system clock, and `work` as the work
    /// directory.
    pub fn new(work: &Path) -> Self {
        Self {
            port: 0,
            work: work.to_path_buf(),
            window: WINDOW,
            clock: Arc::new(SystemClock),
        }
    }

    /// The same options serving on `port`.
    pub fn with_port(mut self, port: u16) -> Self {
        self.port = port;
        self
    }
}

/// Why the control process did not start.
#[derive(Debug, thiserror::Error)]
pub enum ControlError {
    /// The placement names a component the specification does not declare.
    #[error(
        "instance {instance} runs component {component}, which the specification does not declare"
    )]
    UnknownComponent {
        /// The instance.
        instance: String,
        /// The component it names.
        component: String,
    },
    /// The placement sets the setting the control process gives itself.
    #[error("instance {instance} sets {setting:?}, which the control process sets")]
    ReservedSetting {
        /// The instance.
        instance: String,
        /// The setting.
        setting: &'static str,
    },
    /// The placement needs more open descriptors than the control process may hold, even with its
    /// soft limit raised to its hard limit: refused before any listener is bound.
    #[error(
        "a placement of {instances} instances needs {needed} open descriptors, more than the \
         limit of {limit} (RLIMIT_NOFILE)"
    )]
    Descriptors {
        /// The instances in the placement.
        instances: usize,
        /// The descriptors the control process needs to hold every planned listener at once.
        needed: u64,
        /// The limit on open descriptors.
        limit: u64,
    },
    /// The operating system refused.
    #[error("{what}: {source}")]
    Io {
        /// What was being done.
        what: String,
        /// The underlying error.
        source: std::io::Error,
    },
    /// A launcher could not be set up.
    #[error("{0}")]
    Launcher(String),
}

fn io(what: impl Into<String>) -> impl FnOnce(std::io::Error) -> ControlError {
    let what = what.into();
    move |source| ControlError::Io { what, source }
}

/// An instance the control process did not run, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotRun {
    /// The instance.
    pub instance: String,
    /// Why, in words.
    pub why: String,
}

/// One running control process: its instances supervised on a thread of its own, the API served
/// on another. Dropping it stops every instance and the server.
pub struct Control {
    server: Option<Server>,
    token: String,
    ingress_token: String,
    ingress: BTreeMap<String, SocketAddr>,
    links: BTreeMap<String, SocketAddr>,
    not_run: Vec<NotRun>,
    stop: Arc<AtomicBool>,
    supervisor: Option<JoinHandle<()>>,
    collector: Option<JoinHandle<()>>,
    collected: Arc<Counts>,
    socket: PathBuf,
    _socket_dir: Option<tempfile::TempDir>,
}

impl std::fmt::Debug for Control {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Control")
            .field("address", &self.local_addr())
            .field("socket", &self.socket)
            .finish_non_exhaustive()
    }
}

/// A random token: 128 bits from the system's random source, as hex.
fn token() -> Result<String, ControlError> {
    use std::io::Read as _;
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut random| random.read_exact(&mut bytes))
        .map_err(io("reading /dev/urandom"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// A listener on a loopback port the system chooses, and its address: the control process holds
/// it until the instance it is planned for takes it, so no other process can take the address in
/// between.
fn held_address() -> Result<(TcpListener, SocketAddr), ControlError> {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| {
            let address = listener.local_addr()?;
            Ok((listener, address))
        })
        .map_err(io("binding a loopback port"))
}

/// Descriptors kept beside the planned listeners for the rest of the start: the telemetry socket,
/// the server, the runtime, and the pipes, consoles and `/dev/null` of a launch.
const DESCRIPTOR_RESERVE: u64 = 64;

/// Raises this process's soft limit on open descriptors to its hard limit, then refuses a
/// placement of `instances` whose `listeners`, all held at once from the plan until each
/// instance's launch, do not fit under the limit beside the descriptors already open and
/// [`DESCRIPTOR_RESERVE`]. Nothing is bound yet when it refuses.
fn make_room_for(listeners: u64, instances: usize) -> Result<(), ControlError> {
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
    let limit = getrlimit(Resource::Nofile);
    if limit.current != limit.maximum {
        // Best effort: Apple systems refuse an unlimited soft limit, and the check below then
        // reads the soft limit left in place.
        let _ = setrlimit(
            Resource::Nofile,
            Rlimit {
                current: limit.maximum,
                maximum: limit.maximum,
            },
        );
    }
    let Some(limit) = getrlimit(Resource::Nofile).current else {
        return Ok(());
    };
    let needed = open_descriptors()
        .saturating_add(listeners)
        .saturating_add(DESCRIPTOR_RESERVE);
    if needed > limit {
        return Err(ControlError::Descriptors {
            instances,
            needed,
            limit,
        });
    }
    Ok(())
}

/// How many descriptors this process holds open.
fn open_descriptors() -> u64 {
    let listed = if cfg!(target_os = "linux") {
        "/proc/self/fd"
    } else {
        "/dev/fd"
    };
    std::fs::read_dir(listed).map_or(0, |entries| {
        u64::try_from(entries.count()).unwrap_or(u64::MAX)
    })
}

/// Where each view of `component` is served by its ingress: a `GET` route with no path variable.
fn view_paths(ir: &EssIr, component: &str) -> BTreeMap<String, String> {
    let Ok(surface) = spindle_ingress::Surface::new(ir, &[component.to_owned()], None) else {
        return BTreeMap::new();
    };
    surface
        .routes()
        .iter()
        .filter(|route| {
            route.operation.kind() == "view"
                && route.method.as_str().eq_ignore_ascii_case("get")
                && route.variables().is_empty()
                && route.unserved().is_none()
        })
        .map(|route| (route.operation.name().to_owned(), route.path.clone()))
        .collect()
}

/// Whether instances of `component` are reached over the network.
fn reached_over_the_network(ir: &EssIr, component: &str) -> bool {
    spindle_capability::derive(ir, Some(component))
        .is_some_and(|requirements| requirements.contains_key(&Capability::new("ingress.network")))
}

/// The plan of one instance, everything a launcher needs but the artifact and the placed request.
struct Planned {
    entry: InstanceEntry,
    target: Target,
    admission: EnvironmentAdmission,
    listen: SocketAddr,
    ingress: Option<SocketAddr>,
    /// The listeners bound at `listen` and `ingress`, until the instance's launcher takes them or
    /// the instance is not run.
    held: Option<Held>,
}

/// The listeners the control process holds for one instance.
struct Held {
    listen: TcpListener,
    ingress: Option<TcpListener>,
}

/// Every instance of a placement planned: what the supervisor launches, what the API lists and
/// the views each component reached over the network serves.
struct Plan {
    planned: Vec<Planned>,
    instances: Vec<DeployedInstance>,
    views: ViewPaths,
}

/// Plans every instance of `placement`, in order: its target, its admission, the address it
/// listens on for its peers' links and, for a component reached over the network, its ingress,
/// each bound here and held ([`Held`]).
fn plan(
    ir: &EssIr,
    environment: &Environment,
    placement: &PlacementDocument,
    components: &[crate::answer::Component],
) -> Result<Plan, ControlError> {
    let mut listeners = 0u64;
    let mut reached = BTreeMap::new();
    for entry in &placement.instances {
        if !components.iter().any(|known| known.name == entry.component) {
            return Err(ControlError::UnknownComponent {
                instance: entry.id.clone(),
                component: entry.component.clone(),
            });
        }
        for setting in [INGRESS_SETTING, INGRESS_TOKEN_SETTING] {
            if entry.settings.contains_key(setting) {
                return Err(ControlError::ReservedSetting {
                    instance: entry.id.clone(),
                    setting,
                });
            }
        }
        let network = *reached
            .entry(entry.component.as_str())
            .or_insert_with(|| reached_over_the_network(ir, &entry.component));
        listeners += 1 + u64::from(network);
    }
    make_room_for(listeners, placement.instances.len())?;

    let mut planned = Vec::new();
    let mut instances = Vec::new();
    let mut views: ViewPaths = BTreeMap::new();
    for entry in &placement.instances {
        let declared = placement
            .target(&entry.target)
            .expect("the placement document checks every instance's target");
        let target = Target {
            id: declared.id.clone(),
            kind: declared.kind,
            environment: declared.environment.clone(),
            ceiling: declared.ceiling,
            state: TargetState::Available,
        };
        let requirements =
            spindle_capability::derive(ir, Some(&entry.component)).unwrap_or_default();
        let ingress = if reached[entry.component.as_str()] {
            views
                .entry(entry.component.clone())
                .or_insert_with(|| view_paths(ir, &entry.component));
            Some(held_address()?)
        } else {
            None
        };
        let (listen, listen_address) = held_address()?;
        instances.push(DeployedInstance {
            instance_id: entry.id.clone(),
            component: entry.component.clone(),
            target_kind: target.kind,
            target: target.id.clone(),
            state: InstanceState::Planned,
            requested: entry.request,
            started_at: None,
        });
        planned.push(Planned {
            entry: entry.clone(),
            admission: EnvironmentAdmission::decide(&requirements, environment),
            target,
            listen: listen_address,
            ingress: ingress.as_ref().map(|(_, address)| *address),
            held: Some(Held {
                listen,
                ingress: ingress.map(|(listener, _)| listener),
            }),
        });
    }
    Ok(Plan {
        planned,
        instances,
        views,
    })
}

impl Control {
    /// Places every instance of `placement` on its target, launches each one placed through its
    /// target's launcher, and serves the observe API and the UI on `127.0.0.1`.
    ///
    /// Each component is admitted against `environment`; a target provides it when its
    /// `environment` is the document's `name`. An instance that placement refuses, or whose
    /// launcher refuses or fails, is not run: it is listed by [`Control::not_run`] and its state
    /// is `Refused` or `Exited`. This build launches on `Process` targets; an instance on another
    /// kind is not run.
    ///
    /// Every planned listener is held from the plan until its instance's launch, so before
    /// planning this raises the process's soft limit on open descriptors to its hard limit, and
    /// refuses ([`ControlError::Descriptors`]) a placement that still does not fit, before any
    /// listener is bound.
    pub fn start(
        ir: EssIr,
        environment: Environment,
        placement: PlacementDocument,
        artifacts: Artifacts,
        options: Options,
    ) -> Result<Self, ControlError> {
        let ingress_token = token()?;
        let token = token()?;
        let (system, components, bindings) = answer::system(&ir);
        let mut catalogues = BTreeMap::new();
        for component in &components {
            if let Some(catalogue) = spindle_telemetry::catalogue(&ir, &component.name) {
                catalogues.insert(component.name.clone(), catalogue);
            }
        }
        let reportable = spindle_ingress::reportable_queues(&ir);

        let Plan {
            mut planned,
            instances,
            views,
        } = plan(&ir, &environment, &placement, &components)?;
        let ingress = planned
            .iter()
            .filter_map(|plan| Some((plan.entry.id.clone(), plan.ingress?)))
            .collect::<BTreeMap<_, _>>();
        let links = planned
            .iter()
            .map(|plan| (plan.entry.id.clone(), plan.listen))
            .collect::<BTreeMap<_, _>>();

        let hub = Arc::new(Hub::new(
            Deployment {
                system,
                components,
                bindings,
                instances,
            },
            catalogues,
            reportable,
            options.window,
            Arc::clone(&options.clock),
        ));

        std::fs::create_dir_all(&options.work)
            .map_err(io(format!("creating {}", options.work.display())))?;
        let (socket, socket_dir) = socket_path(&options.work)?;
        let listener = UnixListener::bind(&socket)
            .map_err(io(format!("listening on {}", socket.display())))?;
        listener
            .set_nonblocking(true)
            .map_err(io("setting the telemetry socket non-blocking"))?;
        let stop = Arc::new(AtomicBool::new(false));
        let limits = Limits::for_instances(planned.len());
        let (frames, received) = mpsc::sync_channel(limits.queue);
        let collected = Arc::new(Counts::default());
        let collector = {
            let stop = Arc::clone(&stop);
            let collected = Arc::clone(&collected);
            std::thread::Builder::new()
                .name("spindle-control-collect".to_owned())
                .spawn(move || collect(&listener, &frames, limits, &collected, &stop))
                .map_err(io("starting the collector"))?
        };

        let (bound, address) = Server::bind(options.port)
            .map_err(io(format!("binding 127.0.0.1:{}", options.port)))?;
        let server = Server::start(
            bound,
            Served {
                hub: Arc::clone(&hub),
                token: token.clone(),
                ingress_token: ingress_token.clone(),
                port: address.port(),
                ingress: ingress.clone(),
                views,
            },
        )
        .map_err(io("starting the server"))?;

        let consoles = options.work.join("consoles");
        let (launched, ready) = mpsc::channel();
        let supervisor = {
            let stop = Arc::clone(&stop);
            let hub = Arc::clone(&hub);
            let socket = socket.clone();
            let clock = Arc::clone(&options.clock);
            let ingress_token = ingress_token.clone();
            std::thread::Builder::new()
                .name("spindle-control-supervise".to_owned())
                .spawn(move || {
                    let mut supervised = Supervisor {
                        hub,
                        clock,
                        ingress_token,
                        running: Vec::new(),
                    };
                    let not_run = supervised.launch(&mut planned, &artifacts, &consoles, &socket);
                    let _ = launched.send(not_run);
                    supervised.supervise(&received, &stop);
                })
                .map_err(io("starting the supervisor"))?
        };
        let not_run = ready.recv().unwrap_or_default();

        Ok(Self {
            server: Some(server),
            token,
            ingress_token,
            ingress,
            links,
            not_run,
            stop,
            supervisor: Some(supervisor),
            collector: Some(collector),
            collected,
            socket,
            _socket_dir: socket_dir,
        })
    }

    /// Where the API and the UI are served: `127.0.0.1:<port>`.
    pub fn local_addr(&self) -> SocketAddr {
        self.server
            .as_ref()
            .map(Server::local_addr)
            .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 0)))
    }

    /// The token every request carries.
    pub fn token(&self) -> &str {
        &self.token
    }

    /// The token every request to an instance's ingress carries ([`INGRESS_TOKEN_SETTING`]).
    pub fn ingress_token(&self) -> &str {
        &self.ingress_token
    }

    /// The UI's address with the token: `http://127.0.0.1:<port>/?t=<token>`.
    pub fn url(&self) -> String {
        format!("http://{}/?t={}", self.local_addr(), self.token)
    }

    /// Where the ingress of `instance` listens, for an instance of a component reached over the
    /// network.
    pub fn ingress(&self, instance: &str) -> Option<SocketAddr> {
        self.ingress.get(instance).copied()
    }

    /// Where `instance` listens for its peers' links (`SPINDLE_LISTEN` for a process), for every
    /// planned instance, run or not.
    pub fn link_address(&self, instance: &str) -> Option<SocketAddr> {
        self.links.get(instance).copied()
    }

    /// Every instance that was not run, and why.
    pub fn not_run(&self) -> &[NotRun] {
        &self.not_run
    }

    /// Telemetry frames dropped because the supervisor had not yet taken the frames read before
    /// them: the queue between the collector's readers and the supervisor is bounded.
    pub fn dropped_frames(&self) -> u64 {
        self.collected.dropped()
    }

    /// Stops every instance, then the server.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(supervisor) = self.supervisor.take() {
            let _ = supervisor.join();
        }
        if let Some(collector) = self.collector.take() {
            let _ = collector.join();
        }
        self.server.take();
        let _ = std::fs::remove_file(&self.socket);
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// The name of the socket file, and of the directory made for it where `work` is too deep.
const SOCKET: &str = "telemetry.sock";
const SOCKET_DIR_PREFIX: &str = "spindle-control-";
/// The length of the directory name `tempfile` makes: the prefix and six random characters.
const SOCKET_DIR_NAME: usize = SOCKET_DIR_PREFIX.len() + 6;

/// The telemetry socket: in `work` when its path fits `sun_path`; otherwise in a new directory,
/// kept as long as the control process runs, under the first of `$XDG_RUNTIME_DIR`,
/// `/run/user/<uid>` and the temporary directory that exists and is short enough.
fn socket_path(work: &Path) -> Result<(PathBuf, Option<tempfile::TempDir>), ControlError> {
    let fits = |path: &Path| path.as_os_str().len() <= spindle_telemetry::MAX_UNIX_PATH;
    let inside = work.join(SOCKET);
    if fits(&inside) {
        return Ok((inside, None));
    }
    let mut bases = Vec::new();
    if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR").filter(|dir| !dir.is_empty()) {
        bases.push(PathBuf::from(runtime));
    }
    if let Ok(own) = std::fs::metadata("/proc/self") {
        use std::os::unix::fs::MetadataExt as _;
        bases.push(PathBuf::from(format!("/run/user/{}", own.uid())));
    }
    bases.push(std::env::temp_dir());
    let room = SOCKET_DIR_NAME + 1 + SOCKET.len();
    let base = bases
        .iter()
        .find(|base| {
            base.is_dir() && base.as_os_str().len() + 1 + room <= spindle_telemetry::MAX_UNIX_PATH
        })
        .ok_or_else(|| {
            ControlError::Launcher(format!(
                "no directory for the telemetry socket: {} and each of {} leave a path longer \
                 than {} bytes",
                work.display(),
                bases
                    .iter()
                    .map(|base| base.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                spindle_telemetry::MAX_UNIX_PATH
            ))
        })?;
    let dir = tempfile::Builder::new()
        .prefix(SOCKET_DIR_PREFIX)
        .tempdir_in(base)
        .map_err(io(format!(
            "creating a directory for the telemetry socket in {}",
            base.display()
        )))?;
    Ok((dir.path().join(SOCKET), Some(dir)))
}

/// The thread that owns the launchers and the running instances.
struct Supervisor {
    hub: Arc<Hub>,
    clock: Arc<dyn Clock>,
    ingress_token: String,
    running: Vec<(String, Box<dyn Running>)>,
}

impl Supervisor {
    fn now(&self) -> String {
        spindle_telemetry::timestamp(self.clock.now())
    }

    /// Places and launches every planned instance, in order; returns those not run.
    fn launch(
        &mut self,
        planned: &mut [Planned],
        artifacts: &Artifacts,
        consoles: &Path,
        socket: &Path,
    ) -> Vec<NotRun> {
        let mut not_run = Vec::new();
        let mut process = match ProcessLauncher::new(consoles).with_telemetry(socket) {
            Ok(launcher) => Ok(launcher),
            Err(error) => Err(error.to_string()),
        };
        for index in 0..planned.len() {
            let held = planned[index].held.take();
            let plan = &planned[index];
            let id = plan.entry.id.as_str();
            let request = match place(&plan.target, &plan.entry.request, &plan.admission) {
                Placement::Placed { request } => {
                    self.hub.state(id, InstanceState::Placed, None);
                    request
                }
                Placement::Refused { reasons } => {
                    self.hub.state(id, InstanceState::Refused, None);
                    not_run.push(NotRun {
                        instance: id.to_owned(),
                        why: reasons
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join("; "),
                    });
                    continue;
                }
            };
            let mut settings = plan
                .entry
                .settings
                .iter()
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect::<Vec<_>>();
            if let Some(ingress) = plan.ingress {
                settings.push((INGRESS_SETTING.to_owned(), ingress.to_string()));
                settings.push((INGRESS_TOKEN_SETTING.to_owned(), self.ingress_token.clone()));
            }
            let launch_plan = LaunchPlan {
                instance_id: id.to_owned(),
                component: plan.entry.component.clone(),
                settings,
                artifact: artifacts(&plan.entry.component),
                request,
                listen: plan.listen,
                peers: planned
                    .iter()
                    .filter(|other| other.entry.component != plan.entry.component)
                    .map(|other| Peer {
                        component: other.entry.component.clone(),
                        address: other.listen,
                    })
                    .collect(),
            };
            let started = self.now();
            // The held listeners go to a process launcher with the instance; on every other path
            // they are closed with `held`, so a peer given their addresses is refused at once.
            let launched = match plan.target.kind {
                TargetKind::Process => match process.as_mut() {
                    Ok(launcher) => {
                        if let Some(held) = held {
                            launcher.hand(id, held.listen, held.ingress);
                        }
                        launcher
                            .launch(&launch_plan)
                            .map_err(|error| error.to_string())
                    }
                    Err(why) => Err(why.clone()),
                },
                other => Err(format!("this build launches no {other} target")),
            };
            match launched {
                Ok(running) => {
                    self.hub.state(id, InstanceState::Running, Some(started));
                    self.running.push((id.to_owned(), running));
                }
                Err(why) => {
                    self.hub.state(id, InstanceState::Exited, None);
                    not_run.push(NotRun {
                        instance: id.to_owned(),
                        why,
                    });
                }
            }
        }
        not_run
    }

    /// Takes frames and exits until `stop`, then stops every instance still running.
    fn supervise(&mut self, frames: &mpsc::Receiver<(Option<u32>, Frame)>, stop: &AtomicBool) {
        while !stop.load(Ordering::SeqCst) {
            match frames.recv_timeout(POLL) {
                Ok((peer, frame)) => self.frame(peer, frame),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => std::thread::sleep(POLL),
            }
            self.reap();
        }
        for (id, mut running) in self.running.drain(..) {
            let _ = running.stop();
            self.hub.state(&id, InstanceState::Exited, None);
        }
    }

    /// Publishes `frame` as a sample of its instance, with what the instance costs the host where
    /// its launcher samples it. A frame for an instance that is not running is dropped, and so is
    /// one for an instance in a process group of its own sent over a connection whose peer,
    /// `peer`, is not in that group. A frame published is the instance's last, whose counts
    /// `GET /__spindle/metrics` writes; one dropped changes no count.
    fn frame(&self, peer: Option<u32>, frame: Frame) {
        let Some((_, running)) = self.running.iter().find(|(id, _)| *id == frame.instance_id)
        else {
            return;
        };
        if let Some(group) = running.process_group() {
            let from = peer
                .and_then(|pid| rustix::process::Pid::from_raw(i32::try_from(pid).ok()?))
                .and_then(|pid| rustix::process::getpgid(Some(pid)).ok())
                .map(|from| from.as_raw_nonzero().get().unsigned_abs());
            if from != Some(group) {
                return;
            }
        }
        let mut sample = frame;
        if let Some(host) = running.resources() {
            sample.resources.cpu_seconds = host.cpu_seconds;
            sample.resources.memory_bytes = host.memory_bytes;
            sample.resources.cpu_share = host.cpu_share;
            sample.resources.memory_share = host.memory_share;
        }
        self.hub.frame(sample);
    }

    /// Moves every instance that has ended to `Exited`.
    fn reap(&mut self) {
        let mut index = 0;
        while index < self.running.len() {
            let ended = matches!(self.running[index].1.wait(Duration::ZERO), Ok(Some(_)));
            if ended {
                let (id, mut running) = self.running.remove(index);
                let _ = running.stop();
                self.hub.state(&id, InstanceState::Exited, None);
            } else {
                index += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::ErrorKind;

    use super::*;

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
    }

    /// The fixture system `notes` (`pad` reached over the network, `shelf` by a binding) and the
    /// environment `loopback`, as the control tests deploy them.
    fn notes() -> (EssIr, Environment) {
        let loaded = spindle_spec::load(&fixtures().join("notes")).expect("the fixture compiles");
        let text =
            std::fs::read_to_string(fixtures().join("loopback.toml")).expect("the environment");
        let environment = Environment::parse(&text).expect("the environment parses");
        (loaded.ir, environment)
    }

    /// A placement of the `pad` instances `instances`, each `(id, target)`, onto the targets
    /// `host` (`Process`, `loopback`), `elsewhere` (`Process`, an environment the document does
    /// not provide) and `vm` (`QemuMicrovm`, `loopback`).
    fn placement(instances: &[(&str, &str)]) -> PlacementDocument {
        let mut text = r#"format = "spindle-placement/1"

[[targets]]
id = "host"
kind = "Process"
environment = "loopback"

[[targets]]
id = "elsewhere"
kind = "Process"
environment = "elsewhere"

[[targets]]
id = "vm"
kind = "QemuMicrovm"
environment = "loopback"
"#
        .to_owned();
        for (id, target) in instances {
            text.push_str(&format!(
                "\n[[instances]]\nid = \"{id}\"\ncomponent = \"pad\"\ntarget = \"{target}\"\n"
            ));
        }
        PlacementDocument::parse(&text).expect("the placement parses")
    }

    /// story:control-binds-instance-listeners D1: between planning and the launch, no other
    /// process can take an address planned for an instance.
    #[test]
    fn a_planned_address_stays_bound_until_its_instance_takes_it() {
        let (ir, environment) = notes();
        let (_, components, _) = answer::system(&ir);
        let plan = plan(
            &ir,
            &environment,
            &placement(&[("pad-0", "host")]),
            &components,
        )
        .expect("the placement is planned");
        let pad = &plan.planned[0];
        let ingress = pad.ingress.expect("pad is reached over the network");
        for (what, address) in [("listen", pad.listen), ("ingress", ingress)] {
            match TcpListener::bind(address) {
                Ok(_) => panic!("pad-0's planned {what} address {address} was free to bind"),
                Err(error) => assert_eq!(
                    error.kind(),
                    ErrorKind::AddrInUse,
                    "binding pad-0's planned {what} address {address}: {error}"
                ),
            }
        }
    }

    /// story:control-binds-instance-listeners D4: an instance that is not run holds none of its
    /// planned addresses once `start` returns, so a peer given one is refused at once: one
    /// placement refuses, one on a target that is not `process`, one whose launch fails.
    #[test]
    fn a_refused_instance_releases_its_addresses() {
        let (ir, environment) = notes();
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
        std::fs::create_dir_all(&base).expect("target/tmp");
        let work = tempfile::tempdir_in(&base).expect("a work directory");
        let missing = work.path().join("no-such-binary");
        let control = Control::start(
            ir,
            environment,
            placement(&[
                ("pad-refused", "elsewhere"),
                ("pad-vm", "vm"),
                ("pad-unlaunched", "host"),
            ]),
            Box::new(move |_component: &str| Artifact::HostBinary {
                path: missing.clone(),
                args: Vec::new(),
            }),
            Options::new(work.path()),
        )
        .expect("the control process starts");
        let not_run = control
            .not_run()
            .iter()
            .map(|not_run| not_run.instance.clone())
            .collect::<Vec<_>>();
        assert_eq!(
            not_run,
            ["pad-refused", "pad-vm", "pad-unlaunched"],
            "{:?}",
            control.not_run()
        );
        for instance in &not_run {
            let listen = control.link_address(instance).expect("a link address");
            let ingress = control.ingress(instance).expect("an ingress address");
            for (what, address) in [("listen", listen), ("ingress", ingress)] {
                if let Err(error) = TcpListener::bind(address) {
                    panic!(
                        "{instance}, not run, still holds its {what} address {address}: {error}"
                    );
                }
            }
        }
    }
}
