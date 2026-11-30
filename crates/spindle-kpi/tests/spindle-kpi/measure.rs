//! `spindle-kpi measure nextest-list` and `measure junit` (story:kpi-test-figures): the counts of
//! a `cargo nextest list --message-format json` and the slowest test of a nextest JUnit report;
//! `measure lock` (story:kpi-build-figures): the packages of a `Cargo.lock` and the names it holds
//! more than once. Each recorded through `record`, on the committed samples under `tests/samples/`.

use crate::support::Tree;

const LIST: &str = include_str!("../samples/nextest-list.json");
const LIST_NO_TEST: &str = include_str!("../samples/nextest-list-no-test.json");
const JUNIT: &str = include_str!("../samples/junit.xml");
const JUNIT_NO_TEST: &str = include_str!("../samples/junit-no-test.xml");
const LOCK: &str = include_str!("../samples/lock.toml");
const LOCK_MALFORMED: &str = include_str!("../samples/lock-malformed.toml");

fn tree(name: &str) -> Tree {
    let tree = Tree::new(name);
    tree.lane("test", &["t.tests", "t.skipped", "t.slowest"]);
    tree.lane("build", &["b.packages", "b.duplicates"]);
    tree.commit("lane");
    tree
}

fn lock_args(file: &str) -> [&str; 7] {
    [
        "measure",
        "lock",
        file,
        "--packages",
        "b.packages",
        "--duplicates",
        "b.duplicates",
    ]
}

#[test]
fn measure_lock_records_the_packages_and_the_names_held_more_than_once() {
    let tree = tree("measure-lock");
    tree.write("Cargo.lock", LOCK);
    // Seven entries; beta has two versions and gamma three, and each counts once.
    tree.kpi(&lock_args("Cargo.lock"), &[]).ok().says(
        "7 packages, 2 names listed more than once (another version or another source): beta gamma",
    );
    assert_eq!(value(&tree, "b.packages"), Some(7));
    assert_eq!(value(&tree, "b.duplicates"), Some(2));

    // One version of each name: no duplicate, and the count is recorded as 0, not left out.
    tree.write(
        "single.lock",
        "version = 4\n\n[[package]]\nname = \"a\"\nversion = \"1.0.0\"\n\n[[package]]\nname = \"b\"\nversion = \"1.0.0\"\n",
    );
    tree.kpi(&lock_args("single.lock"), &[])
        .ok()
        .says("2 packages, 0 names listed more than once (another version or another source)");
    assert_eq!(value(&tree, "b.packages"), Some(2));
    assert_eq!(value(&tree, "b.duplicates"), Some(0));
}

#[test]
fn measure_lock_refuses_a_lock_it_cannot_count() {
    let tree = tree("measure-lock-refused");
    tree.write("malformed.lock", LOCK_MALFORMED);
    tree.kpi(&lock_args("malformed.lock"), &[])
        .refused()
        .says("malformed.lock is not TOML");
    for (file, text, says) in [
        ("empty.lock", "version = 4\n", "no [[package]]"),
        (
            "table.lock",
            "version = 4\n[package]\nname = \"a\"\nversion = \"1.0.0\"\n",
            "no [[package]]",
        ),
        (
            "no-name.lock",
            "version = 4\n[[package]]\nversion = \"1.0.0\"\n",
            "package 1 has no name",
        ),
        (
            "no-version.lock",
            "version = 4\n[[package]]\nname = \"a\"\n",
            "package 1 (a) has no version",
        ),
        (
            "twice.lock",
            "version = 4\n[[package]]\nname = \"a\"\nversion = \"1.0.0\"\n[[package]]\nname = \"a\"\nversion = \"1.0.0\"\n",
            "a 1.0.0 is listed twice",
        ),
    ] {
        tree.write(file, text);
        tree.kpi(&lock_args(file), &[]).refused().says(says);
    }
    tree.kpi(&lock_args("absent.lock"), &[]).refused();
    assert_eq!(value(&tree, "b.packages"), None);
    assert_eq!(value(&tree, "b.duplicates"), None);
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
