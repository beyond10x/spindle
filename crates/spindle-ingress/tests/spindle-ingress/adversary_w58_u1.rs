//! Adversary round 1 of `story:deployed-queue-gauges` (wave 58, U1): `reportable_queues` on the
//! fixtures the unit's case does not read, and `deployment_exposition` given readings no
//! component may report or that only one writer would list.
//!
//! - `reportable_queues` on `notes` (one `at_most_once` binding), `adversary-served-cascade`
//!   (one `at_most_once` binding), `adversary-delete` (no binding) and an inline specification
//!   that mixes `at_least_once`, `at_most_once` and periodic bindings across two components.
//! - A frame of one component naming another component's binding, a binding in the other
//!   family, or a name that would break the exposition's line, writes no binding line.
//! - D3: a series is written from the first reading that finds it above 0, as a served run's
//!   recorder writes each series (`queued`).
//!
//! Everything runs in memory: no listener binds and no process starts.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ess_compiler::EssIr;
use spindle_host::{Clock as _, ManualClock, Outboxed, QueueListing, Queues};
use spindle_ingress::{ReportableQueues, deployment_exposition, reportable_queues};
use spindle_telemetry::{BindingGauge, Frame, QueueReading, ResourceReading, catalogue};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load(spec: &str) -> EssIr {
    spindle_spec::load(&root().join(spec))
        .unwrap_or_else(|error| panic!("{spec} compiles: {error}"))
        .ir
}

/// Two components: `left` publishes `Sent`, carried to `right` by `keep-sure` (`at_least_once`)
/// and `keep-maybe` (`at_most_once`); `right` publishes `Kept`, carried back to `left` by
/// `hear-back` (`at_least_once`); the periodic `beat` invokes `left`'s `Beat`.
const MIXED_SYSTEM: &str = "format: ess/34
system: mixed
version: v1
domains:
  - mixed.left
  - mixed.right
components:
  - component: left
    owns:
      domains: [mixed.left]
    accepts:
      commands: [mixed.left.Send, mixed.left.Hear, mixed.left.Beat]
    publishes:
      events: [mixed.left.Sent, mixed.left.Heard, mixed.left.Beaten]
    reached_by: in_process
  - component: right
    owns:
      domains: [mixed.right]
    accepts:
      commands: [mixed.right.Keep]
    publishes:
      events: [mixed.right.Kept]
    reached_by: in_process
bindings:
  - id: keep-sure
    when:
      event: mixed.left.Sent
    invoke:
      command: mixed.right.Keep
    mapping:
      note: event.note
    delivery: at_least_once
    on_failure: drop
  - id: keep-maybe
    when:
      event: mixed.left.Sent
    invoke:
      command: mixed.right.Keep
    mapping:
      note: event.note
    delivery: at_most_once
    on_failure: drop
  - id: hear-back
    when:
      event: mixed.right.Kept
    invoke:
      command: mixed.left.Hear
    mapping:
      note: event.note
    delivery: at_least_once
    on_failure: drop
  - id: beat
    when:
      periodic:
        every: PT1S
        anchor: host_activation
        first: after_period
        cadence: fixed_rate
        overlap: serial_per_instance
        missed: one_pending_drop_excess
        lifetime: host_instance
        cancellation: stop_acknowledged
        host:
          owner: left
          authority: beat-clock
          eligibility: host_boolean
          context_fields:
            - name: note
              type: String
          read_fields: []
    invoke:
      command: mixed.left.Beat
    mapping:
      note: host_context.note
    delivery: at_most_once
    on_failure: drop
";

const MIXED_LEFT: &str = "domain: mixed.left
events:
  - name: mixed.left.Sent
    fields:
      - {name: note, type: String}
  - name: mixed.left.Heard
    fields:
      - {name: note, type: String}
  - name: mixed.left.Beaten
    fields:
      - {name: note, type: String}
commands:
  - name: mixed.left.Send
    input:
      - {name: note, type: String}
    outcomes:
      - name: sent
        emits: [mixed.left.Sent]
        payload:
          mixed.left.Sent: {note: input.note}
  - name: mixed.left.Hear
    input:
      - {name: note, type: String}
    outcomes:
      - name: heard
        emits: [mixed.left.Heard]
        payload:
          mixed.left.Heard: {note: input.note}
  - name: mixed.left.Beat
    input:
      - {name: note, type: String}
    outcomes:
      - name: beaten
        emits: [mixed.left.Beaten]
        payload:
          mixed.left.Beaten: {note: input.note}
";

const MIXED_RIGHT: &str = "domain: mixed.right
events:
  - name: mixed.right.Kept
    fields:
      - {name: note, type: String}
commands:
  - name: mixed.right.Keep
    input:
      - {name: note, type: String}
    outcomes:
      - name: kept
        emits: [mixed.right.Kept]
        payload:
          mixed.right.Kept: {note: input.note}
";

fn mixed() -> EssIr {
    spindle_spec::compile(
        &[
            "system.yaml".to_owned(),
            "left.yaml".to_owned(),
            "right.yaml".to_owned(),
        ],
        &[
            MIXED_SYSTEM.to_owned(),
            MIXED_LEFT.to_owned(),
            MIXED_RIGHT.to_owned(),
        ],
    )
    .expect("the inline specification compiles")
}

fn named(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(binding, domain)| ((*binding).to_owned(), (*domain).to_owned()))
        .collect()
}

/// Asserts that every component of `reportable` in `components` may report nothing.
fn reports_nothing(spec: &str, reportable: &ReportableQueues, components: &[&str]) {
    for component in components {
        let found = reportable
            .of(component)
            .unwrap_or_else(|| panic!("{spec}: {component} is a component"));
        assert!(
            found.unacknowledged.is_empty() && found.pending_ticks.is_empty(),
            "{spec}: {component} may report nothing: {found:?}"
        );
    }
}

/// D2 on the fixtures the unit's case does not read: `notes` and the cascade have one
/// `at_most_once` binding each, `adversary-delete` has none, and in the mixed specification each
/// component reports exactly its own `at_least_once` bindings and `left` the periodic `beat`.
#[test]
fn reportable_queues_on_fixtures_with_no_mixed_or_only_at_most_once_bindings() {
    let notes = reportable_queues(&load("crates/spindle-control/tests/fixtures/notes"));
    reports_nothing("notes", &notes, &["pad", "shelf"]);
    assert_eq!(notes.of("no-such-component"), None);

    let cascade = reportable_queues(&load(
        "crates/spindle-cli/tests/fixtures/adversary-served-cascade",
    ));
    reports_nothing("adversary-served-cascade", &cascade, &["desk", "audit"]);

    let delete = reportable_queues(&load("crates/spindle-cli/tests/fixtures/adversary-delete"));
    reports_nothing("adversary-delete", &delete, &["shelf"]);

    let mixed = reportable_queues(&mixed());
    let left = mixed.of("left").expect("left is a component");
    assert_eq!(left.unacknowledged, named(&[("keep-sure", "mixed.right")]));
    assert_eq!(left.pending_ticks, named(&[("beat", "mixed.left")]));
    let right = mixed.of("right").expect("right is a component");
    assert_eq!(right.unacknowledged, named(&[("hear-back", "mixed.left")]));
    assert!(right.pending_ticks.is_empty(), "{right:?}");
}

fn frame(instance: &str, queues: QueueReading) -> Frame {
    Frame {
        instance_id: instance.to_owned(),
        sequence: 1,
        at: "2026-12-01T10:00:00Z".to_owned(),
        period_ms: 1000,
        counters: Vec::new(),
        histograms: Vec::new(),
        recent: Vec::new(),
        resources: ResourceReading {
            cpu_seconds: 0.0,
            memory_bytes: 0,
            cpu_share: None,
            memory_share: None,
        },
        dropped_frames: 0,
        queues: Some(queues),
    }
}

fn gauge(binding: &str) -> BindingGauge {
    BindingGauge {
        binding: binding.to_owned(),
        value: 7,
    }
}

/// The binding lines of the exposition of one instance of `component` whose frame carries
/// `reading`.
fn binding_lines(ir: &EssIr, component: &str, instance: &str, reading: QueueReading) -> String {
    let catalogue = catalogue(ir, component).expect("a component");
    let framed = frame(instance, reading);
    let text = deployment_exposition([(instance, &catalogue, &framed)], &reportable_queues(ir));
    text.lines()
        .filter(|line| {
            line.starts_with("spindle_binding_unacknowledged_envelopes{")
                || line.starts_with("spindle_timer_pending_ticks{")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// D2: a frame writes only what its own component may report, in its own family. `right` naming
/// `left`'s `keep-sure` or `beat`, `left` naming its own `keep-sure` as a pending tick or `beat`
/// as unacknowledged, and a name that would end the line all write nothing; `left`'s own entries
/// in the right families are written, labelled from the model.
#[test]
fn a_frame_writes_no_binding_its_component_may_not_report() {
    let ir = mixed();
    let foreign = binding_lines(
        &ir,
        "right",
        "right-0",
        QueueReading {
            outbox: None,
            unacknowledged: vec![gauge("keep-sure"), gauge("beat")],
            pending_ticks: vec![gauge("beat"), gauge("keep-sure")],
        },
    );
    assert_eq!(foreign, "", "right reported left's bindings");

    let crossed = binding_lines(
        &ir,
        "left",
        "left-0",
        QueueReading {
            outbox: None,
            unacknowledged: vec![
                gauge("beat"),
                gauge("hear-back"),
                gauge("keep-maybe"),
                gauge("keep-sure\"} 1\nspindle_injected{a=\"b"),
            ],
            pending_ticks: vec![gauge("keep-sure"), gauge("beat")],
        },
    );
    assert_eq!(
        crossed,
        r#"spindle_timer_pending_ticks{component="left",domain="mixed.left",kind="binding",name="beat",placement="left-0"} 7"#,
        "of left's entries only the pending beat is its own in its own family"
    );

    let own = binding_lines(
        &ir,
        "left",
        "left-0",
        QueueReading {
            outbox: None,
            unacknowledged: vec![gauge("keep-sure")],
            pending_ticks: Vec::new(),
        },
    );
    assert_eq!(
        own,
        r#"spindle_binding_unacknowledged_envelopes{component="left",domain="mixed.right",kind="binding",name="keep-sure",placement="left-0"} 7"#,
    );
}

/// D3, as `story:queue-families` D5 writes each series: "a series is written from the first
/// scrape that finds it non-zero". A reading whose outbox holds an envelope staged at the
/// reading's own instant has an age of 0; a served run writes `spindle_outbox_envelopes` for it
/// and not yet `spindle_outbox_oldest_age_seconds`, since the recorder lists each series on its
/// own. The control process writes both from the first frame.
#[test]
fn the_outbox_age_is_listed_from_the_first_frame_that_finds_it_above_0() {
    let ir = load("crates/spindle-host/tests/fixtures/adversary/notice");
    let clock = ManualClock::new();
    let snapshot = Queues {
        outboxes: vec![Outboxed {
            component: "notice-source".to_owned(),
            envelopes: 1,
            oldest: Some(clock.wall()),
        }],
        unacknowledged: Vec::new(),
        ticks: Vec::new(),
    };
    let reading = QueueListing::new().reading(&snapshot, &clock);
    let catalogue = catalogue(&ir, "notice-source").expect("a component");
    let framed = frame("notice-source-0", reading);
    let text = deployment_exposition(
        [("notice-source-0", &catalogue, &framed)],
        &reportable_queues(&ir),
    );
    assert!(
        text.contains(
            r#"spindle_outbox_envelopes{component="notice-source",placement="notice-source-0"} 1"#
        ),
        "{text}"
    );
    assert!(
        !text.contains("spindle_outbox_oldest_age_seconds{"),
        "the age is 0 and was never above 0, so its series is not written yet:\n{text}"
    );
}
