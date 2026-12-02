//! `run --observe --observe-traces` keeps one span tree per recorded request
//! (`story:request-span-tree`): the record names its `trace_id`, `GET /__spindle/traces/{trace_id}`
//! answers the trace while the record is in the ring, and every trace read here passes the
//! `spindle.observe.Trace` schema and the rules of `super::trace_nouns::problems`.
//!
//! Each served case starts one `b10x-spindle run` on loopback with the helpers of the observe
//! cases, on `examples/rally` unless it names another fixture; no tick runs between requests, as
//! no `host_context_match_id` is given.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use ess_compiler::EssIr;
use serde_json::{Value, json};
use spindle_observe_api::Trace;

use super::observe::{Served, exchange, refused, root, route, samples, serve, text};
use super::trace_nouns::problems;

const RALLY: &str = "examples/rally/ess";
const REVIEW: &str = "crates/spindle-cli/tests/fixtures/served-review";
const RETRY: &str = "crates/spindle-cli/tests/fixtures/adversary-served-cascade-retry";
const STALE: &str = "crates/spindle-cli/tests/fixtures/stale-envelope";
const TRACE_SCHEMA: &str =
    "ess/generated/jsonschema/schema/types/spindle.observe.Trace.schema.json";

const TABLE: &str = "rally-table";
const OPEN: &str = "rally.table.OpenMatch";
const STATE: &str = "rally.table.MatchState";

/// How long one request may take to be answered.
const ANSWER: Duration = Duration::from_secs(10);

/// `run` on `spec` with `--observe --observe-traces` and `arguments`.
fn traced(spec: &str, arguments: &[&str]) -> Served {
    let mut all = vec!["--observe", "--observe-traces"];
    all.extend_from_slice(arguments);
    serve(spec, &all)
}

fn ir(spec: &str) -> EssIr {
    spindle_spec::load(&root().join(spec))
        .unwrap_or_else(|error| panic!("{spec} compiles: {error}"))
        .ir
}

/// Calls `operation` of `component` in `spec` at its route, each path variable taken from `body`
/// and the rest of `body` sent as the body.
fn call(
    served: &Served,
    spec: &str,
    component: &str,
    operation: &str,
    body: &Value,
) -> (u16, Value) {
    let (method, template) = route(spec, component, operation);
    let fields = body.as_object().expect("an object");
    let path = fields
        .iter()
        .fold(template.clone(), |path, (field, value)| {
            path.replace(
                &format!("{{{field}}}"),
                value.as_str().unwrap_or(&value.to_string()),
            )
        });
    let carried: serde_json::Map<String, Value> = fields
        .iter()
        .filter(|(field, _)| !template.contains(&format!("{{{field}}}")))
        .map(|(field, value)| (field.clone(), value.clone()))
        .collect();
    let body = (method != "GET").then_some(Value::Object(carried));
    exchange(served.address, &method, &path, body.as_ref())
}

/// Opens rally's match `match_id`, answered `2xx`.
fn open_match(served: &Served, match_id: &str) {
    let (status, answer) = call(
        served,
        RALLY,
        TABLE,
        OPEN,
        &json!({"match_id": match_id, "target_score": 2}),
    );
    assert!((200..300).contains(&status), "{status} {answer}");
}

/// The records of the request log, newest first.
fn records(served: &Served) -> Vec<Value> {
    let (status, log) = exchange(served.address, "GET", "/__spindle/requests", None);
    assert_eq!(status, 200, "{log}");
    log["requests"].as_array().expect("requests").clone()
}

/// The newest record.
fn newest(served: &Served) -> Value {
    records(served).first().cloned().expect("a record")
}

/// The trace the record names, answered `200`, checked against the schema and the rules.
fn trace_of(served: &Served, record: &Value, ir: &EssIr) -> Value {
    let id = record["trace_id"]
        .as_str()
        .unwrap_or_else(|| panic!("the record names its trace: {record}"));
    let (status, trace) = exchange(
        served.address,
        "GET",
        &format!("/__spindle/traces/{id}"),
        None,
    );
    assert_eq!(status, 200, "{trace}");
    checked(&trace, ir);
    trace
}

/// `trace` passes the `spindle.observe.Trace` schema and `problems`.
fn checked(trace: &Value, ir: &EssIr) {
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join(TRACE_SCHEMA)).expect("the schema is read"),
    )
    .expect("the schema is JSON");
    let validator = jsonschema::draft202012::new(&schema).expect("the schema compiles");
    let errors: Vec<String> = validator
        .iter_errors(trace)
        .map(|error| format!("{error} at {}", error.instance_path()))
        .collect();
    assert!(errors.is_empty(), "{trace}: {errors:?}");
    let typed: Trace =
        serde_json::from_value(trace.clone()).unwrap_or_else(|error| panic!("{error}: {trace}"));
    assert_eq!(problems(&typed, ir), Vec::<String>::new(), "{trace:#}");
}

fn spans(trace: &Value) -> &Vec<Value> {
    trace["spans"].as_array().expect("spans")
}

fn word<'a>(span: &'a Value, field: &str) -> Option<&'a str> {
    span[field].as_str()
}

fn at(span: &Value, level: &str) -> bool {
    word(span, "level") == Some(level)
}

/// The span `id` names.
fn span<'a>(trace: &'a Value, id: &str) -> &'a Value {
    spans(trace)
        .iter()
        .find(|span| word(span, "span_id") == Some(id))
        .unwrap_or_else(|| panic!("a span {id}: {trace}"))
}

/// The spans whose parent is `parent`.
fn children<'a>(trace: &'a Value, parent: &Value) -> Vec<&'a Value> {
    let id = word(parent, "span_id");
    spans(trace)
        .iter()
        .filter(|span| word(span, "parent_span_id") == id && id.is_some())
        .collect()
}

fn start(span: &Value) -> i64 {
    span["start_us"].as_i64().expect("a start")
}

fn end(span: &Value) -> i64 {
    start(span) + span["duration_us"].as_i64().expect("a duration")
}

/// The one span at `level` named `name`.
fn named<'a>(trace: &'a Value, level: &str, name: &str) -> &'a Value {
    let found: Vec<&Value> = spans(trace)
        .iter()
        .filter(|span| at(span, level) && word(span, "name") == Some(name))
        .collect();
    let [found] = found.as_slice() else {
        panic!("one {level} span {name}: {trace:#}");
    };
    found
}

/// Every `_count` sample of the duration histogram `family`, and every sample of the counter
/// `family`, by its labels.
fn counts(served: &Served, family: &str) -> BTreeMap<String, f64> {
    let (status, _, body) = text(served.address, "GET", "/__spindle/metrics");
    assert_eq!(status, 200, "{body}");
    samples(&body)
        .into_iter()
        .filter(|(series, _)| {
            series.starts_with(&format!("{family}_count{{"))
                || series.starts_with(&format!("{family}{{"))
        })
        .collect()
}

/// What rose from `before` to `after`, by series.
fn rise(before: &BTreeMap<String, f64>, after: &BTreeMap<String, f64>) -> BTreeMap<String, u64> {
    after
        .iter()
        .filter_map(|(series, value)| {
            let rose = value - before.get(series).copied().unwrap_or(0.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            (rose > 0.0).then(|| (series.clone(), rose.round() as u64))
        })
        .collect()
}

/// `name{label="value",...}` with the labels in the order given.
fn series(name: &str, labels: &[(&str, &str)]) -> String {
    let labels = labels
        .iter()
        .map(|(label, value)| format!("{label}=\"{value}\""))
        .collect::<Vec<_>>()
        .join(",");
    format!("{name}{{{labels}}}")
}

/// One exchange without a body: the status and the header lines.
fn headers(address: SocketAddr, method: &str, path: &str) -> (u16, Vec<(String, String)>) {
    let mut stream = TcpStream::connect_timeout(&address, ANSWER).expect("the listener accepts");
    stream
        .set_read_timeout(Some(ANSWER))
        .expect("a read timeout");
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
    )
    .expect("the request is written");
    let mut answer = Vec::new();
    stream
        .read_to_end(&mut answer)
        .expect("the answer is read before the timeout");
    let answer = String::from_utf8(answer).expect("the answer is UTF-8");
    let head = answer.split("\r\n\r\n").next().unwrap_or_default();
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("a status line: {head:?}"));
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        .collect();
    (status, headers)
}

/// Days from 1970-01-01 to the civil date `year-month-day`.
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let of_era = year - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let of_era = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    era * 146_097 + of_era - 719_468
}

/// A record's `at`, `YYYY-MM-DDTHH:MM:SS.mmmZ`, as milliseconds since the Unix epoch.
fn epoch_ms(at: &str) -> i64 {
    let number = |range: std::ops::Range<usize>| -> i64 {
        at.get(range)
            .and_then(|digits| digits.parse().ok())
            .unwrap_or_else(|| panic!("a timestamp: {at:?}"))
    };
    assert_eq!((at.len(), &at[23..]), (24, "Z"), "{at}");
    let days = days(number(0..4), number(5..7), number(8..10));
    ((days * 24 + number(11..13)) * 60 + number(14..16)) * 60_000
        + number(17..19) * 1_000
        + number(20..23)
}

#[test]
fn an_open_match_has_its_spans() {
    let served = traced(RALLY, &[]);
    open_match(&served, "m1");
    let trace = trace_of(&served, &newest(&served), &ir(RALLY));
    let root = &spans(&trace)[0];
    assert_eq!(
        (
            word(root, "level"),
            word(root, "kind"),
            word(root, "name"),
            word(root, "component"),
            root.get("parent_span_id"),
        ),
        (
            Some("ingress"),
            Some("command"),
            Some(OPEN),
            Some(TABLE),
            None
        ),
        "{trace:#}"
    );
    let commands: Vec<Option<&str>> = children(&trace, root)
        .into_iter()
        .filter(|span| at(span, "command"))
        .map(|span| word(span, "name"))
        .collect();
    assert_eq!(commands, [Some(OPEN)], "{trace:#}");
}

#[test]
fn store_spans_sit_under_their_command() {
    let served = traced(RALLY, &[]);
    open_match(&served, "m1");
    let trace = trace_of(&served, &newest(&served), &ir(RALLY));
    for store in spans(&trace).iter().filter(|span| at(span, "store")) {
        let parent = span(&trace, word(store, "parent_span_id").expect("a parent"));
        assert!(at(parent, "command"), "{store} under {parent}");
    }
    let opened = named(&trace, "command", OPEN);
    let held = children(&trace, opened);
    assert!(
        held.iter().any(|span| at(span, "store")
            && word(span, "access") == Some("read")
            && word(span, "name") == Some("rally.table.Match")),
        "a read of rally.table.Match: {trace:#}"
    );
    assert!(
        held.iter()
            .any(|span| at(span, "store") && word(span, "access") == Some("append")),
        "an append: {trace:#}"
    );
}

#[test]
fn each_span_is_one_sample_of_its_family() {
    let served = traced(RALLY, &[]);
    let families = [
        "spindle_command_duration_seconds",
        "spindle_store_read_duration_seconds",
        "spindle_store_append_duration_seconds",
        "spindle_bindings_total",
        "spindle_binding_delivery_duration_seconds",
    ];
    let before: Vec<BTreeMap<String, f64>> = families
        .iter()
        .map(|family| counts(&served, family))
        .collect();
    open_match(&served, "m1");
    let after: Vec<BTreeMap<String, f64>> = families
        .iter()
        .map(|family| counts(&served, family))
        .collect();
    let rose: Vec<BTreeMap<String, u64>> = before
        .iter()
        .zip(&after)
        .map(|(before, after)| rise(before, after))
        .collect();
    let trace = trace_of(&served, &newest(&served), &ir(RALLY));

    let mut expected: [BTreeMap<String, u64>; 4] = Default::default();
    for span in spans(&trace) {
        let label = |field: &str| word(span, field).unwrap_or_default();
        let (index, key) = match (word(span, "level"), word(span, "access")) {
            (Some("command"), _) => (
                0,
                series(
                    "spindle_command_duration_seconds_count",
                    &[("command", label("name"))],
                ),
            ),
            (Some("store"), Some(access)) => {
                let family = if access == "read" {
                    "spindle_store_read_duration_seconds_count"
                } else {
                    "spindle_store_append_duration_seconds_count"
                };
                (
                    usize::from(access != "read") + 1,
                    series(
                        family,
                        &[
                            ("component", label("component")),
                            ("domain", label("domain")),
                            ("kind", label("kind")),
                            ("name", label("name")),
                        ],
                    ),
                )
            }
            (Some("binding"), _) => (
                3,
                series(
                    "spindle_bindings_total",
                    &[
                        ("component", label("component")),
                        ("binding", label("name")),
                        ("carried", "delivered"),
                    ],
                ),
            ),
            _ => continue,
        };
        *expected[index].entry(key).or_default() += 1;
    }
    let delivered: BTreeMap<String, u64> = rose[3]
        .iter()
        .filter(|(series, _)| series.contains("carried=\"delivered\""))
        .map(|(series, count)| (series.clone(), *count))
        .collect();
    assert_eq!(
        [&rose[0], &rose[1], &rose[2], &delivered],
        [&expected[0], &expected[1], &expected[2], &expected[3]],
        "the spans of each level, by labels, are the rise of the family's count: {trace:#}"
    );
    // Related, not equal in general: on rally in one process every envelope carries a sending
    // instant this host stamped after it started, so each delivery span has a delivery sample.
    let deliveries: u64 = rose[4].values().sum();
    let bindings: u64 = expected[3].values().sum();
    assert_eq!(deliveries, bindings, "{:?}", rose[4]);
    assert!(bindings > 0, "rally's OpenMatch delivers: {trace:#}");
}

#[test]
fn each_delivery_has_a_binding_span() {
    let served = traced(RALLY, &[]);
    open_match(&served, "m1");
    let trace = trace_of(&served, &newest(&served), &ir(RALLY));
    let opened = named(&trace, "command", OPEN);
    for (binding, component, command) in [
        (
            "west-watches",
            "rally-player-west",
            "rally.west.ObserveBall",
        ),
        (
            "east-watches",
            "rally-player-east",
            "rally.east.ObserveBall",
        ),
    ] {
        let delivered = named(&trace, "binding", binding);
        assert_eq!(word(delivered, "component"), Some(component), "{delivered}");
        assert_eq!(
            word(delivered, "parent_span_id"),
            word(opened, "span_id"),
            "{binding} sits under the OpenMatch command span: {trace:#}"
        );
        let invoked: Vec<Option<&str>> = children(&trace, delivered)
            .into_iter()
            .filter(|span| at(span, "command"))
            .map(|span| word(span, "name"))
            .collect();
        assert_eq!(invoked, [Some(command)], "{trace:#}");
    }
}

#[test]
fn a_reset_makes_no_store_span() {
    let served = traced(RALLY, &[]);
    open_match(&served, "m1");
    let read = "spindle_store_read_duration_seconds";
    let before = counts(&served, read);
    let (status, answer) = exchange(served.address, "POST", "/api/reset", Some(&json!({})));
    assert_eq!(status, 200, "{answer}");
    let rose = rise(&before, &counts(&served, read));
    let record = newest(&served);
    assert_eq!(record["kind"], "console", "{record}");
    let trace = trace_of(&served, &record, &ir(RALLY));
    let [root] = spans(&trace).as_slice() else {
        panic!("the reset's ingress span alone, though its scans rose {rose:?}: {trace:#}");
    };
    assert_eq!(
        (word(root, "level"), word(root, "kind"), root.get("name")),
        (Some("ingress"), Some("console"), None)
    );
}

#[test]
fn children_nest_in_their_parent() {
    let served = traced(RALLY, &[]);
    open_match(&served, "m1");
    let trace = trace_of(&served, &newest(&served), &ir(RALLY));
    for child in spans(&trace).iter().skip(1) {
        let parent = span(&trace, word(child, "parent_span_id").expect("a parent"));
        if at(child, "binding") {
            assert!(
                start(child) >= end(parent) && end(child) >= end(parent),
                "a binding span starts once its parent ended: {child} under {parent}"
            );
        } else {
            assert!(
                start(child) >= start(parent) && end(child) <= end(parent),
                "{child} lies within {parent}"
            );
        }
    }
}

#[test]
fn the_root_fits_the_request() {
    let served = traced(RALLY, &[]);
    open_match(&served, "m1");
    let record = newest(&served);
    let trace = trace_of(&served, &record, &ir(RALLY));
    let root = &spans(&trace)[0];
    assert_eq!(
        root["duration_us"], record["duration_us"],
        "{record} {root}"
    );
    assert_eq!(
        start(root) / 1_000,
        epoch_ms(record["at"].as_str().expect("at")),
        "{record} {root}"
    );
}

#[test]
fn the_record_names_its_trace() {
    let served = traced(RALLY, &[]);
    open_match(&served, "m1");
    open_match(&served, "m2");
    let ids: Vec<String> = records(&served)
        .iter()
        .map(|record| record["trace_id"].as_str().expect("a trace id").to_owned())
        .collect();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1], "two requests, two ids");
    for id in &ids {
        assert!(
            id.len() == 32
                && id
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "{id}"
        );
        let (status, trace) = exchange(
            served.address,
            "GET",
            &format!("/__spindle/traces/{id}"),
            None,
        );
        assert_eq!(status, 200, "{trace}");
        assert_eq!(
            (&trace["format"], &trace["trace_id"]),
            (&json!("spindle-trace/1"), &json!(id))
        );
    }
}

#[test]
fn a_view_request_has_a_view_span() {
    let served = traced(RALLY, &[]);
    open_match(&served, "m1");
    let (status, answer) = call(&served, RALLY, TABLE, STATE, &json!({"match_id": "m1"}));
    assert_eq!(status, 200, "{answer}");
    let trace = trace_of(&served, &newest(&served), &ir(RALLY));
    let root = &spans(&trace)[0];
    assert_eq!(word(root, "kind"), Some("view"), "{trace:#}");
    let viewed = named(&trace, "view", STATE);
    assert_eq!(
        (word(viewed, "result"), word(viewed, "parent_span_id")),
        (Some("ok"), word(root, "span_id")),
        "{trace:#}"
    );
}

#[test]
fn the_trace_leaves_the_ring_with_its_record() {
    let served = traced(RALLY, &["--observe-requests", "1"]);
    open_match(&served, "m1");
    let first = newest(&served)["trace_id"]
        .as_str()
        .expect("a trace id")
        .to_owned();
    open_match(&served, "m2");
    let second = newest(&served)["trace_id"]
        .as_str()
        .expect("a trace id")
        .to_owned();
    for (id, expected) in [(first, 404), (second, 200)] {
        let (status, body) = exchange(
            served.address,
            "GET",
            &format!("/__spindle/traces/{id}"),
            None,
        );
        assert_eq!(status, expected, "{id}: {body}");
    }
}

#[test]
fn the_trace_route_answers_get_only() {
    let served = traced(RALLY, &[]);
    open_match(&served, "m1");
    let id = newest(&served)["trace_id"]
        .as_str()
        .expect("a trace id")
        .to_owned();
    let (status, headers) = headers(served.address, "POST", &format!("/__spindle/traces/{id}"));
    assert_eq!(status, 405);
    assert!(
        headers.contains(&("allow".to_owned(), "GET".to_owned())),
        "{headers:?}"
    );
    let unknown = "4bf92f3577b34da6a3ce929d0e0e4736";
    for path in [
        format!("/__spindle/traces/{unknown}"),
        format!("/__spindle/traces/{}", &unknown[..31]),
        "/__spindle/traces/../requests".to_owned(),
    ] {
        let (status, body) = exchange(served.address, "GET", &path, None);
        assert_eq!(status, 404, "{path}: {body}");
    }
}

#[test]
fn without_traces_no_trace_id() {
    let served = serve(RALLY, &["--observe"]);
    open_match(&served, "m1");
    let records = records(&served);
    assert!(!records.is_empty());
    for record in &records {
        assert!(record.get("trace_id").is_none(), "{record}");
    }
}

#[test]
fn without_traces_the_route_answers_404() {
    let served = serve(RALLY, &["--observe"]);
    open_match(&served, "m1");
    for method in ["GET", "POST"] {
        let (status, body) = exchange(
            served.address,
            method,
            "/__spindle/traces/4bf92f3577b34da6a3ce929d0e0e4736",
            None,
        );
        assert_eq!(status, 404, "{method}: {body}");
    }
}

#[test]
fn an_external_span_carries_its_source() {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let decisions = directory.path().join("decisions.toml");
    std::fs::write(&decisions, "[\"probe.review.Submit\"]\nflagged = true\n")
        .expect("the decisions file is written");
    let served = traced(
        REVIEW,
        &["--decisions", decisions.to_str().expect("a UTF-8 path")],
    );
    let (status, answer) = call(
        &served,
        REVIEW,
        "probe",
        "probe.review.Submit",
        &json!({"submission_id": "s1", "amount": 5}),
    );
    // The decisions file flags the submission: the declared refusing outcome, whatever its status.
    assert_eq!(answer["outcome"], "flagged", "{status} {answer}");
    let trace = trace_of(&served, &newest(&served), &ir(REVIEW));
    let submit = named(&trace, "command", "probe.review.Submit");
    let externals: Vec<&Value> = spans(&trace)
        .iter()
        .filter(|span| at(span, "external"))
        .collect();
    let [external] = externals.as_slice() else {
        panic!("one external span: {trace:#}");
    };
    assert_eq!(
        (
            word(external, "parent_span_id"),
            word(external, "source"),
            word(external, "name").map(|name| name.starts_with("probe.review.Submit/")),
        ),
        (word(submit, "span_id"), Some("file"), Some(true)),
        "{trace:#}"
    );
}

#[test]
fn a_retried_delivery_holds_each_attempt() {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let decisions = directory.path().join("decisions.toml");
    std::fs::write(&decisions, "[\"relay.audit.Audit\"]\nrejected = true\n")
        .expect("the decisions file is written");
    let served = traced(
        RETRY,
        &["--decisions", decisions.to_str().expect("a UTF-8 path")],
    );
    let (status, answer) = call(
        &served,
        RETRY,
        "desk",
        "relay.desk.Take",
        &json!({"request_id": "r1"}),
    );
    assert!((200..300).contains(&status), "{status} {answer}");
    let trace = trace_of(&served, &newest(&served), &ir(RETRY));
    let delivered = named(&trace, "binding", "audit-taken");
    let attempts: Vec<&Value> = children(&trace, delivered)
        .into_iter()
        .filter(|span| at(span, "command"))
        .collect();
    assert!(
        attempts.len() > 1,
        "the refused command was retried: {trace:#}"
    );
    let (last, earlier) = attempts.split_last().expect("attempts");
    for attempt in earlier {
        assert!(
            matches!(word(attempt, "result"), Some("refused" | "failed")),
            "{attempt}"
        );
        assert_eq!(word(attempt, "name"), Some("relay.audit.Audit"));
    }
    assert_eq!(
        word(delivered, "result"),
        word(last, "result"),
        "the binding span's result is its last attempt's: {trace:#}"
    );
}

#[test]
fn a_stale_envelope_opens_no_span_in_a_later_request() {
    let served = traced(STALE, &[]);
    let model = ir(STALE);
    // Request 1: the desk opens and its event goes to two bindings in this process; the first
    // bound command's event cannot be sent by its component, so the host stops settling with the
    // second envelope still in flight, its staging kept.
    let (status, answer) = call(
        &served,
        STALE,
        "desk",
        "stale.desk.Open",
        &json!({"desk_id": "d1"}),
    );
    assert!(status >= 500, "{status} {answer}");
    let first = trace_of(&served, &newest(&served), &model);
    let marked = |served: &Served| {
        counts(served, "spindle_bindings_total")
            .get(&series(
                "spindle_bindings_total",
                &[
                    ("component", "sink"),
                    ("binding", "mark-second"),
                    ("carried", "delivered"),
                ],
            ))
            .copied()
            .unwrap_or(0.0)
    };
    let before = marked(&served);
    // Request 2, of another command: it settles, and delivers the envelope request 1 left.
    let (status, answer) = call(
        &served,
        STALE,
        "desk",
        "stale.desk.Ping",
        &json!({"ping_id": "p1"}),
    );
    assert!((200..300).contains(&status), "{status} {answer}");
    assert!(
        marked(&served) > before,
        "request 2 delivered the envelope request 1 left in flight"
    );
    let second = trace_of(&served, &newest(&served), &model);
    for span in spans(&second) {
        if let Some(parent) = word(span, "parent_span_id") {
            let _ = self::span(&second, parent);
        }
        assert!(
            word(span, "name") != Some("mark-second")
                && word(span, "name") != Some("stale.sink.Mark"),
            "no span of the stale envelope: {second:#}"
        );
    }
    assert_ne!(first["trace_id"], second["trace_id"]);
}

#[test]
fn observe_traces_requires_observe() {
    let (code, stdout, stderr) = refused(RALLY, &["--observe-traces"]);
    assert_eq!(code, Some(2), "{stdout}{stderr}");
    assert!(!stdout.contains("listening"), "{stdout}");
    assert!(
        stderr.contains("--observe-traces")
            && stderr.contains("required arguments were not provided")
            && stderr.contains("--observe"),
        "{stderr}"
    );
}

#[test]
fn observe_traces_is_refused_with_component() {
    let (code, stdout, stderr) = refused(
        RALLY,
        &["--component", TABLE, "--observe", "--observe-traces"],
    );
    assert_eq!(code, Some(2), "{stdout}{stderr}");
    assert!(!stdout.contains("listening"), "{stdout}");
    assert!(
        stderr.contains("--observe-traces") && stderr.contains("cannot be used with"),
        "{stderr}"
    );
}
