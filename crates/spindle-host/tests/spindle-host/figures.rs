//! The runtime figures of two fixed workloads (`story:kpi-runtime-figures`), each run twice in
//! this process: the two runs count the same, and the counts are recorded as the `runtime` lane's
//! measurements (`spindle_kpi::record`), which `task check:kpi` holds against
//! `kpi/baseline/runtime.json`.
//!
//! - rally: the match `rally.rs` plays, on `examples/rally/ess`, its three components in this
//!   process over the in-process channel, on a manual clock standing at a fixed civil time:
//!   `OpenMatch`, then the `tick` binding until a tick's commands publish `rally.table.MatchWon`.
//! - notes: [`NOTES`], each written with `notes.pad.WriteNote` on
//!   `crates/spindle-control/tests/fixtures/notes`, on the same clock.
//!
//! Both run on memory stores ([`memory`]), so each workload runs on this thread alone. On the
//! laptop environment's SQLite stores each log call is handed to a blocking thread of the store's
//! own runtime, which that runtime starts or reuses as the threads' timing falls: 25 runs of rally
//! there counted 14 different allocation counts on this thread, from 123,025 to 123,073. What the
//! SQLite store costs is held by `runtime.bulk_write.log_calls`
//! (`spindle_kernel::sqlite::tests::a_bulk_write_reads_versions_in_one_batch`).
//!
//! What each figure counts, over the workload's commands only (loading the specification and
//! opening the host are not counted):
//!
//! - `commands`: the commands run, those that took effect, were refused or failed;
//! - `host_turns`: the calls of [`Host::submit`] and [`Host::advance`] that ran a command;
//! - `store_rows`, `store_bytes`: what the components' counters `store.rows_written` and
//!   `store.bytes_written` moved by;
//! - `envelopes`: what the senders' counters `binding.<binding>.sent` moved by; `envelope_bytes`:
//!   the bytes of each of those envelopes' frames as JSON (`Frame::Deliver`), the encoding a TCP
//!   channel writes, each envelope as its sender stamped it (its id, its first attempt, the
//!   clock's civil time when it was flushed);
//! - `allocations`: the allocations this thread made inside those calls (`crate::allocations`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value, json};
use spindle_capability::Environment;
use spindle_channel::{Command, DeliveryId, Envelope, Frame, Router};
use spindle_host::{Clock, Host, ManualClock, Report};

/// The civil time both workloads' clocks start at: 2026-01-01T00:00:00Z.
const STARTED: Duration = Duration::from_secs(1_767_225_600);

/// The notes the notes workload writes, by identity, in order.
const NOTES: [(&str, &str); 6] = [
    ("note-1", "buy thread"),
    ("note-2", "wind the bobbin"),
    ("note-3", "oil the spindle"),
    ("note-4", "card the wool"),
    ("note-5", "spin two skeins"),
    ("note-6", "ply them together"),
];

/// The most ticks the rally match is given to end.
const TICKS: usize = 4000;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        other => panic!("not an object: {other}"),
    }
}

fn clock() -> Arc<ManualClock> {
    Arc::new(ManualClock::at(SystemTime::UNIX_EPOCH + STARTED))
}

/// What one run of a workload counted.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Figures {
    commands: i64,
    store_rows: i64,
    store_bytes: i64,
    host_turns: i64,
    envelopes: i64,
    envelope_bytes: i64,
    allocations: i64,
}

impl Figures {
    /// The figures of `workload` (`rally` or `notes`), by catalogue id; `notes` declares no
    /// envelope figure.
    fn by_id(&self, workload: &str) -> BTreeMap<String, i64> {
        let mut figures = vec![
            ("commands", self.commands),
            ("store_rows", self.store_rows),
            ("store_bytes", self.store_bytes),
            ("host_turns", self.host_turns),
            ("allocations", self.allocations),
        ];
        if workload == "rally" {
            figures.push(("envelopes", self.envelopes));
            figures.push(("envelope_bytes", self.envelope_bytes));
        }
        figures
            .into_iter()
            .map(|(name, value)| (format!("runtime.{workload}.{name}"), value))
            .collect()
    }
}

/// Counts one workload on one host: each call is measured as it is made.
struct Counting<'a> {
    host: &'a mut Host,
    clock: Arc<ManualClock>,
    router: Router,
    figures: Figures,
    /// The id the next envelope each sending component stamps.
    next: BTreeMap<String, u64>,
    written: (i64, i64),
    sent: i64,
}

impl<'a> Counting<'a> {
    fn new(host: &'a mut Host, clock: Arc<ManualClock>) -> Self {
        let router = Router::from_ir(host.ir()).expect("the bindings route");
        let mut counting = Counting {
            host,
            clock,
            router,
            figures: Figures::default(),
            next: BTreeMap::new(),
            written: (0, 0),
            sent: 0,
        };
        counting.written = counting.written_now();
        counting.sent = counting.sent_now();
        counting
    }

    fn components(&self) -> Vec<String> {
        self.host
            .ir()
            .components()
            .values()
            .map(|component| component.name.as_str().to_owned())
            .collect()
    }

    fn counter(&self, component: &str, name: &str) -> i64 {
        let value = self
            .host
            .counters(component)
            .and_then(|counters| counters.value(name))
            .unwrap_or_else(|| panic!("{component} counts no {name}"));
        i64::try_from(value).expect("a counter fits i64")
    }

    fn written_now(&self) -> (i64, i64) {
        self.components()
            .iter()
            .fold((0, 0), |(rows, bytes), component| {
                (
                    rows + self.counter(component, "store.rows_written"),
                    bytes + self.counter(component, "store.bytes_written"),
                )
            })
    }

    fn sent_now(&self) -> i64 {
        self.router
            .routes()
            .iter()
            .map(|route| self.counter(&route.from, &format!("binding.{}.sent", route.binding)))
            .sum()
    }

    /// Runs `call` on the host, counting the allocations it made, then what its report ran.
    fn call(&mut self, call: impl FnOnce(&mut Host) -> Report) -> Report {
        let before = crate::allocations();
        let report = call(self.host);
        let after = crate::allocations();
        self.figures.allocations += i64::try_from(after - before).expect("fits i64");
        self.count(&report);
        report
    }

    fn count(&mut self, report: &Report) {
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert!(report.refused.is_empty(), "{:?}", report.refused);
        let commands = report.ran.len() + report.refused.len() + report.failed.len();
        self.figures.commands += i64::try_from(commands).expect("fits i64");
        if commands > 0 {
            self.figures.host_turns += 1;
        }
        let sent_at_us = u64::try_from(
            self.clock
                .wall()
                .duration_since(SystemTime::UNIX_EPOCH)
                .expect("after the epoch")
                .as_micros(),
        )
        .expect("fits u64");
        for invoked in &report.invoked {
            let route = self
                .router
                .route(&invoked.binding)
                .unwrap_or_else(|| panic!("no route {}", invoked.binding));
            let next = self.next.entry(route.from.clone()).or_insert(1);
            let envelope = Envelope {
                id: DeliveryId(*next),
                binding: route.binding.clone(),
                from: route.from.clone(),
                to: route.to.clone(),
                delivery: route.delivery,
                on_failure: route.on_failure,
                attempt: 1,
                command: Command {
                    name: invoked.command.clone(),
                    fields: invoked.input.clone(),
                },
                sent_at_us: Some(sent_at_us),
            };
            *next += 1;
            let frame = serde_json::to_vec(&Frame::Deliver(envelope)).expect("encodes");
            self.figures.envelope_bytes += i64::try_from(frame.len()).expect("fits i64");
        }
    }

    fn finish(mut self) -> Figures {
        let (rows, bytes) = self.written_now();
        self.figures.store_rows = rows - self.written.0;
        self.figures.store_bytes = bytes - self.written.1;
        self.figures.envelopes = self.sent_now() - self.sent;
        let invoked =
            i64::try_from(self.next.values().map(|next| next - 1).sum::<u64>()).expect("fits i64");
        assert_eq!(
            invoked, self.figures.envelopes,
            "every envelope sent was invoked once, so each one's frame is counted"
        );
        self.figures
    }
}

fn memory() -> Environment {
    Environment::parse(concat!(
        "format = \"spindle-environment/1\"\n",
        "name = \"memory\"\n",
        "os = \"linux\"\n",
        "arch = \"x86_64\"\n",
        "\n",
        "[provides]\n",
        "\"store.durable\" = [\"memory\"]\n",
        "\"store.ephemeral\" = [\"memory\"]\n",
        "\"identity.mint\" = [\"uuid-v4\"]\n",
        "clock = [\"system\"]\n",
        "timer = [\"tokio\"]\n",
        "channel = [\"in-process\"]\n",
        "projection = [\"in-process\"]\n",
        "\"ingress.network\" = [\"http-loopback\"]\n",
        "\"ingress.command_line\" = [\"terminal\"]\n",
    ))
    .expect("the environment parses")
}

fn rally() -> Figures {
    rally_on(&memory())
}

fn rally_on(environment: &Environment) -> Figures {
    let loaded = spindle_spec::load(&root().join("examples/rally/ess")).expect("rally compiles");
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let clock = clock();
    let mut host = Host::new(loaded.ir, environment, clock.clone(), state.path())
        .expect("the environment admits rally");
    let mut counting = Counting::new(&mut host, clock.clone());
    counting.call(|host| {
        host.submit(
            "rally.table.OpenMatch",
            object(json!({"match_id": "m1", "target_score": 2})),
        )
        .expect("the match opens")
    });
    counting
        .host
        .start("tick", object(json!({"match_id": "m1"})))
        .expect("the tick binding starts");
    let mut won = false;
    for _ in 0..TICKS {
        clock.advance(Duration::from_secs(1));
        let advanced = counting.call(|host| host.advance().expect("the host advances"));
        if advanced.ran.iter().any(|ran| {
            ran.executed
                .events
                .iter()
                .any(|event| event.name == "rally.table.MatchWon")
        }) {
            won = true;
            break;
        }
    }
    assert!(won, "no winner after {TICKS} ticks");
    counting.finish()
}

fn notes() -> Figures {
    let loaded = spindle_spec::load(&root().join("crates/spindle-control/tests/fixtures/notes"))
        .expect("notes compiles");
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let clock = clock();
    let mut host =
        Host::new(loaded.ir, &memory(), clock.clone(), state.path()).expect("memory admits notes");
    let mut counting = Counting::new(&mut host, clock);
    for (note_id, text) in NOTES {
        counting.call(|host| {
            host.submit(
                "notes.pad.WriteNote",
                object(json!({"note_id": note_id, "text": text})),
            )
            .expect("the note is written")
        });
    }
    counting.finish()
}

#[test]
fn figures_are_the_same_on_two_runs() {
    for (workload, run) in [("rally", rally as fn() -> Figures), ("notes", notes)] {
        let first = run();
        let second = run();
        assert_eq!(first, second, "two runs of {workload} counted differently");
        assert!(first.commands > 0, "{workload} ran no command: {first:?}");
        for (id, value) in first.by_id(workload) {
            spindle_kpi::record(&root(), &id, value)
                .unwrap_or_else(|error| panic!("{id} is recorded: {error:#}"));
        }
    }
}

mod adversary_w50_u3;
