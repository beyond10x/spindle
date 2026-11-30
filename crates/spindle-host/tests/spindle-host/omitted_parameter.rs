//! A view filter that compares with an `Optional` parameter the read left out
//! (`story:view-filter-on-an-omitted-parameter`): `session_id == param.session_id` read without
//! `session_id` is unknown for a row ESS's interpreter cannot decide without it, so the read is
//! refused, as the interpreter refuses it, as a refusal of the read's parameters
//! ([`HostError::Parameters`]) naming the parameter and the two guarded forms of the filter; a
//! read with the parameter, a guarded filter, an empty source, and a row the filter decides
//! without the parameter are answered as the interpreter answers them, on the memory, SQLite and
//! PostgreSQL stores.
//!
//! `tests/fixtures/omitted-parameter` declares one component, `desk`, keeping items of a kind
//! and, some of them, of a session, and four views with an `Optional` parameter `session_id`:
//! `ItemOfSession` (`session_id == param.session_id`), `KindOrSession`
//! (`{any: [kind == "x", session_id == param.session_id]}`), and the two guarded forms of the
//! first, `ItemOfSessionOrNone` and `ItemOfSessionOrAll`.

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

pub(crate) const OF_SESSION: &str = "org.desk.ItemOfSession";
pub(crate) const KIND_OR_SESSION: &str = "org.desk.KindOrSession";
pub(crate) const OR_NONE: &str = "org.desk.ItemOfSessionOrNone";
pub(crate) const OR_ALL: &str = "org.desk.ItemOfSessionOrAll";
const ADD: &str = "org.desk.AddItem";

/// Items each of a session, two of kind `a`: no row of `KindOrSession` is decided without the
/// session.
pub(crate) const SESSIONS: [(&str, &str, Option<&str>); 3] = [
    ("i1", "a", Some("s1")),
    ("i2", "x", Some("s2")),
    ("i3", "a", Some("s1")),
];
/// Items of kind `x`, one without a session: every row of `KindOrSession` is decided by its kind.
pub(crate) const ALL_X: [(&str, &str, Option<&str>); 2] =
    [("i1", "x", Some("s1")), ("i2", "x", None)];

pub(crate) fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/omitted-parameter")
}

fn ir() -> ess_compiler::EssIr {
    spindle_spec::load(&fixture())
        .expect("the omitted-parameter fixture compiles")
        .ir
}

/// The input of `AddItem` for `item`.
pub(crate) fn added((id, kind, session): (&str, &str, Option<&str>)) -> Value {
    let mut input = json!({"item_id": id, "kind": kind});
    if let Some(session) = session {
        input["session_id"] = json!(session);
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
        "name = \"omitted-parameter\"\n",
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

/// A host whose component `desk` keeps its state in `store`, with `items` added.
fn host(store: Box<dyn Store>, items: &[(&str, &str, Option<&str>)]) -> Host {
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

/// ESS's interpreter with `items` added.
fn interpreter(items: &[(&str, &str, Option<&str>)]) -> Interpreted {
    let interpreter = Interpreted::for_model(ir());
    let correlation = CorrelationId::new("omitted-parameter").expect("a correlation");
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

/// The item ids the interpreter answers for `view` with `params`, in its order, or `None` where
/// it refuses the read.
fn interpreted(interpreter: &Interpreted, view: &str, params: &Value) -> Option<Vec<String>> {
    let answer = interpreter
        .query_view(SemanticViewRequest {
            view: view.parse().expect("a view name"),
            params: serde_json::from_value::<BTreeMap<String, Node>>(params.clone())
                .expect("the parameters as ESS values"),
            consistency: QueryConsistency::Current,
            correlation: CorrelationId::new("omitted-parameter").expect("a correlation"),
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

/// The item ids `view` answers on `host` for `params`, in its order, or the error it refuses
/// the read with.
fn served(host: &mut Host, view: &str, params: &Value) -> Result<Vec<String>, HostError> {
    host.list_with(view, &object(params.clone())).map(|rows| {
        rows.iter()
            .map(|row| row["item_id"].as_str().expect("an item id").to_owned())
            .collect()
    })
}

/// Fails unless `refused` is the refusal of the read's parameters of `view` read without
/// `session_id`: [`HostError::Parameters`] for `view`, naming `session_id` and both guarded forms
/// of the filter as the flow writer prints them.
pub(crate) fn assert_refused_for_the_parameter(store: &str, view: &str, refused: &str) {
    for named in [
        "session_id",
        "{all: [defined(param.session_id), ",
        "{any: [{not: defined(param.session_id)}, ",
    ] {
        assert!(
            refused.contains(named),
            "{store} {view}: the refusal names {named}: {refused}"
        );
    }
}

/// Every case of the story's acceptance that reads through [`Host::list_with`], on hosts whose
/// `desk` keeps its state in a store `open` gives, a fresh one per host, against ESS's
/// interpreter. Panics naming the first that does not hold.
pub(crate) fn holds_on(store: &str, open: &dyn Fn() -> Box<dyn Store>) {
    let interpreter_of_sessions = interpreter(&SESSIONS);
    let mut sessions = host(open(), &SESSIONS);
    let without = json!({});

    for view in [OF_SESSION, KIND_OR_SESSION] {
        let refused = served(&mut sessions, view, &without);
        match &refused {
            Err(HostError::Parameters {
                view: named,
                detail,
            }) => {
                assert_eq!(named, view, "{store}: the refusal names the view");
                assert_refused_for_the_parameter(store, view, detail);
            }
            other => panic!(
                "{store} {view} without session_id: a refusal of the read's parameters, not \
                 {other:?}"
            ),
        }
        assert_eq!(
            interpreted(&interpreter_of_sessions, view, &without),
            None,
            "{store} {view}: ESS's interpreter refuses the read too"
        );
    }

    for (view, params, rows) in [
        (OF_SESSION, json!({"session_id": "s1"}), vec!["i1", "i3"]),
        (OF_SESSION, json!({"session_id": "s9"}), vec![]),
        (
            KIND_OR_SESSION,
            json!({"session_id": "s1"}),
            vec!["i1", "i2", "i3"],
        ),
        (OR_NONE, json!({}), vec![]),
        (OR_NONE, json!({"session_id": "s2"}), vec!["i2"]),
        (OR_ALL, json!({}), vec!["i1", "i2", "i3"]),
        (OR_ALL, json!({"session_id": "s2"}), vec!["i2"]),
    ] {
        let answered = served(&mut sessions, view, &params)
            .unwrap_or_else(|error| panic!("{store} {view} {params} answers: {error}"));
        assert_eq!(answered, rows, "{store} {view} {params}");
        assert_eq!(
            Some(answered),
            interpreted(&interpreter_of_sessions, view, &params),
            "{store} {view} {params}: as ESS's interpreter answers"
        );
    }

    let mut empty = host(open(), &[]);
    for view in [OF_SESSION, KIND_OR_SESSION, OR_NONE, OR_ALL] {
        let answered = served(&mut empty, view, &without)
            .unwrap_or_else(|error| panic!("{store} {view} over no row answers: {error}"));
        assert!(
            answered.is_empty(),
            "{store} {view} over no row: {answered:?}"
        );
        assert_eq!(
            interpreted(&interpreter(&[]), view, &without),
            Some(Vec::new()),
            "{store} {view} over no row: as ESS's interpreter answers"
        );
    }

    let mut kinds = host(open(), &ALL_X);
    let answered = served(&mut kinds, KIND_OR_SESSION, &without)
        .unwrap_or_else(|error| panic!("{store} {KIND_OR_SESSION} over kind x answers: {error}"));
    assert_eq!(
        answered,
        ["i1", "i2"],
        "{store}: every row is decided by its kind"
    );
    assert_eq!(
        Some(answered),
        interpreted(&interpreter(&ALL_X), KIND_OR_SESSION, &without),
        "{store} {KIND_OR_SESSION}: as ESS's interpreter answers"
    );
}

#[test]
fn an_omitted_parameter_is_refused_as_a_parameter_on_memory_and_sqlite() {
    holds_on("memory", &|| Box::new(MemoryStore::default()));
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let drawn = std::cell::Cell::new(0_u32);
    holds_on("sqlite", &|| {
        drawn.set(drawn.get() + 1);
        Box::new(
            SqliteStore::open(&state.path().join(format!("desk-{}.sqlite", drawn.get())))
                .expect("the SQLite file opens"),
        )
    });
}

/// Whether a read is refused for its parameters or as unsupported does not depend on the order
/// of its rows: `ItemOfSession` read without `session_id` over an item of a session (unknown
/// only without the parameter) and an item of none (unknown with it too, through its own
/// `Optional` field) is unsupported whichever of the two identities comes first; over items
/// all of a session it is refused for its parameters, naming `session_id` once. Each host keeps
/// `desk` in a store `open` gives.
pub(crate) fn class_does_not_follow_row_order(store: &str, open: &dyn Fn() -> Box<dyn Store>) {
    let without = json!({});
    for items in [
        [("i1", "a", Some("s1")), ("i2", "a", None)],
        [("i1", "a", None), ("i2", "a", Some("s1"))],
    ] {
        let mut host = host(open(), &items);
        match served(&mut host, OF_SESSION, &without) {
            Err(HostError::Unsupported(detail)) => assert!(
                detail.contains("is unknown for a row") && !detail.contains("send "),
                "{store} {items:?}: the refusal names the unknown filter and asks for no \
                 parameter: {detail}"
            ),
            other => panic!(
                "{store} {OF_SESSION} without session_id over {items:?}: unsupported, as a row \
                 of no session is unknown with the parameter sent too, not {other:?}"
            ),
        }
        assert_eq!(
            interpreted(&interpreter(&items), OF_SESSION, &without),
            None,
            "{store} {items:?}: ESS's interpreter refuses the read"
        );
    }
    for items in [
        [("i1", "a", Some("s1")), ("i2", "x", Some("s2"))],
        [("i1", "x", Some("s2")), ("i2", "a", Some("s1"))],
    ] {
        let mut host = host(open(), &items);
        match served(&mut host, OF_SESSION, &without) {
            Err(HostError::Parameters { view, detail }) => {
                assert_eq!(view, OF_SESSION, "{store} {items:?}");
                assert_refused_for_the_parameter(store, OF_SESSION, &detail);
                assert_eq!(
                    detail.matches("defined(param.session_id)").count(),
                    2,
                    "{store} {items:?}: session_id is guarded once in each form: {detail}"
                );
            }
            other => panic!(
                "{store} {OF_SESSION} without session_id over {items:?}: a refusal of the read's \
                 parameters, not {other:?}"
            ),
        }
    }
}

#[test]
fn the_refusal_class_does_not_follow_row_order_on_memory_and_sqlite() {
    class_does_not_follow_row_order("memory", &|| Box::new(MemoryStore::default()));
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let drawn = std::cell::Cell::new(0_u32);
    class_does_not_follow_row_order("sqlite", &|| {
        drawn.set(drawn.get() + 1);
        Box::new(
            SqliteStore::open(&state.path().join(format!("desk-{}.sqlite", drawn.get())))
                .expect("the SQLite file opens"),
        )
    });
}

/// A read of one row by its identity ([`Host::view`]) carries no parameter, so a filter unknown
/// for the row only without one is refused for the read's parameters naming the two guarded
/// forms of the filter, and does not ask for the parameter.
#[test]
fn a_read_of_one_row_does_not_ask_for_a_parameter_it_cannot_carry() {
    let mut host = host(Box::new(MemoryStore::default()), &SESSIONS);
    match host.view(OF_SESSION, &json!("i1")) {
        Err(HostError::Parameters { view, detail }) => {
            assert_eq!(view, OF_SESSION);
            assert_refused_for_the_parameter("memory", OF_SESSION, &detail);
            assert!(
                !detail.contains("send "),
                "a read of one row cannot send a parameter: {detail}"
            );
        }
        other => panic!("{OF_SESSION} of i1: a refusal of the read's parameters, not {other:?}"),
    }
}

/// No view of the fixture whose filter names `session_id` answers "not implemented" when the read
/// leaves it out, over a source holding a row its filter cannot decide without it.
#[test]
fn no_view_of_the_fixture_is_unsupported_without_the_parameter() {
    let mut host = host(Box::new(MemoryStore::default()), &SESSIONS);
    for view in ir().views().keys() {
        let view = view.to_string();
        let answer = served(&mut host, &view, &json!({}));
        assert!(
            !matches!(answer, Err(HostError::Unsupported(_))),
            "{view} without session_id: {answer:?}"
        );
    }
}

/// A filter unknown only for a row's `Optional` field, with no parameter left out, keeps its
/// refusal as unsupported: `ItemOfSession` read with `session_id` over an item of no session.
#[test]
fn a_row_field_alone_keeps_its_unsupported_refusal() {
    let mut host = host(Box::new(MemoryStore::default()), &ALL_X);
    let answer = served(&mut host, OF_SESSION, &json!({"session_id": "s1"}));
    match answer {
        Err(HostError::Unsupported(detail)) => assert!(
            detail.contains("{all: [defined(session_id), "),
            "the refusal names the row field's guard: {detail}"
        ),
        other => panic!("{OF_SESSION} over an item of no session: unsupported, not {other:?}"),
    }
    assert_eq!(
        interpreted(
            &interpreter(&ALL_X),
            OF_SESSION,
            &json!({"session_id": "s1"})
        ),
        None
    );
}
