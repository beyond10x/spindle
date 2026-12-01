//! The trace of one recorded request, a `spindle.observe.Trace` (`spindle-trace/1`), built from
//! the spans its thread collected ([`spindle_telemetry::spans`]) beneath the request's own record,
//! its root (`story:request-span-tree`).
//!
//! Ids (D8): the trace's id is the 32 hexadecimal digits of a version 4 UUID; the span ids are a
//! random base per trace plus each span's index, 16 digits, never 0. Times (D3): every span is
//! timed on the monotonic clock from the instant the listener read the request's head, `head`, and
//! written as `start_us = at_us + floor(start - head)` and
//! `duration_us = floor(end - head) - floor(start - head)`, `at_us` the record's `at` in whole
//! microseconds; the root is the record's own measurement. Flooring offsets keeps every nesting
//! the instants hold. A span's `domain` and `component` are read from the IR as the topology
//! reads them: the domain that declares what its `name` names (of a binding, the invoked
//! command's; of an external cause, its command's), and the component the host ran it in, the
//! root's the one owning its domain.

use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

use ess_compiler::EssIr;
use serde_json::{Map, Value, json};
use spindle_telemetry::Instant;
use spindle_telemetry::spans::{SPANS_MOST, Span, Taken};

/// The format of a trace.
pub(crate) const FORMAT: &str = "spindle-trace/1";

/// What a trace reads of the model: the domain of each name by what it names, and the component
/// owning each domain.
#[derive(Debug, Clone, Default)]
pub(crate) struct Model {
    domains: BTreeMap<(&'static str, String), String>,
    owners: BTreeMap<String, String>,
}

impl Model {
    /// The model of `ir`.
    pub(crate) fn of(ir: &EssIr) -> Self {
        let mut domains = BTreeMap::new();
        for (name, entity) in ir.entities() {
            domains.insert(
                ("entity", name.to_string()),
                entity.domain.name().to_string(),
            );
        }
        for (name, event) in ir.events() {
            domains.insert(("event", name.to_string()), event.domain.name().to_string());
        }
        for (name, view) in ir.views() {
            domains.insert(("view", name.to_string()), view.domain.name().to_string());
        }
        for (name, command) in ir.commands() {
            domains.insert(
                ("command", name.to_string()),
                command.domain.name().to_string(),
            );
        }
        for (name, binding) in ir.bindings() {
            if let Some(domain) = domains
                .get(&("command", binding.command.name().to_string()))
                .cloned()
            {
                domains.insert(("binding", name.to_string()), domain);
            }
        }
        let mut owners = BTreeMap::new();
        for component in ir.components().values() {
            for domain in &component.owns {
                owners.insert(
                    domain.name().to_string(),
                    component.name.as_str().to_owned(),
                );
            }
        }
        Self { domains, owners }
    }

    /// The domain of what `name` names as `kind` says; of an external cause `<command>/<outcome>`,
    /// its command's.
    fn domain(&self, kind: &str, name: &str) -> Option<&String> {
        let (kind, name) = match kind {
            "entity" => ("entity", name),
            "event" => ("event", name),
            "view" => ("view", name),
            "command" => ("command", name),
            "binding" => ("binding", name),
            "external" => (
                "command",
                name.split_once('/').map_or(name, |(command, _)| command),
            ),
            _ => return None,
        };
        self.domains.get(&(kind, name.to_owned()))
    }

    /// The component owning `domain`.
    fn owner(&self, domain: &str) -> Option<&String> {
        self.owners.get(domain)
    }
}

/// The traces a recorder keeps, by id, beside its records, and the model they are read with.
#[derive(Debug, Clone)]
pub(crate) struct Tracing {
    pub(crate) model: Model,
    pub(crate) traces: BTreeMap<String, Value>,
}

/// The root of a trace, the ingress span: the request's record.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Root<'a> {
    /// When the head was read, civil time: the record's `at`.
    pub(crate) at: SystemTime,
    /// The same instant on the monotonic clock.
    pub(crate) head: Instant,
    /// From the head read to the answer: the record's `duration_us`.
    pub(crate) duration: Duration,
    /// `command`, `view` or `console`, or none for an unrouted request.
    pub(crate) kind: Option<&'static str>,
    /// The command or view it routed to.
    pub(crate) name: Option<&'a str>,
    /// Its domain.
    pub(crate) domain: Option<&'a str>,
    /// `ok`, `refused` or `failed`, from the record's class.
    pub(crate) result: &'static str,
}

fn micros(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}

/// A new trace id and the base of its span ids, from version 4 UUIDs.
fn ids() -> (String, u64) {
    let trace = uuid::Uuid::new_v4().simple().to_string();
    let (high, _) = uuid::Uuid::new_v4().as_u64_pair();
    // A base from 1 to the largest value a full trace's last index still fits under: no id is 0.
    let room = u64::MAX - u64::try_from(SPANS_MOST).unwrap_or(u64::MAX);
    (trace, 1 + high % room)
}

/// The trace of the request `root` describes, with the spans `taken` its thread collected: its id
/// and the `spindle.observe.Trace` answered for it.
pub(crate) fn trace(model: &Model, root: &Root<'_>, taken: Option<&Taken>) -> (String, Value) {
    let (trace_id, base) = ids();
    let span_id = |index: usize| format!("{:016x}", base + index as u64);
    let at_us = micros(
        root.at
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default(),
    );
    let offset = |instant: Instant| micros(instant.saturating_duration_since(root.head));

    let mut spans: Vec<(u64, Value)> = Vec::new();
    let mut head = Map::new();
    head.insert("span_id".to_owned(), json!(span_id(0)));
    head.insert("level".to_owned(), json!("ingress"));
    if let Some(kind) = root.kind {
        head.insert("kind".to_owned(), json!(kind));
    }
    if root.kind != Some("console") && root.kind.is_some() {
        if let Some(name) = root.name {
            head.insert("name".to_owned(), json!(name));
        }
        if let Some(domain) = root.domain {
            head.insert("domain".to_owned(), json!(domain));
            if let Some(component) = model.owner(domain) {
                head.insert("component".to_owned(), json!(component));
            }
        }
    }
    head.insert("start_us".to_owned(), json!(at_us));
    head.insert("duration_us".to_owned(), json!(micros(root.duration)));
    head.insert("result".to_owned(), json!(root.result));
    spans.push((0, Value::Object(head)));

    for (index, span) in taken
        .map_or(&[][..], |taken| &taken.spans)
        .iter()
        .enumerate()
    {
        let start = offset(span.start);
        let end = offset(span.end).max(start);
        spans.push((
            start,
            written(
                model,
                span,
                span_id(index + 1),
                span_id(span.parent.map_or(0, |parent| parent + 1)),
                at_us + start,
                end - start,
            ),
        ));
    }
    // Ordered by start; where two start together the one opened first, a parent before its
    // children, stays first.
    spans.sort_by_key(|(start, _)| *start);
    let mut trace = Map::new();
    trace.insert("format".to_owned(), json!(FORMAT));
    trace.insert("trace_id".to_owned(), json!(trace_id));
    trace.insert(
        "spans".to_owned(),
        Value::Array(spans.into_iter().map(|(_, span)| span).collect()),
    );
    if let Some(dropped) = taken
        .map(|taken| taken.dropped)
        .filter(|dropped| *dropped > 0)
    {
        trace.insert("dropped_spans".to_owned(), json!(dropped));
    }
    (trace_id, Value::Object(trace))
}

/// One collected span as the trace writes it.
fn written(
    model: &Model,
    span: &Span,
    span_id: String,
    parent_span_id: String,
    start_us: u64,
    duration_us: u64,
) -> Value {
    let mut written = Map::new();
    written.insert("span_id".to_owned(), json!(span_id));
    written.insert("parent_span_id".to_owned(), json!(parent_span_id));
    written.insert("level".to_owned(), json!(span.level.as_str()));
    if let Some(op) = span.access {
        written.insert(
            "access".to_owned(),
            json!(match op {
                spindle_telemetry::StoreOp::Read => "read",
                spindle_telemetry::StoreOp::Append | spindle_telemetry::StoreOp::AppendEvent => {
                    "append"
                }
            }),
        );
    }
    if let Some(source) = &span.source {
        written.insert("source".to_owned(), json!(&**source));
    }
    written.insert("kind".to_owned(), json!(span.kind));
    written.insert("name".to_owned(), json!(&*span.name));
    let domain = model.domain(span.kind, &span.name);
    if let Some(domain) = domain {
        written.insert("domain".to_owned(), json!(domain));
    }
    let component = span
        .component
        .as_deref()
        .map(str::to_owned)
        .or_else(|| domain.and_then(|domain| model.owner(domain)).cloned());
    if let Some(component) = component {
        written.insert("component".to_owned(), json!(component));
    }
    written.insert("start_us".to_owned(), json!(start_us));
    written.insert("duration_us".to_owned(), json!(duration_us));
    written.insert("result".to_owned(), json!(span.result.as_str()));
    Value::Object(written)
}
