//! The observability console's pages, `spindle.observe.ConsolePages`
//! (`story:console-pages-specified`): its sources and, for one model, each page with the measures
//! it shows, chosen from `GET /__spindle/metrics/families` by level, kind, unit and labels, never
//! by a family name.
//!
//! The pages are derived here from the IR, loaded as `run` loads it, and from
//! `ess/fixtures/observe/metrics/families.json`, with no server. The derivation is the reference
//! the console's own is checked against; it ships in no crate. Two fixtures hold what it derives:
//! `ess/fixtures/observe/console/rally-pages.json` for the rally example, and
//! `served-review-pages.json` for `tests/fixtures/served-review`, the only fixture that asks
//! external causes. A run with `SPINDLE_RECORD=1` writes both again:
//! `SPINDLE_RECORD=1 cargo test -p spindle-cli --test spindle-cli -- --exact
//! console_pages::the_console_fixtures_are_derived_from_the_ir`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ess_compiler::ir::{ResolvedCondition, ResolvedOutcome};
use serde_json::{Value, json};

const RALLY: &str = "examples/rally/ess";
const REVIEW: &str = "crates/spindle-cli/tests/fixtures/served-review";
const FAMILIES: &str = "ess/fixtures/observe/metrics/families.json";
const RALLY_PAGES: &str = "ess/fixtures/observe/console/rally-pages.json";
const REVIEW_PAGES: &str = "ess/fixtures/observe/console/served-review-pages.json";
const TYPES: &str = "ess/generated/jsonschema/schema/types";
const LAPTOP: &str = "examples/environments/laptop.toml";

/// The one Prometheus both fixtures read from.
const PROMETHEUS: &str = "http://127.0.0.1:9090";
/// The one model URL both fixtures read their model from.
const MODEL: &str = "http://127.0.0.1:4000/";

/// Set, the derived pages are written to their fixtures instead of compared with them.
const RECORD: &str = "SPINDLE_RECORD";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_json(path: &str) -> Value {
    let text = std::fs::read_to_string(root().join(path))
        .unwrap_or_else(|error| panic!("{path} is read: {error}"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path} is JSON: {error}"))
}

/// The variants of the enum `name` of `spindle.observe`, from its generated JSON Schema.
fn variants(name: &str) -> Vec<String> {
    let schema = read_json(&format!("{TYPES}/spindle.observe.{name}.schema.json"));
    schema["$defs"][format!("spindle.observe.{name}")]["enum"]
        .as_array()
        .unwrap_or_else(|| panic!("{name} is an enum: {schema}"))
        .iter()
        .map(text)
        .collect()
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

/// One family of `families.json`.
#[derive(Debug, Clone)]
struct Family {
    name: String,
    kind: String,
    labels: Vec<String>,
    level: String,
    unit: String,
}

impl Family {
    fn carries(&self, labels: &[String]) -> bool {
        labels.iter().all(|label| self.labels.contains(label))
    }
}

fn families() -> Vec<Family> {
    let answer = read_json(FAMILIES);
    answer["families"]
        .as_array()
        .expect("families")
        .iter()
        .map(|family| Family {
            name: text(&family["name"]),
            kind: text(&family["kind"]),
            labels: texts(&family["labels"]),
            level: text(&family["level"]),
            unit: text(&family["unit"]),
        })
        .collect()
}

/// What a `ConsoleLatencyRule` picks: every `histogram` family at its level, in its unit, whose
/// labels include the rule's.
fn latency_picks<'a>(rule: &Value, families: &'a [Family]) -> Vec<&'a Family> {
    let labels = texts(&rule["labels"]);
    families
        .iter()
        .filter(|family| {
            family.kind == "histogram"
                && family.level == rule["level"]
                && family.unit == rule["unit"]
                && family.carries(&labels)
        })
        .collect()
}

/// What a `ConsoleErrorRule` picks: every `counter` family at its level whose labels include the
/// rule's and its `label`.
fn error_picks<'a>(rule: &Value, families: &'a [Family]) -> Vec<&'a Family> {
    let mut labels = texts(&rule["labels"]);
    labels.push(text(&rule["label"]));
    families
        .iter()
        .filter(|family| {
            family.kind == "counter" && family.level == rule["level"] && family.carries(&labels)
        })
        .collect()
}

/// The level D3 gives a node page's kind.
fn node_level(kind: &str) -> Option<&'static str> {
    match kind {
        "command" => Some("command"),
        "view" => Some("view"),
        "external" => Some("external"),
        "store" => Some("store"),
        "request" => Some("ingress"),
        "event" => Some("binding"),
        _ => None,
    }
}

/// Whether `outcome` is decided by an external cause, as the topology reads it.
fn external(outcome: &ResolvedOutcome) -> bool {
    matches!(
        outcome.condition,
        ResolvedCondition::External { .. }
            | ResolvedCondition::ExternalWhen { .. }
            | ResolvedCondition::ExternalSubject { .. }
    )
}

fn ir(spec: &str) -> ess_compiler::EssIr {
    spindle_spec::load(&root().join(spec))
        .unwrap_or_else(|error| panic!("{spec} compiles: {error}"))
        .ir
}

/// The levels of the sections of a system, domain or component page: every level, in
/// `MetricLevel`'s order, that has a `histogram` family in seconds carrying `filter`.
fn section_levels(families: &[Family], filter: &[String]) -> Vec<String> {
    variants("MetricLevel")
        .into_iter()
        .filter(|level| {
            families.iter().any(|family| {
                family.kind == "histogram"
                    && &family.level == level
                    && family.unit == "seconds"
                    && family.carries(filter)
            })
        })
        .collect()
}

fn latency_rule(level: &str, labels: &[&str]) -> Value {
    json!({ "level": level, "unit": "seconds", "labels": labels })
}

fn measure(select: &[(&str, &str)], latency: Value, errors: Option<Value>) -> Value {
    let select = select
        .iter()
        .map(|(label, value)| json!({ "label": label, "value": value }))
        .collect::<Vec<_>>();
    let mut measure = json!({ "select": select, "latency": latency });
    if let Some(errors) = errors {
        measure["errors"] = errors;
    }
    measure
}

fn page(id: String, kind: &str, measures: Vec<Value>) -> Value {
    json!({ "id": id, "kind": kind, "model": MODEL, "measures": measures })
}

/// A page with one section per level, filtered by `filter` (`domain` or `component`) taking
/// `value`, or by nothing.
fn sectioned(id: String, kind: &str, families: &[Family], filter: Option<(&str, &str)>) -> Value {
    let labels = filter
        .iter()
        .map(|(label, _)| (*label).to_owned())
        .collect::<Vec<_>>();
    let select = filter.into_iter().collect::<Vec<_>>();
    let label_names = filter.iter().map(|(label, _)| *label).collect::<Vec<_>>();
    let measures = section_levels(families, &labels)
        .iter()
        .map(|level| measure(&select, latency_rule(level, &label_names), None))
        .collect();
    page(id, kind, measures)
}

/// The pages of the specification at `spec`, for the one model at [`MODEL`].
fn derive(spec: &str) -> Value {
    let ir = ir(spec);
    let families = families();
    let system = ir.system().to_string();
    let mut pages = vec![sectioned(
        format!("system:{system}"),
        "system",
        &families,
        None,
    )];
    for domain in ir.domains().keys() {
        let domain = domain.to_string();
        pages.push(sectioned(
            format!("domain:{domain}"),
            "domain",
            &families,
            Some(("domain", &domain)),
        ));
    }
    for component in ir.components().values() {
        let component = component.name.as_str();
        pages.push(sectioned(
            format!("component:{component}"),
            "component",
            &families,
            Some(("component", component)),
        ));
    }
    let named = ["domain", "kind", "name"];
    for (name, command) in ir.commands() {
        let (domain, name) = (command.domain.name().to_string(), name.to_string());
        let select = [("domain", &*domain), ("kind", "command"), ("name", &*name)];
        let latency = latency_rule("command", &named);
        pages.push(page(
            format!("command:{name}"),
            "command",
            vec![measure(&select, latency, None)],
        ));
    }
    for (name, view) in ir.views() {
        let (domain, name) = (view.domain.name().to_string(), name.to_string());
        let select = [("domain", &*domain), ("kind", "view"), ("name", &*name)];
        let errors = json!({
            "level": "view",
            "labels": named,
            "label": "result",
            "results": ["refused"],
        });
        pages.push(page(
            format!("view:{name}"),
            "view",
            vec![measure(&select, latency_rule("view", &named), Some(errors))],
        ));
    }
    for name in ir.events().keys() {
        let name = name.to_string();
        let measures = ir
            .bindings()
            .iter()
            .filter(|(_, binding)| {
                binding.cause.event().map(ToString::to_string) == Some(name.clone())
            })
            .map(|(binding, _)| {
                let binding = binding.to_string();
                measure(
                    &[("kind", "binding"), ("name", &binding)],
                    latency_rule("binding", &["kind", "name"]),
                    None,
                )
            })
            .collect();
        pages.push(page(format!("event:{name}"), "event", measures));
    }
    for (name, command) in ir.commands() {
        let domain = command.domain.name().to_string();
        for outcome in command.outcomes.iter().filter(|outcome| external(outcome)) {
            let cause = format!("{name}/{}", outcome.name);
            let select = [
                ("domain", &*domain),
                ("kind", "external"),
                ("name", &*cause),
            ];
            pages.push(page(
                format!("external:{cause}"),
                "external",
                vec![measure(&select, latency_rule("external", &named), None)],
            ));
        }
    }
    let stores = families.iter().any(|family| {
        family.level == "store" && family.labels.iter().any(|label| label == "component")
    });
    if stores {
        for component in ir.components().values() {
            let component = component.name.as_str();
            pages.push(page(
                format!("store:{component}"),
                "store",
                vec![measure(
                    &[("component", component)],
                    latency_rule("store", &["component"]),
                    None,
                )],
            ));
        }
    }
    let errors = json!({
        "level": "ingress",
        "labels": [],
        "label": "status_class",
        "status_classes": ["4xx", "5xx"],
    });
    pages.push(page(
        format!("request:{system}"),
        "request",
        vec![measure(&[], latency_rule("ingress", &[]), Some(errors))],
    ));
    json!({
        "sources": { "prometheus": PROMETHEUS, "models": [MODEL] },
        "pages": pages,
    })
}

/// Both committed fixtures, each with the specification it is derived from.
fn fixtures() -> [(&'static str, &'static str, Value); 2] {
    [
        (RALLY_PAGES, RALLY, read_json(RALLY_PAGES)),
        (REVIEW_PAGES, REVIEW, read_json(REVIEW_PAGES)),
    ]
}

fn pages(fixture: &Value) -> &Vec<Value> {
    fixture["pages"].as_array().expect("pages")
}

/// The ids of the pages of `kind`.
fn ids(fixture: &Value, kind: &str) -> BTreeSet<String> {
    pages(fixture)
        .iter()
        .filter(|page| page["kind"] == kind)
        .map(|page| text(&page["id"]))
        .collect()
}

fn measures(page: &Value) -> &Vec<Value> {
    page["measures"].as_array().expect("measures")
}

fn set<I: IntoIterator<Item = String>>(items: I) -> BTreeSet<String> {
    items.into_iter().collect()
}

#[test]
fn rally_pages_hold_one_page_per_topology_node() {
    let pages = read_json(RALLY_PAGES);
    let ir = ir(RALLY);
    let expected = [
        (
            "domain",
            set(ir.domains().keys().map(|name| format!("domain:{name}"))),
        ),
        (
            "command",
            set(ir.commands().keys().map(|name| format!("command:{name}"))),
        ),
        (
            "view",
            set(ir.views().keys().map(|name| format!("view:{name}"))),
        ),
        (
            "event",
            set(ir.events().keys().map(|name| format!("event:{name}"))),
        ),
        ("external", BTreeSet::new()),
    ];
    let counts = expected
        .iter()
        .map(|(_, ids)| ids.len())
        .collect::<Vec<_>>();
    assert_eq!(counts, [3, 5, 3, 8, 0], "{expected:#?}");
    for (kind, expected) in expected {
        assert_eq!(ids(&pages, kind), expected, "{kind}");
    }
}

/// The topology `spec`'s run answers at `GET /__spindle/topology`, built by the ingress's own
/// builder through the transport-free router, with no socket: an observing surface over every
/// component and a host on the laptop environment, each external cause answered by its
/// command's default branch, as `run --answer-default` answers it.
fn topology(spec: &str) -> Value {
    let ir = ir(spec);
    let components = ir
        .components()
        .values()
        .map(|component| component.name.as_str().to_owned())
        .collect::<Vec<_>>();
    let surface = spindle_ingress::Surface::new(&ir, &components, None)
        .unwrap_or_else(|error| panic!("{spec}: the surface is routed: {error}"))
        .observing(16);
    let environment = spindle_capability::Environment::parse(
        &std::fs::read_to_string(root().join(LAPTOP)).expect("the laptop environment is read"),
    )
    .expect("the laptop environment parses");
    let decider = spindle_host::Answers::parse(&ir, "")
        .expect("no answers parse")
        .taking_defaults(&ir)
        .served();
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let mut host = spindle_host::Host::deciding(
        ir,
        &environment,
        std::sync::Arc::new(spindle_host::ManualClock::new()),
        state.path(),
        decider,
    )
    .unwrap_or_else(|error| panic!("{spec}: the host admits it: {error}"));
    let routed = spindle_ingress::route(
        &surface,
        &mut host,
        spindle_ingress::Request {
            method: "GET".to_owned(),
            path: "/__spindle/topology".to_owned(),
            query: String::new(),
            content_type: None,
            body: Vec::new(),
        },
    );
    assert_eq!(
        routed.response.status, 200,
        "{spec}: {}",
        routed.response.body
    );
    serde_json::from_str(&routed.response.body).expect("the topology is JSON")
}

/// The `(kind, id)` of every item of `items` whose kind is a node kind of the topology, sorted,
/// duplicates kept.
fn node_ids(items: &[Value]) -> Vec<(String, String)> {
    let mut ids = items
        .iter()
        .map(|item| (text(&item["kind"]), text(&item["id"])))
        .filter(|(kind, _)| ["domain", "command", "view", "event", "external"].contains(&&**kind))
        .collect::<Vec<_>>();
    ids.sort();
    ids
}

/// D1: a node page per node of the model's topology. The derivation reads the IR as the topology
/// does, with a copy of its `external` test; this compares the pages with the nodes the topology's
/// own builder answers, so the two cannot drift apart.
#[test]
fn the_node_pages_are_the_topology_nodes() {
    for (path, spec, fixture) in fixtures() {
        let topology = topology(spec);
        let nodes = node_ids(topology["nodes"].as_array().expect("nodes"));
        assert!(
            nodes.iter().any(|(kind, _)| kind == "command"),
            "{spec}: the topology holds command nodes: {topology}"
        );
        assert_eq!(node_ids(pages(&fixture)), nodes, "{path}");
    }
}

#[test]
fn rally_pages_hold_one_component_page_per_component() {
    let pages = read_json(RALLY_PAGES);
    assert_eq!(
        ids(&pages, "component"),
        set([
            "component:rally-table".to_owned(),
            "component:rally-player-west".to_owned(),
            "component:rally-player-east".to_owned(),
        ])
    );
}

#[test]
fn rally_pages_hold_one_store_page_per_store_component() {
    let pages = read_json(RALLY_PAGES);
    let ir = ir(RALLY);
    let components = set(ir
        .components()
        .values()
        .map(|component| format!("store:{}", component.name.as_str())));
    assert_eq!(components.len(), 3, "{components:?}");
    assert_eq!(ids(&pages, "store"), components);
}

#[test]
fn rally_pages_hold_one_system_and_one_request_page() {
    let pages = read_json(RALLY_PAGES);
    assert_eq!(ids(&pages, "system"), set(["system:rally".to_owned()]));
    assert_eq!(ids(&pages, "request"), set(["request:rally".to_owned()]));
}

#[test]
fn served_review_pages_hold_its_external_causes() {
    let pages = read_json(REVIEW_PAGES);
    let ir = ir(REVIEW);
    let causes = set(ir.commands().iter().flat_map(|(name, command)| {
        command
            .outcomes
            .iter()
            .filter(|outcome| external(outcome))
            .map(move |outcome| format!("external:{name}/{}", outcome.name))
    }));
    assert_eq!(
        causes,
        set([
            "external:probe.review.Decide/vetoed".to_owned(),
            "external:probe.review.Submit/escalated".to_owned(),
            "external:probe.review.Submit/flagged".to_owned(),
        ]),
        "the causes the served-review topology asks"
    );
    assert_eq!(ids(&pages, "external"), causes);
}

#[test]
fn every_latency_rule_picks_histograms_of_its_level() {
    let families = families();
    let mut store_rules = 0;
    for (path, _, fixture) in fixtures() {
        for page in pages(&fixture) {
            for measure in measures(page) {
                let rule = &measure["latency"];
                assert_eq!(rule["unit"], "seconds", "{path}: {page}");
                let picked = latency_picks(rule, &families);
                assert!(!picked.is_empty(), "{path}: {rule} picks no family");
                for family in &picked {
                    assert_eq!(family.kind, "histogram", "{path}: {rule}: {family:?}");
                    assert_eq!(family.unit, "seconds", "{path}: {rule}: {family:?}");
                    assert_eq!(family.level, rule["level"], "{path}: {rule}: {family:?}");
                }
                if page["kind"] == "store" {
                    store_rules += 1;
                    let names = picked
                        .iter()
                        .map(|family| family.name.as_str())
                        .collect::<Vec<_>>();
                    assert_eq!(
                        names,
                        [
                            "spindle_store_read_duration_seconds",
                            "spindle_store_append_duration_seconds"
                        ],
                        "{path}: {rule}"
                    );
                }
            }
        }
    }
    assert!(store_rules > 0, "a store page's rule is checked");
}

#[test]
fn every_error_rule_picks_one_counter() {
    let families = families();
    let mut carried = BTreeSet::new();
    for (path, _, fixture) in fixtures() {
        for page in pages(&fixture) {
            for measure in measures(page) {
                let Some(rule) = measure.get("errors") else {
                    continue;
                };
                let kind = text(&page["kind"]);
                let picked = error_picks(rule, &families);
                assert_eq!(picked.len(), 1, "{path}: {rule} picks {picked:?}");
                let label = text(&rule["label"]);
                assert!(picked[0].labels.contains(&label), "{path}: {rule}");
                assert_eq!(picked[0].kind, "counter", "{path}: {rule}");
                assert_eq!(picked[0].level, rule["level"], "{path}: {rule}");
                let (field, other, enumerated) = match label.as_str() {
                    "status_class" => ("status_classes", "results", variants("StatusClass")),
                    "result" => ("results", "status_classes", variants("ViewReadResult")),
                    other => panic!("{path}: {other} has no enumerated values"),
                };
                assert!(
                    rule.get(other).is_none(),
                    "{path}: a {label} rule holds no {other}: {rule}"
                );
                let values = texts(&rule[field]);
                for value in &values {
                    assert!(enumerated.contains(value), "{path}: {value} of {label}");
                }
                let expected: &[&str] = match kind.as_str() {
                    "request" => &["4xx", "5xx"],
                    "view" => &["refused"],
                    other => panic!("{path}: a {other} page carries an error rule: {page}"),
                };
                assert_eq!(values, expected, "{path}: {page}");
                carried.insert(kind);
            }
        }
    }
    assert_eq!(carried, set(["request".to_owned(), "view".to_owned()]));
}

#[test]
fn each_node_page_reads_its_level() {
    let families = families();
    for (path, _, fixture) in fixtures() {
        for page in pages(&fixture) {
            let kind = text(&page["kind"]);
            let levels = measures(page)
                .iter()
                .flat_map(|measure| {
                    let mut levels = vec![text(&measure["latency"]["level"])];
                    if let Some(errors) = measure.get("errors") {
                        levels.push(text(&errors["level"]));
                    }
                    levels
                })
                .collect::<Vec<_>>();
            if let Some(level) = node_level(&kind) {
                assert!(
                    levels.iter().all(|read| read == level),
                    "{path}: a {kind} page reads {level}: {page}"
                );
                continue;
            }
            let filter = match kind.as_str() {
                "system" => vec![],
                "domain" => vec!["domain".to_owned()],
                "component" => vec!["component".to_owned()],
                other => panic!("{path}: an unknown page kind {other}"),
            };
            assert_eq!(
                levels,
                section_levels(&families, &filter),
                "{path}: one section per level: {page}"
            );
            for measure in measures(page) {
                let selected = measure["select"]
                    .as_array()
                    .expect("select")
                    .iter()
                    .map(|selection| text(&selection["label"]))
                    .collect::<Vec<_>>();
                assert_eq!(selected, filter, "{path}: {page}");
                assert_eq!(
                    texts(&measure["latency"]["labels"]),
                    filter,
                    "{path}: {page}"
                );
            }
        }
    }
}

#[test]
fn every_node_page_selects_a_family() {
    let families = families();
    for (path, spec, fixture) in fixtures() {
        let ir = ir(spec);
        for page in pages(&fixture) {
            let kind = text(&page["kind"]);
            match kind.as_str() {
                "command" | "view" | "external" | "store" | "request" => {
                    let selecting = measures(page).iter().any(|measure| {
                        let selected = measure["select"]
                            .as_array()
                            .expect("select")
                            .iter()
                            .map(|selection| text(&selection["label"]))
                            .collect::<Vec<_>>();
                        latency_picks(&measure["latency"], &families)
                            .iter()
                            .any(|family| family.carries(&selected))
                    });
                    assert!(selecting, "{path}: {page}");
                }
                "event" => {
                    let id = text(&page["id"]);
                    let event = id.strip_prefix("event:").expect("an event id");
                    let carrying = set(ir
                        .bindings()
                        .iter()
                        .filter(|(_, binding)| {
                            binding.cause.event().map(ToString::to_string).as_deref() == Some(event)
                        })
                        .map(|(binding, _)| binding.to_string()));
                    let read = set(measures(page).iter().map(|measure| {
                        let select = &measure["select"];
                        assert_eq!(
                            select,
                            &json!([
                                {"label": "kind", "value": "binding"},
                                {"label": "name", "value": select[1]["value"]},
                            ]),
                            "{path}: {page}"
                        );
                        assert!(
                            !latency_picks(&measure["latency"], &families).is_empty(),
                            "{path}: {page}"
                        );
                        text(&select[1]["value"])
                    }));
                    assert_eq!(read, carrying, "{path}: {page}");
                }
                _ => {}
            }
        }
    }
}

#[test]
fn the_sources_name_every_page_model() {
    for (path, _, fixture) in fixtures() {
        let sources = &fixture["sources"];
        assert_eq!(sources["prometheus"], PROMETHEUS, "{path}");
        let models = texts(&sources["models"]);
        assert_eq!(models, [MODEL], "{path}");
        for page in pages(&fixture) {
            assert!(models.contains(&text(&page["model"])), "{path}: {page}");
        }
    }
}

/// Every string `value` holds, keys included.
fn strings(value: &Value, into: &mut Vec<String>) {
    match value {
        Value::String(text) => into.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| strings(item, into)),
        Value::Object(map) => {
            for (key, item) in map {
                into.push(key.clone());
                strings(item, into);
            }
        }
        _ => {}
    }
}

#[test]
fn no_console_page_names_a_family() {
    let names = families()
        .into_iter()
        .map(|family| family.name)
        .collect::<BTreeSet<_>>();
    for (path, _, fixture) in fixtures() {
        let mut held = Vec::new();
        strings(&fixture, &mut held);
        let named = held
            .iter()
            .filter(|text| names.contains(*text))
            .collect::<Vec<_>>();
        assert!(named.is_empty(), "{path} names {named:?}");
    }
}

#[test]
fn the_console_fixtures_are_derived_from_the_ir() {
    for (path, spec) in [(RALLY_PAGES, RALLY), (REVIEW_PAGES, REVIEW)] {
        let derived = serde_json::to_string_pretty(&derive(spec)).expect("the pages write");
        let derived = format!("{derived}\n");
        let file = root().join(path);
        if std::env::var_os(RECORD).is_some() {
            std::fs::create_dir_all(file.parent().expect("a directory")).expect("the directory");
            std::fs::write(&file, &derived).expect("the fixture is written");
            continue;
        }
        let committed = std::fs::read_to_string(&file)
            .unwrap_or_else(|error| panic!("{path} is read: {error}"));
        assert!(
            committed == derived,
            "{path} is not what the IR derives; run with {RECORD}=1 to write it. Derived:\n{derived}"
        );
    }
}

#[test]
fn the_console_fixtures_read_as_their_specified_type() {
    let schema = read_json(&format!("{TYPES}/spindle.observe.ConsolePages.schema.json"));
    let validator = jsonschema::draft202012::new(&schema).expect("the schema compiles");
    assert!(
        !validator.is_valid(&json!({"pages": []})),
        "the schema refuses pages without sources, so it checks something"
    );
    for (path, _, fixture) in fixtures() {
        let typed: spindle_observe_api::ConsolePages = serde_json::from_value(fixture.clone())
            .unwrap_or_else(|error| panic!("{path} reads as ConsolePages: {error}"));
        assert_eq!(typed.pages.len(), pages(&fixture).len(), "{path}");
        let _: [spindle_observe_api::ViewReadResult; 2] = [
            spindle_observe_api::ViewReadResult::Answered,
            spindle_observe_api::ViewReadResult::Refused,
        ];
        let errors = validator
            .iter_errors(&fixture)
            .map(|error| format!("{error} at {}", error.instance_path()))
            .collect::<Vec<_>>();
        assert!(errors.is_empty(), "{path}: {errors:?}");
    }
}
