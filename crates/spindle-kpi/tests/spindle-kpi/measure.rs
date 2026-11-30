//! `spindle-kpi measure nextest-list` and `measure junit` (story:kpi-test-figures): the counts of
//! a `cargo nextest list --message-format json` and the slowest test of a nextest JUnit report,
//! each recorded through `record`, on the committed samples under `tests/samples/`.

use crate::support::Tree;

const LIST: &str = include_str!("../samples/nextest-list.json");
const LIST_NO_TEST: &str = include_str!("../samples/nextest-list-no-test.json");
const JUNIT: &str = include_str!("../samples/junit.xml");
const JUNIT_NO_TEST: &str = include_str!("../samples/junit-no-test.xml");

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

#[test]
fn measure_nextest_list_records_the_run_and_skipped_counts() {
    let tree = tree("measure-list");
    tree.write("list.json", LIST);
    tree.kpi(
        &[
            "measure",
            "nextest-list",
            "list.json",
            "--tests",
            "t.tests",
            "--skipped",
            "t.skipped",
        ],
        &[],
    )
    .ok()
    .says("4 tests run, 2 skipped");
    assert_eq!(value(&tree, "t.tests"), Some(4));
    assert_eq!(value(&tree, "t.skipped"), Some(2));
}

#[test]
fn measure_nextest_list_refuses_a_list_with_no_test() {
    let tree = tree("measure-list-none");
    let args = |file: &'static str| {
        [
            "measure",
            "nextest-list",
            file,
            "--tests",
            "t.tests",
            "--skipped",
            "t.skipped",
        ]
    };
    tree.write("none.json", LIST_NO_TEST);
    tree.kpi(&args("none.json"), &[]).refused().says("no test");
    tree.write(
        "no-match.json",
        r#"{ "rust-suites": { "b": { "status": "listed", "testcases": { "t": { "ignored": false } } } } }"#,
    );
    tree.kpi(&args("no-match.json"), &[])
        .refused()
        .says("filter-match");
    // Every test the list names is counted as run or as skipped, or the list is refused.
    let case = |reason: &str| {
        format!(
            r#"{{ "rust-suites": {{ "b": {{ "status": "listed", "testcases": {{
                "a": {{ "ignored": false, "filter-match": {{ "status": "matches" }} }},
                "t": {{ "ignored": false, "filter-match": {{ "status": "mismatch"{reason} }} }} }} }} }} }}"#
        )
    };
    for (file, reason, says) in [
        ("partition.json", r#", "reason": "partition""#, "partition"),
        (
            "expression.json",
            r#", "reason": "expression""#,
            "expression",
        ),
        ("no-reason.json", "", "no reason"),
    ] {
        tree.write(file, &case(reason));
        tree.kpi(&args(file), &[]).refused().says(says);
    }
    tree.write(
        "no-status.json",
        r#"{ "rust-suites": { "b::b": { "testcases": { "t": { "ignored": false, "filter-match": { "status": "matches" } } } } } }"#,
    );
    tree.kpi(&args("no-status.json"), &[])
        .refused()
        .says("b::b has no status");
    tree.write(
        "no-testcases.json",
        r#"{ "rust-suites": { "b::b": { "status": "listed" } } }"#,
    );
    tree.kpi(&args("no-testcases.json"), &[])
        .refused()
        .says("testcases");
    tree.write("not-json.json", "not json\n");
    tree.kpi(&args("not-json.json"), &[]).refused();
    tree.kpi(&args("absent.json"), &[]).refused();
    assert_eq!(value(&tree, "t.tests"), None);
    assert_eq!(value(&tree, "t.skipped"), None);
}

#[test]
fn measure_junit_records_the_slowest_test_and_its_time() {
    let tree = tree("measure-junit");
    tree.write("junit.xml", JUNIT);
    tree.kpi(
        &["measure", "junit", "junit.xml", "--slowest", "t.slowest"],
        &[],
    )
    .ok()
    .says("test cases 4,")
    .says("the slowest 12.550 s: spindle-cli::spindle-cli adversary_w48_u1::a_call_slower_than_a_peers_settle_fails_only_that_request");
    assert_eq!(value(&tree, "t.slowest"), Some(12_550));

    // A self-closing case in single quotes; a time past milliseconds is rounded half up.
    tree.write(
        "round.xml",
        "<testsuites tests='1'><testsuite name='s'><testcase name='a' classname='b' time='2.9995'/></testsuite></testsuites>\n",
    );
    tree.kpi(
        &["measure", "junit", "round.xml", "--slowest", "t.slowest"],
        &[],
    )
    .ok()
    .says("test cases 1,");
    assert_eq!(value(&tree, "t.slowest"), Some(3_000));
}

#[test]
fn measure_junit_refuses_a_report_with_no_test() {
    let tree = tree("measure-junit-none");
    let args = |file: &'static str| ["measure", "junit", file, "--slowest", "t.slowest"];
    tree.write("none.xml", JUNIT_NO_TEST);
    tree.kpi(&args("none.xml"), &[]).refused().says("no test");
    tree.write(
        "no-time.xml",
        "<testsuites><testsuite name=\"s\"><testcase name=\"a\" classname=\"b\"></testcase></testsuite></testsuites>\n",
    );
    tree.kpi(&args("no-time.xml"), &[]).refused().says("time");
    tree.write(
        "bad-time.xml",
        "<testsuites><testsuite name=\"s\"><testcase name=\"a\" classname=\"b\" time=\"1e3\"></testcase></testsuite></testsuites>\n",
    );
    tree.kpi(&args("bad-time.xml"), &[]).refused().says("1e3");
    tree.kpi(&args("absent.xml"), &[]).refused();
    // A report that is not whole: no header, no tests count, a count the cases do not reach, or no
    // closing tag after the last case.
    let case =
        "<testsuite name=\"s\"><testcase name=\"a\" classname=\"b\" time=\"0.100\"/></testsuite>";
    for (file, text, says) in [
        (
            "no-header.xml",
            format!("{case}\n"),
            "no <testsuites> start tag",
        ),
        (
            "no-count.xml",
            format!("<testsuites>{case}</testsuites>\n"),
            "no tests count",
        ),
        (
            "short.xml",
            format!("<testsuites tests=\"2\">{case}</testsuites>\n"),
            "counts 2 tests and 1 test cases",
        ),
        (
            "open.xml",
            format!("<testsuites tests=\"1\">{case}\n"),
            "cut short",
        ),
        (
            "case-after-close.xml",
            format!("<testsuites tests=\"1\"></testsuites>{case}\n"),
            "cut short",
        ),
    ] {
        tree.write(file, &text);
        tree.kpi(&args(file), &[]).refused().says(says);
    }
    assert_eq!(value(&tree, "t.slowest"), None);
}
