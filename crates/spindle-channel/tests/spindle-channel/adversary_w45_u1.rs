//! Adversary cases of wave 45 unit U1 (`story:queue-families`, D2, D3): the staging instant a
//! sender keeps, read back as the oldest envelope not yet sent.
//!
//! The unit's own cases stage every envelope at one instant, so they cannot tell the oldest from
//! the newest, and none of them stages an envelope that waits for another attempt.

use std::path::Path;
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value, json};
use spindle_channel::{Channel, ChannelError, Event, Frame, Router, Sender, in_process};

fn manifest() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn router(path: &Path) -> Router {
    let loaded = spindle_spec::load(path).expect("the specification compiles");
    Router::from_ir(&loaded.ir).expect("every event binding is routable")
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        other => panic!("not an object: {other}"),
    }
}

fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + seconds)
}

fn pulsed(beat: &str) -> Event {
    Event {
        name: "relay.source.Pulsed".to_owned(),
        fields: object(json!({ "beat": beat })),
    }
}

fn note_written(note: &str) -> Event {
    Event {
        name: "notes.pad.NoteWritten".to_owned(),
        fields: object(json!({ "note_id": note })),
    }
}

/// A channel every send on fails: the peer is gone.
struct Gone;

impl Channel for Gone {
    fn send(&mut self, _: Frame) -> Result<(), ChannelError> {
        Err(ChannelError::Closed)
    }

    fn receive(&mut self, _: Duration) -> Result<Option<Frame>, ChannelError> {
        Ok(None)
    }
}

/// D3: three envelopes staged at three instants, the newest first; the oldest is the earliest
/// instant, whichever order they were staged in.
#[test]
fn the_oldest_staged_is_the_earliest_instant_not_the_first_or_last() {
    let mut source = Sender::new(
        "relay-source",
        router(&manifest().join("../spindle-capability/tests/fixtures/relay")),
    )
    .expect("relay-source is a component");
    let (near, _far) = in_process::pair();
    source.connect("relay-sink", near);
    for (position, (beat, staged_at)) in [("one", at(5)), ("two", at(1)), ("three", at(9))]
        .into_iter()
        .enumerate()
    {
        source
            .publish(position as u64 + 1, pulsed(beat), staged_at)
            .expect("staged");
    }
    assert_eq!(source.staged(), 3);
    assert_eq!(source.oldest_staged(), Some(at(1)));
}

/// D2, D3: an `at_most_once` envelope under `on_failure: retry` whose send failed waits for
/// another attempt and keeps the instant it was staged at; it is counted and is the oldest beside
/// a newer envelope still held in the outbox, and stays so across a second failed attempt.
#[test]
fn a_retry_entry_keeps_its_staging_instant_and_is_the_oldest() {
    let mut pad = Sender::new(
        "pad",
        router(&manifest().join("../spindle-cli/tests/fixtures/retried")),
    )
    .expect("pad is a component");
    pad.connect("index", Gone);
    pad.publish(1, note_written("n-1"), at(0)).expect("staged");
    pad.mark_durable(1);
    assert!(pad.flush(at(1)).is_err(), "the send fails");
    assert_eq!(pad.staged(), 1, "the envelope waits for another attempt");
    assert_eq!(pad.oldest_staged(), Some(at(0)));
    pad.publish(2, note_written("n-2"), at(10)).expect("staged");
    assert_eq!(
        pad.staged(),
        2,
        "one waits for another attempt, one in the outbox"
    );
    assert_eq!(
        pad.oldest_staged(),
        Some(at(0)),
        "the retry entry is older than the outbox"
    );
    assert!(pad.flush(at(20)).is_err(), "the send fails again");
    assert_eq!(pad.staged(), 2);
    assert_eq!(
        pad.oldest_staged(),
        Some(at(0)),
        "a second attempt keeps the instant the envelope was staged at"
    );
}
