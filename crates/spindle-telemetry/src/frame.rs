//! The `spindle-telemetry/1` frame: one `spindle.observe.Sample`, as one line of JSON.

use std::collections::VecDeque;
use std::io::{self, BufRead};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::counters::{CounterValue, HistogramValue};

/// The name of the wire format: each frame is one JSON object of the shape of
/// `spindle.observe.Sample` (`ess/domains/observe.yaml`), followed by a newline.
pub const PROTOCOL: &str = "spindle-telemetry/1";

/// The most bytes of an event payload a [`RecentAnswer`] keeps.
pub const PAYLOAD_LIMIT: usize = 1024;

/// The most answers a frame carries: [`Answers::new`] keeps at most this many.
pub const RECENT_LIMIT: usize = 16;

/// The most bytes of one frame's JSON, its newline not counted. [`FrameReader`] refuses a longer
/// line after reading at most one byte more, and a `Transmitter` drops a frame that would be
/// longer instead of sending it, so both ends hold the same limit.
///
/// It is sized from the largest frame a `Transmitter` writes for a large catalogue:
///
/// | part | at most |
/// |---|---|
/// | the fixed fields: keys, an instance id of 256 bytes, three numbers of 20 digits, `at`, the four readings | 1 KiB |
/// | one recent answer: its payload, [`PAYLOAD_LIMIT`] bytes that JSON escaping grows at most sixfold (`\u0001`), and `at`, the command, the outcome and the event names in 2 KiB | 8 KiB |
/// | [`RECENT_LIMIT`] answers | 128 KiB |
/// | one histogram: 12 bounds, 13 counts and a sum of up to 20 digits each, and keys | 640 bytes and its name |
/// | one counter: a value of up to 20 digits, and keys | 48 bytes and its name |
/// | a queue reading ([`Frame::queues`]): its keys and its outbox's two numbers | 256 bytes |
/// | one entry of it, per binding and timer: a value of up to 20 digits, and keys | 48 bytes and its name |
///
/// 1 MiB holds that with 720 histograms, 3,500 counters and a queue reading of an entry per
/// binding and timer of the catalogue below, 110, whose names are up to 64 bytes each (checked at
/// compile time below, and against a built frame in this module's tests); a catalogue
/// has two histograms per command it accepts, one per event, two per entity it owns, one per
/// view whose source entity it owns, which also has three counters (its answered reads, its
/// refused reads and the rows they returned), and one per binding and timer whose command it
/// accepts (its deliveries, its tick lag), so that is, say, 180 commands with 100 events, 50
/// entities, 40 views, 100 bindings and 10 timers: 710 of the 720. Its counters are one per
/// outcome of each command and one per way the kernel can fail to execute it, one per event, the
/// two store counters, those of each binding (what it carried, and its retries) and each timer,
/// and the three per view: with three outcomes per command, 3,192 of the 3,500. Both counts of
/// that catalogue are checked at compile time below. A frame of a larger catalogue is dropped and
/// counted by its sender, never cut.
pub const FRAME_LIMIT: usize = 1 << 20;

/// The parts of [`FRAME_LIMIT`]'s derivation, each an upper bound in bytes.
mod sizing {
    pub const FIXED: usize = 1024;
    pub const ANSWER: usize = 6 * super::PAYLOAD_LIMIT + 2048;
    pub const NAME: usize = 64;
    pub const HISTOGRAM: usize = 640 + NAME;
    pub const COUNTER: usize = 48 + NAME;
    pub const HISTOGRAMS: usize = 720;
    pub const COUNTERS: usize = 3_500;
    // A queue reading (`story:deployed-queue-gauges` D5): its fixed part, and one entry per
    // binding and timer of the example catalogue.
    pub const READING: usize = 256;
    pub const GAUGE: usize = 48 + NAME;
    // The example catalogue of the note: its commands, events, entities and views, the outcomes
    // of each command, its bindings and its timers.
    pub const COMMANDS: usize = 180;
    pub const EVENTS: usize = 100;
    pub const ENTITIES: usize = 50;
    pub const VIEWS: usize = 40;
    pub const OUTCOMES: usize = 3;
    pub const BINDINGS: usize = 100;
    pub const TIMERS: usize = 10;
}

const _: () = assert!(
    sizing::FIXED
        + RECENT_LIMIT * sizing::ANSWER
        + sizing::HISTOGRAMS * sizing::HISTOGRAM
        + sizing::COUNTERS * sizing::COUNTER
        + sizing::READING
        + (sizing::BINDINGS + sizing::TIMERS) * sizing::GAUGE
        <= FRAME_LIMIT
);

// The example catalogue's histograms: two per command, one per event, two per entity, one per
// view, and one per binding and timer (`story:binding-external-timer-durations`).
const _: () = assert!(
    2 * sizing::COMMANDS
        + sizing::EVENTS
        + 2 * sizing::ENTITIES
        + sizing::VIEWS
        + sizing::BINDINGS
        + sizing::TIMERS
        <= sizing::HISTOGRAMS
);

// The example catalogue's counters: per command its outcomes and every failure but
// `unknown_command`, per event one, the store's two, per binding what it carried and its
// retries, per timer what it did, and per view its answered and refused reads and its rows.
const EXAMPLE_COUNTERS: usize = sizing::COMMANDS
    * (sizing::OUTCOMES + crate::Failure::ALL.len() - 1)
    + sizing::EVENTS
    + 2
    + sizing::BINDINGS * (crate::Carried::ALL.len() + crate::Retried::ALL.len())
    + sizing::TIMERS * crate::Timed::ALL.len()
    + sizing::VIEWS * (crate::ViewRead::ALL.len() + 1);
const _: () = assert!(EXAMPLE_COUNTERS == 3_192 && EXAMPLE_COUNTERS <= sizing::COUNTERS);

/// One sample of one instance: `spindle.observe.Sample`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    /// `spindle.placement.InstanceId`.
    pub instance_id: String,
    /// Monotonic per instance, starting at 0; a dropped frame uses its number too.
    pub sequence: u64,
    /// When the frame was taken, RFC 3339 in UTC.
    pub at: String,
    /// The sampling period, in milliseconds.
    pub period_ms: u64,
    /// The cumulative counters.
    pub counters: Vec<CounterValue>,
    /// The cumulative histogram buckets.
    pub histograms: Vec<HistogramValue>,
    /// The last command answers, newest first.
    pub recent: Vec<RecentAnswer>,
    /// The instance's own resource readings.
    pub resources: ResourceReading,
    /// Frames dropped since launch: not written whole to the socket within one period.
    pub dropped_frames: u64,
    /// What waits in the instance, read on its clock when the frame was taken
    /// (`story:deployed-queue-gauges`). Sent only to a collector whose launcher named `queues` in
    /// `SPINDLE_TELEMETRY_READS`, so a collector of an older release, which refuses a field it
    /// does not know, reads the frames it read before; absent from an older instance's frames.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queues: Option<QueueReading>,
}

/// What waits in one instance: `spindle.observe.QueueReading`. Each entry is listed from the first
/// reading that finds it above 0, then in every reading, at 0 too.
///
/// Unlike the frame around it, it and the readings in it ignore a key they do not know: a
/// collector reads them only where its launcher asked for them (`SPINDLE_TELEMETRY_READS`), so
/// one of this release keeps reading the frames of a later release that adds a key, without the
/// key, and does not close the connection over it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueReading {
    /// The envelopes the instance staged and has not sent; `None` until one waited.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outbox: Option<OutboxReading>,
    /// Per `at_least_once` binding the instance publishes, its envelopes sent and not yet
    /// acknowledged.
    pub unacknowledged: Vec<BindingGauge>,
    /// Per periodic binding whose command the instance accepts, 1 while a tick is pending, else 0.
    pub pending_ticks: Vec<BindingGauge>,
}

/// The envelopes one instance staged and has not sent: `spindle.observe.OutboxReading`. Each of
/// its two values is listed on its own, as a served run lists each series
/// (`story:queue-families` D5): the envelopes from the first reading that finds one, the age
/// from the first that finds it above 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboxReading {
    /// How many.
    pub envelopes: u64,
    /// The instance's civil time less the instant the oldest was staged, in microseconds; 0 when
    /// none waits. `None` until a reading found it above 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oldest_age_us: Option<u64>,
}

/// One binding's value in a [`QueueReading`]: `spindle.observe.BindingGauge`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BindingGauge {
    /// The binding id.
    pub binding: String,
    /// Its value.
    pub value: u64,
}

/// One command an instance executed: `spindle.observe.RecentAnswer`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecentAnswer {
    /// When, RFC 3339 in UTC.
    pub at: String,
    /// The command.
    pub command: String,
    /// Its outcome.
    pub outcome: String,
    /// The events it appended.
    pub events: Vec<String>,
    /// The first event's payload as JSON, at most [`PAYLOAD_LIMIT`] bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<String>,
}

/// What an instance reads of its own resources: `spindle.observe.ResourceReading`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceReading {
    /// CPU time used.
    pub cpu_seconds: f64,
    /// Memory in use.
    pub memory_bytes: u64,
    /// CPU time against the request; the instance does not know its request, so it sends none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_share: Option<f64>,
    /// Memory against the request; none, as for `cpu_share`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_share: Option<f64>,
}

/// Reads frames, one per line, from a collector's side of a connection.
///
/// A line longer than [`FRAME_LIMIT`] is refused once one byte past the limit is read: the reader
/// holds at most the limit and one byte, beside what the `BufRead` it reads holds.
#[derive(Debug)]
pub struct FrameReader<R> {
    reader: R,
    line: Vec<u8>,
}

impl<R: BufRead> FrameReader<R> {
    /// Frames from `reader`.
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            line: Vec::new(),
        }
    }

    /// The next frame; `None` at the end of the stream. A line longer than [`FRAME_LIMIT`] is
    /// [`io::ErrorKind::InvalidData`], as is one that is not a frame.
    pub fn next_frame(&mut self) -> io::Result<Option<Frame>> {
        self.line.clear();
        loop {
            let available = match self.reader.fill_buf() {
                Ok(available) => available,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };
            if available.is_empty() {
                break;
            }
            let room = FRAME_LIMIT + 1 - self.line.len();
            let window = &available[..available.len().min(room)];
            let (taken, ended) = match window.iter().position(|byte| *byte == b'\n') {
                Some(newline) => (newline + 1, true),
                None => (window.len(), false),
            };
            reserve_within(&mut self.line, taken);
            self.line.extend_from_slice(&window[..taken]);
            self.reader.consume(taken);
            if ended {
                break;
            }
            if self.line.len() > FRAME_LIMIT {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("a frame longer than {FRAME_LIMIT} bytes"),
                ));
            }
        }
        if self.line.is_empty() {
            return Ok(None);
        }
        serde_json::from_slice(&self.line)
            .map(Some)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }
}

/// Makes room in `line` for `more` bytes, doubling its capacity as `Vec` does but never past
/// [`FRAME_LIMIT`] and one byte.
fn reserve_within(line: &mut Vec<u8>, more: usize) {
    let needed = line.len() + more;
    if needed > line.capacity() {
        let target = needed.max(line.capacity() * 2).min(FRAME_LIMIT + 1);
        line.reserve_exact(target - line.len());
    }
}

/// The last answers of an instance, for its frames.
///
/// Recording takes the lock only if nobody holds it: an answer recorded while a frame is being
/// taken is not kept, and the command never waits.
#[derive(Debug)]
pub struct Answers {
    capacity: usize,
    answers: Mutex<VecDeque<RecentAnswer>>,
}

impl Answers {
    /// Keeps the last `capacity` answers, at most [`RECENT_LIMIT`].
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.min(RECENT_LIMIT);
        Self {
            capacity,
            answers: Mutex::new(VecDeque::with_capacity(capacity)),
        }
    }

    /// Records one answer now; its payload is cut to [`PAYLOAD_LIMIT`] bytes at a character
    /// boundary. Returns whether it was kept.
    pub fn record(
        &self,
        command: &str,
        outcome: &str,
        events: &[&str],
        payload: Option<&str>,
    ) -> bool {
        if self.capacity == 0 {
            return false;
        }
        let Ok(mut answers) = self.answers.try_lock() else {
            return false;
        };
        if answers.len() == self.capacity {
            answers.pop_back();
        }
        answers.push_front(RecentAnswer {
            at: timestamp(civil_now()),
            command: command.to_owned(),
            outcome: outcome.to_owned(),
            events: events.iter().map(|event| (*event).to_owned()).collect(),
            payload: payload.map(|payload| truncate(payload, PAYLOAD_LIMIT).to_owned()),
        });
        true
    }

    /// The kept answers, newest first.
    pub fn recent(&self) -> Vec<RecentAnswer> {
        self.answers
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .iter()
            .cloned()
            .collect()
    }
}

fn truncate(text: &str, limit: usize) -> &str {
    if text.len() <= limit {
        return text;
    }
    let mut end = limit;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// The current civil time: the operating system's, or on `wasm32-unknown-unknown`, where the
/// standard library has no clock, the browser's `Date.now()` (through `web-time`).
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub fn civil_now() -> SystemTime {
    SystemTime::now()
}

/// The current civil time: the operating system's, or on `wasm32-unknown-unknown`, where the
/// standard library has no clock, the browser's `Date.now()` (through `web-time`).
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub fn civil_now() -> SystemTime {
    let since = web_time::SystemTime::now()
        .duration_since(web_time::SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    UNIX_EPOCH + since
}

/// `at` as RFC 3339 in UTC with milliseconds: `2026-11-04T21:01:02.345Z`.
pub fn timestamp(at: SystemTime) -> String {
    let since = at.duration_since(UNIX_EPOCH).unwrap_or_default();
    let seconds = since.as_secs();
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    let (year, month, day) = civil(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60,
        since.subsec_millis()
    )
}

/// The proleptic Gregorian date `days` after 1970-01-01.
fn civil(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let day_of_era = z % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_timestamp_is_rfc_3339_in_utc() {
        assert_eq!(timestamp(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
        let at = UNIX_EPOCH + Duration::from_millis(1_793_833_262_345);
        assert_eq!(timestamp(at), "2026-11-04T23:01:02.345Z");
        let leap = UNIX_EPOCH + Duration::from_secs(951_782_400);
        assert_eq!(timestamp(leap), "2000-02-29T00:00:00.000Z");
    }

    #[test]
    fn answers_keep_the_newest_and_cut_payloads() {
        let answers = Answers::new(2);
        let long = "é".repeat(PAYLOAD_LIMIT);
        assert!(answers.record("a.A", "ok", &[], None));
        assert!(answers.record("a.B", "ok", &["a.Bed"], Some(&long)));
        assert!(answers.record("a.C", "ok", &[], None));
        let recent = answers.recent();
        assert_eq!(
            recent
                .iter()
                .map(|answer| answer.command.as_str())
                .collect::<Vec<_>>(),
            ["a.C", "a.B"]
        );
        let payload = recent[1].payload.as_deref().expect("a payload");
        assert!(payload.len() <= PAYLOAD_LIMIT && payload.len() > PAYLOAD_LIMIT - 2);
    }

    #[test]
    fn answers_keep_at_most_the_recent_limit() {
        let answers = Answers::new(RECENT_LIMIT + 5);
        for _ in 0..RECENT_LIMIT * 2 {
            assert!(answers.record("a.A", "ok", &[], None));
        }
        assert_eq!(answers.recent().len(), RECENT_LIMIT);
    }

    fn reading() -> ResourceReading {
        ResourceReading {
            cpu_seconds: 0.0,
            memory_bytes: 0,
            cpu_share: None,
            memory_share: None,
        }
    }

    /// A frame whose JSON is exactly `bytes` long.
    fn frame_of(bytes: usize) -> Vec<u8> {
        let mut frame = Frame {
            instance_id: String::new(),
            sequence: 0,
            at: timestamp(UNIX_EPOCH),
            period_ms: 1000,
            counters: Vec::new(),
            histograms: Vec::new(),
            recent: Vec::new(),
            resources: reading(),
            dropped_frames: 0,
            queues: None,
        };
        let empty = serde_json::to_vec(&frame).expect("a frame").len();
        frame.instance_id = "x".repeat(bytes - empty);
        let line = serde_json::to_vec(&frame).expect("a frame");
        assert_eq!(line.len(), bytes);
        line
    }

    #[test]
    fn a_frame_of_the_limit_is_read_and_one_byte_more_is_refused() {
        let mut at_limit = frame_of(FRAME_LIMIT);
        at_limit.push(b'\n');
        let mut over = frame_of(FRAME_LIMIT + 1);
        over.push(b'\n');
        let mut stream = at_limit.clone();
        stream.extend_from_slice(&over);
        stream.extend_from_slice(&at_limit);
        let mut reader = FrameReader::new(io::BufReader::new(stream.as_slice()));
        let first = reader.next_frame().expect("a frame of the limit is read");
        assert!(first.is_some(), "a frame of the limit is read");
        match reader.next_frame() {
            Err(error) => assert_eq!(error.kind(), io::ErrorKind::InvalidData),
            Ok(frame) => panic!(
                "a frame one byte over the limit was read: {:?} bytes of instance id",
                frame.map(|frame| frame.instance_id.len())
            ),
        }
    }

    /// The bytes of `value` as JSON.
    fn bytes<T: Serialize>(value: &T) -> usize {
        serde_json::to_vec(value).expect("serialises").len()
    }

    #[test]
    fn the_frame_limit_holds_the_largest_frame_it_was_sized_for() {
        let name = |prefix: &str, index: usize| {
            let name = format!("{prefix}.{index}.");
            format!("{name}{}", "n".repeat(sizing::NAME - name.len()))
        };
        let answer = RecentAnswer {
            at: timestamp(UNIX_EPOCH),
            command: "c".repeat(512),
            outcome: "o".repeat(256),
            events: (0..8).map(|_| "e".repeat(100)).collect(),
            payload: Some("\u{1}".repeat(PAYLOAD_LIMIT)),
        };
        let gauge = |prefix: &str, index: usize| BindingGauge {
            binding: name(prefix, index),
            value: u64::MAX,
        };
        let outbox = OutboxReading {
            envelopes: u64::MAX,
            oldest_age_us: Some(u64::MAX),
        };
        let frame = Frame {
            instance_id: "i".repeat(256),
            sequence: u64::MAX,
            at: timestamp(UNIX_EPOCH),
            period_ms: u64::MAX,
            counters: (0..sizing::COUNTERS)
                .map(|index| CounterValue {
                    name: name("counter", index),
                    value: u64::MAX,
                })
                .collect(),
            histograms: (0..sizing::HISTOGRAMS)
                .map(|index| HistogramValue {
                    name: name("histogram", index),
                    bounds: crate::counters::DURATION_BOUNDS_US.to_vec(),
                    counts: vec![u64::MAX; crate::counters::DURATION_BOUNDS_US.len() + 1],
                    sum_us: u64::MAX,
                })
                .collect(),
            recent: vec![answer.clone(); RECENT_LIMIT],
            resources: ResourceReading {
                cpu_seconds: -1.234_567_890_123_456_7e-300,
                memory_bytes: u64::MAX,
                cpu_share: Some(-1.234_567_890_123_456_7e-300),
                memory_share: Some(-1.234_567_890_123_456_7e-300),
            },
            dropped_frames: u64::MAX,
            queues: Some(QueueReading {
                outbox: Some(outbox),
                unacknowledged: (0..sizing::BINDINGS)
                    .map(|index| gauge("binding", index))
                    .collect(),
                pending_ticks: (0..sizing::TIMERS)
                    .map(|index| gauge("timer", index))
                    .collect(),
            }),
        };
        assert!(
            bytes(&answer) <= sizing::ANSWER,
            "an answer: {}",
            bytes(&answer)
        );
        let histogram = bytes(&frame.histograms[0]);
        assert!(histogram <= sizing::HISTOGRAM, "a histogram: {histogram}");
        let counter = bytes(&frame.counters[0]);
        assert!(counter <= sizing::COUNTER, "a counter: {counter}");
        // An entry with the comma before it, and the reading's own keys, outbox and `"queues":`.
        let entry = bytes(&gauge("binding", 0)) + 1;
        assert!(entry <= sizing::GAUGE, "a queue entry: {entry}");
        let fixed = bytes(&QueueReading {
            outbox: Some(outbox),
            unacknowledged: Vec::new(),
            pending_ticks: Vec::new(),
        }) + r#","queues":"#.len();
        assert!(fixed <= sizing::READING, "a reading's fixed part: {fixed}");
        let whole = bytes(&frame);
        assert!(
            whole <= FRAME_LIMIT,
            "the frame the limit was sized for is {whole} bytes, over {FRAME_LIMIT}"
        );
    }
}
