//! Adversary cases of wave 45 unit U1 (`story:queue-families`, D4): `Timer::pending_from` for a
//! binding whose pending tick is set, and for one that is stopping.
//!
//! The unit's own case never reads `pending_from` while a pending tick is set: every read follows
//! a completion with no deadline passed during the open tick, so the answer is always the next
//! grid deadline.

use std::path::Path;
use std::time::Duration;

use spindle_timer::{BindingName, Clock, ManualClock, Phase, Timer};

fn activate(clock: &ManualClock) -> Timer {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rally/ess");
    let loaded = spindle_spec::load(&path).expect("the specification compiles");
    Timer::activate(&loaded.ir, clock)
}

fn tick() -> BindingName {
    BindingName::new("tick").expect("a valid binding name")
}

fn millis(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// D4: a deadline passed while the tick was open is taken in as the pending tick; once the open
/// tick completes, `pending_from` answers that pending deadline, which is at or before now, so a
/// tick is pending; not the grid deadline after it, which is still ahead.
#[test]
fn a_pending_tick_set_during_an_open_tick_is_answered_after_completion() {
    let clock = ManualClock::new();
    let activation = clock.now();
    let mut timer = activate(&clock);
    let tick = tick();
    clock.advance(millis(1_000));
    let due = timer.due(clock.now());
    assert_eq!(due.len(), 1, "the first tick opens");
    clock.advance(millis(1_500));
    assert!(
        timer.due(clock.now()).is_empty(),
        "the tick is open, so the deadline at 2 s is taken in as pending"
    );
    assert_eq!(timer.pending_from(&tick), None, "the tick is open");
    timer.complete(&due[0]).expect("the open tick completes");
    assert_eq!(
        timer.pending_from(&tick),
        Some(activation + millis(2_000)),
        "the pending tick's deadline, not the next grid deadline at 3 s"
    );
    assert!(
        timer
            .pending_from(&tick)
            .is_some_and(|from| from <= clock.now()),
        "a tick is pending now"
    );
}

/// D4: a binding stopped while its tick is open is stopping and has none pending, though its next
/// deadline passes; once the tick completes it is inactive and still has none.
#[test]
fn a_stopping_binding_has_no_pending_tick() {
    let clock = ManualClock::new();
    let mut timer = activate(&clock);
    let tick = tick();
    clock.advance(millis(1_000));
    let due = timer.due(clock.now());
    timer.stop_binding(&tick).expect("the binding stops");
    assert_eq!(timer.phase(&tick), Some(Phase::Stopping));
    clock.advance(millis(5_000));
    assert_eq!(timer.pending_from(&tick), None, "a stopping binding");
    timer.complete(&due[0]).expect("the open tick completes");
    assert_eq!(timer.phase(&tick), Some(Phase::Inactive));
    assert_eq!(timer.pending_from(&tick), None, "an inactive binding");
}
