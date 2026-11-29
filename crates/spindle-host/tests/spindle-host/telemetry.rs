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
