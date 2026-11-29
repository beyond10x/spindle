//! Adversary, wave 39 unit 4 (`story:store-and-kernel-durations`): the decision histogram leaves
//! out every store time of the call, and the store timing reports nothing the catalogue lacks.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Map, Value, json};
use spindle_capability::Environment;
use spindle_host::{Host, ManualClock, Stores};
use spindle_kernel::{Change, MemoryStore, Removal, Store, StoreError, Stored};

/// How long [`SlowFailure`] takes before it refuses a write.
const FAILED_WRITE: Duration = Duration::from_millis(50);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn notebooks() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/notebooks")
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        other => panic!("not an object: {other}"),
    }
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

/// A memory store whose every write takes [`FAILED_WRITE`] and is then refused, as a store whose
/// backend fails a commit after the round trip (a PostgreSQL serialization failure, a SQLite
/// file that cannot be written).
#[derive(Default)]
struct SlowFailure(MemoryStore);

impl Store for SlowFailure {
    fn load(&mut self, entity: &str, identity: &Value) -> Result<Option<Stored>, StoreError> {
        self.0.load(entity, identity)
    }

    fn commit(&mut self, _change: &Change) -> Result<(), StoreError> {
        std::thread::sleep(FAILED_WRITE);
        Err(StoreError::Backend("the commit failed".to_owned()))
    }

    fn remove(&mut self, _removal: &Removal) -> Result<(), StoreError> {
        std::thread::sleep(FAILED_WRITE);
        Err(StoreError::Backend("the removal failed".to_owned()))
    }

    fn scan(&mut self, entity: &str) -> Result<spindle_kernel::Scan, StoreError> {
        self.0.scan(entity)
    }
}

/// The decision histogram is "the kernel's decision with the time its stores took during the
/// call left out". A write the store took 50 ms over and then refused is store time of the call
/// as much as one it landed, so the decision of the command stays well under 50 ms.
#[test]
fn a_failed_write_is_left_out_of_the_decision() {
    let ir = spindle_spec::load(&notebooks())
        .expect("the notebooks fixture compiles")
        .ir;
    let stores = Stores::from([(
        "desk".to_owned(),
        Box::new(SlowFailure::default()) as Box<dyn Store>,
    )]);
    let mut host = Host::supplied(ir, &elsewhere(), Arc::new(ManualClock::new()), None, stores)
        .unwrap_or_else(|error| panic!("the host opens on the supplied store: {error}"));
    // The command runs; its one write takes 50 ms and is refused, whatever the host answers.
    let _ = host.submit(
        "desk.notebooks.OpenNotebook",
        object(json!({"title": "Field notes"})),
    );
    let counters = host.counters("desk").expect("desk runs");
    let whole = counters
        .histogram("command.desk.notebooks.OpenNotebook.duration_us")
        .expect("the command histogram");
    let decision = counters
        .histogram("command.desk.notebooks.OpenNotebook.decision.duration_us")
        .expect("the decision histogram");
    assert_eq!(whole.counts.iter().sum::<u64>(), 1, "{whole:?}");
    assert!(
        whole.sum_us >= FAILED_WRITE.as_micros() as u64,
        "the command took the failed write's 50 ms: {whole:?}"
    );
    assert_eq!(decision.counts.iter().sum::<u64>(), 1, "{decision:?}");
    assert!(
        decision.sum_us < FAILED_WRITE.as_micros() as u64 / 2,
        "the decision holds the 50 ms the store took over the write it refused: {decision:?}"
    );
}

/// A record whose name the catalogue lacks "is a bug in whatever reported it"
/// (`Counters::uncatalogued`). A reset of a host given its stores (`POST /api/reset` on
/// PostgreSQL) scans every entity of the specification in every component's store; each scan of
/// an entity another component owns is now a `Record::Stored` no catalogue entry takes.
#[test]
fn a_reset_of_supplied_stores_reports_nothing_uncatalogued() {
    const COMPONENTS: [&str; 3] = ["rally-table", "rally-player-west", "rally-player-east"];
    let loaded = spindle_spec::load(&root().join("examples/rally/ess")).expect("rally compiles");
    let stores = COMPONENTS
        .iter()
        .map(|component| {
            (
                (*component).to_owned(),
                Box::new(MemoryStore::default()) as Box<dyn Store>,
            )
        })
        .collect::<Stores>();
    let mut host = Host::supplied(
        loaded.ir,
        &elsewhere(),
        Arc::new(ManualClock::new()),
        None,
        stores,
    )
    .unwrap_or_else(|error| panic!("the host opens on the supplied stores: {error}"));
    host.submit(
        "rally.table.OpenMatch",
        object(json!({"match_id": "m1", "target_score": 99})),
    )
    .expect("the match opens");
    for component in COMPONENTS {
        assert_eq!(
            host.counters(component).expect("it runs").uncatalogued(),
            0,
            "{component} before the reset"
        );
    }
    host.reset().expect("the reset");
    let uncatalogued = COMPONENTS
        .iter()
        .map(|component| {
            (
                *component,
                host.counters(component).expect("it runs").uncatalogued(),
            )
        })
        .collect::<Vec<_>>();
    assert!(
        uncatalogued.iter().all(|(_, count)| *count == 0),
        "a reset reported records no catalogue holds: {uncatalogued:?}"
    );
}

/// How long [`SlowReads`] takes over each load and scan.
const SLOW_READ: Duration = Duration::from_millis(30);

/// A memory store that takes [`SLOW_READ`] over each load and scan.
#[derive(Default)]
struct SlowReads(MemoryStore);

impl Store for SlowReads {
    fn load(&mut self, entity: &str, identity: &Value) -> Result<Option<Stored>, StoreError> {
        std::thread::sleep(SLOW_READ);
        self.0.load(entity, identity)
    }

    fn commit(&mut self, change: &Change) -> Result<(), StoreError> {
        self.0.commit(change)
    }

    fn remove(&mut self, removal: &Removal) -> Result<(), StoreError> {
        self.0.remove(removal)
    }

    fn scan(&mut self, entity: &str) -> Result<spindle_kernel::Scan, StoreError> {
        std::thread::sleep(SLOW_READ);
        self.0.scan(entity)
    }
}

/// A command that reads another component's entity through `Routed` reads that component's
/// store; its read time is store time of the call and stays out of the decision of the command.
#[test]
fn a_read_of_another_components_store_is_left_out_of_the_decision() {
    let ir = spindle_spec::load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cross-component-reads"),
    )
    .expect("the cross-component fixture compiles")
    .ir;
    let stores = Stores::from([
        (
            "catalogue".to_owned(),
            Box::new(SlowReads::default()) as Box<dyn Store>,
        ),
        (
            "grants".to_owned(),
            Box::new(MemoryStore::default()) as Box<dyn Store>,
        ),
    ]);
    let mut host = Host::supplied(ir, &elsewhere(), Arc::new(ManualClock::new()), None, stores)
        .unwrap_or_else(|error| panic!("the host opens on the supplied stores: {error}"));
    host.submit(
        "access.resources.AddResource",
        object(json!({"resource_id": "r1", "name": "printer"})),
    )
    .expect("AddResource runs");
    let before = host.counters("catalogue").expect("catalogue runs").stored();
    host.submit(
        "access.grants.IssueGrant",
        object(json!({"grant_id": "g1", "holder": "ada", "name": "printer"})),
    )
    .expect("IssueGrant runs");
    let read = host
        .counters("catalogue")
        .expect("catalogue runs")
        .stored()
        .saturating_sub(before);
    assert!(
        read >= SLOW_READ,
        "IssueGrant read the catalogue's store: {read:?}"
    );
    let decision = host
        .counters("grants")
        .expect("grants runs")
        .histogram("command.access.grants.IssueGrant.decision.duration_us")
        .expect("the decision histogram");
    assert_eq!(decision.counts.iter().sum::<u64>(), 1, "{decision:?}");
    assert!(
        decision.sum_us < SLOW_READ.as_micros() as u64 / 2,
        "the decision holds the other store's read time: {decision:?}"
    );
}
