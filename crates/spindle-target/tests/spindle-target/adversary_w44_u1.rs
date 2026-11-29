//! Adversary cases for `story:control-binds-instance-listeners` (wave 44, unit U1): the
//! descriptor handover of `ProcessLauncher::hand` and its reading in `inherited_listener`.
//!
//! Each case places the sockets on the descriptors it means to test itself, and fails naming the
//! precondition when it cannot, so a case never passes on a layout it did not build.

use std::fs::File;
use std::io::Read;
use std::mem::ManuallyDrop;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd, RawFd};

use rustix::io::FdFlags;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use spindle_target::{
    Artifact, LaunchPlan, Launcher, ProcessLauncher, Resources, Running, inherited_listener,
};

fn loopback() -> TcpListener {
    TcpListener::bind("127.0.0.1:0").expect("a loopback listener")
}

/// A copy of `listener` on the lowest free descriptor of `floor` or above, close-on-exec, as
/// `ProcessLauncher::hand` is given it; the original is closed.
fn onto(listener: TcpListener, floor: RawFd) -> TcpListener {
    let moved = rustix::io::fcntl_dupfd_cloexec(&listener, floor).expect("a copy of the socket");
    drop(listener);
    TcpListener::from(moved)
}

fn plan(instance_id: &str, settings: &[(&str, &str)], artifact: Artifact) -> LaunchPlan {
    LaunchPlan {
        instance_id: instance_id.to_owned(),
        component: "rally-table".to_owned(),
        settings: settings
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        artifact,
        request: Resources::default(),
        listen: "127.0.0.1:7100".parse().expect("an address"),
        peers: Vec::new(),
    }
}

fn fixture() -> Artifact {
    Artifact::HostBinary {
        path: PathBuf::from(env!("CARGO_BIN_EXE_spindle-target-fixture")),
        args: Vec::new(),
    }
}

/// The console of `running` once it holds `until`, at most ten seconds.
fn console_text(running: &dyn Running, until: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let text = std::fs::read_to_string(running.console()).unwrap_or_default();
        if text.contains(until) || Instant::now() > deadline {
            return text;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// What the listener at `address` answers one connection, within ten seconds.
fn answered_by(address: SocketAddr) -> String {
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(10))
        .unwrap_or_else(|error| panic!("connecting to {address}: {error}"));
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("a read timeout");
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    answer.trim().to_owned()
}

/// What sat on a descriptor before a case put a socket there, put back when this is dropped.
struct Saved {
    descriptor: RawFd,
    copy: Option<(OwnedFd, FdFlags)>,
}

impl Drop for Saved {
    fn drop(&mut self) {
        if let Some((copy, flags)) = self.copy.take() {
            // SAFETY: only the number is used, by `dup2`; the handle is never dropped.
            let mut target = ManuallyDrop::new(unsafe { OwnedFd::from_raw_fd(self.descriptor) });
            let _ = rustix::io::dup2(&copy, &mut target);
            let _ = rustix::io::fcntl_setfd(&*target, flags);
        }
    }
}

/// `listener` on exactly `descriptor`, close-on-exec, whatever this process holds there (the
/// test runner may hand it a descriptor of its own on 3); that is put back when [`Saved`] drops.
fn exactly(listener: TcpListener, descriptor: RawFd) -> (TcpListener, Saved) {
    if listener.as_raw_fd() == descriptor {
        rustix::io::fcntl_setfd(&listener, FdFlags::CLOEXEC).expect("close-on-exec");
        return (
            listener,
            Saved {
                descriptor,
                copy: None,
            },
        );
    }
    // SAFETY: only borrowed for `fcntl`, which fails on a closed descriptor.
    let borrowed = unsafe { BorrowedFd::borrow_raw(descriptor) };
    let copy = rustix::io::fcntl_getfd(borrowed).ok().map(|flags| {
        let copy = rustix::io::fcntl_dupfd_cloexec(borrowed, 10).expect("a copy of the holder");
        (copy, flags)
    });
    // SAFETY: only the number is used, by `dup2`; the handle is never dropped.
    let mut target = ManuallyDrop::new(unsafe { OwnedFd::from_raw_fd(descriptor) });
    rustix::io::dup2(&listener, &mut target).expect("the socket onto its descriptor");
    drop(listener);
    // SAFETY: `descriptor` now holds a copy of the socket that nothing else in this process owns.
    let placed = unsafe { TcpListener::from_raw_fd(descriptor) };
    rustix::io::fcntl_setfd(&placed, FdFlags::CLOEXEC).expect("close-on-exec");
    (placed, Saved { descriptor, copy })
}

/// D3, the swap forced: the ingress sits on descriptor 3 and the link listener on 4 in the
/// parent, the very layout `hand` must cross over, built here rather than hoped for (under
/// cargo-nextest descriptor 3 of a test process can be taken already, and then two listeners
/// bound in a row do not sit on 3 and 4). The child takes the link listener on 3 and the ingress on 4. A `hand` that copied onto 3 and 4
/// without moving first would give the child the link listener on both.
#[test]
fn listeners_on_3_and_4_cross_over_in_the_child() {
    let consoles = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("tempdir");
    let (ingress, _three) = exactly(loopback(), 3);
    let (link, _four) = exactly(loopback(), 4);
    assert_eq!(
        (ingress.as_raw_fd(), link.as_raw_fd()),
        (3, 4),
        "precondition: the ingress on 3, the link listener on 4"
    );
    let ingress_address = ingress.local_addr().expect("bound");
    let link_address = link.local_addr().expect("bound");
    let mut launcher = ProcessLauncher::new(consoles.path());
    let listening = LaunchPlan {
        listen: link_address,
        ..plan("crossed-0", &[("mode", "listeners")], fixture())
    };
    launcher.hand("crossed-0", link, Some(ingress));
    let mut running = launcher.launch(&listening).expect("the instance starts");
    let console = console_text(running.as_ref(), "ready");
    assert_eq!(answered_by(link_address), "fd 3", "{console}");
    assert_eq!(answered_by(ingress_address), "fd 4", "{console}");
    running.stop().expect("the instance stops");
}

/// The descriptors 3 to 9 a `/bin/sh` child holds, each with what it points at, written to its
/// console with its two descriptor variables before `ready`; then it sleeps, never touching
/// them: a child that is not a spindle binary.
#[cfg(target_os = "linux")]
fn listing_shell() -> Artifact {
    let script = "for fd in 3 4 5 6 7 8 9; do \
                    if [ -e /proc/$$/fd/$fd ]; then echo \"open $fd $(readlink /proc/$$/fd/$fd)\"; fi; \
                  done; \
                  echo \"listen_fd=${SPINDLE_LISTEN_FD-unset} ingress_fd=${SPINDLE_INGRESS_FD-unset}\"; \
                  echo ready; exec sleep 30";
    Artifact::HostBinary {
        path: PathBuf::from("/bin/sh"),
        args: vec!["-c".to_owned(), script.to_owned()],
    }
}

/// The socket inode `listener` is, as `/proc/<pid>/fd/<n>` names it.
#[cfg(target_os = "linux")]
fn socket_name(listener: &TcpListener) -> String {
    std::fs::read_link(format!("/proc/self/fd/{}", listener.as_raw_fd()))
        .expect("the descriptor's link")
        .display()
        .to_string()
}

/// One handed socket, the link listener alone, sitting on descriptor 4 in the parent: the child
/// (a shell that ignores it) holds it on 3, named by `SPINDLE_LISTEN_FD=3`, has no
/// `SPINDLE_INGRESS_FD`, and holds nothing on 4 or above: the parent's copy on 4 does not reach
/// it.
#[cfg(target_os = "linux")]
#[test]
fn a_link_listener_alone_reaches_3_and_nothing_else() {
    let consoles = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("tempdir");
    let link = onto(loopback(), 4);
    assert_eq!(
        link.as_raw_fd(),
        4,
        "precondition: descriptor 4 is free in this test process"
    );
    let link_address = link.local_addr().expect("bound");
    let socket = socket_name(&link);
    let mut launcher = ProcessLauncher::new(consoles.path());
    let alone = LaunchPlan {
        listen: link_address,
        ..plan("alone-0", &[], listing_shell())
    };
    launcher.hand("alone-0", link, None);
    let mut running = launcher.launch(&alone).expect("the instance starts");
    let console = console_text(running.as_ref(), "ready");
    let open = console
        .lines()
        .filter(|line| line.starts_with("open "))
        .collect::<Vec<_>>();
    assert_eq!(open, [format!("open 3 {socket}")], "{console}");
    assert!(
        console.contains("listen_fd=3 ingress_fd=unset"),
        "the child's descriptor variables:\n{console}"
    );
    running.stop().expect("the instance stops");
}

/// D3: the launcher closes its copies once the child is spawned. After the child is stopped no
/// process holds the handed addresses, so both bind again; a launcher that kept a copy would hold
/// them for its own lifetime.
#[test]
fn a_stopped_instance_leaves_no_copy_of_its_listeners() {
    let consoles = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("tempdir");
    let ingress = loopback();
    let link = loopback();
    let ingress_address = ingress.local_addr().expect("bound");
    let link_address = link.local_addr().expect("bound");
    let mut launcher = ProcessLauncher::new(consoles.path());
    let listening = LaunchPlan {
        listen: link_address,
        ..plan("copies-0", &[("mode", "listeners")], fixture())
    };
    launcher.hand("copies-0", link, Some(ingress));
    let mut running = launcher.launch(&listening).expect("the instance starts");
    let console = console_text(running.as_ref(), "ready");
    assert_eq!(answered_by(link_address), "fd 3", "{console}");
    running.stop().expect("the instance stops");
    for (what, address) in [("link", link_address), ("ingress", ingress_address)] {
        if let Err(error) = TcpListener::bind(address) {
            panic!(
                "the {what} address {address} is still held after the instance stopped: {error}"
            );
        }
    }
}

/// D4 on the launcher alone: a launch it refuses before spawning (an instance id that is not a
/// file name) closes the listeners handed for that instance.
#[test]
fn a_refused_launch_closes_its_handed_listeners() {
    let consoles = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("tempdir");
    let ingress = loopback();
    let link = loopback();
    let ingress_address = ingress.local_addr().expect("bound");
    let link_address = link.local_addr().expect("bound");
    let mut launcher = ProcessLauncher::new(consoles.path());
    launcher.hand("../escape", link, Some(ingress));
    let refused = launcher.launch(&plan("../escape", &[], fixture()));
    assert!(
        refused.is_err(),
        "an instance id that is not a file name launches"
    );
    for (what, address) in [("link", link_address), ("ingress", ingress_address)] {
        if let Err(error) = TcpListener::bind(address) {
            panic!("the {what} address {address} is still held after a refused launch: {error}");
        }
    }
}

/// Sets `variable`, a name no other case reads, to `value`.
fn set(variable: &str, value: &str) {
    // SAFETY: the variable is this case's own; no other thread of the test reads it.
    unsafe { std::env::set_var(variable, value) };
}

/// D5's reading: the descriptor taken is made close-on-exec, so a process the instance starts does
/// not hold the listener, and a second taking of the same descriptor is refused.
#[test]
fn an_inherited_listener_is_close_on_exec_and_taken_once() {
    let listener = onto(loopback(), 3);
    let address = listener.local_addr().expect("bound");
    rustix::io::fcntl_setfd(&listener, rustix::io::FdFlags::empty()).expect("inheritable");
    let descriptor = listener.as_raw_fd();
    // The descriptor now belongs to `inherited_listener`, as a handed one does.
    std::mem::forget(listener);
    let variable = "ADV_W44_U1_TAKEN_ONCE_FD";
    set(variable, &descriptor.to_string());
    let taken = inherited_listener(variable, address)
        .expect("the descriptor is taken")
        .expect("the variable is set");
    let flags = rustix::io::fcntl_getfd(taken.as_fd()).expect("open");
    assert!(
        flags.contains(rustix::io::FdFlags::CLOEXEC),
        "descriptor {descriptor} was taken without close-on-exec"
    );
    let again = inherited_listener(variable, address);
    let error = again.expect_err("the same descriptor is taken twice");
    assert!(
        error.to_string().contains("taken already"),
        "the second taking fails for another reason: {error}"
    );
}

/// D5: a descriptor that is closed, one that is a file, and a listener at another address are each
/// refused with `InvalidInput`, naming the variable and the descriptor, and the last also both
/// addresses.
#[test]
fn an_inherited_descriptor_that_is_no_planned_listener_is_refused() {
    let planned: SocketAddr = "127.0.0.1:9".parse().expect("an address");

    let closed = "ADV_W44_U1_CLOSED_FD";
    set(closed, "900");
    let error = inherited_listener(closed, planned).expect_err("a closed descriptor is taken");
    let text = error.to_string();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput, "{text}");
    assert!(
        text.contains("ADV_W44_U1_CLOSED_FD=900") && text.contains("not open"),
        "{text}"
    );

    let file = File::open(env!("CARGO_MANIFEST_DIR").to_owned() + "/Cargo.toml").expect("a file");
    let descriptor = file.as_raw_fd();
    let not_socket = "ADV_W44_U1_FILE_FD";
    set(not_socket, &descriptor.to_string());
    let error = inherited_listener(not_socket, planned).expect_err("a file is taken");
    let text = error.to_string();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput, "{text}");
    assert!(
        text.contains(&format!("ADV_W44_U1_FILE_FD={descriptor}"))
            && text.contains("not a listening stream socket"),
        "{text}"
    );
    assert!(
        rustix::io::fcntl_getfd(file.as_fd()).is_ok(),
        "the refusal closed the file it does not own"
    );

    let elsewhere = loopback();
    let elsewhere_address = elsewhere.local_addr().expect("bound");
    let descriptor = elsewhere.as_raw_fd();
    std::mem::forget(elsewhere);
    let wrong = "ADV_W44_U1_ELSEWHERE_FD";
    set(wrong, &descriptor.to_string());
    let error = inherited_listener(wrong, planned).expect_err("a listener elsewhere is taken");
    let text = error.to_string();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput, "{text}");
    for named in [
        format!("descriptor {descriptor}"),
        elsewhere_address.to_string(),
        planned.to_string(),
    ] {
        assert!(text.contains(&named), "{named} is not in: {text}");
    }
}
