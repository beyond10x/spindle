//! A view that reads an entity owned by a component in another process
//! (`story:cross-component-view-refused`): `run --component` names it at start and answers its
//! route `501` with the host's refusal, whatever the store holds; `run --front` names it at start
//! and in `GET /api/served`, and relays the component's answer; `admit --component` names it.
//!
//! The fixture `tests/fixtures/split-view` declares `catalogue`, which owns resources, and
//! `grants`, which owns grants, each naming a resource or none, both reached over the network:
//! `access.grants.Grants` reads each grant's resource's name (a related field), `LiveGrants`
//! keeps the grants whose resource is active (a filter path), and `Holders` reads the grants
//! alone.
//!
//! Every listener binds on loopback, every process a case starts is killed when its guard drops,
//! and every wait is bounded by [`START_WITHIN`]; no case waits on a fixed sleep.

use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use spindle_target::{LaunchPlan, Launcher, ProcessLauncher, Running};

use super::front::{
    Answered, Guard, START_WITHIN, STOP_GRACE, TOKEN, artifact, bound, dead_address, plan, request,
    route, spindle,
};

const SPEC: &str = "crates/spindle-cli/tests/fixtures/split-view";
const ENVIRONMENT: &str = "crates/spindle-cli/tests/fixtures/split-view/environment.toml";
const GRANTS_COMPONENT: &str = "grants";
const GRANTS: &str = "access.grants.Grants";
const LIVE_GRANTS: &str = "access.grants.LiveGrants";
const HOLDERS: &str = "access.grants.Holders";
const ISSUE: &str = "access.grants.IssueGrant";
const ADD: &str = "access.resources.AddResource";

/// The host's refusal of `view`, which reads the catalogue's resources.
fn across(view: &str) -> String {
    format!(
        "unsupported: view {view} reads access.resources.Resource, owned by component catalogue, \
         which runs in another process"
    )
}

/// The line naming `view` as not served, as a component, the front and `admit` print it.
fn not_served(view: &str) -> String {
    let (method, path) = route(SPEC, GRANTS_COMPONENT, view, &json!({}));
    format!(
        "b10x-spindle: not served: view `{view}` at {method} {path}: {}",
        across(view)
    )
}

/// The lines of `lines` that name an operation as not served, sorted.
fn not_served_lines<'a>(lines: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    let mut named: Vec<String> = lines
        .into_iter()
        .filter(|line| line.contains("not served"))
        .cloned()
        .collect();
    named.sort();
    named
}

/// The two lines every case expects for `Grants` and `LiveGrants`, sorted.
fn refused_lines() -> Vec<String> {
    let mut lines = vec![not_served(GRANTS), not_served(LIVE_GRANTS)];
    lines.sort();
    lines
}

/// A request for `operation` of `component` with `input` (its JSON body, none for a view) to
/// `address`, with the component's ingress token where `token`.
fn operation(
    address: SocketAddr,
    component: &str,
    name: &str,
    input: &Value,
    token: bool,
    within: Duration,
) -> Answered {
    let (method, path) = route(SPEC, component, name, input);
    let body = (method != "GET").then(|| input.to_string());
    let bearer = format!("Bearer {TOKEN}");
    let mut headers = Vec::new();
    if token {
        headers.push(("Authorization", bearer.as_str()));
    }
    if body.is_some() {
        headers.push(("Content-Type", "application/json"));
    }
    request(address, (&method, &path), &headers, body.as_deref(), within)
}

/// `grants` as `run --component`, its link listener and ingress bound here and handed over,
/// once it printed its listening line: the instance, its ingress's address, and the lines it
/// wrote before that line, stdout and stderr in the order written.
struct Component {
    instance: Box<dyn Running>,
    ingress: SocketAddr,
    before: Vec<String>,
}

fn grants(launcher: &mut ProcessLauncher, within: Duration) -> Component {
    let (link, link_address) = bound();
    let (ingress_listener, ingress) = bound();
    let plan: LaunchPlan = plan(
        artifact(SPEC, ENVIRONMENT, &[]),
        GRANTS_COMPONENT,
        link_address,
        &[],
        Some(ingress),
    );
    launcher.hand(&plan.instance_id, link, Some(ingress_listener));
    let mut instance = launcher.launch(&plan).expect("grants starts");
    let deadline = Instant::now() + within;
    loop {
        let console = std::fs::read_to_string(instance.console()).unwrap_or_default();
        let lines: Vec<String> = console.lines().map(str::to_owned).collect();
        if let Some(at) = lines
            .iter()
            .position(|line| line.contains("\"listening\":"))
        {
            let before = lines[..at].to_vec();
            return Component {
                instance,
                ingress,
                before,
            };
        }
        let ended = instance.wait(Duration::ZERO).expect("observable");
        assert!(
            ended.is_none() && Instant::now() < deadline,
            "grants printed no listening line within {within:?} ({ended:?}):\n{console}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A process started with stdout and stderr on one pipe, once it printed its listening line:
/// the address it names, and the lines it wrote before that line, in the order written.
struct Started {
    _child: Guard,
    address: SocketAddr,
    before: Vec<String>,
}

fn started(mut command: Command, within: Duration) -> Started {
    let (reader, writer) = std::io::pipe().expect("a pipe");
    let child = Guard(
        command
            .stdin(Stdio::null())
            .stdout(writer.try_clone().expect("the pipe's writing end"))
            .stderr(writer)
            .spawn()
            .expect("b10x-spindle starts"),
    );
    // The command holds the pipe's writing ends; the reader sees the end once the child ends.
    drop(command);
    let (lines, received) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(reader).lines() {
            if lines.send(line).is_err() {
                break;
            }
        }
    });
    let deadline = Instant::now() + within;
    let mut before = Vec::new();
    loop {
        let line = received
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .ok()
            .and_then(Result::ok)
            .unwrap_or_else(|| panic!("no listening line within {within:?}: {before:#?}"));
        let address = serde_json::from_str::<Value>(&line)
            .ok()
            .and_then(|ready| ready["listening"].as_str().map(str::to_owned));
        if let Some(address) = address {
            return Started {
                _child: child,
                address: address.parse().expect("the listening address"),
                before,
            };
        }
        before.push(line);
    }
}

/// `run --front` over both components of the fixture, `grants` at `grants` and `catalogue` at
/// `catalogue`.
fn front(grants: SocketAddr, catalogue: SocketAddr, within: Duration) -> Started {
    started(
        spindle(
            &["run", SPEC, "--environment", ENVIRONMENT, "--front"],
            &[
                ("SPINDLE_INGRESS_OF_GRANTS", grants.to_string()),
                ("SPINDLE_INGRESS_OF_CATALOGUE", catalogue.to_string()),
                ("SPINDLE_SETTING_INGRESS_TOKEN", TOKEN.to_owned()),
            ],
        ),
        within,
    )
}

fn launcher(dir: &tempfile::TempDir) -> ProcessLauncher {
    ProcessLauncher::new(dir.path().join("consoles")).with_grace(STOP_GRACE)
}

fn scratch() -> tempfile::TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory")
}

/// D3 B: `grants` prints one `not served` line for each view that reads the catalogue, and no
/// other, before its listening line.
#[test]
fn a_view_across_processes_is_named_at_start() {
    let dir = scratch();
    let mut launcher = launcher(&dir);
    let grants = grants(&mut launcher, START_WITHIN);
    assert_eq!(
        not_served_lines(&grants.before),
        refused_lines(),
        "{:#?}",
        grants.before
    );
}

/// D1: the view's route answers `501` with the refusal on an empty store, and after a grant
/// naming a resource no store here holds.
#[test]
fn the_refused_view_answers_501() {
    let dir = scratch();
    let mut launcher = launcher(&dir);
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let grants = grants(&mut launcher, left());
    let refused = json!({"refused": across(GRANTS)});
    let empty = operation(
        grants.ingress,
        GRANTS_COMPONENT,
        GRANTS,
        &json!({}),
        true,
        left(),
    );
    assert_eq!(
        (empty.status, empty.json()),
        (501, refused.clone()),
        "{empty:?}"
    );
    let issued = operation(
        grants.ingress,
        GRANTS_COMPONENT,
        ISSUE,
        &json!({"grant_id": "g2", "holder": "ada", "resource_id": "r1"}),
        true,
        left(),
    );
    assert!((200..300).contains(&issued.status), "{issued:?}");
    let named = operation(
        grants.ingress,
        GRANTS_COMPONENT,
        GRANTS,
        &json!({}),
        true,
        left(),
    );
    assert_eq!((named.status, named.json()), (501, refused), "{named:?}");
}

/// D2: a read of the view through the front answers the component's status and body bytes.
#[test]
fn the_front_passes_the_refusal_on() {
    let dir = scratch();
    let mut launcher = launcher(&dir);
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let grants = grants(&mut launcher, left());
    let fronted = front(grants.ingress, dead_address(), left());
    let read = |label: &str| {
        let direct = operation(
            grants.ingress,
            GRANTS_COMPONENT,
            GRANTS,
            &json!({}),
            true,
            left(),
        );
        let through = operation(
            fronted.address,
            GRANTS_COMPONENT,
            GRANTS,
            &json!({}),
            false,
            left(),
        );
        assert_eq!(direct.status, 501, "{label}: {direct:?}");
        assert_eq!(
            direct.json(),
            json!({"refused": across(GRANTS)}),
            "{label}: {direct:?}"
        );
        assert_eq!(
            (through.status, &through.body),
            (direct.status, &direct.body),
            "{label}: the front relays the component's answer"
        );
    };
    read("an empty store");
    let issued = operation(
        grants.ingress,
        GRANTS_COMPONENT,
        ISSUE,
        &json!({"grant_id": "g2", "holder": "ada", "resource_id": "r1"}),
        true,
        left(),
    );
    assert!((200..300).contains(&issued.status), "{issued:?}");
    read("after g2");
}

/// D2: the front names the two views at start and in `GET /api/served`.
#[test]
fn the_front_names_the_refused_view() {
    let fronted = front(dead_address(), dead_address(), START_WITHIN);
    assert_eq!(
        not_served_lines(fronted.before.iter().filter(|line| line.contains("view `"))),
        refused_lines(),
        "{:#?}",
        fronted.before
    );
    assert!(
        !fronted.before.iter().any(|line| line.contains(HOLDERS)),
        "{:#?}",
        fronted.before
    );
    let served = request(
        fronted.address,
        ("GET", "/api/served"),
        &[],
        None,
        START_WITHIN,
    );
    assert_eq!(served.status, 200, "{served:?}");
    let row = |name: &str| -> Value {
        served.json()["operations"]
            .as_array()
            .expect("operations")
            .iter()
            .find(|row| row["name"] == json!(name))
            .unwrap_or_else(|| panic!("a row for {name}: {served:?}"))
            .clone()
    };
    for view in [GRANTS, LIVE_GRANTS] {
        let row = row(view);
        assert_eq!(row["served"], json!(false), "{row}");
        assert_eq!(row["reason"], json!(across(view)), "{row}");
    }
    let holders = row(HOLDERS);
    assert_eq!(holders["served"], json!(true), "{holders}");
}

/// The lines `admit` writes on stderr for the fixture, with `flags` added.
fn admitted(flags: &[&str]) -> Vec<String> {
    let mut arguments = vec!["admit", SPEC, "--environment", ENVIRONMENT];
    arguments.extend_from_slice(flags);
    let output = spindle(&arguments, &[])
        .stdin(Stdio::null())
        .output()
        .expect("admit runs");
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn admit_names_the_view_for_a_component() {
    let lines = admitted(&["--component", GRANTS_COMPONENT]);
    assert_eq!(not_served_lines(&lines), refused_lines(), "{lines:#?}");
}

/// Guard: `admit` of every component reads each view in one process, and names none.
#[test]
fn admit_without_a_component_names_no_view() {
    let lines = admitted(&[]);
    for view in [GRANTS, LIVE_GRANTS, HOLDERS] {
        assert!(
            !lines
                .iter()
                .any(|line| line.contains("not served") && line.contains(view)),
            "{view}: {lines:#?}"
        );
    }
}

/// Guard: after its start lines `grants` listens and runs its command.
#[test]
fn a_refused_view_does_not_stop_the_process() {
    let dir = scratch();
    let mut launcher = launcher(&dir);
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let mut grants = grants(&mut launcher, left());
    let issued = operation(
        grants.ingress,
        GRANTS_COMPONENT,
        ISSUE,
        &json!({"grant_id": "g1", "holder": "ada", "resource_id": null}),
        true,
        left(),
    );
    // The status ESS derives for `IssueGrant`'s route, which declares none.
    assert_eq!(issued.status, 202, "{issued:?}");
    assert!(
        grants
            .instance
            .wait(Duration::ZERO)
            .expect("observable")
            .is_none(),
        "grants still runs"
    );
}

/// Guard: a view that reads only the grants answers at `grants`' ingress and through the front.
#[test]
fn a_local_view_is_served() {
    let dir = scratch();
    let mut launcher = launcher(&dir);
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let grants = grants(&mut launcher, left());
    let fronted = front(grants.ingress, dead_address(), left());
    let issued = operation(
        grants.ingress,
        GRANTS_COMPONENT,
        ISSUE,
        &json!({"grant_id": "g1", "holder": "ada", "resource_id": null}),
        true,
        left(),
    );
    assert!((200..300).contains(&issued.status), "{issued:?}");
    let rows = json!({"rows": [{"grant_id": "g1", "holder": "ada"}]});
    for (label, address, token) in [
        ("grants", grants.ingress, true),
        ("the front", fronted.address, false),
    ] {
        let read = operation(
            address,
            GRANTS_COMPONENT,
            HOLDERS,
            &json!({}),
            token,
            left(),
        );
        assert_eq!(
            (read.status, read.json()),
            (200, rows.clone()),
            "{label}: {read:?}"
        );
    }
}

/// Guard: a served `run` of both components in one process reads the view across them.
#[test]
fn one_process_serves_the_view_across_components() {
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let served = started(
        spindle(&["run", SPEC, "--environment", ENVIRONMENT], &[]),
        left(),
    );
    let added = operation(
        served.address,
        "catalogue",
        ADD,
        &json!({"resource_id": "r1", "name": "lamp"}),
        false,
        left(),
    );
    assert!((200..300).contains(&added.status), "{added:?}");
    let issued = operation(
        served.address,
        GRANTS_COMPONENT,
        ISSUE,
        &json!({"grant_id": "g2", "holder": "ada", "resource_id": "r1"}),
        false,
        left(),
    );
    assert!((200..300).contains(&issued.status), "{issued:?}");
    let read = operation(
        served.address,
        GRANTS_COMPONENT,
        GRANTS,
        &json!({}),
        false,
        left(),
    );
    assert_eq!(read.status, 200, "{read:?}");
    assert_eq!(
        read.json(),
        json!({"rows": [{"grant_id": "g2", "holder": "ada", "resource_name": "lamp"}]}),
        "{read:?}"
    );
}
