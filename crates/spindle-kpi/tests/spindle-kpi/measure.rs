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
        r#"{ "rust-suites": { "b": { "testcases": { "t": { "ignored": false } } } } }"#,
    );
    tree.kpi(&args("no-match.json"), &[])
        .refused()
        .says("filter-match");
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
        "<testsuites><testsuite name='s'><testcase name='a' classname='b' time='2.9995'/></testsuite></testsuites>\n",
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
    assert_eq!(value(&tree, "t.slowest"), None);
}
