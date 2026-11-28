//! Adversary cases of wave 36, unit 3 (`story:paused-leader-answer-steady`): a leased write whose
//! commit outcome is unknown is sent once more with the same group. The unit's own cases cover a
//! first attempt that did not land; these drive the branches they leave open: a first attempt
//! that did land (the resend must answer it landed, once), a resend that cannot settle the
//! outcome (the answer stays unknown) and a write without a lease (unchanged: unknown).
//!
//! A child module of `postgres`, so the lane's filter (`test(~postgres::)`) selects it and the
//! unit's proxy and helpers are reached through `super`.

use std::io::{Read as _, Write as _};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::json;
use spindle_kernel::{Database, Lease, Store as _, StoreError, postgres_prefix};

use super::{
    COMMIT, Hook, Proxy, contains, created, database, end_the_write, fresh, open, side, sql_value,
};

/// What [`Cutter`] does with the armed `COMMIT`.
#[derive(Clone, Copy)]
enum Cut {
    /// Passes the `COMMIT` to the server, withholds every byte of its answer, runs the hook, then
    /// closes the client's connection: the write landed and the client is not told.
    Landed,
    /// Drops the `COMMIT` and closes the client's connection at once, while the server's session
    /// stays open, idle inside the write, for this long before it is closed too.
    Stuck(Duration),
}

type Armed = Arc<Mutex<Option<(Cut, Hook)>>>;

/// A TCP proxy in front of the test database, as [`Proxy`], that cuts the client off at the first
/// `COMMIT` of a connection that named `marker`, as [`Cut`] says.
struct Cutter {
    address: SocketAddr,
    target: String,
    armed: Armed,
    ran: Arc<Mutex<Option<Result<(), String>>>>,
}

impl Cutter {
    fn start(database: &Database, marker: &str) -> Self {
        let config: tokio_postgres::Config = database.url.parse().expect("the test URL parses");
        let host = match config.get_hosts().first() {
            Some(tokio_postgres::config::Host::Tcp(host)) => host.clone(),
            other => panic!("the test database is reached over TCP: {other:?}"),
        };
        let port = config.get_ports().first().copied().unwrap_or(5432);
        let target = format!("{host}:{port}");
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port for the proxy");
        let address = listener.local_addr().expect("the proxy's address");
        let armed: Armed = Arc::default();
        let ran: Arc<Mutex<Option<Result<(), String>>>> = Arc::default();
        let (to, marker) = (target.clone(), marker.as_bytes().to_vec());
        let (hooks, outcomes) = (Arc::clone(&armed), Arc::clone(&ran));
        std::thread::spawn(move || {
            for client in listener.incoming() {
                let Ok(client) = client else { break };
                let Ok(server) = TcpStream::connect(&to) else {
                    break;
                };
                cut(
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

    fn database(&self, database: &Database) -> Database {
        let url = database
            .url
            .replacen(&self.target, &self.address.to_string(), 1);
        assert_ne!(url, database.url, "the URL names {}", self.target);
        Database::new(url)
    }

    fn arm(&self, how: Cut, hook: Hook) {
        *self.armed.lock().unwrap_or_else(PoisonError::into_inner) = Some((how, hook));
    }

    fn ran(&self) -> Option<Result<(), String>> {
        self.ran
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

fn cut(
    client: TcpStream,
    server: TcpStream,
    marker: Vec<u8>,
    armed: Armed,
    ran: Arc<Mutex<Option<Result<(), String>>>>,
) {
    let muted = Arc::new(AtomicBool::new(false));
    let (mut answers, mut asker) = (
        server.try_clone().expect("the server's stream"),
        client.try_clone().expect("the client's stream"),
    );
    let silent = Arc::clone(&muted);
    std::thread::spawn(move || {
        let mut buffer = vec![0_u8; 64 * 1024];
        loop {
            let read = answers.read(&mut buffer).unwrap_or(0);
            if read == 0 {
                let _ = asker.shutdown(Shutdown::Both);
                break;
            }
            if silent.load(Ordering::SeqCst) {
                continue;
            }
            if asker.write_all(&buffer[..read]).is_err() {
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
                let _ = server.shutdown(Shutdown::Both);
                break;
            }
            let chunk = &buffer[..read];
            named |= contains(chunk, &marker);
            if contains(chunk, COMMIT) {
                let armed = named
                    .then(|| armed.lock().unwrap_or_else(PoisonError::into_inner).take())
                    .flatten();
                named = false;
                if let Some((how, hook)) = armed {
                    match how {
                        Cut::Landed => {
                            muted.store(true, Ordering::SeqCst);
                            let _ = server.write_all(chunk);
                            let outcome =
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(hook))
                                    .unwrap_or_else(|_| Err("the hook panicked".to_owned()));
                            *ran.lock().unwrap_or_else(PoisonError::into_inner) = Some(outcome);
                            let _ = asks.shutdown(Shutdown::Both);
                            let _ = server.shutdown(Shutdown::Both);
                        }
                        Cut::Stuck(open) => {
                            muted.store(true, Ordering::SeqCst);
                            let _ = asks.shutdown(Shutdown::Both);
                            let outcome =
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(hook))
                                    .unwrap_or_else(|_| Err("the hook panicked".to_owned()));
                            *ran.lock().unwrap_or_else(PoisonError::into_inner) = Some(outcome);
                            std::thread::sleep(open);
                            let _ = server.shutdown(Shutdown::Both);
                        }
                    }
                    break;
                }
            }
            if server.write_all(chunk).is_err() {
                break;
            }
        }
    });
}

/// The append groups `marker`'s table holds, `marker` being `<prefix>_append_groups`.
fn groups(marker: &str) -> u64 {
    sql_value(&format!("SELECT count(*)::text FROM {marker}"))
        .and_then(|count| count.parse().ok())
        .unwrap_or(0)
}

/// Waits until `marker`'s table holds more than `before` groups: the held write committed.
fn committed(marker: &str, before: u64) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(5);
    while groups(marker) <= before {
        if Instant::now() >= deadline {
            return Err(format!(
                "the write never committed: {marker} holds {before} groups"
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

/// `story:paused-leader-answer-steady`, the branch the unit's cases leave open: the first
/// `COMMIT` reached the server and landed, and only its answer was lost, so the store reads the
/// outcome as unknown; meanwhile the lease ran out and another process took it. The resend with
/// the same idempotency key must find the group recorded and answer it landed (CHANGELOG: "it is
/// answered as landed where the first attempt committed"), not refuse it by the fence and not land
/// it again. A resend under a fresh key, or one that ran the fence before reading the key's
/// record, answers otherwise.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_leased_write_that_landed_but_whose_answer_was_lost_is_answered_landed_once() {
    let direct = database();
    let component = fresh("lost");
    let marker = format!("{}_append_groups", postgres_prefix(&component));
    let proxy = Cutter::start(&direct, &marker);
    let database = proxy.database(&direct);
    let term = Duration::from_secs(3);
    let mut first = Lease::connect(&database, term).expect("A connects for the lease");
    let token = first
        .take(&component)
        .expect("the lease is read")
        .expect("no process holds the lease: A takes it");
    let mut a = open(&database, &component);
    let before = groups(&marker);
    let (took, taken) = std::sync::mpsc::channel();
    let (other, named, table) = (direct.clone(), component.clone(), marker.clone());
    proxy.arm(
        Cut::Landed,
        Box::new(move || {
            committed(&table, before)?;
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
        }),
    );
    let answered = a.commit(&created("west"));
    assert_eq!(
        proxy.ran(),
        Some(Ok(())),
        "the write's COMMIT landed, its answer was lost"
    );
    let (taken, second) = taken.recv().expect("B took the lease");
    assert!(taken > token, "B's token {taken} follows A's {token}");
    assert!(
        answered.is_ok(),
        "the first COMMIT landed, so the resend with the same key answers it landed: {answered:?}"
    );
    let mut reader = open(&direct, &component);
    let loaded = reader
        .load("apart.match.Match", &json!("one"))
        .expect("the store reads")
        .expect("A's write is held");
    assert_eq!(side(&loaded), &json!("west"));
    assert_eq!(loaded.version, 1, "the write landed once");
    assert_eq!(
        groups(&marker),
        before + 1,
        "one append group landed, not two"
    );
    drop(second);
}

/// The other branch the unit's cases leave open: the resend cannot settle the outcome, because
/// the first attempt's session is still open on the server (its `COMMIT` never reached it, its
/// client gave up), holding the group's idempotency key. The resend waits out the lock wait and
/// fails; the outcome stays unknown (`Unknown`, answered `500` `committed: "unknown"`), not the
/// resend's own lock error, which reads as a write that committed nothing. Once that session
/// ends, nothing landed.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn a_leased_write_whose_resend_cannot_settle_its_outcome_stays_unknown() {
    let direct = database();
    let component = fresh("stuck");
    let marker = format!("{}_append_groups", postgres_prefix(&component));
    let proxy = Cutter::start(&direct, &marker);
    let database = proxy.database(&direct);
    let mut first =
        Lease::connect(&database, Duration::from_secs(30)).expect("A connects for the lease");
    first
        .take(&component)
        .expect("the lease is read")
        .expect("no process holds the lease: A takes it");
    let mut a = open(&database, &component);
    proxy.arm(Cut::Stuck(Duration::from_secs(4)), Box::new(|| Ok(())));
    let started = Instant::now();
    let answered = a.commit(&created("west"));
    let took = started.elapsed();
    assert_eq!(proxy.ran(), Some(Ok(())), "the write's COMMIT was cut");
    assert!(
        took < Duration::from_secs(8),
        "the write answered within {took:?}"
    );
    assert!(
        matches!(answered, Err(StoreError::Unknown(_))),
        "the first attempt's session still holds the write, so its outcome stays unknown: \
         {answered:?}"
    );
    let deadline = Instant::now() + Duration::from_secs(8);
    while sql_value(&format!(
        "SELECT count(*)::text FROM pg_stat_activity WHERE state = 'idle in transaction' \
         AND position('{marker}' in query) > 0"
    ))
    .as_deref()
        != Some("0")
    {
        assert!(
            Instant::now() < deadline,
            "the first attempt's session ends"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let mut reader = open(&direct, &component);
    assert_eq!(
        reader
            .load("apart.match.Match", &json!("one"))
            .expect("the store reads"),
        None,
        "nothing landed"
    );
    drop(first);
}

/// CHANGELOG: "Writes without a lease are unchanged." A write of a store opened under no lease,
/// whose session the server ended before its `COMMIT` reached it, is not sent again: its outcome
/// stays unknown, as before the unit.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn an_unleased_write_whose_session_ended_before_its_commit_stays_unknown() {
    let direct = database();
    let component = fresh("unleased");
    let marker = format!("{}_append_groups", postgres_prefix(&component));
    let proxy = Proxy::start(&direct, &marker);
    let database = proxy.database(&direct);
    let mut a = open(&database, &component);
    proxy.arm(Box::new(move || end_the_write(&marker)));
    let answered = a.commit(&created("west"));
    assert_eq!(proxy.ran(), Some(Ok(())), "the write's COMMIT was held");
    assert!(
        matches!(answered, Err(StoreError::Unknown(_))),
        "a write without a lease is not sent again: its outcome stays unknown: {answered:?}"
    );
    let mut reader = open(&direct, &component);
    assert_eq!(
        reader
            .load("apart.match.Match", &json!("one"))
            .expect("the store reads"),
        None,
        "nothing landed"
    );
}
