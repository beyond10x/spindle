//! `GET /__spindle/metrics`: what a served run counted, as the Prometheus text exposition format
//! 0.0.4 ([`METRICS_MEDIA`]), with exactly the families `spindle.observe.MetricFamilies` specifies
//! (`ess/fixtures/observe/metrics/families.json`), in its order.
//!
//! Read when scraped, beside the host's thread where the listener has the host's [`Reader`], else
//! on it: the request, external cause and refused bound command families from the [`Recorder`]
//! (the external causes as the run's decider noted them, [`Recorder::answered`], the refused
//! bound commands as each request's record lists them), the command, event, binding, timer,
//! store and view families from the [`Counters`] the host holds per component
//! ([`Reader::counters`]), the rows each entity holds as the host keeps them from its store's
//! writes ([`Reader::rows`]),
//! how long each component's admission took, as the host kept it when it opened
//! ([`Reader::admission_durations`]), and what waits, the queue gauges, from the snapshot the
//! host last published ([`Reader::queues`]), so a scrape reads no store and never waits for a
//! command. A reset empties the stores and leaves every count, so every counter stays
//! monotonic; only `spindle_entity_rows` falls, and the queue gauges move with what waits. A
//! scrape counts nothing and is not recorded.
//!
//! A duration histogram has a bucket per bound of [`DURATION_BOUNDS_US`], in seconds, and `+Inf`,
//! then `_sum` and `_count`. The command, decision, store and view read histograms are kept by
//! the host's counters, whose sum each sender of a frame keeps too (`HistogramValue::sum_us`).
//!
//! A series is written only once something was counted in it, and from then on, since no count
//! falls (`story:metrics-observed-series`): a labelled counter or histogram from its first count,
//! an entity's rows from the first scrape that finds it holding one ([`Recorder::observed_rows`]),
//! a queue gauge from the first scrape that finds it non-zero ([`Recorder::observed_queues`]),
//! the last scrape's duration from the second scrape. Only `spindle_resets_total` and
//! `spindle_metrics_series_mode` are written from the start, and, in a run given a seed, each
//! series of `spindle_seed_commands_total`, and, where the host timed its admission, one
//! `spindle_admission_duration_seconds` series per component. So a scrape of a model of hundreds
//! of commands that has run none writes two series and one per component, not about 33 per
//! command.
//!
//! A run's [`SeriesMode`] decides how the labels whose values come from the specification
//! ([`SPECIFIED_LABELS`]) are written (`story:metrics-series-bounded`): each value its own series,
//! or every one written empty, with each refusal of a bound command that names an outcome the
//! specification declares, and the series that then share every label summed, so the series
//! no longer grow with the specification. It is applied here, when the scrape is written: the
//! [`Recorder`] keeps every label, since the topology's `routes` edges read them.
//!
//! The control process of `deploy` writes the families its instances' frames feed (`FRAMED`)
//! from each instance's last frame, every series with [`PLACEMENT_LABEL`] last
//! ([`deployment_exposition`], [`deployment_families`]; `story:control-process-metrics`), the
//! queue gauges among them from a frame's reading of what waits in its instance, a binding only
//! where [`reportable_queues`] lets the instance's component report it
//! (`story:deployed-queue-gauges`).

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

use ess_compiler::EssIr;
use ess_domain::binding::Delivery;
use spindle_host::{Clock, Queues, Reader};
use spindle_telemetry::{
    Catalogue, CounterValue, Counters, DURATION_BOUNDS_US, Frame, HistogramValue, Key, Kind,
    QueueReading, StoreOp,
};

use super::{Recorder, Traffic};

/// The media type of the metrics: the Prometheus text exposition format, version 0.0.4.
pub const METRICS_MEDIA: &str = "text/plain; version=0.0.4";

/// One metric family, as `spindle.observe.MetricFamily` specifies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Family {
    pub(crate) name: &'static str,
    pub(crate) kind: &'static str,
    pub(crate) labels: &'static [&'static str],
    pub(crate) summary: &'static str,
    /// Where in the run the family measures, a `spindle.observe.MetricLevel`.
    pub(crate) level: &'static str,
    /// What one unit of its value is, a `spindle.observe.MetricUnit`; `none` where it counts
    /// things the other units do not name.
    pub(crate) unit: &'static str,
}

/// Every family the metrics expose, in the order `ess/fixtures/observe/metrics/families.json`
/// lists them; a unit test holds the two equal.
pub(crate) const FAMILIES: [Family; 33] = [
    Family {
        name: "spindle_http_requests_total",
        kind: "counter",
        level: "ingress",
        unit: "requests",
        labels: &[
            "method",
            "route",
            "operation",
            "kind",
            "class",
            "status_class",
        ],
        summary: "Requests the run answered outside /__spindle/, by method, route template, \
                  operation, kind, class and status class; an unrouted request has an empty \
                  route, operation and kind.",
    },
    Family {
        name: "spindle_http_request_duration_seconds",
        kind: "histogram",
        level: "ingress",
        unit: "seconds",
        labels: &["method", "route", "domain", "kind", "name"],
        summary: "From a request's head read to its answer handed back, on the listener thread, \
                  for every request counted by spindle_http_requests_total, by method, route \
                  template and the domain, kind and name of the command or view it routed to; \
                  an unrouted request has an empty route, domain, kind and name, and a request \
                  to the console an empty domain and name.",
    },
    Family {
        name: "spindle_admission_duration_seconds",
        kind: "gauge",
        level: "admission",
        unit: "seconds",
        labels: &["component"],
        summary: "How long each component's admission took when the run started, one sample per \
                  component admitted, in whole microseconds rounded up; it does not move after \
                  the start, and a host opened without timing its admission writes none.",
    },
    Family {
        name: "spindle_commands_total",
        kind: "counter",
        level: "command",
        unit: "none",
        labels: &["command", "outcome"],
        summary: "Commands executed, by the declared outcome the model selected.",
    },
    Family {
        name: "spindle_command_failures_total",
        kind: "counter",
        level: "command",
        unit: "none",
        labels: &["command", "failure"],
        summary: "Commands the kernel did not execute, by why.",
    },
    Family {
        name: "spindle_command_duration_seconds",
        kind: "histogram",
        level: "command",
        unit: "seconds",
        labels: &["command"],
        summary: "How long the kernel took to execute a command.",
    },
    Family {
        name: "spindle_command_decision_duration_seconds",
        kind: "histogram",
        level: "command",
        unit: "seconds",
        labels: &["component", "domain", "kind", "name"],
        summary: "How long the kernel took to decide a command, its guards, outcome selection and \
                  effects, with the time the stores it read and wrote took during the call left \
                  out, by component, domain, kind command and name.",
    },
    Family {
        name: "spindle_events_appended_total",
        kind: "counter",
        level: "store",
        unit: "none",
        labels: &["event"],
        summary: "Events appended to a store.",
    },
    Family {
        name: "spindle_bindings_total",
        kind: "counter",
        level: "binding",
        unit: "envelopes",
        labels: &["component", "binding", "carried"],
        summary: "Envelopes of an event binding, by what happened to each: sent, delivered, \
                  redelivered or dropped, at the component that measured it.",
    },
    Family {
        name: "spindle_binding_retries_total",
        kind: "counter",
        level: "binding",
        unit: "none",
        labels: &["binding", "retried"],
        summary: "Invocations of a retrying binding's command, attempted or exhausted.",
    },
    Family {
        name: "spindle_binding_delivery_duration_seconds",
        kind: "histogram",
        level: "binding",
        unit: "seconds",
        labels: &["component", "domain", "kind", "name"],
        summary: "From an envelope of an event binding leaving its sender's outbox to its command \
                  having run at the component that accepts it, one sample per envelope that \
                  carries its sending instant, by component, domain of the invoked command, kind \
                  binding and name, the binding id; an envelope without the instant, or with one \
                  before the receiving run started, is not timed, and one after the receiver's \
                  clock counts as 0.",
    },
    Family {
        name: "spindle_timer_ticks_total",
        kind: "counter",
        level: "timer",
        unit: "ticks",
        labels: &["binding", "timed"],
        summary: "Ticks of a periodic binding, fired, late or dropped.",
    },
    Family {
        name: "spindle_timer_tick_lag_seconds",
        kind: "histogram",
        level: "timer",
        unit: "seconds",
        labels: &["component", "domain", "kind", "name"],
        summary: "From a periodic tick's deadline to its command starting, on the run's clock, one \
                  sample per tick, by component, domain of the invoked command, kind binding and \
                  name, the binding id.",
    },
    Family {
        name: "spindle_outbox_envelopes",
        kind: "gauge",
        level: "queue",
        unit: "envelopes",
        labels: &["component"],
        summary: "Envelopes of event bindings a component staged and has not sent, held in its \
                  outbox until the state that produced them is durable or waiting for another \
                  attempt, as the host last left them; written from the first scrape that finds \
                  one, then on every scrape.",
    },
    Family {
        name: "spindle_outbox_oldest_age_seconds",
        kind: "gauge",
        level: "queue",
        unit: "seconds",
        labels: &["component"],
        summary: "How long the oldest envelope a component staged and has not sent has waited: \
                  the scrape's civil time less the instant it was staged, 0 when none waits; \
                  envelopes sent and not acknowledged do not count; written from the first \
                  scrape that finds it above 0, then on every scrape.",
    },
    Family {
        name: "spindle_binding_unacknowledged_envelopes",
        kind: "gauge",
        level: "queue",
        unit: "envelopes",
        labels: &["component", "domain", "kind", "name"],
        summary: "Envelopes of an at_least_once event binding sent and not yet acknowledged, as \
                  the host last left them, by component, the sender, domain of the invoked \
                  command, kind binding and name, the binding id; written from the first scrape \
                  that finds one, then on every scrape.",
    },
    Family {
        name: "spindle_timer_pending_ticks",
        kind: "gauge",
        level: "queue",
        unit: "ticks",
        labels: &["component", "domain", "kind", "name"],
        summary: "1 while a periodic binding has a tick pending, its deadline at or before the \
                  run's clock and the tick not yet run, else 0, by component, the one that \
                  accepts its command, domain of the invoked command, kind binding and name, the \
                  binding id; written from the first scrape that finds one pending, then on \
                  every scrape.",
    },
    Family {
        name: "spindle_store_rows_written_total",
        kind: "counter",
        level: "store",
        unit: "rows",
        labels: &["component"],
        summary: "Rows a component's store wrote.",
    },
    Family {
        name: "spindle_store_bytes_written_total",
        kind: "counter",
        level: "store",
        unit: "bytes",
        labels: &["component"],
        summary: "Bytes a component's store wrote.",
    },
    Family {
        name: "spindle_store_read_duration_seconds",
        kind: "histogram",
        level: "store",
        unit: "seconds",
        labels: &["component", "domain", "kind", "name"],
        summary: "How long a component's store took to load or scan an entity, one sample per load \
                  or scan, by component, domain, kind entity and name.",
    },
    Family {
        name: "spindle_store_append_duration_seconds",
        kind: "histogram",
        level: "store",
        unit: "seconds",
        labels: &["component", "domain", "kind", "name"],
        summary: "How long a component's store took to land a write, one sample per write it \
                  landed, a group's time shared between its writes, by component, domain, kind \
                  and name: entity for a row's write, event for each event of a write without a \
                  row.",
    },
    Family {
        name: "spindle_entity_rows",
        kind: "gauge",
        level: "store",
        unit: "rows",
        labels: &["entity"],
        summary: "Rows each entity holds now, kept from the writes this process lands and taken \
                  once from its store when the store opens; written from the first scrape that \
                  finds the entity holding a row, and falls on a reset.",
    },
    Family {
        name: "spindle_resets_total",
        kind: "counter",
        level: "store",
        unit: "none",
        labels: &[],
        summary: "Resets of the run's stores through POST /api/reset.",
    },
    Family {
        name: "spindle_view_reads_total",
        kind: "counter",
        level: "view",
        unit: "none",
        labels: &["component", "domain", "kind", "name", "result"],
        summary: "Reads of a view, counted on the component that owns its source, by component, \
                  domain, kind view and name, and result: answered, or refused once the view was \
                  found; a read of a view the run does not have is not counted, nor a request \
                  whose query value does not parse, which is refused 400 before the host reads.",
    },
    Family {
        name: "spindle_view_read_duration_seconds",
        kind: "histogram",
        level: "view",
        unit: "seconds",
        labels: &["component", "domain", "kind", "name"],
        summary: "How long each read of a view took, answered or refused, one sample per read \
                  counted by spindle_view_reads_total, by component, domain, kind view and name.",
    },
    Family {
        name: "spindle_view_rows_returned_total",
        kind: "counter",
        level: "view",
        unit: "rows",
        labels: &["component", "domain", "kind", "name"],
        summary: "Rows the answered reads of a view returned as the host read them, the rows of \
                  each page and not its total, a one-row read 1 when found and 0 when absent, \
                  and every row of a read that a single-form route then answers as one row, by \
                  component, domain, kind view and name.",
    },
    Family {
        name: "spindle_external_causes_total",
        kind: "counter",
        level: "external",
        unit: "none",
        labels: &["command", "outcome", "source"],
        summary: "External causes a served command asked about, by what answered each: world, \
                  file, default, call or unanswered.",
    },
    Family {
        name: "spindle_external_answer_duration_seconds",
        kind: "histogram",
        level: "external",
        unit: "seconds",
        labels: &["component", "domain", "kind", "name", "source"],
        summary: "How long the run took to answer an external cause a served command asked about, \
                  an HTTP call included, one sample per cause counted by \
                  spindle_external_causes_total, by component and domain of the command, kind \
                  external, name of the cause as the topology names it, <command>/<outcome>, \
                  and source: world, file, default, call or unanswered.",
    },
    Family {
        name: "spindle_bound_refusals_total",
        kind: "counter",
        level: "binding",
        unit: "none",
        labels: &["binding", "command", "refusal"],
        summary: "Commands an event binding invoked while a request was answered that were \
                  refused, as the request's record lists them, by binding, command and refusal: \
                  the refusing outcome, or the kernel's error kind where it selected none.",
    },
    Family {
        name: "spindle_seed_commands_total",
        kind: "counter",
        level: "command",
        unit: "none",
        labels: &["counted"],
        summary: "Entries of the run's seed file: sent, then each applied, already_there (an \
                  existing_instance: outcome, or a request id an earlier entry carried) or \
                  refused; written from the first scrape of a run given a seed, absent without \
                  one.",
    },
    Family {
        name: "spindle_metrics_scrape_duration_seconds",
        kind: "gauge",
        level: "ingress",
        unit: "seconds",
        labels: &[],
        summary: "How long the last GET /__spindle/metrics before this one took to read the \
                  counts and write them; absent until one was answered.",
    },
    Family {
        name: "spindle_metrics_series_mode",
        kind: "gauge",
        level: "ingress",
        unit: "none",
        labels: &["mode"],
        summary: "1, labelled with how the run writes the labels whose values come from the \
                  specification: per-command, each value its own series, or aggregated, every \
                  route, operation, command, outcome, event, binding, entity, domain and name, \
                  and each refusal that names a declared outcome, written empty and the series \
                  that then share their labels summed.",
    },
    Family {
        name: "spindle_trace_exports_total",
        kind: "counter",
        level: "ingress",
        unit: "none",
        labels: &["exported"],
        summary: "Traces a run given --observe-traces exported over OTLP to the call its \
                  environment's [observe] otlp_traces names, by what became of each: sent, the \
                  call answered 2xx; failed, its post failed or was answered any other status, \
                  and it was dropped; dropped, the export queue was full when it was recorded.",
    },
];

/// What `GET /__spindle/metrics/families` answers: every family of [`FAMILIES`], in order, as a
/// `spindle.observe.MetricFamilies`. It reads nothing of the run, so it is the same in every
/// [`SeriesMode`].
pub(crate) fn families() -> serde_json::Value {
    described(FAMILIES.iter(), &[])
}

/// `families` as a `spindle.observe.MetricFamilies`, each with `appended` after its own labels.
fn described<'a>(
    families: impl Iterator<Item = &'a Family>,
    appended: &[&str],
) -> serde_json::Value {
    let families = families
        .map(|family| {
            let labels = family
                .labels
                .iter()
                .chain(appended)
                .copied()
                .collect::<Vec<_>>();
            serde_json::json!({
                "name": family.name,
                "kind": family.kind,
                "labels": labels,
                "summary": family.summary,
                "level": family.level,
                "unit": family.unit,
            })
        })
        .collect::<Vec<_>>();
    serde_json::json!({ "families": families })
}

/// The label the control process of `deploy` appends, last, to every series it writes: the id
/// the placement document gives the instance whose frame the series was read from.
pub const PLACEMENT_LABEL: &str = "placement";

/// The families a `spindle-telemetry/1` frame feeds, those [`counted`] writes and the queue
/// gauges [`queued`] writes, which a frame's reading carries (`story:deployed-queue-gauges`): the
/// only ones the control process of `deploy` can write (`story:control-process-metrics` D2). The
/// others a served run writes are read from its recorder or its host, which a frame does not
/// carry (D12).
pub(crate) const FRAMED: [&str; 21] = [
    "spindle_outbox_envelopes",
    "spindle_outbox_oldest_age_seconds",
    "spindle_binding_unacknowledged_envelopes",
    "spindle_timer_pending_ticks",
    "spindle_commands_total",
    "spindle_command_failures_total",
    "spindle_command_duration_seconds",
    "spindle_command_decision_duration_seconds",
    "spindle_events_appended_total",
    "spindle_bindings_total",
    "spindle_binding_retries_total",
    "spindle_binding_delivery_duration_seconds",
    "spindle_timer_ticks_total",
    "spindle_timer_tick_lag_seconds",
    "spindle_store_rows_written_total",
    "spindle_store_bytes_written_total",
    "spindle_store_read_duration_seconds",
    "spindle_store_append_duration_seconds",
    "spindle_view_reads_total",
    "spindle_view_read_duration_seconds",
    "spindle_view_rows_returned_total",
];

/// The families of [`FRAMED`], in the order of [`FAMILIES`].
fn framed_families() -> impl Iterator<Item = &'static Family> {
    FAMILIES
        .iter()
        .filter(|family| FRAMED.contains(&family.name))
}

/// What the control process of `deploy` answers at `GET /__spindle/metrics`: the families of a
/// frame, each counted series of each instance, given as its id, its component's catalogue and
/// its last frame, written per command ([`SeriesMode::PerCommand`]) with [`PLACEMENT_LABEL`]
/// appended. A frame's counters are read as [`counted`] reads a served run's, so the two write
/// the same lines for the same counts; an instance with no frame given has no series. A frame's
/// queue reading ([`Frame::queues`]) is written as [`queued`] writes the same values, every entry
/// it lists, a binding only where `reportable` lets the instance's component report it
/// (`story:deployed-queue-gauges` D2); a caller leaves out the reading of an instance that no
/// longer runs (D7).
pub fn deployment_exposition<'a>(
    instances: impl IntoIterator<Item = (&'a str, &'a Catalogue, &'a Frame)>,
    reportable: &ReportableQueues,
) -> String {
    let mut samples = Samples::of(SeriesMode::PerCommand);
    for (instance, catalogue, frame) in instances {
        samples.placement = Some(instance.to_owned());
        framed(
            &mut samples,
            &catalogue.component,
            catalogue,
            &frame.counters,
            &frame.histograms,
        );
        if let Some(reading) = &frame.queues {
            read(
                &mut samples,
                &catalogue.component,
                reading,
                reportable.of(&catalogue.component),
            );
        }
    }
    samples.text_of(framed_families())
}

/// What each component of a specification may report of what waits in it
/// ([`reportable_queues`]), by component name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReportableQueues {
    components: BTreeMap<String, Reportable>,
}

impl ReportableQueues {
    /// What `component` may report; `None` for a component the specification does not have.
    pub fn of(&self, component: &str) -> Option<&Reportable> {
        self.components.get(component)
    }
}

/// What one component may report of what waits in it: each binding by its id, with the domain
/// of the command it invokes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reportable {
    /// Each `at_least_once` event binding whose event the component publishes: the envelopes it
    /// sent and that were not acknowledged.
    pub unacknowledged: BTreeMap<String, String>,
    /// Each periodic binding whose command the component accepts: its pending tick.
    pub pending_ticks: BTreeMap<String, String>,
}

/// What each component of `ir` may report of what waits in it, as a host labels its queue
/// snapshot (`spindle_host::queues`): the one derivation the control process of `deploy` writes
/// an instance's reading through (`story:deployed-queue-gauges` D2).
pub fn reportable_queues(ir: &EssIr) -> ReportableQueues {
    let components = ir
        .components()
        .values()
        .map(|component| {
            let mut reportable = Reportable::default();
            for binding in ir.bindings().values() {
                let name = binding.name.as_str().to_owned();
                let domain = || ir.command(&binding.command).domain.name().to_string();
                match binding.cause.event() {
                    Some(event) => {
                        if binding.delivery == Delivery::AtLeastOnce
                            && component.publishes.contains(event)
                        {
                            reportable.unacknowledged.insert(name, domain());
                        }
                    }
                    None => {
                        if binding.cause.periodic().is_some()
                            && component.accepts.contains(&binding.command)
                        {
                            reportable.pending_ticks.insert(name, domain());
                        }
                    }
                }
            }
            (component.name.as_str().to_owned(), reportable)
        })
        .collect();
    ReportableQueues { components }
}

/// What the control process of `deploy` answers at `GET /__spindle/metrics/families`: the
/// families [`deployment_exposition`] writes, in its order, each with [`PLACEMENT_LABEL`] as its
/// last label, as a `spindle.observe.MetricFamilies`.
pub fn deployment_families() -> serde_json::Value {
    described(framed_families(), &[PLACEMENT_LABEL])
}

/// How a scrape writes the labels whose values come from the specification
/// ([`SPECIFIED_LABELS`]): `run --observe-series`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SeriesMode {
    /// Each value its own series, as the run counted it: the series grow with the
    /// specification.
    #[default]
    PerCommand,
    /// Every such label written empty, and the series that then share every label summed: the
    /// series no longer grow with the specification.
    Aggregated,
}

impl SeriesMode {
    /// Every mode, the default first.
    pub const ALL: [Self; 2] = [Self::PerCommand, Self::Aggregated];

    /// The mode's name: `per-command` or `aggregated`, as `spindle_metrics_series_mode` and
    /// `--observe-series` write it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::PerCommand => "per-command",
            Self::Aggregated => "aggregated",
        }
    }

    /// The mode named `name` ([`SeriesMode::name`]); `None` for any other name.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.name() == name)
    }
}

/// The labels whose values come from the specification: an aggregated scrape
/// ([`SeriesMode::Aggregated`]) writes each of them empty.
pub(crate) const SPECIFIED_LABELS: [&str; 9] = [
    "route",
    "operation",
    "command",
    "outcome",
    "event",
    "binding",
    "entity",
    "domain",
    "name",
];

/// One sample's value.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Value {
    /// A counter's or a gauge's value.
    Number(u64),
    /// A gauge of a duration, kept in microseconds and written in seconds.
    Seconds(u64),
    /// A histogram: one count per bucket of [`DURATION_BOUNDS_US`] and one above the last, each
    /// counting only its own bucket; the sum of the values in microseconds, where it is kept.
    Buckets {
        counts: Vec<u64>,
        sum_us: Option<u64>,
    },
}

impl Value {
    /// Whether nothing was counted in it: a counter of 0, a histogram with every bucket empty.
    fn uncounted(&self) -> bool {
        match self {
            Self::Number(value) => *value == 0,
            Self::Seconds(_) => false,
            Self::Buckets { counts, .. } => counts.iter().all(|count| *count == 0),
        }
    }

    /// `self` with `other` added, sample by sample: two counters of one series are one count.
    fn add(&mut self, other: Self) {
        match (self, other) {
            (Self::Number(value), Self::Number(more)) => *value = value.saturating_add(more),
            (
                Self::Buckets { counts, sum_us },
                Self::Buckets {
                    counts: more,
                    sum_us: added,
                },
            ) => {
                for (count, more) in counts.iter_mut().zip(more) {
                    *count = count.saturating_add(more);
                }
                *sum_us = match (*sum_us, added) {
                    (Some(sum), Some(added)) => Some(sum.saturating_add(added)),
                    _ => None,
                };
            }
            (value, other) => *value = other,
        }
    }
}

/// The series of one family, each once, in the order first seen, each under its labels as the
/// text writes them ([`pairs`]) and found by them through an index, not a search of every
/// series. The escaping is one-to-one, so two series share the text only where they share every
/// label value.
#[derive(Debug, Default)]
struct Series {
    held: Vec<(String, Value)>,
    /// Where in `held` the series with each label text is.
    at: HashMap<String, usize>,
}

/// The samples of every family, each series once, in the order first seen.
#[derive(Debug, Default)]
struct Samples {
    families: BTreeMap<&'static str, Series>,
    /// How the labels of [`SPECIFIED_LABELS`] are written.
    mode: SeriesMode,
    /// The value of [`PLACEMENT_LABEL`], appended to each series added while it is set; a
    /// served run's samples have none.
    placement: Option<String>,
}

impl Samples {
    /// No sample yet, its labels written as `mode` writes them.
    fn of(mode: SeriesMode) -> Self {
        Self {
            families: BTreeMap::new(),
            mode,
            placement: None,
        }
    }

    /// Adds `value` to the series of `family` with the label values `values`, one per label of the
    /// family in its order. Aggregated ([`SeriesMode::Aggregated`]), each label of
    /// [`SPECIFIED_LABELS`] is written empty, so the value is added to the series that shares
    /// every other label.
    fn add(&mut self, family: &'static str, values: &[impl AsRef<str>], value: Value) {
        let names = FAMILIES
            .iter()
            .find(|declared| declared.name == family)
            .map_or(&[][..], |declared| declared.labels);
        let mut labels = match self.mode {
            SeriesMode::PerCommand => pairs(names, values),
            SeriesMode::Aggregated => {
                let kept = names
                    .iter()
                    .zip(values)
                    .map(|(name, value)| {
                        if SPECIFIED_LABELS.contains(name) {
                            ""
                        } else {
                            value.as_ref()
                        }
                    })
                    .collect::<Vec<_>>();
                pairs(names, &kept)
            }
        };
        if let Some(placement) = &self.placement {
            if !labels.is_empty() {
                labels.push(',');
            }
            labels.push_str(&pairs(&[PLACEMENT_LABEL], &[placement]));
        }
        let series = self.families.entry(family).or_default();
        let next = series.held.len();
        match series.at.entry(labels) {
            Entry::Occupied(at) => series.held[*at.get()].1.add(value),
            Entry::Vacant(vacant) => {
                series.held.push((vacant.key().clone(), value));
                vacant.insert(next);
            }
        }
    }

    /// The exposition: each family of [`FAMILIES`] in order, its `# HELP` and `# TYPE`, then its
    /// samples, each bucket bound written once.
    fn text(&self) -> String {
        self.text_of(FAMILIES.iter())
    }

    /// The exposition of `families` alone, as [`Samples::text`] writes each.
    fn text_of<'a>(&self, families: impl Iterator<Item = &'a Family>) -> String {
        let bounds = DURATION_BOUNDS_US
            .iter()
            .map(|bound| seconds(*bound))
            .collect::<Vec<_>>();
        let mut text = String::new();
        for family in families {
            let _ = writeln!(text, "# HELP {} {}", family.name, help(family.summary));
            let _ = writeln!(text, "# TYPE {} {}", family.name, family.kind);
            let held = self.families.get(family.name).map(|series| &series.held);
            for (labels, value) in held.into_iter().flatten() {
                write_sample(&mut text, family.name, labels, value, &bounds);
            }
        }
        text
    }
}

/// Writes the lines of one sample of the family `name`: `labels` its label pairs as
/// [`pairs`] writes them, `bounds` each bucket's bound in seconds, the last bucket's `+Inf`.
fn write_sample(text: &mut String, name: &str, labels: &str, value: &Value, bounds: &[String]) {
    match value {
        Value::Number(value) => {
            text.push_str(name);
            braced(text, labels, None);
            let _ = writeln!(text, " {value}");
        }
        Value::Seconds(micros) => {
            text.push_str(name);
            braced(text, labels, None);
            let _ = writeln!(text, " {}", seconds(*micros));
        }
        Value::Buckets { counts, sum_us } => {
            let mut cumulative = 0u64;
            for (index, count) in counts.iter().enumerate() {
                cumulative = cumulative.saturating_add(*count);
                let bound = bounds.get(index).map_or("+Inf", String::as_str);
                text.push_str(name);
                text.push_str("_bucket");
                braced(text, labels, Some(bound));
                let _ = writeln!(text, " {cumulative}");
            }
            if let Some(sum_us) = sum_us {
                text.push_str(name);
                text.push_str("_sum");
                braced(text, labels, None);
                let _ = writeln!(text, " {}", seconds(*sum_us));
            }
            text.push_str(name);
            text.push_str("_count");
            braced(text, labels, None);
            let _ = writeln!(text, " {cumulative}");
        }
    }
}

/// `label="value",...`, each label of `labels` with its value of `values`, escaped
/// ([`escape`]); empty without any label.
fn pairs(labels: &[&str], values: &[impl AsRef<str>]) -> String {
    let mut text = String::with_capacity(64);
    for (index, (label, value)) in labels.iter().zip(values).enumerate() {
        if index > 0 {
            text.push(',');
        }
        text.push_str(label);
        text.push_str("=\"");
        escape(&mut text, value.as_ref());
        text.push('"');
    }
    text
}

/// Writes `{<labels>}`, with `le` last where given; nothing without a label or `le`.
fn braced(text: &mut String, labels: &str, le: Option<&str>) {
    if labels.is_empty() && le.is_none() {
        return;
    }
    text.push('{');
    text.push_str(labels);
    if let Some(le) = le {
        if !labels.is_empty() {
            text.push(',');
        }
        text.push_str("le=\"");
        text.push_str(le);
        text.push('"');
    }
    text.push('}');
}

/// Writes a label value as the text format writes it: `\`, `"` and a line feed escaped.
fn escape(text: &mut String, value: &str) {
    if !(value.contains('\\') || value.contains('"') || value.contains('\n')) {
        text.push_str(value);
        return;
    }
    for character in value.chars() {
        match character {
            '\\' => text.push_str(r"\\"),
            '"' => text.push_str("\\\""),
            '\n' => text.push_str(r"\n"),
            other => text.push(other),
        }
    }
}

/// A `# HELP` text as the text format writes it: `\` and a line feed escaped.
fn help(text: &str) -> String {
    text.replace('\\', r"\\").replace('\n', r"\n")
}

/// `micros` microseconds in seconds, written exactly in decimal: `10` is `0.00001`, `1000000` is
/// `1`.
pub(crate) fn seconds(micros: u64) -> String {
    let whole = micros / 1_000_000;
    let fraction = micros % 1_000_000;
    if fraction == 0 {
        return whole.to_string();
    }
    let fraction = format!("{fraction:06}");
    format!("{whole}.{}", fraction.trim_end_matches('0'))
}

/// The metrics of the run `host` reads, the requests `recorder` counted and the rows each entity
/// holds, `rows` ([`Reader::rows`], or [`spindle_host::Host::rows`] on the host's thread), as the
/// text exposition.
pub(crate) fn exposition(recorder: &Recorder, host: &Reader, rows: Vec<(String, usize)>) -> String {
    let mode = recorder.series_mode();
    let mut samples = Samples::of(mode);
    let Traffic {
        requests,
        durations,
        scraped_us,
        resets,
        externals,
        answers,
        refusals,
        seed,
        exports,
    } = recorder.traffic();
    for (labels, count) in requests {
        samples.add("spindle_http_requests_total", &labels, Value::Number(count));
    }
    for (labels, timed) in durations {
        samples.add(
            "spindle_http_request_duration_seconds",
            &labels,
            Value::Buckets {
                counts: timed.counts,
                sum_us: Some(timed.sum_us),
            },
        );
    }
    let components = host.placements().keys().cloned().collect::<Vec<_>>();
    for component in &components {
        if let Some(counters) = host.counters(component) {
            counted(&mut samples, component, counters);
        }
    }
    for (component, took) in host.admission_durations() {
        samples.add(
            "spindle_admission_duration_seconds",
            &[component],
            Value::Seconds(admitted_us(*took)),
        );
    }
    for (entity, rows) in recorder.observed_rows(rows) {
        samples.add(
            "spindle_entity_rows",
            &[entity],
            Value::Number(u64::try_from(rows).unwrap_or(u64::MAX)),
        );
    }
    samples.add(
        "spindle_resets_total",
        &[] as &[&str],
        Value::Number(resets),
    );
    for (labels, count) in externals {
        samples.add(
            "spindle_external_causes_total",
            &labels,
            Value::Number(count),
        );
    }
    if !answers.is_empty() {
        let accepted = accepting(host, &components);
        for ([command, outcome, source], timed) in answers {
            let (component, domain) = accepted.get(command.as_str()).copied().unwrap_or_default();
            let cause = format!("{command}/{outcome}");
            samples.add(
                "spindle_external_answer_duration_seconds",
                &[component, domain, "external", &cause, source.as_str()],
                Value::Buckets {
                    counts: timed.counts,
                    sum_us: Some(timed.sum_us),
                },
            );
        }
    }
    let declared = match mode {
        SeriesMode::PerCommand => HashSet::new(),
        SeriesMode::Aggregated => declared_outcomes(host, &components),
    };
    for (mut labels, count) in refusals {
        let [_, command, refusal] = &labels;
        if declared.contains(&(command.as_str(), refusal.as_str())) {
            labels[2] = String::new();
        }
        samples.add(
            "spindle_bound_refusals_total",
            &labels,
            Value::Number(count),
        );
    }
    if let Some(seed) = seed {
        for (counted, count) in [
            ("sent", seed.sent),
            ("applied", seed.applied),
            ("already_there", seed.already_there),
            ("refused", seed.refused),
        ] {
            samples.add(
                "spindle_seed_commands_total",
                &[counted],
                Value::Number(count),
            );
        }
    }
    queued(&mut samples, recorder, &host.queues(), host.clock());
    if let Some(micros) = scraped_us {
        samples.add(
            "spindle_metrics_scrape_duration_seconds",
            &[] as &[&str],
            Value::Seconds(micros),
        );
    }
    samples.add(
        "spindle_metrics_series_mode",
        &[mode.name()],
        Value::Number(1),
    );
    for (exported, count) in ["sent", "failed", "dropped"].into_iter().zip(exports) {
        if count > 0 {
            samples.add(
                "spindle_trace_exports_total",
                &[exported],
                Value::Number(count),
            );
        }
    }
    samples.text()
}

/// Adds the gauges of what waits (`story:queue-families`) to `samples`, from `queues`, the
/// snapshot the host last published, read at `clock`'s instant: an outbox's age is the clock's
/// civil time less the instant its oldest envelope was staged, 0 where none waits or that instant
/// is later, and a periodic binding has a tick pending where the instant from which one is
/// pending is at or before the clock's. A series is written from the first scrape that finds it
/// non-zero, then on every scrape, as `recorder` remembers it ([`Recorder::observed_queues`]).
fn queued(samples: &mut Samples, recorder: &Recorder, queues: &Queues, clock: &dyn Clock) {
    let (now, wall) = (clock.now(), clock.wall());
    let count = |held: usize| u64::try_from(held).unwrap_or(u64::MAX);
    let mut gauges: Vec<Gauge<'_>> = Vec::new();
    for outbox in &queues.outboxes {
        let age_us = outbox
            .oldest
            .and_then(|oldest| wall.duration_since(oldest).ok())
            .map_or(0, |age| u64::try_from(age.as_micros()).unwrap_or(u64::MAX));
        gauges.extend(outbox_gauges(
            &outbox.component,
            count(outbox.envelopes),
            age_us,
        ));
    }
    for waiting in &queues.unacknowledged {
        gauges.push(binding_gauge(
            UNACKNOWLEDGED,
            &waiting.component,
            &waiting.domain,
            &waiting.binding,
            count(waiting.envelopes),
        ));
    }
    for tick in &queues.ticks {
        gauges.push(binding_gauge(
            PENDING_TICKS,
            &tick.component,
            &tick.domain,
            &tick.binding,
            u64::from(tick.from.is_some_and(|from| from <= now)),
        ));
    }
    let series = gauges
        .into_iter()
        .map(|(family, labels, value, sample)| {
            let key = format!("{family}\u{0}{}", labels.join("\u{0}"));
            (key, value > 0, (family, labels, sample))
        })
        .collect();
    for (family, labels, sample) in recorder.observed_queues(series) {
        samples.add(family, &labels, sample);
    }
}

/// The family of the unacknowledged envelopes of a binding.
const UNACKNOWLEDGED: &str = "spindle_binding_unacknowledged_envelopes";
/// The family of a periodic binding's pending tick.
const PENDING_TICKS: &str = "spindle_timer_pending_ticks";

/// One queue gauge: its family, its label values, its value and the sample it is written as.
type Gauge<'a> = (&'static str, Vec<&'a str>, u64, Value);

/// The two gauges of `component`'s outbox: `envelopes` waiting, the oldest `age_us` old.
fn outbox_gauges(component: &str, envelopes: u64, age_us: u64) -> [Gauge<'_>; 2] {
    [
        (
            "spindle_outbox_envelopes",
            vec![component],
            envelopes,
            Value::Number(envelopes),
        ),
        (
            "spindle_outbox_oldest_age_seconds",
            vec![component],
            age_us,
            Value::Seconds(age_us),
        ),
    ]
}

/// The gauge of `family` for `binding` of `component`, invoking a command of `domain`, at `value`.
fn binding_gauge<'a>(
    family: &'static str,
    component: &'a str,
    domain: &'a str,
    binding: &'a str,
    value: u64,
) -> Gauge<'a> {
    (
        family,
        vec![component, domain, "binding", binding],
        value,
        Value::Number(value),
    )
}

/// Adds the queue gauges of `reading`, an instance of `component`'s reading of what waits in it,
/// to `samples`: every entry it lists, as [`queued`] writes the same values, a binding only where
/// `reportable`, what `component` may report, names it, with the domain it gives.
fn read(
    samples: &mut Samples,
    component: &str,
    reading: &QueueReading,
    reportable: Option<&Reportable>,
) {
    let mut gauges: Vec<Gauge<'_>> = Vec::new();
    if let Some(outbox) = &reading.outbox {
        let [envelopes, age] = outbox_gauges(
            component,
            outbox.envelopes,
            outbox.oldest_age_us.unwrap_or(0),
        );
        gauges.push(envelopes);
        gauges.extend(outbox.oldest_age_us.is_some().then_some(age));
    }
    if let Some(reportable) = reportable {
        for (family, listed, named) in [
            (
                UNACKNOWLEDGED,
                &reading.unacknowledged,
                &reportable.unacknowledged,
            ),
            (
                PENDING_TICKS,
                &reading.pending_ticks,
                &reportable.pending_ticks,
            ),
        ] {
            for gauge in listed {
                if let Some(domain) = named.get(&gauge.binding) {
                    gauges.push(binding_gauge(
                        family,
                        component,
                        domain,
                        &gauge.binding,
                        gauge.value,
                    ));
                }
            }
        }
    }
    for (family, labels, _, sample) in gauges {
        samples.add(family, &labels, sample);
    }
}

/// A component's admission time in whole microseconds, rounded up, and at least 1: a measured
/// duration is never written as 0 (`story:admission-durations`).
fn admitted_us(took: std::time::Duration) -> u64 {
    u64::try_from(took.as_nanos().div_ceil(1_000))
        .unwrap_or(u64::MAX)
        .max(1)
}

/// Every outcome the specification declares, with its command, as the catalogue of each of
/// `components` lists it. An aggregated scrape writes a bound command's `refusal` empty where it
/// is one of them, and keeps the kernel's own error kinds (`broken_invariant`), which do not grow
/// with the specification.
fn declared_outcomes<'a>(host: &'a Reader, components: &[String]) -> HashSet<(&'a str, &'a str)> {
    components
        .iter()
        .filter_map(|component| host.counters(component))
        .flat_map(|counters| &counters.catalogue().counters)
        .filter_map(|counter| match &counter.key {
            Key::Outcome { command, outcome } => Some((command.as_str(), outcome.as_str())),
            _ => None,
        })
        .collect()
}

/// The component that accepts each command and the command's domain, by the command's qualified
/// name, as the catalogue of each of `components` lists its decisions: the labels an external
/// answer is written with.
fn accepting<'a>(
    host: &'a Reader,
    components: &'a [String],
) -> HashMap<&'a str, (&'a str, &'a str)> {
    components
        .iter()
        .filter_map(|component| Some((component, host.counters(component)?)))
        .flat_map(|(component, counters)| {
            counters
                .catalogue()
                .counters
                .iter()
                .filter_map(move |counter| match &counter.key {
                    Key::Decision { domain, command } => {
                        Some((command.as_str(), (component.as_str(), domain.as_str())))
                    }
                    _ => None,
                })
        })
        .collect()
}

/// Adds every counter and histogram of `component`'s `counters` that counted anything to
/// `samples`, each catalogue entry as one sample of its family; one that counted nothing is not
/// written.
fn counted(samples: &mut Samples, component: &str, counters: &Counters) {
    let snapshot = counters.snapshot();
    framed(
        samples,
        component,
        counters.catalogue(),
        &snapshot.counters,
        &snapshot.histograms,
    );
}

/// The values of a snapshot or a frame, each found by its name: at its catalogue position where
/// the name there is the one asked for, as a snapshot of the same catalogue always has it, else
/// through an index of every name, built on the first miss.
struct Named<'a, T> {
    values: &'a [T],
    name: fn(&T) -> &str,
    index: Option<HashMap<&'a str, &'a T>>,
}

impl<'a, T> Named<'a, T> {
    fn of(values: &'a [T], name: fn(&T) -> &str) -> Self {
        Self {
            values,
            name,
            index: None,
        }
    }

    /// The value named `wanted`, looked for first at `position`; `None` where none has that name.
    fn find(&mut self, position: usize, wanted: &str) -> Option<&'a T> {
        let values = self.values;
        let name = self.name;
        if let Some(value) = values.get(position).filter(|value| name(value) == wanted) {
            return Some(value);
        }
        self.index
            .get_or_insert_with(|| values.iter().map(|value| (name(value), value)).collect())
            .get(wanted)
            .copied()
    }
}

/// `counts` as one count per bound of [`DURATION_BOUNDS_US`] and one above the last: a count
/// past those is a value above the last bound, so it is added to the last; a missing one is 0.
/// A snapshot of [`Counters`] has exactly that many; a frame from another sender may not, and
/// one series is still written with one `+Inf` bucket.
fn bucketed(counts: &[u64]) -> Vec<u64> {
    let last = DURATION_BOUNDS_US.len();
    let mut bucketed = vec![0u64; last + 1];
    for (index, count) in counts.iter().enumerate() {
        let at = index.min(last);
        bucketed[at] = bucketed[at].saturating_add(*count);
    }
    bucketed
}

/// Adds every counter and histogram of `component` that counted anything to `samples`: the
/// values `counters` and `histograms` hold, as a snapshot of the component's [`Counters`] or a
/// frame of one of its instances carries them, each matched to its `catalogue` entry by name and
/// written as one sample of the entry's family. A value the catalogue does not name is not
/// written, nor is a histogram whose bounds are not [`DURATION_BOUNDS_US`] (its counts are read by
/// [`bucketed`]), nor a value that counted nothing.
fn framed(
    samples: &mut Samples,
    component: &str,
    catalogue: &Catalogue,
    counters: &[CounterValue],
    histograms: &[HistogramValue],
) {
    let mut values = Named::of(counters, |value| value.name.as_str());
    let mut histograms = Named::of(histograms, |histogram| histogram.name.as_str());
    let (mut counter_at, mut histogram_at) = (0, 0);
    for counter in &catalogue.counters {
        let value = match counter.kind {
            Kind::Counter => {
                counter_at += 1;
                match values.find(counter_at - 1, &counter.name) {
                    Some(value) => Value::Number(value.value),
                    None => continue,
                }
            }
            Kind::Histogram => {
                histogram_at += 1;
                match histograms.find(histogram_at - 1, &counter.name) {
                    Some(histogram) if histogram.bounds == DURATION_BOUNDS_US => Value::Buckets {
                        counts: bucketed(&histogram.counts),
                        sum_us: Some(histogram.sum_us),
                    },
                    _ => continue,
                }
            }
        };
        if value.uncounted() {
            continue;
        }
        let (family, labels): (&'static str, Vec<&str>) = match &counter.key {
            Key::Outcome { command, outcome } => (
                "spindle_commands_total",
                vec![command.as_str(), outcome.as_str()],
            ),
            Key::Failed { command, failure } => (
                "spindle_command_failures_total",
                vec![command.as_str(), failure.as_str()],
            ),
            Key::Duration { command } => {
                ("spindle_command_duration_seconds", vec![command.as_str()])
            }
            Key::Appended { event } => ("spindle_events_appended_total", vec![event.as_str()]),
            Key::Carried { binding, carried } => (
                "spindle_bindings_total",
                vec![component, binding.as_str(), carried.as_str()],
            ),
            Key::Retried { binding, retried } => (
                "spindle_binding_retries_total",
                vec![binding.as_str(), retried.as_str()],
            ),
            Key::Timed { binding, timed } => (
                "spindle_timer_ticks_total",
                vec![binding.as_str(), timed.as_str()],
            ),
            Key::RowsWritten => ("spindle_store_rows_written_total", vec![component]),
            Key::BytesWritten => ("spindle_store_bytes_written_total", vec![component]),
            Key::Decision { domain, command } => (
                "spindle_command_decision_duration_seconds",
                vec![component, domain.as_str(), "command", command.as_str()],
            ),
            Key::Stored { domain, name, op } => (
                match op {
                    StoreOp::Read => "spindle_store_read_duration_seconds",
                    StoreOp::Append | StoreOp::AppendEvent => {
                        "spindle_store_append_duration_seconds"
                    }
                },
                vec![component, domain.as_str(), op.kind(), name.as_str()],
            ),
            Key::ViewReads { domain, view, read } => (
                "spindle_view_reads_total",
                vec![
                    component,
                    domain.as_str(),
                    "view",
                    view.as_str(),
                    read.as_str(),
                ],
            ),
            Key::ViewDuration { domain, view } => (
                "spindle_view_read_duration_seconds",
                vec![component, domain.as_str(), "view", view.as_str()],
            ),
            Key::RowsReturned { domain, view } => (
                "spindle_view_rows_returned_total",
                vec![component, domain.as_str(), "view", view.as_str()],
            ),
            Key::Delivery { domain, binding } => (
                "spindle_binding_delivery_duration_seconds",
                vec![component, domain.as_str(), "binding", binding.as_str()],
            ),
            Key::TickLag { domain, binding } => (
                "spindle_timer_tick_lag_seconds",
                vec![component, domain.as_str(), "binding", binding.as_str()],
            ),
        };
        samples.add(family, &labels, value);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::{FAMILIES, families, seconds};

    /// The families the observe model specifies, read from its fixture.
    fn specified() -> Value {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ess/fixtures/observe/metrics/families.json"
        );
        serde_json::from_str(&std::fs::read_to_string(path).expect("the families are read"))
            .expect("the families are JSON")
    }

    /// story:metric-families-route: `GET /__spindle/metrics/families` answers the fixture.
    #[test]
    fn the_families_are_the_specified_families() {
        assert_eq!(families(), specified());
    }

    /// story:binding-external-timer-durations D4, D5, D6: the families answer lists the three
    /// duration histograms at their levels, labelled with the vocabulary; 33 families with the
    /// four queue gauges of story:queue-families (D6) and the trace exports of
    /// story:otlp-trace-export (D6).
    #[test]
    fn the_binding_external_and_timer_durations_are_listed() {
        let answer = families();
        let listed = answer["families"].as_array().expect("a list");
        assert_eq!(listed.len(), 33);
        for (name, level, labels) in [
            (
                "spindle_binding_delivery_duration_seconds",
                "binding",
                &["component", "domain", "kind", "name"][..],
            ),
            (
                "spindle_external_answer_duration_seconds",
                "external",
                &["component", "domain", "kind", "name", "source"][..],
            ),
            (
                "spindle_timer_tick_lag_seconds",
                "timer",
                &["component", "domain", "kind", "name"][..],
            ),
        ] {
            let family = listed
                .iter()
                .find(|family| family["name"] == name)
                .unwrap_or_else(|| panic!("{name} is listed: {answer}"));
            assert_eq!(family["kind"], "histogram", "{name}");
            assert_eq!(family["level"], level, "{name}");
            assert_eq!(family["unit"], "seconds", "{name}");
            assert_eq!(family["labels"], serde_json::json!(labels), "{name}");
        }
    }

    /// The type `name` of the observe model, read from its generated schema.
    fn specified_type(name: &str) -> Value {
        let path = format!(
            "{}/../../ess/generated/jsonschema/schema/types/{name}.schema.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let schema: Value = serde_json::from_str(
            &std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}")),
        )
        .expect("the schema is JSON");
        schema["$defs"][name].clone()
    }

    /// story:observe-label-vocabulary: the label vocabulary, and the rule that bounds the
    /// cardinality of a family whose labels all come from it by the model.
    #[test]
    fn the_label_vocabulary_is_the_specified_vocabulary() {
        let vocabulary = specified_type("spindle.observe.MetricLabel");
        assert_eq!(
            vocabulary["enum"],
            serde_json::json!(["domain", "component", "kind", "name"])
        );
        assert_eq!(
            specified_type("spindle.observe.MetricLabelKind")["enum"],
            serde_json::json!([
                "entity", "command", "view", "event", "external", "binding", "console"
            ])
        );
        let description = vocabulary["description"]
            .as_str()
            .expect("the vocabulary is described");
        assert!(
            description.contains(
                "No label value is an entity identity, an actor, a path value or anything else \
                 the model does not declare"
            ),
            "{description}"
        );
    }

    /// The labels an aggregated scrape keeps, each with what its values are: a new label of a
    /// family is one of these or of [`SPECIFIED_LABELS`](super::SPECIFIED_LABELS).
    const KEPT_LABELS: [&str; 15] = [
        // The nine methods RFC 9110 registers and `other`.
        "method",
        // `command`, `view` or `console` of a request, empty unrouted; `command`, `entity` or
        // `event` of a decision or store histogram (`spindle.observe.MetricLabelKind`).
        "kind",
        // The six request classes.
        "class",
        // `1xx` to `5xx`.
        "status_class",
        // The kernel's failure kinds.
        "failure",
        // The components the run places, not its commands.
        "component",
        // sent, delivered, redelivered, dropped.
        "carried",
        // attempted, exhausted.
        "retried",
        // fired, late, dropped.
        "timed",
        // world, file, default, call, unanswered.
        "source",
        // The kernel's error kind of a rejected bound command; a refusing outcome the
        // specification declares is written empty ([`declared_outcomes`](super::declared_outcomes)).
        "refusal",
        // sent, applied, already_there, refused.
        "counted",
        // per-command, aggregated.
        "mode",
        // answered, refused (story:view-read-families).
        "result",
        // sent, failed, dropped (story:otlp-trace-export).
        "exported",
    ];

    /// story:metrics-series-bounded: in the aggregated mode every label whose value comes from
    /// the specification is written empty and equal label sets are summed; every other label
    /// keeps its value. The per-command mode writes each value as its own series.
    #[test]
    fn an_aggregated_scrape_drops_the_specified_labels() {
        use super::{DURATION_BOUNDS_US, SPECIFIED_LABELS, Samples, SeriesMode, Value as Sample};

        let mut aggregated = Samples::of(SeriesMode::Aggregated);
        let mut per_command = Samples::of(SeriesMode::PerCommand);
        for family in FAMILIES {
            for label in family.labels {
                assert!(
                    SPECIFIED_LABELS.contains(label) || KEPT_LABELS.contains(label),
                    "{}: the label {label} is either specified or kept",
                    family.name
                );
            }
            for specification in ["a", "b"] {
                let values = family
                    .labels
                    .iter()
                    .map(|label| {
                        if SPECIFIED_LABELS.contains(label) {
                            format!("x.{specification}.{label}")
                        } else {
                            format!("{label}-value")
                        }
                    })
                    .collect::<Vec<_>>();
                let value = if family.kind == "histogram" {
                    Sample::Buckets {
                        counts: vec![1; DURATION_BOUNDS_US.len() + 1],
                        sum_us: Some(5),
                    }
                } else {
                    Sample::Number(2)
                };
                aggregated.add(family.name, &values, value.clone());
                per_command.add(family.name, &values, value);
            }
        }
        let text = aggregated.text();
        assert!(
            !text.contains("x."),
            "no specified value is written:\n{text}"
        );
        for line in [
            r#"spindle_http_requests_total{method="method-value",route="",operation="",kind="kind-value",class="class-value",status_class="status_class-value"} 4"#,
            r#"spindle_http_request_duration_seconds_count{method="method-value",route="",domain="",kind="kind-value",name=""} 26"#,
            r#"spindle_http_request_duration_seconds_sum{method="method-value",route="",domain="",kind="kind-value",name=""} 0.00001"#,
            r#"spindle_commands_total{command="",outcome=""} 4"#,
            r#"spindle_command_failures_total{command="",failure="failure-value"} 4"#,
            r#"spindle_command_duration_seconds_count{command=""} 26"#,
            r#"spindle_events_appended_total{event=""} 4"#,
            r#"spindle_bindings_total{component="component-value",binding="",carried="carried-value"} 4"#,
            r#"spindle_binding_retries_total{binding="",retried="retried-value"} 4"#,
            r#"spindle_timer_ticks_total{binding="",timed="timed-value"} 4"#,
            r#"spindle_store_rows_written_total{component="component-value"} 4"#,
            r#"spindle_entity_rows{entity=""} 4"#,
            r#"spindle_external_causes_total{command="",outcome="",source="source-value"} 4"#,
            r#"spindle_bound_refusals_total{binding="",command="",refusal="refusal-value"} 4"#,
            r#"spindle_seed_commands_total{counted="counted-value"} 4"#,
            // story:store-and-kernel-durations: `domain` and `name` come from the specification.
            r#"spindle_command_decision_duration_seconds_count{component="component-value",domain="",kind="kind-value",name=""} 26"#,
            r#"spindle_store_read_duration_seconds_count{component="component-value",domain="",kind="kind-value",name=""} 26"#,
            r#"spindle_store_append_duration_seconds_count{component="component-value",domain="",kind="kind-value",name=""} 26"#,
            // story:admission-durations: `component` is kept.
            r#"spindle_admission_duration_seconds{component="component-value"} 4"#,
            // story:view-read-families: `domain` and `name` come from the specification,
            // `result` is kept.
            r#"spindle_view_reads_total{component="component-value",domain="",kind="kind-value",name="",result="result-value"} 4"#,
            r#"spindle_view_read_duration_seconds_count{component="component-value",domain="",kind="kind-value",name=""} 26"#,
            r#"spindle_view_rows_returned_total{component="component-value",domain="",kind="kind-value",name=""} 4"#,
        ] {
            assert!(text.lines().any(|held| held == line), "{line}:\n{text}");
        }
        let kept = per_command.text();
        for specification in ["a", "b"] {
            let line = format!(
                r#"spindle_commands_total{{command="x.{specification}.command",outcome="x.{specification}.outcome"}} 2"#
            );
            assert!(kept.lines().any(|held| held == line), "{line}:\n{kept}");
        }
        let series = |text: &str, family: &str| {
            text.lines()
                .filter(|line| {
                    line.strip_prefix(family)
                        .is_some_and(|rest| rest.starts_with(['{', ' ']))
                })
                .count()
        };
        for family in FAMILIES.iter().filter(|family| family.kind != "histogram") {
            let specified = family
                .labels
                .iter()
                .any(|label| SPECIFIED_LABELS.contains(label));
            assert_eq!(series(&text, family.name), 1, "{}:\n{text}", family.name);
            assert_eq!(
                series(&kept, family.name),
                if specified { 2 } else { 1 },
                "{}:\n{kept}",
                family.name
            );
        }
    }

    #[test]
    fn a_duration_bound_is_written_in_seconds() {
        assert_eq!(seconds(10), "0.00001");
        assert_eq!(seconds(250), "0.00025");
        assert_eq!(seconds(250_000), "0.25");
        assert_eq!(seconds(1_000_000), "1");
        assert_eq!(seconds(2_500_001), "2.500001");
        assert_eq!(seconds(0), "0");
    }

    /// story:admission-durations: an admission time is written in whole microseconds rounded up,
    /// never as 0.
    #[test]
    fn an_admission_time_is_rounded_up_to_a_whole_microsecond() {
        use std::time::Duration;

        use super::admitted_us;

        assert_eq!(admitted_us(Duration::ZERO), 1);
        assert_eq!(admitted_us(Duration::from_nanos(1)), 1);
        assert_eq!(admitted_us(Duration::from_nanos(1_000)), 1);
        assert_eq!(admitted_us(Duration::from_nanos(1_001)), 2);
        assert_eq!(admitted_us(Duration::from_nanos(15_911)), 16);
        assert_eq!(admitted_us(Duration::from_secs(2)), 2_000_000);
    }

    /// The samples and their text as 0.11.0 wrote them, word for word: each series found by a
    /// search of every series of its family, and each line's labels escaped again
    /// (`story:metrics-read-without-scan`).
    mod reference {
        use std::fmt::Write as _;

        use super::super::{DURATION_BOUNDS_US, FAMILIES, Value, help, seconds};

        #[derive(Default)]
        pub(super) struct Samples {
            families: std::collections::BTreeMap<&'static str, Vec<(Vec<String>, Value)>>,
        }

        impl Samples {
            pub(super) fn add(&mut self, family: &'static str, labels: Vec<String>, value: Value) {
                let series = self.families.entry(family).or_default();
                match series.iter_mut().find(|(held, _)| *held == labels) {
                    Some((_, held)) => held.add(value),
                    None => series.push((labels, value)),
                }
            }

            pub(super) fn text(&self) -> String {
                let mut text = String::new();
                for family in FAMILIES {
                    let _ = writeln!(text, "# HELP {} {}", family.name, help(family.summary));
                    let _ = writeln!(text, "# TYPE {} {}", family.name, family.kind);
                    for (values, value) in self.families.get(family.name).into_iter().flatten() {
                        let labels = family
                            .labels
                            .iter()
                            .zip(values)
                            .map(|(label, value)| (*label, value.as_str()))
                            .collect::<Vec<_>>();
                        write_sample(&mut text, family.name, &labels, value);
                    }
                }
                text
            }
        }

        fn write_sample(text: &mut String, name: &str, labels: &[(&str, &str)], value: &Value) {
            match value {
                Value::Number(value) => {
                    let _ = writeln!(text, "{name}{} {value}", series(labels, None));
                }
                Value::Seconds(micros) => {
                    let _ = writeln!(text, "{name}{} {}", series(labels, None), seconds(*micros));
                }
                Value::Buckets { counts, sum_us } => {
                    let mut cumulative = 0u64;
                    for (index, count) in counts.iter().enumerate() {
                        cumulative = cumulative.saturating_add(*count);
                        let bound = DURATION_BOUNDS_US
                            .get(index)
                            .map_or_else(|| "+Inf".to_owned(), |bound| seconds(*bound));
                        let _ = writeln!(
                            text,
                            "{name}_bucket{} {cumulative}",
                            series(labels, Some(&bound))
                        );
                    }
                    if let Some(sum_us) = sum_us {
                        let _ = writeln!(
                            text,
                            "{name}_sum{} {}",
                            series(labels, None),
                            seconds(*sum_us)
                        );
                    }
                    let _ = writeln!(text, "{name}_count{} {cumulative}", series(labels, None));
                }
            }
        }

        fn series(labels: &[(&str, &str)], le: Option<&str>) -> String {
            let mut pairs = labels
                .iter()
                .map(|(label, value)| format!("{label}=\"{}\"", escaped(value)))
                .collect::<Vec<_>>();
            if let Some(le) = le {
                pairs.push(format!("le=\"{le}\""));
            }
            if pairs.is_empty() {
                String::new()
            } else {
                format!("{{{}}}", pairs.join(","))
            }
        }

        fn escaped(value: &str) -> String {
            value
                .replace('\\', r"\\")
                .replace('"', "\\\"")
                .replace('\n', r"\n")
        }
    }

    #[test]
    fn the_exposition_is_written_byte_for_byte_as_before() {
        use super::{Samples, Value as Sample};

        let buckets = |offset: u64, sum_us: Option<u64>| Sample::Buckets {
            counts: (0..=12).map(|index| (index * 7 + offset) % 5).collect(),
            sum_us,
        };
        let labelled = |values: &[&str]| values.iter().map(|value| (*value).to_owned()).collect();
        let added: Vec<(&'static str, Vec<String>, Sample)> = vec![
            (
                "spindle_http_requests_total",
                labelled(&["GET", "/a/{b}", "x.y.Z", "view", "served", "2xx"]),
                Sample::Number(3),
            ),
            (
                "spindle_http_request_duration_seconds",
                Vec::new(),
                buckets(1, Some(2_500_001)),
            ),
            (
                "spindle_commands_total",
                labelled(&["x.y.Open", "opened"]),
                Sample::Number(1),
            ),
            (
                "spindle_commands_total",
                labelled(&["x.y.Take", "a \"quoted\" \\ back\nline"]),
                Sample::Number(4),
            ),
            (
                "spindle_commands_total",
                labelled(&["x.y.Open", "opened"]),
                Sample::Number(6),
            ),
            (
                "spindle_command_duration_seconds",
                labelled(&["x.y.Open"]),
                buckets(2, None),
            ),
            (
                "spindle_command_duration_seconds",
                labelled(&["x.y.Take"]),
                buckets(3, Some(10)),
            ),
            (
                "spindle_command_duration_seconds",
                labelled(&["x.y.Open"]),
                buckets(4, None),
            ),
            (
                "spindle_entity_rows",
                labelled(&["x.y.Desk"]),
                Sample::Number(0),
            ),
            ("spindle_resets_total", Vec::new(), Sample::Number(2)),
            ("spindle_resets_total", Vec::new(), Sample::Number(5)),
        ];
        let mut samples = Samples::default();
        let mut before = reference::Samples::default();
        for (family, labels, value) in added {
            samples.add(family, &labels, value.clone());
            before.add(family, labels, value);
        }
        let text = samples.text();
        assert_eq!(text, before.text());
        assert!(
            text.contains(r#"spindle_commands_total{command="x.y.Open",outcome="opened"} 7"#),
            "{text}"
        );
        assert!(
            text.contains(r#"outcome="a \"quoted\" \\ back\nline"} 4"#),
            "{text}"
        );
    }

    /// story:control-process-metrics D10: counters recorded on a `Counters` and written through
    /// `counted`, as a served run writes them, and a frame of the same snapshot written as the
    /// control process writes it give the same sample lines but for the `placement` label.
    #[test]
    fn a_frame_is_written_as_its_counters_are() {
        use std::time::{Duration, Instant};

        use spindle_telemetry::{
            Counters, Frame, Key, Outcome, Record, ResourceReading, Telemetry as _,
        };

        use super::{Samples, SeriesMode, counted, deployment_exposition};

        let rally = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/rally/ess");
        let loaded = spindle_spec::load(std::path::Path::new(rally)).expect("rally compiles");
        let catalogue =
            spindle_telemetry::catalogue(&loaded.ir, "rally-table").expect("rally-table exists");
        let counters = Counters::new(catalogue.clone());
        let elapsed = Duration::from_micros(120);
        let started = Instant::now();
        for counter in &catalogue.counters {
            match &counter.key {
                Key::Outcome { command, outcome } => counters.record(Record::Command {
                    command,
                    outcome: Outcome::Declared(outcome),
                    elapsed,
                }),
                Key::Failed { command, failure } => counters.record(Record::Command {
                    command,
                    outcome: Outcome::Failed(*failure),
                    elapsed,
                }),
                Key::Appended { event } => counters.record(Record::Appended { event }),
                Key::Carried { binding, carried } => counters.record(Record::Carried {
                    binding,
                    carried: *carried,
                }),
                Key::Retried { binding, retried } => counters.record(Record::Retried {
                    binding,
                    retried: *retried,
                }),
                Key::Timed { binding, timed } => counters.record(Record::Timed {
                    binding,
                    timed: *timed,
                    count: 2,
                }),
                Key::RowsWritten => counters.record(Record::Written {
                    rows: 2,
                    bytes: 300,
                }),
                Key::Decision { command, .. } => counters.record(Record::Decided {
                    command,
                    started,
                    elapsed,
                }),
                Key::Stored { name, op, .. } => counters.record(Record::Stored {
                    name,
                    op: *op,
                    started,
                    elapsed,
                }),
                Key::ViewReads { view, read, .. } => counters.record(Record::Viewed {
                    view,
                    read: *read,
                    rows: 3,
                    started,
                    elapsed,
                }),
                Key::Delivery { binding, .. } => counters.record(Record::Delivered {
                    binding,
                    started,
                    elapsed,
                }),
                Key::TickLag { binding, .. } => counters.record(Record::TickLag {
                    binding,
                    deadline: started,
                    lag: elapsed,
                }),
                Key::Duration { .. }
                | Key::BytesWritten
                | Key::ViewDuration { .. }
                | Key::RowsReturned { .. } => {}
            }
        }

        let mut served = Samples::of(SeriesMode::PerCommand);
        counted(&mut served, "rally-table", &counters);
        let served = served.text();
        let snapshot = counters.snapshot();
        let frame = Frame {
            instance_id: "table-0".to_owned(),
            sequence: 4,
            at: "2026-11-29T10:00:00Z".to_owned(),
            period_ms: 1000,
            counters: snapshot.counters,
            histograms: snapshot.histograms,
            recent: Vec::new(),
            resources: ResourceReading {
                cpu_seconds: 0.0,
                memory_bytes: 0,
                cpu_share: None,
                memory_share: None,
            },
            dropped_frames: 0,
            queues: None,
        };
        let framed = deployment_exposition(
            [("table-0", &catalogue, &frame)],
            &super::ReportableQueues::default(),
        );

        let samples = |text: &str| {
            text.lines()
                .filter(|line| !line.starts_with('#'))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let served = samples(&served);
        let framed = samples(&framed);
        for line in &framed {
            assert!(line.contains(r#"placement="table-0""#), "{line}");
        }
        let unlabelled = framed
            .iter()
            .map(|line| {
                line.replace(r#",placement="table-0""#, "")
                    .replace(r#"{placement="table-0"}"#, "")
                    .replace(r#"{placement="table-0","#, "{")
            })
            .collect::<Vec<_>>();
        assert_eq!(unlabelled, served);
        for family in [
            "spindle_commands_total",
            "spindle_command_failures_total",
            "spindle_command_duration_seconds_count",
            "spindle_command_decision_duration_seconds_count",
            "spindle_events_appended_total",
            "spindle_store_rows_written_total",
            "spindle_store_bytes_written_total",
            "spindle_store_read_duration_seconds_count",
            "spindle_store_append_duration_seconds_count",
            "spindle_view_reads_total",
            "spindle_view_read_duration_seconds_count",
            "spindle_view_rows_returned_total",
            "spindle_binding_delivery_duration_seconds_count",
            "spindle_timer_tick_lag_seconds_count",
        ] {
            assert!(
                served.iter().any(|line| line.starts_with(family)),
                "{family} is counted:\n{}",
                served.join("\n")
            );
        }
        assert!(
            framed.contains(
                &r#"spindle_commands_total{command="rally.table.OpenMatch",outcome="opened",placement="table-0"} 1"#
                    .to_owned()
            ),
            "{}",
            framed.join("\n")
        );
    }

    /// story:control-process-metrics D2, D9: the families answer of the control process lists
    /// exactly the families a frame feeds, each with `placement` as its last label, as the
    /// exposition types them.
    #[test]
    fn the_deployment_families_are_those_a_frame_feeds() {
        use super::{FRAMED, deployment_exposition, deployment_families};

        let answer = deployment_families();
        let listed = answer["families"]
            .as_array()
            .expect("a list")
            .iter()
            .map(|family| {
                assert_eq!(
                    family["labels"].as_array().and_then(|labels| labels.last()),
                    Some(&Value::from("placement")),
                    "{family}"
                );
                (
                    family["name"].as_str().expect("a name").to_owned(),
                    family["kind"].as_str().expect("a kind").to_owned(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(listed.len(), FRAMED.len());
        // story:deployed-queue-gauges: the four queue gauges are among them.
        assert_eq!(listed.len(), 21, "{listed:?}");
        for gauge in [
            "spindle_outbox_envelopes",
            "spindle_outbox_oldest_age_seconds",
            "spindle_binding_unacknowledged_envelopes",
            "spindle_timer_pending_ticks",
        ] {
            assert!(
                listed.contains(&(gauge.to_owned(), "gauge".to_owned())),
                "{gauge}: {listed:?}"
            );
        }
        let typed = deployment_exposition([], &super::ReportableQueues::default())
            .lines()
            .filter_map(|line| line.strip_prefix("# TYPE "))
            .map(|rest| {
                let (name, kind) = rest.split_once(' ').expect("a kind");
                (name.to_owned(), kind.to_owned())
            })
            .collect::<Vec<_>>();
        assert_eq!(listed, typed);
        for (name, _) in &listed {
            assert!(FRAMED.contains(&name.as_str()), "{name}");
        }
    }

    /// story:queue-families: the gauges of what waits in a served run, written from the queue
    /// snapshot the host publishes (D1-D8).
    mod queues {
        use std::io::{Read as _, Write as _};
        use std::net::{TcpListener, TcpStream};
        use std::path::{Path, PathBuf};
        use std::sync::Arc;
        use std::time::Duration;

        use ess_compiler::EssIr;
        use serde_json::{Map, Value, json};
        use spindle_capability::Environment;
        use spindle_channel::{Event, Router, Sender, in_process};
        use spindle_host::{Clock, Host, ManualClock, Queues, Reader};
        use spindle_timer::Timer;

        use super::super::{Samples, SeriesMode, exposition, families, queued};
        use crate::Recorder;

        const SOURCE: &str = "notice-source";
        const SINK: &str = "notice-sink";
        /// How long the test's peer waits for one message of the host.
        const PEER_WAIT: Duration = Duration::from_secs(5);
        /// How many calls the host makes for the acknowledgements to arrive, 5 ms apart.
        const CALLS: usize = 400;

        fn root() -> PathBuf {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
        }

        /// The notice system: `notice-source` publishes `Posted`, which `pin-post`, an
        /// `at_least_once` binding, carries to `notice-sink`'s `Pin`.
        fn notice() -> EssIr {
            spindle_spec::load(&root().join("crates/spindle-host/tests/fixtures/adversary/notice"))
                .expect("notice compiles")
                .ir
        }

        /// `examples/environments/laptop.toml` with every store in memory, so a host needs no
        /// state directory, and its bindings carried on `channel`.
        fn environment(channel: &str) -> Environment {
            let path = root().join("examples/environments/laptop.toml");
            let text = std::fs::read_to_string(&path).expect("the environment is read");
            let text = text
                .replace(
                    r#""store.durable" = ["sqlite", "memory"]"#,
                    r#""store.durable" = ["memory"]"#,
                )
                .replace(
                    r#"channel = ["in-process"]"#,
                    &format!(r#"channel = ["{channel}"]"#),
                );
            Environment::parse(&text).expect("an environment")
        }

        fn object(value: Value) -> Map<String, Value> {
            match value {
                Value::Object(map) => map,
                other => panic!("not an object: {other}"),
            }
        }

        fn has(text: &str, line: &str) {
            assert!(text.lines().any(|held| held == line), "{line}:\n{text}");
        }

        /// The queue gauges `queues` writes, scraped by `recorder` at `clock`'s instant.
        fn written(recorder: &Recorder, queues: &Queues, clock: &dyn Clock) -> String {
            let mut samples = Samples::of(SeriesMode::PerCommand);
            queued(&mut samples, recorder, queues, clock);
            samples.text()
        }

        /// The whole exposition a scrape through `reader` writes.
        fn scraped(recorder: &Recorder, reader: &Reader) -> String {
            exposition(recorder, reader, reader.rows().expect("the rows are read"))
        }

        /// A sender of `notice-source` holding three `Posted` envelopes, each staged at `clock`'s
        /// civil time, published and not flushed: what waits in its outbox.
        fn three_staged(ir: &Arc<EssIr>, clock: &ManualClock) -> Sender {
            let router = Router::from_shared(ir).expect("notice routes");
            let mut sender = Sender::new(SOURCE, router).expect("a sender of notice-source");
            let (near, _far) = in_process::pair();
            sender.connect(SINK, near);
            for (position, beat) in [(1, "one"), (2, "two"), (3, "three")] {
                let event = Event {
                    name: "notice.source.Posted".to_owned(),
                    fields: object(json!({"board_id": "b-1", "beat": beat})),
                };
                sender
                    .publish(position, event, clock.wall())
                    .expect("the envelope is staged");
            }
            sender
        }

        /// D3, D8: three envelopes published and not flushed are what waits in the outbox.
        #[test]
        fn the_outbox_depth_is_what_waits() {
            let ir = Arc::new(notice());
            let clock = ManualClock::new();
            let sender = three_staged(&ir, &clock);
            let snapshot = spindle_host::queues(&ir, [(SOURCE, &sender)], &Timer::new(&ir));
            let text = written(&Recorder::new(16), &snapshot, &clock);
            has(
                &text,
                r#"spindle_outbox_envelopes{component="notice-source"} 3"#,
            );
        }

        /// D3: the oldest staged envelope's age is the reader's civil time less its staging
        /// instant.
        #[test]
        fn the_oldest_envelope_ages_on_the_clock() {
            let ir = Arc::new(notice());
            let clock = ManualClock::new();
            let sender = three_staged(&ir, &clock);
            let snapshot = spindle_host::queues(&ir, [(SOURCE, &sender)], &Timer::new(&ir));
            clock.advance(Duration::from_secs(7));
            let text = written(&Recorder::new(16), &snapshot, &clock);
            has(
                &text,
                r#"spindle_outbox_envelopes{component="notice-source"} 3"#,
            );
            has(
                &text,
                r#"spindle_outbox_oldest_age_seconds{component="notice-source"} 7"#,
            );
        }

        /// D4, D8: a rally host's periodic binding whose deadline passed on its clock has a tick
        /// pending until `advance` runs it.
        #[test]
        fn a_pending_tick_is_shown() {
            let loaded =
                spindle_spec::load(&root().join("examples/rally/ess")).expect("rally compiles");
            let clock = Arc::new(ManualClock::new());
            let mut host = Host::new(
                loaded.ir,
                &environment("in-process"),
                clock.clone(),
                Path::new(""),
            )
            .expect("rally is admitted");
            host.start("tick", object(json!({"match_id": "m-1"})))
                .expect("the tick starts");
            let reader = host.reader();
            let recorder = Recorder::new(16);
            let line = |ticks: u64| {
                format!(
                    r#"spindle_timer_pending_ticks{{component="rally-table",domain="rally.table",kind="binding",name="tick"}} {ticks}"#
                )
            };
            clock.advance(Duration::from_secs(1));
            has(&scraped(&recorder, &reader), &line(1));
            host.advance().expect("the tick runs");
            has(&scraped(&recorder, &reader), &line(0));
        }

        /// One message of the link protocol: a 4-byte big-endian length and that much JSON.
        fn message(stream: &mut TcpStream) -> Value {
            let mut prefix = [0_u8; 4];
            stream
                .read_exact(&mut prefix)
                .expect("the host sends a message");
            let mut body = vec![0_u8; u32::from_be_bytes(prefix) as usize];
            stream.read_exact(&mut body).expect("the whole message");
            serde_json::from_slice(&body).expect("the host sends JSON")
        }

        fn send(stream: &mut TcpStream, message: &Value) {
            let body = serde_json::to_vec(message).expect("encodes");
            let mut bytes = u32::try_from(body.len())
                .expect("small")
                .to_be_bytes()
                .to_vec();
            bytes.extend_from_slice(&body);
            stream.write_all(&bytes).expect("the write");
        }

        /// The D8 host after three `Post` commands: `notice-source` alone, its `pin-post`
        /// envelopes carried over TCP to a peer the test writes, which answers `settled` to each
        /// and acknowledges none.
        struct Unacknowledging {
            host: Host,
            /// The peer's end of the link.
            peer: TcpStream,
            /// The ids of the envelopes the peer was sent.
            ids: Vec<u64>,
        }

        fn three_unacknowledged() -> Unacknowledging {
            let mut host = Host::component(
                notice(),
                &environment("tcp"),
                Arc::new(ManualClock::new()),
                Path::new(""),
                SOURCE,
            )
            .expect("notice-source is admitted");
            let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
            host.connect(SINK, listener.local_addr().expect("an address"))
                .expect("the link opens");
            let peer = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().expect("the link arrives");
                stream
                    .set_read_timeout(Some(PEER_WAIT))
                    .expect("a read timeout");
                let hello = message(&mut stream);
                assert_eq!(hello["hello"]["to"], SINK, "{hello}");
                let mut ids = Vec::new();
                while ids.len() < 3 {
                    let frame = message(&mut stream);
                    let id = frame["frame"]["deliver"]["id"]
                        .as_u64()
                        .unwrap_or_else(|| panic!("an envelope: {frame}"));
                    ids.push(id);
                    send(&mut stream, &json!({"settled": 1}));
                }
                (stream, ids)
            });
            for beat in ["one", "two", "three"] {
                host.submit(
                    "notice.source.Post",
                    object(json!({"board_id": "b-1", "beat": beat})),
                )
                .expect("Post runs and its envelope settles");
            }
            let (peer, ids) = peer.join().expect("the peer ends");
            Unacknowledging { host, peer, ids }
        }

        fn pin_post(envelopes: u64) -> String {
            format!(
                r#"spindle_binding_unacknowledged_envelopes{{component="notice-source",domain="notice.sink",kind="binding",name="pin-post"}} {envelopes}"#
            )
        }

        /// D1, D8: what the peer settled and did not acknowledge is seen by a scrape through
        /// the host's reader, on another thread's view of the host.
        #[test]
        fn a_peer_that_does_not_acknowledge_is_seen_by_the_scrape() {
            let run = three_unacknowledged();
            let reader = run.host.reader();
            has(&scraped(&Recorder::new(16), &reader), &pin_post(3));
        }

        /// D1, D5: once the peer acknowledges and the host's next call runs `settle_remote`, the
        /// series the scrape found non-zero is written at 0; a scrape that never found it
        /// non-zero does not write it.
        #[test]
        fn acknowledged_envelopes_leave_the_gauges() {
            let mut run = three_unacknowledged();
            let reader = run.host.reader();
            let recorder = Recorder::new(16);
            has(&scraped(&recorder, &reader), &pin_post(3));
            for id in &run.ids {
                send(&mut run.peer, &json!({"frame": {"acknowledge": id}}));
            }
            for _ in 0..CALLS {
                run.host.deliver().expect("the host reads its link");
                let waiting = reader
                    .queues()
                    .unacknowledged
                    .iter()
                    .map(|binding| binding.envelopes)
                    .sum::<usize>();
                if waiting == 0 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            has(&scraped(&recorder, &reader), &pin_post(0));
            let fresh = scraped(&Recorder::new(16), &reader);
            assert!(
                !fresh.contains("spindle_binding_unacknowledged_envelopes{"),
                "a series never found non-zero is not written:\n{fresh}"
            );
        }

        /// story:deployed-queue-gauges D2: what each component may report, derived from the
        /// specification: an `at_least_once` binding whose event it publishes, a periodic binding
        /// whose command it accepts, each with the domain of the command it invokes.
        #[test]
        fn reportable_queues_names_what_each_component_may_report() {
            use std::collections::BTreeMap;

            use crate::reportable_queues;

            let binding =
                |name: &str, domain: &str| BTreeMap::from([(name.to_owned(), domain.to_owned())]);
            let notice = reportable_queues(&notice());
            let source = notice.of(SOURCE).expect("notice-source is a component");
            assert_eq!(source.unacknowledged, binding("pin-post", "notice.sink"));
            assert!(source.pending_ticks.is_empty(), "{source:?}");
            let sink = notice.of(SINK).expect("notice-sink is a component");
            assert!(
                sink.unacknowledged.is_empty() && sink.pending_ticks.is_empty(),
                "{sink:?}"
            );

            let rally = spindle_spec::load(&root().join("examples/rally/ess"))
                .expect("rally compiles")
                .ir;
            let rally = reportable_queues(&rally);
            let table = rally.of("rally-table").expect("rally-table is a component");
            assert_eq!(table.pending_ticks, binding("tick", "rally.table"));
            for component in ["rally-table", "rally-player-west", "rally-player-east"] {
                let reportable = rally
                    .of(component)
                    .unwrap_or_else(|| panic!("{component} is a component"));
                assert!(
                    reportable.unacknowledged.is_empty(),
                    "{component}: every rally event binding is at_most_once: {reportable:?}"
                );
                if component != "rally-table" {
                    assert!(reportable.pending_ticks.is_empty(), "{reportable:?}");
                }
            }
        }

        /// story:deployed-queue-gauges D2, D4: the control process writes an instance's reading
        /// as a served run writes the same snapshot, `placement` appended, and only the bindings
        /// the instance's component may report.
        #[test]
        fn a_frame_reading_is_written_as_a_served_run_writes_its_queues() {
            use spindle_host::{Outboxed, PendingTick, QueueListing, Unacknowledged};
            use spindle_telemetry::{BindingGauge, Frame, ResourceReading};

            use crate::{ReportableQueues, deployment_exposition, reportable_queues};

            let notice_ir = notice();
            let rally_ir = spindle_spec::load(&root().join("examples/rally/ess"))
                .expect("rally compiles")
                .ir;
            let clock = ManualClock::new();
            let staged = clock.wall();
            let pending = clock.now();
            clock.advance(Duration::from_secs(3));
            let instances = [
                (
                    "notice-source-0",
                    SOURCE,
                    &notice_ir,
                    Queues {
                        outboxes: vec![Outboxed {
                            component: SOURCE.to_owned(),
                            envelopes: 2,
                            oldest: Some(staged),
                        }],
                        unacknowledged: vec![Unacknowledged {
                            component: SOURCE.to_owned(),
                            domain: "notice.sink".to_owned(),
                            binding: "pin-post".to_owned(),
                            envelopes: 3,
                        }],
                        ticks: Vec::new(),
                    },
                ),
                (
                    "rally-table-0",
                    "rally-table",
                    &rally_ir,
                    Queues {
                        outboxes: Vec::new(),
                        unacknowledged: Vec::new(),
                        ticks: vec![PendingTick {
                            component: "rally-table".to_owned(),
                            domain: "rally.table".to_owned(),
                            binding: "tick".to_owned(),
                            from: Some(pending),
                        }],
                    },
                ),
            ];
            let mut expected = Vec::new();
            let (mut text, mut unreportable) = (String::new(), String::new());
            for (instance, component, ir, snapshot) in &instances {
                let served = written(&Recorder::new(16), snapshot, &clock);
                for line in served.lines().filter(|line| !line.starts_with('#')) {
                    let (labels, value) = line.rsplit_once("} ").expect("a labelled sample");
                    expected.push(format!(r#"{labels},placement="{instance}"}} {value}"#));
                }
                let mut reading = QueueListing::new().reading(snapshot, &clock);
                for listed in [&mut reading.unacknowledged, &mut reading.pending_ticks] {
                    listed.push(BindingGauge {
                        binding: "no-such-binding".to_owned(),
                        value: 1,
                    });
                }
                let frame = Frame {
                    instance_id: (*instance).to_owned(),
                    sequence: 0,
                    at: "2026-12-01T10:00:00Z".to_owned(),
                    period_ms: 1000,
                    counters: Vec::new(),
                    histograms: Vec::new(),
                    recent: Vec::new(),
                    resources: ResourceReading {
                        cpu_seconds: 0.0,
                        memory_bytes: 0,
                        cpu_share: None,
                        memory_share: None,
                    },
                    dropped_frames: 0,
                    queues: Some(reading),
                };
                let catalogue = spindle_telemetry::catalogue(ir, component).expect("a component");
                text.push_str(&deployment_exposition(
                    [(*instance, &catalogue, &frame)],
                    &reportable_queues(ir),
                ));
                unreportable.push_str(&deployment_exposition(
                    [(*instance, &catalogue, &frame)],
                    &ReportableQueues::default(),
                ));
            }
            assert_eq!(
                expected.len(),
                4,
                "the served run writes four series: {expected:?}"
            );
            for line in [
                r#"spindle_binding_unacknowledged_envelopes{component="notice-source",domain="notice.sink",kind="binding",name="pin-post",placement="notice-source-0"} 3"#,
                r#"spindle_timer_pending_ticks{component="rally-table",domain="rally.table",kind="binding",name="tick",placement="rally-table-0"} 1"#,
            ] {
                has(&text, line);
            }
            let gauges = text
                .lines()
                .filter(|line| {
                    [
                        "spindle_outbox_",
                        "spindle_binding_unacknowledged_envelopes{",
                        "spindle_timer_pending_ticks{",
                    ]
                    .iter()
                    .any(|family| line.starts_with(family))
                })
                .map(str::to_owned)
                .collect::<std::collections::BTreeSet<_>>();
            assert_eq!(
                gauges,
                expected
                    .into_iter()
                    .collect::<std::collections::BTreeSet<_>>(),
                "{text}"
            );
            assert!(!text.contains("no-such-binding"), "{text}");
            assert!(
                !unreportable.contains("spindle_binding_unacknowledged_envelopes{")
                    && !unreportable.contains("spindle_timer_pending_ticks{"),
                "a binding no component may report is not written:\n{unreportable}"
            );
        }

        /// D6: `/__spindle/metrics/families` lists the four gauges at level `queue`, labelled with
        /// the vocabulary.
        #[test]
        fn the_queue_gauges_are_listed() {
            let answer = families();
            let listed = answer["families"].as_array().expect("a list");
            let binding = &["component", "domain", "kind", "name"][..];
            for (name, labels, unit) in [
                ("spindle_outbox_envelopes", &["component"][..], "envelopes"),
                (
                    "spindle_outbox_oldest_age_seconds",
                    &["component"][..],
                    "seconds",
                ),
                (
                    "spindle_binding_unacknowledged_envelopes",
                    binding,
                    "envelopes",
                ),
                ("spindle_timer_pending_ticks", binding, "ticks"),
            ] {
                let family = listed
                    .iter()
                    .find(|family| family["name"] == name)
                    .unwrap_or_else(|| panic!("{name} is listed: {answer}"));
                assert_eq!(family["kind"], "gauge", "{name}");
                assert_eq!(family["level"], "queue", "{name}");
                assert_eq!(family["unit"], unit, "{name}");
                assert_eq!(family["labels"], json!(labels), "{name}");
            }
        }
    }
}
