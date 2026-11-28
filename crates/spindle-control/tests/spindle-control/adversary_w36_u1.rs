//! Adversary cases for `story:control-test-deadlines-under-the-kill`: waits in `control.rs` and
//! `adversary_control.rs` that do not read the test's deadline and that
//! `deadline::no_control_test_waits_past_the_kill` does not see.

use std::path::Path;

/// Forms that wait without taking the test's deadline and that the source scan of
/// `no_control_test_waits_past_the_kill` (its list `UNBOUNDED`) does not name: a connect on a Unix
/// socket, a sleep or a receive imported by another path, a thread or child joined or waited on, a
/// blocking line or exact read, an accept.
const WAITS_THE_SCAN_MISSES: [&str; 10] = [
    "UnixStream::connect",
    "sleep(",
    ".recv()",
    "recv_timeout(",
    ".join()",
    ".wait(",
    "read_line(",
    "read_exact(",
    ".accept()",
    ".incoming()",
];

/// The acceptance statement says every wait of a control test reads the one deadline made at the
/// test's start. The scan that holds it looks for six spellings; a wait spelled another way passes
/// it. This scan reads the same two files for the spellings it misses.
#[test]
fn every_wait_of_a_control_test_reads_its_deadline_whatever_its_spelling() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spindle-control");
    let mut waits = Vec::new();
    for file in ["control.rs", "adversary_control.rs"] {
        let source = std::fs::read_to_string(tests.join(file)).expect("the test file is read");
        for (index, line) in source.lines().enumerate() {
            if WAITS_THE_SCAN_MISSES
                .iter()
                .any(|form| line.contains(form))
            {
                waits.push(format!("{file}:{}: {}", index + 1, line.trim()));
            }
        }
    }
    assert!(
        waits.is_empty(),
        "these lines wait without reading the test's deadline, and \
         no_control_test_waits_past_the_kill passes them:\n{}",
        waits.join("\n")
    );
}
