//! Adversary cases for `story:component-process-observe`: the flags `--observe-listen` needs, the
//! order of the start checks where more than one fails, and where a component reached in process
//! only answers the reserved routes when it is also given the setting `ingress`.
//!
//! On Linux the one case that lets a child bind gives it an address on a loopback host of its own
//! (`127.54.57.<n>`) at a port held on `127.0.0.1` for the case's life; elsewhere on `127.0.0.1`.
//! Every ingress is bound here and handed over. Every process is killed when its guard or launcher
//! drops, and every wait is bounded by [`START_WITHIN`]; no case sleeps more than 20 ms at a time.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::process::Stdio;
use std::time::{Duration, Instant};

use clap::Parser;
use spindle_cli::cli::Cli;
use spindle_target::{Launcher, ProcessLauncher};

use super::front::{Guard, START_WITHIN, TOKEN, artifact, bound, plan, root, spindle};

const NOTES: &str = "crates/spindle-control/tests/fixtures/notes";
const PROCESSES: &str = "examples/environments/laptop-processes.toml";
const POLL: Duration = Duration::from_millis(20);

/// Every case of this file that lets a child bind at an address it names: on Linux the `n`-th
/// listens on `127.54.57.<n>`.
const CASES: [&str; 1] = ["adversary_w57_u1_observe_listen_is_not_dropped_beside_an_ingress"];

fn host_of(case: &str) -> Ipv4Addr {
    let place = CASES
        .iter()
        .position(|listed| *listed == case)
        .unwrap_or_else(|| panic!("{case} is not in CASES"));
    if cfg!(target_os = "linux") {
        Ipv4Addr::new(127, 54, 57, u8::try_from(place + 1).expect("few cases"))
    } else {
        Ipv4Addr::LOCALHOST
    }
}

/// `run spec --environment env.toml` with `flags`, as the command line parses it.
fn parsed(flags: &[&str]) -> Result<Cli, clap::Error> {
    let mut arguments = vec!["b10x-spindle", "run", "spec", "--environment", "env.toml"];
    arguments.extend_from_slice(flags);
    Cli::try_parse_from(arguments)
}

/// D2: `--observe-listen` is taken only with `--component` and `--observe`, clap `requires` on
/// both: without either the command line refuses it (exit 2), with both it parses.
#[test]
fn adversary_w57_u1_observe_listen_requires_component_and_observe() {
    let without_observe = parsed(&["--component", "shelf", "--observe-listen", "127.0.0.1:1"]);
    assert_eq!(
        without_observe.as_ref().err().map(clap::Error::kind),
        Some(clap::error::ErrorKind::MissingRequiredArgument),
        "--observe-listen without --observe: {:?}",
        without_observe.err().map(|error| error.to_string())
    );
    let without_component = parsed(&["--observe", "--observe-listen", "127.0.0.1:1"]);
    assert_eq!(
        without_component.as_ref().err().map(clap::Error::kind),
        Some(clap::error::ErrorKind::MissingRequiredArgument),
        "--observe-listen without --component: {:?}",
        without_component.err().map(|error| error.to_string())
    );
    let both = parsed(&[
        "--component",
        "shelf",
        "--observe",
        "--observe-listen",
        "127.0.0.1:1",
    ]);
    assert!(
        both.is_ok(),
        "{:?}",
        both.err().map(|error| error.to_string())
    );
}

/// The exit code, stdout and stderr of `run --component <component>` of `notes` with `flags` and
/// `variables`, which must end within [`START_WITHIN`].
fn ended(
    component: &str,
    flags: &[&str],
    variables: &[(&str, String)],
) -> (Option<i32>, String, String) {
    let notes = root().join(NOTES);
    let environment = root().join(PROCESSES);
    let mut arguments = vec![
        "run",
        notes.to_str().expect("a UTF-8 path"),
        "--environment",
        environment.to_str().expect("a UTF-8 path"),
        "--component",
        component,
    ];
    arguments.extend_from_slice(flags);
    let mut set = vec![("SPINDLE_LISTEN", "127.0.0.1:0".to_owned())];
    set.extend(variables.iter().cloned());
    let mut child = Guard(
        spindle(&arguments, &set)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("b10x-spindle starts"),
    );
    let mut stdout = child.0.stdout.take().expect("stdout is piped");
    let mut stderr = child.0.stderr.take().expect("stderr is piped");
    let out = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let err = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let deadline = Instant::now() + START_WITHIN;
    let status = loop {
        if let Some(status) = child.0.try_wait().expect("the child is observable") {
            break status;
        }
        assert!(
            Instant::now() < deadline,
            "{flags:?} did not end within {START_WITHIN:?}"
        );
        std::thread::sleep(POLL);
    };
    (
        status.code(),
        out.join().expect("stdout is read"),
        err.join().expect("stderr is read"),
    )
}

/// The Outcome's order, third before fourth: `shelf` with `--observe-listen` off loopback and no
/// token setting fails both checks, and is refused for the address, not for the token. The unit's
/// cases each fail one check only, so swapping the two leaves them green.
#[test]
fn adversary_w57_u1_the_address_is_checked_before_the_token() {
    let (code, stdout, stderr) = ended(
        "shelf",
        &["--observe", "--observe-listen", "0.0.0.0:1"],
        &[],
    );
    assert_eq!(code, Some(1), "stdout: {stdout}\nstderr: {stderr}");
    assert!(
        stderr.contains("0.0.0.0:1") && stderr.contains("loopback"),
        "the refusal names the address: {stderr}"
    );
    assert!(
        !stderr.contains("SPINDLE_SETTING_INGRESS_TOKEN"),
        "the token check comes after the address check: {stderr}"
    );
    assert!(!stdout.contains("listening"), "nothing listened: {stdout}");
}

/// The Outcome's order, second before third and fourth: `pad`, reached over the network, with
/// `--observe-listen` off loopback and no token setting fails all three, and is refused for being
/// reached over the network, not for the address or the token.
#[test]
fn adversary_w57_u1_an_ingress_is_checked_before_the_address_and_the_token() {
    let (_ingress, address) = bound();
    let (code, stdout, stderr) = ended(
        "pad",
        &["--observe", "--observe-listen", "0.0.0.0:1"],
        &[
            ("SPINDLE_SETTING_INGRESS", address.to_string()),
            ("SPINDLE_PEER_SHELF", "127.0.0.1:9".to_owned()),
        ],
    );
    assert_eq!(code, Some(1), "stdout: {stdout}\nstderr: {stderr}");
    assert!(
        stderr.contains("--observe-listen") && stderr.contains("reached over the network"),
        "the refusal names the flag and the ingress: {stderr}"
    );
    assert!(
        !stderr.contains("loopback address only")
            && !stderr.contains("SPINDLE_SETTING_INGRESS_TOKEN"),
        "the address and token checks come after the ingress check: {stderr}"
    );
    assert!(!stdout.contains("listening"), "nothing listened: {stdout}");
}

/// The Outcome: "A component reached in process only answers them on `--observe-listen <ADDR>`".
/// `shelf` of `notes` is reached in process only; given `--observe --observe-listen <ADDR>`, the
/// token, and also the setting `ingress` (a listener handed over, as a placement's own settings
/// can carry it), either it is refused before it listens, naming `--observe-listen`, or its
/// observe listener is bound at `<ADDR>` once it prints its listening line, and its guard answers
/// a scrape without the token `401` there. It must not drop `--observe-listen` in silence.
#[test]
fn adversary_w57_u1_observe_listen_is_not_dropped_beside_an_ingress() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let deadline = Instant::now() + START_WITHIN;
    let held = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let own = host_of("adversary_w57_u1_observe_listen_is_not_dropped_beside_an_ingress");
    let observed = SocketAddr::new(IpAddr::V4(own), held.local_addr().expect("bound").port());
    let _held = (own != Ipv4Addr::LOCALHOST).then_some(held);
    let (link, link_address) = bound();
    let (ingress, ingress_address) = bound();
    let observed_text = observed.to_string();
    let plan = plan(
        artifact(
            NOTES,
            PROCESSES,
            &["--observe", "--observe-listen", &observed_text],
        ),
        "shelf",
        link_address,
        &[],
        Some(ingress_address),
    );
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles"));
    launcher.hand(&plan.instance_id, link, Some(ingress));
    let mut shelf = launcher.launch(&plan).expect("the shelf starts");
    let console = |shelf: &dyn spindle_target::Running| {
        std::fs::read_to_string(shelf.console()).unwrap_or_default()
    };

    loop {
        if let Some(exit) = shelf.wait(POLL).expect("the shelf is observable") {
            let text = console(shelf.as_ref());
            assert!(
                exit.code == Some(1)
                    && text.contains("--observe-listen")
                    && !text.contains("\"listening\""),
                "the shelf ended {exit:?} without refusing --observe-listen before it listened:\n{text}"
            );
            return;
        }
        if console(shelf.as_ref()).contains("\"listening\"") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the shelf neither listened nor ended:\n{}",
            console(shelf.as_ref())
        );
    }

    let mut stream = TcpStream::connect(observed).unwrap_or_else(|error| {
        panic!(
            "the shelf printed its listening line and nothing listens at --observe-listen \
             {observed} ({error}); its reserved routes are on its ingress at {ingress_address} \
             instead:\n{}",
            console(shelf.as_ref())
        )
    });
    stream
        .set_read_timeout(Some(deadline.saturating_duration_since(Instant::now())))
        .expect("a read timeout");
    write!(
        stream,
        "GET /__spindle/metrics HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\
         Content-Length: 0\r\n\r\n",
        observed.port()
    )
    .expect("the request is written");
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    assert!(
        answer.starts_with("HTTP/1.1 401"),
        "the observe listener's guard refuses a scrape without {TOKEN}: {answer}"
    );
}
