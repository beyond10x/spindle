//! Adversary cases for `story:value-source-through-a-stored-reference`: a value read through a
//! reference stored on the subject (`{related: {via: <field>, …}}`), run on the kernel and on
//! ESS's interpreter over the fixture `tests/fixtures/adversary-related-subject`, answers and
//! written rows compared.
//!
//! What the unit's own cases do not reach: a `creates:` branch filling an `Optional` reference
//! from an `Optional` input (absent, `null`, naming no row), an upsert whose creating and updating
//! branches both read the reference, `sets:` entries that read the reference before the entry that
//! changes it, an `affects:` entry that changes the target row in the same outcome, a reference to
//! the subject's own entity naming the subject itself, a reference that names a row of another
//! entity, the subject's identity as the reference (a profile keyed by its campaign), and the same
//! steps on the SQLite store.

use std::collections::BTreeMap;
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

const REGISTER: &str = "probe.desk.RegisterCampaign";
const DELETE: &str = "probe.desk.DeleteCampaign";
const LAUNCH: &str = "probe.desk.LaunchCampaign";
const CREATE: &str = "probe.desk.CreateItem";
const PUT: &str = "probe.desk.PutItem";
const REASSIGN: &str = "probe.desk.Reassign";
const STAMP: &str = "probe.desk.Stamp";
const SET_PEER: &str = "probe.desk.SetPeer";
const PEER: &str = "probe.desk.Peer";
const CREATE_PROFILE: &str = "probe.desk.CreateProfile";
const TOUCH_PROFILE: &str = "probe.desk.TouchProfile";
const REKEY_PROFILE: &str = "probe.desk.RekeyProfile";

/// Each entity observed: its name, its identity field and the view that lists it.
const OBSERVED: [(&str, &str, &str); 3] = [
    ("probe.desk.Item", "item_id", "probe.desk.Items"),
    ("probe.desk.Campaign", "campaign_id", "probe.desk.Campaigns"),
    ("probe.desk.Profile", "campaign_id", "probe.desk.Profiles"),
];

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/adversary-related-subject")
}

fn ir() -> spindle_spec::EssIr {
    spindle_spec::load(&root())
        .expect("the adversary-related-subject fixture compiles")
        .ir
}

#[derive(Debug, PartialEq)]
enum Answer {
    Took { outcome: String, events: Vec<Value> },
    NoValue,
    Request,
    Unsupported,
    Other(String),
}

/// Each command's answer, then the rows of every observed entity by identity, `null` fields left
/// out on both sides.
#[derive(Debug, PartialEq)]
struct Observed {
    answers: Vec<Answer>,
    rows: BTreeMap<String, Vec<Value>>,
}

type Step = (&'static str, Value);

fn without_nulls(fields: impl IntoIterator<Item = (String, Value)>) -> Value {
    Value::Object(
        fields
            .into_iter()
            .filter(|(_, value)| !value.is_null())
            .collect(),
    )
}

fn kernel_answer(result: Result<Executed, ExecuteError>) -> Answer {
    match result {
        Ok(executed) => Answer::Took {
            outcome: executed.outcome,
            events: executed
                .events
                .into_iter()
                .map(|event| without_nulls(event.payload))
                .collect(),
        },
        Err(ExecuteError::NoValue { .. }) => Answer::NoValue,
        Err(ExecuteError::InvalidInput(_)) => Answer::Request,
        Err(ExecuteError::Unsupported { .. }) => Answer::Unsupported,
        Err(other) => Answer::Other(other.to_string()),
    }
}

/// `steps` on the kernel over `store`, then the rows `identities` names, per observed entity.
fn kernel_on(
    store: &mut dyn Store,
    ir: &spindle_spec::EssIr,
    steps: &[Step],
    identities: &[&str],
) -> Observed {
    let answers = steps
        .iter()
        .map(|(command, input)| {
            kernel_answer(execute(
                ir,
                store,
                &mut NoExternals,
                command,
                &object(input.clone()),
            ))
        })
        .collect();
    let rows = OBSERVED
        .iter()
        .map(|(entity, key, _)| {
            let held = identities
                .iter()
                .filter_map(|identity| {
                    store
                        .load(entity, &json!(identity))
                        .expect("the store reads")
                        .map(|stored| {
                            let mut fields: Map<String, Value> =
                                stored.row.fields.into_iter().collect();
                            fields.insert((*key).to_owned(), json!(identity));
                            without_nulls(fields)
                        })
                })
                .collect();
            ((*entity).to_owned(), held)
        })
        .collect();
    Observed { answers, rows }
}

fn kernel(ir: &spindle_spec::EssIr, steps: &[Step], identities: &[&str]) -> Observed {
    kernel_on(&mut MemoryStore::default(), ir, steps, identities)
}

fn json_of(node: &Node) -> Value {
    serde_json::to_value(node).expect("a node is JSON")
}

/// `steps` on ESS's interpreter, then the rows `identities` names, read through each view.
fn interpreted(ir: &spindle_spec::EssIr, steps: &[Step], identities: &[&str]) -> Observed {
    let target = Interpreted::for_model(ir.clone());
    let context = ScenarioContext::new(
        "probe.desk/authored/subject"
            .parse()
            .expect("a scenario id"),
        CorrelationId::new("probe").expect("a correlation id"),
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
                            without_nulls(
                                event
                                    .payload
                                    .iter()
                                    .map(|(field, value)| (field.clone(), json_of(value))),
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
    let rows = OBSERVED
        .iter()
        .map(|(entity, key, view)| {
            let listed: Vec<Value> = target
                .query_view(SemanticViewRequest {
                    view: ViewRef::new(view.parse().expect("a view name")),
                    params: BTreeMap::new(),
                    consistency: QueryConsistency::Current,
                    correlation: context.correlation.clone(),
                    deadline: Deadline::at(Timestamp::from_epoch_millis(0)),
                })
                .unwrap_or_else(|error| panic!("the view {view} reads: {error:?}"))
                .rows
                .iter()
                .map(|row| {
                    without_nulls(
                        row.iter()
                            .map(|(field, value)| (field.clone(), json_of(value))),
                    )
                })
                .collect();
            let held = identities
                .iter()
                .filter_map(|identity| {
                    listed
                        .iter()
                        .find(|row| row[*key] == json!(identity))
                        .cloned()
                })
                .collect();
            ((*entity).to_owned(), held)
        })
        .collect();
    target.end_scenario(&context).expect("the scenario closes");
    Observed { answers, rows }
}

fn campaign(id: &str, caller: &str) -> Step {
    (REGISTER, json!({"campaign_id": id, "caller_id": caller}))
}

/// `steps` on the kernel, checked against ESS's interpreter; the kernel's observation.
fn agreed(name: &str, steps: &[Step], identities: &[&str]) -> Observed {
    let ir = ir();
    let spindle = kernel(&ir, steps, identities);
    assert_eq!(
        spindle,
        interpreted(&ir, steps, identities),
        "{name}: ESS's interpreter answers and writes the same (left: the kernel, right: ESS)"
    );
    spindle
}

fn created_with_optional_input() -> Vec<Step> {
    vec![
        campaign("c1", "clr-1"),
        campaign("c2", "clr-2"),
        (LAUNCH, json!({"campaign_id": "c2"})),
        (
            CREATE,
            json!({"item_id": "i1", "campaign_id": "c1", "backup_id": "c2"}),
        ),
        (CREATE, json!({"item_id": "i2", "campaign_id": "c2"})),
        (
            CREATE,
            json!({"item_id": "i3", "campaign_id": "c1", "backup_id": null}),
        ),
        (
            CREATE,
            json!({"item_id": "i4", "campaign_id": "c1", "backup_id": "c-none"}),
        ),
    ]
}

/// A creating branch fills `backup_id` from an `Optional` input: given, left out, `null`, and
/// naming no campaign. The first three are taken, the backup's caller left out where none is
/// named; the last names no row and gives no value.
#[test]
fn a_creating_branch_reads_an_optional_reference_from_an_optional_input() {
    let spindle = agreed(
        "optional input on creation",
        &created_with_optional_input(),
        &["i1", "i2", "i3", "i4"],
    );
    assert_eq!(
        spindle.answers[3],
        Answer::Took {
            outcome: "created".to_owned(),
            events: vec![json!({"item_id": "i1", "caller_id": "clr-1", "backup_caller": "clr-2"})],
        }
    );
    assert_eq!(
        spindle.answers[4],
        Answer::Took {
            outcome: "created".to_owned(),
            events: vec![json!({"item_id": "i2", "caller_id": "clr-2"})],
        }
    );
    assert_eq!(spindle.answers[6], Answer::NoValue);
    assert_eq!(
        spindle.rows["probe.desk.Item"][1],
        json!({"item_id": "i2", "campaign_id": "c2", "caller_id": "clr-2", "campaign_state": "Live"}),
        "the state of the campaign the input names is read on creation"
    );
}

fn upserted() -> Vec<Step> {
    vec![
        campaign("c1", "clr-1"),
        campaign("c2", "clr-2"),
        (PUT, json!({"item_id": "i1", "campaign_id": "c1"})),
        (PUT, json!({"item_id": "i1", "campaign_id": "c2"})),
        (PUT, json!({"item_id": "i1", "campaign_id": "c-none"})),
        (PUT, json!({"item_id": "i1", "campaign_id": "c1"})),
        (PUT, json!({"item_id": "i2", "campaign_id": "c-none"})),
    ]
}

/// An upsert: the creating branch reads the campaign its input names, the updating branch the
/// one the row named before; once the row names no campaign, the updating branch gives no value.
#[test]
fn an_upsert_reads_the_input_on_creation_and_the_row_on_update() {
    let spindle = agreed("upsert", &upserted(), &["i1", "i2"]);
    let took = |caller: &str, outcome: &str, item: &str| Answer::Took {
        outcome: outcome.to_owned(),
        events: vec![json!({"item_id": item, "caller_id": caller})],
    };
    assert_eq!(spindle.answers[2], took("clr-1", "created", "i1"));
    assert_eq!(spindle.answers[3], took("clr-1", "refreshed", "i1"));
    assert_eq!(spindle.answers[4], took("clr-2", "refreshed", "i1"));
    assert_eq!(spindle.answers[5], Answer::NoValue);
    assert_eq!(spindle.answers[6], Answer::NoValue);
}

fn reassigned() -> Vec<Step> {
    vec![
        campaign("c1", "clr-1"),
        campaign("c2", "clr-2"),
        (LAUNCH, json!({"campaign_id": "c1"})),
        (CREATE, json!({"item_id": "i1", "campaign_id": "c1"})),
        (REASSIGN, json!({"item_id": "i1", "campaign_id": "c2"})),
        (REASSIGN, json!({"item_id": "i1", "campaign_id": "c1"})),
    ]
}

/// `sets:` entries that read a reference before the entries that change it, the `Optional` one
/// absent before: each reads the row as it was before the outcome, whatever the order.
#[test]
fn reads_listed_before_the_change_of_the_reference_read_the_row_before() {
    let spindle = agreed("reassigned", &reassigned(), &["i1"]);
    assert_eq!(
        spindle.answers[4],
        Answer::Took {
            outcome: "reassigned".to_owned(),
            events: vec![json!({"item_id": "i1", "caller_id": "clr-1"})],
        },
        "the first reassignment reads the campaign before and no backup"
    );
    assert_eq!(
        spindle.answers[5],
        Answer::Took {
            outcome: "reassigned".to_owned(),
            events: vec![json!({"item_id": "i1", "caller_id": "clr-2", "backup_caller": "clr-2"})],
        }
    );
    assert_eq!(
        spindle.rows["probe.desk.Item"],
        [json!({
            "item_id": "i1",
            "campaign_id": "c1",
            "backup_id": "c1",
            "caller_id": "clr-2",
            "backup_caller": "clr-2",
            "campaign_state": "Draft",
        })]
    );
}

fn stamped() -> Vec<Step> {
    vec![
        campaign("c1", "clr-1"),
        (CREATE, json!({"item_id": "i1", "campaign_id": "c1"})),
        (STAMP, json!({"item_id": "i1", "caller_id": "clr-9"})),
        (STAMP, json!({"item_id": "i1", "caller_id": "clr-8"})),
    ]
}

/// An `affects:` entry changes the campaign the item names in the same outcome: the item and the
/// event take the caller the campaign held before.
#[test]
fn a_target_row_changed_in_the_same_outcome_is_read_as_it_was_before() {
    let spindle = agreed("stamped", &stamped(), &["i1", "c1"]);
    assert_eq!(
        spindle.answers[2],
        Answer::Took {
            outcome: "stamped".to_owned(),
            events: vec![json!({"item_id": "i1", "caller_id": "clr-1"})],
        }
    );
    assert_eq!(
        spindle.answers[3],
        Answer::Took {
            outcome: "stamped".to_owned(),
            events: vec![json!({"item_id": "i1", "caller_id": "clr-9"})],
        }
    );
    assert_eq!(
        spindle.rows["probe.desk.Campaign"],
        [json!({"campaign_id": "c1", "caller_id": "clr-8"})]
    );
}

fn peered() -> Vec<Step> {
    vec![
        campaign("c1", "clr-1"),
        (CREATE, json!({"item_id": "i1", "campaign_id": "c1"})),
        (CREATE, json!({"item_id": "i2", "campaign_id": "c1"})),
        (SET_PEER, json!({"item_id": "i1", "peer_id": "i1"})),
        (PEER, json!({"item_id": "i1", "caller_id": "clr-x"})),
        (PEER, json!({"item_id": "i1", "caller_id": "clr-y"})),
        (SET_PEER, json!({"item_id": "i2", "peer_id": "i1"})),
        (PEER, json!({"item_id": "i2", "caller_id": "clr-z"})),
        (SET_PEER, json!({"item_id": "i2", "peer_id": "c1"})),
        (PEER, json!({"item_id": "i2", "caller_id": "clr-w"})),
        (SET_PEER, json!({"item_id": "i2", "peer_id": null})),
        (PEER, json!({"item_id": "i2", "caller_id": "clr-v"})),
    ]
}

/// A reference to the subject's own entity: naming the subject itself it reads the subject as it
/// was before the outcome, naming another item that item, naming the identity of a row of another
/// entity no row, and `null` nothing.
#[test]
fn a_reference_naming_the_subject_itself_or_another_entity_s_row() {
    let spindle = agreed("peered", &peered(), &["i1", "i2"]);
    let took = |item: &str, peer: Option<&str>| Answer::Took {
        outcome: "peered".to_owned(),
        events: vec![match peer {
            Some(peer) => json!({"item_id": item, "peer_caller": peer}),
            None => json!({"item_id": item}),
        }],
    };
    assert_eq!(spindle.answers[4], took("i1", Some("clr-1")));
    assert_eq!(spindle.answers[5], took("i1", Some("clr-x")));
    assert_eq!(spindle.answers[7], took("i2", Some("clr-y")));
    assert_eq!(spindle.answers[9], Answer::NoValue);
    assert_eq!(spindle.answers[11], took("i2", None));
}

fn profiled() -> Vec<Step> {
    vec![
        campaign("c1", "clr-1"),
        campaign("c2", "clr-2"),
        (CREATE, json!({"item_id": "i1", "campaign_id": "c1"})),
        (CREATE_PROFILE, json!({"campaign_id": "c1"})),
        (STAMP, json!({"item_id": "i1", "caller_id": "clr-9"})),
        (TOUCH_PROFILE, json!({"campaign_id": "c1"})),
        (CREATE_PROFILE, json!({"campaign_id": "c-none"})),
        (TOUCH_PROFILE, json!({"campaign_id": "c-none"})),
        (CREATE_PROFILE, json!({"campaign_id": "c2"})),
        (DELETE, json!({"campaign_id": "c2"})),
        (TOUCH_PROFILE, json!({"campaign_id": "c2"})),
    ]
}

/// The reference is the subject's identity (a profile keyed by the campaign it extends): on
/// creation the input the identity is published from, on update the addressed identity; a
/// campaign none carries, or one deleted since, gives no value.
#[test]
fn the_subject_s_identity_as_the_reference() {
    let spindle = agreed("profiled", &profiled(), &["c1", "c2", "c-none"]);
    assert_eq!(
        spindle.answers[3],
        Answer::Took {
            outcome: "created".to_owned(),
            events: vec![json!({"campaign_id": "c1", "caller_id": "clr-1"})],
        }
    );
    assert_eq!(
        spindle.answers[5],
        Answer::Took {
            outcome: "touched".to_owned(),
            events: vec![json!({"campaign_id": "c1", "caller_id": "clr-9"})],
        }
    );
    assert_eq!(spindle.answers[6], Answer::NoValue);
    assert_eq!(spindle.answers[10], Answer::NoValue);
}

fn rekeyed() -> Vec<Step> {
    vec![
        campaign("c1", "clr-1"),
        campaign("c2", "clr-2"),
        (CREATE_PROFILE, json!({"campaign_id": "c1"})),
        (REKEY_PROFILE, json!({"campaign_id": "c1", "to": "c2"})),
        (TOUCH_PROFILE, json!({"campaign_id": "c2"})),
        (TOUCH_PROFILE, json!({"campaign_id": "c1"})),
    ]
}

/// An update that re-keys the profile (`sets:` writes its identity, ess/23) and reads through
/// that identity in the same outcome: the read takes the campaign the profile extended before,
/// as ESS's interpreter answers. Only the re-keying command's answer is compared here; where the
/// row comes to rest is `a_re_keying_update_rests_under_the_new_identity`'s.
#[test]
fn a_re_keying_update_reads_through_the_identity_it_held_before() {
    let ir = ir();
    let steps = &rekeyed()[..4];
    let spindle = kernel(&ir, steps, &[]);
    assert_eq!(
        spindle.answers,
        interpreted(&ir, steps, &[]).answers,
        "ESS's interpreter answers the same"
    );
    assert_eq!(
        spindle.answers[3],
        Answer::Took {
            outcome: "rekeyed".to_owned(),
            events: vec![json!({"campaign_id": "c2", "caller_id": "clr-1"})],
        },
        "the re-key reads the caller of the campaign the profile extended before"
    );
}

/// Where the re-keyed profile comes to rest, read back with a touch under each identity, against
/// ESS's interpreter. The re-key itself is not this story's (`adversary_re_key`); this case holds
/// that the read through the identity stays right once the re-key lands.
#[test]
fn a_re_keyed_profile_reads_through_its_new_identity() {
    agreed("rekeyed", &rekeyed(), &["c1", "c2"]);
}

/// Every case above, its steps run on SQLite and on the memory store: the same answers and rows.
#[cfg(feature = "sqlite")]
#[test]
fn the_sqlite_store_answers_and_writes_as_the_memory_store() {
    let ir = ir();
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a scratch directory");
    let cases: [(&str, Vec<Step>, &[&str]); 7] = [
        ("rekeyed", rekeyed(), &["c1", "c2"]),
        (
            "optional input",
            created_with_optional_input(),
            &["i1", "i2", "i3", "i4"],
        ),
        ("upsert", upserted(), &["i1", "i2"]),
        ("reassigned", reassigned(), &["i1"]),
        ("stamped", stamped(), &["i1", "c1"]),
        ("peered", peered(), &["i1", "i2"]),
        ("profiled", profiled(), &["c1", "c2", "c-none"]),
    ];
    for (index, (name, steps, identities)) in cases.iter().enumerate() {
        let mut sqlite =
            spindle_kernel::SqliteStore::open(&dir.path().join(format!("{index}.sqlite")))
                .expect("SQLite opens");
        assert_eq!(
            kernel_on(&mut sqlite, &ir, steps, identities),
            kernel(&ir, steps, identities),
            "{name}: SQLite (left) answers and writes as the memory store (right)"
        );
    }
}

/// D1 left open whether ESS's compiler admits a reference typed as a list for a value source; at
/// the pinned ESS it refuses one stored on the subject, so the kernel's list check on the subject
/// form is reached by no compiled model.
#[test]
fn a_list_typed_reference_on_the_subject_is_refused_by_ess_s_compiler() {
    let read = |path: &str| std::fs::read_to_string(root().join(path)).expect("the fixture reads");
    let domain = read("domains/desk.yaml");
    let field = "      - name: peer_id\n        type: Optional<String>\n        presence: null_when_absent\n";
    let relation = "      - {name: peer, kind: references, target: probe.desk.Item, cardinality: one, via: peer_id}\n";
    let read_peer = "peer_caller: {related: {via: peer_id, field: caller_id}}";
    assert_eq!(domain.matches(field).count(), 1, "one peer field");
    assert_eq!(domain.matches(relation).count(), 1, "one peer relation");
    let domain = domain
        .replace(
            field,
            &format!("      - name: extra_ids\n        type: List<probe.desk.CampaignId>\n{field}"),
        )
        .replace(
            relation,
            &format!(
                "{relation}      - {{name: extras, kind: references, target: probe.desk.Campaign, cardinality: many, via: extra_ids}}\n"
            ),
        )
        .replace(
            read_peer,
            "peer_caller: {related: {via: extra_ids, field: caller_id}}",
        );
    let refused = spindle_spec::compile(
        &["system.yaml".to_owned(), "domains/desk.yaml".to_owned()],
        &[read("system.yaml"), domain],
    )
    .expect_err("ESS's compiler refuses a value read through a list stored on the subject");
    assert!(
        format!("{refused:?}").contains("extra_ids"),
        "the refusal names the list: {refused:?}"
    );
}
