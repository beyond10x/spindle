//! The reserved prefix `/__spindle/`, the request log answered under it
//! (`GET /__spindle/requests`, a `spindle.observe.RequestLog`), the metrics
//! (`GET /__spindle/metrics`, [`metrics`]) and the topology (`GET /__spindle/topology`,
//! [`topology`]).
//!
//! A surface records requests only where it was made [`Surface::observing`](crate::Surface::observing):
//! it then holds a [`Recorder`], a ring of the last requests and the totals per [`Class`] since
//! the run started, the requests counted by method, route, operation, kind, class and status
//! class, their durations, and the resets of the run's stores. The listener records every request
//! it answers outside the prefix, timed on its own thread from the head read to the answer handed
//! back; a request under the prefix is neither recorded nor counted. The transport-free
//! [`route`](crate::route) reads no request clock, so it records nothing; it answers the prefix
//! as the listener does. A metrics scrape is timed where the crate is built with its listener
//! ([`clock`]), never in the browser's build.
//!
//! A record keeps a bounded reason ([`reason`]): the answer's `refused` text with every value in
//! it written `…`, at most [`REASON_MOST`] bytes, so a refused value is never recorded. Each
//! unmet binding input it lists keeps its reason bounded the same way ([`UnmetInput::of`]), and
//! each refused bound command it lists names the outcome and error, or the kernel's error kind,
//! and no value of the error's fields ([`RefusedBound`]). A record keeps the route template a
//! request resolved to as its path, and of a request no route serves the first segment only, so
//! it holds no resource identifier from a path ([`kept_path`]).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use ess_gen::http::NOT_GRANTED;
use serde_json::{Map, Value, json};
use spindle_host::{Cause, Failed, RefusedCommand};
use spindle_telemetry::DURATION_BOUNDS_US;
use spindle_telemetry::spans::Taken;

use crate::answer::{Answer, NO_INPUT_FIELD};
use crate::router::Response;
use crate::surface::NO_FIELD_NAMED;

pub(crate) mod metrics;
pub(crate) mod topology;
#[cfg(feature = "listener")]
pub(crate) mod traces;

/// The first path segment every route of spindle's own is under, and no specification route is.
pub const RESERVED_SEGMENT: &str = "__spindle";

/// The paths a platform's probes ask, each answered as the probe it aliases: the paths
/// cloudspec's `ess_runtime` contract names (`story:probes-answer-without-a-caller`, D3). No
/// specification route is served at either.
pub(crate) const PROBE_ALIASES: [(&str, Reserved); 2] =
    [("/livez", Reserved::Live), ("/readyz", Reserved::Ready)];

/// Whether the first segment of `path`, percent-decoded, is [`RESERVED_SEGMENT`].
pub(crate) fn under_prefix(path: &str) -> bool {
    path.strip_prefix('/')
        .and_then(|path| path.split('/').next())
        .and_then(crate::surface::decoded)
        .as_deref()
        == Some(RESERVED_SEGMENT)
}

/// How many requests a recorder keeps by default.
pub const REQUESTS_DEFAULT: usize = 256;

/// The most requests a recorder keeps.
pub const REQUESTS_MOST: usize = 10_000;

/// The format of the request log.
const FORMAT: &str = "spindle-requests/1";

/// The most bytes of a record's reason (`spindle.observe.RequestRecord.reason`).
pub(crate) const REASON_MOST: usize = 512;

/// The most bytes of a record's path (`spindle.observe.RequestRecord.path`).
pub(crate) const PATH_MOST: usize = 2_048;

/// The longest name in backticks a reason keeps; a longer one is written `…`.
const NAME_MOST: usize = 64;

/// What a reason writes in place of a value.
const ELIDED: &str = "…";

/// The media type of the observe panel's page, `GET /__spindle/ui`.
pub const PANEL_MEDIA: &str = "text/html; charset=utf-8";

/// The `Content-Security-Policy` of the observe panel's page: its own inline script and style
/// run, it reads only its own origin, and it loads nothing else. It names no `frame-ancestors`,
/// and no `X-Frame-Options` is sent, so any page may frame it.
pub const PANEL_POLICY: &str = "default-src 'none'; script-src 'unsafe-inline'; \
     style-src 'unsafe-inline'; img-src data:; connect-src 'self'; base-uri 'none'; \
     form-action 'none'";

/// Where the observe panel's page is built, as a `503` without it names it.
const PANEL_BUILT: &str = "ui/dist-panel/panel.html";

/// A route under the reserved prefix: the epic lays out four, the metrics' families add one and
/// a served run's health adds three, two of them also at an alias outside it (`/livez`,
/// `/readyz`); every other path under it is [`Reserved::Other`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reserved {
    /// `/__spindle/seed`: the state of the run's seed, a `spindle.observe.SeedState`, answered
    /// with or without a recorder ([`crate::SeedState`]).
    Seed,
    /// `/__spindle/ready`, and its alias `/readyz`: `200` once the run's seed has ended and until
    /// the run stops, `503` otherwise, a `spindle.observe.Readiness`, answered with or without a
    /// recorder.
    Ready,
    /// `/__spindle/live`, and its alias `/livez`: `200` while the host's thread holds a request it
    /// took or asks for requests within the listener's bound, `503` once it has done neither, a
    /// `spindle.observe.Liveness`, answered with or without a recorder
    /// ([`crate::Listener::live_within`]).
    Live,
    /// `/__spindle/requests`: the request log.
    Requests,
    /// `/__spindle/metrics`: the metrics, as the Prometheus text format ([`metrics`]).
    Metrics,
    /// `/__spindle/metrics/families`: every family the metrics expose, a
    /// `spindle.observe.MetricFamilies` ([`metrics::families`]).
    Families,
    /// `/__spindle/ui`, the observe panel ([`crate::Surface::with_panel`]), and every path under
    /// it, which answers `404`.
    Ui,
    /// `/__spindle/topology`: the topology, a `spindle.observe.Topology` ([`topology`]).
    Topology,
    /// `/__spindle/traces/{trace_id}`: the trace of a request the request log still holds, a
    /// `spindle.observe.Trace`, on a recorder that traces ([`crate::Surface::tracing`]); `404`
    /// on one that does not, whatever the method.
    Trace,
    /// Any other path under the prefix: `404`.
    Other,
}

impl Reserved {
    /// The reserved route `path` (without its query string) is for, where its first segment,
    /// percent-decoded, is [`RESERVED_SEGMENT`], or where its one segment, percent-decoded, is
    /// a probe's alias: `/livez` is [`Reserved::Live`] and `/readyz` [`Reserved::Ready`], but
    /// not `/livez/`, `/livez/x` or `/LIVEZ`; `None` for every other path.
    pub fn of(path: &str) -> Option<Self> {
        let mut segments = path.strip_prefix('/')?.split('/');
        let first = crate::surface::decoded(segments.next()?);
        let rest = segments.collect::<Vec<_>>();
        if rest.is_empty()
            && let Some((_, probe)) = PROBE_ALIASES
                .iter()
                .find(|(alias, _)| first.as_deref() == alias.strip_prefix('/'))
        {
            return Some(*probe);
        }
        if !under_prefix(path) {
            return None;
        }
        Some(match rest.as_slice() {
            ["requests"] => Self::Requests,
            ["metrics"] => Self::Metrics,
            ["metrics", "families"] => Self::Families,
            ["topology"] => Self::Topology,
            ["traces", _] => Self::Trace,
            ["seed"] => Self::Seed,
            ["ready"] => Self::Ready,
            ["live"] => Self::Live,
            ["ui", ..] => Self::Ui,
            _ => Self::Other,
        })
    }
}

/// How a served run answered one request (`spindle.observe.RequestClass`); the class follows who
/// answered, not the status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// The model answered it: an outcome the command declares, whatever status the route gives
    /// it, or the view's rows.
    Served,
    /// The ingress refused it `4xx` before the model answered, other than [`Class::NotGranted`].
    Refused,
    /// `403` "not granted": no grant admits the actor.
    NotGranted,
    /// Spindle's own `501`: an operation or outcome this ingress, the kernel or the host does not
    /// serve.
    NotServed,
    /// A `5xx` spindle itself answered, other than that `501`.
    Failed,
    /// No route has the path, or not under that method.
    Unrouted,
}

impl Class {
    /// Every class, in the order the totals list them.
    pub const ALL: [Self; 6] = [
        Self::Served,
        Self::Refused,
        Self::NotGranted,
        Self::NotServed,
        Self::Failed,
        Self::Unrouted,
    ];

    /// The class of an answer with `status` and the `refused` text `refused`, answered `by`.
    pub fn of(status: u16, refused: Option<&str>, by: By) -> Self {
        match by {
            By::Model => Self::Served,
            By::Unrouted => Self::Unrouted,
            By::Ingress => match status {
                403 if refused == Some(NOT_GRANTED) => Self::NotGranted,
                501 => Self::NotServed,
                400..=499 => Self::Refused,
                500..=599 => Self::Failed,
                _ => Self::Served,
            },
        }
    }

    /// Its name on the wire, as `?class=` takes it: `not-granted`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Served => "served",
            Self::Refused => "refused",
            Self::NotGranted => "not-granted",
            Self::NotServed => "not-served",
            Self::Failed => "failed",
            Self::Unrouted => "unrouted",
        }
    }

    /// Its key among the totals: `not_granted`.
    fn total(self) -> &'static str {
        match self {
            Self::NotGranted => "not_granted",
            Self::NotServed => "not_served",
            other => other.name(),
        }
    }

    fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|class| *class == self)
            .unwrap_or_default()
    }

    fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|class| class.name() == name)
    }
}

impl fmt::Display for Class {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

/// Who answered a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// The model, with an outcome the command declares or the view's rows.
    Model,
    /// The ingress, before or instead of the model: a refusal, a `501`, a console route.
    Ingress,
    /// The router, finding no route for the path or the method.
    Unrouted,
}

/// What answered one external cause of a served command (`spindle.observe.AnswerSource`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnswerSource {
    /// The decision table of the last reset's world.
    World,
    /// The decisions file, `--decisions`.
    File,
    /// The default branch `--answer-default` takes.
    Default,
    /// The HTTP call the environment binds the cause to (`[http.<name>]`).
    Call,
    /// Nothing did, or the cause's HTTP call failed, and the command answered `501`.
    Unanswered,
}

impl AnswerSource {
    /// Its name on the wire: `unanswered`.
    pub fn name(self) -> &'static str {
        match self {
            Self::World => "world",
            Self::File => "file",
            Self::Default => "default",
            Self::Call => "call",
            Self::Unanswered => "unanswered",
        }
    }
}

impl fmt::Display for AnswerSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

/// What a run's seed counted (`story:seed-at-start`): every entry taken from the file, `sent`, is
/// then counted once as `applied`, `already_there` or `refused`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeedCounts {
    /// Entries taken from the file, in its order.
    pub sent: u64,
    /// Entries whose outcome took effect.
    pub applied: u64,
    /// Entries answered by an outcome declared `existing_instance:`, or whose request id an
    /// earlier entry carried.
    pub already_there: u64,
    /// Entries refused for any other reason.
    pub refused: u64,
}

/// One external cause a command asked about, and what answered it
/// (`spindle.observe.ExternalAnswer`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalAnswer {
    /// The command that asked, by qualified name: the `command` label it is counted by.
    pub command: String,
    /// The outcome whose cause was asked about.
    pub outcome: String,
    /// Whether the cause holds; `None` when nothing answered it.
    pub holds: Option<bool>,
    /// What answered it.
    pub source: AnswerSource,
}

impl ExternalAnswer {
    fn json(&self) -> Value {
        let mut answer = Map::new();
        answer.insert("command".to_owned(), json!(self.command));
        answer.insert("outcome".to_owned(), json!(self.outcome));
        if let Some(holds) = self.holds {
            answer.insert("holds".to_owned(), json!(holds));
        }
        answer.insert("source".to_owned(), json!(self.source.name()));
        Value::Object(answer)
    }
}

/// One event binding whose input the event did not fill, or whose payload condition decided
/// Unknown, so its command was not invoked
/// (`spindle.observe.UnmetInput`, `docs/design/spindle.md` § 11, unmet binding input).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnmetInput {
    binding: String,
    component: String,
    command: String,
    reason: String,
}

impl UnmetInput {
    /// The unmet input `failed` reports, if it is one: a binding's command that was never sent,
    /// zero attempts ([`spindle_host::Failed::attempts`]). Its reason is the host's with every
    /// value in it elided and cut to [`REASON_MOST`] bytes ([`reason`]), as a record's is: the
    /// value the event carried is never recorded.
    pub(crate) fn of(failed: &Failed) -> Option<Self> {
        match &failed.cause {
            Cause::Delivered { binding } if failed.attempts == 0 => Some(Self {
                binding: binding.clone(),
                component: failed.component.clone(),
                command: failed.command.clone(),
                reason: reason(&failed.error),
            }),
            _ => None,
        }
    }

    fn json(&self) -> Value {
        json!({
            "binding": self.binding,
            "component": self.component,
            "command": self.command,
            "reason": self.reason,
        })
    }
}

/// Why a bound command was refused: the refusing outcome the model selected, with the error it
/// declares, or the kind of error the kernel answered where it selected none, and whether its
/// store could not say whether the last attempt's commit landed ([`Failed::unknown`]), so the
/// command may have been written (`story:refused-bound-marks-an-unknown-commit`).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Refusal {
    Declared { outcome: String, error: String },
    Rejected { kind: &'static str, unknown: bool },
}

/// One command an event binding invoked that was refused, on its last attempt: by an outcome that
/// declares an error, or by the kernel, which ran no outcome
/// (`spindle.observe.RefusedBound`, `docs/design/spindle.md` § 11, refused bound command). It
/// names the error, never a value of its fields, and is marked `"committed": "unknown"` where the
/// kernel's rejection is a commit whose outcome its store could not say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RefusedBound {
    binding: String,
    component: String,
    command: String,
    caused_by: Option<String>,
    refusal: Refusal,
    attempts: u32,
}

impl RefusedBound {
    /// The refused bound command `refused` reports, if an event binding invoked it.
    pub(crate) fn refused(refused: &RefusedCommand) -> Option<Self> {
        match &refused.cause {
            Cause::Delivered { binding } => Some(Self {
                binding: binding.clone(),
                component: refused.component.clone(),
                command: refused.command.clone(),
                caused_by: refused.caused_by.clone(),
                refusal: Refusal::Declared {
                    outcome: refused.outcome.clone(),
                    error: refused.error.name.clone(),
                },
                attempts: refused.attempts,
            }),
            _ => None,
        }
    }

    /// The bound command the kernel rejected that `failed` reports, if it is one: one an event
    /// binding invoked, at least once, and whose last attempt the kernel answered with an error
    /// ([`Failed::kind`]). An unmet input, which no attempt ran, is not one ([`UnmetInput::of`]).
    pub(crate) fn rejected(failed: &Failed) -> Option<Self> {
        match (&failed.cause, failed.kind) {
            (Cause::Delivered { binding }, Some(kind)) if failed.attempts > 0 => Some(Self {
                binding: binding.clone(),
                component: failed.component.clone(),
                command: failed.command.clone(),
                caused_by: failed.caused_by.clone(),
                refusal: Refusal::Rejected {
                    kind,
                    unknown: failed.unknown,
                },
                attempts: failed.attempts,
            }),
            _ => None,
        }
    }

    /// The labels it is counted by in `spindle_bound_refusals_total`: the binding, the command,
    /// and the refusing outcome or the kernel's error kind.
    fn series(&self) -> [String; 3] {
        let refusal = match &self.refusal {
            Refusal::Declared { outcome, .. } => outcome.clone(),
            Refusal::Rejected { kind, .. } => (*kind).to_owned(),
        };
        [self.binding.clone(), self.command.clone(), refusal]
    }

    fn json(&self) -> Value {
        let mut entry = Map::new();
        entry.insert("binding".to_owned(), json!(self.binding));
        entry.insert("component".to_owned(), json!(self.component));
        entry.insert("command".to_owned(), json!(self.command));
        if let Some(caused_by) = &self.caused_by {
            entry.insert("caused_by".to_owned(), json!(caused_by));
        }
        match &self.refusal {
            Refusal::Declared { outcome, error } => {
                entry.insert("outcome".to_owned(), json!(outcome));
                entry.insert("error".to_owned(), json!(error));
            }
            Refusal::Rejected { kind, unknown } => {
                entry.insert("kind".to_owned(), json!(kind));
                if *unknown {
                    entry.insert("committed".to_owned(), json!("unknown"));
                }
            }
        }
        entry.insert("attempts".to_owned(), json!(self.attempts));
        Value::Object(entry)
    }
}

/// What the model answered a request with, beside its status and body: who answered, the outcome
/// it selected, the events it published, every external cause asked while it was answered, every
/// event binding whose input was unmet on the way and every command a binding invoked on the way
/// that was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Answered {
    pub(crate) by: By,
    pub(crate) outcome: Option<String>,
    pub(crate) events: Vec<String>,
    pub(crate) externals: Vec<ExternalAnswer>,
    pub(crate) unmet: Vec<UnmetInput>,
    pub(crate) refused_bound: Vec<RefusedBound>,
    /// The spans the thread that answered it collected, where the recorder traces
    /// ([`spindle_telemetry::spans`]).
    pub(crate) spans: Option<Taken>,
}

impl Answered {
    /// Answered by the ingress, with no outcome and no event.
    pub(crate) fn ingress() -> Self {
        Self {
            by: By::Ingress,
            outcome: None,
            events: Vec::new(),
            externals: Vec::new(),
            unmet: Vec::new(),
            refused_bound: Vec::new(),
            spans: None,
        }
    }

    /// Answered by the model with `outcome`, publishing `events`.
    pub(crate) fn model(outcome: Option<String>, events: Vec<String>) -> Self {
        Self {
            by: By::Model,
            outcome,
            events,
            externals: Vec::new(),
            unmet: Vec::new(),
            refused_bound: Vec::new(),
            spans: None,
        }
    }

    /// Who answered `answer`, read from it alone: the ingress where it carries a `refused` text,
    /// the model otherwise.
    pub(crate) fn of(answer: &Answer) -> Self {
        let refused = answer
            .body
            .as_ref()
            .is_some_and(|body| body.get("refused").is_some_and(Value::is_string));
        if refused {
            Self::ingress()
        } else {
            Self::model(None, Vec::new())
        }
    }
}

/// What a request asked for: its path and its query string (after the `?`, without the token a
/// guarded listener reads), both still percent-encoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target<'a> {
    pub(crate) path: &'a str,
    pub(crate) query: &'a str,
}

/// What a request was for, and how it was answered, as one record keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Note {
    pub(crate) route: Option<String>,
    pub(crate) operation: Option<String>,
    /// The domain that declares the command or view the request routed to; `None` for a request
    /// to the console and for one no route was found for, which name nothing of the model.
    pub(crate) domain: Option<String>,
    pub(crate) kind: Option<&'static str>,
    pub(crate) answered: Answered,
}

impl Note {
    /// A request no route was found for.
    pub(crate) fn unrouted(by: By) -> Self {
        Self {
            route: None,
            operation: None,
            domain: None,
            kind: None,
            answered: Answered {
                by,
                ..Answered::ingress()
            },
        }
    }
}

/// One request as the log lists it (`spindle.observe.RequestRecord`).
#[derive(Debug, Clone)]
struct Record {
    sequence: u64,
    at: SystemTime,
    method: String,
    path: String,
    /// A console request's query string, as [`recorded_query`] keeps it.
    query: Option<String>,
    route: Option<String>,
    operation: Option<String>,
    kind: Option<&'static str>,
    status: u16,
    class: Class,
    outcome: Option<String>,
    reason: Option<String>,
    duration: Duration,
    events: Vec<String>,
    externals: Vec<ExternalAnswer>,
    unmet: Vec<UnmetInput>,
    refused_bound: Vec<RefusedBound>,
    /// The id of its trace, kept as long as the record, where the recorder traces.
    trace_id: Option<String>,
}

impl Record {
    fn json(&self) -> Value {
        let mut record = Map::new();
        record.insert("sequence".to_owned(), json!(self.sequence));
        record.insert(
            "at".to_owned(),
            json!(spindle_telemetry::timestamp(self.at)),
        );
        record.insert("method".to_owned(), json!(self.method));
        record.insert("path".to_owned(), json!(self.path));
        let optional = [
            ("query", self.query.as_deref()),
            ("route", self.route.as_deref()),
            ("operation", self.operation.as_deref()),
            ("kind", self.kind),
        ];
        for (key, value) in optional {
            if let Some(value) = value {
                record.insert(key.to_owned(), json!(value));
            }
        }
        record.insert("status".to_owned(), json!(self.status));
        record.insert("class".to_owned(), json!(self.class.name()));
        let optional = [
            ("outcome", self.outcome.as_deref()),
            ("reason", self.reason.as_deref()),
        ];
        for (key, value) in optional {
            if let Some(value) = value {
                record.insert(key.to_owned(), json!(value));
            }
        }
        record.insert(
            "duration_us".to_owned(),
            json!(u64::try_from(self.duration.as_micros()).unwrap_or(u64::MAX)),
        );
        record.insert("events".to_owned(), json!(self.events));
        record.insert(
            "externals".to_owned(),
            Value::Array(self.externals.iter().map(ExternalAnswer::json).collect()),
        );
        record.insert(
            "unmet".to_owned(),
            Value::Array(self.unmet.iter().map(UnmetInput::json).collect()),
        );
        record.insert(
            "refused_bound".to_owned(),
            Value::Array(self.refused_bound.iter().map(RefusedBound::json).collect()),
        );
        if let Some(trace_id) = &self.trace_id {
            record.insert("trace_id".to_owned(), json!(trace_id));
        }
        Value::Object(record)
    }
}

#[derive(Debug)]
struct Ring {
    capacity: usize,
    recorded: u64,
    totals: [u64; 6],
    records: VecDeque<Record>,
    /// Every request recorded, by its labels ([`Series`]).
    requests: BTreeMap<Series, u64>,
    /// The durations of every request recorded, by their labels ([`Timing`], [`Timed`]).
    durations: BTreeMap<Timing, Timed>,
    /// How long the last metrics scrape took, in microseconds; `None` before the first.
    scraped_us: Option<u64>,
    /// Every entity a scrape found holding a row: its row count is written from then on.
    rows_seen: BTreeSet<String>,
    /// Every queue series a scrape found non-zero, by its family and labels: written from then
    /// on ([`Recorder::observed_queues`]).
    queues_seen: BTreeSet<String>,
    /// Resets of the run's stores through `POST /api/reset`.
    resets: u64,
    /// Every external cause answered, by command, outcome and source.
    externals: BTreeMap<[String; 3], u64>,
    /// How long each external cause timed took to answer, by command, outcome and source
    /// ([`Recorder::answered_in`]).
    answers_timed: BTreeMap<[String; 3], Timed>,
    /// Every refused bound command a record listed, by binding, command and refusal
    /// ([`RefusedBound::series`]).
    refusals: BTreeMap<[String; 3], u64>,
    /// What the run's seed counted, where it was given one ([`Recorder::seeded`]).
    seed: Option<SeedCounts>,
    /// Whether the host's thread is answering a request ([`Recorder::serving`]).
    serving: bool,
    /// The external causes asked since the request being answered began, in the order asked;
    /// empty while none is.
    answers: Vec<ExternalAnswer>,
    /// The routes of the surface it records for, each a `routes` edge of the topology.
    routes: Vec<topology::Routed>,
    /// How a scrape writes the labels whose values come from the specification; the counts
    /// above keep every label, as the topology reads them.
    series: metrics::SeriesMode,
    /// The trace of each record the ring holds, by its id, where the run traces
    /// ([`Recorder::tracing`]); empty where it does not. Shared with the export queue where the
    /// recorder exports ([`Recorder::exporting`]).
    #[cfg(feature = "listener")]
    traces: BTreeMap<String, Kept>,
}

/// A trace the ring keeps: alone where the recorder exports nothing, so a traced run without an
/// export makes no allocation to share it, and shared with the export queue where it exports.
#[cfg(feature = "listener")]
#[derive(Debug, Clone)]
pub(crate) enum Kept {
    Alone(Value),
    Shared(Arc<Value>),
}

#[cfg(feature = "listener")]
impl std::ops::Deref for Kept {
    type Target = Value;

    fn deref(&self) -> &Value {
        match self {
            Self::Alone(trace) => trace,
            Self::Shared(trace) => trace,
        }
    }
}

/// The traces a recorder exported, counted beside its ring so the listener thread counts a trace
/// it drops without taking the ring's lock ([`Recorder::exporting`]).
#[cfg(feature = "listener")]
#[derive(Debug, Default)]
struct ExportCounts {
    sent: std::sync::atomic::AtomicU64,
    failed: std::sync::atomic::AtomicU64,
    dropped: std::sync::atomic::AtomicU64,
}

#[cfg(feature = "listener")]
impl ExportCounts {
    /// Sent, failed and dropped, in that order.
    fn read(&self) -> [u64; 3] {
        use std::sync::atomic::Ordering::Relaxed;
        [
            self.sent.load(Relaxed),
            self.failed.load(Relaxed),
            self.dropped.load(Relaxed),
        ]
    }
}

/// A recorder's export queue ([`Recorder::exporting`]): at most `capacity` traces, in the order
/// recorded, and whether its receiving end is gone. A lock and a condition variable rather than a
/// channel of the standard library, whose three generic flavours cost the binary several times
/// the code of this one.
#[cfg(feature = "listener")]
struct ExportQueue {
    /// The traces queued, and `true` once the receiving end is gone.
    held: Mutex<(VecDeque<Arc<Value>>, bool)>,
    /// Signalled when a trace is queued.
    queued: std::sync::Condvar,
    capacity: usize,
}

#[cfg(feature = "listener")]
impl ExportQueue {
    fn held(&self) -> std::sync::MutexGuard<'_, (VecDeque<Arc<Value>>, bool)> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Queues `trace` without waiting; `false` where the queue is full or its receiver is gone.
    fn offer(&self, trace: Arc<Value>) -> bool {
        let mut held = self.held();
        let (traces, closed) = &mut *held;
        if *closed || traces.len() >= self.capacity {
            return false;
        }
        traces.push_back(trace);
        drop(held);
        self.queued.notify_one();
        true
    }
}

/// The sending end of a recorder's export queue ([`Recorder::exporting`]).
#[cfg(feature = "listener")]
#[derive(Clone)]
struct Export {
    queue: Arc<ExportQueue>,
    counts: Arc<ExportCounts>,
}

/// The receiving end of a recorder's export queue (`story:otlp-trace-export`): each trace the
/// recorder records, as the trace route answers it, in the order recorded, and the counts of
/// `spindle_trace_exports_total` the exporter adds what it sent and what failed to.
#[cfg(feature = "listener")]
pub struct TraceExports {
    queue: Arc<ExportQueue>,
    counts: Arc<ExportCounts>,
}

#[cfg(feature = "listener")]
impl TraceExports {
    /// The traces queued: waits at most `wait` for the first, then takes each other one queued,
    /// without waiting, up to `most` in all. Empty where none came within `wait`; where every
    /// recorder holding the queue is gone, empty after waiting `wait`.
    pub fn batch(&self, most: usize, wait: Duration) -> Vec<Arc<Value>> {
        let held = self.queue.held();
        let (mut held, _) = self
            .queue
            .queued
            .wait_timeout_while(held, wait, |(traces, _)| traces.is_empty())
            .unwrap_or_else(PoisonError::into_inner);
        let traces = &mut held.0;
        let taken = traces.len().min(most.max(1));
        traces.drain(..taken).collect()
    }

    /// Counts `sent` traces the collector took and `failed` ones whose post failed.
    pub fn counted(&self, sent: u64, failed: u64) {
        use std::sync::atomic::Ordering::Relaxed;
        self.counts.sent.fetch_add(sent, Relaxed);
        self.counts.failed.fetch_add(failed, Relaxed);
    }
}

/// The receiving end gone, each trace queued is dropped and each one offered after is refused.
#[cfg(feature = "listener")]
impl Drop for TraceExports {
    fn drop(&mut self) {
        let mut held = self.queue.held();
        held.0.clear();
        held.1 = true;
    }
}

#[cfg(feature = "listener")]
impl fmt::Debug for TraceExports {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TraceExports")
            .field("counts", &self.counts.read())
            .finish_non_exhaustive()
    }
}

/// The labels a request is counted by: method, route template, operation, kind, class and status
/// class (`2xx`), the route, operation and kind empty for an unrouted request.
pub(crate) type Series = [String; 6];

/// The labels a request's duration is counted by: method, route template, and the domain, kind
/// and name of the command or view it routed to. An unrouted request has all but its method
/// empty; a request to the console has the console's own path as its route, its kind `console`,
/// and its domain and name empty.
pub(crate) type Timing = [String; 5];

/// The durations of the requests of one [`Timing`]: one count per bucket of
/// [`DURATION_BOUNDS_US`] and one above the last, each counting only its own bucket, and their
/// sum in microseconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Timed {
    pub(crate) counts: Vec<u64>,
    pub(crate) sum_us: u64,
}

/// The methods RFC 9110 registers. Any other method is counted as `other`, so a client cannot
/// add a series by inventing one; every route has one of them.
const METHODS: [&str; 9] = [
    "GET", "HEAD", "POST", "PUT", "DELETE", "CONNECT", "OPTIONS", "TRACE", "PATCH",
];

/// What a recorder counted since the run started, read for the metrics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Traffic {
    /// Every request, by its labels, in label order.
    pub(crate) requests: Vec<(Series, u64)>,
    /// The durations of every request, by their labels, in label order.
    pub(crate) durations: Vec<(Timing, Timed)>,
    /// How long the last metrics scrape took, in microseconds; `None` before the first.
    pub(crate) scraped_us: Option<u64>,
    /// Resets of the run's stores.
    pub(crate) resets: u64,
    /// Every external cause answered, by command, outcome and source, in label order.
    pub(crate) externals: Vec<([String; 3], u64)>,
    /// How long the timed external causes took to answer, by command, outcome and source, in
    /// label order.
    pub(crate) answers: Vec<([String; 3], Timed)>,
    /// Every refused bound command a record listed, by binding, command and refusal, in label
    /// order.
    pub(crate) refusals: Vec<([String; 3], u64)>,
    /// What the run's seed counted, where it was given one.
    pub(crate) seed: Option<SeedCounts>,
    /// The traces exported over OTLP: sent, failed and dropped; all 0 where the run exports none
    /// ([`Recorder::exporting`]).
    pub(crate) exports: [u64; 3],
}

/// The requests a served run answered: the last of them, at most its capacity, and the totals
/// per [`Class`] since it started. Clones share one ring.
///
/// Where it traces ([`Recorder::tracing`]), the handle itself carries the model the traces are
/// read with, so whether it traces is read without the ring's lock and a trace is written
/// outside it; clones made after [`Recorder::tracing`] trace too.
///
/// Where it exports ([`Recorder::exporting`]), the handle carries the export queue's sending end
/// too: each trace it records is handed to the queue after the ring's lock is released.
#[derive(Clone)]
pub struct Recorder {
    ring: Arc<Mutex<Ring>>,
    #[cfg(feature = "listener")]
    model: Option<Arc<traces::Model>>,
    #[cfg(feature = "listener")]
    export: Option<Export>,
}

impl Recorder {
    /// A recorder keeping the last `capacity` requests, `capacity` held to 1 through
    /// [`REQUESTS_MOST`].
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.clamp(1, REQUESTS_MOST);
        let ring = Arc::new(Mutex::new(Ring {
            capacity,
            recorded: 0,
            totals: [0; 6],
            records: VecDeque::with_capacity(capacity),
            requests: BTreeMap::new(),
            durations: BTreeMap::new(),
            scraped_us: None,
            rows_seen: BTreeSet::new(),
            queues_seen: BTreeSet::new(),
            resets: 0,
            externals: BTreeMap::new(),
            answers_timed: BTreeMap::new(),
            refusals: BTreeMap::new(),
            seed: None,
            serving: false,
            answers: Vec::new(),
            routes: Vec::new(),
            series: metrics::SeriesMode::PerCommand,
            #[cfg(feature = "listener")]
            traces: BTreeMap::new(),
        }));
        Self {
            ring,
            #[cfg(feature = "listener")]
            model: None,
            #[cfg(feature = "listener")]
            export: None,
        }
    }

    /// This recorder handing each trace it records to a queue of at most `capacity` traces
    /// (held to at least 1), and the queue's receiving end (`story:otlp-trace-export`, D5). The
    /// listener thread never waits on it: a trace that finds the queue full, or no receiver, is
    /// dropped and counted `dropped` in `spindle_trace_exports_total`. Only a recorder that traces
    /// ([`Recorder::tracing`]) records a trace to hand over; clones made after this export too.
    #[cfg(feature = "listener")]
    #[must_use]
    pub(crate) fn exporting(mut self, capacity: usize) -> (Self, TraceExports) {
        let queue = Arc::new(ExportQueue {
            held: Mutex::new((VecDeque::new(), false)),
            queued: std::sync::Condvar::new(),
            capacity: capacity.max(1),
        });
        let counts = Arc::new(ExportCounts::default());
        self.export = Some(Export {
            queue: Arc::clone(&queue),
            counts: Arc::clone(&counts),
        });
        (self, TraceExports { queue, counts })
    }

    /// This recorder keeping, for each request it records, the request's trace, read with the
    /// model `ir`: its spans, collected on the thread that answered it, under the record as its
    /// root, kept as long as the record (`story:request-span-tree`).
    #[cfg(feature = "listener")]
    #[must_use]
    pub(crate) fn tracing(mut self, ir: &ess_compiler::EssIr) -> Self {
        self.model = Some(Arc::new(traces::Model::of(ir)));
        self
    }

    /// Whether it keeps each request's trace ([`Recorder::tracing`]): whether a thread answering
    /// a request collects its spans. Read from the handle, without the ring's lock.
    pub(crate) fn traces(&self) -> bool {
        #[cfg(feature = "listener")]
        {
            self.model.is_some()
        }
        #[cfg(not(feature = "listener"))]
        {
            false
        }
    }

    /// The trace `trace_id` names, while its record is in the ring; `None` otherwise, and on a
    /// recorder that does not trace.
    pub(crate) fn trace(&self, trace_id: &str) -> Option<Value> {
        #[cfg(feature = "listener")]
        {
            self.model.as_ref()?;
            self.ring(|ring| ring.traces.get(trace_id).map(|kept| Value::clone(kept)))
        }
        #[cfg(not(feature = "listener"))]
        {
            let _ = trace_id;
            None
        }
    }

    /// This recorder written by a scrape as `series` says ([`metrics::SeriesMode`]); what it
    /// counts is the same in every mode.
    #[must_use]
    pub(crate) fn with_series(self, series: metrics::SeriesMode) -> Self {
        self.ring(|ring| ring.series = series);
        self
    }

    /// How a scrape writes the labels whose values come from the specification
    /// ([`Recorder::with_series`]).
    pub(crate) fn series_mode(&self) -> metrics::SeriesMode {
        self.ring(|ring| ring.series)
    }

    /// This recorder recording for the surface whose routes are `routes`.
    #[must_use]
    pub(crate) fn routing(self, routes: Vec<topology::Routed>) -> Self {
        self.ring(|ring| ring.routes = routes);
        self
    }

    /// The routes of the surface it records for ([`Recorder::routing`]).
    pub(crate) fn routes(&self) -> Vec<topology::Routed> {
        self.ring(|ring| ring.routes.clone())
    }

    /// The sequences of the newest records the ring holds for `method` at the route template
    /// `route`, newest first, at most `most`.
    pub(crate) fn latest(&self, method: &str, route: &str, most: usize) -> Vec<u64> {
        self.ring(|ring| {
            ring.records
                .iter()
                .filter(|record| record.method == method && record.route.as_deref() == Some(route))
                .take(most)
                .map(|record| record.sequence)
                .collect()
        })
    }

    /// How many requests it keeps at most.
    pub fn capacity(&self) -> usize {
        self.ring(|ring| ring.capacity)
    }

    /// Records one request: `method` and what is kept of the path of its `target`: the route
    /// template, or of an unrouted request the first segment ([`kept_path`]), cut to
    /// [`PATH_MOST`] bytes with `…` where longer ([`recorded_path`]); the query string of a
    /// console request as [`recorded_query`] keeps it, its head read `at`,
    /// answered with `response` after `duration`, for what `note` says. Its class is read from
    /// the answer ([`Class::of`]); its reason is the answer's `refused` text with every value in
    /// it elided and cut to [`REASON_MOST`] bytes ([`reason`]), for every class but
    /// [`Class::Served`]. The oldest record is dropped beyond the capacity, its trace with it; the
    /// request stays counted by its labels and its duration by its [`Timing`].
    ///
    /// Where the recorder traces ([`Recorder::tracing`]), the record names its trace, the spans
    /// `note` carries under the record as their root, timed from `head`, the instant the head was
    /// read on the monotonic clock ([`traces`]). Where it exports too ([`Recorder::exporting`]),
    /// the trace is then handed to the export queue without waiting, once the ring's lock is
    /// released, or dropped and counted where the queue is full.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record(
        &self,
        at: SystemTime,
        head: spindle_telemetry::Instant,
        duration: Duration,
        method: &str,
        target: Target<'_>,
        response: &Response,
        note: Note,
    ) {
        #[cfg(not(feature = "listener"))]
        let _ = head;
        let Target { path, query } = target;
        let kept = kept_path(path, note.route.as_deref());
        let query = (note.kind == Some("console") && !query.is_empty())
            .then(|| recorded_query(query, response.status == 200));
        let refused = refused(&response.body);
        let class = Class::of(response.status, refused.as_deref(), note.answered.by);
        let micros = u64::try_from(duration.as_micros()).unwrap_or(u64::MAX);
        let counted = if METHODS.contains(&method) {
            method
        } else {
            "other"
        };
        // A request names the operation it routed to only where the specification declares it.
        let named = note.domain.as_ref().and(note.operation.as_ref());
        let timed: Timing = [
            counted.to_owned(),
            note.route.clone().unwrap_or_default(),
            note.domain.clone().unwrap_or_default(),
            note.kind.unwrap_or_default().to_owned(),
            named.cloned().unwrap_or_default(),
        ];
        let series: Series = [
            counted.to_owned(),
            note.route.clone().unwrap_or_default(),
            note.operation.clone().unwrap_or_default(),
            note.kind.unwrap_or_default().to_owned(),
            class.name().to_owned(),
            format!("{}xx", response.status / 100),
        ];
        // The trace is written before the ring's lock is taken, and only inserted under it.
        #[cfg(feature = "listener")]
        let traced = self.model.as_deref().map(|model| {
            let root = traces::Root {
                at,
                head,
                duration,
                kind: note.kind,
                name: note.operation.as_deref().filter(|_| note.domain.is_some()),
                domain: note.domain.as_deref(),
                result: match class {
                    Class::Served => "ok",
                    Class::Refused | Class::NotGranted | Class::Unrouted => "refused",
                    Class::NotServed | Class::Failed => "failed",
                },
            };
            let (trace_id, trace) = traces::trace(model, &root, note.answered.spans.as_ref());
            let kept = if self.export.is_some() {
                Kept::Shared(Arc::new(trace))
            } else {
                Kept::Alone(trace)
            };
            (trace_id, kept)
        });
        // The trace handed to the export queue, where the recorder exports: one more count on
        // the value the ring keeps.
        #[cfg(feature = "listener")]
        let exported = self
            .export
            .as_ref()
            .zip(traced.as_ref())
            .and_then(|(export, (_, kept))| match kept {
                Kept::Shared(trace) => Some((export, Arc::clone(trace))),
                Kept::Alone(_) => None,
            });
        self.ring(|ring| {
            *ring.requests.entry(series).or_default() += 1;
            let bucket = DURATION_BOUNDS_US
                .iter()
                .position(|bound| micros <= *bound)
                .unwrap_or(DURATION_BOUNDS_US.len());
            let durations = ring.durations.entry(timed).or_insert_with(|| Timed {
                counts: vec![0; DURATION_BOUNDS_US.len() + 1],
                sum_us: 0,
            });
            durations.counts[bucket] += 1;
            durations.sum_us = durations.sum_us.saturating_add(micros);
            for refused in &note.answered.refused_bound {
                *ring.refusals.entry(refused.series()).or_default() += 1;
            }
            #[cfg(feature = "listener")]
            let trace_id = traced.map(|(trace_id, trace)| {
                ring.traces.insert(trace_id.clone(), trace);
                trace_id
            });
            #[cfg(not(feature = "listener"))]
            let trace_id = None;
            let record = Record {
                sequence: ring.recorded,
                at,
                method: method.to_owned(),
                path: recorded_path(&kept),
                query,
                route: note.route,
                operation: note.operation,
                kind: note.kind,
                status: response.status,
                class,
                outcome: note.answered.outcome,
                reason: refused
                    .filter(|_| class != Class::Served)
                    .map(|refused| reason(&without_path(&refused, path, &kept))),
                duration,
                events: note.answered.events,
                externals: note.answered.externals,
                unmet: note.answered.unmet,
                refused_bound: note.answered.refused_bound,
                trace_id,
            };
            ring.recorded += 1;
            ring.totals[class.index()] += 1;
            if ring.records.len() == ring.capacity
                && let Some(dropped) = ring.records.pop_back()
            {
                #[cfg(feature = "listener")]
                if let Some(trace_id) = dropped.trace_id {
                    ring.traces.remove(&trace_id);
                }
                #[cfg(not(feature = "listener"))]
                let _ = dropped;
            }
            ring.records.push_front(record);
        });
        // After the ring's lock is released, and never waiting: a full queue drops the trace.
        #[cfg(feature = "listener")]
        if let Some((export, trace)) = exported
            && !export.queue.offer(trace)
        {
            export
                .counts
                .dropped
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// The request log (`spindle.observe.RequestLog`): the totals since the run started and the
    /// records the ring holds, newest first, only those of `classes` where it names any.
    pub fn log(&self, classes: &[Class]) -> Value {
        self.ring(|ring| {
            let totals = Class::ALL
                .into_iter()
                .map(|class| (class.total().to_owned(), json!(ring.totals[class.index()])))
                .collect::<Map<_, _>>();
            let requests = ring
                .records
                .iter()
                .filter(|record| classes.is_empty() || classes.contains(&record.class))
                .map(Record::json)
                .collect::<Vec<_>>();
            json!({
                "format": FORMAT,
                "capacity": ring.capacity,
                "recorded": ring.recorded,
                "totals": totals,
                "requests": requests,
            })
        })
    }

    /// Notes what the run's seed counted so far: the metrics write `spindle_seed_commands_total`
    /// from then on, each of its four series, and a run that never notes one never writes it.
    pub fn seeded(&self, counts: SeedCounts) {
        self.ring(|ring| ring.seed = Some(counts));
    }

    /// Counts one reset of the run's stores; it clears no count and no record. A served run that
    /// answers a reset itself, not through `Exchange::serve`, counts it here.
    pub fn count_reset(&self) {
        self.ring(|ring| ring.resets += 1);
    }

    /// Notes one external cause a command asked about on the host's thread, and what answered
    /// it: counted at once by command, outcome and source, and, while the host answers a request
    /// ([`Recorder::serving`]), listed in that request's record, whichever command asked it: the
    /// routed one or one an event binding invoked on the way. One asked while no request is
    /// answered, by a command a timer fired, is counted and kept nowhere.
    pub fn answered(&self, answer: ExternalAnswer) {
        self.ring(|ring| Self::note(ring, answer));
    }

    /// Notes `answer` as [`Recorder::answered`] does, and that answering it took `took`: one
    /// sample of `spindle_external_answer_duration_seconds` under its cause, `<command>/<outcome>`,
    /// and source.
    pub fn answered_in(&self, answer: ExternalAnswer, took: Duration) {
        let micros = u64::try_from(took.as_micros()).unwrap_or(u64::MAX);
        let bucket = DURATION_BOUNDS_US
            .iter()
            .position(|bound| micros <= *bound)
            .unwrap_or(DURATION_BOUNDS_US.len());
        self.ring(|ring| {
            let series = [
                answer.command.clone(),
                answer.outcome.clone(),
                answer.source.name().to_owned(),
            ];
            let timed = ring.answers_timed.entry(series).or_insert_with(|| Timed {
                counts: vec![0; DURATION_BOUNDS_US.len() + 1],
                sum_us: 0,
            });
            timed.counts[bucket] += 1;
            timed.sum_us = timed.sum_us.saturating_add(micros);
            Self::note(ring, answer);
        });
    }

    /// Counts `answer` by command, outcome and source, and lists it in the request being
    /// answered, if any.
    fn note(ring: &mut Ring, answer: ExternalAnswer) {
        let series = [
            answer.command.clone(),
            answer.outcome.clone(),
            answer.source.name().to_owned(),
        ];
        *ring.externals.entry(series).or_default() += 1;
        if ring.serving {
            ring.answers.push(answer);
        }
    }

    /// The host's thread begins answering a request: every external cause noted from now until
    /// [`Recorder::served`] is that request's.
    pub(crate) fn serving(&self) {
        self.ring(|ring| {
            ring.serving = true;
            ring.answers.clear();
        });
    }

    /// The host's thread has answered the request [`Recorder::serving`] began: the external
    /// causes asked since, in the order asked. Until the next request begins, none is kept.
    pub(crate) fn served(&self) -> Vec<ExternalAnswer> {
        self.ring(|ring| {
            ring.serving = false;
            std::mem::take(&mut ring.answers)
        })
    }

    /// What it counted since the run started.
    pub(crate) fn traffic(&self) -> Traffic {
        #[cfg(feature = "listener")]
        let exports = self
            .export
            .as_ref()
            .map_or([0; 3], |export| export.counts.read());
        #[cfg(not(feature = "listener"))]
        let exports = [0; 3];
        self.ring(|ring| Traffic {
            requests: ring
                .requests
                .iter()
                .map(|(series, count)| (series.clone(), *count))
                .collect(),
            durations: ring
                .durations
                .iter()
                .map(|(series, timed)| (series.clone(), timed.clone()))
                .collect(),
            scraped_us: ring.scraped_us,
            resets: ring.resets,
            externals: ring
                .externals
                .iter()
                .map(|(series, count)| (series.clone(), *count))
                .collect(),
            answers: ring
                .answers_timed
                .iter()
                .map(|(series, timed)| (series.clone(), timed.clone()))
                .collect(),
            refusals: ring
                .refusals
                .iter()
                .map(|(series, count)| (series.clone(), *count))
                .collect(),
            seed: ring.seed,
            exports,
        })
    }

    /// Notes that a metrics scrape took `took`: the next scrape writes it.
    pub(crate) fn scraped(&self, took: Duration) {
        let micros = u64::try_from(took.as_micros()).unwrap_or(u64::MAX);
        self.ring(|ring| ring.scraped_us = Some(micros));
    }

    /// The rows of `rows` a scrape writes: each entity holding a row now, and each a scrape
    /// found holding one before, whatever it holds now. An entity that never held a row is not
    /// written.
    pub(crate) fn observed_rows(&self, rows: Vec<(String, usize)>) -> Vec<(String, usize)> {
        self.ring(|ring| {
            rows.into_iter()
                .filter(|(entity, held)| {
                    if ring.rows_seen.contains(entity) {
                        return true;
                    }
                    if *held > 0 {
                        ring.rows_seen.insert(entity.clone());
                    }
                    *held > 0
                })
                .collect()
        })
    }

    /// The queue series of `series` a scrape writes, as [`Recorder::observed_rows`] keeps an
    /// entity's rows: each `(key, non_zero, sample)` whose series is non-zero now, or was in an
    /// earlier scrape, whatever it is now; `key` names the series, its family and labels. A
    /// series never found non-zero is not written (`story:queue-families` D5).
    pub(crate) fn observed_queues<T>(&self, series: Vec<(String, bool, T)>) -> Vec<T> {
        self.ring(|ring| {
            series
                .into_iter()
                .filter_map(|(key, non_zero, sample)| {
                    if ring.queues_seen.contains(&key) {
                        return Some(sample);
                    }
                    non_zero.then(|| {
                        ring.queues_seen.insert(key);
                        sample
                    })
                })
                .collect()
        })
    }

    fn ring<T>(&self, read: impl FnOnce(&mut Ring) -> T) -> T {
        read(&mut self.ring.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl fmt::Debug for Recorder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Recorder")
            .field("capacity", &self.capacity())
            .finish_non_exhaustive()
    }
}

/// Two recorders are equal when they share one ring.
impl PartialEq for Recorder {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.ring, &other.ring)
    }
}

impl Eq for Recorder {}

/// The `refused` text of a JSON answer body, where it has one.
fn refused(body: &str) -> Option<String> {
    let body: Value = serde_json::from_str(body).ok()?;
    body.get("refused")?.as_str().map(str::to_owned)
}

/// The reason a record keeps of the `refused` text: its words and the names it gives, with every
/// value in it written `…`, at most [`REASON_MOST`] bytes, cut with `…` where longer. A value is
/// a quoted string (`"…"`, `'…'`), a bracketed list but a list index (`[0]` before `: `), a
/// braced object, a name in backticks after `found`, longer than [`NAME_MOST`] or not a plain
/// name, and a number, `true`, `false` or `null` where a refusal names a value: before `is not`,
/// `names no` or `does not`, or last. So `invalid input: \`name\`: ["…"] is not a String` is kept
/// as `invalid input: \`name\`: … is not a String`. The kernel quotes every map key and struct
/// member the caller sent, and the ingress every text it could not decode, so each is a quoted
/// string; a key the caller sent that no input field declares ([`NO_INPUT_FIELD`],
/// [`NO_FIELD_NAMED`]) is written `…` too.
pub(crate) fn reason(refused: &str) -> String {
    let refused = &*unknown_keys_elided(refused);
    let mut kept = String::with_capacity(REASON_MOST + ELIDED.len());
    let mut rest = refused;
    while let Some(first) = rest.chars().next() {
        if kept.len() > REASON_MOST {
            break;
        }
        let (taken, written) = match first {
            '"' => (quoted(rest, '"'), None),
            '\'' if char_literal(rest) => (quoted(rest, '\''), None),
            '{' => (balanced(rest), None),
            '[' => {
                let end = balanced(rest);
                let index = rest[end..].starts_with(": ")
                    && enclosed(&rest[..end], ']')
                        .is_some_and(|inner| inner.bytes().all(|byte| byte.is_ascii_digit()));
                (end, index.then(|| &rest[..end]))
            }
            '`' => {
                let end = quoted(rest, '`');
                let name = enclosed(&rest[..end], '`').is_some_and(|inner| {
                    inner.len() <= NAME_MOST
                        && plain(inner)
                        && scalar(inner).is_none()
                        && !kept.ends_with("found ")
                });
                (end, name.then(|| &rest[..end]))
            }
            _ if starts_word(&kept) => {
                let end = rest
                    .find(|character: char| character.is_whitespace() || ",;)".contains(character))
                    .unwrap_or(rest.len());
                let word = &rest[..end];
                let after = &rest[end..];
                let named = scalar(word).is_some()
                    && ((after.is_empty() && kept.ends_with(": "))
                        || [" is not", " names no", " does not"]
                            .iter()
                            .any(|lead| after.starts_with(lead)));
                if named {
                    (end, None)
                } else {
                    let end = first.len_utf8();
                    (end, Some(&rest[..end]))
                }
            }
            _ => {
                let end = first.len_utf8();
                (end, Some(&rest[..end]))
            }
        };
        match written {
            Some(text) => kept.push_str(text),
            None if !kept.ends_with(ELIDED) => kept.push_str(ELIDED),
            None => {}
        }
        rest = &rest[taken..];
    }
    cut(&mut kept, REASON_MOST);
    kept
}

/// What a record keeps of a request's `path` (`story:private-local-state`): the route template
/// `route` it resolved to (`/loans/{id}`), never the path with the resource identifiers in it; for
/// a request no route serves, its first segment, `/…` after it where the path has more
/// (`/loans/…`).
fn kept_path(path: &str, route: Option<&str>) -> String {
    if let Some(route) = route {
        return route.to_owned();
    }
    match path
        .char_indices()
        .skip(1)
        .find(|(_, character)| *character == '/')
    {
        Some((second, _)) => format!("{}/{ELIDED}", &path[..second]),
        None => path.to_owned(),
    }
}

/// The refused text `refused` with the request's raw `path` written as the record keeps it,
/// `kept`, so its reason names no segment the record's path leaves out.
fn without_path<'a>(refused: &'a str, path: &str, kept: &str) -> Cow<'a, str> {
    if path.is_empty() || path == kept || !refused.contains(path) {
        Cow::Borrowed(refused)
    } else {
        Cow::Owned(refused.replace(path, kept))
    }
}

/// What a record keeps of `path`, as [`kept_path`] keeps it: at most [`PATH_MOST`] bytes, cut on a
/// character boundary with `…` where longer.
fn recorded_path(path: &str) -> String {
    let mut end = path.len().min(PATH_MOST + 1);
    while !path.is_char_boundary(end) {
        end -= 1;
    }
    let mut kept = path[..end].to_owned();
    cut(&mut kept, PATH_MOST);
    kept
}

/// The query string `query` of a console request as a record keeps it: each pair in order,
/// empty pairs dropped, `after` and `limit` by name, the value of `after` where the request was
/// `answered` (a cursor `GET /api/events` or `GET /api/history` read, which is text it wrote)
/// and the value of `limit` where it is digits; every other name and value is caller input and
/// written `…`. At most [`PATH_MOST`] bytes, cut with `…` where longer, as a path is.
fn recorded_query(query: &str, answered: bool) -> String {
    let mut kept = String::new();
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        if kept.len() > PATH_MOST {
            break;
        }
        if !kept.is_empty() {
            kept.push('&');
        }
        let (key, value) = match pair.split_once('=') {
            Some((key, value)) => (key, Some(value)),
            None => (pair, None),
        };
        let name = crate::surface::form_decoded(key);
        let name = name
            .as_deref()
            .filter(|name| [crate::console::AFTER, crate::console::LIMIT].contains(name));
        kept.push_str(name.unwrap_or(ELIDED));
        let Some(value) = value else {
            continue;
        };
        kept.push('=');
        let cursor = |value: &str| {
            value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        };
        let digits = |value: &str| value.bytes().all(|byte| byte.is_ascii_digit());
        let shown = !value.is_empty()
            && match name {
                Some(crate::console::AFTER) => answered && cursor(value),
                Some(crate::console::LIMIT) => digits(value),
                _ => false,
            };
        kept.push_str(if shown { value } else { ELIDED });
    }
    cut(&mut kept, PATH_MOST);
    kept
}

/// Cuts `text`, where longer than `most` bytes, to at most `most` on a character boundary,
/// ending `…`.
fn cut(text: &mut String, most: usize) {
    if text.len() > most {
        let mut end = most - ELIDED.len();
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push_str(ELIDED);
    }
}

/// `refused` with the key the caller sent written `…` where it is the ingress's refusal of a key
/// no input field declares: a JSON body's, after [`NO_INPUT_FIELD`] to the end, or a `form` or
/// `query` key, between `{at}.` and [`NO_FIELD_NAMED`]. Either may hold any text, so all of it
/// goes.
fn unknown_keys_elided(refused: &str) -> Cow<'_, str> {
    if let Some(at) = refused.find(NO_INPUT_FIELD) {
        return Cow::Owned(format!("{}{NO_INPUT_FIELD}{ELIDED}", &refused[..at]));
    }
    if let Some(place) = refused.strip_suffix(NO_FIELD_NAMED)
        && let Some((at, _)) = place.split_once('.')
    {
        return Cow::Owned(format!("{at}.{ELIDED}{NO_FIELD_NAMED}"));
    }
    Cow::Borrowed(refused)
}

/// The length of the span `text` opens with `quote`, through the next unescaped `quote`; all of
/// `text` where none closes it.
fn quoted(text: &str, quote: char) -> usize {
    let mut escaped = false;
    for (at, character) in text.char_indices().skip(1) {
        match character {
            '\\' if quote != '`' => escaped = !escaped,
            found if found == quote && !escaped => return at + found.len_utf8(),
            _ => escaped = false,
        }
    }
    text.len()
}

/// What `span` holds between its opening character and its closing `close`; `None` where it
/// holds nothing or does not close.
fn enclosed(span: &str, close: char) -> Option<&str> {
    let inner = span.get(1..)?.strip_suffix(close)?;
    (!inner.is_empty()).then_some(inner)
}

/// Whether `text` opens with a character written as Rust writes one: `'x'` or `'\n'`.
fn char_literal(text: &str) -> bool {
    let mut characters = text.chars().skip(1);
    match characters.next() {
        Some('\\') => text[1..]
            .chars()
            .take(12)
            .skip(1)
            .any(|found| found == '\''),
        Some('\'') | None => false,
        Some(_) => characters.next() == Some('\''),
    }
}

/// The length of the bracketed or braced span `text` opens with, through its closing bracket,
/// quoted strings skipped; all of `text` where it does not close.
fn balanced(text: &str) -> usize {
    let mut depth = 0usize;
    let mut at = 0;
    while let Some(character) = text[at..].chars().next() {
        match character {
            '"' => {
                at += quoted(&text[at..], '"');
                continue;
            }
            '[' | '{' => depth += 1,
            ']' | '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return at + 1;
                }
            }
            _ => {}
        }
        at += character.len_utf8();
    }
    text.len()
}

/// Whether `text` is a plain name: letters, digits, `_`, `-`, `.` and `:`.
fn plain(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|character| character.is_alphanumeric() || "_-.:".contains(character))
}

/// `text` as a JSON number, `true`, `false` or `null`, where it is one.
fn scalar(text: &str) -> Option<Value> {
    serde_json::from_str::<Value>(text)
        .ok()
        .filter(|value| !value.is_string() && !value.is_array() && !value.is_object())
}

/// Whether a word starts after `kept`: at the start or after a space, `:` or `(`.
fn starts_word(kept: &str) -> bool {
    kept.chars()
        .next_back()
        .is_none_or(|last| last.is_whitespace() || ":(".contains(last))
}

/// Answers a request for the reserved route `reserved` with `method`, `path` and `query` (after
/// the `?`, still percent-encoded): without a recorder every path under the prefix but the three
/// health routes answers `404`; with one, `GET /__spindle/requests` answers the request log, each
/// `class=<class>` pair of the query keeping only that class, and any other method `405`;
/// `GET /__spindle/metrics/families` answers every family the metrics expose
/// ([`metrics::families`]), whatever the query, and any other method `405`;
/// `GET /__spindle/ui` answers the panel's page `panel`, `503` naming it without one;
/// `GET /__spindle/metrics` and `GET /__spindle/topology` read the host's counters and kept rows,
/// beside its thread through its reader ([`read_hosted`]) or on it ([`hosted`]), so they answer
/// `None` here, and any other method `405`; on a recorder that traces,
/// `GET /__spindle/traces/{trace_id}` answers the trace of a record the ring holds, `404` for an
/// id it does not, and any other method `405`, and on one that does not, every method `404`.
/// Every other reserved path answers `404`. A query pair other than a known `class` is refused
/// `400`.
///
/// With a recorder or without, the health routes answer what `probed` reads, any other method
/// `405`: `GET /__spindle/seed` the state of the run's seed ([`crate::health::seed`]),
/// `GET /__spindle/ready` whether it has ended and the run is not stopping
/// ([`crate::health::ready`]), and `GET /__spindle/live` whether the host's thread holds a request
/// it took or asked for one within its bound ([`crate::health::live`]).
pub(crate) fn reserved(
    recorder: Option<&Recorder>,
    panel: Option<&'static str>,
    probed: &crate::health::Probed<'_>,
    reserved: Reserved,
    method: &str,
    path: &str,
    query: &str,
) -> Option<Response> {
    let not_found = || Answer::refusal(404, format!("no route serves {path}")).into();
    let only_get = || {
        let mut response: Response = Answer::refusal(405, "this path answers GET").into();
        response.allow = Some("GET".to_owned());
        response
    };
    let health = |(status, body): (u16, Value)| -> Response {
        Answer {
            status,
            body: Some(body),
            headers: Vec::new(),
        }
        .into()
    };
    match reserved {
        Reserved::Seed | Reserved::Ready | Reserved::Live if method != "GET" => {
            return Some(only_get());
        }
        Reserved::Seed => return Some(health((200, crate::health::seed(probed.seed)))),
        Reserved::Ready => return Some(health(crate::health::ready(probed))),
        Reserved::Live => return Some(health(crate::health::live(probed))),
        _ => {}
    }
    let Some(recorder) = recorder else {
        return Some(not_found());
    };
    Some(match reserved {
        Reserved::Requests if method == "GET" => match classes(query) {
            Ok(classes) => Response {
                status: 200,
                allow: None,
                panel: false,
                metrics: false,
                headers: Vec::new(),
                body: recorder.log(&classes).to_string(),
            },
            Err(why) => Answer::refusal(400, why).into(),
        },
        Reserved::Requests | Reserved::Metrics | Reserved::Families | Reserved::Topology
            if method != "GET" =>
        {
            only_get()
        }
        Reserved::Families => Response {
            status: 200,
            allow: None,
            panel: false,
            metrics: false,
            headers: Vec::new(),
            body: metrics::families().to_string(),
        },
        Reserved::Metrics | Reserved::Topology => return None,
        Reserved::Ui => self::panel(panel, method, path).unwrap_or_else(not_found),
        // Only a run that traces answers the route; one that does not answers it as any other
        // path under the prefix, whatever the method.
        Reserved::Trace if !recorder.traces() => not_found(),
        Reserved::Trace if method != "GET" => only_get(),
        Reserved::Trace => match path.rsplit('/').next().and_then(|id| recorder.trace(id)) {
            Some(trace) => Response {
                status: 200,
                allow: None,
                panel: false,
                metrics: false,
                headers: Vec::new(),
                body: trace.to_string(),
            },
            None => not_found(),
        },
        Reserved::Requests
        | Reserved::Seed
        | Reserved::Ready
        | Reserved::Live
        | Reserved::Other => not_found(),
    })
}

/// The answer to the reserved route `reserved` on the host's thread, which [`reserved`] answered
/// `None` for: the topology for [`Reserved::Topology`], the metrics otherwise, read as
/// [`read_hosted`] reads them, the rows counted by the host where a count failed.
pub(crate) fn hosted(
    reserved: Reserved,
    recorder: &Recorder,
    host: &mut spindle_host::Host,
) -> Response {
    let started = clock();
    let reader = host.reader();
    let rows = match reserved {
        Reserved::Topology => Ok(Vec::new()),
        _ => host.rows(),
    };
    let response = answered(reserved, recorder, &reader, rows);
    timed(reserved, recorder, started);
    response
}

/// Where this build reads a clock, the listener's: the instant a scrape started. The
/// transport-free [`route`](crate::route), built without the listener for the browser, reads
/// none.
fn clock() -> Option<std::time::Instant> {
    #[cfg(feature = "listener")]
    return Some(std::time::Instant::now());
    #[cfg(not(feature = "listener"))]
    None
}

/// Notes on `recorder` how long the metrics scrape `started` took, for a metrics scrape.
fn timed(reserved: Reserved, recorder: &Recorder, started: Option<std::time::Instant>) {
    if let Some(started) = started.filter(|_| reserved != Reserved::Topology) {
        recorder.scraped(started.elapsed());
    }
}

/// The answer to the reserved route `reserved` beside the host's thread, through its `reader`,
/// which [`reserved`] answered `None` for: the topology for [`Reserved::Topology`], the metrics
/// otherwise.
pub(crate) fn read_hosted(
    reserved: Reserved,
    recorder: &Recorder,
    reader: &spindle_host::Reader,
) -> Response {
    let started = clock();
    let rows = match reserved {
        Reserved::Topology => Ok(Vec::new()),
        _ => reader.rows(),
    };
    let response = answered(reserved, recorder, reader, rows);
    timed(reserved, recorder, started);
    response
}

/// The topology for [`Reserved::Topology`]; otherwise the metrics, `rows` the rows each entity
/// holds: `200` with the text exposition ([`metrics::METRICS_MEDIA`]), `500` naming why a store
/// could not be read.
fn answered(
    reserved: Reserved,
    recorder: &Recorder,
    reader: &spindle_host::Reader,
    rows: Result<Vec<(String, usize)>, spindle_host::HostError>,
) -> Response {
    if reserved == Reserved::Topology {
        return Response {
            status: 200,
            allow: None,
            panel: false,
            metrics: false,
            headers: Vec::new(),
            body: topology::topology(recorder, reader).to_string(),
        };
    }
    match rows {
        Ok(rows) => Response {
            status: 200,
            allow: None,
            panel: false,
            metrics: true,
            headers: Vec::new(),
            body: metrics::exposition(recorder, reader, rows),
        },
        Err(error) => Answer::refusal(500, error.to_string()).into(),
    }
}

/// The answer to `method` at `path`, a path under `/__spindle/ui`: the page `panel` to `GET` at
/// `/__spindle/ui` itself, `503` naming the page without one, and `405` to any other method;
/// `None` for a path below it, which the page never reads.
fn panel(panel: Option<&'static str>, method: &str, path: &str) -> Option<Response> {
    if path.split('/').count() != 3 {
        return None;
    }
    Some(match panel {
        _ if method != "GET" => {
            let mut response: Response = Answer::refusal(405, "this path answers GET").into();
            response.allow = Some("GET".to_owned());
            response
        }
        Some(page) => Response {
            status: 200,
            allow: None,
            panel: true,
            metrics: false,
            headers: Vec::new(),
            body: page.to_owned(),
        },
        None => Answer::refusal(
            503,
            format!("this build carries no observe panel: {PANEL_BUILT} was not built before it"),
        )
        .into(),
    })
}

/// The classes the `class=<class>` pairs of `query` name; the refusal of any other pair.
fn classes(query: &str) -> Result<Vec<Class>, String> {
    let mut classes = Vec::new();
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = crate::surface::form_decoded(key).unwrap_or_else(|| key.to_owned());
        let value = crate::surface::form_decoded(value).unwrap_or_else(|| value.to_owned());
        if key != "class" {
            return Err(format!(
                "the request log reads only `class` from the query string, not `{key}`"
            ));
        }
        let Some(class) = Class::named(&value) else {
            let names = Class::ALL.map(Class::name).join(", ");
            return Err(format!("class `{value}` is not one of {names}"));
        };
        classes.push(class);
    }
    Ok(classes)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::{Answered, By, Class, Note, Recorder, RefusedBound, Reserved, Target};
    use crate::answer::Answer;
    use crate::router::Response;

    /// The class of `answer`, answered `by`, as a record reads it.
    fn class(answer: Answer, by: By) -> Class {
        let response = Response::from(answer);
        Class::of(
            response.status,
            super::refused(&response.body).as_deref(),
            by,
        )
    }

    /// With tracing off, whether a request is traced is read without the ring's lock
    /// (`story:request-span-tree`, D2 A): it answers while another thread holds the lock.
    #[test]
    fn whether_it_traces_is_read_without_the_ring_lock() {
        use std::sync::mpsc;
        let recorder = Recorder::new(4);
        let (held, holding) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        let holder = {
            let recorder = recorder.clone();
            std::thread::spawn(move || {
                recorder.ring(|_| {
                    held.send(()).expect("the case waits for the lock");
                    let _ = released.recv();
                });
            })
        };
        holding.recv().expect("the holder takes the lock");
        let (read, reading) = mpsc::channel();
        let reader = {
            let recorder = recorder.clone();
            std::thread::spawn(move || {
                let _ = read.send(recorder.traces());
            })
        };
        let traces = reading.recv_timeout(Duration::from_secs(1));
        release.send(()).expect("the holder waits for its release");
        holder.join().expect("the holder ends");
        reader.join().expect("the reader ends");
        assert_eq!(
            traces,
            Ok(false),
            "a recorder that does not trace says so while the ring is locked"
        );
    }

    /// Three refused requests recorded on `recorder`.
    fn three_recorded(recorder: &Recorder) {
        for _ in 0..3 {
            recorder.record(
                UNIX_EPOCH,
                spindle_telemetry::Instant::now(),
                Duration::from_micros(7),
                "GET",
                Target {
                    path: "/x",
                    query: "",
                },
                &Answer::refusal(404, "no").into(),
                Note::unrouted(By::Unrouted),
            );
        }
    }

    /// How many of the ring's traces are kept alone and how many shared with the export queue.
    fn kept(recorder: &Recorder) -> (usize, usize) {
        recorder.ring(|ring| {
            let alone = ring
                .traces
                .values()
                .filter(|kept| matches!(kept, super::Kept::Alone(_)))
                .count();
            (alone, ring.traces.len() - alone)
        })
    }

    /// story:otlp-trace-export: a traced run that exports nothing keeps each trace as it did
    /// before the export, with no allocation to share it.
    #[test]
    fn a_traced_run_that_exports_nothing_shares_no_trace() {
        let mut recorder = Recorder::new(4);
        recorder.model = Some(std::sync::Arc::new(super::traces::Model::default()));
        three_recorded(&recorder);
        assert_eq!(kept(&recorder), (3, 0), "alone, shared");
        assert_eq!(recorder.traffic().exports, [0, 0, 0]);
    }

    /// story:otlp-trace-export D5: the listener thread hands each trace to the export queue
    /// without waiting; a trace that finds it full is dropped and counted, and the ring keeps it.
    #[test]
    fn a_full_export_queue_drops_and_counts() {
        let mut recorder = Recorder::new(4);
        recorder.model = Some(std::sync::Arc::new(super::traces::Model::default()));
        let (recorder, exports) = recorder.exporting(1);
        three_recorded(&recorder);
        assert_eq!(kept(&recorder), (0, 3), "alone, shared");
        assert_eq!(
            recorder.traffic().exports,
            [0, 0, 2],
            "sent, failed, dropped"
        );
        let queued = exports.batch(64, Duration::ZERO);
        assert_eq!(queued.len(), 1, "the queue held one trace");
        exports.counted(1, 0);
        assert_eq!(
            recorder.traffic().exports,
            [1, 0, 2],
            "sent, failed, dropped"
        );
    }

    /// story:otlp-trace-export D5: once the exporter's end of the queue is gone, each trace is
    /// dropped and counted, and the ring still keeps it.
    #[test]
    fn a_trace_after_the_exporter_is_gone_is_dropped_and_counted() {
        let mut recorder = Recorder::new(4);
        recorder.model = Some(std::sync::Arc::new(super::traces::Model::default()));
        let (recorder, exports) = recorder.exporting(8);
        drop(exports);
        three_recorded(&recorder);
        assert_eq!(kept(&recorder), (0, 3), "alone, shared");
        assert_eq!(
            recorder.traffic().exports,
            [0, 0, 3],
            "sent, failed, dropped"
        );
    }

    #[test]
    fn a_request_is_classed_by_its_answer() {
        let declared = |status| Answer {
            status,
            body: Some(serde_json::json!({"outcome": "done", "published": []})),
            headers: Vec::new(),
        };
        assert_eq!(class(declared(201), By::Model), Class::Served);
        assert_eq!(class(declared(410), By::Model), Class::Served);
        assert_eq!(
            class(Answer::refusal(400, "invalid input"), By::Ingress),
            Class::Refused
        );
        assert_eq!(
            class(Answer::not_granted("quire.notebook.Reader"), By::Ingress),
            Class::NotGranted
        );
        assert_eq!(
            class(
                Answer::refusal(403, "the Host header names neither"),
                By::Ingress
            ),
            Class::Refused,
            "a 403 other than \"not granted\" is a refusal"
        );
        assert_eq!(
            class(Answer::unfinished("not run", false), By::Ingress),
            Class::NotServed
        );
        assert_eq!(
            class(Answer::refusal(500, "broken"), By::Ingress),
            Class::Failed
        );
        assert_eq!(
            class(Answer::refusal(404, "no route serves /x"), By::Unrouted),
            Class::Unrouted
        );
        assert_eq!(
            class(Answer::refusal(405, "this path answers GET"), By::Unrouted),
            Class::Unrouted
        );
        assert_eq!(
            class(declared(501), By::Model),
            Class::Served,
            "a declared outcome is served whatever its status"
        );
    }

    #[test]
    fn the_reserved_prefix_is_its_first_segment_decoded() {
        assert_eq!(
            Reserved::of("/__spindle/requests"),
            Some(Reserved::Requests)
        );
        assert_eq!(
            Reserved::of("/%5F%5Fspindle/metrics"),
            Some(Reserved::Metrics)
        );
        assert_eq!(Reserved::of("/__spindle/ui/app.js"), Some(Reserved::Ui));
        assert_eq!(
            Reserved::of("/__spindle/metrics/families"),
            Some(Reserved::Families)
        );
        assert_eq!(
            Reserved::of("/__spindle/metrics/families/x"),
            Some(Reserved::Other)
        );
        assert_eq!(Reserved::of("/__spindle"), Some(Reserved::Other));
        assert_eq!(Reserved::of("/__spindle/requests/x"), Some(Reserved::Other));
        assert_eq!(Reserved::of("/x/__spindle"), None);
        assert_eq!(Reserved::of("/__spindles/requests"), None);
    }

    /// The probes' aliases are the one segment `livez` or `readyz`, decoded
    /// (`story:probes-answer-without-a-caller`, D3).
    #[test]
    fn a_probe_alias_is_its_one_segment_decoded() {
        assert_eq!(Reserved::of("/livez"), Some(Reserved::Live));
        assert_eq!(Reserved::of("/readyz"), Some(Reserved::Ready));
        assert_eq!(Reserved::of("/%6Civez"), Some(Reserved::Live));
        for other in [
            "/livez/", "/livez/x", "/LIVEZ", "/readyz/", "/x/livez", "/livez2", "/",
        ] {
            assert_eq!(Reserved::of(other), None, "{other}");
        }
    }

    #[test]
    fn the_log_keeps_the_newest_and_counts_every_one() {
        let recorder = Recorder::new(2);
        for status in [404, 405, 404] {
            recorder.record(
                UNIX_EPOCH,
                spindle_telemetry::Instant::now(),
                Duration::from_micros(7),
                "GET",
                Target {
                    path: "/x",
                    query: "",
                },
                &Answer::refusal(status, "no").into(),
                Note::unrouted(By::Unrouted),
            );
        }
        let log = recorder.log(&[]);
        assert_eq!(log["recorded"], 3, "{log}");
        assert_eq!(log["requests"][0]["sequence"], 2, "{log}");
        assert_eq!(log["requests"][1]["sequence"], 1, "{log}");
        assert_eq!(log["requests"][0]["at"], "1970-01-01T00:00:00.000Z");
        assert_eq!(log["totals"]["unrouted"], 3, "{log}");
        assert_eq!(
            recorder.log(&[Class::Served])["requests"],
            serde_json::json!([])
        );
        let _ = Answered::ingress();
    }

    /// `story:refusal-reason-bounded`: every shape in which a refusal text carries a value the
    /// caller sent (the kernel's input check, `typed.rs`, and the ingress's own refusals) is
    /// elided, the words and the names around it kept.
    #[test]
    fn a_reason_elides_every_value_and_keeps_the_names() {
        let cases = [
            (
                r#"invalid input: `name`: ["Zq"] is not a String"#,
                "invalid input: `name`: … is not a String",
            ),
            (
                "invalid input: `count`: 5 is not a String",
                "invalid input: `count`: … is not a String",
            ),
            (
                r#"invalid input: `kind`: "red" is not a variant of a.b.Colour"#,
                "invalid input: `kind`: … is not a variant of a.b.Colour",
            ),
            (
                "invalid input: `tags`: [0]: true is not a String",
                "invalid input: `tags`: [0]: … is not a String",
            ),
            (
                "invalid input: `marks`: [Zq]: 3.5 is not a Integer",
                "invalid input: `marks`: …: … is not a Integer",
            ),
            (
                r#"invalid input: `id`: "Zq" does not start with "x-", as a.b.Id does"#,
                "invalid input: `id`: … does not start with …, as a.b.Id does",
            ),
            (
                r#"invalid input: `id`: '!' in "Zq!" is not in the alphabet of a.b.Id"#,
                "invalid input: `id`: … in … is not in the alphabet of a.b.Id",
            ),
            (
                r#"invalid input: `at`: {"Zq":1} is not a a.b.Spot: its invariant `value.x > 0` is false"#,
                "invalid input: `at`: … is not a a.b.Spot: its invariant … is false",
            ),
            (
                r#"invalid input: `pick`: {"tag":"Zq"} names no variant of a.b.Pick in `tag`"#,
                "invalid input: `pick`: … names no variant of a.b.Pick in `tag`",
            ),
            (
                "query.q: expected percent-encoded UTF-8 text, found `Zq`",
                "query.q: expected percent-encoded UTF-8 text, found …",
            ),
            (
                "query: a key is not percent-encoded UTF-8: `%FFZq`",
                "query: a key is not percent-encoded UTF-8: …",
            ),
            (
                r#"body.title: expected percent-encoded UTF-8 text, found "%ZZ`Zq\"Zq""#,
                "body.title: expected percent-encoded UTF-8 text, found …",
            ),
            (
                r#"query: a key is not percent-encoded UTF-8: "%FF`Zq""#,
                "query: a key is not percent-encoded UTF-8: …",
            ),
            (
                "body.Zq: no field of this request is named so",
                "body.…: no field of this request is named so",
            ),
            (
                "query.Zq`.x: y: no field of this request is named so",
                "query.…: no field of this request is named so",
            ),
            (
                "tasks.board.OpenTask declares no input field Zq",
                "tasks.board.OpenTask declares no input field …",
            ),
            (
                "tasks.board.OpenTask declares no input field `Zq` is not [0]: x",
                "tasks.board.OpenTask declares no input field …",
            ),
            (
                r#"invalid input: `by_number`: "Zq" is not a Integer map key"#,
                "invalid input: `by_number`: … is not a Integer map key",
            ),
            (
                r#"invalid input: `by_name`: "4111111111111111": "a" is not a Integer"#,
                "invalid input: `by_name`: …: … is not a Integer",
            ),
            (
                r#"invalid input: `by_name`: "x]: [0": "a" is not a Integer"#,
                "invalid input: `by_name`: …: … is not a Integer",
            ),
            (
                "invalid input: `tags`: [4111111111111111] is not a String",
                "invalid input: `tags`: … is not a String",
            ),
            (
                r#"invalid input: `at`: a.b.Spot declares no member "Zq""#,
                "invalid input: `at`: a.b.Spot declares no member …",
            ),
            (
                "the body is not a JSON object: 42",
                "the body is not a JSON object: …",
            ),
            (
                r#"the body is not a JSON object: ["Zq"]"#,
                "the body is not a JSON object: …",
            ),
            (
                "the caller's `owner`: invalid type: integer `7`, expected a string",
                "the caller's `owner`: invalid type: integer …, expected a string",
            ),
            (
                r#"binding thank-on-close: the input reader_id is unmet: "member-0042" is not a library.notices.ReaderRef: its invariant `value.count <= 8` is false"#,
                "binding thank-on-close: the input reader_id is unmet: … is not a \
                 library.notices.ReaderRef: its invariant … is false",
            ),
        ];
        for (refused, kept) in cases {
            assert_eq!(super::reason(refused), kept, "{refused}");
        }
        for unchanged in [
            "the body is not JSON: expected value at line 1 column 5",
            "invalid input: `tags`: [0]: [1]: … is not a String",
            "query.page: expected one value, found 2",
            "neither the request nor a decisions file answers `external.vetoed`, and \
             `tasks.ledger.Review` declares no default branch for --answer-default to take",
            "the command reads the caller attribute `owner_id`, and it is sent as no caller \
             that carries it",
            "held back by the test",
        ] {
            assert_eq!(super::reason(unchanged), unchanged);
        }
    }

    #[test]
    fn a_path_is_cut_to_its_bound_on_a_character_boundary() {
        for long in ["/p".repeat(40_000), format!("/{}", "é".repeat(30_000))] {
            let kept = super::recorded_path(&long);
            assert!(kept.len() <= super::PATH_MOST, "{} bytes", kept.len());
            assert!(kept.len() > super::PATH_MOST - 8, "{} bytes", kept.len());
            assert!(kept.ends_with('…'), "{kept}");
            assert!(long.starts_with(kept.trim_end_matches('…')));
        }
        let exact = format!("/{}", "p".repeat(super::PATH_MOST - 1));
        assert_eq!(super::recorded_path(&exact), exact);
        assert_eq!(super::recorded_path("/a/b"), "/a/b");
    }

    #[test]
    fn a_record_keeps_the_route_template_or_the_first_segment() {
        let kept = super::kept_path;
        assert_eq!(kept("/loans/abc-123", Some("/loans/{id}")), "/loans/{id}");
        assert_eq!(kept("/loans/abc-123/notes", None), "/loans/…");
        assert_eq!(kept("/loans/", None), "/loans/…");
        assert_eq!(kept("/loans", None), "/loans");
        assert_eq!(kept("/", None), "/");
        assert_eq!(kept("", None), "");
        assert_eq!(kept("/é/x", None), "/é/…");
        let reason = super::without_path(
            "no route serves /loans/abc-123/x",
            "/loans/abc-123/x",
            "/loans/…",
        );
        assert_eq!(reason, "no route serves /loans/…");
    }

    #[test]
    fn a_reason_is_cut_to_its_bound() {
        for long in [
            "x".repeat(1_000),
            "é".repeat(500),
            format!("a {}", "`b` ".repeat(300)),
        ] {
            let kept = super::reason(&long);
            assert!(kept.len() <= super::REASON_MOST, "{} bytes", kept.len());
            assert!(kept.ends_with('…'), "{kept}");
        }
        let sent = format!(
            r#"invalid input: `name`: ["{}"] is not a String"#,
            "Zq".repeat(400_000)
        );
        assert_eq!(
            super::reason(&sent),
            "invalid input: `name`: … is not a String"
        );
    }

    #[test]
    fn a_recorder_holds_its_capacity_within_bounds() {
        assert_eq!(Recorder::new(0).capacity(), 1);
        assert_eq!(Recorder::new(20_000).capacity(), super::REQUESTS_MOST);
    }

    /// A timer-fired command asks its causes while no request is served: each is counted, and
    /// none is kept, however many the timer fires before the next request.
    #[test]
    fn causes_asked_outside_a_request_are_counted_and_not_kept() {
        let recorder = Recorder::new(4);
        let asked = || super::ExternalAnswer {
            command: "tick.clock.Fire".to_owned(),
            outcome: "skipped".to_owned(),
            holds: Some(false),
            source: super::AnswerSource::File,
        };
        for _ in 0..1000 {
            recorder.answered(asked());
        }
        assert_eq!(recorder.ring(|ring| ring.answers.len()), 0);
        assert_eq!(
            recorder.traffic().externals,
            vec![(
                [
                    "tick.clock.Fire".to_owned(),
                    "skipped".to_owned(),
                    "file".to_owned()
                ],
                1000
            )]
        );
        recorder.serving();
        recorder.answered(asked());
        assert_eq!(recorder.served(), vec![asked()]);
        recorder.answered(asked());
        assert_eq!(recorder.ring(|ring| ring.answers.len()), 0);
    }

    /// `story:refused-bound-command-recorded`: a refused command whose envelope came from another
    /// process names no cause ([`spindle_host::RefusedCommand::caused_by`] `None`), and its entry
    /// in the record has no `caused_by` member, rather than an empty or `null` one.
    #[test]
    fn a_refusal_without_a_cause_has_no_cause_member() {
        let refused = spindle_host::RefusedCommand {
            component: "balance".to_owned(),
            command: "ledger.balance.Apply".to_owned(),
            cause: spindle_host::Cause::Delivered {
                binding: "apply-posted".to_owned(),
            },
            caused_by: None,
            outcome: "unchanged".to_owned(),
            error: spindle_kernel::DeclaredError {
                name: "ledger.balance.Unchanged".to_owned(),
                fields: serde_json::Map::from_iter([(
                    "entry_id".to_owned(),
                    serde_json::json!("entry-1"),
                )]),
                unknown_instance: false,
            },
            attempts: 1,
            dead_letter: None,
            not_kept: None,
        };
        let entry = RefusedBound::refused(&refused).expect("a delivered refusal is listed");
        let recorder = Recorder::new(4);
        recorder.record(
            UNIX_EPOCH,
            spindle_telemetry::Instant::now(),
            Duration::from_micros(7),
            "POST",
            Target {
                path: "/till/commands/Post",
                query: "",
            },
            &Answer {
                status: 200,
                body: Some(serde_json::json!({"outcome": "posted", "published": []})),
                headers: Vec::new(),
            }
            .into(),
            Note {
                route: Some("/till/commands/Post".to_owned()),
                operation: Some("ledger.till.Post".to_owned()),
                domain: Some("ledger.till".to_owned()),
                kind: Some("command"),
                answered: Answered {
                    refused_bound: vec![entry],
                    ..Answered::model(Some("posted".to_owned()), Vec::new())
                },
            },
        );
        let log = recorder.log(&[]);
        assert_eq!(
            log["requests"][0]["refused_bound"],
            serde_json::json!([{
                "binding": "apply-posted",
                "component": "balance",
                "command": "ledger.balance.Apply",
                "outcome": "unchanged",
                "error": "ledger.balance.Unchanged",
                "attempts": 1,
            }]),
            "{log}"
        );
    }
}
