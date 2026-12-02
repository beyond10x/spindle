//! Adversary cases of wave 54 U3 (`story:committed-events-survive-restart`), round 1: what the
//! unit's own cases leave out about the delivery cursor and the refusals of `--component`.
//!
//! - D3: the cursor is "the store position up to which every `at_least_once` envelope the
//!   component sent was acknowledged". A served run on the same `--state` directory (the layout
//!   D4's own case shares) delivers its envelopes in process and leaves the cursor where it was,
//!   so the next split run replays events whose bound commands already ran: the duplicate D4
//!   refuses for a store without a cursor.
//! - The replay "sends them, waits until they settle, and saves the cursor": a second restart
//!   after a replay sends nothing again.
//! - The save waits for every `at_least_once` acknowledgement, not only for the call to return:
//!   a call that gave up past the settle bound leaves its envelope unacknowledged, and the
//!   component goes on; that envelope is still delivered after a restart.
//! - D1: `database_lease` with `--component` exits 1 before anything listens, naming the setting.
//!
//! Each case is bounded by [`WITHIN`] of its parent module, below the runner's 60 s kill.

use std::time::{Duration, Instant};

use super::{
    Ingress, KEEP_COPY, LAPTOP, NOTE_COPY, PROCESSES, RESTART, Running, Split, TOKEN, WITHIN, file,
    filed, kept, processes_with, ran, ran_at_least, sent_but_not_run, spindle, status,
};

/// D3, D4: a store whose cursor a split run saved, then written by a served run on the same
/// directory, replays nothing the served run delivered in process when the split run starts again
/// on it: `r-2`'s `KeepCopy` ran in the served run and must not run again. Only `r-3`, filed after
/// the restart, is copied by the split archive.
#[test]
fn a_served_run_between_two_split_runs_is_not_replayed() {
    let deadline = Instant::now() + WITHIN;
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let (desk_state, archive_state) = (
        directory.path().join("desk"),
        directory.path().join("archive"),
    );
    let split = kept(&desk_state, &archive_state);

    // A split run: r-1 is acknowledged, so the cursor is saved past it.
    let (mut first, address) = split.archive(deadline);
    let ingress = Ingress::bind();
    let mut desk = split.desk(address, &ingress, None, deadline);
    filed(ingress.address(), "r-1", deadline);
    desk.crash();
    assert_eq!(
        first.ended(deadline),
        Some(1),
        "archive exits 1 once desk is gone"
    );

    // A served run on desk's directory: r-2 and its KeepCopy run in process.
    let served = Running::start(spindle(
        &[
            "run",
            RESTART,
            "--environment",
            LAPTOP,
            "--state",
            desk_state.to_str().expect("UTF-8"),
        ],
        &[],
    ));
    let served_address = served.listening(deadline);
    filed(served_address, "r-2", deadline);
    drop(served);

    // The split run again: r-2's envelopes were delivered, so nothing is replayed.
    let (second, address) = split.archive(deadline);
    let ingress = Ingress::bind();
    let _desk = split.desk(address, &ingress, None, deadline);
    filed(ingress.address(), "r-3", deadline);
    ran_at_least(&[&second], NOTE_COPY, 1, deadline);
    ran_at_least(&[&second], KEEP_COPY, 1, deadline);
    assert_eq!(
        second.ran(KEEP_COPY),
        1,
        "only r-3 is copied by the split archive; r-2's KeepCopy ran in the served run and was \
         sent again:\n{}",
        second.out()
    );
}

/// D3: the replay saves the cursor once its envelopes settled, so a second crash and restart
/// right after it sends nothing again. `KeepCopy` runs once for `r-1` (replayed) and once for
/// `r-2`, and no archive refuses a `KeepCopy` it already kept.
#[test]
fn an_event_replayed_is_not_replayed_on_the_next_restart() {
    let deadline = Instant::now() + WITHIN;
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let (desk_state, archive_state) = (
        directory.path().join("desk"),
        directory.path().join("archive"),
    );
    let split = kept(&desk_state, &archive_state);
    let (mut archives, mut desk, _) = sent_but_not_run(&split, directory.path(), deadline);
    {
        let runs = archives.iter().collect::<Vec<_>>();
        ran_at_least(&runs, KEEP_COPY, 1, deadline);
    }
    desk.crash();
    let replayed = archives.last_mut().expect("the restarted archive");
    assert_eq!(
        replayed.ended(deadline),
        Some(1),
        "archive exits 1 once desk is gone"
    );

    let (third, address) = split.archive(deadline);
    let ingress = Ingress::bind();
    let _desk = split.desk(address, &ingress, None, deadline);
    filed(ingress.address(), "r-2", deadline);
    archives.push(third);
    let runs = archives.iter().collect::<Vec<_>>();
    ran_at_least(&runs, NOTE_COPY, 1, deadline);
    ran_at_least(&runs, KEEP_COPY, 2, deadline);
    assert_eq!(ran(&runs, KEEP_COPY), 2, "KeepCopy ran once per report");
    for run in &runs {
        assert!(
            !run.err().contains(KEEP_COPY),
            "r-1's KeepCopy was sent again after it was replayed:\n{}",
            run.err()
        );
    }
}

/// D3: the cursor is saved only once every `at_least_once` envelope was acknowledged, not once a
/// call returned. With the settle bound at 1 s and `archive` stopped, `FileReport` is answered as
/// failed and `desk` goes on, its turns delivering what arrives; the envelope of `keep-copy` is
/// still unacknowledged when both are SIGKILLed, so the restart delivers it.
#[test]
fn an_envelope_unacknowledged_past_the_settle_bound_is_delivered_after_restart() {
    let deadline = Instant::now() + WITHIN;
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let (desk_state, archive_state) = (
        directory.path().join("desk"),
        directory.path().join("archive"),
    );
    let split = Split {
        environment: PROCESSES,
        settings: vec![("SPINDLE_SETTING_SETTLE_WITHIN".to_owned(), "1".to_owned())],
        desk_state: Some(&desk_state),
        archive_state: Some(&archive_state),
    };
    let (mut first, address) = split.archive(deadline);
    let ingress = Ingress::bind();
    let mut desk = split.desk(address, &ingress, None, deadline);
    first.signal(rustix::process::Signal::STOP);
    let (code, answer) = status(file(ingress.address(), "r-1"), deadline);
    assert!(
        !(200..300).contains(&code),
        "FileReport r-1 fails past the settle bound: {answer}"
    );
    // desk turns every millisecond; a turn after the failed call is what could save a cursor.
    std::thread::sleep(Duration::from_millis(200));
    desk.crash();
    first.crash();
    assert_eq!(first.ran(KEEP_COPY), 0, "the stopped archive ran nothing");

    let (second, address) = split.archive(deadline);
    let ingress = Ingress::bind();
    let _desk = split.desk(address, &ingress, None, deadline);
    let runs = [&first, &second];
    ran_at_least(&runs, KEEP_COPY, 1, deadline);
    assert_eq!(ran(&runs, KEEP_COPY), 1, "KeepCopy ran once in all");
}

/// D1: `database_lease` with `--component` exits 1 before anything listens, naming the setting,
/// where `store.durable` is bound to `postgres`. It is refused before the database is reached, so
/// no database is needed.
#[test]
fn database_lease_with_component_is_refused() {
    let deadline = Instant::now() + WITHIN;
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let environment = processes_with(directory.path(), "postgres");
    let ingress = Ingress::bind();
    let mut desk = Running::serving(
        spindle(
            &[
                "run",
                RESTART,
                "--environment",
                &environment,
                "--component",
                "desk",
                "--listen",
                "127.0.0.1:0",
            ],
            &[
                ("SPINDLE_PEER_ARCHIVE".to_owned(), "127.0.0.1:9".to_owned()),
                ("SPINDLE_SETTING_INGRESS_TOKEN".to_owned(), TOKEN.to_owned()),
                ("SPINDLE_SETTING_DATABASE_LEASE".to_owned(), "30".to_owned()),
            ],
        ),
        &ingress,
    );
    assert_eq!(desk.ended(deadline), Some(1), "stderr:\n{}", desk.err());
    assert!(
        desk.err().contains("database_lease"),
        "names database_lease: {}",
        desk.err()
    );
    assert!(
        !desk.out().contains("listening"),
        "nothing listened: {}",
        desk.out()
    );
}
