//! Adversary cases of wave 56 unit U2 (`story:postgres-lane-lease-case-headroom`): the range check
//! of a store's transaction bound in `PostgresStore::open`, at both of its edges. The unit's own
//! case drives only values the check refuses, so a check that also refused 1 s or 10 s stayed
//! green. Every case here reaches no database: the URL names a loopback port nothing listens on,
//! so a bound the check admits ends at the connection, and one it refuses ends before it.

use std::time::Duration;

use spindle_kernel::{Database, PostgresStore};

const NOWHERE: &str = "postgres://serving@127.0.0.1:1/x";
const REFUSED: &str = "is not from 1 s to 10 s";

/// What `PostgresStore::open` answered for a store bounded at `bound`.
fn opened(bound: Duration) -> String {
    let mut database = Database::new(NOWHERE);
    database.transaction_timeout = bound;
    match PostgresStore::open(&database, "bounded", 1) {
        Ok(_) => panic!("{bound:?}: nothing listens at {NOWHERE}, yet the store opened"),
        Err(error) => error.to_string(),
    }
}

/// A bound of exactly 1 s or 10 s, the two edges the story names, and one between them pass the
/// range check: the open goes on to connect and fails there, naming the unreachable server and
/// not the bound.
#[test]
fn adversary_w56_u2_a_bound_at_either_edge_passes_the_range_check() {
    for bound in [
        Duration::from_secs(1),
        Duration::from_secs(10),
        Duration::from_millis(5_500),
    ] {
        let message = opened(bound);
        assert!(
            !message.contains(REFUSED),
            "{bound:?} is inside 1 s to 10 s and is refused as outside: {message}"
        );
        assert!(
            message.contains("no connection"),
            "{bound:?} passes the check and fails at the connection: {message}"
        );
    }
}

/// A bound a nanosecond past either edge, and the largest durations, are refused before anything
/// connects, naming the bound and the range.
#[test]
fn adversary_w56_u2_a_bound_a_nanosecond_past_either_edge_is_refused() {
    for bound in [
        Duration::from_nanos(1),
        Duration::from_secs(1) - Duration::from_nanos(1),
        Duration::from_secs(10) + Duration::from_nanos(1),
        Duration::from_secs(u64::MAX),
        Duration::MAX,
    ] {
        let message = opened(bound);
        assert!(
            message.contains(REFUSED) && message.contains(&format!("{bound:?}")),
            "{bound:?} is refused naming the bound and the range: {message}"
        );
        assert!(
            !message.contains("no connection"),
            "{bound:?} is refused before anything connects: {message}"
        );
    }
}
