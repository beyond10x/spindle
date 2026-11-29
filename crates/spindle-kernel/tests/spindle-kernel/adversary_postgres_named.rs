//! Adversary pass 3, wave 19 (story postgres-store): the PostgreSQL scan that reads the entity's
//! own stream and one `spindle.row` per instance its schema-2 `spindle.written` events name,
//! against the SQLite store on the same command sequences, beside concurrent writes, with
//! identities that need escaping, and at many instances.
//!
//! Ignored without `SPINDLE_TEST_DATABASE_URL` (a loopback PostgreSQL whose role may create
//! schemas and tables), except the `database_url` cases, which connect nowhere they can reach.
//! Every case writes in the schema `adv3_w19`, under component names no earlier run used. The
//! measuring cases are meant for a release build (`cargo test --release`), one at a time.

use std::collections::BTreeMap;
use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Once};
use std::time::{Duration, Instant};

use eventlog_core::{
    AppendGroup, AtomicEventStore, CommandMeta, Expected, NewEvent, StreamAppend, StreamId,
    TenantId, new_event_id, request_hash,
};
use eventlog_sqlite::SqliteEventStore;
use serde_json::{Map, Value, json};
use spindle_kernel::{
    Change, Database, Event, PostgresStore, Removal, Row, Scan, Scanned, SqliteStore, StateLock,
    StateSource, StateTarget, Store, Write,
};

use crate::postgres_reads;

const SCHEMA: &str = "adv3_w19";
const ALPHA: &str = "adv3.a.Alpha";
const BETA: &str = "adv3.b.Beta";

fn url() -> String {
    std::env::var("SPINDLE_TEST_DATABASE_URL")
        .expect("SPINDLE_TEST_DATABASE_URL names a loopback PostgreSQL (task check:postgres)")
}

fn sql(statement: &str) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    runtime.block_on(async {
        let (client, connection) = tokio_postgres::connect(&url(), tokio_postgres::NoTls)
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

/// The PostgreSQL advisory lock a case holds while it creates the schema: cases running side by
/// side on a fresh database race their `CREATE SCHEMA IF NOT EXISTS` into a unique violation
/// (`pg_namespace_nspname_index`), and under cargo-nextest each case is a process of its own.
const SCHEMA_LOCK: i64 = 5_312_021_918;

/// Created once per test process, under [`SCHEMA_LOCK`] across processes.
static SCHEMA_CREATED: Once = Once::new();

fn database() -> Database {
    SCHEMA_CREATED.call_once(|| {
        sql(&format!(
            "BEGIN; SELECT pg_advisory_xact_lock({SCHEMA_LOCK}); \
                 CREATE SCHEMA IF NOT EXISTS {SCHEMA}; COMMIT"
        ));
    });
    let mut database = Database::new(url());
    database.schema = SCHEMA.to_owned();
    database
}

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

fn table(component: &str) -> String {
    format!(
        "{SCHEMA}.{}_events",
        spindle_kernel::postgres_prefix(component)
    )
}

fn sqlite() -> (tempfile::TempDir, SqliteStore) {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let store = SqliteStore::open(&directory.path().join("adv3.sqlite")).expect("SQLite opens");
    (directory, store)
}

/// A fixed-seed xorshift: the sequences are the same on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }
}

/// Identities whose stream id, a JSON text, needs escaping inside the JSON object a schema-2
/// `spindle.written` event is, or is no string at all.
fn identities() -> Vec<Value> {
    vec![
        json!("plain"),
        json!("quo\"te"),
        json!("back\\slash"),
        json!("new\nline\ttab\r"),
        json!("\u{1}\u{1f}\u{8}\u{c}"),
        json!(" spaced  out "),
        json!("a:b/c?d#e@f%40"),
        json!("{\"rows\":{}}"),
        json!(""),
        json!(7),
        json!(-0.5),
        json!(12_345_678_901_234_567_890_u64),
        json!(1e300),
        json!({"k": "v", "n": [1, 2]}),
        json!(["x", 1, null]),
        json!(true),
        json!("x".repeat(300)),
    ]
}

fn row(state: &str, step: usize, identity: &Value) -> Row {
    Row {
        state: state.to_owned(),
        fields: BTreeMap::from([
            ("step".to_owned(), json!(step)),
            ("id".to_owned(), identity.clone()),
        ]),
    }
}

fn events(count: u64) -> Vec<Event> {
    (0..count)
        .map(|index| Event {
            name: "adv3.Happened".to_owned(),
            payload: Map::from_iter([("index".to_owned(), json!(index))]),
        })
        .collect()
}

/// Where an instance's stream stands: its version and whether its row rests.
#[derive(Clone, Copy, Default)]
struct Standing {
    version: u64,
    resting: bool,
}

/// A group of one to four writes over `ALPHA` and `BETA`, drawn from `rng` against `model`:
/// creations, updates, removals, re-creations of removed identities, an instance written more
/// than once in the group, now and then a stale version or a condition on a scan, valid or
/// stale. Returns the writes and the standing they leave, should they land.
fn group(
    rng: &mut Rng,
    step: usize,
    pool: &[Value],
    model: &BTreeMap<(String, String), Standing>,
    versions: &BTreeMap<String, u64>,
) -> (Vec<Write>, BTreeMap<(String, String), Standing>) {
    let mut after = BTreeMap::<(String, String), Standing>::new();
    let mut writes = Vec::new();
    for _ in 0..=rng.below(4) {
        let entity = if rng.below(3) == 0 { BETA } else { ALPHA };
        let identity = pool[rng.below(pool.len() as u64) as usize].clone();
        let key = (entity.to_owned(), identity.to_string());
        let standing = after
            .get(&key)
            .or_else(|| model.get(&key))
            .copied()
            .unwrap_or_default();
        let added = rng.below(3);
        let landed = standing.version + added + 1;
        if standing.resting {
            let mut expected = standing.version;
            if rng.below(25) == 0 {
                expected = if expected > 1 {
                    expected - 1
                } else {
                    expected + 1
                };
            }
            if rng.below(3) == 0 {
                writes.push(Write::Remove(Removal {
                    entity: entity.to_owned(),
                    identity: identity.clone(),
                    expected,
                    events: events(added),
                    scanned: Vec::new(),
                }));
                after.insert(
                    key,
                    Standing {
                        version: landed,
                        resting: false,
                    },
                );
            } else {
                writes.push(Write::Commit(Change {
                    entity: entity.to_owned(),
                    identity: identity.clone(),
                    expected: Some(expected),
                    row: row(
                        ["open", "won", "lost"][rng.below(3) as usize],
                        step,
                        &identity,
                    ),
                    events: events(added),
                    scanned: Vec::new(),
                }));
                after.insert(
                    key,
                    Standing {
                        version: landed,
                        resting: true,
                    },
                );
            }
        } else {
            writes.push(Write::Commit(Change {
                entity: entity.to_owned(),
                identity: identity.clone(),
                expected: None,
                row: row("open", step, &identity),
                events: events(added),
                scanned: Vec::new(),
            }));
            after.insert(
                key,
                Standing {
                    version: landed,
                    resting: true,
                },
            );
        }
    }
    if rng.below(5) == 0
        && let Some(Write::Commit(change)) = writes
            .iter_mut()
            .find(|write| matches!(write, Write::Commit(_)))
    {
        let entity = if rng.below(2) == 0 { ALPHA } else { BETA };
        let mut version = versions.get(entity).copied().unwrap_or(0);
        if rng.below(4) == 0 {
            version += 1;
        }
        change.scanned = vec![Scanned {
            entity: entity.to_owned(),
            version,
        }];
    }
    (writes, after)
}

/// What a store answers for `ALPHA` and `BETA`: each scan, or its error.
fn scans(store: &mut dyn Store) -> Vec<Result<Scan, String>> {
    [ALPHA, BETA]
        .iter()
        .map(|entity| store.scan(entity).map_err(|error| error.to_string()))
        .collect()
}

/// The groups [`adv3_drawn_command_sequences_scan_as_sqlite_does`] draws.
const DRAWN_GROUPS: usize = 200;

/// The writes of [`SEED`] that bring `ALPHA`'s version near the end of its stream's first page
/// before the drawn groups start.
const SEEDED: usize = 900;

/// The identity of `ALPHA` the [`SEEDED`] writes update one after another, none of the drawn
/// identities.
const SEED: &str = "seed";

/// The events one page of a read of a stream holds: `ALPHA`'s stream outgrows it.
const PAGE: u64 = 1_000;

/// How near `ALPHA`'s version comes to a multiple of [`PAGE`] before both stores scan after
/// every group.
const PAGE_EDGE: u64 = 10;

/// Appends to `component`'s log what `count` writes of [`SEED`], one write to a group, append:
/// its `spindle.row` events at versions 1 to `count`, the row of version `v` at step `v`, and
/// `ALPHA`'s schema-2 `spindle.written` events naming it at each.
fn seeded_by_sql(component: &str, count: usize) {
    let table = table(component);
    let columns = "tenant_id, stream_type, stream_id, version, event_id, event_name, \
                   event_schema_version, occurred_at, recorded_at, subject, actor, request_id, \
                   trace_id, data";
    sql(&format!(
        "INSERT INTO {table} ({columns}) SELECT 'local', '{ALPHA}', '\"{SEED}\"', g, \
         gen_random_uuid(), 'spindle.row', 1, now(), now(), 'a', 'a', 'a', 'a', \
         jsonb_build_object('state', 'open', 'fields', jsonb_build_object('step', g, 'id', \
         '{SEED}')) FROM generate_series(1, {count}) g ORDER BY g; \
         INSERT INTO {table} ({columns}) SELECT 'local', 'spindle:entity', '{ALPHA}', g, \
         gen_random_uuid(), 'spindle.written', 2, now(), now(), 'a', 'a', 'a', 'a', \
         jsonb_build_object('rows', jsonb_build_object('\"{SEED}\"', g), 'removed', \
         '{{}}'::jsonb) FROM generate_series(1, {count}) g ORDER BY g; ANALYZE {table}"
    ));
}

/// Story: "The store passes the kernel's store contract exactly as the SQLite store does."
/// [`DRAWN_GROUPS`] groups drawn at a fixed seed, each committed to a SQLite store and to a
/// PostgreSQL store: both land or both are refused, after every group. Both scan `ALPHA` and
/// `BETA` alike (rows, versions, the entity's version) before the first group, after every
/// twentieth, after every group that leaves `ALPHA`'s version within [`PAGE_EDGE`] of a
/// multiple of [`PAGE`], and after the last; a PostgreSQL store opened anew every 100 groups
/// scans them alike too. `ALPHA`'s stream outgrows one page: [`SEEDED`] writes of [`SEED`]
/// stand in it before the first group, committed to SQLite and appended to PostgreSQL's table
/// as its writes append them, and the drawn groups take it from 900 across the page edge.
///
/// A scan of the PostgreSQL store reads `ALPHA`'s whole stream, so a scan after every one of
/// 2,400 groups made the case quadratic in that stream: 46 of its 61 s. A stored state that
/// parts from SQLite's between two scans is still apart at the next one, and the next group's
/// outcome is compared after every group, its expected versions drawn from SQLite's scan after
/// every group; the page edge, where a read could part for a few versions only, is scanned
/// after every group.
///
/// The case drew 1,350 groups to take `ALPHA` across the page edge by drawn groups alone: 12 s
/// alone on 4 CPUs of 2 cores and 15 to 33 s in the lane, most of it a commit of every group to
/// both stores (`story:postgres-lane-margin`). From 800, 400 groups took 3 s alone and 10 to
/// 18 s in the lane, most of it again a commit of every group to both stores; from 900, 200
/// groups cross the same edge (`story:postgres-lane-margin-ci`).
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn adv3_drawn_command_sequences_scan_as_sqlite_does() {
    let database = database();
    let component = fresh("drawn");
    drop(open(&database, &component));
    seeded_by_sql(&component, SEEDED);
    let mut postgres = open(&database, &component);
    let (_directory, mut reference) = sqlite();
    for version in 1..=SEEDED {
        let identity = json!(SEED);
        reference
            .commit_all(&[Write::Commit(Change {
                entity: ALPHA.to_owned(),
                identity: identity.clone(),
                expected: (version > 1).then(|| u64::try_from(version - 1).expect("small")),
                row: row("open", version, &identity),
                events: Vec::new(),
                scanned: Vec::new(),
            })])
            .expect("SQLite takes the seeded writes");
    }
    let pool = identities();
    let mut rng = Rng(0x5eed_0019_ad73_0003);
    let mut model = BTreeMap::<(String, String), Standing>::new();
    let mut versions = BTreeMap::<String, u64>::new();
    let mut diverged = Vec::new();
    let mut landed = 0;
    let seeded = scans(&mut reference);
    for (index, scan) in seeded.iter().enumerate() {
        let scan = scan.as_ref().expect("SQLite scans");
        versions.insert([ALPHA, BETA][index].to_owned(), scan.version);
    }
    let answered = scans(&mut postgres);
    if answered != seeded {
        diverged.push(format!(
            "seeded: PostgreSQL {answered:?}\nSQLite {seeded:?}"
        ));
    }
    for step in 0..DRAWN_GROUPS {
        if !diverged.is_empty() {
            break;
        }
        let (writes, after) = group(&mut rng, step, &pool, &model, &versions);
        let (on_sqlite, on_postgres) = std::thread::scope(|scope| {
            let on_sqlite = scope.spawn(|| reference.commit_all(&writes));
            let on_postgres = postgres.commit_all(&writes);
            (on_sqlite.join().expect("the SQLite commit"), on_postgres)
        });
        if on_sqlite.is_ok() != on_postgres.is_ok() {
            diverged.push(format!(
                "step {step}: SQLite {on_sqlite:?}, PostgreSQL {on_postgres:?}, writes {writes:?}"
            ));
            break;
        }
        if on_sqlite.is_ok() {
            landed += 1;
            model.extend(after);
        }
        let expected = scans(&mut reference);
        for (index, scan) in expected.iter().enumerate() {
            let scan = scan.as_ref().expect("SQLite scans");
            versions.insert([ALPHA, BETA][index].to_owned(), scan.version);
        }
        let alpha = versions.get(ALPHA).copied().unwrap_or(0);
        let near_a_page_edge = (alpha % PAGE).min(PAGE - alpha % PAGE) <= PAGE_EDGE;
        if step % 20 == 19 || near_a_page_edge || step == DRAWN_GROUPS - 1 {
            let answered = scans(&mut postgres);
            if answered != expected {
                diverged.push(format!(
                    "step {step}: PostgreSQL {answered:?}\nSQLite {expected:?}"
                ));
                break;
            }
        }
        if step % 100 == 99 {
            let reopened = scans(&mut open(&database, &component));
            if reopened != expected {
                diverged.push(format!("step {step}, reopened: {reopened:?}"));
                break;
            }
        }
    }
    eprintln!(
        "{landed} of {DRAWN_GROUPS} groups landed; ALPHA at version {:?}",
        versions.get(ALPHA)
    );
    assert!(diverged.is_empty(), "{}", diverged.join("\n"));
    assert!(landed > 150, "only {landed} groups landed");
    assert!(versions[ALPHA] > PAGE, "ALPHA's stream stays in one page");
}

/// Each identity of [`identities`] written once, in a store of the schema [`database`] creates:
/// both stores scan them alike. The short case of this module that
/// `adversary_w31_u1::adv_w31_the_once_modules_pass_one_process_per_case_on_postgres` starts as
/// many processes side by side on a fresh database.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn adv3_each_escaped_identity_scans_as_on_sqlite() {
    let database = database();
    let mut postgres = open(&database, &fresh("escaped"));
    let (_directory, mut reference) = sqlite();
    let writes: Vec<Write> = identities()
        .iter()
        .map(|identity| {
            Write::Commit(Change {
                entity: ALPHA.to_owned(),
                identity: identity.clone(),
                expected: None,
                row: row("open", 0, identity),
                events: Vec::new(),
                scanned: Vec::new(),
            })
        })
        .collect();
    reference.commit_all(&writes).expect("SQLite lands them");
    postgres.commit_all(&writes).expect("PostgreSQL lands them");
    let expected = scans(&mut reference);
    assert_eq!(
        expected[0].as_ref().map(|scan| scan.rows.len()),
        Ok(identities().len())
    );
    assert_eq!(scans(&mut postgres), expected);
}

/// A scan while another process commits a fixed script of groups (creations, updates,
/// removals, re-creations, instances of both entities in one group, one instance twice in a
/// group): every scan of `ALPHA` answers exactly what SQLite answered, after the same script, at
/// the version the scan names. The script is the first 200 groups of its seed: 400 took 2 s alone
/// and 7 to 13 s in the lane, the scans running back to back for as long as the writer
/// (`story:postgres-lane-margin-ci`).
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn adv3_a_scan_beside_removals_and_recreations_holds_the_state_at_its_version() {
    let pool: Vec<Value> = identities().into_iter().take(9).collect();
    let mut rng = Rng(0x0dd5_eed0_0019_0331);
    let (_directory, mut reference) = sqlite();
    let mut model = BTreeMap::<(String, String), Standing>::new();
    let mut versions = BTreeMap::<String, u64>::new();
    let mut script = Vec::new();
    let mut at = BTreeMap::<u64, Scan>::new();
    at.insert(0, reference.scan(ALPHA).expect("scans"));
    for step in 0..200 {
        let (writes, after) = group(&mut rng, step, &pool, &model, &versions);
        if reference.commit_all(&writes).is_err() {
            continue;
        }
        model.extend(after);
        for entity in [ALPHA, BETA] {
            let scan = reference.scan(entity).expect("scans");
            versions.insert(entity.to_owned(), scan.version);
            if entity == ALPHA {
                at.insert(scan.version, scan);
            }
        }
        script.push(writes);
    }
    let database = database();
    let component = fresh("beside");
    let mut writer = open(&database, &component);
    let mut scanner = open(&database, &component);
    let stop = Arc::new(AtomicBool::new(false));
    let (written, observed) = std::thread::scope(|scope| {
        let stopping = Arc::clone(&stop);
        let script = &script;
        let writing = scope.spawn(move || {
            let mut failed = Vec::new();
            for (index, writes) in script.iter().enumerate() {
                if let Err(error) = writer.commit_all(writes) {
                    failed.push(format!("group {index}: {error}"));
                }
            }
            stopping.store(true, Ordering::SeqCst);
            failed
        });
        let scanning = scope.spawn(move || {
            let mut observed = Vec::new();
            loop {
                let done = stop.load(Ordering::SeqCst);
                observed.push(scanner.scan(ALPHA).map_err(|error| error.to_string()));
                if done {
                    break;
                }
            }
            observed
        });
        (
            writing.join().expect("the writer"),
            scanning.join().expect("the scanner"),
        )
    });
    assert_eq!(written, Vec::<String>::new());
    let mut wrong = Vec::new();
    let mut versions_seen = std::collections::BTreeSet::new();
    for outcome in &observed {
        match outcome {
            Err(error) => wrong.push(format!("a scan failed: {error}")),
            Ok(scan) => {
                versions_seen.insert(scan.version);
                match at.get(&scan.version) {
                    Some(expected) if expected == scan => {}
                    Some(expected) => wrong.push(format!(
                        "at version {}: {:?}\nSQLite: {:?}",
                        scan.version, scan.rows, expected.rows
                    )),
                    None => wrong.push(format!("version {} SQLite never had", scan.version)),
                }
            }
        }
    }
    eprintln!(
        "{} groups, {} scans at {} distinct versions",
        script.len(),
        observed.len(),
        versions_seen.len()
    );
    assert!(
        wrong.is_empty(),
        "{}",
        wrong[..wrong.len().min(3)].join("\n")
    );
    assert!(versions_seen.len() > 20, "too few scans landed mid-run");
}

/// One write of 4,000 instances whose identities are 200 characters with quotes and
/// backslashes (a `spindle.written` event of about a megabyte), and one group writing one
/// instance 40 times with events: both stores scan them alike, every instance at its version.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn adv3_one_write_of_many_instances_and_one_instance_written_many_times() {
    let database = database();
    let component = fresh("wide");
    let mut postgres = open(&database, &component);
    let (_directory, mut reference) = sqlite();
    let identities: Vec<Value> = (0..4_000)
        .map(|index| json!(format!("{index:05}\"\\{}", "q\\\"".repeat(40))))
        .collect();
    let wide: Vec<Write> = identities
        .iter()
        .map(|identity| {
            Write::Commit(Change {
                entity: ALPHA.to_owned(),
                identity: identity.clone(),
                expected: None,
                row: row("open", 0, identity),
                events: Vec::new(),
                scanned: Vec::new(),
            })
        })
        .collect();
    for store in [&mut postgres as &mut dyn Store, &mut reference] {
        store.commit_all(&wide).expect("one wide write lands");
    }
    let mut version = 0;
    let mut again = Vec::new();
    for index in 0..40_u64 {
        let identity = json!("again");
        again.push(Write::Commit(Change {
            entity: ALPHA.to_owned(),
            identity: identity.clone(),
            expected: (index > 0).then_some(version),
            row: row("open", index as usize, &identity),
            events: events(index % 3),
            scanned: Vec::new(),
        }));
        version += index % 3 + 1;
    }
    for store in [&mut postgres as &mut dyn Store, &mut reference] {
        store
            .commit_all(&again)
            .expect("one instance written 40 times lands");
    }
    let on_postgres = postgres.scan(ALPHA).expect("PostgreSQL scans");
    let on_sqlite = reference.scan(ALPHA).expect("SQLite scans");
    assert_eq!(on_postgres.version, 2);
    assert_eq!(on_postgres.rows.len(), 4_001);
    let last = on_postgres
        .rows
        .iter()
        .find(|(identity, _)| identity == &json!("again"))
        .expect("again rests");
    assert_eq!(last.1.version, version);
    assert_eq!(last.1.row.fields["step"], json!(39));
    assert!(on_postgres == on_sqlite, "the stores scan the same");
}

/// A relay on 127.0.0.1 in front of the test database that counts the statements its clients
/// send: each simple query (`Q`) and each execution of a prepared statement (`E`) of the
/// PostgreSQL frontend protocol. An isolated store connects without TLS
/// (`SslMode::Disable`), so its messages pass the relay in the clear.
struct Counted {
    address: SocketAddr,
    statements: Arc<AtomicU64>,
}

impl Counted {
    /// A relay to the server [`url`] names, its host given as an IP address and a port.
    fn start() -> Self {
        let url = url();
        let host = url
            .rsplit_once('@')
            .map_or(url.as_str(), |(_, host)| host)
            .split(['/', '?'])
            .next()
            .unwrap_or_default();
        let upstream: SocketAddr = host
            .parse()
            .unwrap_or_else(|error| panic!("the test database's host {host}: {error}"));
        let listener = TcpListener::bind("127.0.0.1:0").expect("the relay binds");
        let address = listener.local_addr().expect("the relay's address");
        let statements = Arc::new(AtomicU64::new(0));
        let counted = Arc::clone(&statements);
        std::thread::spawn(move || {
            for client in listener.incoming() {
                let Ok(client) = client else { return };
                let Ok(server) = TcpStream::connect(upstream) else {
                    return;
                };
                let _ = client.set_nodelay(true);
                let _ = server.set_nodelay(true);
                let (Ok(mut answers), Ok(mut to_client)) = (server.try_clone(), client.try_clone())
                else {
                    return;
                };
                std::thread::spawn(move || std::io::copy(&mut answers, &mut to_client));
                let counted = Arc::clone(&counted);
                std::thread::spawn(move || relay_counting(client, server, &counted));
            }
        });
        Self {
            address,
            statements,
        }
    }

    /// The test database, reached through the relay.
    fn database(&self) -> Database {
        let mut database = database();
        let (user, rest) = database.url.rsplit_once('@').expect("a user in the URL");
        let path = rest.find(['/', '?']).map_or("", |at| &rest[at..]);
        database.url = format!("{user}@{}{path}", self.address);
        database
    }

    fn statements(&self) -> u64 {
        self.statements.load(Ordering::SeqCst)
    }
}

/// Copies `client`'s messages to `server`, each in one write: the untyped startup messages (a
/// request for TLS or GSS encryption, which the server answers with one byte, comes before the
/// startup message), then each typed message, counting those that run a statement.
fn relay_counting(client: TcpStream, mut server: TcpStream, counted: &AtomicU64) {
    /// The codes of the untyped requests a startup message follows: TLS and GSS encryption.
    const ENCRYPTION_REQUESTS: [u32; 2] = [80_877_103, 80_877_104];
    let mut client = std::io::BufReader::new(client);
    let mut untyped = true;
    loop {
        let head = if untyped { 4 } else { 5 };
        let mut message = vec![0_u8; head];
        if client.read_exact(&mut message).is_err() {
            break;
        }
        let length: [u8; 4] = message[head - 4..].try_into().expect("four bytes");
        let size = usize::try_from(u32::from_be_bytes(length)).unwrap_or(0);
        message.resize(head - 4 + size.max(4), 0);
        if client.read_exact(&mut message[head..]).is_err() {
            break;
        }
        if untyped {
            let code = message
                .get(4..8)
                .and_then(|code| <[u8; 4]>::try_from(code).ok())
                .map(u32::from_be_bytes);
            untyped = code.is_some_and(|code| ENCRYPTION_REQUESTS.contains(&code));
        } else if matches!(message[0], b'Q' | b'E') {
            counted.fetch_add(1, Ordering::SeqCst);
        }
        if server.write_all(&message).is_err() {
            break;
        }
    }
    let _ = server.shutdown(std::net::Shutdown::Both);
}

/// The writes in [`adv3_one_group_of_many_writes_lands_as_on_sqlite`]'s group: five of the
/// 1,000-row statements eventlog appends a group in.
const GROUP: usize = 5_000;

/// A command whose set outcome writes every instance of an entity commits them as one group
/// (`execute/set.rs`, no bound on its members). One group of [`GROUP`] writes lands on SQLite; it
/// lands on PostgreSQL too, rather than outlast the 10 s eventlog allows one store transaction,
/// in statements counted through a relay: the one version read of each new instance a
/// PostgreSQL store takes before the group (`LogStore::standing` in `src/sqlite.rs`), and at
/// most one more for every [`STATEMENTS_PER`] writes. A second statement per write is over the
/// count.
///
/// The case wrote 20,000 and was judged by landing at all: 7 s alone, 12 s in the lane and 28 s
/// on CI's runner, where the 60 s a test may run nears. A count judges the statements a group
/// takes at any size and on any machine; 5,000 writes take 1.9 s alone
/// (`story:postgres-lane-margin-ci`).
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn adv3_one_group_of_many_writes_lands_as_on_sqlite() {
    const COUNT: usize = GROUP;
    let relay = Counted::start();
    let mut postgres = open(&relay.database(), &fresh("group"));
    let (_directory, mut reference) = sqlite();
    let writes: Vec<Write> = (0..COUNT)
        .map(|index| {
            let identity = json!(format!("m{index}"));
            Write::Commit(Change {
                entity: ALPHA.to_owned(),
                identity: identity.clone(),
                expected: None,
                row: row("open", 0, &identity),
                events: Vec::new(),
                scanned: Vec::new(),
            })
        })
        .collect();
    let timed_commit = |store: &mut dyn Store| {
        let started = Instant::now();
        let outcome = store.commit_all(&writes).map_err(|error| error.to_string());
        (outcome, started.elapsed())
    };
    let before = relay.statements();
    let ((on_sqlite, local), (on_postgres, remote)) = std::thread::scope(|scope| {
        let on_sqlite = scope.spawn(|| timed_commit(&mut reference));
        let on_postgres = timed_commit(&mut postgres);
        (on_sqlite.join().expect("the SQLite commit"), on_postgres)
    });
    let statements = relay.statements() - before;
    eprintln!(
        "{COUNT} writes: SQLite {local:?} {on_sqlite:?}, PostgreSQL {remote:?} {on_postgres:?} \
         in {statements} statements"
    );
    assert_eq!(on_sqlite, Ok(()));
    assert_eq!(on_postgres, Ok(()), "{COUNT} writes after {remote:?}");
    assert!(
        statements <= (COUNT + COUNT / STATEMENTS_PER) as u64,
        "the group of {COUNT} writes took {statements} statements, over one version read for \
         each and one more for every {STATEMENTS_PER} writes"
    );
}

/// The writes of one group each statement of its commit beyond the version reads stands for, at
/// least: eventlog appends a group in statements of up to 1,000 rows. 5,000 writes took 31
/// statements beyond their 5,000 reads.
const STATEMENTS_PER: usize = 20;

/// Appends `count` creations of `entity` in `component`'s log as one write each would, each
/// write's schema-2 `spindle.written` naming its instance: a log of `2 x count` events.
fn created_by_sql(component: &str, entity: &str, count: usize) {
    let table = table(component);
    let columns = "tenant_id, stream_type, stream_id, version, event_id, event_name, \
                   event_schema_version, occurred_at, recorded_at, subject, actor, request_id, \
                   trace_id, data";
    sql(&format!(
        "INSERT INTO {table} ({columns}) SELECT 'local', '{entity}', '\"i' || g || '\"', 1, \
         gen_random_uuid(), 'spindle.row', 1, now(), now(), 'a', 'a', 'a', 'a', \
         jsonb_build_object('state', 'open', 'fields', jsonb_build_object('id', 'i' || g)) \
         FROM generate_series(1, {count}) g ORDER BY g; \
         INSERT INTO {table} ({columns}) SELECT 'local', 'spindle:entity', '{entity}', g, \
         gen_random_uuid(), 'spindle.written', 2, now(), now(), 'a', 'a', 'a', 'a', \
         jsonb_build_object('rows', jsonb_build_object('\"i' || g || '\"', 1), 'removed', \
         '{{}}'::jsonb) FROM generate_series(1, {count}) g ORDER BY g; ANALYZE {table}"
    ));
}

/// The events one transaction of [`noise`] appends: eventlog's feed hides a commit until every
/// older write transaction on the server has ended, so one statement of all 400,000 rows a case
/// appended held back every egress test of the lane while it ran (`story:postgres-lane-margin`).
const NOISE_CHUNK: usize = 10_000;

/// Appends events `from + 1 ..= to` of another entity to `component`'s log, [`NOISE_CHUNK`] to a
/// transaction, each instance named by its number padded to nine digits: the names ascend as
/// they are appended, so each lands at the end of the table's index.
fn noise(component: &str, from: usize, to: usize) {
    let table = table(component);
    let mut statements = String::new();
    for first in (from + 1..=to).step_by(NOISE_CHUNK) {
        let last = (first + NOISE_CHUNK - 1).min(to);
        statements.push_str(&format!(
            "BEGIN; INSERT INTO {table} (tenant_id, stream_type, stream_id, version, event_id, \
             event_name, event_schema_version, occurred_at, recorded_at, subject, actor, \
             request_id, trace_id, data) SELECT 'local', 'adv3.noise.Noise', \
             lpad(g::text, 9, '0'), 1, \
             gen_random_uuid(), 'spindle.row', 1, now(), now(), 'a', 'a', 'a', 'a', \
             '{{\"state\":\"open\",\"fields\":{{\"id\":\"noise\"}}}}'::jsonb \
             FROM generate_series({first}, {last}) g; COMMIT; "
        ));
    }
    statements.push_str(&format!("ANALYZE {table}"));
    sql(&statements);
}

/// The mark `state move` is to write before it copies writes that name no instances.
fn mark(component: &str) {
    sql(&format!(
        "INSERT INTO {} (tenant_id, stream_type, stream_id, version, event_id, event_name, \
         event_schema_version, occurred_at, recorded_at, subject, actor, request_id, trace_id, \
         data) VALUES ('local', 'spindle:log', 'unnamed-writes', 1, gen_random_uuid(), \
         'spindle.unnamed', 1, now(), now(), 'a', 'a', 'mark', 'mark', '{{}}')",
        table(component)
    ));
}

/// A `run --state` file as 0.10.0's SQLite store wrote it: each write a `spindle.row` event on
/// its instance's stream and a `spindle.written` event of schema 1, naming no instances, on its
/// entity's stream.
struct Release0100 {
    log: SqliteEventStore,
    tenant: TenantId,
    runtime: tokio::runtime::Runtime,
}

impl Release0100 {
    /// The file at `path`, created as the store creates it.
    fn create(path: &Path) -> Self {
        drop(SqliteStore::open(path).expect("the file is created"));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        let log = runtime
            .block_on(SqliteEventStore::open(
                path.to_str().expect("a UTF-8 path"),
                "spindle",
            ))
            .expect("the file opens");
        Self {
            log,
            tenant: TenantId::new("local").expect("a tenant"),
            runtime,
        }
    }

    /// One write creating `identity` of `entity` with `row`, as 0.10.0 appended it.
    fn create_row(&self, entity: &str, identity: &Value, row: &Row) {
        let appends = vec![
            StreamAppend {
                stream: StreamId::new(self.tenant.clone(), "spindle:entity", entity)
                    .expect("a stream"),
                expected: Expected::Any,
                events: vec![NewEvent::new("spindle.written", 1, json!({})).expect("an event")],
            },
            StreamAppend {
                stream: StreamId::new(self.tenant.clone(), entity, identity.to_string())
                    .expect("a stream"),
                expected: Expected::NoStream,
                events: vec![
                    NewEvent::new(
                        "spindle.row",
                        1,
                        serde_json::to_value(row).expect("a row is JSON"),
                    )
                    .expect("an event"),
                ],
            },
        ];
        let entries: Vec<&Vec<NewEvent>> = appends.iter().map(|append| &append.events).collect();
        let group = AppendGroup {
            tenant: self.tenant.clone(),
            meta: CommandMeta {
                idempotency_key: new_event_id(),
                request_hash: request_hash(&entries).expect("a hash"),
                subject: "release-0.10.0".to_owned(),
                actor: "spindle-kernel".to_owned(),
                request_id: new_event_id(),
                trace_id: new_event_id(),
                causation_id: None,
                causation_depth: 0,
                occurred_at: time::OffsetDateTime::now_utc(),
                claim: None,
            },
            appends,
        };
        self.runtime
            .block_on(self.log.append_group(&group))
            .expect("the write is appended");
    }
}

/// Moves the file at `path` into `component`'s tables in `database` as `b10x-spindle state move`
/// does: the file checked, the schema's lock taken, the tables found empty, the file copied, the
/// tables closed and the lock released.
fn moved(path: &Path, database: &Database, component: &str, entity: &str) {
    let source = StateSource::open(path).expect("the file opens");
    let checked = source.check().expect("the file can move");
    let lock = StateLock::take(database).expect("the schema's lock is taken");
    let target = StateTarget::open(database, component, 1).expect("the tables open");
    assert!(
        target
            .is_empty(&[entity.to_owned()], &source)
            .expect("the tables are read"),
        "the tables of {component} are empty"
    );
    let copied = target.copy(&source).expect("the file is copied");
    assert_eq!(copied, checked);
    target.close().expect("the tables close");
    lock.release().expect("the lock is released");
}

/// What one scan of `ALPHA` through a store opened on `database` answers, and the rows it read
/// from `component`'s event table once the store's sessions, which carry the application name
/// `tag`, have ended.
fn scanned_with_reads(database: &Database, component: &str, tag: &str) -> (Scan, u64) {
    let before = postgres_reads::events_read(&url(), SCHEMA, component, tag);
    let scan = open(database, component).scan(ALPHA).expect("scans");
    (
        scan,
        postgres_reads::events_read(&url(), SCHEMA, component, tag) - before,
    )
}

/// What a scan of 1,000 and 10,000 live instances costs, one write per instance: on PostgreSQL
/// by the entity's stream (this build), and on the same log read whole (the scan before fix pass
/// 2, reached through the mark). The entity's stream should cost no more than reading the whole
/// log when the log is nothing but that entity: then it reads every event the whole-log read
/// does. The cost is the rows PostgreSQL's statistics count as read from the event table, by a
/// sequential scan or from an index; a scan by the stream reads about half the whole log's (the
/// stream's events, then each instance's last event). The index scans are not compared: a lookup
/// of an array of keys counts one scan per key, so they count rows, not statements.
///
/// The case timed each read three times and compared the shortest, 2 times the whole log's at
/// most, alone after the rest of the lane: on 4 CPUs of 2 cores a read by the stream measured
/// 2.1 to 2.5 times the other and failed 3 of 9 lanes. The table is analyzed after the writes,
/// so both reads take the plan they would in service (`story:postgres-lane-margin`).
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn adv3_a_scan_of_many_instances_costs_no_more_than_reading_the_log() {
    let mut costlier = Vec::new();
    for count in [1_000, 10_000] {
        let component = fresh("many");
        let mut database = database();
        database.url = postgres_reads::tagged(&url(), &component);
        drop(open(&database, &component));
        created_by_sql(&component, ALPHA, count);
        let (by_stream, named) = scanned_with_reads(&database, &component, &component);
        assert_eq!(by_stream.rows.len(), count);
        assert_eq!(by_stream.version, count as u64);
        mark(&component);
        let (by_log, whole) = scanned_with_reads(&database, &component, &component);
        assert!(by_log == by_stream, "both reads answer the same");
        eprintln!("{count} instances: by stream {named} rows, whole log {whole} rows");
        if named > whole {
            costlier.push(format!(
                "{count}: by stream {named} rows, whole log {whole} rows"
            ));
        }
    }
    assert!(
        costlier.is_empty(),
        "the scan by the entity's stream read more rows than reading the whole log: {costlier:#?}"
    );
}

/// The events of other streams in the log
/// [`adv3_an_entity_moved_from_0_10_0_scans_without_reading_the_whole_log`] scans.
const MOVED_NOISE: usize = 20_000;

/// A log moved from a state directory 0.10.0 wrote, whose entity's stream holds a schema-1
/// `spindle.written` naming no instances. Were it copied as it is, every later scan of that
/// entity would read the whole log under eventlog's publication lock, as before fix pass 2:
/// once the log has grown to 200,000 events, a scan takes seconds, and another process's
/// commits on the same tables during it wait on that lock. The file is moved by `state move`
/// ([`moved`]), which copies each such event naming the instances its write left.
///
/// The case counts the rows the scan reads from the event table, once the sessions of its store
/// have ended: fewer than 1,000, where reading the whole log reads every one of the
/// [`MOVED_NOISE`] other events too. It timed the scan over 200,000 events against 1 s instead,
/// which took a whole-log scan past it (5.4 s at 400,000 events, about 13.5 µs an event, with
/// another process's commit failing at its 2 s lock wait), and the noise made the case 4 s of
/// CPU of the lane on 4 CPUs (`story:postgres-lane-margin`).
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn adv3_an_entity_moved_from_0_10_0_scans_without_reading_the_whole_log() {
    let component = fresh("moved");
    let mut database = database();
    database.url = postgres_reads::tagged(&url(), &component);
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let path = directory.path().join(format!("{component}.sqlite"));
    let identity = json!("from-0.10.0");
    Release0100::create(&path).create_row(ALPHA, &identity, &row("open", 0, &identity));
    moved(&path, &database, &component, ALPHA);
    let mut store = open(&database, &component);
    for index in 0..50 {
        let identity = json!(format!("since-{index}"));
        store
            .commit(&Change {
                entity: ALPHA.to_owned(),
                identity: identity.clone(),
                expected: None,
                row: row("open", index, &identity),
                events: Vec::new(),
                scanned: Vec::new(),
            })
            .expect("written since the move");
    }
    drop(store);
    noise(&component, 0, MOVED_NOISE);
    let before = postgres_reads::events_read(&url(), SCHEMA, &component, &component);
    let scanned = open(&database, &component)
        .scan(ALPHA)
        .map(|scan| scan.rows.len())
        .map_err(|error| error.to_string());
    let read = postgres_reads::events_read(&url(), SCHEMA, &component, &component) - before;
    let mut scanner = open(&database, &component);
    let mut other = open(&database, &component);
    let stop = Arc::new(AtomicBool::new(false));
    let failed = std::thread::scope(|scope| {
        let stopping = Arc::clone(&stop);
        scope.spawn(move || {
            while !stopping.load(Ordering::SeqCst) {
                let _ = scanner.scan(ALPHA);
            }
        });
        std::thread::sleep(Duration::from_millis(500));
        let mut failed = Vec::new();
        for index in 0..12 {
            let identity = json!(format!("other-{index}"));
            let started = Instant::now();
            if let Err(error) = other.commit(&Change {
                entity: BETA.to_owned(),
                identity: identity.clone(),
                expected: None,
                row: row("open", index, &identity),
                events: Vec::new(),
                scanned: Vec::new(),
            }) {
                failed.push(format!("{index} after {:?}: {error}", started.elapsed()));
            }
        }
        stop.store(true, Ordering::SeqCst);
        failed
    });
    eprintln!(
        "scan of the moved entity over {} events: {scanned:?}, {read} rows read",
        MOVED_NOISE + 51
    );
    assert!(
        scanned == Ok(51) && failed.is_empty() && read < 1_000,
        "scan {scanned:?} reading {read} rows of the event table; commits of another process \
         failed: {failed:#?}"
    );
}

/// Resets this process's peak resident set (Linux `clear_refs` 5).
fn reset_peak() {
    std::fs::write("/proc/self/clear_refs", "5").expect("the peak resets");
}

/// This process's peak resident set since the last reset, in MiB.
fn peak_mib() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status
                .lines()
                .find(|line| line.starts_with("VmHWM:"))
                .and_then(|line| line.split_whitespace().nth(1))
                .and_then(|kib| kib.parse::<u64>().ok())
        })
        .map_or(0, |kib| kib / 1024)
}

/// What a scan holds, small enough to compare: each identity, version, state, the text's length
/// and its first characters.
fn digest(scan: &Scan) -> Vec<(Value, u64, String, usize, String)> {
    scan.rows
        .iter()
        .map(|(identity, stored)| {
            let text = stored.row.fields["text"].as_str().unwrap_or_default();
            (
                identity.clone(),
                stored.version,
                stored.row.state.clone(),
                text.len(),
                text.chars().take(24).collect(),
            )
        })
        .collect()
}

/// A downstream deployment holds about 1,300 live instances of one entity whose rows carry
/// texts of up to 1 MiB, written by 0.8.0 and 0.10.0 on SQLite and to be moved into PostgreSQL.
/// 1,300 instances, each row a 1 MiB text: a scan on PostgreSQL by the entity's stream, on
/// SQLite (the file as 0.10.0 wrote it, schema-1 `spindle.written`), and on PostgreSQL once
/// `state move` moved that file (in a schema of its own, whose lock no other case waits on),
/// each timed with this process's peak memory during the scan. All three answer the same rows.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL with about 4 GB free"]
fn adv3_a_scan_of_1300_rows_of_a_mebibyte_each() {
    const COUNT: usize = 1_300;
    const TEXT: usize = 1 << 20;
    let database = database();
    let component = fresh("mebibyte");
    let mut postgres = open(&database, &component);
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let path = directory.path().join("mebibyte.sqlite");
    let earlier = Release0100::create(&path);
    let compressible = std::env::var_os("ADV3_COMPRESSIBLE").is_some();
    let mut letters = Rng(0x1e77_e125_0019_0003);
    let started = Instant::now();
    for index in 0..COUNT {
        let identity = json!(format!("doc-{index:04}"));
        // Words of random letters, which PostgreSQL's TOAST compression cannot shrink as it
        // shrinks a repeated phrase (ADV3_COMPRESSIBLE=1 writes that instead).
        let mut text = format!("{index:04}:");
        while text.len() < TEXT {
            if compressible {
                text.push_str("lorem ipsum dolor sit amet, ");
            } else {
                for _ in 0..=letters.below(9) {
                    text.push(char::from(b'a' + letters.below(26) as u8));
                }
                text.push(' ');
            }
        }
        text.truncate(TEXT);
        let change = Change {
            entity: ALPHA.to_owned(),
            identity: identity.clone(),
            expected: None,
            row: Row {
                state: "open".to_owned(),
                fields: BTreeMap::from([
                    ("id".to_owned(), identity.clone()),
                    ("text".to_owned(), json!(text)),
                ]),
            },
            events: Vec::new(),
            scanned: Vec::new(),
        };
        postgres.commit(&change).expect("PostgreSQL takes the row");
        earlier.create_row(ALPHA, &identity, &change.row);
    }
    drop(earlier);
    let mut reference = SqliteStore::open(&path).expect("the file 0.10.0 wrote opens");
    eprintln!("written in {:?}", started.elapsed());
    let mut elsewhere = database.clone();
    elsewhere.schema = format!("{SCHEMA}_{}", fresh("moved").replace('-', "_"));
    sql(&format!("CREATE SCHEMA {}", elsewhere.schema));
    let mover = fresh("mebibyte");
    let started = Instant::now();
    moved(&path, &elsewhere, &mover, ALPHA);
    eprintln!("moved in {:?}", started.elapsed());
    let mut moved_store = open(&elsewhere, &mover);
    let mut measured = Vec::new();
    let mut digests = Vec::new();
    let mut failed = Vec::new();
    let mut measure = |what: &str, store: &mut dyn Store| {
        reset_peak();
        let before = peak_mib();
        let started = Instant::now();
        let outcome = store.scan(ALPHA);
        let elapsed = started.elapsed();
        let peak = peak_mib();
        match outcome {
            Ok(scan) => {
                measured.push(format!(
                    "{what}: {elapsed:?}, peak {peak} MiB (from {before} MiB), {} rows",
                    scan.rows.len()
                ));
                digests.push((what.to_owned(), digest(&scan)));
            }
            Err(error) => {
                measured.push(format!("{what}: failed after {elapsed:?}, peak {peak} MiB"));
                failed.push(format!("{what}: {error}"));
            }
        }
    };
    measure("PostgreSQL by the entity's stream", &mut postgres);
    measure("SQLite", &mut reference);
    measure("PostgreSQL moved from 0.10.0", &mut moved_store);
    eprintln!("{}", measured.join("\n"));
    assert!(failed.is_empty(), "{failed:#?}");
    let (_, expected) = &digests[1];
    assert_eq!(expected.len(), COUNT);
    for (what, digest) in &digests {
        assert!(digest == expected, "{what} answers other rows than SQLite");
    }
}

/// Every `@` placement, IPv6 and Unix-socket hosts, `?host=` and percent-encoded forms: no
/// refusal, with or without `database_ca`, prints a part of the password.
#[test]
fn adv3_no_refusal_prints_a_part_of_the_password() {
    let mut cas = vec![None, Some(std::path::PathBuf::from("absent-ca.pem"))];
    if let Some(ca) = std::env::var_os("SPINDLE_TEST_DATABASE_CA") {
        cas.push(Some(ca.into()));
    }
    let mut printed = Vec::new();
    for url in [
        "postgres://adv:pa/Zq7SECRET@db.example.invalid:5432/x",
        "postgres://adv:pa/Zq7SE@CRET@db.example.invalid:5432/x",
        "postgres://adv:pa?Zq7SE@CRET@db.example.invalid:5432/x",
        "postgres://adv:pa#Zq7SE@CRET@db.example.invalid:5432/x",
        "postgres://adv:pa/Zq7SE@CRET@127.0.0.1:1/x",
        "postgres://adv:pa?Zq7SE@CRET@127.0.0.1:1/x",
        "postgres://adv:Zq7SE@CRET@[::1]:1/x",
        "postgres://adv:pw@[Zq7SE@CRET::1]:1/x",
        "postgres://adv:Zq7SE@CRET@/x?host=/run/postgresql",
        "postgres://adv:pw@/x?host=Zq7SE@CRET.invalid",
        "postgres://adv:pw@/x?host=/run/Zq7SE@CRET",
        "postgres://adv:pw@%2Frun%2FZq7SE%40CRET/x",
        "postgres://adv:pw@db%40Zq7SECRET.invalid/x",
        "postgres://adv:Zq7SE%40CRET@db.example.invalid/x",
        "postgres://adv:Zq7SE%40CRET@127.0.0.1:1/x",
        "postgres://adv:pw@db.example.invalid,Zq7SE@CRET.invalid/x",
        "postgresql://adv:Zq7SE@CRET@127.0.0.1:1/x?sslmode=disable",
        "postgres://127.0.0.1:1/x?user=adv&password=Zq7SE@CRET",
        "postgres:///x?host=127.0.0.1&port=1&user=adv&password=Zq7SE@CRET",
        "postgres://db.example.invalid/x?user=adv&password=Zq7SE@CRET",
        "postgres://adv@127.0.0.1:1/x?password=Zq7SE@CRET",
        "host=db.example.invalid user=adv password=Zq7SE@CRET",
        "host=Zq7SE@CRET.invalid user=adv password=pw",
        "host=127.0.0.1 port=1 user=adv password=Zq7SECRET",
    ] {
        for ca in cas.clone() {
            let mut database = Database::new(url);
            database.ca = ca.clone();
            database.connections = Some(100);
            let mut messages = Vec::new();
            if let Err(error) = PostgresStore::open(&database, "secret", 1) {
                messages.push(error.to_string());
            }
            if let Err(error) = PostgresStore::migrate(&database, "secret") {
                messages.push(error.to_string());
            }
            for message in messages {
                if message.contains("Zq7") || message.contains("CRET") {
                    printed.push(format!("{url} (ca {}): {message}", ca.is_some()));
                }
            }
        }
    }
    assert!(
        printed.is_empty(),
        "a part of the password is printed: {printed:#?}"
    );
}
