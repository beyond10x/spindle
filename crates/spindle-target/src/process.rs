//! The `process` launcher: an instance is a child process on the host.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::mem::ManuallyDrop;
use std::net::{SocketAddr, TcpListener};
use std::os::fd::{AsRawFd, BorrowedFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use rustix::io::Errno;
use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, kill_process_group, waitid};

use crate::{
    Artifact, Exit, LaunchError, LaunchPlan, Launcher, ResourceKind, ResourceSample, Resources,
    Running, TargetKind, process_group_usage, process_usage, refuse_unenforced,
};

/// The instance's id.
pub const ENV_INSTANCE_ID: &str = "SPINDLE_INSTANCE_ID";
/// The component it runs.
pub const ENV_COMPONENT: &str = "SPINDLE_COMPONENT";
/// The address it listens on.
pub const ENV_LISTEN: &str = "SPINDLE_LISTEN";
/// The descriptor of the listener bound at [`ENV_LISTEN`], when its launcher handed it one
/// ([`ProcessLauncher::hand`], [`inherited_listener`]).
pub const ENV_LISTEN_FD: &str = "SPINDLE_LISTEN_FD";
/// The descriptor of the listener bound at its ingress address, when its launcher handed it one.
pub const ENV_INGRESS_FD: &str = "SPINDLE_INGRESS_FD";
/// Prefix of one variable per setting, named by [`env_name`] of the setting's name.
pub const ENV_SETTING_PREFIX: &str = "SPINDLE_SETTING_";
/// Prefix of one variable per peer component, named by [`env_name`] of the component. Its value
/// is the address of every peer of that component, comma-separated, in plan order.
pub const ENV_PEER_PREFIX: &str = "SPINDLE_PEER_";
/// Prefix of one variable per component reached over the network, named by [`env_name`] of the
/// component: its value is the address of that component's ingress, which `run --front` forwards
/// the component's requests to. Not `SPINDLE_INGRESS_`, so no component reads
/// [`ENV_INGRESS_FD`] as its own.
pub const ENV_INGRESS_OF_PREFIX: &str = "SPINDLE_INGRESS_OF_";

/// The longest a dropped instance is given between `SIGTERM` and `SIGKILL`, so that dropping one
/// never blocks for the launcher's whole grace period.
const DROP_GRACE: Duration = Duration::from_secs(1);

const POLL: Duration = Duration::from_millis(10);

/// `name` as the suffix of an environment variable: ASCII letters and digits upper-cased, every
/// other character `_`. `rally-table` becomes `RALLY_TABLE`.
pub fn env_name(name: &str) -> String {
    name.chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// Launches each instance as a child process of the caller, in a process group of its own.
///
/// It enforces no resource, so it refuses every plan that asks for one. Standard output and
/// standard error go to `<console_dir>/<instance_id>.log`; a launch that starts nothing leaves the
/// previous console as it was. Stopping sends `SIGTERM` to the instance's process group, then
/// `SIGKILL` to the group once the instance has exited or the grace period is over, so nothing
/// the instance started outlives it. On Linux the instance is also sent `SIGTERM` by the system
/// when the thread that launched it ends (`PR_SET_PDEATHSIG`), so an instance never outlives its
/// launcher's process, even one killed without a chance to stop it; one whose launcher is already
/// gone when it starts is not started. Other systems have no parent-death signal: there an
/// instance whose launcher is killed without stopping it keeps running.
///
/// An instance can be handed its listeners already bound ([`ProcessLauncher::hand`]): it
/// inherits them on descriptors 3 and 4 and holds no other descriptor the launcher opened.
#[derive(Debug)]
pub struct ProcessLauncher {
    console_dir: PathBuf,
    grace: Duration,
    telemetry: Option<spindle_telemetry::Endpoint>,
    handed: BTreeMap<String, Handed>,
}

impl ProcessLauncher {
    /// A launcher writing consoles under `console_dir`, with a five-second grace period.
    pub fn new(console_dir: impl Into<PathBuf>) -> Self {
        Self {
            console_dir: console_dir.into(),
            grace: Duration::from_secs(5),
            telemetry: None,
            handed: BTreeMap::new(),
        }
    }

    /// The same launcher with another grace period between `SIGTERM` and `SIGKILL`.
    /// [`Duration::MAX`] waits for as long as the instance takes.
    pub fn with_grace(mut self, grace: Duration) -> Self {
        self.grace = grace;
        self
    }

    /// The same launcher giving every instance the Unix socket `socket` as its telemetry endpoint
    /// (`SPINDLE_TELEMETRY=unix:<socket>`). The caller listens on it; an instance identifies
    /// itself in every frame.
    ///
    /// Refused with [`LaunchError::InvalidPlan`] when the path is not UTF-8 or longer than
    /// [`spindle_telemetry::MAX_UNIX_PATH`] bytes: the instance could never connect to it.
    pub fn with_telemetry(mut self, socket: impl Into<PathBuf>) -> Result<Self, LaunchError> {
        let endpoint = spindle_telemetry::Endpoint::unix(socket)
            .map_err(|error| LaunchError::InvalidPlan(format!("telemetry endpoint: {error}")))?;
        self.telemetry = Some(endpoint);
        Ok(self)
    }

    /// Hands the instance `instance_id` the bound listeners `listen`, for its peers' links, and
    /// `ingress`, for its ingress, so no other process can take their addresses before it serves
    /// them. The next [`launch`](Launcher::launch) of that instance takes them, whether it starts
    /// it or not: the child gets `listen` on descriptor 3, named by [`ENV_LISTEN_FD`], and
    /// `ingress`, when given, on descriptor 4, named by [`ENV_INGRESS_FD`], and the launcher closes its own copies once the
    /// child is spawned or the launch fails. Handing an instance listeners again replaces those
    /// not yet taken.
    pub fn hand(&mut self, instance_id: &str, listen: TcpListener, ingress: Option<TcpListener>) {
        for listener in std::iter::once(&listen).chain(ingress.as_ref()) {
            // Only the copies the child is given on 3 and 4 outlive its exec.
            let _ = rustix::io::fcntl_setfd(listener, rustix::io::FdFlags::CLOEXEC);
        }
        self.handed
            .insert(instance_id.to_owned(), Handed { listen, ingress });
    }
}

/// The listeners handed to one instance ([`ProcessLauncher::hand`]).
#[derive(Debug)]
struct Handed {
    listen: TcpListener,
    ingress: Option<TcpListener>,
}

/// In the child, between fork and exec: each handed socket first moved to a descriptor of
/// [`MOVED_FROM`] or higher, close-on-exec, so one already on 3 or 4 is not overwritten by the
/// other before it is copied; then each copied onto its fixed descriptor, `sources[0]` onto
/// [`LISTEN_FD`] and `sources[1]` onto [`INGRESS_FD`], which `dup2` leaves without
/// close-on-exec. The moved copies are closed. Calls only `fcntl`, `dup2` and `close`, all
/// async-signal-safe, and allocates nothing.
fn place_handed(sources: [Option<RawFd>; 2]) -> std::io::Result<()> {
    let mut moved: [Option<OwnedFd>; 2] = [None, None];
    for (copy, source) in moved.iter_mut().zip(sources) {
        if let Some(source) = source {
            // SAFETY: `source` is a descriptor of the launcher's `Handed`, alive in the parent
            // across the spawn and so open in the child; it is only borrowed for the copy.
            let source = unsafe { BorrowedFd::borrow_raw(source) };
            *copy = Some(rustix::io::fcntl_dupfd_cloexec(source, MOVED_FROM)?);
        }
    }
    for (target, copy) in [LISTEN_FD, INGRESS_FD].into_iter().zip(&moved) {
        if let Some(copy) = copy {
            // SAFETY: `target` is never closed through this handle (`ManuallyDrop`); `dup2` only
            // needs its number, and replaces whatever the descriptor held.
            let mut target = ManuallyDrop::new(unsafe { OwnedFd::from_raw_fd(target) });
            rustix::io::dup2(copy, &mut target)?;
        }
    }
    Ok(())
}

/// The descriptor of the instance's link listener when one is handed to it.
const LISTEN_FD: RawFd = 3;
/// The descriptor of the instance's ingress when one is handed to it.
const INGRESS_FD: RawFd = 4;
/// The lowest descriptor a handed socket is moved to before it is copied onto its own.
const MOVED_FROM: RawFd = 5;

/// The descriptors [`inherited_listener`] took in this process.
static TAKEN: Mutex<Vec<RawFd>> = Mutex::new(Vec::new());

/// The listener this process was handed on the descriptor named by `variable` ([`ENV_LISTEN_FD`]
/// or [`ENV_INGRESS_FD`]), as [`ProcessLauncher::hand`] hands it; `None` when `variable` is not
/// set. The descriptor is made close-on-exec, so a process the instance starts does not hold it.
///
/// # Errors
/// [`std::io::ErrorKind::InvalidInput`], naming the variable and the descriptor, when the value is
/// not a descriptor above 2, when it is not open, already taken by an earlier call, or not a
/// listening TCP socket (on Apple systems, which do not say whether a socket listens, not a
/// stream socket), and, naming both addresses, when the socket listens elsewhere than at
/// `planned`, the address the instance was given beside it.
pub fn inherited_listener(
    variable: &str,
    planned: SocketAddr,
) -> std::io::Result<Option<TcpListener>> {
    let Some(value) = std::env::var_os(variable) else {
        return Ok(None);
    };
    let refused = |why: String| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("{variable}={}: {why}", value.to_string_lossy()),
        )
    };
    let descriptor = value
        .to_str()
        .and_then(|value| value.parse::<RawFd>().ok())
        .filter(|descriptor| *descriptor > 2)
        .ok_or_else(|| refused("not a descriptor above 2".to_owned()))?;
    let mut taken = TAKEN.lock().unwrap_or_else(PoisonError::into_inner);
    if taken.contains(&descriptor) {
        return Err(refused(format!(
            "descriptor {descriptor} was taken already"
        )));
    }
    // SAFETY: only borrowed for the checks below, each of which fails on a closed descriptor.
    let borrowed = unsafe { BorrowedFd::borrow_raw(descriptor) };
    rustix::io::fcntl_getfd(borrowed)
        .map_err(|error| refused(format!("descriptor {descriptor} is not open: {error}")))?;
    let listening = rustix::net::sockopt::socket_type(borrowed)
        .is_ok_and(|kind| kind == rustix::net::SocketType::STREAM)
        && accepts_connections(borrowed);
    if !listening {
        return Err(refused(format!(
            "descriptor {descriptor} is not a listening stream socket"
        )));
    }
    // SAFETY: the descriptor is open, was handed to this process for this use, and is owned by
    // nothing else here: `TAKEN` refuses a second taking.
    let listener = unsafe { TcpListener::from_raw_fd(descriptor) };
    taken.push(descriptor);
    rustix::io::fcntl_setfd(&listener, rustix::io::FdFlags::CLOEXEC)
        .map_err(|error| refused(format!("descriptor {descriptor}: {error}")))?;
    let local = listener
        .local_addr()
        .map_err(|error| refused(format!("descriptor {descriptor} has no address: {error}")))?;
    if local != planned {
        return Err(refused(format!(
            "the socket on descriptor {descriptor} listens at {local}, not at the planned \
             address {planned}"
        )));
    }
    Ok(Some(listener))
}

/// Whether the socket on `descriptor` listens (`SO_ACCEPTCONN`).
#[cfg(not(target_vendor = "apple"))]
fn accepts_connections(descriptor: BorrowedFd<'_>) -> bool {
    rustix::net::sockopt::socket_acceptconn(descriptor).unwrap_or(false)
}

/// Apple systems declare `SO_ACCEPTCONN` but do not answer it, so a stream socket is taken as
/// listening there; one that is not still fails on its address or at its first `accept`.
#[cfg(target_vendor = "apple")]
fn accepts_connections(_descriptor: BorrowedFd<'_>) -> bool {
    true
}

impl Launcher for ProcessLauncher {
    fn kind(&self) -> TargetKind {
        TargetKind::Process
    }

    fn enforces(&self) -> BTreeSet<ResourceKind> {
        BTreeSet::new()
    }

    fn launch(&mut self, plan: &LaunchPlan) -> Result<Box<dyn Running>, LaunchError> {
        // Taken before anything can refuse, so a launch that starts nothing closes them.
        let handed = self.handed.remove(&plan.instance_id);
        refuse_unenforced(&self.enforces(), &plan.request)?;
        let Artifact::HostBinary { path, args } = &plan.artifact else {
            return Err(LaunchError::UnsupportedArtifact {
                launcher: self.kind(),
                artifact: plan.artifact.kind(),
            });
        };
        if !is_file_name(&plan.instance_id) {
            return Err(LaunchError::InvalidPlan(format!(
                "instance id {:?} is not a plain file name of letters, digits, '.', '-' and '_'",
                plan.instance_id
            )));
        }
        let mut variables = launch_variables(plan, self.telemetry.as_ref())?;
        if let Some(handed) = &handed {
            variables.insert(ENV_LISTEN_FD.to_owned(), LISTEN_FD.to_string());
            if handed.ingress.is_some() {
                variables.insert(ENV_INGRESS_FD.to_owned(), INGRESS_FD.to_string());
            }
        }

        fs::create_dir_all(&self.console_dir).map_err(|source| LaunchError::Io {
            what: format!("creating {}", self.console_dir.display()),
            source,
        })?;
        let console = self.console_dir.join(format!("{}.log", plan.instance_id));
        let partial = self
            .console_dir
            .join(format!("{}.log.partial", plan.instance_id));
        let io = |source| LaunchError::Io {
            what: format!("opening {}", partial.display()),
            source,
        };
        let stdout = File::create(&partial).map_err(io)?;
        let stderr = match stdout.try_clone() {
            Ok(stderr) => stderr,
            Err(source) => {
                let _ = fs::remove_file(&partial);
                return Err(io(source));
            }
        };

        let mut command = Command::new(path);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(stderr)
            .process_group(0);
        #[cfg(target_os = "linux")]
        {
            let parent = rustix::process::getpid();
            // SAFETY: the closure runs in the child between fork and exec and calls only `prctl`
            // and `getppid`, both async-signal-safe system calls; it allocates nothing.
            unsafe {
                command.pre_exec(move || {
                    rustix::process::set_parent_process_death_signal(Some(Signal::TERM))?;
                    if rustix::process::getppid() != Some(parent) {
                        return Err(std::io::Error::from(std::io::ErrorKind::BrokenPipe));
                    }
                    Ok(())
                });
            }
        }
        if let Some(handed) = &handed {
            let sources = [
                Some(handed.listen.as_raw_fd()),
                handed.ingress.as_ref().map(AsRawFd::as_raw_fd),
            ];
            // SAFETY: `place_handed` calls only `fcntl`, `dup2` and `close`, async-signal-safe
            // system calls, and allocates nothing; `handed` outlives the spawn.
            unsafe {
                command.pre_exec(move || place_handed(sources));
            }
        }
        // The launcher's own `SPINDLE_*` and `CLOUDSPEC_ESS_*` variables (a deploy run inside a
        // cloudspec-generated deployment) are not the instance's: `run --component` reads
        // `CLOUDSPEC_ESS_PORT` as `--port`, which it refuses.
        for (name, _) in std::env::vars_os() {
            let name_text = name.to_string_lossy();
            if name_text.starts_with("SPINDLE_") || name_text.starts_with("CLOUDSPEC_ESS_") {
                command.env_remove(&name);
            }
        }
        command.envs(variables);
        let started = Instant::now();
        let spawned = command.spawn();
        // The child holds its own copies now; the launcher's close here, spawned or not.
        drop(handed);
        let child = match spawned {
            Ok(child) => child,
            Err(source) => {
                let _ = fs::remove_file(&partial);
                return Err(LaunchError::Io {
                    what: format!("starting {}", path.display()),
                    source,
                });
            }
        };
        let pid = Pid::from_child(&child);
        let mut instance = ProcessInstance {
            instance_id: plan.instance_id.clone(),
            console,
            child,
            pid,
            exit: None,
            reaped: false,
            grace: self.grace,
            started,
            request: plan.request,
        };
        if let Err(source) = fs::rename(&partial, &instance.console) {
            let _ = instance.terminate(Duration::ZERO);
            let _ = fs::remove_file(&partial);
            return Err(LaunchError::Io {
                what: format!("moving the console to {}", instance.console.display()),
                source,
            });
        }
        Ok(Box::new(instance))
    }
}

fn is_file_name(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('.')
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "._-".contains(character))
}

/// The variables an instance of `plan` runs with: [`ENV_INSTANCE_ID`], [`ENV_COMPONENT`],
/// [`ENV_LISTEN`], `SPINDLE_TELEMETRY` when there is an endpoint and beside it
/// `SPINDLE_TELEMETRY_READS=queues`, the optional frame fields a collector of this build reads
/// (`story:deployed-queue-gauges`), one
/// `SPINDLE_SETTING_<NAME>` per setting and one `SPINDLE_PEER_<COMPONENT>` per peer component,
/// its addresses comma-separated in plan order. The process launcher sets them for its child; a
/// microVM launcher hands them to the guest's init.
///
/// Refused as [`LaunchError::InvalidPlan`]: a setting without a name, a peer without a
/// component, two entries that map to one variable, and a value holding a NUL byte, which no
/// process environment can carry.
pub fn launch_variables(
    plan: &LaunchPlan,
    telemetry: Option<&spindle_telemetry::Endpoint>,
) -> Result<BTreeMap<String, String>, LaunchError> {
    let mut variables = BTreeMap::new();
    let mut set = |name: String, value: String, from: &str| {
        if value.contains('\0') {
            return Err(LaunchError::InvalidPlan(format!(
                "{from} gives {name} a NUL byte, which no process environment can carry"
            )));
        }
        if variables.insert(name.clone(), value).is_some() {
            return Err(LaunchError::InvalidPlan(format!(
                "{from} maps to {name}, which is already set"
            )));
        }
        Ok(())
    };
    set(
        ENV_INSTANCE_ID.to_owned(),
        plan.instance_id.clone(),
        "the instance id",
    )?;
    set(
        ENV_COMPONENT.to_owned(),
        plan.component.clone(),
        "the component",
    )?;
    set(
        ENV_LISTEN.to_owned(),
        plan.listen.to_string(),
        "the listen address",
    )?;
    if let Some(endpoint) = telemetry {
        set(
            spindle_telemetry::ENV_TELEMETRY.to_owned(),
            endpoint.to_string(),
            "the telemetry endpoint",
        )?;
        set(
            spindle_telemetry::ENV_TELEMETRY_READS.to_owned(),
            spindle_telemetry::READS_QUEUES.to_owned(),
            "the fields the telemetry collector reads",
        )?;
    }
    for (name, value) in &plan.settings {
        if name.is_empty() {
            return Err(LaunchError::InvalidPlan("a setting has no name".to_owned()));
        }
        set(
            format!("{ENV_SETTING_PREFIX}{}", env_name(name)),
            value.clone(),
            &format!("setting {name:?}"),
        )?;
    }

    let mut peers: BTreeMap<String, (&str, Vec<String>)> = BTreeMap::new();
    for peer in &plan.peers {
        if peer.component.is_empty() {
            return Err(LaunchError::InvalidPlan(
                "a peer has no component".to_owned(),
            ));
        }
        let name = format!("{ENV_PEER_PREFIX}{}", env_name(&peer.component));
        let (component, addresses) = peers
            .entry(name.clone())
            .or_insert_with(|| (peer.component.as_str(), Vec::new()));
        if *component != peer.component {
            return Err(LaunchError::InvalidPlan(format!(
                "peer components {component:?} and {:?} both map to {name}",
                peer.component
            )));
        }
        addresses.push(peer.address.to_string());
    }
    for (name, (component, addresses)) in peers {
        set(
            name,
            addresses.join(","),
            &format!("peer component {component:?}"),
        )?;
    }
    Ok(variables)
}

/// A child process started by [`ProcessLauncher`], leading its own process group.
///
/// The child is observed without being reaped until it is stopped or dropped, so its process id,
/// which is also the group's id, cannot be reused while the group is still signalled by it.
struct ProcessInstance {
    instance_id: String,
    console: PathBuf,
    child: Child,
    pid: Pid,
    exit: Option<Exit>,
    reaped: bool,
    grace: Duration,
    started: Instant,
    request: Resources,
}

impl ProcessInstance {
    fn io(&self, what: &str, errno: Errno) -> LaunchError {
        LaunchError::Io {
            what: format!("{what} {}", self.instance_id),
            source: errno.into(),
        }
    }

    /// Records the exit if the child has ended, leaving it waitable.
    fn observe(&mut self) -> Result<Option<Exit>, LaunchError> {
        if self.exit.is_none() {
            let options = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT | WaitIdOptions::NOHANG;
            let status = waitid(WaitId::Pid(self.pid), options)
                .map_err(|errno| self.io("waiting for", errno))?;
            self.exit = status.map(|status| Exit {
                code: status.exit_status(),
                signal: status.terminating_signal(),
            });
        }
        Ok(self.exit)
    }

    fn signal_group(&self, signal: Signal) -> Result<(), LaunchError> {
        match kill_process_group(self.pid, signal) {
            Ok(()) | Err(Errno::SRCH) => Ok(()),
            Err(errno) => Err(self.io("signalling the process group of", errno)),
        }
    }

    /// `SIGTERM` to the group, up to `grace` for the child to exit, `SIGKILL` to the group, then
    /// the child is reaped.
    fn terminate(&mut self, grace: Duration) -> Result<Exit, LaunchError> {
        if let (true, Some(exit)) = (self.reaped, self.exit) {
            return Ok(exit);
        }
        self.signal_group(Signal::TERM)?;
        self.wait(grace)?;
        self.signal_group(Signal::KILL)?;
        let status = self.child.wait().map_err(|source| LaunchError::Io {
            what: format!("reaping {}", self.instance_id),
            source,
        })?;
        self.reaped = true;
        Ok(*self.exit.get_or_insert(Exit {
            code: status.code(),
            signal: status.signal(),
        }))
    }
}

impl Running for ProcessInstance {
    fn process_group(&self) -> Option<u32> {
        Some(self.pid.as_raw_nonzero().get().unsigned_abs())
    }

    fn instance_id(&self) -> &str {
        &self.instance_id
    }

    fn console(&self) -> &Path {
        &self.console
    }

    fn wait(&mut self, timeout: Duration) -> Result<Option<Exit>, LaunchError> {
        let deadline = Instant::now().checked_add(timeout);
        loop {
            if let Some(exit) = self.observe()? {
                return Ok(Some(exit));
            }
            let pause = match deadline {
                None => POLL,
                Some(deadline) => {
                    let now = Instant::now();
                    if now >= deadline {
                        return Ok(None);
                    }
                    POLL.min(deadline - now)
                }
            };
            std::thread::sleep(pause);
        }
    }

    fn stop(&mut self) -> Result<Exit, LaunchError> {
        self.terminate(self.grace)
    }

    /// The sum over the instance's process group, so a child it started counts; `None` once
    /// the instance has ended. Shares are `None` too: this launcher holds it to no limit.
    ///
    /// The instance has ended once its leader has, whether or not [`wait`](Running::wait) has
    /// reaped it yet: a leader that exited and is not yet reaped (a zombie) is still a member of
    /// its group, and is not sampled as running.
    fn resources(&self) -> Option<ResourceSample> {
        if self.exit.is_some() || self.reaped {
            return None;
        }
        let leader = self.pid.as_raw_nonzero().get().unsigned_abs();
        process_usage(leader).ok()?;
        let usage = process_group_usage(leader).ok()?;
        Some(ResourceSample::of(
            usage,
            self.started.elapsed(),
            &self.request,
        ))
    }
}

impl Drop for ProcessInstance {
    fn drop(&mut self) {
        if !self.reaped {
            let _ = self.terminate(self.grace.min(DROP_GRACE));
        }
    }
}
