//! Adversary, wave 59 U2 (`story:loaded-runner-writer-verdict-flake`): the PostgreSQL small-view
//! cases now write their loans before the host opens, in one group, and measure every block.
//!
//! - A measurement of a store that holds no loans fails before any block, so the cases cannot
//!   pass on a reader that sees none.
//! - Loans written before the host opens read as a reset to the same world leaves them: the
//!   counts, the list of the loans, what a `Join` after it reports and publishes.
//! - The writes the cases no longer make: a reset writes each loan in a group of its own, so the
//!   log holds one write of the loans' entity per loan, where the group the cases write holds
//!   one. A writer whose cost while a read runs follows the writes landed rather than the rows
//!   is seen after a reset and not after the group; the case after a reset keeps it seen.

use std::sync::Arc;

use spindle_host::{Host, ManualClock, Seed, World};
use spindle_kernel::Write;

use crate::adversary_concurrent_reads::held_small_view_not_paid_for;
use crate::concurrent_reads::{environment, rows_fixture};

/// The loans the PostgreSQL small-view cases hold (`postgres::SMALL_VIEW_HELD`).
const HELD: usize = 200;

/// The world a reset to the rows of `writes` loads: each commit's row, as `Host::reset_to`
/// writes it.
fn world_of(writes: &[Write]) -> World {
    World {
        rows: writes
            .iter()
            .map(|write| {
                let Write::Commit(change) = write else {
                    panic!("the loans are commits");
                };
                Seed {
                    entity: change.entity.clone(),
                    identity: change.identity.clone(),
                    row: change.row.clone(),
                }
            })
            .collect(),
        answers: None,
        mint: None,
        clock: None,
    }
}

/// The text of a panic's payload.
fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| {
            payload
                .downcast_ref::<&str>()
                .map(|text| (*text).to_owned())
        })
        .unwrap_or_default()
}

/// The measurement on a host whose store holds no loan, told it holds [`HELD`]: it fails before
/// its deadline starts, naming the 0 counted and the 0 listed, rather than time joins beside a
/// read of a store that holds nothing.
#[test]
fn a_measurement_of_a_store_holding_no_loans_fails_before_any_block() {
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state");
    let host = Host::new(
        rows_fixture(),
        &environment("memory"),
        Arc::new(ManualClock::new()),
        state.path(),
    )
    .expect("the memory host opens");
    let started = std::time::Instant::now();
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        held_small_view_not_paid_for(host, HELD, std::time::Duration::from_secs(8));
    }))
    .expect_err("a measurement of a store holding no loans fails");
    let text = panic_text(failed.as_ref());
    assert!(
        text.contains("counts 0 loans and lists 0") && text.contains(&format!("the {HELD}")),
        "the measurement failed for another reason: {text}"
    );
    assert!(
        started.elapsed() < std::time::Duration::from_secs(1),
        "the measurement ran {:?} before it failed: blocks ran on a store holding no loans",
        started.elapsed()
    );
}

/// The PostgreSQL cases, run by `task check:postgres` (their names hold `postgres::`).
mod postgres {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use serde_json::{Map, Value, json};
    use spindle_host::{Host, ManualClock, Stores};
    use spindle_kernel::{Database, PostgresStore, Store};

    use super::{HELD, world_of};
    use crate::adversary_concurrent_reads::{held_small_view_not_paid_for, world_writes};
    use crate::concurrent_reads::{environment, rows_fixture};

    const LOANS: &str = "lending.loans.LoanCard";
    const MEMBERS: &str = "lending.loans.MemberCard";

    /// The deadline of the blocks of one measurement (`postgres::SMALL_VIEW_WITHIN`).
    const WITHIN: Duration = Duration::from_secs(8);

    /// A component name no earlier run used.
    fn fresh() -> String {
        static DRAWN: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let mut seed = u128::from(std::process::id())
            ^ nanos
            ^ (u128::from(DRAWN.fetch_add(1, Ordering::SeqCst) + 59) << 72);
        let mut letters = String::from("desk-");
        for _ in 0..14 {
            letters.push(char::from(b'a' + u8::try_from(seed % 26).unwrap_or(0)));
            seed /= 26;
        }
        letters
    }

    /// The PostgreSQL store of a fresh component, with a pool of 4, as the cases open theirs.
    fn store() -> PostgresStore {
        let url = std::env::var("SPINDLE_TEST_DATABASE_URL")
            .expect("SPINDLE_TEST_DATABASE_URL names a loopback PostgreSQL (task check:postgres)");
        let mut database = Database::new(url);
        database.pool = 4;
        let component = fresh();
        PostgresStore::open(&database, &component, 1)
            .unwrap_or_else(|error| panic!("the store of {component} opens: {error}"))
    }

    /// A host of the rows fixture whose component `desk` keeps its state in `store`.
    fn supplied(store: Box<dyn Store>) -> Host {
        let mut stores = Stores::new();
        stores.insert("desk".to_owned(), store);
        Host::supplied(
            rows_fixture(),
            &environment("postgres"),
            Arc::new(ManualClock::new()),
            None,
            stores,
        )
        .unwrap_or_else(|error| panic!("the postgres host opens: {error}"))
    }

    /// A host holding `count` loans written in one group before it opened, as the cases hold
    /// theirs (`postgres::holding`).
    fn held(count: usize) -> Host {
        let mut store = store();
        store
            .commit_all(&world_writes("held", count, "reader-0"))
            .unwrap_or_else(|error| panic!("the loans are written in one group: {error}"));
        supplied(Box::new(store))
    }

    /// A host reset to the world of the same [`HELD`] loans, as the cases held them before.
    fn reset() -> Host {
        let mut host = supplied(Box::new(store()));
        host.reset_to(world_of(&world_writes("held", HELD, "reader-0")))
            .expect("the world loads");
        host
    }

    fn sorted(mut rows: Vec<Map<String, Value>>) -> Vec<String> {
        let mut texts: Vec<String> = rows
            .drain(..)
            .map(|row| Value::Object(row).to_string())
            .collect();
        texts.sort();
        texts
    }

    /// What a reader and the host see of `host`'s store: the counts and the lists before a
    /// `Join`, the `Join`'s report, and the counts, lists and events published after it.
    fn seen(host: &mut Host) -> Vec<(&'static str, String)> {
        let reader = host.reader();
        let mut seen = vec![
            (
                "counts",
                format!("{:?}", reader.rows().expect("the counts")),
            ),
            (
                "loans listed",
                sorted(reader.list(LOANS).expect("the loans")).join("\n"),
            ),
            (
                "members listed",
                sorted(reader.list(MEMBERS).expect("the members")).join("\n"),
            ),
            (
                "loans the host lists",
                sorted(host.list(LOANS).expect("the loans")).join("\n"),
            ),
        ];
        let Value::Object(input) = json!({"member_id": "member-1", "name": "N"}) else {
            unreachable!()
        };
        let report = host
            .submit("lending.loans.Join", input)
            .expect("the join runs");
        seen.push(("the join's report", format!("{report:?}")));
        seen.push((
            "counts after the join",
            format!("{:?}", reader.rows().expect("the counts")),
        ));
        seen.push((
            "members after the join",
            sorted(reader.list(MEMBERS).expect("the members")).join("\n"),
        ));
        seen.push((
            "loans after the join",
            sorted(reader.list(LOANS).expect("the loans"))
                .len()
                .to_string(),
        ));
        let published = reader
            .published()
            .expect("the events")
            .into_iter()
            .map(|event| format!("{} {} {:?}", event.component, event.command, event.event))
            .collect::<Vec<_>>();
        seen.push(("events published", published.join("\n")));
        seen
    }

    /// Loans written in one group before the host opens read as a reset to the same world leaves
    /// them, to a reader beside the host and to the host: the counts, every loan listed, the
    /// members, a `Join`'s report and the events it publishes.
    #[test]
    #[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
    fn loans_held_before_the_host_opens_read_as_a_reset_leaves_them() {
        let (mut written, mut loaded) = (held(HELD), reset());
        let (written, loaded) = (seen(&mut written), seen(&mut loaded));
        assert_eq!(
            written[1].1.lines().count(),
            HELD,
            "the reader lists {} loans, not the {HELD} written",
            written[1].1.lines().count()
        );
        for ((what, held), (_, reset)) in written.iter().zip(&loaded) {
            assert_eq!(
                held, reset,
                "{what}: the store written before the host opened reads otherwise than a reset \
                 to the same world"
            );
        }
    }

    /// The measurement of the small-view cases on a host whose [`HELD`] loans a reset wrote,
    /// each in a group of its own, outside the deadline: a writer that pays for a read in
    /// proportion to the writes landed, not to the rows, pays 200 times what it pays on the
    /// cases' one group.
    #[test]
    #[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
    fn after_a_reset_of_the_loans_a_writer_does_not_pay_for_a_read() {
        held_small_view_not_paid_for(reset(), HELD, WITHIN);
    }

    /// Loans held in one group cost the case no reset, so it can hold ten times as many: a
    /// writer that scans every loan once after each read pays about 4 times its own time at 200
    /// loans, inside the comparison's bound of 4 times plus 2 ms, and far beyond it at 2,000.
    const MANY: usize = 2_000;

    /// The measurement of the small-view cases with [`MANY`] loans held, written in one group
    /// before the host opens.
    #[test]
    #[ignore = "needs SPINDLE_TEST_DATABASE_URL, a loopback PostgreSQL: task check:postgres"]
    fn with_2000_loans_held_a_writer_does_not_pay_for_a_read() {
        held_small_view_not_paid_for(held(MANY), MANY, WITHIN);
    }
}
