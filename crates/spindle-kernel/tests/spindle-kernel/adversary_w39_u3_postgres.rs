//! Adversary, wave 39 unit 3 (`story:feed-wait-under-load`): a PostgreSQL feed read that waited
//! its bound asks the server, on a connection beyond the store's pool, whether an older write
//! transaction still holds the feed back.
//!
//! Ignored without `SPINDLE_TEST_DATABASE_URL` (a loopback PostgreSQL whose role may create
//! schemas, tables and roles) and, for the hosted case, `SPINDLE_TEST_DATABASE_CA`;
//! `task check:postgres` runs them.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::json;
use spindle_kernel::{Change, Database, PostgresStore, Row, Store};

fn url() -> String {
    std::env::var("SPINDLE_TEST_DATABASE_URL")
        .expect("SPINDLE_TEST_DATABASE_URL names a loopback PostgreSQL (task check:postgres)")
}

fn ca() -> std::path::PathBuf {
    std::env::var("SPINDLE_TEST_DATABASE_CA")
        .expect("SPINDLE_TEST_DATABASE_CA names the PEM CA of the test server")
        .into()
}

/// The advisory lock the other cases hold while they run `GRANT … ON DATABASE` or `DROP OWNED`.
const DATABASE_GRANT_LOCK: i64 = 5_312_021_917;

fn sql(url: &str, statement: &str) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    runtime.block_on(async {
        let (client, connection) = tokio_postgres::connect(url, tokio_postgres::NoTls)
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

fn stamp() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("after 1970")
        .as_nanos()
}

/// The match created with one event, `apart.match.Opened`.
fn opened() -> Change {
    Change {
        entity: "apart.match.Match".to_owned(),
        identity: json!("one"),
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

fn names(committed: Vec<spindle_kernel::Committed>) -> Vec<String> {
    committed
        .into_iter()
        .map(|committed| committed.event.name)
        .collect()
}

/// A write transaction on the owner's connection, open once it took a transaction id, held for
/// `held`; answers once it is open.
fn older_transaction(held: Duration) -> std::thread::JoinHandle<()> {
    let url = url();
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

/// A hosted store whose serving role has the connection limit the hosted open requires (from 1
/// to components x `database_pool`; here 1 x 1): its pool holds every connection the role may
/// open, so the read's question to the server, one connection beyond the pool, is refused.
/// `story:feed-wait-under-load` Outcome: a PostgreSQL feed read whose position an older
/// transaction holds back keeps waiting past its bound. Expected: the read outlasts its bound and
/// answers the write once the older transaction committed.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL and SPINDLE_TEST_DATABASE_CA: task check:postgres"]
fn adv_w39_u3_a_hosted_read_outlasts_its_bound_with_its_role_at_its_connection_limit() {
    let owner = url();
    let stamp = stamp();
    let schema = format!("adv_w39_u3_{stamp}");
    let role = format!("adv_w39_u3_r{stamp}");
    let component = format!("limited-{stamp}");
    sql(&owner, &format!("CREATE SCHEMA {schema}"));
    let mut hosted = Database::new(owner.clone());
    hosted.schema = schema.clone();
    hosted.ca = Some(ca());
    hosted.connections = Some(20);
    hosted.pool = 1;
    PostgresStore::migrate(&hosted, &component).expect("the owner migrates");
    let prefix = spindle_kernel::postgres_prefix(&component);
    sql(
        &owner,
        &format!(
            "CREATE ROLE {role} LOGIN PASSWORD 'advw39' CONNECTION LIMIT 1; GRANT USAGE ON \
             SCHEMA {schema} TO {role}; GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES \
             IN SCHEMA {schema} TO {role}; GRANT USAGE ON ALL SEQUENCES IN SCHEMA {schema} \
             TO {role}; SELECT pg_advisory_xact_lock({DATABASE_GRANT_LOCK}); GRANT \
             TEMPORARY ON DATABASE spindle TO {role}; REVOKE INSERT, UPDATE, DELETE, TRUNCATE \
             ON {schema}.{prefix}_schema_version, {schema}.{prefix}_projection_registry, \
             {schema}.{prefix}_settlement_floor FROM {role}"
        ),
    );
    let (scheme, rest) = owner.split_once("://").expect("a URL");
    let (_, location) = rest.split_once('@').expect("credentials");
    let mut serving = hosted.clone();
    serving.url = format!("{scheme}://{role}:advw39@{location}");
    let outcome = {
        let mut store = PostgresStore::open(&serving, &component, 1)
            .unwrap_or_else(|error| panic!("the hosted open admits the role: {error}"));
        let bound = Duration::from_millis(300);
        store.feed_wait(bound, Duration::from_secs(10));
        let held = Duration::from_millis(1500);
        let holder = older_transaction(held);
        store.commit(&opened()).expect("the match is created");
        let started = Instant::now();
        let read = store.events_after(0, usize::MAX);
        let waited = started.elapsed();
        holder.join().expect("the older transaction ends");
        (read.map(names).map_err(|error| error.to_string()), waited)
    };
    sql(
        &owner,
        &format!(
            "DROP SCHEMA {schema} CASCADE; SELECT pg_advisory_xact_lock({DATABASE_GRANT_LOCK}); \
             DROP OWNED BY {role}; DROP ROLE {role}"
        ),
    );
    let (read, waited) = outcome;
    assert_eq!(
        read,
        Ok(vec!["apart.match.Opened".to_owned()]),
        "the read outlasts its 300 ms bound while the older transaction runs (it ran {waited:?})"
    );
}

/// The reading handle, made after `feed_wait`, waits as the writer does: past its bound while an
/// older write transaction runs, asking the server through the store's `Server` it shares.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn adv_w39_u3_a_reading_handle_outlasts_its_bound_while_an_older_transaction_runs() {
    let database = Database::new(url());
    let component = format!("handle-{}", stamp());
    let mut store = PostgresStore::open(&database, &component, 1)
        .unwrap_or_else(|error| panic!("the store opens: {error}"));
    let bound = Duration::from_millis(300);
    store.feed_wait(bound, Duration::from_secs(10));
    let reading = store
        .reading()
        .expect("a PostgreSQL store reads beside its writer");
    let held = Duration::from_millis(1500);
    let holder = older_transaction(held);
    store.commit(&opened()).expect("the match is created");
    let started = Instant::now();
    let read = reading.events_after(0, usize::MAX);
    let waited = started.elapsed();
    holder.join().expect("the older transaction ends");
    assert_eq!(
        read.map(names).map_err(|error| error.to_string()),
        Ok(vec!["apart.match.Opened".to_owned()]),
        "the reading handle outlasts its bound"
    );
    assert!(
        waited > bound,
        "the read waited {waited:?}, no longer than its bound {bound:?}"
    );
}
