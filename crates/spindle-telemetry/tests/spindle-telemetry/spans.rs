//! The span collector (`story:request-span-tree`, D1 A, D2 A, D5 A): store samples handed over by
//! the counters, kept only on an armed thread and under an open command; a parent of another
//! arming suppresses what it would open; a trace keeps its first `SPANS_MOST` spans and counts the
//! rest. Every case is in process, on rally's catalogue.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use spindle_telemetry::spans::{self, Level, SPANS_MOST, SpanResult};
use spindle_telemetry::{Counters, Record, StoreOp, Telemetry, catalogue};

const MATCH: &str = "rally.table.Match";
const OPEN: &str = "rally.table.OpenMatch";
const TABLE: &str = "rally-table";

fn rally() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rally/ess")
}

fn table() -> Arc<Counters> {
    let loaded = spindle_spec::load(&rally()).expect("rally compiles");
    Arc::new(Counters::new(
        catalogue(&loaded.ir, TABLE).expect("rally-table exists"),
    ))
}

/// One read of rally's `Match` recorded on `counters`, as a counting store records it, ending as
/// it starts: it lies within whatever span is open when it is recorded.
fn read(counters: &Counters) {
    counters.record(Record::Stored {
        name: MATCH,
        op: StoreOp::Read,
        started: Instant::now(),
        elapsed: Duration::ZERO,
    });
}

#[test]
fn an_unarmed_thread_keeps_no_span() {
    let counters = table();
    let unarmed = std::thread::spawn(move || {
        assert!(!spans::armed());
        let handle = spans::open_command(OPEN, TABLE, Instant::now());
        read(&counters);
        spans::close(handle, Instant::now(), SpanResult::Ok);
        (handle, spans::take())
    })
    .join()
    .expect("the thread ends");
    assert_eq!(unarmed, (None, None));
}

#[test]
fn a_store_sample_lands_under_the_open_command() {
    let counters = table();
    spans::arm();
    read(&counters);
    let command = spans::open_command(OPEN, TABLE, Instant::now());
    read(&counters);
    spans::close(command, Instant::now(), SpanResult::Ok);
    read(&counters);
    let taken = spans::take().expect("the thread was armed");
    assert_eq!(taken.dropped, 0);
    let [opened, stored] = taken.spans.as_slice() else {
        panic!("one command and one store span: {taken:?}");
    };
    assert_eq!(
        (opened.level, &*opened.name, opened.parent),
        (Level::Command, OPEN, None)
    );
    assert_eq!(
        (
            stored.level,
            stored.access,
            stored.kind,
            &*stored.name,
            stored.component.as_deref(),
            stored.parent,
            stored.result,
        ),
        (
            Level::Store,
            Some(StoreOp::Read),
            "entity",
            MATCH,
            Some(TABLE),
            Some(0),
            SpanResult::Ok,
        )
    );
    assert!(stored.start >= opened.start && stored.end <= opened.end);
    assert_eq!(spans::take(), None, "taking disarms");
}

#[test]
fn an_armed_thread_does_not_see_another_threads_records() {
    let counters = table();
    spans::arm();
    let command = spans::open_command(OPEN, TABLE, Instant::now());
    let other = Arc::clone(&counters);
    std::thread::spawn(move || read(&other))
        .join()
        .expect("the thread ends");
    spans::close(command, Instant::now(), SpanResult::Ok);
    let taken = spans::take().expect("the thread was armed");
    let levels: Vec<Level> = taken.spans.iter().map(|span| span.level).collect();
    assert_eq!(levels, [Level::Command], "{taken:?}");
}

#[test]
fn a_parent_from_another_arming_opens_no_span() {
    let counters = table();
    spans::arm();
    let first = spans::open_command(OPEN, TABLE, Instant::now());
    spans::close(first, Instant::now(), SpanResult::Ok);
    let taken = spans::take().expect("arming 1 was armed");
    assert_eq!(taken.spans.len(), 1);

    spans::arm();
    let binding = spans::open_binding(
        "west-watches",
        "rally-player-west",
        first.map(|first| (first, Instant::now())),
    );
    assert!(binding.is_some(), "an armed thread hands a handle back");
    let invoked = spans::open_command(
        "rally.west.ObserveBall",
        "rally-player-west",
        Instant::now(),
    );
    read(&counters);
    spans::close(invoked, Instant::now(), SpanResult::Ok);
    spans::close_binding(binding, Instant::now(), false);
    let own = spans::open_command(OPEN, TABLE, Instant::now());
    read(&counters);
    spans::close(own, Instant::now(), SpanResult::Ok);
    let second = spans::take().expect("arming 2 was armed");
    assert_eq!(second.dropped, 0, "a suppressed span is not counted");
    let kept: Vec<(Level, &str, Option<usize>)> = second
        .spans
        .iter()
        .map(|span| (span.level, &*span.name, span.parent))
        .collect();
    assert_eq!(
        kept,
        [(Level::Command, OPEN, None), (Level::Store, MATCH, Some(0))],
        "nothing under arming 1's handle is kept, and arming 2's own command sits at the top"
    );
    for (index, span) in second.spans.iter().enumerate() {
        assert!(
            span.parent.is_none_or(|parent| parent < index),
            "every parent is a span of arming 2: {second:?}"
        );
    }

    let unarmed = std::thread::spawn(move || {
        let binding = spans::open_binding(
            "west-watches",
            "rally-player-west",
            first.map(|first| (first, Instant::now())),
        );
        spans::close_binding(binding, Instant::now(), false);
        (binding, spans::take())
    })
    .join()
    .expect("the thread ends");
    assert_eq!(unarmed, (None, None), "an unarmed thread opens nothing");
}

#[test]
fn the_first_spans_most_are_kept_and_the_rest_counted() {
    let counters = table();
    spans::arm();
    // The root, the request's ingress span, is the first span a trace keeps.
    for _ in 0..SPANS_MOST - 1 {
        let command = spans::open_command(OPEN, TABLE, Instant::now());
        spans::close(command, Instant::now(), SpanResult::Ok);
    }
    let dropped = spans::open_command(OPEN, TABLE, Instant::now());
    read(&counters);
    let binding = spans::open_binding(
        "west-watches",
        "rally-player-west",
        dropped.map(|dropped| (dropped, Instant::now())),
    );
    let under = spans::open_command(
        "rally.west.ObserveBall",
        "rally-player-west",
        Instant::now(),
    );
    spans::close(under, Instant::now(), SpanResult::Ok);
    spans::close_binding(binding, Instant::now(), false);
    spans::close(dropped, Instant::now(), SpanResult::Ok);
    for _ in 0..6 {
        let command = spans::open_command(OPEN, TABLE, Instant::now());
        spans::close(command, Instant::now(), SpanResult::Ok);
    }
    let taken = spans::take().expect("the thread was armed");
    assert_eq!(
        taken.spans.len() + 1,
        SPANS_MOST,
        "the root and the first opened"
    );
    assert_eq!(
        taken.dropped, 10,
        "the command past the bound, the store sample, binding and command under it, and 6 more"
    );
    assert!(
        taken
            .spans
            .iter()
            .all(|span| span.level == Level::Command && span.parent.is_none())
    );
}
