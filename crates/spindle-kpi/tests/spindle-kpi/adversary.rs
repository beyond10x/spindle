//! The adversary's cases of `story:kpi-ratchet-check` (wave 48, unit U3): paths by which a baseline
//! gets worse than on the compared revision and `check` still exits 0, and a value `check` cannot
//! judge.

use serde_json::json;

use crate::support::{Run, Tree, entry, figure};

fn against(tree: &Tree, rev: &str) -> Run {
    tree.kpi(
        &["check", "--job", "gate", "--lane", "test", "--against", rev],
        &[],
    )
}

/// Exit 1 and at least one violation naming `id`.
fn fails_on(run: &Run, id: &str) {
    assert_eq!(run.code(), 1, "{}", run.text());
    assert!(
        run.violations().iter().any(|(_, v)| v == id),
        "no violation names {id}:\n{}",
        run.text()
    );
}

/// The story holds a lane "whose baseline file does not exist yet" as not held. A baseline file the
/// compared revision holds and the change deletes is not "not yet": deleting it drops every rule
/// of the lane, so it is a baseline worse than on the compared revision without a decision.
#[test]
fn a_baseline_file_deleted_since_the_compared_revision_is_not_a_lane_not_yet_held() {
    let tree = Tree::new("adv-deleted");
    tree.lane("test", &["t.a"]);
    tree.catalogue(
        "test",
        vec![figure(
            "t.a",
            "test",
            "lower",
            "exact",
            json!({ "absolute": 0 }),
        )],
    );
    tree.baseline("test", vec![entry("t.a", 10)]);
    let base = tree.commit("baseline");
    std::fs::remove_file(tree.path("kpi/baseline/test.json")).unwrap();
    // Far worse than the baseline the compared revision holds.
    tree.record("t.a", 1000);
    fails_on(&against(&tree, &base), "t.a");
}

/// `better` flipped in the catalogue beside a baseline that is worse in the direction the compared
/// revision holds: `check` reads the new direction for both the baseline and the measurement.
#[test]
fn a_flipped_direction_does_not_make_a_worse_baseline_better() {
    let tree = Tree::new("adv-direction");
    tree.lane("test", &["t.a"]);
    tree.catalogue(
        "test",
        vec![figure(
            "t.a",
            "test",
            "lower",
            "exact",
            json!({ "absolute": 0 }),
        )],
    );
    tree.baseline("test", vec![entry("t.a", 10)]);
    let base = tree.commit("baseline, lower is better");
    tree.catalogue(
        "test",
        vec![figure(
            "t.a",
            "test",
            "higher",
            "exact",
            json!({ "absolute": 0 }),
        )],
    );
    tree.baseline("test", vec![entry("t.a", 50)]);
    tree.record("t.a", 50);
    fails_on(&against(&tree, &base), "t.a");
}

/// A decision on the compared revision authorized the baseline it holds; the same `authorized_by`,
/// carried unchanged, does not authorize a value worse again by a hand edit.
#[test]
fn a_decision_of_the_compared_revision_does_not_authorize_a_further_worsening() {
    let tree = Tree::new("adv-decision");
    tree.lane("test", &["t.a"]);
    tree.catalogue(
        "test",
        vec![figure(
            "t.a",
            "test",
            "lower",
            "exact",
            json!({ "absolute": 0 }),
        )],
    );
    let mut decided = entry("t.a", 12);
    decided["authorized_by"] = json!("D-1");
    tree.baseline("test", vec![decided]);
    let base = tree.commit("baseline 12, authorized by D-1");
    let mut again = entry("t.a", 20);
    again["authorized_by"] = json!("D-1");
    tree.baseline("test", vec![again]);
    tree.record("t.a", 20);
    let run = against(&tree, &base);
    run.fails(&[("baseline-worse-without-decision", "t.a")]);
}

/// `record` accepts any i64; `check` judges it with exit 0 or 1, not with an overflow panic.
#[test]
fn a_value_at_the_edge_of_i64_is_judged_not_panicked_on() {
    let tree = Tree::new("adv-i64");
    tree.lane("test", &["t.a"]);
    tree.catalogue(
        "test",
        vec![figure(
            "t.a",
            "test",
            "lower",
            "exact",
            json!({ "absolute": 0 }),
        )],
    );
    tree.baseline("test", vec![entry("t.a", 10)]);
    tree.commit("baseline");
    tree.kpi(&["record", "t.a", &i64::MIN.to_string()], &[])
        .ok();
    tree.check("test").fails(&[("improved-not-taken", "t.a")]);
}
