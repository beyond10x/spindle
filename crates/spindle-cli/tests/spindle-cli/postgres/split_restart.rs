//! `run --component` on PostgreSQL delivers, after a restart, the `at_least_once` envelopes of an
//! event its tables committed before a crash (`story:committed-events-survive-restart`, D1, D7):
//! the first split restart case of `split_restart.rs`, both components bound to `postgres` in one
//! schema of the lane's database, isolated (no `database_ca`), and no `--state`. It reaches a
//! database, so it is ignored without `SPINDLE_TEST_DATABASE_URL`; `task check:postgres` runs it.

use std::time::{Duration, Instant};

use crate::split_restart::{
    KEEP_COPY, Split, processes_with, ran, ran_at_least, sent_but_not_run_holding,
};

/// The lane holds each test to 15 s (`scripts/each-test-within.sh`).
const WITHIN: Duration = Duration::from_secs(15);

/// A write transaction of another client of the server, open until dropped: while it is,
/// PostgreSQL's feed withholds every event committed after it began, whoever committed it.
struct OpenTransaction {
    runtime: tokio::runtime::Runtime,
    client: tokio_postgres::Client,
}

impl OpenTransaction {
    fn begin() -> Self {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        let client = runtime.block_on(async {
            let (client, connection) =
                tokio_postgres::connect(&super::owner_url(), tokio_postgres::NoTls)
                    .await
                    .expect("the test database accepts its owner");
            tokio::spawn(connection);
            client
                .batch_execute("BEGIN; SELECT pg_current_xact_id();")
                .await
                .expect("a transaction begins and takes an id");
            client
        });
        Self { runtime, client }
    }
}

impl Drop for OpenTransaction {
    fn drop(&mut self) {
        let _ = self.runtime.block_on(self.client.batch_execute("ROLLBACK"));
    }
}

/// The restart replays `r-1` although another client's write transaction, begun before `r-1`
/// committed, is still open when the restarted desk reads its log: the feed withholds `r-1` then,
/// and the replay reads only once the feed answers what was committed before it. The transaction
/// ends a second after the restart began, as one of a busy server would.
#[test]
#[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
fn an_unsent_event_is_delivered_after_restart_on_postgres() {
    let deadline = Instant::now() + WITHIN;
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let environment = processes_with(directory.path(), "postgres");
    let split = Split {
        environment: &environment,
        settings: vec![
            (
                "SPINDLE_SETTING_DATABASE_URL".to_owned(),
                super::owner_url(),
            ),
            (
                "SPINDLE_SETTING_DATABASE_SCHEMA".to_owned(),
                super::schema(),
            ),
        ],
        desk_state: None,
        archive_state: None,
    };
    let (archives, _desk, _) = sent_but_not_run_holding(&split, directory.path(), deadline, || {
        Some(OpenTransaction::begin())
    });
    let runs = archives.iter().collect::<Vec<_>>();
    ran_at_least(&runs, KEEP_COPY, 1, deadline);
    assert_eq!(ran(&runs, KEEP_COPY), 1, "KeepCopy ran once in all");
}
