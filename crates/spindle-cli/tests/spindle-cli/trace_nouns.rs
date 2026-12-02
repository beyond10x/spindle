//! The nouns a trace is made of, `spindle.observe.Trace` and `spindle.observe.Span`
//! (`story:trace-nouns-specified`), and the rules a JSON Schema cannot hold: the id form, one root,
//! parents, nesting and the label values the model declares.
//!
//! No run writes a trace yet. The trace fixture `ess/fixtures/observe/traces/rally-open-match.json`
//! is one rally `OpenMatch` trace written by hand, and `ess/fixtures/observe/requests/traced.json`
//! the request record that names it. [`problems`] is the reference the trees a run answers are held
//! to: one line per broken rule, each starting with its rule number, `R1` to `R21`. Every case is
//! in process: no server, no child process.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ess_compiler::EssIr;
use ess_compiler::ir::{ResolvedCondition, ResolvedOutcome};
use serde_json::{Value, json};
use spindle_observe_api::{
    EssPresence, RequestLog, Span, SpanId, SpanLevel, SpanResult, StoreAccess, Trace, TraceFormat,
    TraceId,
};

const RALLY: &str = "examples/rally/ess";
const REVIEW: &str = "crates/spindle-cli/tests/fixtures/served-review";
const TRACE: &str = "ess/fixtures/observe/traces/rally-open-match.json";
const TRACED: &str = "ess/fixtures/observe/requests/traced.json";
const FAMILIES: &str = "ess/fixtures/observe/metrics/families.json";
const TYPES: &str = "ess/generated/jsonschema/schema/types";

/// The root span's `start_us` in the trace fixture; every other start is an offset from it.
const ROOT_START: i64 = 1_764_547_200_000_000;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path))
        .unwrap_or_else(|error| panic!("{path} is read: {error}"))
}

fn read_json(path: &str) -> Value {
    serde_json::from_str(&read(path)).unwrap_or_else(|error| panic!("{path} is JSON: {error}"))
}

fn ir(spec: &str) -> EssIr {
    spindle_spec::load(&root().join(spec))
        .unwrap_or_else(|error| panic!("{spec} compiles: {error}"))
        .ir
}

/// The generated JSON Schema of the root `name` of `spindle.observe`, compiled.
fn validator(name: &str) -> jsonschema::Validator {
    let schema = read_json(&format!("{TYPES}/spindle.observe.{name}.schema.json"));
    jsonschema::draft202012::new(&schema).expect("the schema compiles")
}

fn schema_errors(validator: &jsonschema::Validator, document: &Value) -> Vec<String> {
    validator
        .iter_errors(document)
        .map(|error| format!("{error} at {}", error.instance_path()))
        .collect()
}

/// The variants of the enum `name` of `spindle.observe`, from its generated JSON Schema.
fn variants(name: &str) -> Vec<String> {
    let schema = read_json(&format!("{TYPES}/spindle.observe.{name}.schema.json"));
    schema["$defs"][format!("spindle.observe.{name}")]["enum"]
        .as_array()
        .unwrap_or_else(|| panic!("{name} is an enum: {schema}"))
        .iter()
        .map(|value| value.as_str().expect("a variant is text").to_owned())
        .collect()
}

fn typed(document: &Value) -> Trace {
    serde_json::from_value(document.clone()).unwrap_or_else(|error| panic!("{error}: {document}"))
}

/// The word a generated enum value is written as.
fn word<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .expect("an enum is written as text")
}

fn present<T>(value: &EssPresence<T>) -> Option<&T> {
    match value {
        EssPresence::Present(value) => Some(value),
        EssPresence::Absent => None,
    }
}

fn micros(value: &serde_json::Number) -> i128 {
    value
        .as_i64()
        .map(i128::from)
        .or_else(|| value.as_u64().map(i128::from))
        .unwrap_or(i128::MIN)
}

/// Whether `text` is `digits` lowercase hexadecimal digits.
fn hex(text: &str, digits: usize) -> bool {
    text.len() == digits
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn zeros(text: &str) -> bool {
    text.bytes().all(|b| b == b'0')
}

/// Whether `outcome` is decided by an external cause, as the topology reads it.
fn external(outcome: &ResolvedOutcome) -> bool {
    matches!(
        outcome.condition,
        ResolvedCondition::External { .. }
            | ResolvedCondition::ExternalWhen { .. }
            | ResolvedCondition::ExternalSubject { .. }
    )
}

/// What a span's `name` may name, by `kind`, each with the domain it belongs to, the domains
/// each component owns, and the events the commands each component accepts emit.
struct Model {
    named: BTreeMap<(&'static str, String), String>,
    components: BTreeMap<String, BTreeSet<String>>,
    emits: BTreeMap<String, BTreeSet<String>>,
}

impl Model {
    fn of(ir: &EssIr) -> Self {
        let mut named = BTreeMap::new();
        for (name, entity) in ir.entities() {
            named.insert(
                ("entity", name.to_string()),
                entity.domain.name().to_string(),
            );
        }
        for (name, event) in ir.events() {
            named.insert(("event", name.to_string()), event.domain.name().to_string());
        }
        for (name, view) in ir.views() {
            named.insert(("view", name.to_string()), view.domain.name().to_string());
        }
        let mut commands = BTreeMap::new();
        for (name, command) in ir.commands() {
            let domain = command.domain.name().to_string();
            commands.insert(name.to_string(), domain.clone());
            named.insert(("command", name.to_string()), domain.clone());
            for outcome in command.outcomes.iter().filter(|outcome| external(outcome)) {
                named.insert(
                    ("external", format!("{name}/{}", outcome.name)),
                    domain.clone(),
                );
            }
        }
        for (name, binding) in ir.bindings() {
            if let Some(domain) = commands.get(&binding.command.name().to_string()) {
                named.insert(("binding", name.to_string()), domain.clone());
            }
        }
        let components = ir
            .components()
            .values()
            .map(|component| {
                let owns = component
                    .owns
                    .iter()
                    .map(|domain| domain.name().to_string())
                    .collect();
                (component.name.as_str().to_owned(), owns)
            })
            .collect();
        let emits = ir
            .components()
            .values()
            .map(|component| {
                let events = component
                    .accepts
                    .iter()
                    .flat_map(|accepted| &ir.command(accepted).outcomes)
                    .flat_map(|outcome| outcome.emits.iter().map(ToString::to_string))
                    .collect();
                (component.name.as_str().to_owned(), events)
            })
            .collect();
        Self {
            named,
            components,
            emits,
        }
    }

    /// The domain of what `name` names as `kind` says, where the model declares it.
    fn domain(&self, kind: &str, name: &str) -> Option<&String> {
        let kind = match kind {
            "entity" => "entity",
            "event" => "event",
            "view" => "view",
            "command" => "command",
            "external" => "external",
            "binding" => "binding",
            _ => return None,
        };
        self.named.get(&(kind, name.to_owned()))
    }
}

/// The kinds a span at `level` may carry; `None` stands for no `kind`.
fn kinds(level: &str) -> &'static [Option<&'static str>] {
    match level {
        "ingress" => &[Some("command"), Some("view"), Some("console"), None],
        "command" => &[Some("command")],
        "store" => &[Some("entity"), Some("event")],
        "view" => &[Some("view")],
        "binding" => &[Some("binding")],
        "external" => &[Some("external")],
        _ => &[],
    }
}

/// The levels a held parent of a span at `level` may be at.
fn parent_levels(level: &str) -> &'static [&'static str] {
    match level {
        "command" => &["ingress", "binding"],
        "store" | "external" | "binding" => &["command"],
        "view" => &["ingress"],
        _ => &[],
    }
}

/// Every rule of `story:trace-nouns-specified` (D10) `trace` breaks against the model `ir`, one
/// line per broken rule and span, each starting with its rule number, in rule order. Empty when
/// the trace keeps them all. It checks a whole trace, the answer of the process that answered the
/// request.
pub fn problems(trace: &Trace, ir: &EssIr) -> Vec<String> {
    let spans: Vec<&Span> = trace.spans.iter().map(AsRef::as_ref).collect();
    if spans.is_empty() {
        return vec!["R6 the trace holds no span".to_owned()];
    }
    let mut lines: Vec<(u8, String)> = Vec::new();
    let mut say = |rule: u8, text: String| lines.push((rule, format!("R{rule} {text}")));
    let trace_id = &trace.trace_id.0;
    if !hex(trace_id, 32) {
        say(
            1,
            format!("trace_id {trace_id:?} is not 32 lowercase hexadecimal digits"),
        );
    } else if zeros(trace_id) {
        say(2, format!("trace_id {trace_id:?} is all 0"));
    }
    fn id(span: &Span) -> String {
        span.span_id.0.clone()
    }
    fn parent(span: &Span) -> Option<String> {
        present(&span.parent_span_id).map(|parent| parent.0.clone())
    }
    fn level(span: &Span) -> String {
        word(&span.level)
    }
    fn start(span: &Span) -> i128 {
        micros(&span.start_us)
    }
    fn end(span: &Span) -> i128 {
        micros(&span.start_us) + micros(&span.duration_us)
    }

    for span in &spans {
        let mut ids = vec![("span_id", id(span))];
        ids.extend(parent(span).map(|parent| ("parent_span_id", parent)));
        for (field, value) in ids {
            if !hex(&value, 16) {
                say(
                    3,
                    format!(
                        "span {}: {field} {value:?} is not 16 lowercase hexadecimal digits",
                        id(span)
                    ),
                );
            } else if zeros(&value) {
                say(4, format!("span {}: {field} is all 0", id(span)));
            }
        }
    }
    let mut seen = BTreeSet::new();
    for span in &spans {
        if !seen.insert(id(span)) {
            say(
                5,
                format!("span {}: another span has its span_id", id(span)),
            );
        }
    }
    let mut holders: BTreeMap<String, Vec<&Span>> = BTreeMap::new();
    for span in &spans {
        holders.entry(id(span)).or_default().push(*span);
    }
    // The one span an id names. An id R5 names resolves to no one span, so nothing is checked
    // against it as a parent (R8's order, R9's level, R12, R13): R5 is the line it gives.
    let held = |id: &str| match holders.get(id).map(Vec::as_slice) {
        Some([span]) => Some(*span),
        _ => None,
    };

    let roots: Vec<&Span> = spans
        .iter()
        .copied()
        .filter(|span| parent(span).is_none())
        .collect();
    if roots.len() != 1 {
        say(
            7,
            format!(
                "{} spans have no parent_span_id, not exactly one",
                roots.len()
            ),
        );
    }

    for pair in spans.windows(2) {
        if start(pair[1]) < start(pair[0]) {
            say(
                8,
                format!(
                    "span {} starts before span {}, listed ahead of it",
                    id(pair[1]),
                    id(pair[0])
                ),
            );
        }
    }
    for (index, span) in spans.iter().enumerate() {
        for later in &spans[index + 1..] {
            if start(later) == start(span)
                && parent(span).as_deref() == Some(id(later).as_str())
                && held(&id(later)).is_some()
            {
                say(
                    8,
                    format!(
                        "span {} is listed after its child {}, which starts with it",
                        id(later),
                        id(span)
                    ),
                );
            }
        }
    }

    for span in &spans {
        let level = level(span);
        let parent_id = parent(span);
        if let Some(parent_id) = &parent_id
            && !holders.contains_key(parent_id)
        {
            say(
                10,
                format!(
                    "span {}: parent {parent_id} is no span of the trace",
                    id(span)
                ),
            );
        }
        match (level.as_str(), parent_id) {
            ("ingress", Some(_)) => say(
                9,
                format!("span {}: an ingress span has a parent", id(span)),
            ),
            ("ingress", None) => {}
            (_, None) => say(
                9,
                format!("span {}: a {level} span has no parent", id(span)),
            ),
            (_, Some(parent_id)) => {
                if let Some(held_parent) = held(&parent_id) {
                    let parent_level = word(&held_parent.level);
                    if !parent_levels(&level).contains(&parent_level.as_str()) {
                        say(
                            9,
                            format!(
                                "span {}: a {level} span under a {parent_level} span",
                                id(span)
                            ),
                        );
                    }
                }
            }
        }
    }

    if let [root] = roots.as_slice() {
        for span in &spans {
            if start(span) < start(root) || end(span) > end(root) {
                say(
                    11,
                    format!(
                        "span {} does not lie within the root {}",
                        id(span),
                        id(root)
                    ),
                );
            }
        }
    }
    for span in &spans {
        let Some(held_parent) = parent(span).and_then(|parent| held(&parent)) else {
            continue;
        };
        if level(span) == "binding" {
            if start(span) < start(held_parent) {
                say(
                    13,
                    format!(
                        "binding span {} starts before its parent {}",
                        id(span),
                        id(held_parent)
                    ),
                );
            }
        } else if start(span) < start(held_parent) || end(span) > end(held_parent) {
            say(
                12,
                format!(
                    "span {} does not lie within its parent {}",
                    id(span),
                    id(held_parent)
                ),
            );
        }
    }

    let model = Model::of(ir);
    for span in &spans {
        let level = level(span);
        let access = present(&span.access).map(word);
        if access.is_some() != (level == "store") {
            say(
                14,
                format!(
                    "span {}: access is present exactly at store, this span is at {level}",
                    id(span)
                ),
            );
        }
        if present(&span.source).is_some() != (level == "external") {
            say(
                15,
                format!(
                    "span {}: source is present exactly at external, this span is at {level}",
                    id(span)
                ),
            );
        }
        let kind = present(&span.kind).map(word);
        if !kinds(&level).contains(&kind.as_deref()) {
            say(
                16,
                format!(
                    "span {}: a {level} span does not take kind {kind:?}",
                    id(span)
                ),
            );
            continue;
        }
        if kind.as_deref() == Some("event") && access.as_deref() == Some("read") {
            say(
                17,
                format!("span {}: an event is appended, never read", id(span)),
            );
        }
        let name = present(&span.name).cloned();
        let domain = present(&span.domain).cloned();
        let component = present(&span.component).cloned();
        if kind.as_deref() == Some("console") {
            if name.is_some() || domain.is_some() || component.is_some() {
                say(
                    20,
                    format!(
                        "span {}: a console span names something of the model",
                        id(span)
                    ),
                );
            }
            continue;
        }
        // R19 holds of every span R16 keeps but a console span, a span without `kind` (an
        // unrouted request) among them.
        let owns = match &component {
            None => Some(None),
            Some(component) => match model.components.get(component) {
                Some(owns) => Some(Some(owns)),
                None => {
                    say(
                        19,
                        format!(
                            "span {}: {component:?} is no component of the model",
                            id(span)
                        ),
                    );
                    None
                }
            },
        };
        let Some(kind) = kind else {
            // An unrouted request names nothing of the model (D6): a `name` or `domain` it
            // carries is declared as no `kind` says.
            if name.is_some() || domain.is_some() {
                say(
                    18,
                    format!(
                        "span {}: a span without kind names {name:?} in domain {domain:?}, \
                         which nothing declares as its kind says",
                        id(span)
                    ),
                );
            }
            continue;
        };
        let declared = name.as_deref().and_then(|name| model.domain(&kind, name));
        if declared.is_none() {
            say(
                18,
                format!(
                    "span {}: {kind} {name:?} is not declared in the model",
                    id(span)
                ),
            );
        }
        let (Some(declared), Some(owns)) = (declared, owns) else {
            continue;
        };
        let wrong_domain = domain.as_ref().is_some_and(|domain| domain != declared);
        // An event is appended to the store of the component whose command emitted it, which
        // need not own the event's domain (`story:request-span-tree`, round 2).
        let emitted_here = kind == "event"
            && access.as_deref() == Some("append")
            && component
                .as_ref()
                .and_then(|component| model.emits.get(component))
                .zip(name.as_ref())
                .is_some_and(|(emits, name)| emits.contains(name));
        let not_owned = owns.is_some_and(|owns| !owns.contains(declared)) && !emitted_here;
        if wrong_domain || not_owned {
            say(
                21,
                format!(
                    "span {}: {kind} {name:?} is of {declared}, which its component owns (or, \
                     for an event's append, emits); the span says domain {domain:?}, component \
                     {component:?}",
                    id(span)
                ),
            );
        }
    }
    lines.sort_by_key(|(rule, _)| *rule);
    lines.into_iter().map(|(_, line)| line).collect()
}

/// The rule numbers of `lines`, in order.
fn rules(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .map(|line| line.split(' ').next().expect("a rule number").to_owned())
        .collect()
}

fn span(trace: &mut Value, index: usize) -> &mut Value {
    &mut trace["spans"][index]
}

/// The span ids of the fixture, S1 to S9 at indices 0 to 8.
fn span_id(n: usize) -> String {
    format!("a00000000000000{n}")
}

#[test]
fn the_trace_fixture_reads_as_its_specified_type() {
    let fixture = read_json(TRACE);
    let trace = typed(&fixture);
    assert_eq!(trace.spans.len(), 9);
    assert_eq!(word::<TraceFormat>(&trace.format), "spindle-trace/1");
    let _: &TraceId = &trace.trace_id;
    let ids: Vec<&SpanId> = trace.spans.iter().map(|span| &*span.span_id).collect();
    assert_eq!(ids.len(), 9);
    let results: BTreeSet<String> = trace
        .spans
        .iter()
        .map(|span| word::<SpanResult>(&span.result))
        .collect();
    assert_eq!(results, BTreeSet::from(["ok".to_owned()]));
    let levels: Vec<String> = trace
        .spans
        .iter()
        .map(|span| word::<SpanLevel>(&span.level))
        .collect();
    assert_eq!(levels[0], "ingress");
    let accesses: Vec<String> = trace
        .spans
        .iter()
        .filter_map(|span| present(&span.access).map(|access| word::<StoreAccess>(access)))
        .collect();
    assert_eq!(accesses, ["read", "append", "append"]);

    let validator = validator("Trace");
    let errors = schema_errors(&validator, &fixture);
    assert!(errors.is_empty(), "{fixture}: {errors:?}");
    let mut queued = fixture.clone();
    span(&mut queued, 3)["level"] = json!("queue");
    assert!(
        !validator.is_valid(&queued),
        "a span at queue is refused (D5)"
    );
    let mut extra = fixture.clone();
    span(&mut extra, 3)["extra"] = json!(1);
    assert!(
        !validator.is_valid(&extra),
        "a span's undeclared key is refused"
    );
}

#[test]
fn the_trace_fixture_keeps_the_rules_the_schema_cannot() {
    let fixture = read_json(TRACE);
    let found = problems(&typed(&fixture), &ir(RALLY));
    assert_eq!(found, Vec::<String>::new());
    for (binding, command) in [(5, 1), (7, 1)] {
        let end = |index: usize| {
            fixture["spans"][index]["start_us"].as_i64().unwrap()
                + fixture["spans"][index]["duration_us"].as_i64().unwrap()
        };
        assert!(
            end(binding) > end(command),
            "S{} ends after its parent S2 (D8)",
            binding + 1
        );
    }
    assert_eq!(fixture["spans"][0]["start_us"], json!(ROOT_START));
}

/// A mutant of the fixture, the change it makes and the lines it gives.
type Mutant = (&'static str, fn(&mut Value), &'static [&'static str]);

#[test]
fn each_broken_rule_is_named() {
    let fixture = read_json(TRACE);
    let rally = ir(RALLY);
    let mutants: &[Mutant] = &[
        (
            "trace_id beginning 4BF9",
            |t| t["trace_id"] = json!("4BF92f3577b34da6a3ce929d0e0e4736"),
            &["R1"],
        ),
        (
            "trace_id all 0",
            |t| t["trace_id"] = json!("0".repeat(32)),
            &["R2"],
        ),
        (
            "S3 span_id of 15 digits",
            |t| span(t, 2)["span_id"] = json!("a00000000000003"),
            &["R3"],
        ),
        (
            "S3 span_id with a g",
            |t| span(t, 2)["span_id"] = json!("a00000000000000g"),
            &["R3"],
        ),
        (
            "S3 span_id all 0",
            |t| span(t, 2)["span_id"] = json!("0".repeat(16)),
            &["R4"],
        ),
        (
            "S5 span_id S4's",
            |t| span(t, 4)["span_id"] = json!(span_id(4)),
            &["R5"],
        ),
        ("spans empty", |t| t["spans"] = json!([]), &["R6"]),
        (
            "a copy of S1 after S1",
            |t| {
                let mut copy = span(t, 0).clone();
                copy["span_id"] = json!("a00000000000000a");
                t["spans"].as_array_mut().unwrap().insert(1, copy);
            },
            &["R7"],
        ),
        (
            "S3 and S4 swapped",
            |t| t["spans"].as_array_mut().unwrap().swap(2, 3),
            &["R8"],
        ),
        (
            "S3 under S1",
            |t| span(t, 2)["parent_span_id"] = json!(span_id(1)),
            &["R9"],
        ),
        (
            "S3 without a parent",
            |t| {
                span(t, 2).as_object_mut().unwrap().remove("parent_span_id");
            },
            &["R7", "R9"],
        ),
        (
            "S3 under a span not held",
            |t| span(t, 2)["parent_span_id"] = json!("a0000000000000ff"),
            &["R10"],
        ),
        (
            "S8 ending after S1",
            |t| span(t, 7)["duration_us"] = json!(800),
            &["R11"],
        ),
        (
            "S3 ending after S2",
            |t| span(t, 2)["duration_us"] = json!(500),
            &["R12"],
        ),
        (
            "S6 starting before S2",
            |t| {
                let mut moved = span(t, 5).clone();
                moved["start_us"] = json!(ROOT_START + 30);
                moved["duration_us"] = json!(720);
                let spans = t["spans"].as_array_mut().unwrap();
                spans.remove(5);
                spans.insert(1, moved);
            },
            &["R13"],
        ),
        (
            "S3 without access",
            |t| {
                span(t, 2).as_object_mut().unwrap().remove("access");
            },
            &["R14"],
        ),
        (
            "S2 with access",
            |t| span(t, 1)["access"] = json!("read"),
            &["R14"],
        ),
        (
            "S2 with source",
            |t| span(t, 1)["source"] = json!("world"),
            &["R15"],
        ),
        (
            "S3 of kind view",
            |t| span(t, 2)["kind"] = json!("view"),
            &["R16"],
        ),
        (
            "S2 of kind event",
            |t| span(t, 1)["kind"] = json!("event"),
            &["R16"],
        ),
        (
            "S5 reading an event",
            |t| span(t, 4)["access"] = json!("read"),
            &["R17"],
        ),
        (
            "S7 naming no command",
            |t| span(t, 6)["name"] = json!("rally.west.NoSuch"),
            &["R18"],
        ),
        (
            "S3 naming an identity",
            |t| span(t, 2)["name"] = json!("m1"),
            &["R18"],
        ),
        (
            "S7 in no component",
            |t| span(t, 6)["component"] = json!("rally-player-north"),
            &["R19"],
        ),
        (
            "S1 a console span naming the model",
            |t| span(t, 0)["kind"] = json!("console"),
            &["R20"],
        ),
        (
            "S7 of another domain",
            |t| span(t, 6)["domain"] = json!("rally.east"),
            &["R21"],
        ),
        (
            "S7 in a component not owning it",
            |t| span(t, 6)["component"] = json!("rally-player-east"),
            &["R21"],
        ),
        (
            "S5's event append in a component neither owning nor emitting it",
            |t| span(t, 4)["component"] = json!("rally-player-west"),
            &["R21"],
        ),
    ];
    let covered: BTreeSet<&str> = mutants
        .iter()
        .flat_map(|(_, _, lines)| lines.iter().copied())
        .collect();
    let every: BTreeSet<String> = (1..=21).map(|rule| format!("R{rule}")).collect();
    assert_eq!(
        covered
            .iter()
            .map(|rule| (*rule).to_owned())
            .collect::<BTreeSet<_>>(),
        every,
        "every rule has a mutant"
    );
    let validator = validator("Trace");
    let mut failures = Vec::new();
    for (what, change, expected) in mutants {
        let mut mutant = fixture.clone();
        change(&mut mutant);
        let errors = schema_errors(&validator, &mutant);
        assert!(
            errors.is_empty(),
            "{what}: the schema accepts the mutant: {errors:?}"
        );
        let found = problems(&typed(&mutant), &rally);
        if rules(&found) != *expected {
            failures.push(format!("{what}: expected {expected:?}, found {found:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn an_external_span_carries_its_source() {
    let at = ROOT_START;
    let review = |span_id: &str,
                  parent: Option<&str>,
                  level: &str,
                  kind: &str,
                  name: &str,
                  start: i64,
                  duration: i64| {
        let mut span = json!({
            "span_id": span_id,
            "level": level,
            "kind": kind,
            "name": name,
            "domain": "probe.review",
            "component": "probe",
            "start_us": at + start,
            "duration_us": duration,
            "result": "ok",
        });
        if let Some(parent) = parent {
            span["parent_span_id"] = json!(parent);
        }
        span
    };
    let mut external = review(
        "b000000000000003",
        Some("b000000000000002"),
        "external",
        "external",
        "probe.review.Submit/flagged",
        100,
        50,
    );
    external["source"] = json!("file");
    let trace = json!({
        "format": "spindle-trace/1",
        "trace_id": "0af7651916cd43dd8448eb211c80319c",
        "spans": [
            review("b000000000000001", None, "ingress", "command", "probe.review.Submit", 0, 900),
            review("b000000000000002", Some("b000000000000001"), "command", "command", "probe.review.Submit", 20, 500),
            external,
        ],
    });
    let errors = schema_errors(&validator("Trace"), &trace);
    assert!(errors.is_empty(), "{trace}: {errors:?}");
    let ir = ir(REVIEW);
    assert_eq!(problems(&typed(&trace), &ir), Vec::<String>::new());
    let mut unsourced = trace.clone();
    span(&mut unsourced, 2)
        .as_object_mut()
        .unwrap()
        .remove("source");
    assert_eq!(rules(&problems(&typed(&unsourced), &ir)), ["R15"]);
}

#[test]
fn the_span_levels_are_metric_levels() {
    let metric_levels = variants("MetricLevel");
    let families = read_json(FAMILIES);
    let timed: BTreeSet<String> = families["families"]
        .as_array()
        .expect("a list of families")
        .iter()
        .filter(|family| family["kind"] == "histogram" && family["unit"] == "seconds")
        .map(|family| family["level"].as_str().expect("a level").to_owned())
        .collect();
    let span_levels = variants("SpanLevel");
    assert_eq!(span_levels.len(), 6, "{span_levels:?}");
    for level in &span_levels {
        assert!(
            metric_levels.contains(level),
            "{level} is a MetricLevel: {metric_levels:?}"
        );
        assert!(
            timed.contains(level),
            "{level} has a histogram family in seconds: {timed:?}"
        );
    }
}

#[test]
fn the_traced_record_names_its_trace() {
    let trace = typed(&read_json(TRACE));
    let log: RequestLog = serde_json::from_value(read_json(TRACED)).expect("a request log");
    let [record] = log.requests.as_slice() else {
        panic!("one record: {log:?}");
    };
    let trace_id = present(&record.trace_id).map(|id| id.0.clone());
    assert_eq!(trace_id.as_deref(), Some(trace.trace_id.0.as_str()));
    let root = &trace.spans[0];
    assert_eq!(present(&record.operation), present(&root.name));
    assert!(
        micros(&record.duration_us) >= micros(&root.duration_us),
        "{record:?}"
    );

    let rally = ir(RALLY);
    let surface = spindle_ingress::Surface::new(&rally, &["rally-table".to_owned()], None)
        .expect("rally's surface is routed");
    let route = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == "rally.table.OpenMatch")
        .expect("a route for OpenMatch");
    let outcome = present(&record.outcome).expect("the outcome");
    assert_eq!(
        (
            record.method.clone(),
            record.path.clone(),
            present(&record.route).cloned(),
            Some(record.status),
        ),
        (
            route.method.as_str().to_uppercase(),
            route.path.clone(),
            Some(route.path.clone()),
            route.status(outcome).map(i32::from),
        ),
        "the record lists rally's OpenMatch route as `run --observe` does"
    );
}

/// The text of `document` from the line starting `from` to the next line starting `to`, or to
/// its end.
fn section<'a>(document: &'a str, from: &str, to: Option<&str>) -> &'a str {
    let start = document
        .find(&format!("\n{from}"))
        .unwrap_or_else(|| panic!("a section {from}"));
    let rest = &document[start + 1..];
    match to.and_then(|to| rest.find(&format!("\n{to}"))) {
        Some(end) => &rest[..end],
        None => rest,
    }
}

#[test]
fn the_documents_say_traces_are_specified() {
    let design = read("docs/design/observe.md");
    let open = section(&design, "## 9.", Some("## 10."));
    assert!(!open.contains("later story"), "{open}");
    let reserved = section(&design, "## 10.", None);
    assert!(
        reserved.contains("spindle.observe.Trace"),
        "§ 10 names the trace"
    );
    assert!(
        reserved.contains("spindle-trace/1"),
        "§ 10 names the format"
    );
    let agents = read("AGENTS.md");
    let row = agents
        .lines()
        .find(|line| line.starts_with("| `ess/` |"))
        .expect("the ess/ row");
    assert!(row.contains("`Trace`") && row.contains("traces/"), "{row}");
    assert!(read("CHANGELOG.md").contains("spindle.observe.Trace"));
}
