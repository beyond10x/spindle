//! A value read through a reference stored on the subject (`{related: {via: <field>, field: …}}`):
//! the reference as the subject row held it before the outcome, or on a creating branch the input
//! the branch fills the field from, and the row it names as the store held it then, as ESS's
//! interpreter reads it (`interpret::execute::determined::Reads::related`)
//! (`story:value-source-through-a-stored-reference`).
//!
//! The fixture `tests/fixtures/related-subject` declares campaigns, each with a caller and an
//! `Optional` owner, and items that store a required `campaign_id` and an `Optional` `backup_id`,
//! both naming a campaign. `Dial` takes the caller and the state of the item's campaign and the
//! caller of its backup; `Move` sets `campaign_id` and reads the caller through it in the same
//! outcome; `CreateItem` fills `campaign_id` from its input and leaves `backup_id` unfilled;
//! `DialOwner` reads through a chain that starts at the subject.

use std::path::Path;

use ess_compiler::refs::{CommandRef, ViewRef};
use ess_conformance::TargetError;
use ess_conformance::interpret::Interpreted;
use ess_conformance::target::{
    ConformanceTarget, Deadline, ScenarioContext, SemanticCommandRequest, SemanticViewRequest,
};
use ess_primitives::consistency::QueryConsistency;
use ess_primitives::ids::CorrelationId;
use ess_primitives::node::Node;
use ess_primitives::time::Timestamp;
use serde_json::{Map, Value, json};
use spindle_kernel::{ExecuteError, Executed, MemoryStore, NoExternals, Store, execute};

use super::related_guards::object;

const ITEM: &str = "dial.desk.Item";
const REGISTER_CAMPAIGN: &str = "dial.desk.RegisterCampaign";
const LAUNCH: &str = "dial.desk.LaunchCampaign";
const DELETE: &str = "dial.desk.DeleteCampaign";
const CREATE: &str = "dial.desk.CreateItem";
const BACKUP: &str = "dial.desk.SetBackup";
const DIAL: &str = "dial.desk.Dial";
const MOVE: &str = "dial.desk.Move";
const DIAL_OWNER: &str = "dial.desk.DialOwner";

fn ir() -> spindle_spec::EssIr {
    spindle_spec::load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/related-subject"),
    )
    .expect("the related-subject fixture compiles")
    .ir
}

/// What one command was answered: the outcome with the payload of every event it published, or
/// the kind of answer it was refused with, named as ESS's interpreter names it.
#[derive(Debug, PartialEq)]
enum Answer {
    Took {
        outcome: String,
        events: Vec<Value>,
    },
    /// No value determined: the kernel's `no_value`, ESS's `Undetermined::NoValue`.
    NoValue,
    /// The request is not what the model declares: the kernel's `invalid_input`, ESS's
    /// `Undetermined::Request`.
    Request,
    /// A construct not run: the kernel's `unsupported`, ESS's `Undetermined::NotInterpreted`.
    Unsupported,
    Other(String),
}

/// What a run observed: each command's answer, then every item row named, by identity.
#[derive(Debug, PartialEq)]
struct Observed {
    answers: Vec<Answer>,
    rows: Vec<Value>,
}

fn kernel_answer(result: Result<Executed, ExecuteError>) -> Answer {
    match result {
        Ok(executed) => Answer::Took {
            outcome: executed.outcome,
            events: executed
                .events
                .into_iter()
                .map(|event| Value::Object(event.payload.into_iter().collect()))
                .collect(),
        },
        Err(ExecuteError::NoValue { .. }) => Answer::NoValue,
        Err(ExecuteError::InvalidInput(_)) => Answer::Request,
        Err(ExecuteError::Unsupported { .. }) => Answer::Unsupported,
        Err(other) => Answer::Other(other.to_string()),
    }
}

/// `steps` on the kernel over one [`MemoryStore`], then the item rows `items` names.
fn kernel(ir: &spindle_spec::EssIr, steps: &[(&str, Value)], items: &[&str]) -> Observed {
    let mut store = MemoryStore::default();
    let answers = steps
        .iter()
        .map(|(command, input)| {
            kernel_answer(execute(
                ir,
                &mut store,
                &mut NoExternals,
                command,
                &object(input.clone()),
            ))
        })
        .collect();
    let rows = items
        .iter()
        .map(|identity| {
            store
                .load(ITEM, &json!(identity))
                .expect("the store reads")
                .map_or(Value::Null, |stored| {
                    let mut fields: Map<String, Value> = stored.row.fields.into_iter().collect();
                    fields.insert("item_id".to_owned(), json!(identity));
                    Value::Object(fields)
                })
        })
        .collect();
    Observed { answers, rows }
}

fn json_of(node: &Node) -> Value {
    serde_json::to_value(node).expect("a node is JSON")
}

/// `steps` on ESS's interpreter, then the item rows `items` names, read through the `Items` view.
fn interpreted(ir: &spindle_spec::EssIr, steps: &[(&str, Value)], items: &[&str]) -> Observed {
    let target = Interpreted::for_model(ir.clone());
    let context = ScenarioContext::new(
        "dial.desk/authored/subject".parse().expect("a scenario id"),
        CorrelationId::new("subject").expect("a correlation id"),
    );
    target.begin_scenario(&context).expect("the scenario opens");
    let answers = steps
        .iter()
        .map(|(command, input)| {
            let input = object(input.clone())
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
                Ok(result) => Answer::Took {
                    outcome: result
                        .outcome
                        .map(|outcome| outcome.to_string())
                        .and_then(|outcome| {
                            outcome.rsplit_once('/').map(|(_, name)| name.to_owned())
                        })
                        .unwrap_or_default(),
                    events: result
                        .direct_events
                        .iter()
                        .map(|event| {
                            Value::Object(
                                event
                                    .payload
                                    .iter()
                                    .map(|(field, value)| (field.clone(), json_of(value)))
                                    .collect(),
                            )
                        })
                        .collect(),
                },
                Err(TargetError::Unavailable { detail, .. })
                    if detail.contains("the request is not what the model declares") =>
                {
                    Answer::Request
                }
                Err(TargetError::Unsupported { why, .. })
                    if why.contains("to the implementation") =>
                {
                    Answer::NoValue
                }
                Err(TargetError::Unsupported { .. }) => Answer::Unsupported,
                Err(other) => Answer::Other(format!("{other:?}")),
            }
        })
        .collect();
    let held: Vec<Value> = target
        .query_view(SemanticViewRequest {
            view: ViewRef::new("dial.desk.Items".parse().expect("a view name")),
            params: std::collections::BTreeMap::new(),
            consistency: QueryConsistency::Current,
            correlation: context.correlation.clone(),
            deadline: Deadline::at(Timestamp::from_epoch_millis(0)),
        })
        .unwrap_or_else(|error| panic!("the items view reads: {error:?}"))
        .rows
        .iter()
        .map(|row| {
            Value::Object(
                row.iter()
                    .filter(|(_, value)| **value != Node::Null)
                    .map(|(field, value)| (field.clone(), json_of(value)))
                    .collect(),
            )
        })
        .collect();
    let rows = items
        .iter()
        .map(|identity| {
            held.iter()
                .find(|row| row["item_id"] == json!(identity))
                .cloned()
                .unwrap_or(Value::Null)
        })
        .collect();
    target.end_scenario(&context).expect("the scenario closes");
    Observed { answers, rows }
}

fn campaign(id: &str, caller: &str) -> (&'static str, Value) {
    (
        REGISTER_CAMPAIGN,
        json!({"campaign_id": id, "caller_id": caller}),
    )
}

fn item(id: &str, campaign: &str) -> (&'static str, Value) {
    (CREATE, json!({"item_id": id, "campaign_id": campaign}))
}

fn backup(id: &str, campaign: Option<&str>) -> (&'static str, Value) {
    let mut input = json!({"item_id": id});
    if let Some(campaign) = campaign {
        input["backup_id"] = json!(campaign);
    }
    (BACKUP, input)
}

fn dial(id: &str) -> (&'static str, Value) {
    (DIAL, json!({"item_id": id}))
}

/// One case: its name, its steps and the items whose rows it observes.
type Case = (&'static str, Vec<(&'static str, Value)>, Vec<&'static str>);

fn dialled() -> Case {
    (
        "dialled through the stored reference",
        vec![
            campaign("cmp-1", "clr-1"),
            campaign("cmp-2", "clr-2"),
            item("itm-1", "cmp-1"),
            (LAUNCH, json!({"campaign_id": "cmp-1"})),
            backup("itm-1", Some("cmp-2")),
            dial("itm-1"),
        ],
        vec!["itm-1"],
    )
}

fn no_backup() -> Case {
    (
        "no backup reference",
        vec![
            campaign("cmp-1", "clr-1"),
            item("itm-1", "cmp-1"),
            dial("itm-1"),
        ],
        vec!["itm-1"],
    )
}

fn backup_cleared() -> Case {
    (
        "a backup reference cleared",
        vec![
            campaign("cmp-1", "clr-1"),
            campaign("cmp-2", "clr-2"),
            item("itm-1", "cmp-1"),
            backup("itm-1", Some("cmp-2")),
            dial("itm-1"),
            backup("itm-1", None),
            dial("itm-1"),
        ],
        vec!["itm-1"],
    )
}

fn deleted() -> Case {
    (
        "the campaign deleted",
        vec![
            campaign("cmp-1", "clr-1"),
            item("itm-1", "cmp-1"),
            (DELETE, json!({"campaign_id": "cmp-1"})),
            dial("itm-1"),
        ],
        vec!["itm-1"],
    )
}

fn backup_deleted() -> Case {
    (
        "the backup campaign deleted",
        vec![
            campaign("cmp-1", "clr-1"),
            campaign("cmp-2", "clr-2"),
            item("itm-1", "cmp-1"),
            backup("itm-1", Some("cmp-2")),
            (DELETE, json!({"campaign_id": "cmp-2"})),
            dial("itm-1"),
        ],
        vec!["itm-1"],
    )
}

fn moved() -> Case {
    (
        "moved to another campaign",
        vec![
            campaign("cmp-1", "clr-1"),
            campaign("cmp-2", "clr-2"),
            item("itm-1", "cmp-1"),
            (MOVE, json!({"item_id": "itm-1", "campaign_id": "cmp-2"})),
            dial("itm-1"),
        ],
        vec!["itm-1"],
    )
}

fn created() -> Case {
    (
        "created for a campaign",
        vec![
            campaign("cmp-1", "clr-1"),
            item("itm-1", "cmp-1"),
            item("itm-2", "cmp-none"),
        ],
        vec!["itm-1", "itm-2"],
    )
}

fn cases() -> [Case; 7] {
    [
        dialled(),
        no_backup(),
        backup_cleared(),
        deleted(),
        backup_deleted(),
        moved(),
        created(),
    ]
}

/// `case` on the kernel, checked against ESS's interpreter.
fn agreed(ir: &spindle_spec::EssIr, (name, steps, items): &Case) -> Observed {
    let spindle = kernel(ir, steps, items);
    assert_eq!(
        spindle,
        interpreted(ir, steps, items),
        "{name}: ESS's interpreter answers and writes the same"
    );
    spindle
}

#[test]
fn a_value_reads_through_a_reference_stored_on_the_subject() {
    let ir = ir();
    let spindle = agreed(&ir, &dialled());
    assert_eq!(
        spindle.answers.last(),
        Some(&Answer::Took {
            outcome: "dialled".to_owned(),
            events: vec![json!({
                "item_id": "itm-1",
                "caller_id": "clr-1",
                "campaign_state": "Live",
                "backup_caller": "clr-2",
            })],
        }),
        "the event holds the caller and the state of the campaign the item names"
    );
    assert_eq!(
        spindle.rows,
        [json!({
            "item_id": "itm-1",
            "campaign_id": "cmp-1",
            "backup_id": "cmp-2",
            "caller_id": "clr-1",
            "backup_caller": "clr-2",
        })],
        "the row holds the callers read through its stored references"
    );
}

#[test]
fn an_absent_optional_reference_on_the_subject_leaves_the_value_absent() {
    let ir = ir();
    let spindle = agreed(&ir, &no_backup());
    assert_eq!(
        spindle.answers.last(),
        Some(&Answer::Took {
            outcome: "dialled".to_owned(),
            events: vec![json!({
                "item_id": "itm-1",
                "caller_id": "clr-1",
                "campaign_state": "Draft",
            })],
        }),
        "the outcome is taken and the event leaves the backup's caller out"
    );
    assert_eq!(
        spindle.rows,
        [json!({"item_id": "itm-1", "campaign_id": "cmp-1", "caller_id": "clr-1"})],
        "the row leaves the backup's caller out"
    );
    agreed(&ir, &backup_cleared());
}

#[test]
fn a_stored_reference_naming_no_row_gives_no_value() {
    let ir = ir();
    for case in [deleted(), backup_deleted()] {
        let spindle = agreed(&ir, &case);
        assert_eq!(
            spindle.answers.last(),
            Some(&Answer::NoValue),
            "{}: no value is determined",
            case.0
        );
        let mut created = spindle.rows[0].clone();
        created.as_object_mut().expect("a row").remove("backup_id");
        assert_eq!(
            created,
            json!({"item_id": "itm-1", "campaign_id": "cmp-1", "caller_id": "clr-1"}),
            "{}: the refused dial writes nothing",
            case.0
        );
    }
}

#[test]
fn the_reference_is_read_before_the_outcome() {
    let ir = ir();
    let spindle = agreed(&ir, &moved());
    assert_eq!(
        spindle.answers[3],
        Answer::Took {
            outcome: "moved".to_owned(),
            events: vec![json!({"item_id": "itm-1", "caller_id": "clr-1"})],
        },
        "the move reads the caller of the campaign the item named before it"
    );
    assert_eq!(
        spindle.answers[4],
        Answer::Took {
            outcome: "dialled".to_owned(),
            events: vec![json!({
                "item_id": "itm-1",
                "caller_id": "clr-2",
                "campaign_state": "Draft",
            })],
        },
        "the next dial reads the campaign the move stored"
    );
}

#[test]
fn a_creating_branch_reads_the_reference_from_its_input() {
    let ir = ir();
    let spindle = agreed(&ir, &created());
    assert_eq!(
        spindle.answers[1],
        Answer::Took {
            outcome: "created".to_owned(),
            events: vec![json!({"item_id": "itm-1", "caller_id": "clr-1"})],
        },
        "the creation reads the caller of the campaign its input names"
    );
    assert_eq!(
        spindle.rows[0],
        json!({"item_id": "itm-1", "campaign_id": "cmp-1", "caller_id": "clr-1"}),
        "the created row holds that caller"
    );
    assert_eq!(
        spindle.answers[2],
        Answer::NoValue,
        "an input naming no campaign gives no value"
    );
    assert_eq!(spindle.rows[1], Value::Null, "and nothing is written");
}

/// D3 as ESS 0.99.2 holds it: a creating branch reads a stored reference only where it fills the
/// field from its input (`ess-domain` `command::value_expression::related_via`), so a branch that
/// leaves `backup_id` unfilled and reads through it is refused by ESS's compiler, and no compiled
/// model brings that read to the kernel. The fixture's `CreateItem`, given that read in its
/// `sets:` and its event, is compiled in memory.
#[test]
fn a_creating_branch_that_does_not_fill_the_reference_reads_no_row() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/related-subject");
    let read = |path: &str| std::fs::read_to_string(root.join(path)).expect("the fixture reads");
    let domain = read("domains/desk.yaml");
    let creating = "creates: dial.desk.Item\n        instance: item_id\n        sets:\n";
    let unfilled = "          backup_caller: {related: {via: backup_id, field: caller_id}}\n";
    let published = "          dial.desk.ItemCreated:\n            item_id: input.item_id\n";
    let declared = "  - name: dial.desk.ItemCreated\n    fields:\n";
    let field = "      - name: backup_caller\n        type: Optional<dial.desk.CallerId>\n";
    for (text, what) in [
        (creating, "one creating branch"),
        (published, "one creating payload"),
        (declared, "one creating event"),
    ] {
        assert_eq!(domain.matches(text).count(), 1, "{what}");
    }
    let domain = domain
        .replace(creating, &format!("{creating}{unfilled}"))
        .replace(published, &format!("{published}  {unfilled}"))
        .replace(declared, &format!("{declared}{field}"));
    let refused = spindle_spec::compile(
        &["system.yaml".to_owned(), "domains/desk.yaml".to_owned()],
        &[read("system.yaml"), domain],
    )
    .expect_err("ESS's compiler refuses a read through a reference the creation does not fill");
    let refused = format!("{refused:?}");
    assert!(
        refused.contains("CreateItem.outcomes.created.sets.backup_caller")
            && refused.contains(
                "CreateItem.outcomes.created.payload.dial.desk.ItemCreated.backup_caller"
            )
            && refused.contains("a `creates:` outcome has no row before it"),
        "both reads are refused, naming the creation: {refused}"
    );
    let spindle = agreed(&ir(), &created());
    assert!(
        spindle.rows[0].get("backup_caller").is_none(),
        "the fixture's creation, which reads no backup, leaves it out: {}",
        spindle.rows[0]
    );
}

#[test]
fn related_subject_values_agree_with_the_interpreter() {
    let ir = ir();
    for case in cases() {
        agreed(&ir, &case);
    }
}

#[test]
fn a_chain_from_the_subject_stays_refused() {
    let ir = ir();
    let command = ir
        .commands()
        .values()
        .find(|command| command.name.to_string() == DIAL_OWNER)
        .expect("the command");
    let refused = spindle_kernel::runs(&ir, command)
        .expect_err("a chain that starts at the subject is refused");
    assert!(
        refused.to_string().contains("the value source"),
        "the refusal names the value source: {refused}"
    );
    let spindle = kernel(
        &ir,
        &[
            campaign("cmp-1", "clr-1"),
            item("itm-1", "cmp-1"),
            (DIAL_OWNER, json!({"item_id": "itm-1"})),
        ],
        &[],
    );
    assert_eq!(spindle.answers[2], Answer::Unsupported, "and run, refused");
}

/// D6: the status row says what is served now.
#[test]
fn the_status_row_names_the_subject_read() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../spindle-docs/src/status.rs");
    let status = std::fs::read_to_string(&path).expect("the status rows read");
    let row = status
        .split("shipped(")
        .find(|row| row.contains("\"Values read through two rows\""))
        .expect("the row \"Values read through two rows\"");
    assert!(
        !row.contains("A chain that starts at a field of the subject stays refused."),
        "the row no longer says only that a chain from the subject stays refused: {row}"
    );
    assert!(
        row.contains("reads through a reference stored on the subject the same way, one hop"),
        "the row names the subject read: {row}"
    );
    for evidence in [
        "crates/spindle-kernel/tests/spindle-kernel/related_chain_values.rs::a_value_source_through_two_rows_reads_the_far_row",
        "crates/spindle-kernel/tests/spindle-kernel/related_subject_values.rs::related_subject_values_agree_with_the_interpreter",
    ] {
        assert!(
            row.contains(evidence),
            "the row names {evidence} among the tests that hold it: {row}"
        );
    }
}
