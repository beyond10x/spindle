//! Adversary cases for `story:an-update-that-writes-the-identity-moves-the-row` (wave 50, U2), run
//! by the in-process host and by ESS's interpreter on the same steps.
//!
//! `tests/fixtures/adversary-w50-u2` renames tags by an `updates:` that writes `tag_id`, beside an
//! `each:` entry over a list of tags that sets a note on each (`RenameNoting`) or removes each
//! held one (`RenamePurging`), and moves bins keyed by a `Decimal`. ESS's interpreter re-keys the
//! subject first and applies the `each:` entry to the store as the re-key left it
//! (`interpret/execute.rs` `take`, then `set_effects::apply`/`elements`), so an element naming the
//! new identity acts on the re-keyed row.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ess_compiler::EssIr;
use ess_compiler::refs::{CommandRef, ViewRef};
use ess_conformance::interpret::Interpreted;
use ess_conformance::{
    AdmittedSuite, ConformanceTarget, Deadline, ScenarioContext, ScenarioId,
    SemanticCommandRequest, SemanticViewRequest, Status,
};
use ess_primitives::consistency::QueryConsistency;
use ess_primitives::ids::CorrelationId;
use ess_primitives::node::Node;
use ess_primitives::time::Timestamp;
use serde_json::{Value, json};
use spindle_capability::Environment;
use spindle_conformance::HostTarget;

const SHELF: &str = "crates/spindle-conformance/tests/fixtures/adversary-w50-u2";
const REKEY: &str = "crates/spindle-kernel/tests/fixtures/adversary-re-key";
const VIEWS: [&str; 2] = ["shelf.tags.Tags", "shelf.tags.Bins"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load(path: &str) -> EssIr {
    spindle_spec::load(&root().join(path))
        .unwrap_or_else(|error| panic!("{path} loads: {error}"))
        .ir
}

fn laptop() -> Environment {
    let text = std::fs::read_to_string(root().join("examples/environments/laptop.toml"))
        .expect("the laptop environment reads");
    spindle_conformance::in_memory(&Environment::parse(&text).expect("it parses"))
}

/// What one target answered for each step (`outcome / error`, or the target's error), and each
/// view's rows after the last step.
#[derive(Debug, PartialEq)]
struct Observed {
    answers: Vec<String>,
    rows: BTreeMap<String, Vec<BTreeMap<String, Node>>>,
}

fn observe(target: &impl ConformanceTarget, steps: &[(&str, Value)]) -> Observed {
    let scenario = ScenarioContext::new(
        ScenarioId::parse("shelf.tags.RenameNoting/authored/adversary-w50-u2")
            .expect("a scenario id"),
        CorrelationId::new("adversary-w50-u2").expect("a correlation"),
    );
    target
        .begin_scenario(&scenario)
        .expect("the scenario opens");
    let mut answers = Vec::new();
    for (command, input) in steps {
        let Value::Object(input) = input else {
            panic!("an input is an object");
        };
        let input = input
            .iter()
            .map(|(field, value)| {
                let node: Node = serde_json::from_value(value.clone()).expect("a node");
                (field.clone(), node)
            })
            .collect();
        let answer = match target.execute_command(SemanticCommandRequest {
            command: command.parse::<CommandRef>().expect("a command"),
            actor: None,
            caller: None,
            input,
            correlation: scenario.correlation.clone(),
        }) {
            Ok(result) => format!(
                "{command}: {} / {}",
                result
                    .outcome
                    .map(|outcome| outcome.outcome.as_str().to_owned())
                    .unwrap_or_else(|| "<undeclared>".to_owned()),
                result
                    .error
                    .map(|error| error.error.to_string())
                    .unwrap_or_else(|| "-".to_owned()),
            ),
            Err(error) => format!("{command}: target error {error:?}"),
        };
        answers.push(answer);
    }
    let mut rows = BTreeMap::new();
    for view in VIEWS {
        let mut held: Vec<BTreeMap<String, Node>> = target
            .query_view(SemanticViewRequest {
                view: ViewRef::new(view.parse().expect("a view name")),
                params: BTreeMap::new(),
                consistency: QueryConsistency::Current,
                correlation: scenario.correlation.clone(),
                deadline: Deadline::at(Timestamp::from_epoch_millis(0)),
            })
            .unwrap_or_else(|error| panic!("{view} reads: {error:?}"))
            .rows
            .into_iter()
            .map(|row| row.into_iter().collect())
            .collect();
        held.sort_by_key(|row| format!("{row:?}"));
        rows.insert(view.to_owned(), held);
    }
    target.end_scenario(&scenario).expect("the scenario closes");
    Observed { answers, rows }
}

fn agree(steps: &[(&str, Value)]) {
    let ir = load(SHELF);
    let ess = observe(&Interpreted::for_model(ir.clone()), steps);
    let spindle = observe(&HostTarget::new(ir, laptop()), steps);
    assert_eq!(spindle, ess, "spindle (left) answers as ESS's interpreter (right)");
}

fn create(tag: &str, label: &str) -> (&'static str, Value) {
    ("shelf.tags.CreateTag", json!({"tag_id": tag, "label": label}))
}

fn tags(listed: &[&str]) -> Value {
    Value::Array(
        listed
            .iter()
            .map(|tag| json!({"tag_id": tag}))
            .collect(),
    )
}

/// The rename's `each:` entry lists the identity the rename writes: ESS's interpreter re-keys
/// `t1` to `t2` and then sets the note on the row now under `t2`, so `t2` holds label `one` and
/// note `n`. The kernel builds the entry against the store before the re-key, finds no `t2`,
/// creates one, and commits two creations of `t2` in one group.
#[test]
fn an_each_entry_naming_the_new_identity_updates_the_re_keyed_row() {
    agree(&[
        create("t1", "one"),
        (
            "shelf.tags.RenameNoting",
            json!({"tag_id": "t1", "to": "t2", "note": "n", "tags": tags(&["t2"])}),
        ),
    ]);
}

/// The rename's deleting `each:` entry lists the identity the rename writes: ESS's interpreter
/// re-keys `t1` to `t2` and the entry then removes the held `t2`, so no tag is left. The kernel
/// finds no `t2` in the store before the re-key and skips the element.
#[test]
fn a_deleting_each_entry_naming_the_new_identity_removes_the_re_keyed_row() {
    agree(&[
        create("t1", "one"),
        (
            "shelf.tags.RenamePurging",
            json!({"tag_id": "t1", "to": "t2", "tags": tags(&["t2"])}),
        ),
    ]);
}

/// An `each:` entry naming the old identity is the subject, excepted on both sides; one naming a
/// third tag sets its note beside the rename.
#[test]
fn an_each_entry_beside_a_re_key_skips_the_old_identity_and_writes_a_third_tag() {
    agree(&[
        create("t1", "one"),
        create("t3", "three"),
        (
            "shelf.tags.RenameNoting",
            json!({"tag_id": "t1", "to": "t2", "note": "n", "tags": tags(&["t1", "t3"])}),
        ),
        (
            "shelf.tags.RenamePurging",
            json!({"tag_id": "t2", "to": "t4", "tags": tags(&["t2"])}),
        ),
    ]);
}

/// A `Decimal` identity: a move onto another spelling of the slot it holds is the collision, and a
/// move to `2.50` is found again under `2.5`.
#[test]
fn a_decimal_identity_re_keys_by_its_value() {
    agree(&[
        ("shelf.tags.AddBin", json!({"slot": 1, "label": "a"})),
        ("shelf.tags.MoveBin", json!({"slot": 1, "to": 1.0})),
        ("shelf.tags.MoveBin", json!({"slot": 1.0, "to": 2.50})),
        ("shelf.tags.RelabelBin", json!({"slot": 2.5, "label": "b"})),
        ("shelf.tags.RelabelBin", json!({"slot": 1, "label": "gone"})),
    ]);
}

/// Every scenario ESS synthesises for the unit's re-key fixture and for this one, that the host
/// executes and the interpreter can carry out, ends with the status the interpreter gives it: the
/// story's claim that a `conform` run on a model with a re-key now agrees.
#[test]
fn the_synthesised_re_key_scenarios_answer_as_the_interpreter() {
    for fixture in [REKEY, SHELF] {
        let specification = spindle_spec::load(&root().join(fixture))
            .unwrap_or_else(|error| panic!("{fixture} loads: {error}"));
        let synthesis =
            spindle_conformance::synthesize(&specification).expect("the suite synthesises");
        let ir = specification.ir;
        let suite = AdmittedSuite::from_suite(&synthesis.suite).expect("the suite is admitted");
        let statuses = |run: &spindle_conformance::Run| {
            run.report()
                .scenarios
                .iter()
                .map(|result| (result.scenario.to_string(), result.status))
                .collect::<BTreeMap<_, _>>()
        };
        let ess_run = spindle_conformance::execute(&suite, &Interpreted::for_model(ir.clone()));
        let spindle_run = spindle_conformance::execute(&suite, &HostTarget::new(ir, laptop()));
        let ess = statuses(&ess_run);
        let spindle = statuses(&spindle_run);
        let divergent = spindle
            .iter()
            .filter(|(_, status)| **status != Status::Unsupported)
            .filter(|(scenario, _)| ess.get(*scenario) != Some(&Status::Error))
            .filter(|(scenario, status)| ess.get(*scenario) != Some(status))
            .collect::<Vec<_>>();
        assert!(
            divergent.is_empty(),
            "{fixture}\ndivergent: {divergent:?}\nspindle: {spindle:?}"
        );
        let renamed = spindle
            .iter()
            .filter(|(scenario, status)| {
                **status == Status::Passed
                    && (scenario.contains("Rename") || scenario.contains("MoveBin"))
            })
            .count();
        assert!(
            renamed > 0,
            "{fixture}: the host passes some scenario of a re-keying command: {spindle:?}"
        );
    }
}
