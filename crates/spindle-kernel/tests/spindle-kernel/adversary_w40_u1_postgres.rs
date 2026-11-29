//! Adversary, wave 40 unit 1 (`story:feed-turn-wait-under-long-hold`): a read of a PostgreSQL
//! store's reading handle that waits for the feed holds no turn while it waits. Each question of
//! that wait takes a turn of its own, and the read after it another.
//!
//! These cases drive the public reading handle against a real server, where the unit's own
//! cases drive a stub (`sqlite.rs` `mod tests`) and its lane case may pass before the change.
//! Ignored without `SPINDLE_TEST_DATABASE_URL`; `task check:postgres` runs them.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::json;
use spindle_kernel::{Change, Database, PostgresStore, Reading, Row, Store};

const ENTITY: &str = "apart.match.Match";

fn database(pool: usize) -> Database {
    let url = std::env::var("SPINDLE_TEST_DATABASE_URL")
        .expect("SPINDLE_TEST_DATABASE_URL names a loopback PostgreSQL (task check:postgres)");
    let mut database = Database::new(url);
    database.pool = pool;
    database
}

/// A component name no earlier run used.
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

/// A store of `pool` connections whose feed wait asks after 300 ms and gives up at 10 s, and its
/// reading handle.
fn store(pool: usize, stem: &str) -> (PostgresStore, Arc<dyn Reading>) {
    let database = database(pool);
    let component = fresh(stem);
    let mut store = PostgresStore::open(&database, &component, 1)
        .unwrap_or_else(|error| panic!("the store of {component} opens: {error}"));
    store.feed_wait(Duration::from_millis(300), Duration::from_secs(10));
    let reading = store
        .reading()
        .expect("a PostgreSQL store reads beside its writer");
    (store, reading)
}

/// The match `identity` created with one event, `apart.match.Opened`.
fn opened(identity: &str) -> Change {
    Change {
        entity: ENTITY.to_owned(),
        identity: json!(identity),
        expected: None,
        row: Row {
            state: "open".to_owned(),
            fields: BTreeMap::from([("side".to_owned(), json!("west"))]),
        },
        events: vec![spindle_kernel::Event {
            name: "apart.match.Opened".to_owned(),
            payload: serde_json::Map::new(),
        }],
        scanned: Vec::new(),
    }
}

fn names(committed: &[spindle_kernel::Committed]) -> Vec<&str> {
    committed
        .iter()
        .map(|committed| committed.event.name.as_str())
        .collect()
}

/// A write transaction on a connection of its own, open once it took a transaction id, held
/// for `held`: it holds back the feed of every store on the server that wrote after it.
fn older_transaction(held: Duration) -> std::thread::JoinHandle<()> {
    let url = database(1).url;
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

/// The acceptance of the story on a real server, where the unit's lane case may pass before the
/// change: with a pool of 1 the handle runs one read at a time, and a scan, a count and the log's
/// id each answer at once beside a read the feed holds back, while that read still waits.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn every_other_read_answers_at_once_beside_a_held_back_read_on_postgres() {
    let (mut store, reading) = store(1, "w40beside");
    let holder = older_transaction(Duration::from_millis(2500));
    store.commit(&opened("one")).expect("the match is created");
    let (answered, answer) = std::sync::mpsc::channel();
    let held = Arc::clone(&reading);
    let waiting = std::thread::spawn(move || {
        let read = held.events_after(0, usize::MAX);
        let _ = answered.send(read.map(|read| names(&read).len()));
    });
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        answer.try_recv().is_err(),
        "the first read waits for the write the older transaction holds back"
    );
    let started = Instant::now();
    let scan = reading.scan(ENTITY).expect("the scan answers");
    let counts = reading
        .counts(&[ENTITY.to_owned()])
        .expect("the count answers");
    // The id reads the feed's first event without waiting for the feed: `0` here, since the feed
    // withholds the only event. Its callers read it after a read that waited.
    let _id = reading.events_id().expect("the log's id answers");
    let took = started.elapsed();
    assert_eq!(scan.rows.len(), 1, "the scan holds the match");
    assert_eq!(counts.get(ENTITY), Some(&1), "the count holds the match");
    assert!(
        took < Duration::from_millis(1000),
        "three reads beside a held-back read took {took:?}: they waited for its turn"
    );
    assert!(
        answer.try_recv().is_err(),
        "the first read still waits while the others answered"
    );
    assert_eq!(
        answer
            .recv_timeout(Duration::from_secs(10))
            .expect("the first read ends")
            .expect("the first read answers"),
        1,
        "the first read answers the one event once the older transaction ended"
    );
    waiting.join().expect("the first read ends");
    holder.join().expect("the older transaction ends");
}

/// Stop: several reads the feed holds back on one turn, each asking its questions on that turn,
/// are each given up within half a second of their stop, the older transaction still open.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn held_back_reads_sharing_one_turn_are_each_given_up_at_stop_on_postgres() {
    let (mut store, reading) = store(1, "w40stop");
    let holder = older_transaction(Duration::from_secs(4));
    store.commit(&opened("one")).expect("the match is created");
    let stop = Arc::new(AtomicBool::new(false));
    let (answered, answer) = std::sync::mpsc::channel();
    let readers: Vec<_> = (0..6)
        .map(|which| {
            let (reading, stop, answered) =
                (Arc::clone(&reading), Arc::clone(&stop), answered.clone());
            std::thread::spawn(move || {
                let given_up = match which % 3 {
                    0 => reading
                        .events_after_unless_stopped(0, usize::MAX, &stop)
                        .map(|read| read.is_none()),
                    1 => reading
                        .events_head_unless_stopped(&stop)
                        .map(|head| head.is_none()),
                    _ => reading
                        .events_placed_after_unless_stopped(0, 64, &stop)
                        .map(|placed| placed.is_empty()),
                };
                let _ = answered.send((which, Instant::now(), given_up));
            })
        })
        .collect();
    // Past the bound, so each read has asked whether an older transaction holds it back.
    std::thread::sleep(Duration::from_millis(800));
    assert!(
        answer.try_recv().is_err(),
        "the reads wait for the write the older transaction holds back"
    );
    let stopped = Instant::now();
    stop.store(true, Ordering::SeqCst);
    for _ in 0..6 {
        let (which, returned, given_up) = answer
            .recv_timeout(Duration::from_millis(1500))
            .expect("each stopped read returns, the older transaction still open");
        let after = returned.saturating_duration_since(stopped);
        assert!(
            after < Duration::from_millis(500),
            "read {which} returned {after:?} after its stop"
        );
        assert!(
            matches!(given_up, Ok(true)),
            "read {which} is given up and answers nothing: {given_up:?}"
        );
    }
    for reader in readers {
        reader.join().expect("a reader ends");
    }
    holder.join().expect("the older transaction ends");
}

/// The turn count with a pool of 3 (2 turns): eight reads the feed holds back, of the events and
/// of the head, all answer once the older transaction ended, and a scan beside them answers at
/// once while they wait.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn many_held_back_reads_on_two_turns_all_answer_on_postgres() {
    let (mut store, reading) = store(3, "w40many");
    let holder = older_transaction(Duration::from_millis(2000));
    store.commit(&opened("one")).expect("the match is created");
    let readers: Vec<_> = (0..8)
        .map(|which| {
            let reading = Arc::clone(&reading);
            std::thread::spawn(move || {
                if which % 2 == 0 {
                    reading
                        .events_after(0, usize::MAX)
                        .map(|read| names(&read).len() as u64)
                } else {
                    reading.events_head().map(|head| u64::from(head > 0))
                }
            })
        })
        .collect();
    std::thread::sleep(Duration::from_millis(600));
    let started = Instant::now();
    let scan = reading.scan(ENTITY).expect("the scan answers");
    let took = started.elapsed();
    assert_eq!(scan.rows.len(), 1, "the scan holds the match");
    assert!(
        took < Duration::from_millis(700),
        "a scan beside eight held-back reads took {took:?}"
    );
    for (which, reader) in readers.into_iter().enumerate() {
        let read = reader.join().expect("a reader ends");
        assert!(
            matches!(read, Ok(1)),
            "read {which} answers the one event, or a head past 0: {read:?}"
        );
    }
    holder.join().expect("the older transaction ends");
}

/// The scoper's note on D3: a write that lands while a read waits for the feed does not keep the
/// reads beside it waiting, and the read answers the write it waited for.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_write_landing_during_a_held_back_read_holds_no_read_beside_it_on_postgres() {
    let (mut store, reading) = store(2, "w40landing");
    let holder = older_transaction(Duration::from_millis(2000));
    store
        .commit(&opened("one"))
        .expect("the first match is created");
    let held = Arc::clone(&reading);
    let waiting = std::thread::spawn(move || held.events_after(0, usize::MAX));
    std::thread::sleep(Duration::from_millis(400));
    store
        .commit(&opened("two"))
        .expect("a second match is created while the read waits");
    let started = Instant::now();
    let scan = reading.scan(ENTITY).expect("the scan answers");
    let took = started.elapsed();
    assert_eq!(scan.rows.len(), 2, "the scan holds both matches");
    assert!(
        took < Duration::from_millis(700),
        "a scan beside the held-back read took {took:?}"
    );
    let read = waiting
        .join()
        .expect("the read ends")
        .expect("the read answers");
    assert!(
        !read.is_empty()
            && names(&read)
                .iter()
                .all(|name| *name == "apart.match.Opened"),
        "the read answers at least the write it waited for: {:?}",
        names(&read)
    );
    holder.join().expect("the older transaction ends");
}
