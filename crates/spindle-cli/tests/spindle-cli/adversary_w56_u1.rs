//! Adversary round 1 of `story:cross-component-view-refused` (wave 56, U1): the start lines and
//! relays the unit's own cases do not drive.
//!
//! - `catalogue`, which owns no view, prints no `not served` line at start.
//! - `grants` trusting a front's caller (`--trusted-caller-header`, `--trusted-caller-secret`)
//!   builds its surface on the other arm of the component's ingress; it names the same two views.
//! - A front proving callers (`--trusted-caller-header`, `--front-secret`) builds its surface on
//!   another arm of the front's; it names the two views at start.
//! - The front relays `LiveGrants`, the filter-path view, byte for byte as `grants` answers it.
//!
//! The fixture is the story's `split-view`. Every listener binds on loopback, every process is
//! killed when its guard drops, and every wait is bounded by [`START_WITHIN`].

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
const GRANTS: &str = "access.grants.Grants";
const LIVE_GRANTS: &str = "access.grants.LiveGrants";
const HOLDERS: &str = "access.grants.Holders";
const ISSUE: &str = "access.grants.IssueGrant";

fn across(view: &str) -> String {
    format!(
        "unsupported: view {view} reads access.resources.Resource, owned by component catalogue, \
         which runs in another process"
    )
}

fn not_served(view: &str) -> String {
    let (method, path) = route(SPEC, "grants", view, &json!({}));
    format!(
        "b10x-spindle: not served: view `{view}` at {method} {path}: {}",
        across(view)
    )
}

fn refused_lines() -> Vec<String> {
    let mut lines = vec![not_served(GRANTS), not_served(LIVE_GRANTS)];
    lines.sort();
    lines
}

fn not_served_lines<'a>(lines: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    let mut named: Vec<String> = lines
        .into_iter()
        .filter(|line| line.contains("not served"))
        .cloned()
        .collect();
    named.sort();
    named
}

fn scratch() -> tempfile::TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory")
}

fn secret_file(dir: &std::path::Path, name: &str, secret: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, format!("{secret}\n")).expect("the secret file");
    path.display().to_string()
}

/// `component` as `run --component` with `flags`, once it printed its listening line: the
/// instance, its ingress, and the lines it wrote before that line.
struct Component {
    _instance: Box<dyn Running>,
    ingress: SocketAddr,
    before: Vec<String>,
}

fn component(
    launcher: &mut ProcessLauncher,
    name: &str,
    flags: &[&str],
    within: Duration,
) -> Component {
    let (link, link_address) = bound();
    let (ingress_listener, ingress) = bound();
    let plan: LaunchPlan = plan(
        artifact(SPEC, ENVIRONMENT, flags),
        name,
        link_address,
        &[],
        Some(ingress),
    );
    launcher.hand(&plan.instance_id, link, Some(ingress_listener));
    let mut instance = launcher.launch(&plan).expect("the component starts");
    let deadline = Instant::now() + within;
    loop {
        let console = std::fs::read_to_string(instance.console()).unwrap_or_default();
        let lines: Vec<String> = console.lines().map(str::to_owned).collect();
        if let Some(at) = lines
            .iter()
            .position(|line| line.contains("\"listening\":"))
        {
            return Component {
                _instance: instance,
                ingress,
                before: lines[..at].to_vec(),
            };
        }
        let ended = instance.wait(Duration::ZERO).expect("observable");
        assert!(
            ended.is_none() && Instant::now() < deadline,
            "{name} printed no listening line within {within:?} ({ended:?}):\n{console}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A process with stdout and stderr on one pipe, once it printed its listening line.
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

fn front(grants: SocketAddr, flags: &[&str], within: Duration) -> Started {
    let mut arguments = vec!["run", SPEC, "--environment", ENVIRONMENT, "--front"];
    arguments.extend_from_slice(flags);
    started(
        spindle(
            &arguments,
            &[
                ("SPINDLE_INGRESS_OF_GRANTS", grants.to_string()),
                ("SPINDLE_INGRESS_OF_CATALOGUE", dead_address().to_string()),
                ("SPINDLE_SETTING_INGRESS_TOKEN", TOKEN.to_owned()),
            ],
        ),
        within,
    )
}

fn read(address: SocketAddr, view: &str, token: bool, within: Duration) -> Answered {
    let (method, path) = route(SPEC, "grants", view, &json!({}));
    let bearer = format!("Bearer {TOKEN}");
    let headers: Vec<(&str, &str)> = if token {
        vec![("Authorization", bearer.as_str())]
    } else {
        Vec::new()
    };
    request(address, (&method, &path), &headers, None, within)
}

/// Start-line exactness: `catalogue` owns no view, and prints no `not served` line before it
/// listens.
#[test]
fn adversary_w56_u1_catalogue_names_no_view_at_start() {
    let dir = scratch();
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles")).with_grace(STOP_GRACE);
    let catalogue = component(&mut launcher, "catalogue", &[], START_WITHIN);
    assert_eq!(
        not_served_lines(&catalogue.before),
        Vec::<String>::new(),
        "{:#?}",
        catalogue.before
    );
}

/// D3 on the trusting arm of the component's ingress: `grants` trusting its front's caller prints
/// the same two lines, and no other `not served` line.
#[test]
fn adversary_w56_u1_a_component_trusting_its_front_names_the_view() {
    let dir = scratch();
    let secret = secret_file(dir.path(), "front", "adversary-front-secret");
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles")).with_grace(STOP_GRACE);
    let grants = component(
        &mut launcher,
        "grants",
        &[
            "--trusted-caller-header",
            "Spindle-Caller",
            "--trusted-caller-secret",
            &secret,
        ],
        START_WITHIN,
    );
    assert_eq!(
        not_served_lines(&grants.before),
        refused_lines(),
        "{:#?}",
        grants.before
    );
}

/// D2 on the proving arm of the front's surface: the front names the two views at start, and
/// not `Holders`. (Its `GET /api/served` answers `403` to a request without a proof, so the start
/// lines are what this case reads.)
#[test]
fn adversary_w56_u1_a_proving_front_names_the_view() {
    let dir = scratch();
    let client = secret_file(dir.path(), "client", "adversary-client-secret");
    let to_component = secret_file(dir.path(), "front", "adversary-front-secret");
    let fronted = front(
        dead_address(),
        &[
            "--trusted-caller-header",
            "X-Caller",
            "--trusted-caller-secret",
            &client,
            "--front-secret",
            &to_component,
        ],
        START_WITHIN,
    );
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
}

/// D2 for the filter-path view: `LiveGrants` read through the front answers what `grants`
/// answers, `501` with the story's text, on an empty store and after a grant on a resource.
#[test]
fn adversary_w56_u1_the_front_relays_the_filter_path_refusal() {
    let dir = scratch();
    let mut launcher = ProcessLauncher::new(dir.path().join("consoles")).with_grace(STOP_GRACE);
    let deadline = Instant::now() + START_WITHIN;
    let left = || deadline.saturating_duration_since(Instant::now());
    let grants = component(&mut launcher, "grants", &[], left());
    let fronted = front(grants.ingress, &[], left());
    let compare = |label: &str| {
        let direct = read(grants.ingress, LIVE_GRANTS, true, left());
        let through = read(fronted.address, LIVE_GRANTS, false, left());
        assert_eq!(
            (direct.status, direct.json()),
            (501, json!({"refused": across(LIVE_GRANTS)})),
            "{label}: {direct:?}"
        );
        assert_eq!(
            (through.status, &through.body),
            (direct.status, &direct.body),
            "{label}: the front relays grants' answer"
        );
    };
    compare("an empty store");
    let input = json!({"grant_id": "g2", "holder": "ada", "resource_id": "r1"});
    let (method, path) = route(SPEC, "grants", ISSUE, &input);
    let bearer = format!("Bearer {TOKEN}");
    let body = input.to_string();
    let issued = request(
        grants.ingress,
        (&method, &path),
        &[
            ("Authorization", bearer.as_str()),
            ("Content-Type", "application/json"),
        ],
        Some(&body),
        left(),
    );
    assert!((200..300).contains(&issued.status), "{issued:?}");
    compare("after g2");
}
