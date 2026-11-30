//! Adversary, wave 51 U1 (`story:view-filter-on-an-omitted-parameter`): filters that nest,
//! negate, quantify and guard comparisons with `Optional` parameters the read leaves out, read on
//! the memory and SQLite stores (and on PostgreSQL from `postgres.rs`) against ESS's interpreter.
//!
//! `tests/fixtures/adversary-w51-u1` declares one entity, `Item` (`kind`, and the `Optional`
//! `session_id`, `note` and `labels`), and one view per shape attacked.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ess_conformance::interpret::Interpreted;
use ess_conformance::target::{
    ConformanceTarget, Deadline, SemanticCommandRequest, SemanticViewRequest,
};
use ess_primitives::consistency::QueryConsistency;
use ess_primitives::ids::CorrelationId;
use ess_primitives::node::Node;
use ess_primitives::time::Timestamp;
use serde_json::{Map, Value, json};
use spindle_capability::Environment;
use spindle_host::{Host, HostError, ManualClock, Stores};
use spindle_kernel::{MemoryStore, SqliteStore, Store};

const ADD: &str = "org.desk.AddItem";

/// One item: id, kind, session, note, labels.
type Item = (
    &'static str,
    &'static str,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static [&'static str]>,
);

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/adversary-w51-u1")
}

fn ir() -> ess_compiler::EssIr {
    spindle_spec::load(&fixture())
        .expect("the adversary-w51-u1 fixture compiles")
        .ir
}

fn added((id, kind, session, note, labels): Item) -> Value {
    let mut input = json!({"item_id": id, "kind": kind});
    if let Some(session) = session {
        input["session_id"] = json!(session);
    }
    if let Some(note) = note {
        input["note"] = json!(note);
    }
    if let Some(labels) = labels {
        input["labels"] = json!(labels);
    }
    input
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        other => panic!("not an object: {other}"),
    }
}

fn supplied() -> Environment {
    Environment::parse(concat!(
        "format = \"spindle-environment/1\"\n",
        "name = \"adversary-w51-u1\"\n",
        "os = \"linux\"\n",
        "arch = \"x86_64\"\n",
        "\n",
        "[provides]\n",
        "\"store.durable\" = [\"supplied\"]\n",
        "\"store.ephemeral\" = [\"supplied\"]\n",
        "clock = [\"system\"]\n",
        "channel = [\"in-process\"]\n",
        "projection = [\"in-process\"]\n",
        "\"ingress.network\" = [\"http-loopback\"]\n",
    ))
    .expect("the supplied environment parses")
}

fn host(store: Box<dyn Store>, items: &[Item]) -> Host {
    let mut host = Host::supplied(
        ir(),
        &supplied(),
        Arc::new(ManualClock::new()),
        None,
        Stores::from([("desk".to_owned(), store)]),
    )
    .unwrap_or_else(|error| panic!("the host opens on the supplied store: {error}"));
    for item in items {
        host.submit(ADD, object(added(*item)))
            .unwrap_or_else(|error| panic!("{ADD} {item:?} runs on the host: {error}"));
    }
    host
}

fn interpreter(items: &[Item]) -> Interpreted {
    let interpreter = Interpreted::for_model(ir());
    let correlation = CorrelationId::new("adversary-w51-u1").expect("a correlation");
    for item in items {
        interpreter
            .execute_command(SemanticCommandRequest {
                command: ADD.parse().expect("a command name"),
                actor: None,
                caller: None,
                input: serde_json::from_value(added(*item)).expect("the input as ESS values"),
                correlation: correlation.clone(),
            })
            .unwrap_or_else(|error| panic!("{ADD} {item:?} runs on the interpreter: {error:?}"));
    }
    interpreter
}

/// The item ids ESS's interpreter answers, or `None` where it refuses the read.
fn interpreted(items: &[Item], view: &str, params: &Value) -> Option<Vec<String>> {
    let answer = interpreter(items)
        .query_view(SemanticViewRequest {
            view: view.parse().expect("a view name"),
            params: serde_json::from_value::<BTreeMap<String, Node>>(params.clone())
                .expect("the parameters as ESS values"),
            consistency: QueryConsistency::Current,
            correlation: CorrelationId::new("adversary-w51-u1").expect("a correlation"),
            deadline: Deadline::at(Timestamp::from_epoch_millis(0)),
        })
        .ok()?;
    Some(
        answer
            .rows
            .iter()
            .map(|row| match row.get("item_id") {
                Some(Node::Text(id)) => id.clone(),
                other => panic!("a row without an item id: {other:?}"),
            })
            .collect(),
    )
}

/// What `view` answers on a fresh host over `items` for `params`.
fn served(
    open: &dyn Fn() -> Box<dyn Store>,
    items: &[Item],
    view: &str,
    params: &Value,
) -> Result<Vec<String>, HostError> {
    host(open(), items)
        .list_with(view, &object(params.clone()))
        .map(|rows| {
            rows.iter()
                .map(|row| row["item_id"].as_str().expect("an item id").to_owned())
                .collect()
        })
}

/// The detail of a refusal of the read's parameters of `view`, failing on any other answer.
fn refused(store: &str, view: &str, answer: Result<Vec<String>, HostError>) -> String {
    match answer {
        Err(HostError::Parameters {
            view: named,
            detail,
        }) => {
            assert_eq!(named, view, "{store}: the refusal names the view");
            detail
        }
        other => panic!("{store} {view}: a refusal of the read's parameters, not {other:?}"),
    }
}

fn assert_names(store: &str, view: &str, detail: &str, named: &[&str]) {
    for named in named {
        assert!(
            detail.contains(named),
            "{store} {view}: the refusal names {named}: {detail}"
        );
    }
}

fn assert_not_named(store: &str, view: &str, detail: &str, unnamed: &[&str]) {
    for unnamed in unnamed {
        assert!(
            !detail.contains(unnamed),
            "{store} {view}: the refusal does not name {unnamed}: {detail}"
        );
    }
}

const S1: Item = ("i1", "a", Some("s1"), Some("abc"), None);

/// `{not: session_id == param.session_id}` without the parameter: unknown, refused as a
/// parameter, as the interpreter refuses it.
pub(crate) fn not_over_a_comparison(store: &str, open: &dyn Fn() -> Box<dyn Store>) {
    let view = "org.desk.NotOfSession";
    let detail = refused(store, view, served(open, &[S1], view, &json!({})));
    assert_names(
        store,
        view,
        &detail,
        &[
            "the parameter session_id",
            "{all: [defined(param.session_id), {not: ",
            "{any: [{not: defined(param.session_id)}, {not: ",
        ],
    );
    assert_eq!(interpreted(&[S1], view, &json!({})), None, "{store} {view}");
}

/// Nested `all`/`any`/`not`: a row the filter cannot decide without the parameter refuses the
/// read; a row it decides (`note == "n"` true under the inner `any`) is answered.
pub(crate) fn nested_any_all_not(store: &str, open: &dyn Fn() -> Box<dyn Store>) {
    let view = "org.desk.Nested";
    let undecided: Item = ("i1", "a", Some("s1"), Some("x"), None);
    let detail = refused(store, view, served(open, &[undecided], view, &json!({})));
    assert_names(store, view, &detail, &["the parameter session_id"]);
    assert_eq!(interpreted(&[undecided], view, &json!({})), None);
    let decided: Item = ("i2", "a", Some("s1"), Some("n"), None);
    let answered = served(open, &[decided], view, &json!({}))
        .unwrap_or_else(|error| panic!("{store} {view} over a decided row answers: {error}"));
    assert!(answered.is_empty(), "{store} {view}: {answered:?}");
    assert_eq!(
        interpreted(&[decided], view, &json!({})),
        Some(Vec::new()),
        "{store} {view}"
    );
}

/// `exists wanted in param.sessions` (membership in a list parameter) without the list:
/// refused naming `sessions`; with it, the matching rows.
pub(crate) fn membership_in_an_omitted_list(store: &str, open: &dyn Fn() -> Box<dyn Store>) {
    let view = "org.desk.InSessions";
    let detail = refused(store, view, served(open, &[S1], view, &json!({})));
    assert_names(
        store,
        view,
        &detail,
        &[
            "the parameter sessions",
            "{all: [defined(param.sessions), ",
            "{any: [{not: defined(param.sessions)}, ",
        ],
    );
    assert_eq!(interpreted(&[S1], view, &json!({})), None);
    let with = json!({"sessions": ["s1"]});
    assert_eq!(
        served(open, &[S1], view, &with).expect("answers with the list"),
        ["i1"],
        "{store} {view}"
    );
}

/// `{not: {note: {contains: {param: q}}}}` without `q` keeps hiding the row, as the interpreter
/// hides it (`absent_text_operands`).
pub(crate) fn not_over_contains_keeps_hiding(store: &str, open: &dyn Fn() -> Box<dyn Store>) {
    let view = "org.desk.NoteSearch";
    let answered = served(open, &[S1], view, &json!({}))
        .unwrap_or_else(|error| panic!("{store} {view} without q hides the row: {error}"));
    assert!(answered.is_empty(), "{store} {view}: {answered:?}");
    assert_eq!(interpreted(&[S1], view, &json!({})), Some(Vec::new()));
}

/// `{any: [{note: {contains: {param: q}}}, session_id == param.session_id]}`: leaving out `q`
/// alone never refuses the read (the interpreter hides the row), so the refusal of a read that
/// leaves out both names `session_id` only and proposes no guard on `q`, whose guarded forms
/// would change the answer of a read that sends `session_id` and leaves out `q`.
pub(crate) fn a_text_parameter_is_not_named(store: &str, open: &dyn Fn() -> Box<dyn Store>) {
    let view = "org.desk.SearchOrSession";
    let answered = served(open, &[S1], view, &json!({"session_id": "s9"}))
        .unwrap_or_else(|error| panic!("{store} {view} without q alone answers: {error}"));
    assert!(answered.is_empty(), "{store} {view}: {answered:?}");
    assert_eq!(
        interpreted(&[S1], view, &json!({"session_id": "s9"})),
        Some(Vec::new()),
        "{store} {view}: the interpreter hides the row without q alone"
    );
    let detail = refused(store, view, served(open, &[S1], view, &json!({})));
    assert_eq!(interpreted(&[S1], view, &json!({})), None);
    assert_names(store, view, &detail, &["the parameter session_id"]);
    assert_not_named(store, view, &detail, &["defined(param.q)"]);
}

/// Two parameters left out: both named, in the filter's order, in both guarded forms; one of
/// them sent: only the other named.
pub(crate) fn two_omitted_parameters(store: &str, open: &dyn Fn() -> Box<dyn Store>) {
    let view = "org.desk.TwoParams";
    let detail = refused(store, view, served(open, &[S1], view, &json!({})));
    assert_names(
        store,
        view,
        &detail,
        &[
            "the parameters session_id and other",
            "{all: [defined(param.session_id), defined(param.other), ",
            "{any: [{not: defined(param.session_id)}, {not: defined(param.other)}, ",
        ],
    );
    assert_eq!(interpreted(&[S1], view, &json!({})), None);
    let detail = refused(
        store,
        view,
        served(open, &[S1], view, &json!({"other": "a"})),
    );
    assert_names(store, view, &detail, &["the parameter session_id,"]);
    assert_not_named(store, view, &detail, &["defined(param.other)"]);
}

/// One parameter read on two comparisons: named once.
pub(crate) fn one_parameter_on_both_sides(store: &str, open: &dyn Fn() -> Box<dyn Store>) {
    let view = "org.desk.BothSides";
    let detail = refused(store, view, served(open, &[S1], view, &json!({})));
    assert_names(
        store,
        view,
        &detail,
        &[
            "compares the parameter session_id, which",
            "{all: [defined(param.session_id), {any: ",
        ],
    );
    assert_not_named(store, view, &detail, &["session_id and session_id"]);
    assert_eq!(interpreted(&[S1], view, &json!({})), None);
}

/// A guard on another parameter: without it, every row; with it, the omitted one alone named.
pub(crate) fn a_guard_on_another_parameter(store: &str, open: &dyn Fn() -> Box<dyn Store>) {
    let view = "org.desk.GuardOther";
    assert_eq!(
        served(open, &[S1], view, &json!({})).expect("every row without other"),
        ["i1"],
        "{store} {view}"
    );
    let detail = refused(
        store,
        view,
        served(open, &[S1], view, &json!({"other": "y"})),
    );
    assert_names(store, view, &detail, &["the parameter session_id,"]);
    assert_not_named(store, view, &detail, &["parameters"]);
    assert_names(
        store,
        view,
        &detail,
        &[
            "{all: [defined(param.session_id), {any: ",
            "{any: [{not: defined(param.session_id)}, {any: ",
        ],
    );
    assert_eq!(interpreted(&[S1], view, &json!({"other": "y"})), None);
}

/// `{all: [note == "n", {any: [{not: defined(param.other)}, kind == param.other]}]}` read
/// without `other` over a row of no note: the `any:` holds by its guard, so the filter is unknown
/// only through the row's `note` and keeps its `501` (D3), though it reads the omitted `other`.
pub(crate) fn a_decided_guard_does_not_make_a_row_field_a_parameter(
    store: &str,
    open: &dyn Fn() -> Box<dyn Store>,
) {
    let view = "org.desk.NoteAndGuardedOther";
    let noteless: Item = ("i1", "a", Some("s1"), None, None);
    let answer = served(open, &[noteless], view, &json!({}));
    assert!(
        matches!(answer, Err(HostError::Unsupported(_))),
        "{store} {view} without other over a row of no note: unsupported, not {answer:?}"
    );
    assert_eq!(interpreted(&[noteless], view, &json!({})), None);
}

/// `{any: [{all: [defined(param.other), kind == param.other]}, session_id ==
/// param.session_id]}` read without either: the guarded `all:` is false, so only `session_id`
/// leaves the filter unknown and only it is named.
pub(crate) fn a_guarded_omitted_parameter_is_not_named(
    store: &str,
    open: &dyn Fn() -> Box<dyn Store>,
) {
    let view = "org.desk.GuardedOtherOrSession";
    let detail = refused(store, view, served(open, &[S1], view, &json!({})));
    assert_names(store, view, &detail, &["the parameter session_id,"]);
    assert_not_named(store, view, &detail, &["parameters"]);
    assert_names(
        store,
        view,
        &detail,
        &[
            "{all: [defined(param.session_id), {any: ",
            "{any: [{not: defined(param.session_id)}, {any: ",
        ],
    );
    assert_eq!(interpreted(&[S1], view, &json!({})), None);
}

/// `{exists: {in: labels, as: label, that: {all: [defined(param.session_id), label ==
/// param.session_id]}}}` over a row that holds no `labels`: the filter is unknown because the
/// row holds no list, not because of the parameter, which its body already guards. Sending the
/// parameter leaves the read refused `Unsupported`, so leaving it out is refused the same way
/// (D3), and not as a parameter the caller could send.
pub(crate) fn a_quantifier_unknown_for_its_row(store: &str, open: &dyn Fn() -> Box<dyn Store>) {
    let view = "org.desk.GuardedLabels";
    let unlabelled: Item = ("i1", "a", Some("s1"), None, None);
    let sent = served(open, &[unlabelled], view, &json!({"session_id": "s1"}));
    assert!(
        matches!(sent, Err(HostError::Unsupported(_))),
        "{store} {view} with session_id over a row without labels: unsupported, not {sent:?}"
    );
    assert_eq!(
        interpreted(&[unlabelled], view, &json!({"session_id": "s1"})),
        None
    );
    let left_out = served(open, &[unlabelled], view, &json!({}));
    assert!(
        matches!(left_out, Err(HostError::Unsupported(_))),
        "{store} {view} without session_id over a row without labels: unsupported as with it \
         (the parameter is guarded and sending it changes nothing), not {left_out:?}"
    );
}

/// The cases above that name and refuse an omitted parameter, on the stores `open` gives;
/// [`a_text_parameter_is_not_named`] and [`a_quantifier_unknown_for_its_row`] run on their own.
pub(crate) fn naming_cases_on(store: &str, open: &dyn Fn() -> Box<dyn Store>) {
    not_over_a_comparison(store, open);
    nested_any_all_not(store, open);
    membership_in_an_omitted_list(store, open);
    not_over_contains_keeps_hiding(store, open);
    two_omitted_parameters(store, open);
    one_parameter_on_both_sides(store, open);
    a_guard_on_another_parameter(store, open);
    a_decided_guard_does_not_make_a_row_field_a_parameter(store, open);
    a_guarded_omitted_parameter_is_not_named(store, open);
}

fn on_memory_and_sqlite(case: fn(&str, &dyn Fn() -> Box<dyn Store>)) {
    case("memory", &|| Box::new(MemoryStore::default()));
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let drawn = std::cell::Cell::new(0_u32);
    case("sqlite", &|| {
        drawn.set(drawn.get() + 1);
        Box::new(
            SqliteStore::open(&state.path().join(format!("desk-{}.sqlite", drawn.get())))
                .expect("the SQLite file opens"),
        )
    });
}

#[test]
fn a_not_over_a_comparison_is_refused_as_a_parameter() {
    on_memory_and_sqlite(not_over_a_comparison);
}

#[test]
fn nested_any_all_not_refuse_only_an_undecided_row() {
    on_memory_and_sqlite(nested_any_all_not);
}

#[test]
fn membership_in_an_omitted_list_parameter_is_refused_as_a_parameter() {
    on_memory_and_sqlite(membership_in_an_omitted_list);
}

#[test]
fn a_not_over_contains_keeps_hiding_the_row() {
    on_memory_and_sqlite(not_over_contains_keeps_hiding);
}

#[test]
fn two_omitted_parameters_are_both_named_and_a_sent_one_is_not() {
    on_memory_and_sqlite(two_omitted_parameters);
}

#[test]
fn a_parameter_read_twice_is_named_once() {
    on_memory_and_sqlite(one_parameter_on_both_sides);
}

#[test]
fn a_guard_on_another_parameter_is_not_named() {
    on_memory_and_sqlite(a_guard_on_another_parameter);
}

#[test]
fn a_decided_guard_on_an_omitted_parameter_keeps_a_row_field_unsupported() {
    on_memory_and_sqlite(a_decided_guard_does_not_make_a_row_field_a_parameter);
}

#[test]
fn a_guarded_omitted_parameter_beside_an_unguarded_one_is_not_named() {
    on_memory_and_sqlite(a_guarded_omitted_parameter_is_not_named);
}

#[test]
fn a_text_parameter_the_interpreter_excuses_is_not_named() {
    on_memory_and_sqlite(a_text_parameter_is_not_named);
}

#[test]
fn a_quantifier_unknown_for_its_row_stays_unsupported() {
    on_memory_and_sqlite(a_quantifier_unknown_for_its_row);
}
