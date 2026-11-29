//! Recording around the kernel and the store, into the default sink.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use spindle_kernel::{
    Change, MemoryStore, NoExternals, Removal, Row, Store, StoreError, Stored, Write,
};
use spindle_telemetry::{
    Counters, CountingStore, DURATION_BOUNDS_US, Record, Sink, StoreOp, Telemetry, catalogue,
};

fn rally() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rally/ess")
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        other => panic!("not an object: {other}"),
    }
}

fn table(ir: &spindle_spec::EssIr) -> Arc<Counters> {
    Arc::new(Counters::new(
        catalogue(ir, "rally-table").expect("rally-table exists"),
    ))
}

#[test]
fn executing_a_command_increments_its_outcome_counter() {
    let loaded = spindle_spec::load(&rally()).expect("rally compiles");
    let ir = &loaded.ir;
    let counters = table(ir);
    let sink = Sink::new(counters.clone());
    let mut store = CountingStore::new(MemoryStore::default(), sink.clone());

    let command = "rally.table.OpenMatch";
    let input = object(json!({"match_id": "m1", "target_score": 2}));
    let started = Instant::now();
    let result = spindle_kernel::execute(ir, &mut store, &mut NoExternals, command, &input);
    sink.executed(command, &result, started.elapsed());
    let executed = result.expect("the match opens");
    assert_eq!(executed.outcome, "opened");
    assert_eq!(
        counters.value("command.rally.table.OpenMatch.opened"),
        Some(1)
    );
    let duration = counters
        .histogram("command.rally.table.OpenMatch.duration_us")
        .expect("a duration histogram");
    assert_eq!(duration.counts.iter().sum::<u64>(), 1);
    assert_eq!(duration.bounds, DURATION_BOUNDS_US.to_vec());

    assert!(!executed.events.is_empty(), "opening a match emits events");
    for event in &executed.events {
        assert_eq!(
            counters.value(&format!("event.{}.appended", event.name)),
            Some(
                executed
                    .events
                    .iter()
                    .filter(|other| other.name == event.name)
                    .count() as u64
            ),
            "{}",
            event.name
        );
    }
    assert_eq!(counters.value("store.rows_written"), Some(1));
    let mut bytes = 0;
    let stored = store
        .load("rally.table.Match", &json!("m1"))
        .expect("the store reads")
        .expect("the match is stored");
    bytes += serde_json::to_vec(&stored.row).expect("a row").len() as u64;
    for event in store.inner().events() {
        bytes += serde_json::to_vec(&event).expect("an event").len() as u64;
    }
    assert_eq!(counters.value("store.bytes_written"), Some(bytes));

    let again = spindle_kernel::execute(ir, &mut store, &mut NoExternals, command, &input);
    sink.executed(command, &again, Duration::from_micros(3));
    let refused = counters
        .catalogue()
        .counters
        .iter()
        .filter(|counter| counter.name.starts_with("command.rally.table.OpenMatch."))
        .filter_map(|counter| counters.value(&counter.name))
        .sum::<u64>();
    assert_eq!(refused, 2, "both runs are counted once each");
    assert_eq!(
        counters.value("store.rows_written"),
        Some(1),
        "nothing more was written"
    );

    let invalid = spindle_kernel::execute(
        ir,
        &mut store,
        &mut NoExternals,
        command,
        &object(json!({"match_id": 7})),
    );
    sink.executed(command, &invalid, Duration::ZERO);
    assert_eq!(
        counters.value("command.rally.table.OpenMatch.failed.invalid_input"),
        Some(1),
        "{invalid:?}"
    );
    assert_eq!(counters.uncatalogued(), 0);
}

#[test]
fn a_name_the_catalogue_lacks_is_counted_uncatalogued() {
    let loaded = spindle_spec::load(&rally()).expect("rally compiles");
    let counters = table(&loaded.ir);
    let sink = Sink::new(counters.clone());
    let unknown = spindle_kernel::execute(
        &loaded.ir,
        &mut MemoryStore::default(),
        &mut NoExternals,
        "rally.table.Nowhere",
        &Map::new(),
    );
    sink.executed("rally.table.Nowhere", &unknown, Duration::ZERO);
    counters.record(Record::Appended {
        event: "rally.west.BallSeen",
    });
    sink.carried("nowhere", spindle_telemetry::Carried::Sent);
    assert_eq!(counters.uncatalogued(), 3);
    assert!(
        counters
            .snapshot()
            .counters
            .iter()
            .all(|counter| counter.value == 0)
    );
}

#[test]
fn durations_fall_into_fixed_buckets() {
    let loaded = spindle_spec::load(&rally()).expect("rally compiles");
    let counters = table(&loaded.ir);
    let outcome = spindle_telemetry::Outcome::Declared("opened");
    for micros in [0, 10, 11, 1_000_000, 1_000_001, u64::MAX] {
        counters.record(Record::Command {
            command: "rally.table.OpenMatch",
            outcome,
            elapsed: Duration::from_micros(micros),
        });
    }
    let histogram = counters
        .histogram("command.rally.table.OpenMatch.duration_us")
        .expect("a histogram");
    let mut expected = vec![0; DURATION_BOUNDS_US.len() + 1];
    expected[0] = 2;
    expected[1] = 1;
    expected[DURATION_BOUNDS_US.len() - 1] = 1;
    expected[DURATION_BOUNDS_US.len()] = 2;
    assert_eq!(histogram.counts, expected);
    assert_eq!(
        counters.value("command.rally.table.OpenMatch.opened"),
        Some(6)
    );
}

#[test]
fn the_default_sink_records_nothing() {
    let sink = Sink::default();
    sink.carried("west-watches", spindle_telemetry::Carried::Sent);
    assert_eq!(format!("{sink:?}"), "Sink(none)");
}

/// A store call [`Seen`] took: what it named, its operation, when it started and how long it took.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SeenStore {
    name: String,
    op: StoreOp,
    started: Instant,
    elapsed: Duration,
}

/// A decision [`Seen`] took.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SeenDecision {
    command: String,
    started: Instant,
    elapsed: Duration,
}

/// A telemetry that keeps every store call and decision it is given, and hands every record on
/// to the counters.
struct Seen {
    counters: Arc<Counters>,
    stored: Mutex<Vec<SeenStore>>,
    decided: Mutex<Vec<SeenDecision>>,
}

impl Seen {
    fn new(counters: Arc<Counters>) -> Arc<Self> {
        Arc::new(Self {
            counters,
            stored: Mutex::new(Vec::new()),
            decided: Mutex::new(Vec::new()),
        })
    }

    fn stored(&self) -> Vec<SeenStore> {
        std::mem::take(&mut *self.stored.lock().expect("the records"))
    }
}

impl Telemetry for Seen {
    fn record(&self, record: Record<'_>) {
        match record {
            Record::Stored {
                name,
                op,
                started,
                elapsed,
            } => self.stored.lock().expect("the records").push(SeenStore {
                name: name.to_owned(),
                op,
                started,
                elapsed,
            }),
            Record::Decided {
                command,
                started,
                elapsed,
            } => self
                .decided
                .lock()
                .expect("the records")
                .push(SeenDecision {
                    command: command.to_owned(),
                    started,
                    elapsed,
                }),
            _ => {}
        }
        self.counters.record(record);
    }
}

/// How long [`Slow`] takes over each write it lands.
const WRITE_SLEEP: Duration = Duration::from_millis(20);

/// A memory store that sleeps [`WRITE_SLEEP`] in each commit it lands.
#[derive(Default)]
struct Slow(MemoryStore);

impl Store for Slow {
    fn load(&mut self, entity: &str, identity: &Value) -> Result<Option<Stored>, StoreError> {
        self.0.load(entity, identity)
    }

    fn commit(&mut self, change: &Change) -> Result<(), StoreError> {
        self.0.commit(change)?;
        std::thread::sleep(WRITE_SLEEP);
        Ok(())
    }

    fn remove(&mut self, removal: &Removal) -> Result<(), StoreError> {
        self.0.remove(removal)
    }

    fn scan(&mut self, entity: &str) -> Result<spindle_kernel::Scan, StoreError> {
        self.0.scan(entity)
    }
}

/// `started` lies in `[before, after]`, and `elapsed` within what is left of it.
fn within(started: Instant, elapsed: Duration, before: Instant, after: Instant) {
    assert!(
        before <= started && started <= after,
        "{started:?} is not in [{before:?}, {after:?}]"
    );
    assert!(started + elapsed <= after, "{elapsed:?} ran past {after:?}");
}

/// story:store-and-kernel-durations: each load, scan and landed write through `CountingStore`
/// is recorded as a `Record::Stored` naming its entity and operation, with the instant it
/// started and how long it took; a group of writes is one sample per write, the call's time
/// shared between them.
#[test]
fn a_store_call_is_recorded_with_its_start() {
    let loaded = spindle_spec::load(&rally()).expect("rally compiles");
    let counters = table(&loaded.ir);
    let seen = Seen::new(counters.clone());
    let mut store = CountingStore::new(MemoryStore::default(), Sink::new(seen.clone()));
    const MATCH: &str = "rally.table.Match";
    let change = |identity: &str, expected: Option<u64>| Change {
        entity: MATCH.to_owned(),
        identity: json!(identity),
        expected,
        row: Row {
            state: "Playing".to_owned(),
            fields: [("ball_x".to_owned(), json!(4))].into_iter().collect(),
        },
        events: Vec::new(),
        scanned: Vec::new(),
    };

    let before = Instant::now();
    assert!(store.load(MATCH, &json!("m1")).expect("a load").is_none());
    let after = Instant::now();
    let [load] = <[SeenStore; 1]>::try_from(seen.stored()).expect("one record");
    assert_eq!((load.name.as_str(), load.op), (MATCH, StoreOp::Read));
    within(load.started, load.elapsed, before, after);

    let before = Instant::now();
    store.commit(&change("m1", None)).expect("a commit");
    let after = Instant::now();
    let [commit] = <[SeenStore; 1]>::try_from(seen.stored()).expect("one record");
    assert_eq!((commit.name.as_str(), commit.op), (MATCH, StoreOp::Append));
    within(commit.started, commit.elapsed, before, after);

    let before = Instant::now();
    store.scan(MATCH).expect("a scan");
    let after = Instant::now();
    let [scan] = <[SeenStore; 1]>::try_from(seen.stored()).expect("one record");
    assert_eq!((scan.name.as_str(), scan.op), (MATCH, StoreOp::Read));
    within(scan.started, scan.elapsed, before, after);

    let before = Instant::now();
    store
        .commit_all(&[
            Write::Commit(change("m2", None)),
            Write::Commit(change("m3", None)),
        ])
        .expect("a group commits");
    let after = Instant::now();
    let group = seen.stored();
    assert_eq!(group.len(), 2, "one record per write: {group:?}");
    for write in &group {
        assert_eq!((write.name.as_str(), write.op), (MATCH, StoreOp::Append));
        within(write.started, write.elapsed * 2, before, after);
    }

    assert!(
        store.commit(&change("m1", None)).is_err(),
        "m1 exists, so the write is refused"
    );
    assert!(seen.stored().is_empty(), "a refused write lands nothing");

    let before = Instant::now();
    store
        .remove(&Removal {
            entity: MATCH.to_owned(),
            identity: json!("m3"),
            expected: 1,
            events: Vec::new(),
            scanned: Vec::new(),
        })
        .expect("a removal");
    let after = Instant::now();
    let [removal] = <[SeenStore; 1]>::try_from(seen.stored()).expect("one record");
    assert_eq!(
        (removal.name.as_str(), removal.op),
        (MATCH, StoreOp::Append)
    );
    within(removal.started, removal.elapsed, before, after);

    const MOVED: &str = "rally.table.BallMoved";
    let event = || spindle_kernel::Event {
        name: MOVED.to_owned(),
        payload: Map::new(),
    };
    let before = Instant::now();
    store
        .commit_events(&[event(), event()], &[])
        .expect("events without a row");
    let after = Instant::now();
    let events = seen.stored();
    assert_eq!(events.len(), 2, "one record per event: {events:?}");
    for appended in &events {
        assert_eq!(
            (appended.name.as_str(), appended.op),
            (MOVED, StoreOp::AppendEvent)
        );
        within(appended.started, appended.elapsed * 2, before, after);
    }

    let read = counters
        .histogram(&format!("store.{MATCH}.read.duration_us"))
        .expect("the read histogram");
    let append = counters
        .histogram(&format!("store.{MATCH}.append.duration_us"))
        .expect("the append histogram");
    let event_append = counters
        .histogram(&format!("event.{MOVED}.append.duration_us"))
        .expect("the event append histogram");
    assert_eq!(read.counts.iter().sum::<u64>(), 2, "{read:?}");
    assert_eq!(append.counts.iter().sum::<u64>(), 4, "{append:?}");
    assert_eq!(
        event_append.counts.iter().sum::<u64>(),
        2,
        "{event_append:?}"
    );
    assert_eq!(counters.uncatalogued(), 0);
}

/// story:store-and-kernel-durations: a command's decision is recorded as a `Record::Decided`
/// naming the command, with the instant it started and its time less the store time the
/// component's counters gained during the call.
#[test]
fn a_command_decision_is_recorded_with_its_start() {
    let loaded = spindle_spec::load(&rally()).expect("rally compiles");
    let ir = &loaded.ir;
    let counters = table(ir);
    let seen = Seen::new(counters.clone());
    let sink = Sink::new(seen.clone());
    let mut store = CountingStore::new(Slow::default(), sink.clone());

    let command = "rally.table.OpenMatch";
    let input = object(json!({"match_id": "m1", "target_score": 2}));
    let stored_before = counters.stored();
    let started = Instant::now();
    let result = spindle_kernel::execute(ir, &mut store, &mut NoExternals, command, &input);
    let elapsed = started.elapsed();
    let stored = counters.stored() - stored_before;
    sink.executed(command, &result, elapsed);
    sink.decided(command, started, elapsed, stored);
    assert_eq!(result.expect("the match opens").outcome, "opened");

    assert!(
        stored >= WRITE_SLEEP,
        "the store's time is kept: {stored:?}"
    );
    let decided = std::mem::take(&mut *seen.decided.lock().expect("the records"));
    let [decision] = <[SeenDecision; 1]>::try_from(decided).expect("one decision");
    assert_eq!(decision.command, command);
    assert_eq!(decision.started, started);
    assert_eq!(decision.elapsed, elapsed - stored);
    assert!(decision.elapsed < WRITE_SLEEP, "{decision:?}");
    let histogram = counters
        .histogram("command.rally.table.OpenMatch.decision.duration_us")
        .expect("the decision histogram");
    assert_eq!(histogram.counts.iter().sum::<u64>(), 1);
    assert_eq!(
        histogram.sum_us,
        u64::try_from(decision.elapsed.as_micros()).expect("micros")
    );
    assert_eq!(counters.uncatalogued(), 0);
}

/// How long [`Refusing`] takes over each count and each write it refuses.
const REFUSING_SLEEP: Duration = Duration::from_millis(10);

/// A memory store that takes [`REFUSING_SLEEP`] over each count, and over each write before it
/// refuses it.
#[derive(Default)]
struct Refusing(MemoryStore);

impl Refusing {
    fn refused<T>() -> Result<T, StoreError> {
        std::thread::sleep(REFUSING_SLEEP);
        Err(StoreError::Backend("refused".to_owned()))
    }
}

impl Store for Refusing {
    fn load(&mut self, entity: &str, identity: &Value) -> Result<Option<Stored>, StoreError> {
        self.0.load(entity, identity)
    }

    fn commit(&mut self, _: &Change) -> Result<(), StoreError> {
        Self::refused()
    }

    fn remove(&mut self, _: &Removal) -> Result<(), StoreError> {
        Self::refused()
    }

    fn commit_all(&mut self, _: &[Write]) -> Result<(), StoreError> {
        Self::refused()
    }

    fn commit_events(
        &mut self,
        _: &[spindle_kernel::Event],
        _: &[spindle_kernel::Scanned],
    ) -> Result<(), StoreError> {
        Self::refused()
    }

    fn scan(&mut self, entity: &str) -> Result<spindle_kernel::Scan, StoreError> {
        self.0.scan(entity)
    }

    fn counts(
        &mut self,
        entities: &[String],
    ) -> Result<std::collections::BTreeMap<String, usize>, StoreError> {
        std::thread::sleep(REFUSING_SLEEP);
        self.0.counts(entities)
    }
}

/// One store call made through a [`CountingStore`] of [`Refusing`]: whether it answered as the
/// store does.
type Call<'a> = Box<dyn Fn(&mut CountingStore<Refusing>) -> bool + 'a>;

/// story:store-and-kernel-durations, round 2 (F1, F2, F3): a store call that lands no sample
/// still adds its time to the store time a decision leaves out (`Counters::stored`): a write the
/// store refused, a count, and a read of an entity the component does not own. None of them is
/// a sample or counted uncatalogued.
#[test]
fn a_store_call_without_a_sample_still_counts_as_store_time() {
    let loaded = spindle_spec::load(&rally()).expect("rally compiles");
    let counters = table(&loaded.ir);
    let mut store = CountingStore::new(Refusing::default(), Sink::new(counters.clone()));
    const MATCH: &str = "rally.table.Match";
    let change = Change {
        entity: MATCH.to_owned(),
        identity: json!("m1"),
        expected: None,
        row: Row {
            state: "Playing".to_owned(),
            fields: std::collections::BTreeMap::new(),
        },
        events: Vec::new(),
        scanned: Vec::new(),
    };
    let removal = Removal {
        entity: MATCH.to_owned(),
        identity: json!("m1"),
        expected: 1,
        events: Vec::new(),
        scanned: Vec::new(),
    };
    let event = spindle_kernel::Event {
        name: "rally.table.BallMoved".to_owned(),
        payload: Map::new(),
    };
    let calls: [(&str, Call<'_>); 5] = [
        ("commit", Box::new(|store| store.commit(&change).is_err())),
        ("remove", Box::new(|store| store.remove(&removal).is_err())),
        (
            "commit_all",
            Box::new(|store| store.commit_all(&[Write::Commit(change.clone())]).is_err()),
        ),
        (
            "commit_events",
            Box::new(|store| {
                store
                    .commit_events(std::slice::from_ref(&event), &[])
                    .is_err()
            }),
        ),
        (
            "counts",
            Box::new(|store| store.counts(&[MATCH.to_owned()]).is_ok()),
        ),
    ];
    for (call, made) in calls {
        let before = counters.stored();
        assert!(made(&mut store), "{call} answers as the store did");
        let gained = counters.stored() - before;
        assert!(
            gained >= REFUSING_SLEEP,
            "{call}: the store's {REFUSING_SLEEP:?} is store time, but it gained {gained:?}"
        );
    }
    let before = counters.stored();
    store
        .scan("rally.west.Player")
        .expect("a scan of an entity rally-table does not own");
    assert!(counters.stored() > before, "the scan is store time");
    for histogram in counters.snapshot().histograms {
        assert!(
            histogram.counts.iter().all(|count| *count == 0),
            "no call landed a sample: {histogram:?}"
        );
    }
    assert_eq!(counters.uncatalogued(), 0);
}

/// One view read a [`Telemetry`] saw: the view, its result, its rows and its start.
type SeenView = (String, &'static str, u64, Instant);

/// What a [`Telemetry`] saw of each view read.
#[derive(Default)]
struct Views(Mutex<Vec<SeenView>>);

impl Telemetry for Views {
    fn record(&self, record: Record<'_>) {
        if let Record::Viewed {
            view,
            read,
            rows,
            started,
            ..
        } = record
        {
            self.0.lock().expect("the records").push((
                view.to_owned(),
                read.as_str(),
                rows,
                started,
            ));
        }
    }
}

/// story:view-read-families: `Sink::viewed` emits one `Record::Viewed` per read with the instant
/// it started, answered with its rows or refused with none; the counters count it by result,
/// time it either way, add only an answered read's rows, and take a view no catalogue entry of
/// the component names as uncatalogued.
#[test]
fn a_view_read_is_recorded_with_its_start_and_counted_by_result() {
    let loaded = spindle_spec::load(&rally()).expect("rally compiles");
    let seen = Arc::new(Views::default());
    let sink = Sink::new(seen.clone());
    let started = Instant::now();
    sink.viewed("rally.table.MatchState", Some(3), started);
    sink.viewed("rally.table.MatchState", None, started);
    assert_eq!(
        *seen.0.lock().expect("the records"),
        [
            ("rally.table.MatchState".to_owned(), "answered", 3, started),
            ("rally.table.MatchState".to_owned(), "refused", 0, started),
        ]
    );

    let counters = table(&loaded.ir);
    let sink = Sink::new(counters.clone());
    sink.viewed("rally.table.MatchState", Some(3), started);
    sink.viewed("rally.table.MatchState", None, started);
    assert_eq!(
        counters.value("view.rally.table.MatchState.answered"),
        Some(1)
    );
    assert_eq!(
        counters.value("view.rally.table.MatchState.refused"),
        Some(1)
    );
    assert_eq!(
        counters.value("view.rally.table.MatchState.rows_returned"),
        Some(3)
    );
    let timed = counters
        .histogram("view.rally.table.MatchState.duration_us")
        .expect("the read histogram");
    assert_eq!(timed.bounds, DURATION_BOUNDS_US);
    assert_eq!(timed.counts.iter().sum::<u64>(), 2);
    assert_eq!(counters.uncatalogued(), 0);
    sink.viewed("rally.west.PlayerState", Some(1), started);
    assert_eq!(
        counters.uncatalogued(),
        1,
        "rally-table does not own the west player's view"
    );
}

/// A delivery or a tick lag [`Timings`] took: its binding, its start instant or deadline, and its
/// duration.
type Timing = (String, Instant, Duration);

/// A telemetry that keeps every delivery and tick lag it is given.
#[derive(Default)]
struct Timings {
    delivered: Mutex<Vec<Timing>>,
    lagged: Mutex<Vec<Timing>>,
}

impl Telemetry for Timings {
    fn record(&self, record: Record<'_>) {
        match record {
            Record::Delivered {
                binding,
                started,
                elapsed,
            } => self.delivered.lock().expect("the records").push((
                binding.to_owned(),
                started,
                elapsed,
            )),
            Record::TickLag {
                binding,
                deadline,
                lag,
            } => self
                .lagged
                .lock()
                .expect("the records")
                .push((binding.to_owned(), deadline, lag)),
            _ => {}
        }
    }
}

/// story:binding-external-timer-durations D7: the sink's delivery and tick lag methods send one
/// `Record::Delivered` and one `Record::TickLag` with the binding, the start instant or deadline
/// and the duration given; the counters observe each in the binding's histogram on the
/// component whose command the binding invokes.
#[test]
fn delivered_and_tick_lag_records_are_emitted() {
    let started = Instant::now();
    let deadline = started + Duration::from_secs(1);
    let seen = Arc::new(Timings::default());
    let sink = Sink::new(seen.clone());
    sink.delivery("west-moves", started, Duration::from_micros(40_000));
    sink.tick_lag("tick", deadline, Duration::from_micros(250_000));
    assert_eq!(
        *seen.delivered.lock().expect("the records"),
        [(
            "west-moves".to_owned(),
            started,
            Duration::from_micros(40_000)
        )]
    );
    assert_eq!(
        *seen.lagged.lock().expect("the records"),
        [("tick".to_owned(), deadline, Duration::from_micros(250_000))]
    );

    let loaded = spindle_spec::load(&rally()).expect("rally compiles");
    let counters = table(&loaded.ir);
    let sink = Sink::new(counters.clone());
    sink.delivery("west-moves", started, Duration::from_micros(40_000));
    sink.tick_lag("tick", deadline, Duration::from_micros(250_000));
    for (name, micros) in [
        ("binding.west-moves.delivery.duration_us", 40_000),
        ("binding.tick.tick_lag_us", 250_000),
    ] {
        let histogram = counters
            .histogram(name)
            .unwrap_or_else(|| panic!("rally-table catalogues {name}"));
        assert_eq!(histogram.bounds, DURATION_BOUNDS_US, "{name}");
        assert_eq!(histogram.counts.iter().sum::<u64>(), 1, "{name}");
        assert_eq!(histogram.sum_us, micros, "{name}");
    }
    assert_eq!(counters.uncatalogued(), 0);
    sink.delivery("west-watches", started, Duration::ZERO);
    assert_eq!(
        counters.uncatalogued(),
        1,
        "rally-table does not run the command west-watches invokes"
    );
}
