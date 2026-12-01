//! Adversary cases for `story:control-process-metrics` (wave 43, unit U1): what the control
//! process of `deploy` writes at `GET /__spindle/metrics` from its instances' frames.
//!
//! The deploying case launches this test binary itself as each instance (`fake_instance`, ignored
//! unless the control process runs it), so a case decides exactly which frames reach the control
//! process, over which connection and in which order. The frames are sent from the launched
//! process, so they pass the control process's process-group check as an instance's own do.
//! The other cases call `spindle_ingress::deployment_exposition` directly.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use spindle_control::{Control, Options, PlacementDocument};
use spindle_target::Artifact;
use spindle_telemetry::{
    Catalogue, Counter, CounterValue, DURATION_BOUNDS_US, Endpoint, Frame, HistogramValue, Key,
    Kind, ResourceReading, Source,
};

use crate::control::{Answered, request, until_every_instance_is, with_token};
use crate::deadline::{ANSWER, Deadline, STARTUP};

/// This module's fake instance, as libtest names it.
const FAKE: &str = "adversary_w43_u1::fake_instance";
/// The longest the fake instance lives, so a case that forgets it never leaves it running.
const FAKE_AT_MOST: Duration = Duration::from_secs(40);
/// How long the fake instance waits between its two frames.
const BETWEEN_FRAMES: Duration = Duration::from_millis(1500);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn spec() -> PathBuf {
    root().join("tests/fixtures/notes")
}

fn environment() -> PathBuf {
    root().join("tests/fixtures/loopback.toml")
}

/// The catalogue of `component` in the `notes` fixture, as the control process builds it.
fn catalogue_of(component: &str) -> Catalogue {
    let loaded = spindle_spec::load(&spec()).expect("the fixture compiles");
    spindle_telemetry::catalogue(&loaded.ir, component).expect("the component has a catalogue")
}

/// The first command outcome counter of `catalogue`: its name, command and outcome.
fn first_outcome(catalogue: &Catalogue) -> (String, String, String) {
    catalogue
        .counters
        .iter()
        .find_map(|counter| match &counter.key {
            Key::Outcome { command, outcome } => {
                Some((counter.name.clone(), command.clone(), outcome.clone()))
            }
            _ => None,
        })
        .expect("the component accepts a command")
}

/// A frame of `instance` with every entry of `catalogue` at zero but the counter `counted`, at
/// `value`.
fn frame_of(
    catalogue: &Catalogue,
    instance: &str,
    sequence: u64,
    counted: &str,
    value: u64,
) -> Frame {
    let counters = catalogue
        .counters
        .iter()
        .filter(|counter| counter.kind == Kind::Counter)
        .map(|counter| CounterValue {
            name: counter.name.clone(),
            value: if counter.name == counted { value } else { 0 },
        })
        .collect();
    let histograms = catalogue
        .counters
        .iter()
        .filter(|counter| counter.kind == Kind::Histogram)
        .map(|counter| HistogramValue {
            name: counter.name.clone(),
            bounds: DURATION_BOUNDS_US.to_vec(),
            counts: vec![0; DURATION_BOUNDS_US.len() + 1],
            sum_us: 0,
        })
        .collect();
    Frame {
        instance_id: instance.to_owned(),
        sequence,
        at: "2026-11-29T10:00:00Z".to_owned(),
        period_ms: 200,
        counters,
        histograms,
        recent: Vec::new(),
        resources: ResourceReading {
            cpu_seconds: 0.0,
            memory_bytes: 0,
            cpu_share: None,
            memory_share: None,
        },
        dropped_frames: 0,
        queues: None,
    }
}

/// Opens a new telemetry connection to `endpoint` and writes `frame` on it as one line.
fn send(endpoint: &Endpoint, frame: &Frame) -> spindle_telemetry::Connection {
    let mut connection = endpoint
        .connect(Duration::from_secs(2))
        .expect("the telemetry socket takes the connection");
    let mut line = serde_json::to_vec(frame).expect("a frame serializes");
    line.push(b'\n');
    connection.write_all(&line).expect("the frame is written");
    connection.flush().expect("the frame is flushed");
    connection
}

/// The instance the control process launches in the deploying case of this module: this test
/// binary, run with `--ignored --exact` on this test. Without `SPINDLE_TELEMETRY` it does
/// nothing, so a run of the ignored tests passes it.
///
/// With the setting `scenario = "older-frame-later"` it plays a sender that dropped a frame and
/// reconnected while the reader of its old connection still held frames: it sends a frame of
/// sequence 7 counting 5 on one connection, then a frame of sequence 3 counting 2 on a second
/// connection, as the old reader delivers its backlog after the new reader's frame
/// (`collect.rs`, `SPARE_READERS`). Then it waits to be stopped.
#[test]
#[ignore = "the control process launches it as an instance; it does nothing on its own"]
fn fake_instance() {
    let Ok(endpoint) = std::env::var("SPINDLE_TELEMETRY") else {
        return;
    };
    let endpoint: Endpoint = endpoint.parse().expect("a telemetry endpoint");
    let instance = std::env::var("SPINDLE_INSTANCE_ID").expect("SPINDLE_INSTANCE_ID");
    let component = std::env::var("SPINDLE_COMPONENT").expect("SPINDLE_COMPONENT");
    let scenario = std::env::var("SPINDLE_SETTING_SCENARIO").unwrap_or_default();
    let mut held = Vec::new();
    if scenario == "older-frame-later" {
        let catalogue = catalogue_of(&component);
        let (counted, _, _) = first_outcome(&catalogue);
        held.push(send(
            &endpoint,
            &frame_of(&catalogue, &instance, 7, &counted, 5),
        ));
        std::thread::sleep(BETWEEN_FRAMES);
        held.push(send(
            &endpoint,
            &frame_of(&catalogue, &instance, 3, &counted, 2),
        ));
    }
    std::thread::sleep(FAKE_AT_MOST);
    drop(held);
}

/// A placement of one `pad` and one `shelf` instance, each run as [`fake_instance`]; `pad-0`
/// with the scenario `scenario`.
fn fake_placement(scenario: &str) -> String {
    format!(
        r#"format = "spindle-placement/1"

[[targets]]
id = "host"
kind = "Process"
environment = "loopback"

[[instances]]
id = "pad-0"
component = "pad"
target = "host"
settings = {{ scenario = "{scenario}" }}

[[instances]]
id = "shelf-0"
component = "shelf"
target = "host"
settings = {{ scenario = "idle" }}
"#
    )
}

/// The control process of `placement`, every instance this test binary as [`fake_instance`],
/// and the work directory it runs in.
fn deploy_fakes(placement: &str) -> (Control, tempfile::TempDir) {
    let work = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a work directory");
    let loaded = spindle_spec::load(&spec()).expect("the fixture compiles");
    let text = std::fs::read_to_string(environment()).expect("the environment is read");
    let environment_document =
        spindle_capability::Environment::parse(&text).expect("the environment parses");
    let placement = PlacementDocument::parse(placement).expect("the placement parses");
    let me = std::env::current_exe().expect("the test binary's path");
    let args = vec![
        FAKE.to_owned(),
        "--exact".to_owned(),
        "--ignored".to_owned(),
        "--nocapture".to_owned(),
        "--test-threads".to_owned(),
        "1".to_owned(),
    ];
    let control = Control::start(
        loaded.ir,
        environment_document,
        placement,
        Box::new(move |_component: &str| Artifact::HostBinary {
            path: me.clone(),
            args: args.clone(),
        }),
        Options::new(work.path()),
    )
    .expect("the control process starts");
    (control, work)
}

fn get(control: &Control, path: &str, deadline: &Deadline) -> Answered {
    let address = control.local_addr();
    request(
        address,
        "GET",
        &with_token(control, path),
        &format!("127.0.0.1:{}", address.port()),
        &[],
        "",
        deadline,
    )
}

/// `story:control-process-metrics` D4 and D5: a control counter is the value of the instance's
/// last frame, and no counter falls. The collector reads one instance over two connections at once
/// after its sender reconnected (`collect.rs` `SPARE_READERS`: "the reader of its old connection
/// may not have seen its end yet"), so a frame of an older sequence can reach the hub after a
/// newer one. `Hub::frame` keeps whichever came last, and the exposition's counter falls from 5
/// to 2: Prometheus reads that as a counter reset.
#[test]
fn an_older_frame_read_later_does_not_lower_a_count() {
    let deadline = Deadline::start();
    let (control, _work) = deploy_fakes(&fake_placement("older-frame-later"));
    until_every_instance_is(&control, "Running", &deadline);
    let (_, command, outcome) = first_outcome(&catalogue_of("pad"));
    let series = format!(
        r#"spindle_commands_total{{command="{command}",outcome="{outcome}",placement="pad-0"}} "#
    );

    let within = deadline.step(STARTUP);
    let mut seen: Vec<u64> = Vec::new();
    let mut first_at = None;
    loop {
        let answered = get(&control, "/__spindle/metrics", &deadline.step(ANSWER));
        assert_eq!(answered.status, 200, "{}", answered.body);
        let value = answered
            .body
            .lines()
            .find_map(|line| line.strip_prefix(&series))
            .map(|value| value.parse::<u64>().expect("a counter value"));
        if let Some(value) = value {
            if seen.last() != Some(&value) {
                seen.push(value);
            }
            first_at.get_or_insert_with(|| deadline.elapsed());
            assert!(
                seen.windows(2).all(|pair| pair[0] <= pair[1]) && value == 5,
                "pad-0's {command} {outcome} count went {seen:?}: the frame of sequence 3 \
                 (count 2) read after the frame of sequence 7 (count 5) replaced it\n{}",
                answered.body
            );
        }
        let settled = first_at.is_some_and(|first| {
            deadline.elapsed() >= first + BETWEEN_FRAMES + Duration::from_secs(2)
        });
        if settled {
            return;
        }
        assert!(
            !within.passed(),
            "waiting for pad-0's frames: the counts seen are {seen:?} after {:?}",
            deadline.elapsed()
        );
        within.pause();
    }
}

/// A catalogue of the component `c` with the counters `names`, each a command outcome `x.<name>`
/// `done`.
fn catalogue_with(names: &[&str]) -> Catalogue {
    Catalogue {
        component: "c".to_owned(),
        counters: names
            .iter()
            .map(|name| Counter {
                name: format!("command.x.{name}.done"),
                kind: Kind::Counter,
                source: Source::Kernel,
                key: Key::Outcome {
                    command: format!("x.{name}"),
                    outcome: "done".to_owned(),
                },
            })
            .collect(),
    }
}

/// A frame of `a-0` with `counters` and `histograms`.
fn bare_frame(counters: Vec<CounterValue>, histograms: Vec<HistogramValue>) -> Frame {
    Frame {
        instance_id: "a-0".to_owned(),
        sequence: 1,
        at: "2026-11-29T10:00:00Z".to_owned(),
        period_ms: 1000,
        counters,
        histograms,
        recent: Vec::new(),
        resources: ResourceReading {
            cpu_seconds: 0.0,
            memory_bytes: 0,
            cpu_share: None,
            memory_share: None,
        },
        dropped_frames: 0,
        queues: None,
    }
}

/// `framed`'s own contract (`metrics.rs`): "A value under another name than its catalogue
/// entry's is not written". A frame that carries one counter more than the control process's
/// catalogue, ahead of the others (an instance built from a specification one command newer),
/// carries `A` and `B` under their own catalogue names; `framed` pairs values with entries by
/// position, so every value after the extra one meets the wrong entry and none is written.
#[test]
fn a_frame_with_a_counter_the_catalogue_lacks_still_writes_those_it_names() {
    let catalogue = catalogue_with(&["A", "B"]);
    let value = |name: &str, value: u64| CounterValue {
        name: format!("command.x.{name}.done"),
        value,
    };
    let frame = bare_frame(
        vec![value("New", 9), value("A", 1), value("B", 2)],
        Vec::new(),
    );
    let text = spindle_ingress::deployment_exposition(
        [("a-0", &catalogue, &frame)],
        &spindle_ingress::ReportableQueues::default(),
    );
    for line in [
        r#"spindle_commands_total{command="x.A",outcome="done",placement="a-0"} 1"#,
        r#"spindle_commands_total{command="x.B",outcome="done",placement="a-0"} 2"#,
    ] {
        assert!(
            text.lines().any(|held| held == line),
            "the frame carries {line:?} under its catalogue name; the exposition has not:\n{text}"
        );
    }
}

/// The exposition is one Prometheus text document for the whole deployment: one frame whose
/// histogram holds more counts than the bounds (`spindle.observe.Histogram`: one per bound and
/// one more) writes a second `le="+Inf"` bucket of the same series, a duplicate series the
/// whole scrape is refused for, every other instance's series with it.
#[test]
fn a_histogram_of_a_frame_writes_one_inf_bucket_per_series() {
    let catalogue = Catalogue {
        component: "c".to_owned(),
        counters: vec![Counter {
            name: "command.x.A.duration_us".to_owned(),
            kind: Kind::Histogram,
            source: Source::Kernel,
            key: Key::Duration {
                command: "x.A".to_owned(),
            },
        }],
    };
    let frame = bare_frame(
        Vec::new(),
        vec![HistogramValue {
            name: "command.x.A.duration_us".to_owned(),
            bounds: DURATION_BOUNDS_US.to_vec(),
            counts: vec![1; DURATION_BOUNDS_US.len() + 3],
            sum_us: 10,
        }],
    );
    let text = spindle_ingress::deployment_exposition(
        [("a-0", &catalogue, &frame)],
        &spindle_ingress::ReportableQueues::default(),
    );
    let infinite = text
        .lines()
        .filter(|line| line.contains(r#"le="+Inf""#))
        .collect::<Vec<_>>();
    assert_eq!(
        infinite.len(),
        1,
        "one +Inf bucket per series; the exposition has:\n{}",
        infinite.join("\n")
    );
}
