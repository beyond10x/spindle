//! What an instance did, counted while it runs.
//!
//! Every effect of a spindle instance passes through the runtime, so the runtime counts it
//! without the specification saying a word about metrics: the caller of
//! `spindle_kernel::execute` records each command's outcome and duration ([`Sink::executed`]) and
//! its decision, the store's time left out ([`Sink::decided`]), a [`CountingStore`] each
//! committed row, its bytes and its events, and how long each load, scan and write took, the
//! channel endpoints each
//! envelope sent, delivered, redelivered or dropped, the timer each tick fired, late or
//! dropped, and the host each view read, answered or refused, its time and the rows it returned
//! ([`Sink::viewed`]).
//!
//! # The port
//!
//! Each of them holds a [`Sink`], a handle on a [`Telemetry`]. The default sink records nothing;
//! [`Counters`] is the default implementation: one atomic per counter and fixed buckets per
//! histogram, laid out once from a [`Catalogue`]. Recording is a lookup in maps built at start
//! and one atomic increment: no lock and no allocation on the command path.
//!
//! # The catalogue
//!
//! Like capabilities, the counters are derived from the compiled IR, never authored
//! ([`catalogue`]). For one component:
//!
//! | counter | one per |
//! |---|---|
//! | `command.<Command>.<outcome>` | outcome of each command it accepts |
//! | `command.<Command>.failed.<kind>` | way the kernel can fail to execute it ([`Failure`]) |
//! | `command.<Command>.duration_us` (histogram) | command it accepts |
//! | `command.<Command>.decision.duration_us` (histogram) | command it accepts: the decision, the store's time left out ([`Sink::decided`]) |
//! | `event.<Event>.appended` | event it publishes or its commands emit |
//! | `event.<Event>.append.duration_us` (histogram) | event it publishes or its commands emit: each append of it by a write without a row |
//! | `binding.<binding>.<sent\|redelivered\|dropped>` | event binding whose event it publishes |
//! | `binding.<binding>.<delivered\|dropped>` | event binding whose command it accepts |
//! | `binding.<binding>.delivery.duration_us` (histogram) | event binding whose command it accepts: each envelope from its sender to its command having run ([`Sink::delivery`]) |
//! | `timer.<binding>.<fired\|late\|dropped>` | periodic binding whose command it accepts |
//! | `binding.<binding>.tick_lag_us` (histogram) | periodic binding whose command it accepts: each tick from its deadline to its command starting ([`Sink::tick_lag`]) |
//! | `store.rows_written`, `store.bytes_written` | component owning an entity |
//! | `store.<Entity>.<read\|append>.duration_us` (histograms) | entity it owns: each load or scan, each write landed |
//! | `view.<View>.<answered\|refused>` | view whose source entity it owns: each read the host answered, or refused once the view was found ([`Sink::viewed`]) |
//! | `view.<View>.duration_us` (histogram) | view whose source entity it owns: each read, answered or refused |
//! | `view.<View>.rows_returned` | view whose source entity it owns: the rows of each answered read, a page's and not its total |
//!
//! Names use the ESS handles as they display, so a name is the name in the specification. An
//! outcome name is lower-kebab and holds no dot, so `failed.<kind>` never collides with one.
//!
//! # The transport
//!
//! An instance that starts a [`Sender`] sends one [`PROTOCOL`] frame every period (1 s by
//! default, [`ENV_TELEMETRY_PERIOD_MS`]) to the [`Endpoint`] its launcher gives it as
//! [`ENV_TELEMETRY`]: `unix:<path>` for a process, `vsock:2:<port>` for a microVM guest. A
//! [`Frame`] has the shape of `spindle.observe.Sample`: the instance id, a monotonic sequence, the
//! cumulative counters and histogram buckets, the last [`Answers`], and the instance's own
//! [`Readings`]. Counters are cumulative, so a lost frame loses no count. The sender runs on its
//! own thread and never holds up a command: with no collector, or a slow one, it drops frames and
//! counts them in the next ([`Frame::dropped_frames`]). [`FrameReader`] reads frames on a
//! collector's side and refuses a line longer than [`FRAME_LIMIT`]; the sender drops a frame that
//! long instead of sending it.
//!
//! A frame carries an optional field only where the launcher names it in
//! `SPINDLE_TELEMETRY_READS`, the fields its collector reads, so a collector of an older release,
//! which refuses a field it does not know, reads the frames it read before. With `queues` and a
//! source ([`SenderOptions::with_queues`]), each frame carries what waits in the instance
//! ([`Frame::queues`], a [`QueueReading`]; `story:deployed-queue-gauges`).
//!
//! # Spans
//!
//! A thread the ingress arms for one request ([`spans::arm`]) collects that request's steps as
//! spans: the host's commands and deliveries, and each store and view sample the counters land
//! and each external answer, under the innermost one open ([`spans`];
//! `story:request-span-tree`). An unarmed thread reads one thread-local flag per sample and does
//! nothing else.

mod catalogue;
mod counters;
#[cfg(unix)]
mod endpoint;
mod frame;
#[cfg(feature = "kernel")]
mod kernel;
mod port;
#[cfg(unix)]
mod resources;
#[cfg(unix)]
mod sender;
pub mod spans;
#[cfg(unix)]
mod sys;
#[cfg(target_os = "linux")]
pub mod vsock;
#[cfg(all(unix, not(target_os = "linux")))]
#[path = "vsock_refused.rs"]
pub mod vsock;

pub use catalogue::{Catalogue, Counter, Key, Kind, Source, catalogue};
pub use counters::{CounterValue, Counters, DURATION_BOUNDS_US, HistogramValue, Snapshot};
#[cfg(unix)]
pub use endpoint::{
    Connection, DEFAULT_PERIOD, ENV_TELEMETRY, ENV_TELEMETRY_PERIOD_MS, ENV_TELEMETRY_READS,
    Endpoint, EndpointError, MAX_UNIX_PATH, READS_QUEUES, VSOCK_HOST_CID,
};
pub use frame::{
    Answers, BindingGauge, FRAME_LIMIT, Frame, FrameReader, OutboxReading, PAYLOAD_LIMIT, PROTOCOL,
    QueueReading, RECENT_LIMIT, RecentAnswer, ResourceReading, civil_now, timestamp,
};
#[cfg(feature = "kernel")]
pub use kernel::CountingStore;
pub use port::{
    Carried, Failure, Instant, Outcome, Record, Retried, Sink, StoreOp, Telemetry, Timed, ViewRead,
};
#[cfg(unix)]
pub use resources::{READINGS_REFUSAL, Readings, read_resources};
#[cfg(unix)]
pub use sender::{Delivery, QueueSource, Sender, SenderOptions, Transmitter};
