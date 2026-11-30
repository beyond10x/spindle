//! An update that writes its subject's identity re-keys the row (ess/23,
//! `ess_compiler::ir::ResolvedOutcome::identity_write`): ESS's interpreter moves the row under the
//! identity `sets:` writes, and the old identity names nothing. Found by the adversary of
//! `story:value-source-through-a-stored-reference` while reading through a reference that is the
//! subject's identity; this module reads no related value, so it runs unchanged at that story's
//! base.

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
use serde_json::{Value, json};
use spindle_kernel::{MemoryStore, NoExternals, Store, execute};

use super::related_guards::object;

const TAG: &str = "rekey.tags.Tag";

fn ir() -> spindle_spec::EssIr {
    spindle_spec::load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/adversary-re-key"),
    )
    .expect("the adversary-re-key fixture compiles")
    .ir
}

fn steps() -> Vec<(&'static str, Value)> {
    vec![
        (
            "rekey.tags.CreateTag",
            json!({"tag_id": "t1", "label": "one"}),
        ),
        ("rekey.tags.RenameTag", json!({"tag_id": "t1", "to": "t2"})),
        (
            "rekey.tags.RelabelTag",
            json!({"tag_id": "t2", "label": "two"}),
        ),
        (
            "rekey.tags.RelabelTag",
            json!({"tag_id": "t1", "label": "gone"}),
        ),
    ]
}

/// Each command's outcome, then the tag row under each of `t1` and `t2` (`null` for none).
fn kernel() -> (Vec<String>, Vec<Value>) {
    kernel_on(&mut MemoryStore::default())
}

/// [`kernel`]'s steps and reads on `store`.
pub(super) fn kernel_on(store: &mut dyn Store) -> (Vec<String>, Vec<Value>) {
    let ir = ir();
    let outcomes = steps()
        .into_iter()
        .map(|(command, input)| {
            match execute(&ir, store, &mut NoExternals, command, &object(input)) {
                Ok(executed) => executed.outcome,
                Err(error) => format!("refused: {error}"),
            }
        })
        .collect();
    let rows = ["t1", "t2"]
        .iter()
        .map(|identity| {
            store
                .load(TAG, &json!(identity))
                .expect("the store reads")
                .map_or(
                    Value::Null,
                    |stored| json!({"tag_id": identity, "label": stored.row.fields["label"]}),
                )
        })
        .collect();
    (outcomes, rows)
}

pub(super) fn interpreted() -> (Vec<String>, Vec<Value>) {
    let target = Interpreted::for_model(ir());
    let context = ScenarioContext::new(
        "rekey.tags/authored/rekey".parse().expect("a scenario id"),
        CorrelationId::new("rekey").expect("a correlation id"),
    );
    target.begin_scenario(&context).expect("the scenario opens");
    let outcomes = steps()
        .into_iter()
        .map(|(command, input)| {
            let input = object(input)
                .into_iter()
                .map(|(field, value)| {
                    let node: Node = serde_json::from_value(value).expect("a node");
                    (field, node)
                })
                .collect();
            match target.execute_command(SemanticCommandRequest {
                command: CommandRef::new(command.parse().expect("a command name")),
                actor: None,
                caller: None,
                input,
                correlation: context.correlation.clone(),
            }) {
                Ok(result) => result
                    .outcome
                    .map(|outcome| outcome.to_string())
                    .and_then(|outcome| outcome.rsplit_once('/').map(|(_, name)| name.to_owned()))
                    .unwrap_or_default(),
                Err(error) => format!("refused: {error:?}"),
            }
        })
        .collect();
    let listed: Vec<Value> = target
        .query_view(SemanticViewRequest {
            view: ViewRef::new("rekey.tags.Tags".parse().expect("a view name")),
            params: BTreeMap::new(),
            consistency: QueryConsistency::Current,
            correlation: context.correlation.clone(),
            deadline: Deadline::at(Timestamp::from_epoch_millis(0)),
        })
        .unwrap_or_else(|error| panic!("the tags view reads: {error:?}"))
        .rows
        .iter()
        .map(|row| {
            Value::Object(
                row.iter()
                    .map(|(field, value)| {
                        (field.clone(), serde_json::to_value(value).expect("JSON"))
                    })
                    .collect(),
            )
        })
        .collect();
    let rows = ["t1", "t2"]
        .iter()
        .map(|identity| {
            listed
                .iter()
                .find(|row| row["tag_id"] == json!(identity))
                .cloned()
                .unwrap_or(Value::Null)
        })
        .collect();
    target.end_scenario(&context).expect("the scenario closes");
    (outcomes, rows)
}

#[test]
fn a_re_keying_update_rests_under_the_new_identity() {
    let expected = (
        vec![
            "created".to_owned(),
            "renamed".to_owned(),
            "relabelled".to_owned(),
            "no-such-tag".to_owned(),
        ],
        vec![Value::Null, json!({"tag_id": "t2", "label": "two"})],
    );
    assert_eq!(interpreted(), expected, "ESS's interpreter re-keys the row");
    assert_eq!(
        kernel(),
        expected,
        "the kernel answers and writes as ESS's interpreter: the renamed tag rests under t2 and t1 names nothing"
    );
}

/// The case above, its steps run on a SQLite store in a scratch file: the same comparison.
#[cfg(feature = "sqlite")]
#[test]
fn a_re_keying_update_rests_under_the_new_identity_on_sqlite() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a scratch directory");
    let mut store =
        spindle_kernel::SqliteStore::open(&dir.path().join("tags.sqlite")).expect("SQLite opens");
    assert_eq!(
        kernel_on(&mut store),
        interpreted(),
        "on SQLite the renamed tag rests under t2 and t1 names nothing, as ESS's interpreter answers"
    );
}
