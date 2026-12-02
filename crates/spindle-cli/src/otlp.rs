//! `[observe] otlp_traces`: a served `run --observe --observe-traces` exports each trace it
//! records to the `[http.<name>]` call the environment names, as OTLP/HTTP with JSON encoding
//! (`story:otlp-trace-export`).
//!
//! Each post is one `ExportTraceServiceRequest` in OTLP/JSON's field names ([`request`]), sent by
//! [`Call::post`] as every `[http.<name>]` call is: `Content-Type: application/json`, `https://`
//! verified or `http://` to loopback only, its secret as a bearer token, bounded by its
//! `timeout_ms`. A span of `spindle-trace/1` maps to OTLP as D3 states: its ids unchanged,
//! `start_us` and `start_us + duration_us` as Unix nanoseconds, its name the level, then the access
//! of a store span, then its `name` (else its `kind`), its kind by its level, its `result` as the
//! status (`failed` an error, `ok` and `refused` unset), each field of the label vocabulary a
//! `spindle.*` attribute, and the trace's `dropped_spans` an attribute of its first span, the one
//! whose parent is not in the list (D4). One resource per component, `service.name` the
//! component (the system's name for a span with none) and `service.namespace` the system's.
//!
//! The listener thread hands each trace to a bounded queue without waiting
//! ([`spindle_ingress::Surface::exporting_traces`]); one thread of its own, `spindle-otlp`, takes
//! a trace, then each other one queued up to [`BATCH`], and posts them as one request. A post that
//! fails drops its traces, and the next one waits a pause that doubles from [`FIRST_PAUSE`] up to
//! the call's `backoff_cap_ms`, reset by a success. Each trace sent, failed or dropped is counted
//! in `spindle_trace_exports_total`; one stderr line says when the export starts failing, naming
//! the call by its table and never its URL, and one when it succeeds again.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use anyhow::{Context, Result};
use serde_json::Value;
use spindle_ingress::TraceExports;

use crate::calls::Call;
use crate::log;

/// The instrumentation scope of every exported span, and the SDK each resource names.
const SCOPE: &str = "b10x-spindle";

/// The most traces one post carries.
pub(crate) const BATCH: usize = 64;

/// The pause before the first post after a failed one.
const FIRST_PAUSE: Duration = Duration::from_millis(100);

/// How long the thread waits for a trace, or in a pause, before it looks whether it is stopped.
const STEP: Duration = Duration::from_millis(20);

/// The fields of a span written as `spindle.<field>` string attributes, where it has them.
const ATTRIBUTES: [&str; 8] = [
    "level",
    "kind",
    "name",
    "domain",
    "component",
    "access",
    "source",
    "result",
];

/// The `ExportTraceServiceRequest` of `traces`, each a `spindle-trace/1` as the trace route
/// answers it, of the system `system`, written by Spindle `version`: one resource per component,
/// in the order first seen, each holding its spans in trace order, then span order.
///
/// Written as compact JSON straight into one string, each object's keys in byte order: the text
/// `serde_json` writes for the same value, without building the value first.
pub(crate) fn request(traces: &[&Value], system: &str, version: &str) -> String {
    // Each service, in the order first seen, with its spans written and joined by commas.
    let mut resources: Vec<(&str, String)> = Vec::new();
    for trace in traces {
        let trace_id = trace["trace_id"].as_str().unwrap_or_default();
        let spans = trace["spans"].as_array().map_or(&[][..], Vec::as_slice);
        let dropped = trace["dropped_spans"].as_u64();
        let first = dropped.and(first_span(spans));
        for span in spans {
            let service = text_of(span, "component").unwrap_or(system);
            let cut = dropped.filter(|_| first.is_some() && text_of(span, "span_id") == first);
            let index = match resources.iter().position(|(named, _)| *named == service) {
                Some(index) => {
                    resources[index].1.push(',');
                    index
                }
                None => {
                    resources.push((service, String::new()));
                    resources.len() - 1
                }
            };
            mapped(&mut resources[index].1, trace_id, span, cut);
        }
    }
    let mut out = String::from("{\"resourceSpans\":[");
    for (index, (service, spans)) in resources.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        put(&mut out, "{\"resource\":{\"attributes\":[");
        string(&mut out, "service.name", service);
        out.push(',');
        string(&mut out, "service.namespace", system);
        out.push(',');
        string(&mut out, "telemetry.sdk.name", SCOPE);
        out.push(',');
        string(&mut out, "telemetry.sdk.version", version);
        put(&mut out, "]},\"scopeSpans\":[{\"scope\":{\"name\":");
        text(&mut out, SCOPE);
        put(&mut out, ",\"version\":");
        text(&mut out, version);
        put(&mut out, "},\"spans\":[");
        put(&mut out, spans);
        put(&mut out, "]}]}");
    }
    put(&mut out, "]}");
    out
}

/// The id of the first span of `spans` whose parent is not among them: the ingress span of a
/// served run's trace, the binding span of a part another process holds the rest of.
fn first_span(spans: &[Value]) -> Option<&str> {
    let ids: Vec<&str> = spans
        .iter()
        .filter_map(|span| text_of(span, "span_id"))
        .collect();
    spans
        .iter()
        .find(|span| {
            span["parent_span_id"]
                .as_str()
                .is_none_or(|parent| !ids.contains(&parent))
        })
        .and_then(|span| text_of(span, "span_id"))
}

/// One span of the trace `trace_id` as OTLP writes it, written to `out`, `dropped` the trace's
/// `dropped_spans` where this is its first span.
fn mapped(out: &mut String, trace_id: &str, span: &Value, dropped: Option<u64>) {
    let word = |field: &str| text_of(span, field);
    let level = word("level").unwrap_or_default();
    // OTLP's span kinds: 1 internal, 2 server, 3 client, 5 consumer.
    let kind = match level {
        "ingress" => "2",
        "binding" => "5",
        "external" if word("source") == Some("call") => "3",
        _ => "1",
    };
    let start = span["start_us"].as_u64().unwrap_or_default();
    let end = start.saturating_add(span["duration_us"].as_u64().unwrap_or_default());
    put(out, "{\"attributes\":[");
    let mut first = true;
    for field in ATTRIBUTES {
        let Some(value) = word(field) else {
            continue;
        };
        if !first {
            out.push(',');
        }
        first = false;
        put(out, "{\"key\":\"spindle.");
        put(out, field);
        put(out, "\",\"value\":{\"stringValue\":");
        text(out, value);
        put(out, "}}");
    }
    if let Some(dropped) = dropped {
        if !first {
            out.push(',');
        }
        put(
            out,
            "{\"key\":\"spindle.dropped_spans\",\"value\":{\"intValue\":\"",
        );
        put(out, &dropped.to_string());
        put(out, "\"}}");
    }
    put(out, "],\"endTimeUnixNano\":\"");
    put(out, &end.saturating_mul(1000).to_string());
    put(out, "\",\"kind\":");
    put(out, kind);
    put(out, ",\"name\":\"");
    escaped(out, level);
    if level == "store"
        && let Some(access) = word("access")
    {
        out.push(' ');
        escaped(out, access);
    }
    if let Some(name) = word("name").or_else(|| word("kind")) {
        out.push(' ');
        escaped(out, name);
    }
    out.push('"');
    if let Some(parent) = word("parent_span_id") {
        put(out, ",\"parentSpanId\":");
        text(out, parent);
    }
    put(out, ",\"spanId\":");
    put(out, &span["span_id"].to_string());
    put(out, ",\"startTimeUnixNano\":\"");
    put(out, &start.saturating_mul(1000).to_string());
    put(out, "\",\"status\":{\"code\":");
    out.push(if word("result") == Some("failed") {
        '2'
    } else {
        '0'
    });
    put(out, "},\"traceId\":");
    text(out, trace_id);
    out.push('}');
}

/// A string attribute, written to `out`.
fn string(out: &mut String, key: &str, value: &str) {
    put(out, "{\"key\":");
    text(out, key);
    put(out, ",\"value\":{\"stringValue\":");
    text(out, value);
    put(out, "}}");
}

/// `value` as a JSON string, written to `out`.
fn text(out: &mut String, value: &str) {
    out.push('"');
    escaped(out, value);
    out.push('"');
}

/// `value` escaped as `serde_json` escapes the inside of a string: `"`, `\` and each control
/// character, the five with a short form in it and the others as `\u00xx`.
fn escaped(out: &mut String, value: &str) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    // Each byte escaped is ASCII, so every cut falls between two characters.
    let mut start = 0;
    for (at, byte) in value.bytes().enumerate() {
        let short = match byte {
            b'"' => "\\\"",
            b'\\' => "\\\\",
            0x08 => "\\b",
            0x0c => "\\f",
            b'\n' => "\\n",
            b'\r' => "\\r",
            b'\t' => "\\t",
            0x00..=0x1f => "",
            _ => continue,
        };
        put(out, &value[start..at]);
        start = at + 1;
        if short.is_empty() {
            put(out, "\\u00");
            out.push(char::from(HEX[usize::from(byte >> 4)]));
            out.push(char::from(HEX[usize::from(byte & 0xf)]));
        } else {
            put(out, short);
        }
    }
    put(out, &value[start..]);
}

/// `text` appended to `out`: one call where each append would otherwise be inlined.
#[inline(never)]
fn put(out: &mut String, text: &str) {
    out.push_str(text);
}

/// The string `span` holds at `field`, if it holds one there.
#[inline(never)]
fn text_of<'a>(span: &'a Value, field: &str) -> Option<&'a str> {
    span.get(field)?.as_str()
}

/// `reason`, as [`Call::post`] gives it, without the address it connected to: the call is named
/// by its table, never by where it points. A TLS failure is named by its kind alone, since the
/// TLS library's detail names the host the call expected and the names a certificate presents.
fn unaddressed(reason: &str) -> String {
    let mut shown = reason.to_owned();
    if let Some(start) = shown.find("connecting to ")
        && let Some(length) = shown[start + "connecting to ".len()..].find(": ")
    {
        shown.replace_range(start..start + "connecting to ".len() + length, "connecting");
    }
    if let Some(start) = shown.find("TLS with ") {
        let detail = &shown[start..];
        let kind = if detail.contains("not valid for name") || detail.contains("NotValidForName") {
            "the peer's certificate is not valid for the call's host"
        } else if detail.contains("invalid peer certificate") {
            "the peer's certificate is refused"
        } else {
            "the handshake failed"
        };
        shown.replace_range(start.., &format!("TLS: {kind}"));
    }
    shown
}

/// The exporter of a served run: its thread, stopped and joined when dropped, after the post
/// under way, at most the call's `timeout_ms`. Traces still queued are not sent.
pub(crate) struct Exporter {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Exporter {
    /// Starts the thread posting each batch of `exports` to `call`, the traces of the system
    /// `system`.
    ///
    /// # Errors
    /// The thread cannot be started.
    pub(crate) fn start(call: Call, exports: TraceExports, system: String) -> Result<Self> {
        let named = call.name().to_owned();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("spindle-otlp".to_owned())
            .spawn(move || export(&call, &exports, &system, &stopped))
            .context("starting the thread traces are exported from")?;
        log::info(format!(
            "each trace is exported over OTLP/HTTP to the call [http.{named}] ([observe] \
             otlp_traces)"
        ))
        .field("call", named.as_str())
        .write();
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }

    /// Stops the thread and waits for it to end its post under way.
    fn halt(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Exporter {
    fn drop(&mut self) {
        self.halt();
    }
}

/// The thread: takes a batch, posts it, counts it, until stopped.
fn export(call: &Call, exports: &TraceExports, system: &str, stop: &AtomicBool) {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            log::error(format!(
                "the export of traces to the HTTP call `{}` did not start: {error}",
                call.name()
            ))
            .field("call", call.name())
            .write();
            return;
        }
    };
    let first_pause = FIRST_PAUSE.min(call.backoff_cap());
    let mut pause = first_pause;
    // Whether the last post failed; `None` before the first.
    let mut failing: Option<bool> = None;
    while !stop.load(Ordering::SeqCst) {
        let batch = exports.batch(BATCH, STEP);
        if batch.is_empty() {
            continue;
        }
        let traces: Vec<&Value> = batch.iter().map(AsRef::as_ref).collect();
        let body = request(&traces, system, env!("CARGO_PKG_VERSION"));
        let count = u64::try_from(batch.len()).unwrap_or(u64::MAX);
        match call.post(&runtime, body) {
            Ok(()) => {
                exports.counted(count, 0);
                if failing == Some(true) {
                    log::info(format!(
                        "trace export to the HTTP call `{}` succeeds again",
                        call.name()
                    ))
                    .field("call", call.name())
                    .write();
                }
                failing = Some(false);
                pause = first_pause;
            }
            Err(why) => {
                exports.counted(0, count);
                if failing != Some(true) {
                    log::warn(format!(
                        "trace export failing: {}; the traces of each post that fails are \
                         dropped, and the next post waits a pause that doubles up to {} ms",
                        unaddressed(&why),
                        call.backoff_cap().as_millis()
                    ))
                    .field("call", call.name())
                    .write();
                }
                failing = Some(true);
                if !wait(stop, pause) {
                    return;
                }
                pause = (pause * 2).min(call.backoff_cap());
            }
        }
    }
}

/// Waits `pause`; `false` where the thread was stopped meanwhile.
fn wait(stop: &AtomicBool, pause: Duration) -> bool {
    let mut left = pause;
    while !left.is_zero() {
        if stop.load(Ordering::SeqCst) {
            return false;
        }
        let step = left.min(STEP);
        std::thread::sleep(step);
        left -= step;
    }
    !stop.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{request, unaddressed};

    /// The rally trace fixture: nine spans S1 to S9, ids `a000000000000001` to `…9`.
    const TRACE: &str = include_str!("../../../ess/fixtures/observe/traces/rally-open-match.json");
    /// The committed OTLP/JSON example it maps to.
    const EXAMPLE: &str = include_str!("../tests/fixtures/otlp/rally-open-match.json");
    const EXAMPLE_PATH: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/otlp/rally-open-match.json"
    );
    /// Set, the example is written again instead of compared.
    const RECORD: &str = "SPINDLE_RECORD";

    fn fixture() -> Value {
        serde_json::from_str(TRACE).expect("the fixture is JSON")
    }

    fn s(index: u8) -> String {
        format!("a00000000000000{index}")
    }

    /// The request of `traces`, parsed; its text is the one `serde_json` writes for that value.
    fn mapped(traces: &[&Value]) -> Value {
        let written = request(traces, "rally", "0.0.0");
        let parsed: Value = serde_json::from_str(&written).expect("the request is JSON");
        assert_eq!(
            written,
            parsed.to_string(),
            "written as serde_json writes it"
        );
        parsed
    }

    fn keys(value: &Value) -> Vec<&str> {
        value
            .as_object()
            .unwrap_or_else(|| panic!("an object: {value}"))
            .keys()
            .map(String::as_str)
            .collect()
    }

    /// Every span of `request`, with the service of its resource, in order.
    fn spans(request: &Value) -> Vec<(String, Value)> {
        let mut spans = Vec::new();
        for resource in request["resourceSpans"].as_array().expect("resourceSpans") {
            let service = attribute(&resource["resource"]["attributes"], "service.name")
                .and_then(|value| value["stringValue"].as_str())
                .expect("a service")
                .to_owned();
            for scope in resource["scopeSpans"].as_array().expect("scopeSpans") {
                for span in scope["spans"].as_array().expect("spans") {
                    spans.push((service.clone(), span.clone()));
                }
            }
        }
        spans
    }

    fn attribute<'a>(attributes: &'a Value, key: &str) -> Option<&'a Value> {
        attributes
            .as_array()?
            .iter()
            .find(|attribute| attribute["key"] == key)
            .map(|attribute| &attribute["value"])
    }

    fn span(request: &Value, id: &str) -> Value {
        spans(request)
            .into_iter()
            .map(|(_, span)| span)
            .find(|span| span["spanId"] == id)
            .unwrap_or_else(|| panic!("a span {id}: {request:#}"))
    }

    /// The fixture with the span `id` changed by `change`.
    fn changed(id: &str, change: impl FnOnce(&mut serde_json::Map<String, Value>)) -> Value {
        let mut trace = fixture();
        let span = trace["spans"]
            .as_array_mut()
            .expect("spans")
            .iter_mut()
            .find(|span| span["span_id"] == id)
            .and_then(Value::as_object_mut)
            .expect("the span");
        change(span);
        trace
    }

    #[test]
    fn the_fixture_maps_span_by_span() {
        let request = mapped(&[&fixture()]);
        let written = format!(
            "{}\n",
            serde_json::to_string_pretty(&request).expect("it serialises")
        );
        if std::env::var_os(RECORD).is_some() {
            std::fs::write(EXAMPLE_PATH, &written).expect("the example is written");
        } else {
            assert_eq!(
                written, EXAMPLE,
                "the example differs; SPINDLE_RECORD=1 writes it again"
            );
        }
        assert_eq!(keys(&request), ["resourceSpans"]);
        let resources = request["resourceSpans"].as_array().expect("resourceSpans");
        for resource in resources {
            assert_eq!(keys(resource), ["resource", "scopeSpans"]);
            assert_eq!(keys(&resource["resource"]), ["attributes"]);
            for scope in resource["scopeSpans"].as_array().expect("scopeSpans") {
                assert_eq!(keys(scope), ["scope", "spans"]);
                assert_eq!(keys(&scope["scope"]), ["name", "version"]);
                assert_eq!(
                    scope["scope"],
                    json!({"name": "b10x-spindle", "version": "0.0.0"})
                );
            }
        }
        for (_, span) in spans(&request) {
            let mut expected = vec![
                "attributes",
                "endTimeUnixNano",
                "kind",
                "name",
                "spanId",
                "startTimeUnixNano",
                "status",
                "traceId",
            ];
            if span["spanId"] != s(1) {
                expected.push("parentSpanId");
                expected.sort_unstable();
            }
            assert_eq!(keys(&span), expected, "{span}");
            for attribute in span["attributes"].as_array().expect("attributes") {
                assert_eq!(keys(attribute), ["key", "value"], "{attribute}");
                let value = &attribute["value"];
                match keys(value).as_slice() {
                    ["stringValue"] => assert!(value["stringValue"].is_string(), "{value}"),
                    ["intValue"] => assert!(
                        value["intValue"]
                            .as_str()
                            .is_some_and(|digits| digits.parse::<i64>().is_ok()),
                        "{value}"
                    ),
                    other => panic!("a value is a stringValue or an intValue: {other:?}"),
                }
            }
            assert_eq!(keys(&span["status"]), ["code"], "{span}");
            assert!(span["status"]["code"].is_i64(), "{span}");
            assert!(span["kind"].is_i64(), "{span}");
            assert_eq!(span["status"], json!({"code": 0}), "{span}");
        }
        let services: Vec<(String, Vec<String>)> = resources
            .iter()
            .map(|resource| {
                let attributes = &resource["resource"]["attributes"];
                assert_eq!(
                    attribute(attributes, "service.namespace"),
                    Some(&json!({"stringValue": "rally"}))
                );
                let ids = resource["scopeSpans"][0]["spans"]
                    .as_array()
                    .expect("spans")
                    .iter()
                    .map(|span| span["spanId"].as_str().expect("an id").to_owned())
                    .collect();
                let service = attribute(attributes, "service.name")
                    .and_then(|value| value["stringValue"].as_str())
                    .expect("a service")
                    .to_owned();
                (service, ids)
            })
            .collect();
        assert_eq!(
            services,
            [
                ("rally-table".to_owned(), (1..=5).map(s).collect()),
                ("rally-player-west".to_owned(), vec![s(6), s(7)]),
                ("rally-player-east".to_owned(), vec![s(8), s(9)]),
            ]
        );
        assert_eq!(span(&request, &s(1))["kind"], 2);
        assert_eq!(span(&request, &s(2))["kind"], 1);
        assert_eq!(span(&request, &s(6))["kind"], 5);
        assert_eq!(
            span(&request, &s(3))["name"],
            "store read rally.table.Match"
        );
        assert_eq!(
            span(&request, &s(2))["startTimeUnixNano"],
            "1764547200000040000"
        );
    }

    #[test]
    fn a_failed_span_is_an_error_and_a_refused_one_is_not() {
        for (result, code) in [("failed", 2), ("refused", 0)] {
            let trace = changed(&s(7), |span| {
                span.insert("result".to_owned(), json!(result));
            });
            let mapped = span(&mapped(&[&trace]), &s(7));
            assert_eq!(mapped["status"], json!({"code": code}), "{result}");
            assert_eq!(
                attribute(&mapped["attributes"], "spindle.result"),
                Some(&json!({"stringValue": result}))
            );
        }
    }

    #[test]
    fn an_external_span_answered_by_a_call_is_a_client() {
        for (source, kind) in [("call", 3), ("file", 1)] {
            let trace = changed(&s(7), |span| {
                span.insert("level".to_owned(), json!("external"));
                span.insert("kind".to_owned(), json!("external"));
                span.insert("name".to_owned(), json!("rally.west.ObserveBall/seen"));
                span.insert("source".to_owned(), json!(source));
            });
            let mapped = span(&mapped(&[&trace]), &s(7));
            assert_eq!(mapped["kind"], kind, "{source}");
            assert_eq!(
                attribute(&mapped["attributes"], "spindle.source"),
                Some(&json!({"stringValue": source}))
            );
        }
    }

    #[test]
    fn a_cut_trace_names_its_dropped_spans() {
        let mut trace = fixture();
        trace["dropped_spans"] = json!(3);
        let request = mapped(&[&trace]);
        for (_, span) in spans(&request) {
            let dropped = attribute(&span["attributes"], "spindle.dropped_spans");
            if span["spanId"] == s(1) {
                assert_eq!(dropped, Some(&json!({"intValue": "3"})), "{span}");
            } else {
                assert_eq!(dropped, None, "{span}");
            }
        }
        for (_, span) in spans(&mapped(&[&fixture()])) {
            assert_eq!(
                attribute(&span["attributes"], "spindle.dropped_spans"),
                None,
                "{span}"
            );
        }
    }

    #[test]
    fn a_part_of_a_trace_keys_dropped_spans_on_its_first_span() {
        let mut trace = fixture();
        let kept: Vec<Value> = trace["spans"]
            .as_array()
            .expect("spans")
            .iter()
            .filter(|span| span["span_id"] == s(6) || span["span_id"] == s(7))
            .cloned()
            .collect();
        trace["spans"] = Value::Array(kept);
        trace["dropped_spans"] = json!(2);
        let request = mapped(&[&trace]);
        let first = span(&request, &s(6));
        assert_eq!(
            attribute(&first["attributes"], "spindle.dropped_spans"),
            Some(&json!({"intValue": "2"}))
        );
        assert_eq!(first["parentSpanId"], s(2));
        assert_eq!(
            attribute(
                &span(&request, &s(7))["attributes"],
                "spindle.dropped_spans"
            ),
            None
        );
    }

    #[test]
    fn a_batch_groups_spans_by_service() {
        let one = fixture();
        let mut two = fixture();
        two["trace_id"] = json!("0af7651916cd43dd8448eb211c80319c");
        for span in two["spans"].as_array_mut().expect("spans") {
            for field in ["span_id", "parent_span_id"] {
                if let Some(id) = span[field].as_str() {
                    span[field] = json!(id.replacen('a', "b", 1));
                }
            }
        }
        let request = mapped(&[&one, &two]);
        let resources = request["resourceSpans"].as_array().expect("resourceSpans");
        assert_eq!(resources.len(), 3, "{request:#}");
        let listed: Vec<(String, String, String)> = spans(&request)
            .into_iter()
            .map(|(service, span)| {
                (
                    service,
                    span["traceId"].as_str().expect("a trace").to_owned(),
                    span["spanId"].as_str().expect("a span").to_owned(),
                )
            })
            .collect();
        let mut expected = Vec::new();
        for (service, range) in [
            ("rally-table", 1..=5),
            ("rally-player-west", 6..=7),
            ("rally-player-east", 8..=9),
        ] {
            for (trace, prefix) in [(&one, 'a'), (&two, 'b')] {
                for index in range.clone() {
                    expected.push((
                        service.to_owned(),
                        trace["trace_id"].as_str().expect("a trace").to_owned(),
                        format!("{prefix}00000000000000{index}"),
                    ));
                }
            }
        }
        assert_eq!(listed, expected);
    }

    #[test]
    fn a_string_is_escaped_as_serde_json_escapes_it() {
        let awkward = "a \"quoted\" \\ name\u{8}\u{c}\n\r\t\u{1}\u{1f}\u{7f} é ✓ /";
        let trace = changed(&s(7), |span| {
            span.insert("name".to_owned(), json!(awkward));
            span.insert("component".to_owned(), json!(awkward));
        });
        let mapped = span(&mapped(&[&trace]), &s(7));
        assert_eq!(
            attribute(&mapped["attributes"], "spindle.name"),
            Some(&json!({"stringValue": awkward}))
        );
    }

    #[test]
    fn a_failure_names_no_address_and_a_tls_failure_its_kind() {
        let call = "the HTTP call `otlp` failed: ";
        for (reason, shown) in [
            (
                "connecting to 127.0.0.1:4318: Connection refused (os error 111)",
                "connecting: Connection refused (os error 111)",
            ),
            (
                "TLS with collector.example:4318: invalid peer certificate: certificate not \
                 valid for name \"collector.example\"; certificate is only valid for \
                 IpAddress(127.0.0.1)",
                "TLS: the peer's certificate is not valid for the call's host",
            ),
            (
                "TLS with collector.example:4318: invalid peer certificate: NotValidForName",
                "TLS: the peer's certificate is not valid for the call's host",
            ),
            (
                "TLS with collector.example:4318: invalid peer certificate: UnknownIssuer",
                "TLS: the peer's certificate is refused",
            ),
            (
                "TLS with collector.example:4318: received fatal alert: HandshakeFailure",
                "TLS: the handshake failed",
            ),
        ] {
            assert_eq!(
                unaddressed(&format!("{call}{reason}")),
                format!("{call}{shown}")
            );
        }
    }
}
