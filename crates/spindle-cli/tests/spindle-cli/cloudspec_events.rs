//! `story:run-reads-cloudspec-events-environment`: a served `run` started by a cloudspec-generated
//! Kubernetes deployment posts the events the deployment names, read from the
//! `CLOUDSPEC_ESS_EVENTS*` variables, as an `[egress]` entry of the environment document posts
//! them, and keeps its SQLite state in the directory `CLOUDSPEC_ESS_STATE_DIR` names.
//!
//! Each case runs `b10x-spindle run` on the egress tests' fixture (`tests/fixtures/ingress`
//! through `ingress-http.yaml`) with an environment that binds `store.durable` and declares no
//! `[egress]` unless the case says so, every `CLOUDSPEC_ESS_*` variable of the test's own
//! environment removed from the child and the case's variables set on the child only. The
//! consumers are the egress tests' webhook stub on 127.0.0.1.

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::egress::{BINDING, SPEC, Served, Webhook, named, root};

const URL: &str = "CLOUDSPEC_ESS_EVENTS_URL";
const EVENTS: &str = "CLOUDSPEC_ESS_EVENTS";
const CONSUMERS: &str = "CLOUDSPEC_ESS_EVENTS_CONSUMERS";
const STATE_DIR: &str = "CLOUDSPEC_ESS_STATE_DIR";
const AUDIT_URL: &str = "CLOUDSPEC_ESS_EVENTS_AUDIT_URL";
const AUDIT_EVENTS: &str = "CLOUDSPEC_ESS_EVENTS_AUDIT_EVENTS";
const MIRROR_URL: &str = "CLOUDSPEC_ESS_EVENTS_MIRROR_URL";
const MIRROR_EVENTS: &str = "CLOUDSPEC_ESS_EVENTS_MIRROR_EVENTS";

const OPENED: &str = "tasks.board.TaskOpened";
const CLOSED: &str = "tasks.board.TaskClosed";
/// Published by the fixture's `ledger` once `board` closed a task: `*` posts it too, on the
/// lane of `ledger`'s store, in no order with `board`'s events.
const RECORDED: &str = "tasks.ledger.ClosureRecorded";

/// How long `run` may take to admit, open its state and print where it listens, or to stop.
const STARTUP: Duration = Duration::from_secs(30);
/// How long a case waits to see that nothing more is posted.
const QUIET: Duration = Duration::from_millis(500);

fn scratch() -> tempfile::TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a temporary directory")
}

/// An environment document keeping state in `store`, with `extra` (an `[egress]` table and its
/// call) appended, written into `directory`.
fn environment(directory: &Path, store: &str, extra: &str) -> PathBuf {
    let text = format!(
        "format = \"spindle-environment/1\"\nname = \"events\"\nos = \"linux\"\narch = \"x86_64\"\n\n\
         [provides]\n\"store.durable\" = [\"{store}\"]\n\"store.ephemeral\" = [\"memory\"]\n\
         \"identity.mint\" = [\"uuid-v4\"]\nclock = [\"system\"]\ntimer = [\"tokio\"]\n\
         channel = [\"in-process\"]\nprojection = [\"in-process\"]\n\
         \"ingress.network\" = [\"http-loopback\"]\n\"external.*\" = [\"operator-prompt\"]\n\n\
         {extra}"
    );
    let path = directory.join("events.toml");
    std::fs::write(&path, text).expect("the environment is written");
    path
}

/// `run` on the fixture with `environment`, `arguments` after it, every `CLOUDSPEC_ESS_*`
/// variable of this process removed and `variables` set.
fn run(environment: &Path, arguments: &[&str], variables: &[(&str, &str)]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"));
    command
        .current_dir(root())
        .args(["run", SPEC, "--environment"])
        .arg(environment)
        .args(arguments);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("CLOUDSPEC_ESS_") {
            command.env_remove(name);
        }
    }
    command.envs(variables.iter().copied());
    command
}

/// `run` serving the fixture over HTTP: [`run`] with `--http`.
fn serving(environment: &Path, arguments: &[&str], variables: &[(&str, &str)]) -> Command {
    let mut all = vec!["--http", BINDING];
    all.extend_from_slice(arguments);
    run(environment, &all, variables)
}

/// How a run started by [`start`] went: listening, or stopped with its exit code and stderr.
enum Started {
    Listening(Served, mpsc::Receiver<String>),
    Stopped(Option<i32>, String),
}

/// `command`, started with stderr captured: its listening line read, or how it stopped.
fn start(mut command: Command) -> Started {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("b10x-spindle starts");
    let mut stderr = child.stderr.take().expect("stderr is piped");
    let (printed, stderr_read) = mpsc::channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        let _ = printed.send(text);
    });
    let stdout = child.stdout.take().expect("stdout is piped");
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        let _ = reader.read_line(&mut line);
        let _ = sender.send(line);
        let _ = std::io::copy(&mut reader, &mut std::io::sink());
    });
    let line = receiver.recv_timeout(STARTUP).unwrap_or_default();
    let address = serde_json::from_str::<serde_json::Value>(&line)
        .ok()
        .and_then(|ready| ready["listening"].as_str().map(str::to_owned))
        .and_then(|address| address.parse().ok());
    if let Some(address) = address {
        return Started::Listening(Served { child, address }, stderr_read);
    }
    let deadline = Instant::now() + STARTUP;
    let status = loop {
        if let Some(status) = child.try_wait().expect("the run is waited on") {
            break status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            break child.wait().expect("the run is reaped");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let stderr = stderr_read.recv_timeout(STARTUP).unwrap_or_default();
    Started::Stopped(status.code(), stderr)
}

/// [`start`] for a run that must serve.
fn listening(command: Command) -> (Served, mpsc::Receiver<String>) {
    match start(command) {
        Started::Listening(served, stderr) => (served, stderr),
        Started::Stopped(code, stderr) => {
            panic!("run stopped before listening, exit {code:?}: {stderr}")
        }
    }
}

/// [`start`] for a run that must stop before listening: its exit code and stderr.
fn stopping(command: Command) -> (Option<i32>, String) {
    match start(command) {
        Started::Listening(served, stderr) => {
            drop(served);
            let stderr = stderr.recv_timeout(STARTUP).unwrap_or_default();
            panic!("run listened where it must stop; stderr: {stderr}")
        }
        Started::Stopped(code, stderr) => (code, stderr),
    }
}

/// Whether `text` names `variable` as a word of its own, not as the start of a longer name.
fn names(text: &str, variable: &str) -> bool {
    text.split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .any(|word| word == variable)
}

/// The events a webhook accepted, each with its task id.
fn accepted(webhook: &Webhook) -> Vec<(String, String)> {
    named(&webhook.accepted())
}

fn event(name: &str) -> (String, String) {
    (name.to_owned(), "t1".to_owned())
}

/// The events of `bodies` `component` published, in arrival order: the order of one component's
/// store is commit order.
fn of(component: &str, bodies: &[serde_json::Value]) -> Vec<(String, String)> {
    let published: Vec<serde_json::Value> = bodies
        .iter()
        .filter(|body| body["component"] == component)
        .cloned()
        .collect();
    named(&published)
}

/// Asserts that `bodies` hold every event the fixture publishes for the task `t1`: `board`'s in
/// commit order, and `ledger`'s.
fn every_event(bodies: &[serde_json::Value]) {
    assert_eq!(
        of("board", bodies),
        [event(OPENED), event(CLOSED)],
        "{bodies:?}"
    );
    assert_eq!(of("ledger", bodies), [event(RECORDED)], "{bodies:?}");
    assert_eq!(bodies.len(), 3, "{bodies:?}");
}

/// Whether `directory` holds no entry, a missing directory included.
fn empty(directory: &Path) -> bool {
    std::fs::read_dir(directory).map_or(true, |mut entries| entries.next().is_none())
}

#[test]
fn the_single_form_posts_the_named_events() {
    let webhook = Webhook::start(200);
    let directory = scratch();
    let state = directory.path().join("state");
    let environment = environment(directory.path(), "sqlite", "");
    let url = webhook.url();
    let state_text = state.to_string_lossy().into_owned();
    let (served, _stderr) = listening(serving(
        &environment,
        &[],
        &[(URL, &url), (EVENTS, OPENED), (STATE_DIR, &state_text)],
    ));
    served.open("t1");
    served.close("t1");

    let posted = webhook.wait_for(1);
    assert_eq!(posted[0]["format"], "spindle-egress/2", "{posted:?}");
    std::thread::sleep(QUIET);
    assert_eq!(
        accepted(&webhook),
        [event(OPENED)],
        "{:?}",
        webhook.received()
    );
    assert!(
        state.join("board.sqlite").is_file(),
        "the state is kept in {STATE_DIR}"
    );
}

#[test]
fn a_star_posts_every_published_event() {
    let webhook = Webhook::start(200);
    let directory = scratch();
    let state = directory.path().join("state");
    let environment = environment(directory.path(), "sqlite", "");
    let url = webhook.url();
    let state_text = state.to_string_lossy().into_owned();
    let (served, _stderr) = listening(serving(
        &environment,
        &[],
        &[(URL, &url), (EVENTS, "*"), (STATE_DIR, &state_text)],
    ));
    served.open("t1");
    served.close("t1");

    webhook.wait_for(3);
    std::thread::sleep(QUIET);
    every_event(&webhook.accepted());
}

#[test]
fn the_state_directory_resumes_after_a_restart() {
    let webhook = Webhook::start(200);
    let directory = scratch();
    let state = directory.path().join("state");
    let environment = environment(directory.path(), "sqlite", "");
    let url = webhook.url();
    let state_text = state.to_string_lossy().into_owned();
    let both = format!("{OPENED},{CLOSED}");
    let variables = [
        (URL, url.as_str()),
        (EVENTS, &both),
        (STATE_DIR, &state_text),
    ];
    let (first, _stderr) = listening(serving(&environment, &[], &variables));
    first.open("t1");
    webhook.wait_for(1);
    first.terminate();

    let (second, _stderr) = listening(serving(&environment, &[], &variables));
    second.close("t1");
    webhook.wait_for(2);
    std::thread::sleep(QUIET);
    assert_eq!(
        accepted(&webhook),
        [event(OPENED), event(CLOSED)],
        "{:?}",
        webhook.received()
    );
}

/// The variables of two consumers, `audit` at `audit` and `mirror` at `mirror`, each of every
/// event, the state kept in `state`.
fn two_consumers<'a>(
    audit: &'a str,
    mirror: &'a str,
    state: &'a str,
) -> [(&'static str, &'a str); 6] {
    [
        (CONSUMERS, "audit,mirror"),
        (AUDIT_URL, audit),
        (AUDIT_EVENTS, "*"),
        (MIRROR_URL, mirror),
        (MIRROR_EVENTS, "*"),
        (STATE_DIR, state),
    ]
}

#[test]
fn a_failing_consumer_holds_back_only_itself() {
    let audit = Webhook::start(500);
    let mirror = Webhook::start(200);
    let directory = scratch();
    let environment = environment(directory.path(), "sqlite", "");
    let (audit_url, mirror_url) = (audit.url(), mirror.url());
    let state = directory
        .path()
        .join("state")
        .to_string_lossy()
        .into_owned();
    let (served, _stderr) = listening(serving(
        &environment,
        &[],
        &two_consumers(&audit_url, &mirror_url, &state),
    ));
    served.open("t1");
    served.close("t1");

    every_event(&mirror.wait_for(3));
    audit.wait_for_any();
    assert!(
        audit
            .received()
            .iter()
            .all(|received| received.status == 500),
        "{:?}",
        audit.received()
    );

    audit.answer_with(200);
    audit.wait_for(3);
    std::thread::sleep(QUIET);
    every_event(&audit.accepted());
}

#[test]
fn each_consumer_resumes_after_its_own_position() {
    let audit = Webhook::start(500);
    let mirror = Webhook::start(200);
    let directory = scratch();
    let environment = environment(directory.path(), "sqlite", "");
    let (audit_url, mirror_url) = (audit.url(), mirror.url());
    let state = directory
        .path()
        .join("state")
        .to_string_lossy()
        .into_owned();
    let variables = two_consumers(&audit_url, &mirror_url, &state);
    let (first, _stderr) = listening(serving(&environment, &[], &variables));
    first.open("t1");
    first.close("t1");
    mirror.wait_for(3);
    audit.wait_for_any();
    first.terminate();
    assert!(audit.accepted().is_empty(), "{:?}", audit.received());

    audit.answer_with(200);
    let (_second, _stderr) = listening(serving(&environment, &[], &variables));
    audit.wait_for(3);
    std::thread::sleep(QUIET);
    every_event(&audit.accepted());
    assert_eq!(mirror.received().len(), 3, "{:?}", mirror.received());
}

#[test]
fn the_single_form_and_the_consumer_list_together_exit_2() {
    let directory = scratch();
    let environment = environment(directory.path(), "sqlite", "");
    let (code, stderr) = stopping(serving(
        &environment,
        &[],
        &[
            (URL, "http://127.0.0.1:9/inbox"),
            (EVENTS, OPENED),
            (CONSUMERS, "audit"),
            (AUDIT_URL, "http://127.0.0.1:9/audit"),
            (AUDIT_EVENTS, OPENED),
        ],
    ));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(names(&stderr, CONSUMERS), "{stderr}");
    assert!(names(&stderr, URL), "{stderr}");
}

#[test]
fn a_consumer_without_its_events_exits_2() {
    let directory = scratch();
    let environment = environment(directory.path(), "sqlite", "");
    let (code, stderr) = stopping(serving(
        &environment,
        &[],
        &[
            (CONSUMERS, "audit"),
            (AUDIT_URL, "http://127.0.0.1:9/audit"),
        ],
    ));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(names(&stderr, AUDIT_EVENTS), "{stderr}");
}

#[test]
fn the_single_form_half_set_exits_2() {
    let directory = scratch();
    let environment = environment(directory.path(), "sqlite", "");
    let (code, stderr) = stopping(serving(
        &environment,
        &[],
        &[(URL, "http://127.0.0.1:9/inbox")],
    ));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(names(&stderr, EVENTS), "{stderr}");
    let (code, stderr) = stopping(serving(&environment, &[], &[(EVENTS, OPENED)]));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(names(&stderr, URL), "{stderr}");
}

#[test]
fn the_variables_with_stdin_scenario_or_component_exit_2() {
    let directory = scratch();
    let environment = environment(directory.path(), "sqlite", "");
    let state = directory
        .path()
        .join("state")
        .to_string_lossy()
        .into_owned();
    for mode in [
        &["--stdin"][..],
        &["--scenario", "scenario.yaml"][..],
        &["--component", "board"][..],
    ] {
        for (variables, named) in [
            (
                vec![(URL, "http://127.0.0.1:9/inbox"), (EVENTS, OPENED)],
                URL,
            ),
            (vec![(STATE_DIR, state.as_str())], STATE_DIR),
        ] {
            let (code, stderr) = stopping(run(&environment, mode, &variables));
            assert_eq!(code, Some(2), "{mode:?} {variables:?}: {stderr}");
            assert!(names(&stderr, named), "{mode:?}: {stderr}");
            assert!(stderr.contains(mode[0]), "{mode:?}: {stderr}");
        }
    }
}

#[test]
fn a_document_call_named_like_a_consumer_exits_2() {
    let directory = scratch();
    let environment = environment(
        directory.path(),
        "sqlite",
        &format!(
            "[egress]\n\"{OPENED}\" = \"cloudspec-events\"\n\n[http.cloudspec-events]\n\
             method = \"POST\"\nurl = \"http://127.0.0.1:9/hook\"\ntimeout_ms = 2000\n"
        ),
    );
    let (code, stderr) = stopping(serving(
        &environment,
        &[],
        &[(URL, "http://127.0.0.1:9/inbox"), (EVENTS, OPENED)],
    ));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(stderr.contains("cloudspec-events"), "{stderr}");
}

#[test]
fn the_state_flag_wins_over_the_variable() {
    let directory = scratch();
    let environment = environment(directory.path(), "sqlite", "");
    let (flag, variable) = (directory.path().join("a"), directory.path().join("b"));
    std::fs::create_dir(&variable).expect("the variable's directory");
    let variable_text = variable.to_string_lossy().into_owned();
    let flag_text = flag.to_string_lossy().into_owned();
    let (served, _stderr) = listening(serving(
        &environment,
        &["--state", &flag_text],
        &[(STATE_DIR, &variable_text)],
    ));
    served.open("t1");
    drop(served);
    assert!(flag.join("board.sqlite").is_file(), "--state wins");
    assert!(empty(&variable), "{STATE_DIR} is not used");
}

#[test]
fn a_state_directory_on_a_memory_binding_is_ignored() {
    let directory = scratch();
    let environment = environment(directory.path(), "memory", "");
    let variable = directory.path().join("b");
    let variable_text = variable.to_string_lossy().into_owned();
    let (served, stderr) = listening(serving(&environment, &[], &[(STATE_DIR, &variable_text)]));
    served.open("t1");
    drop(served);
    let stderr = stderr.recv_timeout(STARTUP).expect("stderr is read");
    let line = stderr
        .lines()
        .find(|line| names(line, STATE_DIR))
        .unwrap_or_else(|| panic!("a line names {STATE_DIR}: {stderr}"));
    assert!(line.contains("ignored"), "{line}");
    assert!(
        !line.contains(&variable_text),
        "no value is printed: {line}"
    );
    assert!(empty(&variable), "{STATE_DIR} is not used");
}

#[test]
fn an_event_of_the_document_and_of_a_consumer_reaches_both() {
    let audit = Webhook::start(200);
    let consumer = Webhook::start(200);
    let directory = scratch();
    let environment = environment(
        directory.path(),
        "sqlite",
        &format!(
            "[egress]\n\"{OPENED}\" = \"audit\"\n\n[http.audit]\nmethod = \"POST\"\n\
             url = \"{}\"\ntimeout_ms = 2000\n",
            audit.url()
        ),
    );
    let url = consumer.url();
    let state = directory
        .path()
        .join("state")
        .to_string_lossy()
        .into_owned();
    let (served, _stderr) = listening(serving(
        &environment,
        &[],
        &[(URL, &url), (EVENTS, OPENED), (STATE_DIR, &state)],
    ));
    served.open("t1");
    audit.wait_for(1);
    consumer.wait_for(1);
    std::thread::sleep(QUIET);
    assert_eq!(accepted(&audit), [event(OPENED)], "{:?}", audit.received());
    assert_eq!(
        accepted(&consumer),
        [event(OPENED)],
        "{:?}",
        consumer.received()
    );
}

#[test]
fn an_unpublished_event_exits_3() {
    let directory = scratch();
    let environment = environment(directory.path(), "sqlite", "");
    let (code, stderr) = stopping(serving(
        &environment,
        &[],
        &[
            (URL, "http://127.0.0.1:9/inbox"),
            (EVENTS, "tasks.board.Nothing"),
        ],
    ));
    assert_eq!(code, Some(3), "{stderr}");
    assert!(stderr.contains("tasks.board.Nothing"), "{stderr}");
}

#[test]
fn a_memory_store_exits_3() {
    let directory = scratch();
    let environment = environment(directory.path(), "memory", "");
    let variables = [(URL, "http://127.0.0.1:9/inbox"), (EVENTS, "*")];
    let (code, stderr) = stopping(serving(&environment, &[], &variables));
    assert_eq!(code, Some(3), "{stderr}");
    assert!(stderr.contains("memory"), "{stderr}");

    let state = directory.path().join("b").to_string_lossy().into_owned();
    let mut with_state = variables.to_vec();
    with_state.push((STATE_DIR, &state));
    let (code, stderr) = stopping(serving(&environment, &[], &with_state));
    assert_eq!(code, Some(3), "{stderr}");
    let ignored = stderr
        .lines()
        .position(|line| names(line, STATE_DIR) && line.contains("ignored"))
        .unwrap_or_else(|| panic!("a line names {STATE_DIR} as ignored: {stderr}"));
    let refused = stderr
        .lines()
        .position(|line| line.contains("memory") && !names(line, STATE_DIR))
        .unwrap_or_else(|| panic!("a line refuses the memory store: {stderr}"));
    assert!(ignored < refused, "{stderr}");
}

#[test]
fn an_off_loopback_url_exits_1() {
    let directory = scratch();
    let environment = environment(directory.path(), "sqlite", "");
    let (code, stderr) = stopping(serving(
        &environment,
        &[],
        &[(URL, "http://192.0.2.1/inbox"), (EVENTS, OPENED)],
    ));
    assert_eq!(code, Some(1), "{stderr}");
    assert!(names(&stderr, URL), "{stderr}");
    assert!(stderr.contains("loopback"), "{stderr}");
    assert!(
        !stderr.contains("192.0.2.1"),
        "no value is printed: {stderr}"
    );
}
