//! Adversary, wave 44 unit 2 (`story:binding-external-timer-durations`): where on the host's
//! clock a delivery and a tick lag are read.
//!
//! The story times a delivery "to its command having run at the receiving component" and a tick
//! lag "from a periodic tick's deadline to its command starting". In every case the unit wrote,
//! the injected clock stands still while the command runs, so reading it before or after the
//! command gives the same sample. Here the decider of the ledger's external cause moves the clock
//! while the command runs: a delivery read before the command, or a tick lag read after it,
//! records a different value.
//!
//! The fixture is `retry`'s, with a periodic binding `pulse` (owner `ledger`) whose command
//! `filing.ledger.Record` asks the external cause `held`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use serde_json::{Map, Value, json};
use spindle_capability::Environment;
use spindle_host::{Cause, Host, ManualClock, Retries};
use spindle_kernel::External;

const LEDGER: &str = "ledger";
const RECORD: &str = "filing.ledger.Record";
/// How far the decider moves the clock each time it is asked.
const ASKED: Duration = Duration::from_millis(30);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        other => panic!("not an object: {other}"),
    }
}

/// The fixture's host on laptop, reading `clock`; the ledger holds back the first `hold` entries
/// it is asked about, and every question moves `clock` by [`ASKED`].
fn host(clock: &Arc<ManualClock>, hold: u32) -> (Host, tempfile::TempDir) {
    let text = std::fs::read_to_string(root().join("examples/environments/laptop.toml"))
        .expect("laptop.toml reads");
    let environment = Environment::parse(&text).expect("an environment");
    let loaded =
        spindle_spec::load(&root().join("crates/spindle-host/tests/fixtures/adversary-w44-u2"))
            .expect("the fixture compiles");
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let held = Arc::new(AtomicU32::new(hold));
    let moved = Arc::clone(clock);
    let decider = move |question: &External<'_>| {
        assert_eq!((question.command, question.outcome), (RECORD, "held"));
        moved.advance(ASKED);
        Ok(held
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                left.checked_sub(1)
            })
            .is_ok())
    };
    let host = Host::deciding_with_retries(
        loaded.ir,
        &environment,
        Arc::clone(clock) as Arc<dyn spindle_host::Clock>,
        state.path(),
        Box::new(decider),
        Retries::default(),
    )
    .expect("laptop admits the fixture");
    (host, state)
}

/// The ledger's histogram `name`: its per-bucket counts and its sum in microseconds.
fn histogram(host: &Host, name: &str) -> (Vec<u64>, u64) {
    let histogram = host
        .counters(LEDGER)
        .expect("the ledger runs")
        .histogram(name)
        .unwrap_or_else(|| panic!("the ledger catalogues no histogram {name}"));
    (histogram.counts, histogram.sum_us)
}

/// `record-filing` retries `Record` until it is taken: held twice, then recorded, three questions
/// in all, each moving the clock 30 ms. The envelope left the desk's outbox before the first
/// attempt, so the delivery, to its command and its retries having run, took 90 ms on the
/// host's clock. Read before the command ran, it would be 0.
#[test]
fn a_delivery_is_timed_after_its_command_and_its_retries_ran() {
    let clock = Arc::new(ManualClock::new());
    let (mut host, _state) = host(&clock, 2);
    let report = host
        .submit("filing.desk.File", object(json!({"filing_id": "f-1"})))
        .expect("the filing is taken");
    let recorded = report
        .ran
        .iter()
        .find(|ran| ran.command == RECORD)
        .unwrap_or_else(|| panic!("Record took effect: {report:?}"));
    assert_eq!(
        recorded.attempts, 3,
        "held twice, then recorded: {report:?}"
    );
    let (counts, sum_us) = histogram(&host, "binding.record-filing.delivery.duration_us");
    assert_eq!(counts.iter().sum::<u64>(), 1, "one envelope: {counts:?}");
    assert_eq!(
        sum_us, 90_000,
        "from the desk's outbox to Record and its two retries having run: three questions of \
         30 ms each"
    );
}

/// `pulse` is started and the clock passes its first deadline (1 s) by 250 ms; the ticked
/// `Record` then asks the ledger once, moving the clock 30 ms while it runs. The lag runs from
/// the deadline to the command starting: 250 ms, not the 280 ms at which it has run.
#[test]
fn a_tick_lag_is_read_before_its_command_runs() {
    let clock = Arc::new(ManualClock::new());
    let (mut host, _state) = host(&clock, 0);
    host.start("pulse", object(json!({"filing_id": "p-1"})))
        .expect("the pulse starts");
    clock.advance(Duration::from_millis(1_250));
    let report = host.advance().expect("the host advances");
    assert_eq!(
        report
            .ran
            .iter()
            .filter(|ran| ran.command == RECORD && matches!(ran.cause, Cause::Tick { .. }))
            .count(),
        1,
        "one ticked Record ran: {report:?}"
    );
    let (counts, sum_us) = histogram(&host, "binding.pulse.tick_lag_us");
    assert_eq!(counts.iter().sum::<u64>(), 1, "one tick: {counts:?}");
    assert_eq!(
        sum_us, 250_000,
        "from the deadline to the command starting, before its question moved the clock"
    );
}
