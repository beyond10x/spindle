//! Adversarial cases of `story:console-pages-specified` (wave 46, unit 2).
//!
//! `console_pages` checks the committed console fixtures against a derivation that wrote them, so
//! a mistake made in the derivation and recorded again stays green unless a structural case says
//! what the story requires. These cases state what D4, D7 and `ConsolePages`' own summary require
//! of the fixtures beyond that, and what the `ConsolePages` schema must refuse.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

const RALLY: &str = "examples/rally/ess";
const REVIEW: &str = "crates/spindle-cli/tests/fixtures/served-review";
const FAMILIES: &str = "ess/fixtures/observe/metrics/families.json";
const RALLY_PAGES: &str = "ess/fixtures/observe/console/rally-pages.json";
const REVIEW_PAGES: &str = "ess/fixtures/observe/console/served-review-pages.json";
const TYPES: &str = "ess/generated/jsonschema/schema/types";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_json(path: &str) -> Value {
    let text = std::fs::read_to_string(root().join(path))
        .unwrap_or_else(|error| panic!("{path} is read: {error}"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path} is JSON: {error}"))
}

fn text(value: &Value) -> String {
    value
        .as_str()
        .unwrap_or_else(|| panic!("a string: {value}"))
        .to_owned()
}

fn texts(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("a list: {value}"))
        .iter()
        .map(text)
        .collect()
}

fn ir(spec: &str) -> ess_compiler::EssIr {
    spindle_spec::load(&root().join(spec))
        .unwrap_or_else(|error| panic!("{spec} compiles: {error}"))
        .ir
}

fn fixtures() -> [(&'static str, &'static str, Value); 2] {
    [
        (RALLY_PAGES, RALLY, read_json(RALLY_PAGES)),
        (REVIEW_PAGES, REVIEW, read_json(REVIEW_PAGES)),
    ]
}

fn pages(fixture: &Value) -> &Vec<Value> {
    fixture["pages"].as_array().expect("pages")
}

fn measures(page: &Value) -> &Vec<Value> {
    page["measures"].as_array().expect("measures")
}

/// The `(label, value)` pairs a measure selects by.
fn selection(measure: &Value) -> BTreeSet<(String, String)> {
    measure["select"]
        .as_array()
        .expect("select")
        .iter()
        .map(|selection| (text(&selection["label"]), text(&selection["value"])))
        .collect()
}

fn pairs(items: &[(&str, &str)]) -> BTreeSet<(String, String)> {
    items
        .iter()
        .map(|(label, value)| ((*label).to_owned(), (*value).to_owned()))
        .collect()
}

/// The labels of every family of `families.json`, by name, with its kind, level and unit.
fn families() -> Vec<(String, String, String, String, Vec<String>)> {
    read_json(FAMILIES)["families"]
        .as_array()
        .expect("families")
        .iter()
        .map(|family| {
            (
                text(&family["name"]),
                text(&family["kind"]),
                text(&family["level"]),
                text(&family["unit"]),
                texts(&family["labels"]),
            )
        })
        .collect()
}

/// What D7 requires of one model's pages: no id twice.
fn duplicate_ids(fixture: &Value) -> Vec<String> {
    let mut seen = BTreeMap::<String, usize>::new();
    for page in pages(fixture) {
        *seen.entry(text(&page["id"])).or_default() += 1;
    }
    seen.into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(id, _)| id)
        .collect()
}

/// What D4 requires of every node page: it selects its node's series by the label values its id
/// names. Returns each page whose selection is not the one its id gives.
fn misselected(fixture: &Value, ir: &ess_compiler::EssIr) -> Vec<String> {
    let command_domain = ir
        .commands()
        .iter()
        .map(|(name, command)| (name.to_string(), command.domain.name().to_string()))
        .collect::<BTreeMap<_, _>>();
    let view_domain = ir
        .views()
        .iter()
        .map(|(name, view)| (name.to_string(), view.domain.name().to_string()))
        .collect::<BTreeMap<_, _>>();
    let mut wrong = Vec::new();
    for page in pages(fixture) {
        let id = text(&page["id"]);
        let kind = text(&page["kind"]);
        let (_, name) = id.split_once(':').expect("an id is <kind>:<name>");
        let expected = match kind.as_str() {
            "command" => {
                let domain = command_domain.get(name).cloned().unwrap_or_default();
                Some(pairs(&[
                    ("domain", &domain),
                    ("kind", "command"),
                    ("name", name),
                ]))
            }
            "view" => {
                let domain = view_domain.get(name).cloned().unwrap_or_default();
                Some(pairs(&[
                    ("domain", &domain),
                    ("kind", "view"),
                    ("name", name),
                ]))
            }
            "external" => {
                let (command, _) = name.split_once('/').expect("<command>/<outcome>");
                let domain = command_domain.get(command).cloned().unwrap_or_default();
                Some(pairs(&[
                    ("domain", &domain),
                    ("kind", "external"),
                    ("name", name),
                ]))
            }
            "store" | "component" => Some(pairs(&[("component", name)])),
            "domain" => Some(pairs(&[("domain", name)])),
            "system" | "request" => Some(BTreeSet::new()),
            _ => None,
        };
        let Some(expected) = expected else { continue };
        for measure in measures(page) {
            if selection(measure) != expected {
                wrong.push(format!("{id}: {} != {expected:?}", measure["select"]));
            }
        }
    }
    wrong
}

/// What D4 requires of a panel: every family a node page's latency rule picks is one the page can
/// select its node's series from, so it carries every label the page selects by. Returns each
/// `(page, family)` that does not.
fn unselectable_picks(fixture: &Value) -> Vec<String> {
    let families = families();
    let mut wrong = Vec::new();
    for page in pages(fixture) {
        for measure in measures(page) {
            let rule = &measure["latency"];
            let labels = texts(&rule["labels"]);
            let selected = selection(measure);
            for (name, kind, level, unit, carried) in &families {
                let picked = kind == "histogram"
                    && rule["level"] == level.as_str()
                    && rule["unit"] == unit.as_str()
                    && labels.iter().all(|label| carried.contains(label));
                if picked && !selected.iter().all(|(label, _)| carried.contains(label)) {
                    wrong.push(format!("{}: {name}", page["id"]));
                }
            }
        }
    }
    wrong
}

/// `ConsolePages.pages` is "page kind by page kind in `ConsolePageKind`'s order". Returns the kinds
/// in the order the pages first show them.
fn kind_order(fixture: &Value) -> Vec<String> {
    let mut order = Vec::<String>::new();
    for page in pages(fixture) {
        let kind = text(&page["kind"]);
        if order.last() != Some(&kind) {
            order.push(kind);
        }
    }
    order
}

fn page_kinds() -> Vec<String> {
    let schema = read_json(&format!(
        "{TYPES}/spindle.observe.ConsolePageKind.schema.json"
    ));
    texts(&schema["$defs"]["spindle.observe.ConsolePageKind"]["enum"])
}

#[test]
fn no_model_holds_a_page_id_twice() {
    for (path, _, fixture) in fixtures() {
        assert_eq!(duplicate_ids(&fixture), Vec::<String>::new(), "{path}");
    }
    let mut doubled = read_json(RALLY_PAGES);
    let command = pages(&doubled)
        .iter()
        .find(|page| page["kind"] == "command")
        .cloned()
        .expect("a command page");
    doubled["pages"]
        .as_array_mut()
        .expect("pages")
        .push(command);
    assert_eq!(
        duplicate_ids(&doubled).len(),
        1,
        "the check sees a doubled page"
    );
}

#[test]
fn every_node_page_selects_the_values_its_id_names() {
    for (path, spec, fixture) in fixtures() {
        let ir = ir(spec);
        assert_eq!(misselected(&fixture, &ir), Vec::<String>::new(), "{path}");
    }
    let ir = ir(RALLY);
    let mut short = read_json(RALLY_PAGES);
    for page in short["pages"].as_array_mut().expect("pages") {
        if page["kind"] == "command" {
            page["measures"][0]["select"][2]["value"] = json!("OpenMatch");
        }
    }
    assert!(
        !misselected(&short, &ir).is_empty(),
        "the check sees a command page selecting a name its id does not give"
    );
}

#[test]
fn every_family_a_node_page_picks_carries_what_it_selects_by() {
    for (path, _, fixture) in fixtures() {
        assert_eq!(unselectable_picks(&fixture), Vec::<String>::new(), "{path}");
    }
    let mut unfiltered = read_json(RALLY_PAGES);
    for page in unfiltered["pages"].as_array_mut().expect("pages") {
        if page["kind"] == "command" {
            page["measures"][0]["latency"]["labels"] = json!([]);
        }
    }
    assert!(
        !unselectable_picks(&unfiltered).is_empty(),
        "a command rule without labels picks spindle_command_duration_seconds, labelled only by command"
    );
}

#[test]
fn the_pages_come_page_kind_by_page_kind_in_order() {
    let order = page_kinds();
    for (path, _, fixture) in fixtures() {
        let shown = kind_order(&fixture);
        let expected = order
            .iter()
            .filter(|kind| shown.contains(kind))
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(shown, expected, "{path}");
    }
}

/// D4: "A label is usable only when `spindle.observe` enumerates its values". The schema of
/// `ConsolePages` is what a console written in another language reads; typed as `List<String>`,
/// the error values accepted a value no enum has (round 1). The values are now typed by their
/// label's enum: `ConsoleErrorRule.status_classes` and `ConsoleErrorRule.results`.
#[test]
fn the_schema_refuses_an_error_value_its_label_does_not_enumerate() {
    let schema = read_json(&format!("{TYPES}/spindle.observe.ConsolePages.schema.json"));
    let validator = jsonschema::draft202012::new(&schema).expect("the schema compiles");
    let committed = read_json(RALLY_PAGES);
    assert!(
        validator.is_valid(&committed),
        "the committed fixture is valid"
    );
    let mut accepted = Vec::new();
    for (kind, field, values) in [
        ("view", "results", json!(["bogus"])),
        ("view", "results", json!(["5xx"])),
        ("request", "status_classes", json!(["refused"])),
    ] {
        let mut fixture = committed.clone();
        for page in fixture["pages"].as_array_mut().expect("pages") {
            if page["kind"] == kind {
                page["measures"][0]["errors"][field] = values.clone();
            }
        }
        if validator.is_valid(&fixture) {
            accepted.push(format!("a {kind} page counting {values}"));
        }
    }
    assert!(
        accepted.is_empty(),
        "the ConsolePages schema accepts error values outside the label's enum: {accepted:?}"
    );
}

/// D4: the request page counts `status_class` `[4xx, 5xx]` and a view page `result` `[refused]`;
/// `console_pages` checks that some request and some view page carry one, not that each does.
fn without_errors(fixture: &Value) -> Vec<String> {
    pages(fixture)
        .iter()
        .filter(|page| page["kind"] == "view" || page["kind"] == "request")
        .filter(|page| {
            measures(page)
                .iter()
                .all(|measure| measure.get("errors").is_none())
        })
        .map(|page| text(&page["id"]))
        .collect()
}

#[test]
fn every_view_and_request_page_counts_its_errors() {
    for (path, _, fixture) in fixtures() {
        assert_eq!(without_errors(&fixture), Vec::<String>::new(), "{path}");
    }
    let mut bare = read_json(RALLY_PAGES);
    let view = bare["pages"]
        .as_array_mut()
        .expect("pages")
        .iter_mut()
        .find(|page| page["kind"] == "view")
        .expect("a view page");
    view["measures"][0]
        .as_object_mut()
        .expect("a measure")
        .remove("errors");
    assert_eq!(
        without_errors(&bare).len(),
        1,
        "the check sees a view page without errors"
    );
}
