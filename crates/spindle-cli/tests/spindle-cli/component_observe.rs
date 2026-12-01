//! `run --component --observe` (`story:component-process-observe`): a component process answers
//! `GET /__spindle/metrics`, `/__spindle/metrics/families`, `/__spindle/requests` and
//! `/__spindle/topology` for the component it runs, on its ingress behind the ingress's guard;
//! `--observe-listen`, for a component reached in process only, is checked before anything
//! listens.
//!
//! The ingress cases launch `grants` of `tests/fixtures/split-view` alone (no peer, no binding,
//! so its link wait never blocks), its link listener and ingress bound here and handed over, as
//! `split_view.rs` launches it; the external-answer case launches `probe` of
//! `tests/fixtures/served-http-cause` the same way. The refusal cases start `notes`, each ending
//! before it binds anything. Every listener binds on loopback, every process a case starts is
//! killed when its launcher or guard drops, and every wait is bounded by [`START_WITHIN`]; no case
//! waits on a fixed sleep.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;
use spindle_target::{Launcher, ProcessLauncher, Running};

use super::front::{Guard, START_WITHIN, TOKEN, artifact, bound, plan, root, spindle};

/// The test runner kills a case at this age (`.config/nextest.toml`).
const KILL: Duration = Duration::from_secs(60);
/// How long the launcher waits for each instance still running when it is dropped.
const DROP_GRACE: Duration = Duration::from_secs(1);
const _: () = assert!(
    START_WITHIN.as_secs() + DROP_GRACE.as_secs() < KILL.as_secs(),
    "each case waits under one deadline and drops at most one instance, below the runner's kill"
);

const SPLIT_VIEW: &str = "crates/spindle-cli/tests/fixtures/split-view";
const SPLIT_VIEW_ENVIRONMENT: &str =
    "crates/spindle-cli/tests/fixtures/split-view/environment.toml";
const HTTP_CAUSE: &str = "crates/spindle-cli/tests/fixtures/served-http-cause";
const NOTES: &str = "crates/spindle-control/tests/fixtures/notes";
const PROCESSES: &str = "examples/environments/laptop-processes.toml";
const FAMILIES: &str = "ess/fixtures/observe/metrics/families.json";

/// One answer: its status, its `Content-Type` and its body.
#[derive(Debug)]
struct Reply {
    status: u16,
    content_type: Option<String>,
    body: String,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|error| panic!("{self:?} is not JSON: {error}"))
    }
}

/// `GET path` on its own connection to `address`, with `Host: <host>` and each of `headers`,
/// answered within `within`.
fn get(
    address: SocketAddr,
    path: &str,
    host: &str,
    headers: &[(&str, &str)],
    within: Duration,
) -> Reply {
    let mut stream = TcpStream::connect(address).expect("the listener takes a connection");
    stream
        .set_read_timeout(Some(within))
        .expect("a read timeout");
    let extra: String = headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n{extra}Content-Length: 0\r\n\r\n"
    )
    .expect("the request is written");
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    let answer = String::from_utf8_lossy(&answer).into_owned();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or(0);
    let content_type = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("content-type")
            .then(|| value.trim().to_owned())
    });
    Reply {
        status,
        content_type,
        body: body.to_owned(),
    }
}

/// The `Host` a guarded listener at `address` takes: `127.0.0.1:<port>`.
fn own_host(address: SocketAddr) -> String {
    format!("127.0.0.1:{}", address.port())
}

/// A scrape of `path` at `address`: the token and the listener's own `Host`.
fn scrape(address: SocketAddr, path: &str, within: Duration) -> Reply {
    let bearer = format!("Bearer {TOKEN}");
    get(
        address,
        path,
        &own_host(address),
        &[("Authorization", &bearer)],
        within,
    )
}

/// `component` of `spec` launched as `run --component` with `flags`, alone, its link listener
/// and ingress bound here and handed over: the instance and its ingress's address.
fn launched(
    launcher: &mut ProcessLauncher,
    spec: &str,
    environment: &str,
    component: &str,
    flags: &[&str],
) -> (Box<dyn Running>, SocketAddr) {
    let (link, link_address) = bound();
    let (ingress, ingress_address) = bound();
    let plan = plan(
        artifact(spec, environment, flags),
        component,
        link_address,
        &[],
        Some(ingress_address),
    );
    launcher.hand(&plan.instance_id, link, Some(ingress));
    let instance = launcher.launch(&plan).expect("the component starts");
    (instance, ingress_address)
}

/// `grants` of `split-view`, launched with `flags`.
fn grants(launcher: &mut ProcessLauncher, flags: &[&str]) -> (Box<dyn Running>, SocketAddr) {
    launched(
        launcher,
        SPLIT_VIEW,
        SPLIT_VIEW_ENVIRONMENT,
        "grants",
        flags,
    )
}

fn console(instance: &dyn Running) -> String {
    std::fs::read_to_string(instance.console()).unwrap_or_default()
}

/// The family names of `ess/fixtures/observe/metrics/families.json`, in its order.
fn fixture_families() -> Vec<String> {
    let text = std::fs::read_to_string(root().join(FAMILIES)).expect("the families fixture reads");
    names(&serde_json::from_str(&text).expect("the families fixture is JSON"))
}

/// The family names of a `spindle.observe.MetricFamilies`, in its order.
fn names(families: &Value) -> Vec<String> {
    families["families"]
        .as_array()
        .unwrap_or_else(|| panic!("no families: {families}"))
        .iter()
        .map(|family| family["name"].as_str().expect("a name").to_owned())
        .collect()
}

/// story:component-process-observe: `grants` with `--observe` answers the four routes on its
/// ingress, each `200`: the metrics in the Prometheus text format, the families of the fixture in
/// its order, a `spindle-requests/1` log and a `spindle-topology/1` graph.
#[test]
fn a_component_answers_the_four_routes_on_its_ingress() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles"));
    let (instance, ingress) = grants(&mut launcher, &["--observe"]);

    let metrics = scrape(ingress, "/__spindle/metrics", left());
    assert_eq!(
        (metrics.status, metrics.content_type.as_deref()),
        (200, Some("text/plain; version=0.0.4")),
        "{metrics:?}\n{}",
        console(instance.as_ref())
    );
    let families = scrape(ingress, "/__spindle/metrics/families", left());
    assert_eq!(families.status, 200, "{families:?}");
    assert_eq!(names(&families.json()), fixture_families(), "{families:?}");
    let requests = scrape(ingress, "/__spindle/requests", left());
    assert_eq!(requests.status, 200, "{requests:?}");
    assert_eq!(
        requests.json()["format"],
        "spindle-requests/1",
        "{requests:?}"
    );
    let topology = scrape(ingress, "/__spindle/topology", left());
    assert_eq!(topology.status, 200, "{topology:?}");
    assert_eq!(
        topology.json()["format"],
        "spindle-topology/1",
        "{topology:?}"
    );
}

/// story:component-process-observe (D1): a scrape passes the ingress's guard first: without the
/// token it is refused `401`, and with the token and a foreign `Host` `403`.
#[test]
fn a_scrape_needs_the_ingress_token() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles"));
    let (instance, ingress) = grants(&mut launcher, &["--observe"]);

    let tokenless = get(
        ingress,
        "/__spindle/metrics",
        &own_host(ingress),
        &[],
        left(),
    );
    assert_eq!(
        tokenless.status,
        401,
        "{tokenless:?}\n{}",
        console(instance.as_ref())
    );
    let bearer = format!("Bearer {TOKEN}");
    let foreign = get(
        ingress,
        "/__spindle/metrics",
        &format!("elsewhere.invalid:{}", ingress.port()),
        &[("Authorization", &bearer)],
        left(),
    );
    assert_eq!(foreign.status, 403, "{foreign:?}");
}

/// story:component-process-observe (D1): on an ingress that trusts a front's caller, a scrape
/// with the token needs the proxy's secret too: without it `403` naming no actor, with it `200`.
#[test]
fn a_trusting_component_needs_the_proxy_secret_for_a_scrape() {
    const SECRET: &str = "component-observe-proxy-secret";
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let secret = dir.path().join("proxy-secret");
    std::fs::write(&secret, format!("{SECRET}\n")).expect("the secret file is written");
    let secret = secret.to_str().expect("a UTF-8 path").to_owned();
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles"));
    let (instance, ingress) = grants(
        &mut launcher,
        &[
            "--observe",
            "--trusted-caller-header",
            "Spindle-Caller",
            "--trusted-caller-secret",
            &secret,
        ],
    );

    let bearer = format!("Bearer {TOKEN}");
    let unproxied = get(
        ingress,
        "/__spindle/metrics",
        &own_host(ingress),
        &[("Authorization", &bearer)],
        left(),
    );
    assert_eq!(
        unproxied.status,
        403,
        "{unproxied:?}\n{}",
        console(instance.as_ref())
    );
    assert_eq!(
        unproxied.json(),
        serde_json::json!({"refused": "not granted", "actor": null}),
        "{unproxied:?}"
    );
    let proxied = get(
        ingress,
        "/__spindle/metrics",
        &own_host(ingress),
        &[("Authorization", &bearer), ("Spindle-Proxy-Secret", SECRET)],
        left(),
    );
    assert_eq!(proxied.status, 200, "{proxied:?}");
}

/// story:component-process-observe: `--observe-requests` and `--observe-series` take effect on a
/// component as on a served run: the scrape names the aggregated mode, and the request log keeps
/// 5 records.
#[test]
fn the_observe_flags_take_effect_on_a_component() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles"));
    let (instance, ingress) = grants(
        &mut launcher,
        &[
            "--observe",
            "--observe-requests",
            "5",
            "--observe-series",
            "aggregated",
        ],
    );

    let metrics = scrape(ingress, "/__spindle/metrics", left());
    assert!(
        metrics.status == 200
            && metrics
                .body
                .lines()
                .any(|line| line == r#"spindle_metrics_series_mode{mode="aggregated"} 1"#),
        "{metrics:?}\n{}",
        console(instance.as_ref())
    );
    let requests = scrape(ingress, "/__spindle/requests", left());
    assert_eq!(requests.status, 200, "{requests:?}");
    assert_eq!(requests.json()["capacity"], 5, "{requests:?}");
}

/// story:component-process-observe (D6): `probe`, answering its cause by default and observed,
/// answers one `Ask` `not-approved` and counts the answer on its ingress's recorder, labelled with
/// the outcome whose cause was asked, `approved`.
#[test]
fn a_component_counts_its_external_answers() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let deadline = Instant::now() + START_WITHIN;
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles"));
    let (instance, ingress) = launched(
        &mut launcher,
        HTTP_CAUSE,
        PROCESSES,
        "probe",
        &["--answer-default", "--observe"],
    );

    let (status, body) = super::split_causes::ask(ingress, Some(TOKEN));
    assert_eq!(
        body["outcome"],
        "not-approved",
        "the default branch answers: {status} {body}\n{}",
        console(instance.as_ref())
    );
    let metrics = scrape(
        ingress,
        "/__spindle/metrics",
        deadline.saturating_duration_since(Instant::now()),
    );
    let counted = r#"spindle_external_causes_total{command="probe.approval.Ask",outcome="approved",source="default"} 1"#;
    assert!(
        metrics.status == 200 && metrics.body.lines().any(|line| line == counted),
        "{counted} among {metrics:?}"
    );
}

/// The exit code, stdout and stderr of `command`, which must end within `within`.
fn finished(mut command: Command, within: Duration) -> (Option<i32>, String, String) {
    let mut child = Guard(
        command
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
    let deadline = Instant::now() + within;
    let status = loop {
        if let Some(status) = child.0.try_wait().expect("the child is observable") {
            break status;
        }
        assert!(
            Instant::now() < deadline,
            "b10x-spindle {:?} did not end within {within:?}",
            command.get_args().collect::<Vec<_>>()
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    let stdout = out.join().expect("stdout is read");
    let stderr = err.join().expect("stderr is read");
    (status.code(), stdout, stderr)
}

/// `run --component <component>` of `notes` with `flags`, `SPINDLE_LISTEN` and `variables`, which
/// must end with exit 1 before it listens, naming each of `named` on stderr.
fn refused(component: &str, flags: &[&str], variables: &[(&str, String)], named: &[&str]) {
    let notes = root().join(NOTES);
    let notes = notes.to_str().expect("a UTF-8 path");
    let environment = root().join(PROCESSES);
    let environment = environment.to_str().expect("a UTF-8 path");
    let mut arguments = vec![
        "run",
        notes,
        "--environment",
        environment,
        "--component",
        component,
    ];
    arguments.extend_from_slice(flags);
    let mut set = vec![("SPINDLE_LISTEN", "127.0.0.1:0".to_owned())];
    set.extend(variables.iter().cloned());
    let (code, stdout, stderr) = finished(spindle(&arguments, &set), START_WITHIN);
    assert_eq!(
        code,
        Some(1),
        "{flags:?}\nstdout: {stdout}\nstderr: {stderr}"
    );
    for name in named {
        assert!(
            stderr.contains(name),
            "{flags:?}: the refusal names {name}: {stderr}"
        );
    }
    assert!(
        !stdout.contains("listening"),
        "{flags:?}: nothing listened: {stdout}"
    );
}

/// The token setting, as `deploy` gives it.
fn token() -> (&'static str, String) {
    ("SPINDLE_SETTING_INGRESS_TOKEN", TOKEN.to_owned())
}

/// story:component-process-observe (D2): `shelf`, reached in process only, with `--observe` and
/// no `--observe-listen`, exits 1 before it listens, naming the flag and the component.
#[test]
fn observe_listen_is_needed_without_an_ingress() {
    refused(
        "shelf",
        &["--observe"],
        &[token()],
        &["--observe-listen", "shelf"],
    );
}

/// story:component-process-observe (D2 C not taken): `pad`, reached over the network, with
/// `--observe-listen` exits 1 before it listens, naming the flag and `pad`'s ingress.
#[test]
fn observe_listen_is_refused_beside_an_ingress() {
    let (_ingress, address) = bound();
    refused(
        "pad",
        &["--observe", "--observe-listen", "127.0.0.1:1"],
        &[
            ("SPINDLE_SETTING_INGRESS", address.to_string()),
            token(),
            ("SPINDLE_PEER_SHELF", "127.0.0.1:9".to_owned()),
        ],
        &["--observe-listen", "pad", "ingress"],
    );
}

/// story:component-process-observe (D2): an `--observe-listen` address off loopback exits 1 before
/// anything listens, naming the address; the token is set, so only the address can fail it.
#[test]
fn observe_listen_off_loopback_is_refused() {
    refused(
        "shelf",
        &["--observe", "--observe-listen", "0.0.0.0:1"],
        &[token()],
        &["--observe-listen", "0.0.0.0:1"],
    );
}

/// story:component-process-observe (D3): `--observe-listen` without the setting `ingress_token`
/// exits 1 before anything listens, naming `SPINDLE_SETTING_INGRESS_TOKEN`.
#[test]
fn observe_listen_needs_the_token_setting() {
    refused(
        "shelf",
        &["--observe", "--observe-listen", "127.0.0.1:1"],
        &[],
        &["SPINDLE_SETTING_INGRESS_TOKEN"],
    );
}

/// story:component-process-observe, adversary round 1 F4: `shelf` with `--observe-listen
/// 127.0.0.1:0` names the address its observe listener bound in its listening line, as
/// `"observing"`, and that address is the listener: a scrape there without the token answers
/// `401`. The system chooses the port, so no port is picked and let go; `shelf` waits for `pad`'s
/// link meanwhile, and its guard answers.
#[test]
fn the_listening_line_names_the_observe_address() {
    let notes = root().join(NOTES);
    let environment = root().join(PROCESSES);
    let mut child = Guard(
        spindle(
            &[
                "run",
                notes.to_str().expect("a UTF-8 path"),
                "--environment",
                environment.to_str().expect("a UTF-8 path"),
                "--component",
                "shelf",
                "--observe",
                "--observe-listen",
                "127.0.0.1:0",
            ],
            &[("SPINDLE_LISTEN", "127.0.0.1:0".to_owned()), token()],
        )
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("b10x-spindle starts"),
    );
    let deadline = Instant::now() + START_WITHIN;
    let stdout = child.0.stdout.take().expect("stdout is piped");
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = std::io::BufRead::read_line(&mut std::io::BufReader::new(stdout), &mut line);
        let _ = sender.send(line);
    });
    let line = receiver
        .recv_timeout(START_WITHIN)
        .unwrap_or_else(|error| panic!("shelf printed no line: {error}"));
    let listening: Value =
        serde_json::from_str(&line).unwrap_or_else(|error| panic!("{line:?}: {error}"));
    let observing: SocketAddr = listening["observing"]
        .as_str()
        .and_then(|address| address.parse().ok())
        .unwrap_or_else(|| panic!("the listening line names no observe address: {listening}"));
    assert!(
        observing.ip().is_loopback() && observing.port() != 0,
        "the bound address, not the one asked for: {listening}"
    );
    let tokenless = get(
        observing,
        "/__spindle/metrics",
        &own_host(observing),
        &[],
        deadline.saturating_duration_since(Instant::now()),
    );
    assert_eq!(tokenless.status, 401, "{tokenless:?}");
}
