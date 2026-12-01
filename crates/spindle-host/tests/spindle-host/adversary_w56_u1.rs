//! Adversary round 1 of `story:cross-component-view-refused` (wave 56, U1): the read paths and
//! the views the unit's own cases do not drive.
//!
//! - The single-row read ([`Host::view`], [`Host::view_uncounted`]) on a host running `grants`
//!   alone: the unit's cases read lists only, so the check in `row_of` is guarded by no case.
//! - A view whose source another component owns, plain and paged, and a view whose filter
//!   compares a parameter with a field read through a reference. ESS 0.99.2 admits both; the
//!   unit's fixture declares neither. They are added to a copy of `split-view` made per case,
//!   and `split-view` itself is unchanged.
//!
//! Every case reads stores in memory and ends in well under a second.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value, json};
use spindle_capability::Environment;
use spindle_host::{Host, HostError, ManualClock};

const GRANTS: &str = "access.grants.Grants";
const LIVE_GRANTS: &str = "access.grants.LiveGrants";
const SHELF: &str = "access.grants.Shelf";
const SHELF_PAGE: &str = "access.grants.ShelfPage";
const NAMED: &str = "access.grants.Named";
const ADD: &str = "access.resources.AddResource";
const ISSUE: &str = "access.grants.IssueGrant";

/// Views appended to `split-view`'s `grants` domain: two whose source is the catalogue's
/// `Resource`, one of them paged, and one whose filter compares a parameter with the name of the
/// resource a grant names.
const EXTRA_VIEWS: &str = "  - name: access.grants.Shelf
    source: access.resources.Resource
    consistency: read_your_writes
    fields:
      - name: resource_id
        type: access.resources.ResourceId
      - name: name
        type: String
  - name: access.grants.ShelfPage
    source: access.resources.Resource
    consistency: read_your_writes
    params:
      - {name: page, type: Integer}
      - {name: size, type: Integer}
    order_by: [name desc]
    paging: {page: page, size: size, total: true}
    fields:
      - name: resource_id
        type: access.resources.ResourceId
      - name: name
        type: String
  - name: access.grants.Named
    source: access.grants.Grant
    consistency: read_your_writes
    params:
      - {name: wanted, type: String}
    filter: resource_id.name == param.wanted
    fields:
      - name: grant_id
        type: access.grants.GrantId
      - name: holder
        type: String
";

fn split_view() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../spindle-cli/tests/fixtures/split-view")
}

fn scratch() -> tempfile::TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory")
}

/// A copy of `split-view` in `dir` with [`EXTRA_VIEWS`] appended to the `grants` domain.
fn extended(dir: &Path) -> PathBuf {
    let from = split_view();
    let to = dir.join("split-view-extended");
    std::fs::create_dir_all(to.join("domains")).expect("the copy's directories");
    for file in [
        "system.yaml",
        "environment.toml",
        "domains/resources.yaml",
        "domains/grants.yaml",
    ] {
        std::fs::copy(from.join(file), to.join(file)).expect("the fixture file is copied");
    }
    let grants = to.join("domains/grants.yaml");
    let mut text = std::fs::read_to_string(&grants).expect("grants.yaml");
    text.push_str(EXTRA_VIEWS);
    std::fs::write(&grants, text).expect("grants.yaml is extended");
    to
}

fn ir(path: &Path) -> spindle_spec::EssIr {
    spindle_spec::load(path).expect("the fixture compiles").ir
}

fn environment(path: &Path) -> Environment {
    let text = std::fs::read_to_string(path.join("environment.toml")).expect("environment.toml");
    Environment::parse(&text).expect("the environment parses")
}

fn one_host(path: &Path, state: &Path) -> Host {
    Host::new(
        ir(path),
        &environment(path),
        Arc::new(ManualClock::new()),
        state,
    )
    .expect("the host admits the fixture")
}

fn split_host(path: &Path, state: &Path, component: &str) -> Host {
    Host::component(
        ir(path),
        &environment(path),
        Arc::new(ManualClock::new()),
        state,
        component,
    )
    .unwrap_or_else(|error| panic!("the host admits {component}: {error}"))
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        other => panic!("not an object: {other}"),
    }
}

fn submit(host: &mut Host, command: &str, input: &Value) {
    host.submit(command, object(input.clone()))
        .unwrap_or_else(|error| panic!("{command} {input}: {error}"));
}

/// The refusal of `view`, which reads the catalogue's resources, by a host not running the
/// catalogue (the story's `R`).
fn across(view: &str) -> String {
    format!(
        "unsupported: view {view} reads access.resources.Resource, owned by component catalogue, \
         which runs in another process"
    )
}

fn refusal<T: std::fmt::Debug>(label: &str, read: Result<T, HostError>) -> String {
    match read {
        Err(refused) => refused.to_string(),
        Ok(answered) => panic!("{label}: refused, not answered {answered:?}"),
    }
}

/// The single-row read on a host running `grants` alone is refused with the story's text, on an
/// empty store, for a grant naming no resource (whose read loads no row of the catalogue), and
/// for one naming a resource no store here holds, counted or not. A host running both components
/// answers the row with the resource's name.
#[test]
fn adversary_w56_u1_a_single_row_read_is_refused_by_name() {
    let state = scratch();
    let mut grants = split_host(&split_view(), state.path(), "grants");
    for view in [GRANTS, LIVE_GRANTS] {
        assert_eq!(
            refusal(view, grants.view(view, &json!("g1"))),
            across(view),
            "{view} on an empty store"
        );
    }
    submit(
        &mut grants,
        ISSUE,
        &json!({"grant_id": "g1", "holder": "ada", "resource_id": null}),
    );
    submit(
        &mut grants,
        ISSUE,
        &json!({"grant_id": "g2", "holder": "ada", "resource_id": "r1"}),
    );
    for identity in ["g1", "g2"] {
        for view in [GRANTS, LIVE_GRANTS] {
            assert_eq!(
                refusal(view, grants.view(view, &json!(identity))),
                across(view),
                "{view} {identity}, counted"
            );
            assert_eq!(
                refusal(view, grants.view_uncounted(view, &json!(identity))),
                across(view),
                "{view} {identity}, uncounted"
            );
        }
    }

    let state = scratch();
    let mut both = one_host(&split_view(), state.path());
    submit(
        &mut both,
        ADD,
        &json!({"resource_id": "r1", "name": "lamp"}),
    );
    submit(
        &mut both,
        ISSUE,
        &json!({"grant_id": "g2", "holder": "ada", "resource_id": "r1"}),
    );
    let row = both
        .view(GRANTS, &json!("g2"))
        .expect("a host running both reads the row")
        .expect("g2 is a row");
    assert_eq!(
        Value::Object(row),
        json!({"grant_id": "g2", "holder": "ada", "resource_name": "lamp"})
    );
}

/// A view of `grants`' domain whose source is the catalogue's `Resource` is refused by name on a
/// host running `grants` alone, on every read path, list, paged list, reader and single row, and
/// by `reads_reaching`; a host running both reads it.
#[test]
fn adversary_w56_u1_a_view_whose_source_another_component_owns_is_refused() {
    let dir = scratch();
    let path = extended(dir.path());
    let model = ir(&path);
    let alone = BTreeSet::from(["grants".to_owned()]);
    let both = BTreeSet::from(["grants".to_owned(), "catalogue".to_owned()]);
    for view in [SHELF, SHELF_PAGE] {
        assert_eq!(
            refusal(view, spindle_host::reads_reaching(&model, view, &alone)),
            across(view),
            "reads_reaching {view} with grants alone"
        );
        spindle_host::reads_reaching(&model, view, &both)
            .unwrap_or_else(|refused| panic!("{view} with both: {refused}"));
    }

    let state = scratch();
    let mut grants = split_host(&path, state.path(), "grants");
    let page = object(json!({"page": 1, "size": 10}));
    assert_eq!(refusal(SHELF, grants.list(SHELF)), across(SHELF), "list");
    assert_eq!(
        refusal(SHELF_PAGE, grants.listed_with(SHELF_PAGE, &page)),
        across(SHELF_PAGE),
        "paged list"
    );
    assert_eq!(
        refusal(SHELF, grants.reader().list(SHELF)),
        across(SHELF),
        "reader"
    );
    assert_eq!(
        refusal(SHELF_PAGE, grants.reader().listed_with(SHELF_PAGE, &page)),
        across(SHELF_PAGE),
        "paged reader"
    );
    assert_eq!(
        refusal(SHELF, grants.view(SHELF, &json!("r1"))),
        across(SHELF),
        "single row"
    );

    let state = scratch();
    let mut one = one_host(&path, state.path());
    submit(&mut one, ADD, &json!({"resource_id": "r1", "name": "lamp"}));
    let rows = one.list(SHELF).expect("a host running both reads Shelf");
    assert_eq!(
        rows.into_iter().map(Value::Object).collect::<Vec<_>>(),
        [json!({"resource_id": "r1", "name": "lamp"})]
    );
}

/// A view whose filter compares a parameter with the name of the resource each grant names is
/// refused by name on a host running `grants` alone, given a value for the parameter, before any
/// row is read; a host running both keeps the grant on the named resource.
#[test]
fn adversary_w56_u1_a_parameter_filter_through_a_reference_is_refused() {
    let dir = scratch();
    let path = extended(dir.path());
    let model = ir(&path);
    let alone = BTreeSet::from(["grants".to_owned()]);
    assert_eq!(
        refusal(NAMED, spindle_host::reads_reaching(&model, NAMED, &alone)),
        across(NAMED)
    );
    let wanted = object(json!({"wanted": "lamp"}));

    let state = scratch();
    let mut grants = split_host(&path, state.path(), "grants");
    assert_eq!(
        refusal(NAMED, grants.list_with(NAMED, &wanted)),
        across(NAMED),
        "empty store"
    );
    submit(
        &mut grants,
        ISSUE,
        &json!({"grant_id": "g1", "holder": "ada", "resource_id": null}),
    );
    assert_eq!(
        refusal(NAMED, grants.list_with(NAMED, &wanted)),
        across(NAMED),
        "a grant on no resource"
    );
    assert_eq!(
        refusal(NAMED, grants.reader().list_with(NAMED, &wanted)),
        across(NAMED),
        "reader"
    );

    let state = scratch();
    let mut one = one_host(&path, state.path());
    submit(&mut one, ADD, &json!({"resource_id": "r1", "name": "lamp"}));
    submit(
        &mut one,
        ISSUE,
        &json!({"grant_id": "g2", "holder": "ada", "resource_id": "r1"}),
    );
    submit(
        &mut one,
        ISSUE,
        &json!({"grant_id": "g3", "holder": "bo", "resource_id": null}),
    );
    let rows = one
        .list_with(NAMED, &wanted)
        .expect("a host running both reads Named");
    assert_eq!(
        rows.into_iter().map(Value::Object).collect::<Vec<_>>(),
        [json!({"grant_id": "g2", "holder": "ada"})]
    );
}
