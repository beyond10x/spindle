//! Adversary cases for `story:trace-nouns-specified`: the rules of `trace_nouns::problems` read
//! against the story's own text (D6, D10 R9, R10, R18, R19), the summaries of the id newtypes read
//! against the schema they are generated into, and the request record without `trace_id`.
//!
//! Every case is in process: it reads the committed fixtures and schemas and loads rally's IR. No
//! server, no child process, no network.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use spindle_observe_api::{RequestLog, Trace};

use super::trace_nouns::problems;

const RALLY: &str = "examples/rally/ess";
const TRACE: &str = "ess/fixtures/observe/traces/rally-open-match.json";
const TRACED: &str = "ess/fixtures/observe/requests/traced.json";
const REQUESTS: &str = "ess/fixtures/observe/requests";
const TYPES: &str = "ess/generated/jsonschema/schema/types";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_json(path: &str) -> Value {
    let text = std::fs::read_to_string(root().join(path))
        .unwrap_or_else(|error| panic!("{path} is read: {error}"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path} is JSON: {error}"))
}

fn rally() -> ess_compiler::EssIr {
    spindle_spec::load(&root().join(RALLY))
        .unwrap_or_else(|error| panic!("{RALLY} compiles: {error}"))
        .ir
}

fn schema(name: &str) -> Value {
    read_json(&format!("{TYPES}/spindle.observe.{name}.schema.json"))
}

fn validator(name: &str) -> jsonschema::Validator {
    jsonschema::draft202012::new(&schema(name)).expect("the schema compiles")
}

fn typed(document: &Value) -> Trace {
    serde_json::from_value(document.clone()).unwrap_or_else(|error| panic!("{error}: {document}"))
}

/// The rule numbers of the lines `problems` gives for `document` against rally's IR.
fn rules_of(document: &Value) -> (Vec<String>, Vec<String>) {
    let lines = problems(&typed(document), &rally());
    let rules = lines
        .iter()
        .map(|line| line.split(' ').next().unwrap_or_default().to_owned())
        .collect();
    (rules, lines)
}

/// A trace of one request nothing routed: the fixture's ingress span S1 alone, its `kind`,
/// `name`, `domain` and `component` removed (D6: "none of the four for an unrouted one").
fn unrouted() -> Value {
    let mut trace = read_json(TRACE);
    let mut ingress = trace["spans"][0].clone();
    let fields = ingress.as_object_mut().expect("a span is an object");
    for field in ["kind", "name", "domain", "component"] {
        fields.remove(field);
    }
    trace["spans"] = json!([ingress]);
    trace
}

/// The guard of the two cases below: the unrouted trace itself keeps every rule.
#[test]
fn adversary_w59_u1_an_unrouted_request_keeps_the_rules() {
    let trace = unrouted();
    assert!(validator("Trace").is_valid(&trace), "{trace}");
    let (rules, lines) = rules_of(&trace);
    assert!(rules.is_empty(), "{lines:?}");
}

/// R19: "`component` is a component of the IR", checked wherever R16 holds and the span is not a
/// `console` span. An ingress span without `kind` keeps R16, so a component the model does not
/// declare is R19.
#[test]
fn adversary_w59_u1_an_unrouted_span_naming_no_component_of_the_model_is_r19() {
    let mut trace = unrouted();
    trace["spans"][0]["component"] = json!("rally-player-north");
    assert!(validator("Trace").is_valid(&trace), "{trace}");
    let (rules, lines) = rules_of(&trace);
    assert_eq!(rules, ["R19"], "{lines:?}");
}

/// R18: "`name` is declared in the IR as its `kind` says"; D6: no entity identity or path value
/// in a span. An ingress span without `kind` that carries an entity identity as its `name` names
/// nothing the IR declares.
#[test]
fn adversary_w59_u1_an_unrouted_span_carrying_an_identity_is_r18() {
    let mut trace = unrouted();
    trace["spans"][0]["name"] = json!("m1");
    assert!(validator("Trace").is_valid(&trace), "{trace}");
    let (rules, lines) = rules_of(&trace);
    assert_eq!(rules, ["R18"], "{lines:?}");
}

/// R10: "every `parent_span_id` names a span of the list", for every span. The ingress span with a
/// parent no span holds breaks R7 (no span without a parent), R9 (an ingress span has a parent)
/// and R10.
#[test]
fn adversary_w59_u1_an_ingress_span_under_a_span_not_held_is_also_r10() {
    let mut trace = read_json(TRACE);
    trace["spans"][0]["parent_span_id"] = json!("a0000000000000ff");
    assert!(validator("Trace").is_valid(&trace), "{trace}");
    let (rules, lines) = rules_of(&trace);
    assert_eq!(rules, ["R7", "R9", "R10"], "{lines:?}");
}

/// R5 is the one rule a duplicated id breaks. Here S3 takes S2's id: S2, the command span every
/// store and binding span names as its parent, is still held at `command`, so R9 and R12 are kept
/// by the span the writer meant. A checker that resolves the id to whichever span is listed last
/// names R9 and R12 lines for spans that are where D8 puts them.
#[test]
fn adversary_w59_u1_a_duplicated_parent_id_is_r5_alone() {
    let mut trace = read_json(TRACE);
    trace["spans"][2]["span_id"] = json!("a000000000000002");
    assert!(validator("Trace").is_valid(&trace), "{trace}");
    let (rules, lines) = rules_of(&trace);
    assert_eq!(rules, ["R5"], "{lines:?}");
}

/// The summaries of `TraceId` and `SpanId` say "The schema holds the length". Each is generated
/// into the JSON Schema a reader validates with; where the summary says so, that schema refuses an
/// id of the wrong length.
#[test]
fn adversary_w59_u1_the_schema_holds_the_length_its_summary_promises() {
    let trace = read_json(TRACE);
    let validator = validator("Trace");
    let mut broken = Vec::new();
    for (name, path, short) in [
        ("TraceId", "/trace_id", "4bf92f3577b34da6a3ce929d0e0e473"),
        ("SpanId", "/spans/2/span_id", "a00000000000003"),
    ] {
        let summary = schema(name)["$defs"][format!("spindle.observe.{name}")]["description"]
            .as_str()
            .expect("a summary")
            .to_owned();
        if !summary.contains("The schema holds the length") {
            continue;
        }
        let mut mutant = trace.clone();
        *mutant.pointer_mut(path).expect("the id") = json!(short);
        if validator.is_valid(&mutant) {
            broken.push(format!(
                "{name}: the summary says \"The schema holds the length\", and \
                 spindle.observe.Trace.schema.json accepts {short:?} ({} bytes) at {path}",
                short.len()
            ));
        }
    }
    assert!(broken.is_empty(), "{broken:#?}");
}

/// D9: a record without `trace_id` reads as before under the new schema and type; a present
/// `null` is refused by both, and the type writes no `trace_id` it was not given.
#[test]
fn adversary_w59_u1_a_record_without_trace_id_reads_as_before() {
    let validator = validator("RequestLog");
    let mut read = 0;
    for entry in std::fs::read_dir(root().join(REQUESTS)).expect("the request logs") {
        let path = entry.expect("an entry").path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let relative = format!(
            "{REQUESTS}/{}",
            path.file_name()
                .and_then(|name| name.to_str())
                .expect("a name")
        );
        let mut log = read_json(&relative);
        for record in log["requests"].as_array_mut().expect("records") {
            record.as_object_mut().expect("a record").remove("trace_id");
        }
        assert!(validator.is_valid(&log), "{relative} without trace_id");
        let typed: RequestLog = serde_json::from_value(log.clone()).expect("a request log");
        let written = serde_json::to_value(&typed).expect("written");
        for record in written["requests"].as_array().expect("records") {
            assert!(record.get("trace_id").is_none(), "{relative}: {record}");
        }
        read += 1;
    }
    assert!(read >= 2, "{read} request logs");

    let mut nulled = read_json(TRACED);
    nulled["requests"][0]["trace_id"] = Value::Null;
    assert!(
        !validator.is_valid(&nulled),
        "the schema refuses a null trace_id"
    );
    assert!(
        serde_json::from_value::<RequestLog>(nulled).is_err(),
        "the type refuses a null trace_id"
    );
}

/// A valid trace the mutant table does not hold: what it is and the change from the fixture.
type Edit = (&'static str, fn(&mut Value, i64));

/// D8 and R8, R12, R13 on valid traces the mutant table does not hold: a binding span ending
/// exactly with the root, a child starting with its parent and listed after it, and a binding
/// span starting with its parent each keep every rule.
#[test]
fn adversary_w59_u1_valid_edges_of_nesting_are_kept() {
    let fixture = read_json(TRACE);
    let root_start = fixture["spans"][0]["start_us"].as_i64().expect("a start");
    let cases: [Edit; 3] = [
        ("S8 ends with S1", |t, _| {
            t["spans"][7]["duration_us"] = json!(700);
            t["spans"][8]["duration_us"] = json!(680);
        }),
        ("S3 starts with S2", |t, at| {
            t["spans"][2]["start_us"] = json!(at + 40);
        }),
        ("S6 starts with S2", |t, at| {
            t["spans"][5]["start_us"] = json!(at + 40);
            t["spans"][5]["duration_us"] = json!(680);
            let moved = t["spans"].as_array_mut().unwrap().remove(5);
            t["spans"].as_array_mut().unwrap().insert(2, moved);
        }),
    ];
    let mut failures = Vec::new();
    for (what, change) in cases {
        let mut trace = fixture.clone();
        change(&mut trace, root_start);
        let (rules, lines) = rules_of(&trace);
        if !rules.is_empty() {
            failures.push(format!("{what}: {lines:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");

    let mut child_first = fixture.clone();
    child_first["spans"][2]["start_us"] = json!(root_start + 40);
    child_first["spans"].as_array_mut().unwrap().swap(1, 2);
    let (rules, lines) = rules_of(&child_first);
    assert_eq!(rules, ["R8"], "{lines:?}");
}
