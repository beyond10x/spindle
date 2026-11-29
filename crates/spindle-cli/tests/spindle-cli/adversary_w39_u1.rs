//! Adversary pass on wave 39 U1 (`story:process-tests-hold-their-ports`): the bounds the unit
//! lowered under the runner's kill, and the structural cases that guard the held ports.
//!
//! No case here starts a process or opens a port: the bounds are checked against the match the
//! rally example plays on a manual clock, and the guards against the two files' own text.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Map, Value, json};
use spindle_capability::Environment;
use spindle_host::{Host, ManualClock};

const PROCESSES: &str = include_str!("processes.rs");
const PROCESSES2: &str = include_str!("adversary_processes2.rs");

/// `MATCH_WITHIN` of both files since the unit (`processes.rs:34`, `adversary_processes2.rs:36`).
const MATCH_WITHIN: Duration = Duration::from_secs(40);
/// The rally table ticks once a second of match time (`examples/rally/ess/components.yaml:52`).
const TICK: Duration = Duration::from_secs(1);

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the repository root")
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        other => panic!("not an object: {other}"),
    }
}

/// How many ticks the match to `target_score` takes, played in one process on a manual clock.
fn ticks_to_win(target_score: u32) -> u32 {
    let spec = root().join("examples/rally/ess");
    let loaded = spindle_spec::load(&spec).expect("rally compiles");
    let text = std::fs::read_to_string(root().join("examples/environments/laptop.toml"))
        .expect("laptop.toml");
    let laptop = Environment::parse(&text).expect("an environment");
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let clock = Arc::new(ManualClock::new());
    let mut host = Host::new(loaded.ir, &laptop, clock.clone(), state.path()).expect("admitted");
    host.submit(
        "rally.table.OpenMatch",
        object(json!({"match_id": "rally", "target_score": target_score})),
    )
    .expect("the match opens");
    host.start("tick", object(json!({"match_id": "rally"})))
        .expect("the tick starts");
    for tick in 1..=20_000 {
        clock.advance(TICK);
        host.advance().expect("the host advances");
        let view = host
            .view("rally.table.MatchState", &json!("rally"))
            .expect("the view answers")
            .expect("the match exists");
        if view.get("winner").is_some() {
            return tick;
        }
    }
    panic!("no winner in 20000 ticks");
}

/// The real time the clock alone needs for a match to `target_score` at `speed`.
fn clock_time(target_score: u32, speed: u32) -> Duration {
    TICK * ticks_to_win(target_score) / speed
}

/// The slow-clock case plays a match to 1 at `--speed 10` and waits `MATCH_WITHIN` for it. The
/// clock alone must leave the case at least half the bound for start, links and a loaded host;
/// before the unit the bound was 180 s.
#[test]
fn the_slow_clock_match_leaves_half_its_bound_for_a_loaded_host() {
    let needed = clock_time(1, 10);
    assert!(
        needed * 2 <= MATCH_WITHIN,
        "a match to 1 at --speed 10 needs {needed:?} of clock alone; MATCH_WITHIN is \
         {MATCH_WITHIN:?}, so a host running at half speed fails a correct match"
    );
}

/// The same for the three-process match of `processes.rs` at `--speed 50`.
#[test]
fn the_three_process_match_leaves_half_its_bound_for_a_loaded_host() {
    let needed = clock_time(1, 50);
    assert!(
        needed * 2 <= MATCH_WITHIN,
        "a match to 1 at --speed 50 needs {needed:?} of clock alone; MATCH_WITHIN is \
         {MATCH_WITHIN:?}"
    );
}

/// The names of the cases the unit's structural tests find: the text after each `#[test]\nfn `.
fn scanned(source: &str) -> Vec<&str> {
    source
        .split("#[test]\nfn ")
        .skip(1)
        .map(|case| case.split_once('(').expect("a case's name").0)
        .collect()
}

/// Every `#[test]` of a file is followed by its `fn`, so the unit's scan sees every case: a case
/// with a second attribute (`#[test]\n#[ignore]\nfn`) is invisible to it, and may launch outside
/// `CASES` or ask for no ports at all.
fn every_case_is_scanned(source: &str) -> Result<(), String> {
    let tests = source
        .lines()
        .filter(|line| line.trim() == "#[test]")
        .count();
    let seen = scanned(source).len();
    if tests == seen {
        Ok(())
    } else {
        Err(format!("{tests} #[test] attributes, {seen} cases scanned"))
    }
}

/// A port is held only while the `Ports` that holds it lives: every call of `ports(` outside its
/// definition binds the result to a name, never indexes a temporary that drops at the `;`.
fn every_ports_call_is_bound(source: &str) -> Result<(), String> {
    let mut rest = source;
    while let Some(at) = rest.find("ports(") {
        let before = &rest[..at];
        let statement = before.rsplit(['\n', ';', '{']).next().unwrap_or_default();
        let defined = before.ends_with("fn ");
        let word = before
            .chars()
            .last()
            .is_some_and(|c| c.is_alphanumeric() || c == '_');
        if !defined && !word && !statement.trim_start().starts_with("let ports = ") {
            let line = source[..source.len() - rest.len() + at].lines().count();
            return Err(format!(
                "line {line}: `ports(` is not bound by `let ports =`"
            ));
        }
        rest = &rest[at + "ports(".len()..];
    }
    // `three` hands its `Ports` back first: a caller that binds it to `_` drops it at once.
    for (at, _) in source.match_indices(" three(") {
        let before = &source[..at];
        if before.ends_with("fn") {
            continue;
        }
        let statement = before.rsplit(['\n', ';', '{']).next().unwrap_or_default();
        let named = statement.trim_start().starts_with("let (_ports,")
            || statement.trim_start().starts_with("let (ports,");
        if !named {
            let line = before.lines().count();
            return Err(format!("line {line}: the ports `three` holds are not kept"));
        }
    }
    Ok(())
}

/// A case of `processes.rs` that builds a launch plan hands a child a port, so it is in `CASES`;
/// `.launch(` is not the only way a case reaches the launcher (`plan(` is the helper every launch
/// of the file goes through).
fn every_plan_is_a_listed_case(source: &str) -> Result<(), String> {
    let listed = source
        .split_once("const CASES")
        .and_then(|(_, rest)| rest.split_once("];"))
        .map(|(list, _)| list)
        .expect("CASES");
    for case in source.split("#[test]\nfn ").skip(1) {
        let (name, body) = case.split_once('(').expect("a case's name");
        let body = body.split("\n}\n").next().expect("a case's body");
        let hands = body.contains("plan(") || body.contains("SPINDLE_LISTEN\",");
        if hands && !listed.contains(&format!("\"{name}\"")) {
            return Err(format!("{name} hands a child a port and is not in CASES"));
        }
    }
    Ok(())
}

#[test]
fn every_case_of_the_two_files_is_seen_by_their_scans() {
    for (file, source) in [
        ("processes.rs", PROCESSES),
        ("adversary_processes2.rs", PROCESSES2),
    ] {
        every_case_is_scanned(source).unwrap_or_else(|error| panic!("{file}: {error}"));
    }
    let hidden = "\n#[test]\n#[ignore]\nfn a_hidden_case() {\n    let _ = plan(\"x\", \
                  free_addresses(1)[0], Vec::new());\n}\n";
    for source in [PROCESSES, PROCESSES2] {
        let mutant = format!("{source}{hidden}");
        assert!(
            !scanned(&mutant).contains(&"a_hidden_case"),
            "the unit's scan sees a case with a second attribute"
        );
        assert!(
            every_case_is_scanned(&mutant).is_err(),
            "this guard refuses a case the unit's scan does not see"
        );
    }
}

#[test]
fn every_case_holds_its_ports_until_it_ends() {
    for (file, source) in [
        ("processes.rs", PROCESSES),
        ("adversary_processes2.rs", PROCESSES2),
    ] {
        every_ports_call_is_bound(source).unwrap_or_else(|error| panic!("{file}: {error}"));
    }
    let held = "    let ports = ports(\"a_component_process_without_its_peers_is_refused\", 1);\n    \
                let listen = ports.addresses[0];";
    assert!(PROCESSES.contains(held), "the refusal case holds its port");
    let dropped = "    let listen = ports(\"a_component_process_without_its_peers_is_refused\", \
                   1).addresses[0];";
    let mutant = PROCESSES.replace(held, dropped);
    let name = "\"a_component_process_without_its_peers_is_refused\"";
    let body = mutant
        .split("#[test]\nfn a_component_process_without_its_peers_is_refused(")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .expect("the refusal case");
    assert!(
        body.contains(name) && body.contains(".launch("),
        "the unit's structural test passes the mutant: the case still names itself and is listed"
    );
    assert!(
        every_ports_call_is_bound(&mutant).is_err(),
        "this guard refuses a port dropped at the end of its statement"
    );
    let kept = "let (_ports, mut table, _west, _east) = three(";
    assert!(
        PROCESSES2.contains(kept),
        "the slow-clock case keeps its ports"
    );
    let mutant = PROCESSES2.replace(kept, "let (_, mut table, _west, _east) = three(");
    assert!(
        every_ports_call_is_bound(&mutant).is_err(),
        "this guard refuses ports `three` hands back and the caller drops at once"
    );
}

#[test]
fn every_case_of_processes_rs_that_builds_a_plan_is_listed() {
    every_plan_is_a_listed_case(PROCESSES).unwrap_or_else(|error| panic!("{error}"));
    let helper = "\n#[test]\nfn a_case_through_a_helper() {\n    let _ = start(plan(\"rally-table\", \
                  \"127.0.0.1:1\".parse().unwrap(), Vec::new()));\n}\n";
    let mutant = format!("{PROCESSES}{helper}");
    let body = mutant
        .split("#[test]\nfn a_case_through_a_helper(")
        .nth(1)
        .expect("the added case");
    assert!(
        !body.contains(".launch("),
        "the unit's structural test looks only for `.launch(`, so it passes this case"
    );
    assert!(
        every_plan_is_a_listed_case(&mutant).is_err(),
        "this guard refuses a case that builds a plan and is not listed"
    );
}
