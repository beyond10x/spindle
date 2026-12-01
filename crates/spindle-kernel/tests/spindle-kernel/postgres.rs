//! The PostgreSQL store (story postgres-store): the store contract, and components of one
//! database kept apart by their table prefix.
//!
//! The cases that reach a database are ignored without `SPINDLE_TEST_DATABASE_URL`, a loopback
//! PostgreSQL database whose role may create tables; `task check:postgres` runs them. Each case
//! writes under component names no earlier run used, so its tables start empty.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use spindle_kernel::{
    Change, Database, Fit, Lease, Misfit, PostgresStore, Removal, Row, Scan, Shape, Shapes, Store,
    Stored, Write, contract, postgres_prefix,
};

const NEEDS: &str = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres";

fn database() -> Database {
    let url = std::env::var("SPINDLE_TEST_DATABASE_URL")
        .expect("SPINDLE_TEST_DATABASE_URL names a loopback PostgreSQL (task check:postgres)");
    Database::new(url)
}

/// `stem` and letters no earlier run drew: a component name whose tables do not exist yet.
fn fresh(stem: &str) -> String {
    let letters: String = uuid::Uuid::new_v4()
        .simple()
        .to_string()
        .bytes()
        .take(12)
        .map(|byte| char::from(b'a' + byte % 26))
        .collect();
    format!("{stem}-{letters}")
}

fn open(database: &Database, component: &str) -> PostgresStore {
    PostgresStore::open(database, component, 1)
        .unwrap_or_else(|error| panic!("the store of {component} opens: {error}"))
}

fn created(side: &str) -> Change {
    Change {
        entity: "apart.match.Match".to_owned(),
        identity: json!("one"),
        expected: None,
        row: Row {
            state: "open".to_owned(),
            fields: BTreeMap::from([("side".to_owned(), json!(side))]),
        },
        events: Vec::new(),
        scanned: Vec::new(),
    }
}

fn side(stored: &Stored) -> &Value {
    &stored.row.fields["side"]
}

#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn the_postgres_store_passes_the_contract() {
    let _ = NEEDS;
    let database = database();
    assert!(!contract::CASES.is_empty());
    for case in contract::CASES {
        let mut store = open(&database, &fresh("contract"));
        (case.run)(&mut store);
    }
}

#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn two_components_share_a_database_apart() {
    let database = database();
    let (west, east) = (fresh("west"), fresh("east"));
    let mut first = open(&database, &west);
    let mut second = open(&database, &east);
    first
        .commit(&created("west"))
        .expect("west creates the match");
    second
        .commit(&created("east"))
        .expect("east creates a match of the same identity: it holds none");
    for (store, expected) in [(&mut first, "west"), (&mut second, "east")] {
        let loaded = store
            .load("apart.match.Match", &json!("one"))
            .expect("the store reads")
            .expect("the match is held");
        assert_eq!(side(&loaded), &json!(expected));
        let scan = store.scan("apart.match.Match").expect("the store scans");
        assert_eq!(scan.rows.len(), 1, "{expected} holds its own match only");
        assert_eq!(side(&scan.rows[0].1), &json!(expected));
    }
    drop(first);
    let mut reopened = open(&database, &west);
    let loaded = reopened
        .load("apart.match.Match", &json!("one"))
        .expect("the store reads")
        .expect("the match outlives the handle");
    assert_eq!(side(&loaded), &json!("west"));
}

/// A write transaction older than a commit, still open on the same database, does not hide the
/// commit from a scan: the scan right after it holds the row its version counts, without waiting.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_scan_holds_a_commit_while_an_older_transaction_is_open() {
    let database = database();
    let mut store = open(&database, &fresh("lagging"));
    let holder = older_transaction(Duration::from_millis(1500));
    store
        .commit(&created("west"))
        .expect("the match is created");
    let started = std::time::Instant::now();
    let scan = store.scan("apart.match.Match").expect("the store scans");
    let took = started.elapsed();
    assert_eq!(
        scan.rows.len(),
        1,
        "the scan holds the row its version counts"
    );
    assert_eq!(scan.version, 1, "the version counts the one write");
    assert!(
        took < std::time::Duration::from_millis(1000),
        "the scan waited {took:?} for the older transaction"
    );
    holder.join().expect("the older transaction ends");
}

/// Opens a write transaction on the test database from a connection of its own, and holds it
/// open for `held` once it took a transaction id; answers once it has, and the thread that ends
/// it.
fn older_transaction(held: Duration) -> std::thread::JoinHandle<()> {
    let url = database().url;
    let (opened, older) = std::sync::mpsc::channel();
    let holder = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        runtime.block_on(async {
            let (mut client, connection) = tokio_postgres::connect(&url, tokio_postgres::NoTls)
                .await
                .expect("a second connection");
            let driver = tokio::spawn(connection);
            let transaction = client.transaction().await.expect("a transaction");
            transaction
                .simple_query("SELECT pg_current_xact_id()")
                .await
                .expect("the transaction takes an id");
            opened.send(()).expect("the test waits");
            tokio::time::sleep(held).await;
            transaction.commit().await.expect("the transaction ends");
            drop(client);
            let _ = driver.await;
        });
    });
    older.recv().expect("the older transaction is open");
    holder
}

/// A write transaction older than a commit, still open anywhere on the server, does not hide the
/// commit's events from the store that committed them: eventlog's feed withholds them until that
/// transaction ends, and the store's read of them, and of its head, waits for it. The read of
/// its reading handle too.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_writer_reads_its_own_events_while_an_older_transaction_is_open() {
    let database = database();
    let mut store = open(&database, &fresh("own"));
    let reading = store
        .reading()
        .expect("a PostgreSQL store reads beside its writer");
    let holder = older_transaction(Duration::from_millis(1500));
    let mut change = created("west");
    change.events = vec![spindle_kernel::Event {
        name: "apart.match.Opened".to_owned(),
        payload: serde_json::Map::new(),
    }];
    store.commit(&change).expect("the match is created");
    let names = |committed: Vec<spindle_kernel::Committed>| {
        committed
            .into_iter()
            .map(|committed| committed.event.name)
            .collect::<Vec<_>>()
    };
    let own = store.events_after(0, usize::MAX).expect("the events read");
    let position = own.first().map(|committed| committed.position);
    assert_eq!(
        names(own),
        ["apart.match.Opened"],
        "the writer reads the event it committed"
    );
    assert_eq!(
        names(
            reading
                .events_after(0, usize::MAX)
                .expect("the events read")
        ),
        ["apart.match.Opened"],
        "the reading handle reads it too"
    );
    let head = store.events_head().expect("the head reads");
    assert!(
        position.is_some_and(|position| head >= position),
        "the head {head} is at or past the event's position {position:?}"
    );
    assert_eq!(
        reading.events_head().expect("the head reads"),
        head,
        "the reading handle's head"
    );
    holder.join().expect("the older transaction ends");
    assert_eq!(
        store
            .events_after(head, usize::MAX)
            .expect("the events read"),
        [],
        "no event committed before the head is after it"
    );
}

/// `story:leader-exits-promptly-on-sigterm` (D1 A): a read of the feed by position through the
/// reading handle, waiting for the store's own write that an older transaction withholds, gives
/// up once its stop flag is set and answers no event, while that transaction is still open: an
/// egress lane stopped at exit leaves its read at once.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_stopped_feed_read_returns_while_an_older_transaction_is_open() {
    let database = database();
    let mut store = open(&database, &fresh("stopped"));
    let reading = store
        .reading()
        .expect("a PostgreSQL store reads beside its writer");
    let holder = older_transaction(Duration::from_secs(2));
    let mut change = created("west");
    change.events = vec![spindle_kernel::Event {
        name: "apart.match.Opened".to_owned(),
        payload: serde_json::Map::new(),
    }];
    store.commit(&change).expect("the match is created");
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = Arc::clone(&stop);
    let (answered, answer) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        let placed = reading.events_placed_after_unless_stopped(0, 64, &stopping);
        let _ = answered.send((Instant::now(), placed.map(|placed| placed.len())));
    });
    assert!(
        answer.recv_timeout(Duration::from_millis(300)).is_err(),
        "the read waits for the store's own write, which the older transaction withholds"
    );
    let stopped = Instant::now();
    stop.store(true, Ordering::SeqCst);
    let (returned, placed) = answer
        .recv_timeout(Duration::from_millis(500))
        .expect("the stopped read returns within 0.5 s, the older transaction still open");
    assert!(
        returned.saturating_duration_since(stopped) < Duration::from_millis(500),
        "the read returned {:?} after its stop",
        returned.saturating_duration_since(stopped)
    );
    assert_eq!(
        placed.expect("the stopped read answers"),
        0,
        "it answers no event"
    );
    reader.join().expect("the reader ends");
    holder.join().expect("the older transaction ends");
}

/// The match created with one event, `apart.match.Opened`.
fn opened() -> Change {
    let mut change = created("west");
    change.events = vec![spindle_kernel::Event {
        name: "apart.match.Opened".to_owned(),
        payload: serde_json::Map::new(),
    }];
    change
}

/// The names of `committed`'s events.
fn names(committed: Vec<spindle_kernel::Committed>) -> Vec<String> {
    committed
        .into_iter()
        .map(|committed| committed.event.name)
        .collect()
}

/// `story:feed-wait-under-load`: a read of the feed whose write a write transaction older than it
/// holds back keeps waiting past its bound while that transaction runs, and answers the write
/// once it committed.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_feed_read_outlasts_its_bound_while_an_older_transaction_runs() {
    let database = database();
    let mut store = open(&database, &fresh("outlasting"));
    let bound = Duration::from_millis(300);
    store.feed_wait(bound, Duration::from_secs(10));
    let held = Duration::from_millis(1500);
    let holder = older_transaction(held);
    store.commit(&opened()).expect("the match is created");
    let started = Instant::now();
    let read = store.events_after(0, usize::MAX);
    let waited = started.elapsed();
    holder.join().expect("the older transaction ends");
    assert_eq!(
        names(read.expect("the read outlasts its bound and answers")),
        ["apart.match.Opened"],
        "the writer reads the event it committed"
    );
    assert!(
        waited > bound,
        "the read waited {waited:?}, no longer than its bound {bound:?}, though the older \
         transaction ran {held:?}"
    );
}

/// `story:feed-turn-wait-under-long-hold`: with a pool of 1 the reading handle runs one read at
/// a time. Two reads of it whose write an older transaction holds back past their bound both
/// answer it once that transaction ended: the one waiting for the feed leaves its turn to the
/// other while it waits.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_held_back_read_leaves_the_reading_handle_to_other_reads_on_postgres() {
    let mut database = database();
    database.pool = 1;
    let mut store = open(&database, &fresh("onepool"));
    store.feed_wait(Duration::from_millis(300), Duration::from_secs(10));
    let reading = store
        .reading()
        .expect("a PostgreSQL store reads beside its writer");
    let holder = older_transaction(Duration::from_millis(1500));
    store.commit(&opened()).expect("the match is created");
    let (first, second) = std::thread::scope(|scope| {
        let first = scope.spawn(|| reading.events_after(0, usize::MAX));
        let second = scope.spawn(|| reading.events_after(0, usize::MAX));
        (
            first.join().expect("the first read ends"),
            second.join().expect("the second read ends"),
        )
    });
    holder.join().expect("the older transaction ends");
    for (read, which) in [(first, "first"), (second, "second")] {
        assert_eq!(
            names(read.unwrap_or_else(|error| panic!("the {which} read answers: {error}"))),
            ["apart.match.Opened"],
            "the {which} read answers the event once the older transaction ended"
        );
    }
}

/// `story:feed-wait-under-load`, which transactions hold the feed back: a transaction that only
/// read, open since before the store's write, took no transaction id and holds nothing back, so
/// the read answers the write while it is still open.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_feed_read_does_not_wait_for_an_older_read_only_transaction() {
    let database = database();
    let mut store = open(&database, &fresh("readonly"));
    let wait = Duration::from_secs(10);
    store.feed_wait(wait, wait);
    let (end, reader) = reading_transaction();
    store.commit(&opened()).expect("the match is created");
    let read = store.events_after(0, usize::MAX);
    end.send(()).expect("the reading transaction is still open");
    reader.join().expect("the reading transaction ends");
    assert_eq!(
        names(read.unwrap_or_else(|error| panic!(
            "the read answers while the older reading transaction is open: {error}"
        ))),
        ["apart.match.Opened"],
        "the writer reads the event it committed"
    );
}

/// Opens a transaction on the test database from a connection of its own that reads at one
/// snapshot (`REPEATABLE READ`) and takes no transaction id, checked by the server; answers once
/// it has read, with the sender that ends it and the thread that ends it.
fn reading_transaction() -> (std::sync::mpsc::Sender<()>, std::thread::JoinHandle<()>) {
    let url = database().url;
    let (opened, older) = std::sync::mpsc::channel();
    let (end, ended) = std::sync::mpsc::channel::<()>();
    let reader = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        runtime.block_on(async {
            let (mut client, connection) = tokio_postgres::connect(&url, tokio_postgres::NoTls)
                .await
                .expect("a second connection");
            let driver = tokio::spawn(connection);
            let transaction = client
                .build_transaction()
                .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
                .read_only(true)
                .start()
                .await
                .expect("a transaction");
            let row = transaction
                .query_one(
                    "SELECT count(*) > 0, pg_current_xact_id_if_assigned() IS NULL FROM pg_class",
                    &[],
                )
                .await
                .expect("the transaction reads");
            assert!(row.get::<_, bool>(0), "the transaction read pg_class");
            assert!(
                row.get::<_, bool>(1),
                "the reading transaction took no transaction id"
            );
            opened.send(()).expect("the test waits");
            let _ = ended.recv_timeout(Duration::from_secs(14));
            transaction.commit().await.expect("the transaction ends");
            drop(client);
            let _ = driver.await;
        });
    });
    older.recv().expect("the reading transaction is open");
    (end, reader)
}

#[test]
fn a_component_keeps_its_tables_under_spindle_and_its_name() {
    assert_eq!(postgres_prefix("rally-table"), "spindle_rally_table");
    assert_eq!(
        postgres_prefix("rally-player-west"),
        "spindle_rally_player_west"
    );
    let names = [
        "api-v2",
        "api-v-c",
        "apiv2",
        "api2",
        "a-very-long-component-name-for-billing",
        "a-very-long-component-name-for-billing-two",
    ];
    let mut prefixes = std::collections::BTreeSet::new();
    for name in names {
        let prefix = postgres_prefix(name);
        assert!(
            prefix.len() <= 32
                && prefix.starts_with("spindle_")
                && prefix
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte == b'_'),
            "{name} -> {prefix} breaks eventlog's prefix rule"
        );
        assert!(
            prefixes.insert(prefix.clone()),
            "{name} -> {prefix} is taken"
        );
    }
}

/// Runs `statement` on the test database as its owner.
fn sql(statement: &str) {
    let url = database().url;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    runtime.block_on(async {
        let (client, connection) = tokio_postgres::connect(&url, tokio_postgres::NoTls)
            .await
            .expect("the test database accepts its owner");
        let driver = tokio::spawn(connection);
        client
            .batch_execute(statement)
            .await
            .unwrap_or_else(|error| panic!("{statement}: {}", crate::server_error(&error)));
        drop(client);
        let _ = driver.await;
    });
}

const LISTED: &str = "long.match.Match";

fn listed(identity: &str) -> Change {
    Change {
        entity: LISTED.to_owned(),
        identity: json!(identity),
        expected: None,
        row: Row {
            state: "open".to_owned(),
            fields: BTreeMap::from([("id".to_owned(), json!(identity))]),
        },
        events: Vec::new(),
        scanned: Vec::new(),
    }
}

/// The instances and writes of the long log [`a_long_scan_lets_another_process_commit`] scans.
/// 150,000 writes made each scan 0.85 to 1.2 s and 56 commits land beside three of them, and
/// appending the 300,000 events took most of the case's 9 to 13.5 s; at 50,000 a scan still
/// reads its entity's stream over 50 pages, and many commits land beside three
/// (`story:postgres-lane-margin`).
const INSTANCES: u64 = 1_000;
const WRITES: u64 = 50_000;

/// Two processes on one component's tables, as a rolling deploy runs them: one scans a log of
/// 100,000 events back to back, as a metrics scrape does, the other takes commands. Every command
/// lands: a scan holds no lock a commit waits on for longer than one bounded read. The log is
/// the entity's own: 50,000 writes of 1,000 instances, each write's `spindle.row` event and the
/// `spindle.written` event naming it, appended as the store appends them.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_long_scan_lets_another_process_commit() {
    let database = database();
    let component = fresh("scraped");
    let mut scanner = open(&database, &component);
    let mut writer = open(&database, &component);
    let table = format!("{}_events", postgres_prefix(&component));
    let columns = "tenant_id, stream_type, stream_id, version, event_id, event_name, \
                   event_schema_version, occurred_at, recorded_at, subject, actor, request_id, \
                   trace_id, data";
    // A transaction of every chunk of writes, in turn: one of all 300,000 rows would be the
    // oldest open on the server for seconds, which every other case's feed reads wait out.
    let chunks = (0..WRITES).step_by(10_000);
    let mut statements = String::new();
    for from in chunks.clone() {
        let (from, to) = (from + 1, (from + 10_000).min(WRITES));
        statements.push_str(&format!(
            "BEGIN; INSERT INTO {table} ({columns}) SELECT 'local', 'spindle:entity', \
             '{LISTED}', g, gen_random_uuid(), 'spindle.written', 2, now(), now(), 'a', 'a', \
             'r' || g, 'r' || g, jsonb_build_object('rows', jsonb_build_object('\"i' || \
             ((g - 1) % {INSTANCES}) || '\"', (g - 1) / {INSTANCES} + 1), 'removed', \
             '{{}}'::jsonb) FROM generate_series({from}, {to}) g ORDER BY g; COMMIT; "
        ));
    }
    for from in chunks {
        let (from, to) = (from + 1, (from + 10_000).min(WRITES));
        statements.push_str(&format!(
            "BEGIN; INSERT INTO {table} ({columns}) SELECT 'local', '{LISTED}', \
             '\"i' || ((g - 1) % {INSTANCES}) || '\"', (g - 1) / {INSTANCES} + 1, \
             gen_random_uuid(), 'spindle.row', 1, now(), now(), 'a', 'a', 'r' || g, 'r' || g, \
             jsonb_build_object('state', 'open', 'fields', jsonb_build_object('id', \
             'i' || ((g - 1) % {INSTANCES}))) FROM generate_series({from}, {to}) g ORDER BY g; \
             COMMIT; "
        ));
    }
    statements.push_str(&format!("ANALYZE {table}"));
    sql(&statements);
    let first = scanner.scan(LISTED).expect("the long log scans");
    assert_eq!(
        (first.rows.len() as u64, first.version),
        (INSTANCES, WRITES),
        "the scan holds every instance at the log's version"
    );
    assert!(
        first
            .rows
            .iter()
            .all(|(_, stored)| stored.version == WRITES / INSTANCES),
        "each instance at its last write"
    );
    let stop = Arc::new(AtomicBool::new(false));
    let (scans, written) = std::thread::scope(|scope| {
        let stopping = Arc::clone(&stop);
        let scanning = scope.spawn(move || {
            let mut scans: Vec<(Duration, Result<Scan, String>)> = Vec::new();
            for _ in 0..3 {
                let started = Instant::now();
                let scan = scanner.scan(LISTED).map_err(|error| error.to_string());
                scans.push((started.elapsed(), scan));
            }
            stopping.store(true, Ordering::SeqCst);
            scans
        });
        let writing = scope.spawn(move || {
            let mut written = Vec::new();
            while !stop.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(50));
                let started = Instant::now();
                let outcome = writer.commit(&listed(&format!("w{}", written.len())));
                written.push((
                    started.elapsed(),
                    outcome.map_err(|error| error.to_string()),
                ));
            }
            written
        });
        (
            scanning.join().expect("the scanner"),
            writing.join().expect("the writer"),
        )
    });
    let slowest = written.iter().map(|(took, _)| *took).max();
    let timed: Vec<_> = scans.iter().map(|(took, _)| *took).collect();
    eprintln!(
        "scans {timed:?}; {} commits, slowest {slowest:?}",
        written.len()
    );
    let failed: Vec<_> = written
        .iter()
        .filter(|(_, outcome)| outcome.is_err())
        .collect();
    assert!(
        failed.is_empty(),
        "commits failed during scans: {failed:#?}"
    );
    assert!(
        written.len() >= 3,
        "{} commits landed while three scans ran",
        written.len()
    );
    for (_, scan) in &scans {
        let scan = scan.as_ref().expect("every scan answers");
        assert_eq!(
            scan.rows.len() as u64,
            INSTANCES + scan.version - WRITES,
            "the scan holds exactly the rows of the writes its version counts"
        );
    }
}

/// An entity of 5,000 instances, each created once, scans every row at its version: the scan
/// reads one event per instance.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_scan_of_many_instances_holds_each_row() {
    const MANY: u64 = 5_000;
    let database = database();
    let component = fresh("many");
    let mut store = open(&database, &component);
    let table = format!("{}_events", postgres_prefix(&component));
    let columns = "tenant_id, stream_type, stream_id, version, event_id, event_name, \
                   event_schema_version, occurred_at, recorded_at, subject, actor, request_id, \
                   trace_id, data";
    sql(&format!(
        "INSERT INTO {table} ({columns}) SELECT 'local', 'spindle:entity', '{LISTED}', g, \
         gen_random_uuid(), 'spindle.written', 2, now(), now(), 'a', 'a', 'r' || g, 'r' || g, \
         jsonb_build_object('rows', jsonb_build_object('\"m' || g || '\"', 1), 'removed', \
         '{{}}'::jsonb) FROM generate_series(1, {MANY}) g; \
         INSERT INTO {table} ({columns}) SELECT 'local', '{LISTED}', '\"m' || g || '\"', 1, \
         gen_random_uuid(), 'spindle.row', 1, now(), now(), 'a', 'a', 'r' || g, 'r' || g, \
         jsonb_build_object('state', 'open', 'fields', jsonb_build_object('id', 'm' || g)) \
         FROM generate_series(1, {MANY}) g; ANALYZE {table}"
    ));
    let started = Instant::now();
    let scan = store.scan(LISTED).expect("the entity scans");
    eprintln!("a scan of {MANY} instances: {:?}", started.elapsed());
    assert_eq!(scan.version, MANY);
    assert_eq!(scan.rows.len() as u64, MANY);
    for (identity, stored) in &scan.rows {
        assert_eq!(stored.version, 1);
        assert_eq!(&stored.row.fields["id"], identity);
    }
}

/// A log whose `spindle.written` events name no instances, as the stores before this one wrote
/// them (and `state move` copied them), scans as it did: the same rows at the same version, and
/// with the writes after them.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_log_written_before_writes_named_their_instances_scans_the_same() {
    let database = database();
    let component = fresh("older");
    let mut store = open(&database, &component);
    for identity in ["a", "b", "c"] {
        store.commit(&listed(identity)).expect("created");
    }
    let mut moved = listed("a");
    moved.expected = Some(1);
    moved.row.state = "closed".to_owned();
    store.commit(&moved).expect("a moves");
    store
        .remove(&Removal {
            entity: LISTED.to_owned(),
            identity: json!("b"),
            expected: 1,
            events: Vec::new(),
            scanned: Vec::new(),
        })
        .expect("b is removed");
    store
        .commit_all(&[
            Write::Commit(listed("d")),
            Write::Commit(listed("e")),
            Write::Commit(created("other")),
        ])
        .expect("a group");
    let before = (
        store.scan(LISTED).expect("scans"),
        store.scan("apart.match.Match").expect("scans"),
    );
    assert_eq!(before.0.rows.len(), 4);
    assert_eq!(before.0.version, 6);
    sql(&format!(
        "UPDATE {}_events SET data = '{{}}'::jsonb, event_schema_version = 1 \
         WHERE event_name = 'spindle.written'",
        postgres_prefix(&component)
    ));
    let mut reopened = open(&database, &component);
    for store in [&mut store, &mut reopened] {
        let after = (
            store.scan(LISTED).expect("scans"),
            store.scan("apart.match.Match").expect("scans"),
        );
        assert_eq!(after, before, "the older log scans the same");
    }
    reopened.commit(&listed("f")).expect("a write after them");
    let mixed = store.scan(LISTED).expect("scans");
    assert_eq!(mixed.version, 7);
    let identities: Vec<_> = mixed.rows.iter().map(|(identity, _)| identity).collect();
    assert_eq!(
        identities,
        [json!("a"), json!("c"), json!("d"), json!("e"), json!("f")]
            .iter()
            .collect::<Vec<_>>()
    );
}

/// A row written before 0.7.0, when no write recorded its entity's version, in a log marked as
/// holding writes that name no instances (stream `spindle:log` `unnamed-writes`, which `state
/// move` appends to before it copies such writes): the scan holds it beside the rows written
/// since, at the version the writes since count.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_marked_log_scans_the_rows_written_before_entity_versions() {
    let database = database();
    let component = fresh("marked");
    let mut store = open(&database, &component);
    let columns = "tenant_id, stream_type, stream_id, version, event_id, event_name, \
                   event_schema_version, occurred_at, recorded_at, subject, actor, request_id, \
                   trace_id, data";
    let table = format!("{}_events", postgres_prefix(&component));
    sql(&format!(
        "INSERT INTO {table} ({columns}) VALUES \
         ('local', '{LISTED}', '\"old\"', 1, gen_random_uuid(), 'spindle.row', 1, now(), now(), \
          'a', 'a', 'old', 'old', '{{\"state\":\"open\",\"fields\":{{\"id\":\"old\"}}}}'), \
         ('local', 'spindle:log', 'unnamed-writes', 1, gen_random_uuid(), 'spindle.unnamed', 1, \
          now(), now(), 'a', 'a', 'mark', 'mark', '{{}}')",
    ));
    store.commit(&listed("new")).expect("a write since");
    let scan = store.scan(LISTED).expect("scans");
    assert_eq!(scan.version, 1, "one write recorded the entity's version");
    let identities: Vec<_> = scan.rows.iter().map(|(identity, _)| identity).collect();
    assert_eq!(identities, [&json!("new"), &json!("old")]);
}

/// A `database_url` holding an `@` that is not percent-encoded, other than the one ending its
/// user info before the host, is refused before anything connects, naming `database_url` and
/// printing no part of it: the URL parser takes everything before the first `@` for the user
/// and password, wherever it is, so a password in the query string would otherwise be read as
/// the host. So is one that names no host.
#[test]
fn a_database_url_holding_an_unencoded_at_or_no_host_is_refused() {
    for url in [
        "postgres://adv:sec@retpart@db.example.invalid:5432/x",
        "postgres://adv:sec@retpart@127.0.0.1:1/x",
        "postgresql://adv@sec@retpart@127.0.0.1/x?sslmode=disable",
        "postgres://127.0.0.1:1/x?user=adv&password=sec@retpart",
        "postgres:///x?host=127.0.0.1&port=1&user=adv&password=sec@retpart",
        "postgres://db.example.invalid/x?user=adv&password=sec@retpart",
        "postgres://adv@127.0.0.1:1/x?password=sec@retpart",
        "postgres://adv:sec/ret@part@db.example.invalid/x",
        "postgres://adv:sec?ret@db.example.invalid/x",
        "postgres://adv:pw@/x?host=/run/sec@retpart",
    ] {
        for ca in [None, Some(std::path::PathBuf::from("absent-ca.pem"))] {
            let mut database = Database::new(url);
            database.ca = ca;
            database.connections = Some(100);
            let opened = PostgresStore::open(&database, "secret", 1).map(|_| ());
            let migrated = PostgresStore::migrate(&database, "secret");
            for refused in [opened, migrated] {
                let message = refused.expect_err("refused").to_string();
                assert!(
                    message.contains("database_url") && message.contains("percent-encode"),
                    "{message}"
                );
                for part in ["sec@", "retpart", "example", "127.0.0.1", "adv:", "adv@"] {
                    assert!(!message.contains(part), "{part} printed: {message}");
                }
            }
        }
    }
    for url in ["postgres://", "postgresql://", "postgres:///x", ""] {
        let mut database = Database::new(url);
        database.connections = Some(100);
        let message = PostgresStore::open(&database, "secret", 1)
            .map(|_| ())
            .expect_err("refused")
            .to_string();
        assert!(
            message.contains("database_url") && message.contains("no host"),
            "{url:?}: {message}"
        );
    }
}

/// `story:postgres-lane-lease-case-headroom`: a store's transaction bound, the server's idle
/// timeout of its sessions and each operation's deadline, is 10 s unless a caller sets it, and the
/// longest wait of one store operation stays the 2 s for a connection and those 10 s.
#[test]
fn the_store_transaction_bound_defaults_to_ten_seconds() {
    let database = Database::new("postgres://serving@127.0.0.1:1/x");
    assert_eq!(database.transaction_timeout, Duration::from_secs(10));
    assert_eq!(
        spindle_kernel::postgres_store_wait(),
        Duration::from_secs(12)
    );
}

/// `story:postgres-lane-lease-case-headroom`: a transaction bound outside 1 s to 10 s is refused
/// before anything connects, naming the bound and the range.
#[test]
fn a_store_transaction_bound_outside_one_to_ten_seconds_is_refused() {
    for bound in [
        Duration::ZERO,
        Duration::from_millis(999),
        Duration::from_millis(10_001),
        Duration::from_secs(11),
    ] {
        let mut database = Database::new("postgres://serving@127.0.0.1:1/x");
        database.transaction_timeout = bound;
        let message = match PostgresStore::open(&database, "bounded", 1) {
            Ok(_) => panic!("a bound of {bound:?} is refused"),
            Err(error) => error.to_string(),
        };
        assert!(
            message.contains(&format!("{bound:?}")) && message.contains("from 1 s to 10 s"),
            "{bound:?}: {message}"
        );
        assert!(
            !message.contains("no connection") && !message.contains("unreachable"),
            "refused before anything connects: {message}"
        );
    }
}

/// The shapes of `apart.match.Match` with its `side` field of `kind`, under `digest`: what a store
/// records of a specification (`story:spec-change-over-stored-rows`).
fn shapes(digest: &str, kind: Value) -> Shapes {
    Shapes {
        digest: digest.to_owned(),
        entities: BTreeMap::from([(
            "apart.match.Match".to_owned(),
            Shape {
                fields: BTreeMap::from([("side".to_owned(), kind)]),
                states: ["open".to_owned()].into(),
            },
        )]),
        model: spindle_kernel::Model::default(),
    }
}

/// `story:spec-change-over-stored-rows` on PostgreSQL: the store records the specification at
/// open, reads it back on the next, and refuses one that retypes a field its rows hold, the record
/// left as it was.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn the_postgres_store_records_the_specification_it_was_written_under() {
    let database = database();
    let component = fresh("specified");
    let before = shapes("before", json!({"primitive": "string"}));
    let mut store = open(&database, &component);
    assert_eq!(
        store.fit(&before).expect("checked"),
        Fit::Fits { unrecorded: false }
    );
    store.commit(&created("west")).expect("committed");
    drop(store);
    let mut store = open(&database, &component);
    assert_eq!(
        store.recorded().expect("the record reads"),
        Some(before.clone())
    );
    assert_eq!(store.fit(&before).expect("checked"), Fit::Same);
    let after = shapes("after", json!({"primitive": "integer"}));
    assert_eq!(
        store.fit(&after).expect("checked"),
        Fit::Misfits(vec![Misfit::Retyped {
            entity: "apart.match.Match".to_owned(),
            field: "side".to_owned(),
            rows: 1,
        }])
    );
    assert_eq!(store.recorded().expect("the record reads"), Some(before));
    assert!(
        store
            .events_after(0, usize::MAX)
            .expect("the events read")
            .is_empty(),
        "the record is no published event"
    );
}

/// A file moved into tables a `run` opened empty, which recorded its own specification, arrives
/// with the file's record last: the move appends it past the one the tables hold.
#[cfg(feature = "sqlite")]
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_moved_file_carries_its_record_past_one_the_tables_hold() {
    let database = database();
    let component = fresh("moved-record");
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let path = directory.path().join("moved.sqlite");
    let written = shapes("written", json!({"primitive": "string"}));
    let mut file = spindle_kernel::SqliteStore::open(&path).expect("the file opens");
    file.fit(&written).expect("the file records");
    file.commit(&created("west")).expect("committed");
    drop(file);
    let opened = shapes("opened", json!({"primitive": "integer"}));
    let mut tables = open(&database, &component);
    tables.fit(&opened).expect("the empty tables record");
    drop(tables);
    let source = spindle_kernel::StateSource::open(&path).expect("the file opens");
    source.check().expect("the file can move");
    let lock = spindle_kernel::StateLock::take(&database).expect("the schema's lock is taken");
    let target =
        spindle_kernel::StateTarget::open(&database, &component, 1).expect("the tables open");
    assert!(
        target
            .is_empty(&["apart.match.Match".to_owned()], &source)
            .expect("the tables are read"),
        "tables holding only a record are empty"
    );
    target.copy(&source).expect("the file is copied");
    target.close().expect("the tables close");
    lock.release().expect("the lock is released");
    let mut store = open(&database, &component);
    assert_eq!(
        store.recorded().expect("the record reads"),
        Some(written.clone())
    );
    assert_eq!(store.fit(&written).expect("checked"), Fit::Same);
}

/// A dead letter kept in a PostgreSQL store is read back by a store opened again on the same
/// tables, is no event, and is taken for its replay once (story:dead-letters-kept-and-replayed).
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_dead_letter_survives_on_postgres() {
    let database = database();
    for case in contract::DEAD_LETTER_CASES {
        let mut store = open(&database, &fresh("letters"));
        (case.run)(&mut store);
    }
    let component = fresh("letters");
    let letter = spindle_kernel::DeadLetter {
        binding: "ship-on-order".to_owned(),
        event: Some("depot.orders.OrderPlaced".to_owned()),
        command: "depot.shipping.Ship".to_owned(),
        input: serde_json::Map::from_iter([("order_id".to_owned(), json!("o-1"))]),
        outcome: None,
        error: "undecided".to_owned(),
        attempts: 5,
        unknown: false,
    };
    let id = open(&database, &component)
        .keep_dead_letter(&letter)
        .expect("the letter is kept");
    let mut reopened = open(&database, &component);
    assert_eq!(
        reopened.dead_letters().expect("the letters read"),
        vec![(id, letter.clone())]
    );
    assert!(
        reopened
            .events_after(0, usize::MAX)
            .expect("the events read")
            .is_empty(),
        "a dead letter is no event"
    );
    assert_eq!(
        reopened.take_dead_letter(id).expect("the letter is taken"),
        Some(letter)
    );
    assert_eq!(
        open(&database, &component)
            .take_dead_letter(id)
            .expect("a second take is answered"),
        None
    );
}

/// The delivery cursor on PostgreSQL keeps the contract, and is read back by a store opened again
/// on the same tables (`story:committed-events-survive-restart`, D3, D7).
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_delivery_cursor_survives_on_postgres() {
    let database = database();
    for case in contract::DELIVERY_CASES {
        let mut store = open(&database, &fresh("delivery"));
        (case.run)(&mut store);
    }
    let component = fresh("delivery");
    open(&database, &component)
        .delivered(5)
        .expect("the cursor is saved");
    assert_eq!(
        open(&database, &component)
            .delivery_position()
            .expect("the cursor reads"),
        Some(5)
    );
}

/// An update writing its subject's identity re-keys the row on PostgreSQL as on the memory and
/// SQLite stores: `adversary_re_key`'s steps, compared with ESS's interpreter
/// (story:an-update-that-writes-the-identity-moves-the-row).
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_re_key_rests_under_the_new_identity_on_postgres() {
    let mut store = open(&database(), &fresh("rekey"));
    assert_eq!(
        super::adversary_re_key::kernel_on(&mut store),
        super::adversary_re_key::interpreted(),
        "on PostgreSQL the renamed tag rests under t2 and t1 names nothing, as ESS's interpreter answers"
    );
}

/// `story:several-writers-one-postgres`: handle A writes under the lease of its component's
/// tables; once that lease ran out and handle B took it, A's commit is refused by name, inside
/// the append's own transaction, and the rows stay as they were.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_commit_under_a_taken_lease_is_refused() {
    let database = database();
    let component = fresh("leased");
    // Long enough that A's store opens and writes, and B connects, within it on a loaded host.
    let term = Duration::from_secs(3);
    let mut first = Lease::connect(&database, term).expect("A connects for the lease");
    let token = first
        .take(&component)
        .expect("the lease is read")
        .expect("no process holds the lease: A takes it");
    let mut a = open(&database, &component);
    a.commit(&created("west"))
        .expect("A writes while it holds the lease");
    let mut second = Lease::connect(&database, term).expect("B connects for the lease");
    assert_eq!(
        second.take(&component).expect("the lease is read"),
        None,
        "A's lease runs, and A's session is open: B does not take it"
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    let taken = loop {
        if let Some(taken) = second.take(&component).expect("the lease is read") {
            break taken;
        }
        assert!(Instant::now() < deadline, "B never took the lease");
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(taken > token, "B's token {taken} follows A's {token}");
    let mut moved = created("east");
    moved.expected = Some(1);
    let refused = a
        .commit(&moved)
        .expect_err("A's commit is refused once B holds the lease");
    let refused = refused.to_string();
    assert!(
        refused.contains("lease") && refused.contains(&component),
        "the refusal names the lease and the component: {refused}"
    );
    assert!(
        !first
            .renew(&component, token)
            .expect("A's renewal is answered"),
        "A's lease is gone"
    );
    let mut reader = open(&database, &component);
    let loaded = reader
        .load("apart.match.Match", &json!("one"))
        .expect("the store reads")
        .expect("A's first write is held");
    assert_eq!(
        side(&loaded),
        &json!("west"),
        "A's refused write left nothing"
    );
    assert_eq!(loaded.version, 1);
    drop(second);
}

/// What a case runs while [`Proxy`] holds a write's `COMMIT`.
type Hook = Box<dyn FnOnce() -> Result<(), String> + Send>;

/// The simple-query message `COMMIT`, as tokio-postgres sends it to end a transaction.
const COMMIT: &[u8] = b"Q\0\0\0\x0bCOMMIT\0";

/// A TCP proxy in front of the test database. Armed with a hook, it holds the first `COMMIT` a
/// client sends on a connection that named `marker` since its last `COMMIT`, runs the hook, and
/// drops that `COMMIT`: the server never reads it. What the server sends that connection
/// meanwhile is held until the hook has run, so the client learns what the hook did to its
/// session only after it. Every other byte passes as it is.
struct Proxy {
    address: std::net::SocketAddr,
    /// The database's host and port, as the test database's URL names them.
    target: String,
    armed: Arc<std::sync::Mutex<Option<Hook>>>,
    ran: Arc<std::sync::Mutex<Option<Result<(), String>>>>,
}

impl Proxy {
    fn start(database: &Database, marker: &str) -> Self {
        let config: tokio_postgres::Config = database.url.parse().expect("the test URL parses");
        let host = match config.get_hosts().first() {
            Some(tokio_postgres::config::Host::Tcp(host)) => host.clone(),
            other => panic!("the test database is reached over TCP: {other:?}"),
        };
        let port = config.get_ports().first().copied().unwrap_or(5432);
        let target = format!("{host}:{port}");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port for the proxy");
        let address = listener.local_addr().expect("the proxy's address");
        let armed: Arc<std::sync::Mutex<Option<Hook>>> = Arc::default();
        let ran: Arc<std::sync::Mutex<Option<Result<(), String>>>> = Arc::default();
        let (to, marker) = (target.clone(), marker.as_bytes().to_vec());
        let (hooks, outcomes) = (Arc::clone(&armed), Arc::clone(&ran));
        std::thread::spawn(move || {
            for client in listener.incoming() {
                let Ok(client) = client else { break };
                let Ok(server) = std::net::TcpStream::connect(&to) else {
                    break;
                };
                piped(
                    client,
                    server,
                    marker.clone(),
                    Arc::clone(&hooks),
                    Arc::clone(&outcomes),
                );
            }
        });
        Self {
            address,
            target,
            armed,
            ran,
        }
    }

    /// `database` reached through the proxy, in plain text, as a loopback database is.
    fn database(&self, database: &Database) -> Database {
        let url = database
            .url
            .replacen(&self.target, &self.address.to_string(), 1);
        assert_ne!(url, database.url, "the URL names {}", self.target);
        Database::new(url)
    }

    fn arm(&self, hook: Hook) {
        *self
            .armed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(hook);
    }

    /// What the hook answered, once it ran.
    fn ran(&self) -> Option<Result<(), String>> {
        self.ran
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }
}

fn contains(chunk: &[u8], part: &[u8]) -> bool {
    chunk.windows(part.len()).any(|window| window == part)
}

/// Carries `client`'s bytes to `server` and back, as [`Proxy`] does.
fn piped(
    client: std::net::TcpStream,
    server: std::net::TcpStream,
    marker: Vec<u8>,
    armed: Arc<std::sync::Mutex<Option<Hook>>>,
    ran: Arc<std::sync::Mutex<Option<Result<(), String>>>>,
) {
    use std::io::{Read as _, Write as _};
    let held = Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
    let (mut answers, mut asker) = (
        server.try_clone().expect("the server's stream"),
        client.try_clone().expect("the client's stream"),
    );
    let holding = Arc::clone(&held);
    std::thread::spawn(move || {
        let mut buffer = vec![0_u8; 64 * 1024];
        loop {
            let read = answers.read(&mut buffer).unwrap_or(0);
            let (lock, released) = &*holding;
            let mut hold = lock
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            while *hold {
                hold = released
                    .wait(hold)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
            drop(hold);
            if read == 0 || asker.write_all(&buffer[..read]).is_err() {
                let _ = asker.shutdown(std::net::Shutdown::Both);
                break;
            }
        }
    });
    std::thread::spawn(move || {
        let (mut asks, mut server) = (client, server);
        let mut buffer = vec![0_u8; 64 * 1024];
        let mut named = false;
        loop {
            let read = asks.read(&mut buffer).unwrap_or(0);
            if read == 0 {
                let _ = server.shutdown(std::net::Shutdown::Both);
                break;
            }
            let chunk = &buffer[..read];
            named |= contains(chunk, &marker);
            if contains(chunk, COMMIT) {
                let hook = named
                    .then(|| {
                        armed
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .take()
                    })
                    .flatten();
                named = false;
                if let Some(hook) = hook {
                    let (lock, released) = &*held;
                    *lock
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
                    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(hook))
                        .unwrap_or_else(|_| Err("the hook panicked".to_owned()));
                    *ran.lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(outcome);
                    *lock
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = false;
                    released.notify_all();
                    continue;
                }
            }
            if server.write_all(chunk).is_err() {
                break;
            }
        }
    });
}

/// The first value `query` answers on the test database, run as its owner.
fn sql_value(query: &str) -> Option<String> {
    let url = database().url;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    runtime.block_on(async {
        let (client, connection) = tokio_postgres::connect(&url, tokio_postgres::NoTls)
            .await
            .expect("the test database accepts its owner");
        let driver = tokio::spawn(connection);
        let answered = client
            .simple_query(query)
            .await
            .unwrap_or_else(|error| panic!("{query}: {}", crate::server_error(&error)))
            .into_iter()
            .find_map(|message| match message {
                tokio_postgres::SimpleQueryMessage::Row(row) => row.get(0).map(str::to_owned),
                _ => None,
            });
        drop(client);
        let _ = driver.await;
        answered
    })
}

/// Ends, as the server ends an idle session (`pg_terminate_backend`, as an
/// `idle_in_transaction_session_timeout` does), the session idle inside a write whose last
/// statement named `marker`, and waits until it is gone.
fn end_the_write(marker: &str) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let pid = loop {
        if let Some(pid) = sql_value(&format!(
            "SELECT pid::text FROM pg_stat_activity WHERE state = 'idle in transaction' \
             AND position('{marker}' in query) > 0"
        )) {
            break pid;
        }
        if Instant::now() >= deadline {
            return Err(format!("no session idles inside a write naming {marker}"));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    sql_value(&format!("SELECT pg_terminate_backend({pid})::text"));
    while sql_value(&format!(
        "SELECT count(*)::text FROM pg_stat_activity WHERE pid = {pid}"
    ))
    .as_deref()
        != Some("0")
    {
        if Instant::now() >= deadline {
            return Err(format!("the write's session {pid} did not end"));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

/// `story:several-writers-one-postgres` (D4): a write whose database session the server ended
/// after its last statement and before its `COMMIT` reached it, as a leader paused there whose
/// session the store's idle timeout ended, while another process took the lease, landed nothing,
/// and says so: the store resolves the commit's outcome and refuses the write by the lease's fence
/// rather than answering that its outcome is unknown. Nothing is held.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_write_whose_session_ended_before_its_commit_once_the_lease_was_taken_is_fenced() {
    let direct = database();
    let component = fresh("ended");
    let marker = format!("{}_append_groups", postgres_prefix(&component));
    let proxy = Proxy::start(&direct, &marker);
    let database = proxy.database(&direct);
    let term = Duration::from_secs(3);
    let mut first = Lease::connect(&database, term).expect("A connects for the lease");
    let token = first
        .take(&component)
        .expect("the lease is read")
        .expect("no process holds the lease: A takes it");
    let mut a = open(&database, &component);
    let (took, taken) = std::sync::mpsc::channel();
    let (other, named) = (direct.clone(), component.clone());
    proxy.arm(Box::new(move || {
        end_the_write(&marker)?;
        // A's lease ends too, as a paused leader's runs out, and B takes it.
        drop(first);
        let mut second = Lease::connect(&other, term).map_err(|error| error.to_string())?;
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(taken) = second.take(&named).map_err(|error| error.to_string())? {
                let _ = took.send((taken, second));
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err("B never took the lease".to_owned());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }));
    let committed = a.commit(&created("west"));
    assert_eq!(proxy.ran(), Some(Ok(())), "the write's COMMIT was held");
    let (taken, second) = taken.recv().expect("B took the lease");
    assert!(taken > token, "B's token {taken} follows A's {token}");
    let error = committed.expect_err("A's write is refused once B holds the lease");
    assert!(
        !matches!(error, spindle_kernel::StoreError::Unknown(_)),
        "the write's outcome is resolved, not unknown: {error:?}"
    );
    let refused = error.to_string();
    assert!(
        refused.contains("fenced") && refused.contains(&component),
        "the refusal is the lease's fence, naming the component: {refused}"
    );
    assert!(spindle_kernel::fenced().is_some(), "the store is fenced");
    let mut reader = open(&direct, &component);
    assert_eq!(
        reader
            .load("apart.match.Match", &json!("one"))
            .expect("the store reads"),
        None,
        "the write landed nothing"
    );
    drop(second);
}

/// The same write whose session ended before its `COMMIT` reached the server, its lease still
/// held: the store resolves the commit's outcome by sending the same write again, which lands
/// once, rather than answering that its outcome is unknown.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_write_whose_session_ended_before_its_commit_under_a_held_lease_lands_once() {
    let direct = database();
    let component = fresh("ended");
    let marker = format!("{}_append_groups", postgres_prefix(&component));
    let proxy = Proxy::start(&direct, &marker);
    let database = proxy.database(&direct);
    let term = Duration::from_secs(3);
    let mut first = Lease::connect(&database, term).expect("A connects for the lease");
    let token = first
        .take(&component)
        .expect("the lease is read")
        .expect("no process holds the lease: A takes it");
    let mut a = open(&database, &component);
    proxy.arm(Box::new(move || end_the_write(&marker)));
    let committed = a.commit(&created("west"));
    assert_eq!(proxy.ran(), Some(Ok(())), "the write's COMMIT was held");
    committed.expect("A's write lands under the lease A still holds");
    assert!(
        spindle_kernel::fenced().is_none(),
        "the store is not fenced"
    );
    assert!(
        first
            .renew(&component, token)
            .expect("A's renewal is answered"),
        "A still holds the lease"
    );
    let mut reader = open(&direct, &component);
    let loaded = reader
        .load("apart.match.Match", &json!("one"))
        .expect("the store reads")
        .expect("A's write is held");
    assert_eq!(side(&loaded), &json!("west"));
    assert_eq!(loaded.version, 1, "the write landed once");
}

/// `story:seed-under-a-lease` (D3 A): the row `seed` of a component's lease table is written only
/// while the lease row names the writer's token and session. Handle A holds the lease at token 1
/// and records the seed; once its lease ran out and handle B took it at token 2, A's write of the
/// row and its removal of it are refused by name, and the row stays as A last wrote it.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_deposed_process_cannot_write_the_seed_record() {
    let database = database();
    let component = fresh("seeded");
    let term = Duration::from_secs(1);
    let mut first = Lease::connect(&database, term).expect("A connects for the lease");
    let token = first
        .take(&component)
        .expect("the lease is read")
        .expect("no process holds the lease: A takes it");
    assert_eq!(token, 1);
    assert_eq!(
        first.seed_record(&component).expect("the row is read"),
        None,
        "no seed is recorded yet"
    );
    let written = json!({"digest": "sha256:aa", "done": 1, "rejected": []});
    first
        .record_seed(&component, token, &written)
        .expect("A writes the row under its lease");
    assert_eq!(
        first.seed_record(&component).expect("the row is read"),
        Some(written.clone())
    );

    let mut second = Lease::connect(&database, term).expect("B connects for the lease");
    let deadline = Instant::now() + Duration::from_secs(10);
    let taken = loop {
        if let Some(taken) = second.take(&component).expect("the lease is read") {
            break taken;
        }
        assert!(Instant::now() < deadline, "B never took the lease");
        std::thread::sleep(Duration::from_millis(100));
    };
    assert_eq!(taken, 2, "B takes the lease at token 2");

    let refused = first
        .record_seed(
            &component,
            token,
            &json!({"digest": "sha256:aa", "done": 2, "rejected": []}),
        )
        .expect_err("A's write is refused once B holds the lease")
        .to_string();
    assert!(
        refused.contains("lease") && refused.contains(&component) && refused.contains("seed"),
        "the refusal names the lease, the component and the seed record: {refused}"
    );
    let removal = first
        .forget_seed(&component, token)
        .expect_err("A's removal is refused once B holds the lease")
        .to_string();
    assert!(
        removal.contains("lease") && removal.contains(&component),
        "{removal}"
    );
    assert_eq!(
        second.seed_record(&component).expect("the row is read"),
        Some(written),
        "the row is as A last wrote it under its lease"
    );
    let renewed = json!({"digest": "sha256:aa", "done": 2, "rejected": []});
    second
        .record_seed(&component, taken, &renewed)
        .expect("B writes the row under its lease");
    assert_eq!(
        second.seed_record(&component).expect("the row is read"),
        Some(renewed)
    );
    second
        .forget_seed(&component, taken)
        .expect("B removes the row under its lease");
    assert_eq!(
        second.seed_record(&component).expect("the row is read"),
        None
    );
}

/// `story:seed-under-a-lease`, round 2 (F1): the record moves from the lease table of one
/// component to another's in one statement, only while both lease rows name the mover's tokens
/// and session. A table that does not exist reads no record and is not created by the read.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_seed_record_moves_between_lease_tables_only_under_both_leases() {
    let database = database();
    let old = fresh("moved");
    let new = fresh("moved");
    let absent = fresh("absent");
    assert_eq!(
        Lease::connect(&database, Duration::from_secs(1))
            .expect("a run connects for the lease")
            .seed_record(&absent)
            .expect("a table that does not exist reads no record"),
        None
    );
    let term = Duration::from_secs(1);
    let mut first = Lease::connect(&database, term).expect("A connects for the leases");
    let old_token = first
        .take(&old)
        .expect("the lease is read")
        .expect("A takes the old lease");
    let new_token = first
        .take(&new)
        .expect("the lease is read")
        .expect("A takes the new lease");
    let recorded = json!({"digest": "sha256:bb", "done": 1, "rejected": []});
    first
        .record_seed(&old, old_token, &recorded)
        .expect("A records the seed in the old table");
    let moved = json!({"digest": "sha256:bb", "done": 2, "rejected": []});
    first
        .move_seed((&old, old_token), (&new, new_token), &moved)
        .expect("A moves the record under both leases");
    assert_eq!(first.seed_record(&old).expect("read"), None);
    assert_eq!(first.seed_record(&new).expect("read"), Some(moved.clone()));

    first
        .record_seed(&old, old_token, &recorded)
        .expect("A records the seed in the old table again");
    let mut second = Lease::connect(&database, term).expect("B connects for the lease");
    let deadline = Instant::now() + Duration::from_secs(10);
    while second.take(&old).expect("the lease is read").is_none() {
        assert!(Instant::now() < deadline, "B never took the old lease");
        std::thread::sleep(Duration::from_millis(100));
    }
    let refused = first
        .move_seed(
            (&old, old_token),
            (&new, new_token),
            &json!({"digest": "sha256:bb", "done": 3, "rejected": []}),
        )
        .expect_err("A's move is refused once B holds the old lease")
        .to_string();
    assert!(
        refused.contains("lease") && refused.contains(&old),
        "the refusal names the lease taken: {refused}"
    );
    assert_eq!(
        second.seed_record(&old).expect("read"),
        Some(recorded),
        "the old row is as it was"
    );
    assert_eq!(
        second.seed_record(&new).expect("read"),
        Some(moved),
        "the new row is as it was"
    );
}

/// `story:seed-under-a-lease`, round 3: records alike in several lease tables are gathered into
/// one in one statement, only while every lease row involved names the gatherer's token and
/// session; once one of those leases is taken, the gathering lands nothing in any table.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn seed_records_alike_in_several_lease_tables_are_gathered_into_one() {
    let database = database();
    let [into, one, two] = [fresh("gathered"), fresh("gathered"), fresh("gathered")];
    let term = Duration::from_secs(1);
    let mut first = Lease::connect(&database, term).expect("A connects for the leases");
    let mut take = |component: &str| {
        first
            .take(component)
            .expect("the lease is read")
            .expect("A takes the lease")
    };
    let tokens = [take(&into), take(&one), take(&two)];
    let recorded = json!({"digest": "sha256:cc", "done": 1, "rejected": []});
    for (component, token) in [(&into, tokens[0]), (&one, tokens[1]), (&two, tokens[2])] {
        first
            .record_seed(component, token, &recorded)
            .expect("A records the seed");
    }
    let gathered = json!({"digest": "sha256:cc", "done": 2, "rejected": []});
    first
        .gather_seed(
            &[(&one, tokens[1]), (&two, tokens[2])],
            (&into, tokens[0]),
            &gathered,
        )
        .expect("A gathers the records under every lease");
    assert_eq!(
        first.seed_record(&into).expect("read"),
        Some(gathered.clone())
    );
    assert_eq!(first.seed_record(&one).expect("read"), None);
    assert_eq!(first.seed_record(&two).expect("read"), None);

    for (component, token) in [(&one, tokens[1]), (&two, tokens[2])] {
        first
            .record_seed(component, token, &recorded)
            .expect("A records the seed again");
    }
    let mut second = Lease::connect(&database, term).expect("B connects for the lease");
    let deadline = Instant::now() + Duration::from_secs(10);
    while second.take(&two).expect("the lease is read").is_none() {
        assert!(Instant::now() < deadline, "B never took the lease");
        std::thread::sleep(Duration::from_millis(100));
    }
    let refused = first
        .gather_seed(
            &[(&one, tokens[1]), (&two, tokens[2])],
            (&into, tokens[0]),
            &json!({"digest": "sha256:cc", "done": 3, "rejected": []}),
        )
        .expect_err("A's gathering is refused once B holds one lease")
        .to_string();
    assert!(refused.contains("lease"), "{refused}");
    assert_eq!(second.seed_record(&into).expect("read"), Some(gathered));
    assert_eq!(
        second.seed_record(&one).expect("read"),
        Some(recorded.clone())
    );
    assert_eq!(second.seed_record(&two).expect("read"), Some(recorded));
}

/// `story:leader-exits-promptly-on-sigterm` (D3 A): the release of a lease, as a run makes it at
/// exit, waits at most 1 s for its statement and for the lease row's lock whatever the lease's
/// term, where a renewal waits up to a third of it: under a lease of an hour, with another session
/// holding the lease row `FOR UPDATE`, the release answers its error within 1.5 s.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_release_under_a_long_lease_waits_at_most_one_second() {
    let database = database();
    let component = fresh("released");
    let mut lease =
        Lease::connect(&database, Duration::from_secs(3600)).expect("a run connects for the lease");
    let token = lease
        .take(&component)
        .expect("the lease is read")
        .expect("no process holds the lease: the run takes it");
    let table = format!(
        "{}.{}_p_lease",
        database.schema,
        postgres_prefix(&component)
    );
    // Another session holds the lease row locked until the release answered, or for 10 s.
    let url = database.url.clone();
    let (locked, row) = std::sync::mpsc::channel();
    let (answered, release) = std::sync::mpsc::channel::<()>();
    let holder = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        let (mut client, connection) = runtime
            .block_on(tokio_postgres::connect(&url, tokio_postgres::NoTls))
            .expect("a second connection");
        let driver = runtime.spawn(connection);
        let transaction = runtime
            .block_on(client.transaction())
            .expect("a transaction");
        runtime
            .block_on(transaction.simple_query(&format!("SELECT 1 FROM {table} FOR UPDATE")))
            .expect("the lease row is locked");
        locked.send(()).expect("the test waits");
        let _ = release.recv_timeout(Duration::from_secs(10));
        runtime
            .block_on(transaction.commit())
            .expect("the lock is let go");
        drop(client);
        let _ = runtime.block_on(driver);
    });
    row.recv().expect("the lease row is locked");
    let started = Instant::now();
    let released = lease.release(&component, token);
    let took = started.elapsed();
    let _ = answered.send(());
    holder.join().expect("the other session ends");
    assert!(
        took < Duration::from_millis(1500),
        "the release waited {took:?} for the locked lease row: {released:?}"
    );
    assert!(
        released.is_err(),
        "a release that waited out its lock answers an error: {released:?}"
    );
}

/// `story:new-leader-write-while-old-paused`, D1 A: a commit held behind the component's
/// publication lock, which a session outside spindle holds exclusive as eventlog's feed read
/// takes it (`publication_gate`: `pg_advisory_xact_lock` on eventlog's `ADVISORY_KEY` for the
/// coordinate `["<prefix>","publication"]`, in a session whose `search_path` is the store's
/// schema), waits out the store's lock wait and returns [`spindle_kernel::StoreError::Busy`],
/// displayed `store: …` as every store error; it appends nothing.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_commit_behind_the_publication_lock_is_busy() {
    let database = database();
    let component = fresh("busy");
    let mut store = open(&database, &component);
    let set = format!("SET search_path TO {}", database.schema);
    let coordinate = serde_json::to_string(&[postgres_prefix(&component).as_str(), "publication"])
        .expect("the coordinate");
    let url = database.url.clone();
    let (locked, held) = std::sync::mpsc::channel();
    let (answered, end) = std::sync::mpsc::channel::<()>();
    let holder = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        let (mut client, connection) = runtime
            .block_on(tokio_postgres::connect(&url, tokio_postgres::NoTls))
            .expect("a second connection");
        let driver = runtime.spawn(connection);
        runtime
            .block_on(client.batch_execute(&set))
            .expect("the schema is set");
        let transaction = runtime
            .block_on(client.transaction())
            .expect("a transaction");
        runtime
            .block_on(transaction.query_one(
                "SELECT pg_advisory_xact_lock(hashtextextended(current_database() || ':' || \
                 current_schema() || $1,0))::text",
                &[&coordinate],
            ))
            .expect("the publication lock is taken");
        locked.send(()).expect("the test waits");
        let _ = end.recv_timeout(Duration::from_secs(10));
        runtime
            .block_on(transaction.commit())
            .expect("the lock is let go");
        drop(client);
        let _ = runtime.block_on(driver);
    });
    held.recv().expect("the publication lock is held");
    let started = Instant::now();
    let committed = store.commit(&created("west"));
    let took = started.elapsed();
    let _ = answered.send(());
    holder.join().expect("the other session ends");
    let error = committed.expect_err("a commit behind the publication lock fails");
    assert!(
        matches!(error, spindle_kernel::StoreError::Busy(_)),
        "{error:?}"
    );
    assert!(error.to_string().starts_with("store: "), "{error}");
    assert!(took < Duration::from_secs(5), "the commit waited {took:?}");
    assert_eq!(
        store
            .load("apart.match.Match", &json!("one"))
            .expect("the store reads"),
        None,
        "the failed commit wrote no row"
    );
    let scan = store.scan("apart.match.Match").expect("the store scans");
    assert_eq!(scan.version, 0, "the failed commit appended nothing");
}

// `story:seed-record-after-a-component-is-removed`: the seed record kept in the lease table of a
// component a later release removed is found by the table's name, read only where that table
// holds a lease row, and moved out of it only under that table's own lease (D1 A, D2 A). The
// schema is shared with every other case: a scan's answer is checked for what it includes.

/// The lease table of `component` in `database`'s schema, `<schema>.<prefix>_p_lease`.
fn lease_table(database: &Database, component: &str) -> String {
    format!("{}.{}_p_lease", database.schema, postgres_prefix(component))
}

/// The record an earlier release kept in `component`'s lease table: written by a process that
/// took its lease, which then released it, as a release that was stopped leaves it.
fn left_by_an_earlier_release(database: &Database, component: &str, record: &Value) {
    let mut old = Lease::connect(database, Duration::from_secs(1)).expect("the old run connects");
    let token = old
        .take(component)
        .expect("the lease is read")
        .expect("no process holds the lease");
    old.record_seed(component, token, record)
        .expect("the old run records the seed");
    old.release(component, token)
        .expect("the old run releases its lease");
}

/// The scan finds the lease table of a component the current specification does not name, by its
/// table name, also one whose name does not fit a readable prefix (a hashed one), and not the
/// table of a current component.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn an_orphan_lease_table_is_found_by_its_table_name() {
    let database = database();
    let removed = fresh("removed");
    let long = fresh("a-removed-component-with-a-long-name");
    let current = fresh("current");
    assert!(
        long.len() > 31 && postgres_prefix(&long).len() == 32,
        "{long} has a hashed prefix: {}",
        postgres_prefix(&long)
    );
    let mut old = Lease::connect(&database, Duration::from_secs(1)).expect("a run connects");
    for component in [&removed, &long, &current] {
        old.take(component)
            .expect("the lease is read")
            .expect("no process holds the lease");
    }
    let mut lease = Lease::connect(&database, Duration::from_secs(1)).expect("a run connects");
    let found = lease
        .orphan_tables(&[current.as_str()])
        .expect("the schema's lease tables are listed");
    for component in [&removed, &long] {
        assert!(
            found.contains(&lease_table(&database, component)),
            "the lease table of {component} is found: {found:?}"
        );
    }
    assert!(
        !found.contains(&lease_table(&database, &current)),
        "the lease table of a current component is not an orphan: {found:?}"
    );
}

/// A table whose name matches the pattern of a lease table and that holds a `seed` row and no
/// `lease` row is not read: in a `LIKE` pattern `_` matches any one character, so a name alone
/// admits more than lease tables.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_table_matching_the_pattern_without_a_lease_row_is_not_read() {
    let database = database();
    let component = fresh("leaseless");
    let record = json!({"digest": "sha256:dd", "done": 1, "rejected": []});
    left_by_an_earlier_release(&database, &component, &record);
    let table = lease_table(&database, &component);
    sql(&format!("DELETE FROM {table} WHERE row_key = 'lease'"));
    let mut lease = Lease::connect(&database, Duration::from_secs(1)).expect("a run connects");
    assert_eq!(
        lease.orphan_seed_record(&table).expect("the table is read"),
        None,
        "a table with no lease row holds no record a run reads"
    );
    let kept = fresh("kept");
    left_by_an_earlier_release(&database, &kept, &record);
    assert_eq!(
        lease
            .orphan_seed_record(&lease_table(&database, &kept))
            .expect("the table is read"),
        Some(record),
        "the control: the same record beside a lease row is read"
    );
    // A table named as a lease table and of another shape is not listed, so no start stops on
    // a column it lacks.
    let other = lease_table(&database, &fresh("shaped"));
    sql(&format!("CREATE TABLE {other} (note text)"));
    let listed = lease.orphan_tables(&[]).expect("the tables are listed");
    assert!(
        listed.contains(&table) && !listed.contains(&other),
        "{table} is listed and {other} is not: {listed:?}"
    );
}

/// D1 A: handle A holds the first component's lease and the orphan table's; once handle B took
/// the first component's lease at the next token, A's move of the record out of the orphan table
/// is refused by name, and both tables are as they were.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_deposed_process_cannot_move_the_seed_record_out_of_a_removed_components_table() {
    let database = database();
    let first = fresh("first");
    let removed = fresh("removed");
    let recorded = json!({"digest": "sha256:ee", "done": 1, "rejected": []});
    left_by_an_earlier_release(&database, &removed, &recorded);
    let orphan = lease_table(&database, &removed);
    let term = Duration::from_secs(1);
    let mut mover = Lease::connect(&database, term).expect("A connects for the leases");
    let first_token = mover
        .take(&first)
        .expect("the lease is read")
        .expect("A takes the first component's lease");
    let orphan_token = mover
        .take_orphan(&orphan)
        .expect("the lease is read")
        .expect("A takes the orphan table's lease");
    let moved = json!({"digest": "sha256:ee", "done": 2, "rejected": []});
    mover
        .gather_orphan_seed(&[(&orphan, orphan_token)], (&first, first_token), &moved)
        .expect("A moves the record under both leases");
    assert_eq!(mover.orphan_seed_record(&orphan).expect("read"), None);
    assert_eq!(
        mover.seed_record(&first).expect("read"),
        Some(moved.clone())
    );

    sql(&format!(
        "INSERT INTO {orphan} (tenant_id, row_key, body) SELECT tenant_id, 'seed', \
         '{recorded}'::jsonb FROM {orphan} WHERE row_key = 'lease'"
    ));
    let mut second = Lease::connect(&database, term).expect("B connects for the lease");
    let deadline = Instant::now() + Duration::from_secs(10);
    let taken = loop {
        if let Some(taken) = second.take(&first).expect("the lease is read") {
            break taken;
        }
        assert!(Instant::now() < deadline, "B never took the lease");
        std::thread::sleep(Duration::from_millis(100));
    };
    assert_eq!(
        taken,
        first_token + 1,
        "B takes the lease at the next token"
    );
    let refused = mover
        .gather_orphan_seed(
            &[(&orphan, orphan_token)],
            (&first, first_token),
            &json!({"digest": "sha256:ee", "done": 3, "rejected": []}),
        )
        .expect_err("A's move is refused once B holds the first component's lease")
        .to_string();
    assert!(
        refused.contains("lease") && refused.contains(&first),
        "the refusal names the lease taken: {refused}"
    );
    assert_eq!(
        second.orphan_seed_record(&orphan).expect("read"),
        Some(recorded),
        "the orphan row is as it was"
    );
    assert_eq!(
        second.seed_record(&first).expect("read"),
        Some(moved),
        "the first component's row is as it was"
    );
}

/// D1 A: while another handle holds the orphan table's lease, as a process of the old release
/// would, the take of that lease fails, the record still reads, and neither table changes.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn an_orphan_record_under_another_holders_lease_is_read_not_moved() {
    let database = database();
    let first = fresh("first");
    let removed = fresh("removed");
    let recorded = json!({"digest": "sha256:ff", "done": 1, "rejected": []});
    let mut old = Lease::connect(&database, Duration::from_secs(60)).expect("the old run connects");
    let old_token = old
        .take(&removed)
        .expect("the lease is read")
        .expect("the old run takes its lease");
    old.record_seed(&removed, old_token, &recorded)
        .expect("the old run records the seed");
    let orphan = lease_table(&database, &removed);

    let mut lease = Lease::connect(&database, Duration::from_secs(1)).expect("a run connects");
    lease
        .take(&first)
        .expect("the lease is read")
        .expect("the run takes the first component's lease");
    assert_eq!(
        lease.take_orphan(&orphan).expect("the lease is read"),
        None,
        "the old run holds the orphan table's lease"
    );
    assert_eq!(
        lease.orphan_seed_record(&orphan).expect("read"),
        Some(recorded.clone()),
        "the record is read"
    );
    assert_eq!(lease.seed_record(&first).expect("read"), None);
    assert!(
        old.renew(&removed, old_token).expect("the lease is read"),
        "the old run still holds its lease"
    );
    assert_eq!(
        lease.orphan_seed_record(&orphan).expect("read"),
        Some(recorded)
    );
}

/// D1 A: handle A holds the first component's lease and handle B the orphan table's, as a process
/// of the old release would. A's move of the orphan table's record into the first component's
/// table, given B's token, is refused naming the orphan table's lease, and both tables are as they
/// were. With the first component's lease alone as the guard (D1 B) the move would land.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_move_out_of_an_orphan_table_whose_lease_another_holds_is_refused() {
    let database = database();
    let first = fresh("first");
    let removed = fresh("removed");
    let recorded = json!({"digest": "sha256:ab", "done": 1, "rejected": []});
    left_by_an_earlier_release(&database, &removed, &recorded);
    let orphan = lease_table(&database, &removed);
    let mut holder =
        Lease::connect(&database, Duration::from_secs(60)).expect("B connects for the lease");
    let held = holder
        .take_orphan(&orphan)
        .expect("the lease is read")
        .expect("B takes the orphan table's lease");
    let mut mover =
        Lease::connect(&database, Duration::from_secs(1)).expect("A connects for the lease");
    let first_token = mover
        .take(&first)
        .expect("the lease is read")
        .expect("A takes the first component's lease");
    let refused = mover
        .gather_orphan_seed(
            &[(&orphan, held)],
            (&first, first_token),
            &json!({"digest": "sha256:ab", "done": 2, "rejected": []}),
        )
        .expect_err("A's move is refused while B holds the orphan table's lease")
        .to_string();
    assert!(
        refused.contains("lease") && refused.contains(&orphan),
        "the refusal names the orphan table's lease: {refused}"
    );
    assert_eq!(
        mover.orphan_seed_record(&orphan).expect("read"),
        Some(recorded)
    );
    assert_eq!(mover.seed_record(&first).expect("read"), None);
}

/// Adversary round 3: the records of two orphan tables are removed, and put back, in one
/// transaction under both tables' leases. Given a token the second table's lease row does not
/// name, each is refused naming that table's lease, and neither table changes: the first table's
/// row is not removed, or written, alone.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn orphan_seed_records_are_removed_and_put_back_all_or_none() {
    let database = database();
    let recorded = json!({"digest": "sha256:ac", "done": 1, "rejected": []});
    let tables: Vec<String> = ["removed", "retired"]
        .into_iter()
        .map(|component| {
            let component = fresh(component);
            left_by_an_earlier_release(&database, &component, &recorded);
            lease_table(&database, &component)
        })
        .collect();
    let mut lease = Lease::connect(&database, Duration::from_secs(1)).expect("a run connects");
    let tokens: Vec<u64> = tables
        .iter()
        .map(|table| {
            lease
                .take_orphan(table)
                .expect("the lease is read")
                .expect("no process holds the lease")
        })
        .collect();
    let records = |lease: &mut Lease| -> Vec<Option<Value>> {
        tables
            .iter()
            .map(|table| lease.orphan_seed_record(table).expect("read"))
            .collect()
    };
    let wrong = [
        (tables[0].as_str(), tokens[0]),
        (tables[1].as_str(), tokens[1] + 1),
    ];
    let refused = lease
        .forget_orphan_seeds(&wrong)
        .expect_err("a removal under a token the lease row does not name is refused")
        .to_string();
    assert!(refused.contains(&tables[1]), "{refused}");
    assert_eq!(records(&mut lease), vec![Some(recorded.clone()); 2]);

    let held = [
        (tables[0].as_str(), tokens[0]),
        (tables[1].as_str(), tokens[1]),
    ];
    lease
        .forget_orphan_seeds(&held)
        .expect("both records are removed");
    assert_eq!(records(&mut lease), vec![None; 2]);

    let refused = lease
        .record_orphan_seeds(&[
            (tables[0].as_str(), tokens[0], &recorded),
            (tables[1].as_str(), tokens[1] + 1, &recorded),
        ])
        .expect_err("a put-back under a token the lease row does not name is refused")
        .to_string();
    assert!(refused.contains(&tables[1]), "{refused}");
    assert_eq!(records(&mut lease), vec![None; 2]);
    lease
        .record_orphan_seeds(&[
            (tables[0].as_str(), tokens[0], &recorded),
            (tables[1].as_str(), tokens[1], &recorded),
        ])
        .expect("both records are put back");
    assert_eq!(records(&mut lease), vec![Some(recorded); 2]);
}

#[path = "adversary_w36_u3.rs"]
mod adversary_w36_u3;
