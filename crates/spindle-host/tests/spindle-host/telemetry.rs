//! Each component's counters while rally plays in one process.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Map, Value, json};
use spindle_capability::Environment;
use spindle_host::{Cause, Host, ManualClock, Stores};
use spindle_kernel::{
    Change, Event, MemoryStore, Removal, Scanned, Store, StoreError, Stored, Write,
};

const TICKS: u64 = 20;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        other => panic!("not an object: {other}"),
    }
}

#[test]
fn a_played_match_is_counted_on_every_component() {
    let loaded = spindle_spec::load(&root().join("examples/rally/ess")).expect("rally compiles");
    let text = std::fs::read_to_string(root().join("examples/environments/laptop.toml"))
        .expect("laptop.toml reads");
    let environment = Environment::parse(&text).expect("an environment");
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let clock = Arc::new(ManualClock::new());
    let mut host = Host::new(loaded.ir, &environment, clock.clone(), state.path())
        .expect("laptop admits rally");
    let opened = host
        .submit(
            "rally.table.OpenMatch",
            object(json!({"match_id": "m1", "target_score": 99})),
        )
        .expect("the match opens");
    host.start("tick", object(json!({"match_id": "m1"})))
        .expect("the tick starts");

    let mut ticked = 0;
    let mut observed = 0;
    let mut reports = vec![opened];
    for _ in 0..TICKS {
        clock.advance(Duration::from_secs(1));
        reports.push(host.advance().expect("the host advances"));
    }
    for report in &reports {
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        ticked += report
            .ran
            .iter()
            .filter(|ran| matches!(ran.cause, Cause::Tick { .. }))
            .count() as u64;
        observed += report
            .ran
            .iter()
            .filter(|ran| ran.command == "rally.west.ObserveBall")
            .count() as u64
            + report
                .refused
                .iter()
                .filter(|refused| refused.command == "rally.west.ObserveBall")
                .count() as u64;
    }
    assert_eq!(ticked, TICKS);

    let table = host.counters("rally-table").expect("the table runs");
    let west = host.counters("rally-player-west").expect("west runs");
    assert_eq!(table.value("timer.tick.fired"), Some(TICKS));
    assert_eq!(table.value("timer.tick.late"), Some(0));
    assert_eq!(table.value("command.rally.table.OpenMatch.opened"), Some(1));
    let tick_outcomes = table
        .catalogue()
        .counters
        .iter()
        .filter(|counter| counter.name.starts_with("command.rally.table.Tick."))
        .filter_map(|counter| table.value(&counter.name))
        .sum::<u64>();
    assert_eq!(tick_outcomes, TICKS, "every tick is one Tick outcome");
    let moved = table
        .value("event.rally.table.BallMoved.appended")
        .expect("catalogued");
    assert!(moved > 0);
    assert_eq!(table.value("binding.west-watches.sent"), Some(moved));
    assert_eq!(west.value("binding.west-watches.delivered"), Some(moved));
    assert_eq!(
        observed, moved,
        "each delivery ran ObserveBall once, taken or refused"
    );
    assert!(table.value("store.rows_written") > Some(TICKS));
    assert!(table.value("store.bytes_written") > table.value("store.rows_written"));
    assert_eq!(
        west.value("binding.west-moves.sent"),
        table.value("binding.west-moves.delivered")
    );
    for component in ["rally-table", "rally-player-west", "rally-player-east"] {
        let counters = host.counters(component).expect("it runs");
        assert_eq!(counters.uncatalogued(), 0, "{component}");
    }
    assert!(host.counters("nowhere").is_none());
}

/// An environment that binds every store to `elsewhere`, which the host keeps in the stores the
/// test supplies.
fn elsewhere() -> Environment {
    Environment::parse(concat!(
        "format = \"spindle-environment/1\"\n",
        "name = \"elsewhere\"\n",
        "os = \"linux\"\n",
        "arch = \"x86_64\"\n",
        "\n",
        "[provides]\n",
        "\"store.durable\" = [\"elsewhere\"]\n",
        "\"store.ephemeral\" = [\"elsewhere\"]\n",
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

/// What one supplied store was asked: the loads and scans of each entity, and the writes that
/// landed, by entity, and the events a write without a row landed, by event.
#[derive(Debug, Default)]
struct Asked {
    reads: BTreeMap<String, u64>,
    writes: BTreeMap<String, u64>,
    events: BTreeMap<String, u64>,
}

/// A memory store that tallies what it is asked ([`Asked`]) while the host writes through it.
#[derive(Clone, Default)]
struct Tally {
    store: Arc<Mutex<MemoryStore>>,
    asked: Arc<Mutex<Asked>>,
}

impl Tally {
    fn asked(&self) -> std::sync::MutexGuard<'_, Asked> {
        self.asked.lock().expect("the tally")
    }

    fn inner(&self) -> std::sync::MutexGuard<'_, MemoryStore> {
        self.store.lock().expect("the store")
    }
}

fn add(tally: &mut BTreeMap<String, u64>, name: &str) {
    *tally.entry(name.to_owned()).or_default() += 1;
}

impl Store for Tally {
    fn load(&mut self, entity: &str, identity: &Value) -> Result<Option<Stored>, StoreError> {
        add(&mut self.asked().reads, entity);
        self.inner().load(entity, identity)
    }

    fn scan(&mut self, entity: &str) -> Result<spindle_kernel::Scan, StoreError> {
        add(&mut self.asked().reads, entity);
        self.inner().scan(entity)
    }

    /// Not a read the story times: the host counts each entity's rows once when it opens.
    fn counts(&mut self, entities: &[String]) -> Result<BTreeMap<String, usize>, StoreError> {
        self.inner().counts(entities)
    }

    fn commit(&mut self, change: &Change) -> Result<(), StoreError> {
        self.inner().commit(change)?;
        add(&mut self.asked().writes, &change.entity);
        Ok(())
    }

    fn remove(&mut self, removal: &Removal) -> Result<(), StoreError> {
        self.inner().remove(removal)?;
        add(&mut self.asked().writes, &removal.entity);
        Ok(())
    }

    fn commit_all(&mut self, writes: &[Write]) -> Result<(), StoreError> {
        self.inner().commit_all(writes)?;
        let mut asked = self.asked();
        for write in writes {
            match write {
                Write::Commit(change) => add(&mut asked.writes, &change.entity),
                Write::Remove(removal) => add(&mut asked.writes, &removal.entity),
            }
        }
        Ok(())
    }

    fn commit_events(&mut self, events: &[Event], scanned: &[Scanned]) -> Result<(), StoreError> {
        self.inner().commit_events(events, scanned)?;
        let mut asked = self.asked();
        for event in events {
            add(&mut asked.events, &event.name);
        }
        Ok(())
    }

    fn attribute(&mut self, origin: Option<spindle_kernel::Origin>) {
        self.inner().attribute(origin);
    }

    fn outcome(&mut self, outcome: &str) {
        self.inner().outcome(outcome);
    }

    fn events_after(
        &mut self,
        position: u64,
        limit: usize,
    ) -> Result<Vec<spindle_kernel::Committed>, StoreError> {
        self.inner().events_after(position, limit)
    }

    fn events_head(&mut self) -> Result<u64, StoreError> {
        self.inner().events_head()
    }

    fn events_id(&mut self) -> Result<u64, StoreError> {
        self.inner().events_id()
    }
}

/// The observations of the histogram `name` of `component`'s counters: its `_count`.
fn observed(host: &Host, component: &str, name: &str) -> u64 {
    host.counters(component)
        .unwrap_or_else(|| panic!("{component} runs"))
        .histogram(name)
        .unwrap_or_else(|| panic!("{component} catalogues {name}"))
        .counts
        .iter()
        .sum()
}

/// story:store-and-kernel-durations: after a scripted sequence on rally, each component's store
/// read and append histograms count, per entity, exactly the loads and scans its store was asked
/// and the writes it landed, and the event append histogram the events a write without a row
/// landed.
#[test]
fn store_reads_and_appends_are_timed() {
    const COMPONENTS: [&str; 3] = ["rally-table", "rally-player-west", "rally-player-east"];
    let loaded = spindle_spec::load(&root().join("examples/rally/ess")).expect("rally compiles");
    let ir = loaded.ir.clone();
    let tallies = COMPONENTS.map(|_| Tally::default());
    let stores = COMPONENTS
        .iter()
        .zip(&tallies)
        .map(|(component, tally)| {
            (
                (*component).to_owned(),
                Box::new(tally.clone()) as Box<dyn Store>,
            )
        })
        .collect::<Stores>();
    let clock = Arc::new(ManualClock::new());
    let mut host = Host::supplied(loaded.ir, &elsewhere(), clock.clone(), None, stores)
        .unwrap_or_else(|error| panic!("the host opens on the supplied stores: {error}"));
    host.submit(
        "rally.table.OpenMatch",
        object(json!({"match_id": "m1", "target_score": 99})),
    )
    .expect("the match opens");
    host.start("tick", object(json!({"match_id": "m1"})))
        .expect("the tick starts");
    for _ in 0..5 {
        clock.advance(Duration::from_secs(1));
        let report = host.advance().expect("the host advances");
        assert!(report.failed.is_empty(), "{:?}", report.failed);
    }
    host.view("rally.table.MatchState", &json!("m1"))
        .expect("the view reads")
        .expect("the match is shown");

    let mut timed = 0;
    for (component, tally) in COMPONENTS.iter().zip(&tallies) {
        let asked = tally.asked();
        let declared = ir
            .components()
            .values()
            .find(|declared| declared.name.as_str() == *component)
            .expect("declared");
        for entity in ir
            .entities()
            .values()
            .filter(|entity| declared.owns.contains(&entity.domain))
        {
            let entity = entity.name.to_string();
            let reads = asked.reads.get(&entity).copied().unwrap_or(0);
            let writes = asked.writes.get(&entity).copied().unwrap_or(0);
            assert_eq!(
                observed(
                    &host,
                    component,
                    &format!("store.{entity}.read.duration_us")
                ),
                reads,
                "{component}: the reads of {entity}"
            );
            assert_eq!(
                observed(
                    &host,
                    component,
                    &format!("store.{entity}.append.duration_us")
                ),
                writes,
                "{component}: the writes of {entity}"
            );
            timed += reads + writes;
        }
        for (event, count) in &asked.events {
            assert_eq!(
                observed(
                    &host,
                    component,
                    &format!("event.{event}.append.duration_us")
                ),
                *count,
                "{component}: the appends of {event}"
            );
        }
        let unowned = asked
            .reads
            .keys()
            .chain(asked.writes.keys())
            .filter(|entity| {
                !ir.entities().values().any(|owned| {
                    owned.name.to_string() == **entity && declared.owns.contains(&owned.domain)
                })
            })
            .collect::<Vec<_>>();
        assert!(unowned.is_empty(), "{component} was asked of {unowned:?}");
        let counters = host.counters(component).expect("it runs");
        assert_eq!(counters.uncatalogued(), 0, "{component}");
    }
    assert!(timed > 10, "the sequence read and wrote: {timed}");
    let table = tallies[0].asked();
    assert!(
        table.reads.get("rally.table.Match").copied().unwrap_or(0) > 5
            && table.writes.get("rally.table.Match").copied().unwrap_or(0) > 5,
        "every tick loads and writes the match: {table:?}"
    );
}

/// The rally components, each with the view it owns: the table the match's, each player its own.
const RALLY_VIEWS: [(&str, &str); 3] = [
    ("rally-table", "rally.table.MatchState"),
    ("rally-player-west", "rally.west.PlayerState"),
    ("rally-player-east", "rally.east.PlayerState"),
];

/// A rally host on the laptop environment with the match `m1` open and five ticks played, so
/// each player holds a row; its state directory with it.
fn rally_played() -> (Host, tempfile::TempDir) {
    let loaded = spindle_spec::load(&root().join("examples/rally/ess")).expect("rally compiles");
    let text = std::fs::read_to_string(root().join("examples/environments/laptop.toml"))
        .expect("laptop.toml reads");
    let environment = Environment::parse(&text).expect("an environment");
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let clock = Arc::new(ManualClock::new());
    let mut host = Host::new(loaded.ir, &environment, clock.clone(), state.path())
        .expect("laptop admits rally");
    host.submit(
        "rally.table.OpenMatch",
        object(json!({"match_id": "m1", "target_score": 99})),
    )
    .expect("the match opens");
    host.start("tick", object(json!({"match_id": "m1"})))
        .expect("the tick starts");
    for _ in 0..5 {
        clock.advance(Duration::from_secs(1));
        let report = host.advance().expect("the host advances");
        assert!(report.failed.is_empty(), "{:?}", report.failed);
    }
    (host, state)
}

/// The value of the counter `name` of `component`'s counters; a test failure where the
/// catalogue has no such counter.
fn counted(host: &Host, component: &str, name: &str) -> u64 {
    host.counters(component)
        .unwrap_or_else(|| panic!("{component} runs"))
        .value(name)
        .unwrap_or_else(|| panic!("{component} catalogues no counter {name}"))
}

/// The reads of `view` with the result `result` (`answered` or `refused`) on `component`: the
/// counter `spindle_view_reads_total{component,domain,kind="view",name,result}` exposes.
fn view_reads(host: &Host, component: &str, view: &str, result: &str) -> u64 {
    counted(host, component, &format!("view.{view}.{result}"))
}

/// The rows the answered reads of `view` on `component` returned: the counter
/// `spindle_view_rows_returned_total` exposes.
fn rows_returned(host: &Host, component: &str, view: &str) -> u64 {
    counted(host, component, &format!("view.{view}.rows_returned"))
}

/// Every view read count of every rally component, by component, view and result.
fn every_view_read(host: &Host) -> BTreeMap<(String, String, String), u64> {
    let mut counts = BTreeMap::new();
    for (component, view) in RALLY_VIEWS {
        for result in ["answered", "refused"] {
            counts.insert(
                (component.to_owned(), view.to_owned(), result.to_owned()),
                view_reads(host, component, view, result),
            );
        }
    }
    counts
}

/// story:view-read-families: three `Host::view` reads of `MatchState` and two `Host::list` reads
/// of a player's view are counted under each view's name as answered, on the component that owns
/// its source, and the catalogue takes every read (none is uncatalogued: the catalogue's rule
/// for which component owns a view is the host's).
#[test]
fn view_reads_are_counted_by_view() {
    let (mut host, _state) = rally_played();
    for _ in 0..3 {
        host.view("rally.table.MatchState", &json!("m1"))
            .expect("the view reads")
            .expect("the match is shown");
    }
    for _ in 0..2 {
        host.list("rally.west.PlayerState").expect("the list reads");
    }
    assert_eq!(
        view_reads(&host, "rally-table", "rally.table.MatchState", "answered"),
        3
    );
    assert_eq!(
        view_reads(
            &host,
            "rally-player-west",
            "rally.west.PlayerState",
            "answered"
        ),
        2
    );
    assert_eq!(
        view_reads(
            &host,
            "rally-player-east",
            "rally.east.PlayerState",
            "answered"
        ),
        0
    );
    for (component, view) in RALLY_VIEWS {
        assert_eq!(view_reads(&host, component, view, "refused"), 0, "{view}");
        assert_eq!(
            host.counters(component).expect("it runs").uncatalogued(),
            0,
            "{component}"
        );
    }
}

/// story:view-read-families: one read through `Host::reader().listed_with` adds exactly 1 to
/// its view's answered series, and no other view read series moves; `Reader::list` reads through
/// `listed_with` and counts once too.
#[test]
fn a_read_beside_the_host_is_counted_once() {
    let (host, _state) = rally_played();
    let reader = host.reader();
    let before = every_view_read(&host);
    reader
        .listed_with("rally.table.MatchState", &Map::new())
        .expect("the reader reads the view");
    let mut expected = before.clone();
    *expected
        .get_mut(&(
            "rally-table".to_owned(),
            "rally.table.MatchState".to_owned(),
            "answered".to_owned(),
        ))
        .expect("the series") += 1;
    assert_eq!(every_view_read(&host), expected);
    reader
        .list("rally.west.PlayerState")
        .expect("the reader lists the view");
    *expected
        .get_mut(&(
            "rally-player-west".to_owned(),
            "rally.west.PlayerState".to_owned(),
            "answered".to_owned(),
        ))
        .expect("the series") += 1;
    assert_eq!(every_view_read(&host), expected);
    for (component, _) in RALLY_VIEWS {
        assert_eq!(
            host.counters(component).expect("it runs").uncatalogued(),
            0,
            "{component}"
        );
    }
}

/// story:view-read-families: the rows returned are the rows the scripted reads answered, summed:
/// a one-row read adds 1 when found and 0 when absent, a list the rows of its answer.
#[test]
fn rows_returned_follow_the_answer() {
    let (mut host, _state) = rally_played();
    let mut answered: BTreeMap<&str, u64> = BTreeMap::new();
    let found = host
        .view("rally.table.MatchState", &json!("m1"))
        .expect("the view reads");
    assert!(found.is_some(), "the match is shown");
    *answered.entry("rally.table.MatchState").or_default() += u64::from(found.is_some());
    let absent = host
        .view("rally.table.MatchState", &json!("no-such-match"))
        .expect("the view reads");
    assert!(absent.is_none(), "no match is shown: {absent:?}");
    *answered.entry("rally.table.MatchState").or_default() += u64::from(absent.is_some());
    for view in ["rally.table.MatchState", "rally.west.PlayerState"] {
        let rows = host.list(view).expect("the list reads");
        *answered.entry(view).or_default() += rows.len() as u64;
    }
    let rows = host
        .reader()
        .listed_with("rally.east.PlayerState", &Map::new())
        .expect("the reader reads the view")
        .rows;
    *answered.entry("rally.east.PlayerState").or_default() += rows.len() as u64;
    let mut total = 0;
    for (component, view) in RALLY_VIEWS {
        let expected = answered.get(view).copied().unwrap_or(0);
        assert_eq!(rows_returned(&host, component, view), expected, "{view}");
        total += expected;
    }
    assert!(
        total >= 2,
        "the reads answered the match once by its identity and once in its list: {answered:?}"
    );
}

/// story:view-read-families: each view's read histogram counts every read, answered and
/// refused alike, on the duration bounds of every other histogram.
#[test]
fn every_view_read_is_timed() {
    let (mut host, _state) = rally_played();
    host.view("rally.table.MatchState", &json!("m1"))
        .expect("the view reads");
    host.list("rally.west.PlayerState").expect("the list reads");
    host.reader()
        .list("rally.east.PlayerState")
        .expect("the reader lists the view");
    // A parameter the view does not declare: the view is found, and the read refused.
    let refused = host.list_with("rally.table.MatchState", &object(json!({"wanted": "x"})));
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(
        view_reads(&host, "rally-table", "rally.table.MatchState", "refused"),
        1
    );
    for (component, view) in RALLY_VIEWS {
        let reads = view_reads(&host, component, view, "answered")
            + view_reads(&host, component, view, "refused");
        assert!(reads > 0, "{view} was read");
        let name = format!("view.{view}.duration_us");
        let histogram = host
            .counters(component)
            .expect("it runs")
            .histogram(&name)
            .unwrap_or_else(|| panic!("{component} catalogues no histogram {name}"));
        assert_eq!(histogram.bounds, spindle_telemetry::DURATION_BOUNDS_US);
        assert_eq!(observed(&host, component, &name), reads, "{view}");
    }
}

/// story:binding-external-timer-durations: once the match is opened and ticked in one host,
/// each event binding's delivery histogram, on the component whose command it invokes, counts
/// exactly the envelopes it delivered (`spindle_bindings_total{carried="delivered"}`).
#[test]
fn binding_delivery_is_timed_per_binding() {
    let (host, _state) = rally_played();
    let ir = spindle_spec::load(&root().join("examples/rally/ess"))
        .expect("rally compiles")
        .ir;
    let mut delivered_in_all = 0;
    let mut bindings = 0;
    for binding in ir.bindings().values() {
        if binding.cause.event().is_none() {
            continue;
        }
        let command = binding.command.to_string();
        let receiver = ir
            .components()
            .values()
            .find(|component| {
                component
                    .accepts
                    .iter()
                    .any(|accepted| accepted.to_string() == command)
            })
            .expect("a component accepts the command")
            .name
            .to_string();
        let name = binding.name.as_str();
        let delivered = counted(&host, &receiver, &format!("binding.{name}.delivered"));
        let histogram = format!("binding.{name}.delivery.duration_us");
        assert_eq!(
            observed(&host, &receiver, &histogram),
            delivered,
            "{receiver}: the deliveries of {name}"
        );
        // Its series carry `domain` (the invoked command's: ESS declares bindings above the
        // domains), `kind="binding"` and `name`, the binding id.
        let counters = host.counters(&receiver).expect("it runs");
        let key = &counters
            .catalogue()
            .counters
            .iter()
            .find(|counter| counter.name == histogram)
            .expect("catalogued")
            .key;
        assert_eq!(
            *key,
            spindle_telemetry::Key::Delivery {
                domain: ir.command(&binding.command).domain.name().to_string(),
                binding: name.to_owned(),
            }
        );
        delivered_in_all += delivered;
        bindings += 1;
    }
    assert_eq!(bindings, 4, "rally's four event bindings");
    assert!(delivered_in_all > 0, "the ticks led to deliveries");
    for (component, _) in RALLY_VIEWS {
        assert_eq!(
            host.counters(component).expect("it runs").uncatalogued(),
            0,
            "{component}"
        );
    }
}

/// story:binding-external-timer-durations: the tick lag is read from the injected clock, from
/// the tick's deadline to its command starting.
#[test]
fn tick_lag_reads_the_injected_clock() {
    let loaded = spindle_spec::load(&root().join("examples/rally/ess")).expect("rally compiles");
    let text = std::fs::read_to_string(root().join("examples/environments/laptop.toml"))
        .expect("laptop.toml reads");
    let environment = Environment::parse(&text).expect("an environment");
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let clock = Arc::new(ManualClock::new());
    let mut host = Host::new(loaded.ir, &environment, clock.clone(), state.path())
        .expect("laptop admits rally");
    host.submit(
        "rally.table.OpenMatch",
        object(json!({"match_id": "m1", "target_score": 99})),
    )
    .expect("the match opens");
    host.start("tick", object(json!({"match_id": "m1"})))
        .expect("the tick starts");
    // The first deadline is one period, 1 s, after the start: the clock passes it by 250 ms.
    clock.advance(Duration::from_millis(1_250));
    let report = host.advance().expect("the host advances");
    assert_eq!(
        report
            .ran
            .iter()
            .filter(|ran| matches!(ran.cause, Cause::Tick { .. }))
            .count(),
        1,
        "one tick ran: {report:?}"
    );
    let lag = host
        .counters("rally-table")
        .expect("the table runs")
        .histogram("binding.tick.tick_lag_us")
        .expect("the table catalogues the tick lag of tick");
    let at = spindle_telemetry::DURATION_BOUNDS_US
        .iter()
        .position(|bound| *bound == 250_000)
        .expect("a bound at 0.25 s");
    let mut expected = vec![0; lag.counts.len()];
    expected[at] = 1;
    assert_eq!(
        lag.counts, expected,
        "one sample in the bucket holding 0.25 s"
    );
    assert_eq!(lag.sum_us, 250_000);
}

/// story:deployed-queue-gauges D3, D4: a telemetry frame's queue reading, on the instance's
/// clock: an entry is listed from the first reading that finds it above 0, then at 0 too, and one
/// never above 0 is not listed.
#[test]
fn a_queue_reading_lists_an_entry_from_its_first_value() {
    use spindle_host::{Clock, Outboxed, PendingTick, QueueListing, Queues, Unacknowledged};
    use spindle_telemetry::{BindingGauge, OutboxReading};

    let clock = ManualClock::new();
    let snapshot = |envelopes: usize, staged: bool, pending: bool| Queues {
        outboxes: vec![Outboxed {
            component: "notice-source".to_owned(),
            envelopes,
            oldest: staged.then(|| clock.wall()),
        }],
        unacknowledged: vec![Unacknowledged {
            component: "notice-source".to_owned(),
            domain: "notice.sink".to_owned(),
            binding: "pin-post".to_owned(),
            envelopes: 0,
        }],
        ticks: vec![PendingTick {
            component: "notice-source".to_owned(),
            domain: "notice.source".to_owned(),
            binding: "beat".to_owned(),
            from: pending.then(|| clock.now()),
        }],
    };
    let first = snapshot(3, true, true);
    clock.advance(Duration::from_secs(7));
    let mut listing = QueueListing::new();
    let reading = listing.reading(&first, &clock);
    assert_eq!(
        reading.outbox,
        Some(OutboxReading {
            envelopes: 3,
            oldest_age_us: Some(7_000_000),
        })
    );
    let tick = |value: u64| BindingGauge {
        binding: "beat".to_owned(),
        value,
    };
    assert_eq!(reading.pending_ticks, [tick(1)]);
    assert!(reading.unacknowledged.is_empty(), "{reading:?}");

    let idle = listing.reading(&snapshot(0, false, false), &clock);
    assert_eq!(
        idle.outbox,
        Some(OutboxReading {
            envelopes: 0,
            oldest_age_us: Some(0),
        })
    );
    assert_eq!(idle.pending_ticks, [tick(0)]);
    assert!(idle.unacknowledged.is_empty(), "{idle:?}");
}
