//! The adversary's cases of `story:kpi-test-figures` (wave 51, unit U2): a test the nextest list
//! names that is neither counted as run nor as skipped, a JUnit report cut short that is read as
//! whole, and a first seed that widens the catalogue's band without a decision.

use serde_json::json;

use crate::support::{Tree, figure};

fn tree(name: &str) -> Tree {
    let tree = Tree::new(name);
    tree.lane("test", &["t.tests", "t.skipped", "t.slowest"]);
    tree.commit("lane");
    tree
}

fn value(tree: &Tree, id: &str) -> Option<i64> {
    let path = format!("target/kpi/measured/{id}.json");
    tree.path(&path)
        .exists()
        .then(|| tree.json(&path)["value"].as_i64())
        .flatten()
}

fn list_args(file: &str) -> [&str; 7] {
    [
        "measure",
        "nextest-list",
        file,
        "--tests",
        "t.tests",
        "--skipped",
        "t.skipped",
    ]
}

/// A test the list names and the run leaves out for another reason than `#[ignore]` (here the
/// profile's default-filter) is not run. `measure nextest-list` must either count it as skipped or
/// refuse the list; today it counts it nowhere, so `tests + skipped` is one short of the list and
/// nothing says so. A change that adds one test and default-filters another keeps both counts.
#[test]
fn adv_w51_u2_a_test_filtered_out_for_another_reason_than_ignored_is_not_dropped_silently() {
    let tree = tree("adv-w51-u2-list-filter");
    tree.write(
        "list.json",
        &json!({ "rust-suites": { "b::b": { "status": "listed", "testcases": {
            "a": { "ignored": false, "filter-match": { "status": "matches" } },
            "b": { "ignored": true, "filter-match": { "status": "mismatch", "reason": "ignored" } },
            "c": { "ignored": false, "filter-match": { "status": "mismatch", "reason": "default-filter" } }
        } } } })
        .to_string(),
    );
    let run = tree.kpi(&list_args("list.json"), &[]);
    if run.code() == 0 {
        let (tests, skipped) = (value(&tree, "t.tests"), value(&tree, "t.skipped"));
        assert_eq!(
            tests.unwrap_or(0) + skipped.unwrap_or(0),
            3,
            "the list names 3 tests; measured {tests:?} run and {skipped:?} skipped, one test counted nowhere:\n{}",
            run.text()
        );
    } else {
        run.refused().says("default-filter");
    }
}

/// A binary the list names but did not list (`status: skipped`, no test cases read) holds tests
/// that are neither run nor counted. `measure nextest-list` must refuse it rather than count the
/// rest.
#[test]
fn adv_w51_u2_a_binary_the_list_did_not_list_is_refused() {
    let tree = tree("adv-w51-u2-list-skipped-binary");
    tree.write(
        "list.json",
        &json!({ "rust-suites": {
            "a::a": { "status": "listed", "testcases": {
                "x": { "ignored": false, "filter-match": { "status": "matches" } } } },
            "b::b": { "status": "skipped", "testcases": {} }
        } })
        .to_string(),
    );
    tree.kpi(&list_args("list.json"), &[])
        .refused()
        .says("b::b");
    assert_eq!(value(&tree, "t.tests"), None);
}

/// A report cut after a whole `</testcase>`: the header says 3 tests, one case is read, no
/// `</testsuites>` closes it. `measure junit` takes the one case as the slowest and records it; a
/// report that is not whole must be refused, as a tag cut in half already is.
#[test]
fn adv_w51_u2_a_junit_report_cut_after_a_whole_case_is_refused() {
    let tree = tree("adv-w51-u2-junit-cut");
    tree.write(
        "cut.xml",
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <testsuites name=\"nextest-run\" tests=\"3\" failures=\"0\" errors=\"0\" time=\"30.000\">\n    \
         <testsuite name=\"s::s\" tests=\"3\" disabled=\"0\" errors=\"0\" failures=\"0\">\n        \
         <testcase name=\"fast\" classname=\"s::s\" time=\"0.100\">\n        </testcase>\n",
    );
    tree.kpi(
        &["measure", "junit", "cut.xml", "--slowest", "t.slowest"],
        &[],
    )
    .refused();
    assert_eq!(value(&tree, "t.slowest"), None);
}

/// `seed`'s own contract (`src/baseline.rs`, the doc of `seed`): "A worse median than the
/// baseline's, or a wider band than the catalogue's, only with `authorized_by`." On a lane whose
/// baseline has no entry for the figure yet, a band wider than the catalogue's is written without
/// one: this is how `test.workspace.step_ms` went from the catalogue's 25 % to 27 % with no
/// decision.
#[test]
fn adv_w51_u2_a_first_seed_wider_than_the_catalogue_band_needs_a_decision() {
    let tree = Tree::new("adv-w51-u2-first-seed");
    tree.lane("test", &["s.a"]);
    tree.catalogue(
        "test",
        vec![figure(
            "s.a",
            "test",
            "lower",
            "sampled",
            json!({ "percent": 25 }),
        )],
    );
    tree.commit("lane");
    let catalogue_before = tree.read("ess/kpi/test.json");
    // 73, 127 and 18 runs of 100: median 100, ceil(150 * 27 / 100) = 41 %, wider than the
    // catalogue's 25 % (story:kpi-sampled-band-holds-runner-spread: a seed reads at least 20 runs).
    let runs: String = [73, 127]
        .into_iter()
        .chain([100; 18])
        .enumerate()
        .map(|(n, v)| format!("r{} {v}\n", n + 1))
        .collect();
    tree.write("runs.txt", &runs);
    tree.kpi(&["seed", "--figure", "s.a", "--runs", "runs.txt"], &[])
        .refused()
        .says("AUTHORIZED_BY");
    assert_eq!(tree.read("ess/kpi/test.json"), catalogue_before);
    assert!(!tree.path("kpi/baseline/test.json").exists());
}
