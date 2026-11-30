//! An update whose `sets:` writes its subject's identity re-keys the row (ess/23,
//! `ResolvedOutcome::identity_write`): the row comes to rest under the identity written, every
//! other field carried over, and the old identity names nothing. The kernel commits the removal of
//! the old row and the creation of the new one in one write group, so a row created under the new
//! identity in between refuses the whole group.
//!
//! The fixture is `tests/fixtures/adversary-re-key`; each case that runs commands compares the
//! kernel with ESS's interpreter, on the memory store and on SQLite.

use std::collections::BTreeMap;
use std::path::Path;

use ess_compiler::refs::{CommandRef, ViewRef};
use ess_conformance::interpret::Interpreted;
use ess_conformance::target::{
    ConformanceTarget, Deadline, ScenarioContext, SemanticCommandRequest, SemanticViewRequest,
};
use ess_primitives::consistency::QueryConsistency;
use ess_primitives::ids::CorrelationId;
use ess_primitives::node::Node;
use ess_primitives::time::Timestamp;
use serde_json::{Map, Value, json};
use spindle_kernel::{
    Change, ExecuteError, MemoryStore, NoExternals, Removal, Row, Scan, SqliteStore, Store,
    StoreError, Stored, Write, execute,
};

use super::related_guards::object;

const TAG: &str = "rekey.tags.Tag";
const CREATE: &str = "rekey.tags.CreateTag";
const RENAME: &str = "rekey.tags.RenameTag";
const TAGS: &str = "rekey.tags.Tags";

const EACH_TAG: &str = "rekeyeach.tags.Tag";
const EACH_TAGS: &str = "rekeyeach.tags.Tags";

fn ir() -> spindle_spec::EssIr {
    ir_of("adversary-re-key")
}

fn ir_of(fixture: &str) -> spindle_spec::EssIr {
    spindle_spec::load(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(fixture),
    )
    .unwrap_or_else(|error| panic!("the {fixture} fixture compiles: {error}"))
    .ir
}

/// What one step answered: the outcome, the declared error, and the events by name and payload.
type Answer = (String, Option<String>, Vec<(String, Map<String, Value>)>);

fn create(tag: &str, label: &str) -> (&'static str, Value) {
    (CREATE, json!({"tag_id": tag, "label": label}))
}

fn rename(tag: &str, to: &str) -> (&'static str, Value) {
    (RENAME, json!({"tag_id": tag, "to": to}))
}

/// Each store a case runs on, by name: memory, and SQLite in a directory of its own.
fn stores() -> Vec<(&'static str, Box<dyn Store>, Option<tempfile::TempDir>)> {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a scratch directory");
    let sqlite = SqliteStore::open(&dir.path().join("tags.sqlite")).expect("SQLite opens");
    vec![
        ("memory", Box::new(MemoryStore::default()), None),
        ("sqlite", Box::new(sqlite), Some(dir)),
    ]
}

fn kernel(ir: &spindle_spec::EssIr, store: &mut dyn Store, steps: &[(&str, Value)]) -> Vec<Answer> {
    steps
        .iter()
        .map(|(command, input)| {
            let executed = execute(ir, store, &mut NoExternals, command, &object(input.clone()))
                .unwrap_or_else(|error| panic!("{command} {input} runs: {error}"));
            (
                executed.outcome,
                executed.error.map(|error| error.name),
                executed
                    .events
                    .into_iter()
                    .map(|event| (event.name, event.payload))
                    .collect(),
            )
        })
        .collect()
}

/// Every stored tag of `entity` as the view lists it: its identity beside its fields.
fn listed(store: &mut dyn Store, entity: &str) -> Vec<Map<String, Value>> {
    store
        .scan(entity)
        .expect("the store scans")
        .into_iter()
        .map(|(identity, stored)| {
            let mut row: Map<String, Value> = stored.row.fields.into_iter().collect();
            row.insert("tag_id".to_owned(), identity);
            row
        })
        .collect()
}

fn json_of(node: &Node) -> Value {
    serde_json::to_value(node).expect("a node is JSON")
}

/// What ESS's interpreter answers for each step, and the view's rows after the last.
fn interpreted(
    ir: &spindle_spec::EssIr,
    view: &str,
    steps: &[(&str, Value)],
) -> (Vec<Answer>, Vec<Map<String, Value>>) {
    let target = Interpreted::for_model(ir.clone());
    let context = ScenarioContext::new(
        "rekey.tags/authored/re-key".parse().expect("a scenario id"),
        CorrelationId::new("re-key").expect("a correlation id"),
    );
    target.begin_scenario(&context).expect("the scenario opens");
    let mut answers = Vec::new();
    for (command, input) in steps {
        let input = object(input.clone())
            .into_iter()
            .map(|(field, value)| {
                let node: Node = serde_json::from_value(value).expect("a node");
                (field, node)
            })
            .collect();
        let executed = target
            .execute_command(SemanticCommandRequest {
                command: CommandRef::new(command.parse().expect("a command name")),
                actor: None,
                caller: None,
                input,
                correlation: context.correlation.clone(),
            })
            .unwrap_or_else(|error| panic!("the interpreter runs {command}: {error}"));
        answers.push((
            executed
                .outcome
                .map(|outcome| outcome.outcome.as_str().to_owned())
                .unwrap_or_default(),
            executed.error.map(|error| error.error.to_string()),
            executed
                .direct_events
                .iter()
                .map(|event| {
                    (
                        event.event.to_string(),
                        event
                            .payload
                            .iter()
                            .map(|(field, node)| (field.clone(), json_of(node)))
                            .collect(),
                    )
                })
                .collect(),
        ));
    }
    let rows = target
        .query_view(SemanticViewRequest {
            view: ViewRef::new(view.parse().expect("a view name")),
            params: BTreeMap::new(),
            consistency: QueryConsistency::Current,
            correlation: context.correlation.clone(),
            deadline: Deadline::at(Timestamp::from_epoch_millis(0)),
        })
        .expect("the interpreter reads the view")
        .rows
        .into_iter()
        .map(|row| {
            // A field the row holds nothing in is left out, as the store leaves it out.
            row.iter()
                .map(|(field, node)| (field.clone(), json_of(node)))
                .filter(|(_, value)| !value.is_null())
                .collect()
        })
        .collect();
    target.end_scenario(&context).expect("the scenario closes");
    (answers, rows)
}

fn outcomes(answers: &[Answer]) -> Vec<(&str, Option<&str>)> {
    answers
        .iter()
        .map(|(outcome, error, _)| (outcome.as_str(), error.as_deref()))
        .collect()
}

#[test]
fn a_re_key_onto_a_carried_identity_answers_the_collision() {
    let ir = ir();
    let steps = [
        create("t1", "one"),
        create("t2", "two"),
        rename("t1", "t2"),
        rename("t1", "t1"),
    ];
    let (ess_answers, ess_rows) = interpreted(&ir, TAGS, &steps);
    assert_eq!(
        outcomes(&ess_answers),
        [
            ("created", None),
            ("created", None),
            ("taken", Some("rekey.tags.TagTaken")),
            ("taken", Some("rekey.tags.TagTaken")),
        ],
        "ESS's interpreter refuses a rename onto an identity a row carries, its own included"
    );
    for (name, mut store, _dir) in stores() {
        let store = store.as_mut();
        assert_eq!(
            kernel(&ir, store, &steps),
            ess_answers,
            "{name}: outcomes, errors and events agree"
        );
        assert_eq!(
            listed(store, TAG),
            ess_rows,
            "{name}: the refused renames wrote nothing"
        );
    }
}

#[test]
fn a_re_keyed_row_keeps_its_other_fields_and_views_list_it_once() {
    let ir = ir();
    let steps = [create("t1", "one"), rename("t1", "t2")];
    let (ess_answers, ess_rows) = interpreted(&ir, TAGS, &steps);
    assert_eq!(
        ess_rows,
        [object(json!({"tag_id": "t2", "label": "one"}))],
        "ESS's interpreter lists the renamed tag once, under t2, with its label"
    );
    for (name, mut store, _dir) in stores() {
        let store = store.as_mut();
        assert_eq!(
            kernel(&ir, store, &steps),
            ess_answers,
            "{name}: outcomes, errors and events agree"
        );
        assert_eq!(listed(store, TAG), ess_rows, "{name}: one row, under t2");
        let stored = store
            .load(TAG, &json!("t2"))
            .expect("the store reads")
            .unwrap_or_else(|| panic!("{name}: t2 holds the row"));
        assert_eq!(
            stored.row.fields,
            BTreeMap::from([("label".to_owned(), json!("one"))]),
            "{name}: the stored row holds its fields, not its identity"
        );
        assert_eq!(
            store.load(TAG, &json!("t1")).expect("the store reads"),
            None,
            "{name}: t1 names nothing"
        );
    }
}

#[test]
fn a_re_key_survives_a_restart_on_sqlite() {
    let ir = ir();
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a scratch directory");
    let path = dir.path().join("tags.sqlite");
    {
        let mut store = SqliteStore::open(&path).expect("SQLite opens");
        kernel(&ir, &mut store, &[create("t1", "one"), rename("t1", "t2")]);
    }
    let mut store = SqliteStore::open(&path).expect("SQLite opens again");
    let held = store
        .load(TAG, &json!("t2"))
        .expect("the store reads")
        .expect("t2 holds the row after the restart");
    assert_eq!(held.row.fields["label"], json!("one"));
    assert_eq!(
        store.load(TAG, &json!("t1")).expect("the store reads"),
        None,
        "t1 names nothing after the restart"
    );
    let events: Vec<String> = store
        .events_after(0, 64)
        .expect("the events read back")
        .into_iter()
        .map(|committed| committed.event.name)
        .collect();
    assert_eq!(
        events,
        ["rekey.tags.TagCreated", "rekey.tags.TagRenamed"],
        "each event is recorded once"
    );
}

fn tag(identity: &str, label: &str, expected: Option<u64>) -> Change {
    Change {
        entity: TAG.to_owned(),
        identity: json!(identity),
        expected,
        row: Row {
            state: "Kept".to_owned(),
            fields: BTreeMap::from([("label".to_owned(), json!(label))]),
        },
        events: Vec::new(),
        scanned: Vec::new(),
    }
}

/// The store behaviour the re-key relies on: a group that removes `t1` and creates `t2` is
/// refused whole once another write created `t2` after the read.
#[test]
fn a_concurrent_creation_of_the_new_identity_refuses_the_whole_group() {
    let mut store = MemoryStore::default();
    store
        .commit(&tag("t1", "one", None))
        .expect("t1 is created");
    let read = store
        .load(TAG, &json!("t1"))
        .expect("the store reads")
        .expect("t1 is held");
    store
        .commit(&tag("t2", "racer", None))
        .expect("another writer creates t2");
    let refused = store.commit_all(&[
        Write::Remove(Removal {
            entity: TAG.to_owned(),
            identity: json!("t1"),
            expected: read.version,
            events: Vec::new(),
            scanned: Vec::new(),
        }),
        Write::Commit(tag("t2", "one", None)),
    ]);
    assert!(
        matches!(refused, Err(StoreError::Conflict { .. })),
        "the creation of t2 conflicts: {refused:?}"
    );
    assert_eq!(
        store.load(TAG, &json!("t1")).expect("the store reads"),
        Some(read),
        "t1 still holds the row"
    );
}

/// A store that, inside the first group of writes, creates `t2` on its inner store before it
/// forwards the group: another writer taking the new identity between the decision and the
/// commit.
struct Racing {
    inner: MemoryStore,
    raced: bool,
}

impl Store for Racing {
    fn load(&mut self, entity: &str, identity: &Value) -> Result<Option<Stored>, StoreError> {
        self.inner.load(entity, identity)
    }

    fn commit(&mut self, change: &Change) -> Result<(), StoreError> {
        self.inner.commit(change)
    }

    fn remove(&mut self, removal: &Removal) -> Result<(), StoreError> {
        self.inner.remove(removal)
    }

    fn commit_all(&mut self, writes: &[Write]) -> Result<(), StoreError> {
        if !self.raced {
            self.raced = true;
            self.inner.commit(&tag("t2", "racer", None))?;
        }
        self.inner.commit_all(writes)
    }

    fn scan(&mut self, entity: &str) -> Result<Scan, StoreError> {
        self.inner.scan(entity)
    }
}

#[test]
fn a_re_key_racing_a_creation_is_refused_whole() {
    let ir = ir();
    let mut store = Racing {
        inner: MemoryStore::default(),
        raced: false,
    };
    kernel(&ir, &mut store, &[create("t1", "one")]);
    let answered = execute(
        &ir,
        &mut store,
        &mut NoExternals,
        RENAME,
        &object(json!({"tag_id": "t1", "to": "t2"})),
    );
    assert!(
        matches!(
            answered,
            Err(ExecuteError::Store(StoreError::Conflict { .. }))
        ),
        "the rename is refused with the store's conflict: {answered:?}"
    );
    let label = |store: &mut Racing, identity: &str| {
        store
            .load(TAG, &json!(identity))
            .expect("the store reads")
            .map(|stored| stored.row.fields)
    };
    assert_eq!(
        label(&mut store, "t1"),
        Some(BTreeMap::from([("label".to_owned(), json!("one"))])),
        "t1 still holds the row's old fields"
    );
    assert_eq!(
        label(&mut store, "t2"),
        Some(BTreeMap::from([("label".to_owned(), json!("racer"))])),
        "t2 holds only the racing row"
    );
}

/// `tests/fixtures/re-key-each`: `CreateTag t1`, then `command` renaming `t1` to `t2` beside an
/// `each:` entry over its own entity whose list names `t2`, on each store, compared with ESS's
/// interpreter, which applies the entry to the state after the re-key. `expected` is the view's
/// rows the interpreter answers.
fn re_keyed_beside_each(command: &str, input: Value, expected: &[Value]) {
    let ir = ir_of("re-key-each");
    let steps = [
        (
            "rekeyeach.tags.CreateTag",
            json!({"tag_id": "t1", "label": "one"}),
        ),
        (command, input),
    ];
    let (ess_answers, ess_rows) = interpreted(&ir, EACH_TAGS, &steps);
    assert_eq!(
        outcomes(&ess_answers),
        [("created", None), ("renamed", None)],
        "ESS's interpreter takes the rename"
    );
    let expected: Vec<Map<String, Value>> = expected.iter().cloned().map(object).collect();
    assert_eq!(ess_rows, expected, "ESS's interpreter's view rows");
    for (name, mut store, _dir) in stores() {
        let store = store.as_mut();
        assert_eq!(
            kernel(&ir, store, &steps),
            ess_answers,
            "{name}: outcomes, errors and events agree"
        );
        assert_eq!(
            listed(store, EACH_TAG),
            ess_rows,
            "{name}: the tags agree with the interpreter's view rows"
        );
        assert_eq!(
            store.load(EACH_TAG, &json!("t1")).expect("the store reads"),
            None,
            "{name}: t1 names nothing"
        );
    }
}

#[test]
fn an_updating_each_element_naming_the_new_identity_updates_the_re_keyed_row() {
    re_keyed_beside_each(
        "rekeyeach.tags.RenameNoting",
        json!({"tag_id": "t1", "to": "t2", "note": "n", "tags": [{"tag_id": "t2"}]}),
        &[json!({"tag_id": "t2", "label": "one", "note": "n"})],
    );
}

#[test]
fn a_deleting_each_element_naming_the_new_identity_removes_the_re_keyed_row() {
    re_keyed_beside_each(
        "rekeyeach.tags.RenamePurging",
        json!({"tag_id": "t1", "to": "t2", "tags": [{"tag_id": "t2"}]}),
        &[],
    );
}
