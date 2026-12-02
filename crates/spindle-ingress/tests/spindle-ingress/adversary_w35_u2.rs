//! Adversary cases of wave 35, unit U2 (`story:observe-label-vocabulary`): the metric families
//! fixture driven against the schemas the unit generated (`spindle.observe.MetricFamilies`,
//! `MetricLevel`, `MetricUnit`, `MetricLabel`, `MetricLabelKind`), the levels and units the
//! story and its decisions name, and the vocabulary's `kind` label against an exposition.
//!
//! The exposition case serves the fixture `tests/fixtures/adversary-w27-u7` (the till's `Post`,
//! reached over the network) with the console, sends one `Post` and one `GET /api/model`, and
//! reads `GET /__spindle/metrics`.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use spindle_capability::Environment;
use spindle_host::{Host, ManualClock, Retries};
use spindle_ingress::{Listener, Surface};

const ARRIVAL: Duration = Duration::from_secs(10);
const POST: &str = "ledger.till.Post";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_json(path: &Path) -> Value {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The generated schema document of `spindle.observe.<name>`.
fn schema(name: &str) -> Value {
    read_json(&root().join(format!(
        "ess/generated/jsonschema/schema/types/spindle.observe.{name}.schema.json"
    )))
}

/// The `enum` of the generated type `spindle.observe.<name>`, as strings.
fn variants(name: &str) -> Vec<String> {
    schema(name)["$defs"][format!("spindle.observe.{name}")]["enum"]
        .as_array()
        .unwrap_or_else(|| panic!("{name} is an enum"))
        .iter()
        .map(|value| value.as_str().expect("a string variant").to_owned())
        .collect()
}

fn families_fixture() -> Value {
    read_json(&root().join("ess/fixtures/observe/metrics/families.json"))
}

/// The errors of `document` against the generated `spindle.observe.MetricFamilies` schema.
fn violations(document: &Value) -> Vec<String> {
    let validator =
        jsonschema::draft202012::new(&schema("MetricFamilies")).expect("the schema compiles");
    validator
        .iter_errors(document)
        .map(|error| format!("{error} at {}", error.instance_path()))
        .collect()
}

/// Acceptance 4, in the default test step: the fixture validates against the regenerated
/// `MetricFamilies` schema.
#[test]
fn the_families_fixture_validates_against_the_generated_schema() {
    let fixture = families_fixture();
    assert_eq!(violations(&fixture), Vec::<String>::new());
    assert_eq!(
        fixture["families"].as_array().map(Vec::len),
        // story:store-and-kernel-durations adds the decision, store read and store append
        // families to the 18 the vocabulary story specified; story:admission-durations the
        // admission gauge; story:view-read-families the view reads, their durations and the
        // rows they returned; story:binding-external-timer-durations the binding delivery,
        // external answer and tick lag histograms; story:queue-families the outbox, its oldest
        // envelope's age, the unacknowledged envelopes and the pending ticks;
        // story:otlp-trace-export the trace exports.
        Some(33),
        "the 18 existing families, the 3 duration families, the admission gauge, the 3 view \
         families, the binding delivery, external answer and tick lag histograms, the 4 queue \
         gauges and the trace exports"
    );
}

/// Acceptance 4: "in which `level` and `unit` are required", and each takes only a specified
/// value. Kills the mutant that declares either field optional, and one that writes a level or
/// unit the model does not specify (D3 B's `seed`, a `count` unit, a `null` for D5 B).
#[test]
fn the_schema_refuses_a_family_without_a_specified_level_and_unit() {
    let fixture = families_fixture();
    let changed = |field: &str, value: Option<Value>| {
        let mut document = fixture.clone();
        let family = document["families"][0]
            .as_object_mut()
            .expect("a family is an object");
        match value {
            Some(value) => family.insert(field.to_owned(), value),
            None => family.remove(field),
        };
        document
    };
    for (field, value) in [
        ("level", None),
        ("unit", None),
        ("level", Some(json!("seed"))),
        ("level", Some(json!("observe"))),
        ("unit", Some(json!("count"))),
        ("unit", Some(Value::Null)),
        ("unit", Some(json!(""))),
    ] {
        assert!(
            !violations(&changed(field, value.clone())).is_empty(),
            "the schema accepts a family with {field} {value:?}"
        );
    }
}

/// "Decided when scoped" D3 and D5, and the coordinator's levels for the events appended and the
/// command failures, as literals: a mutant that changes one of them in the fixture and in
/// `FAMILIES` alike passes every test of the unit and fails here.
#[test]
fn the_decided_levels_and_units_are_the_fixtures() {
    let decided = [
        ("spindle_bound_refusals_total", "binding", "none"),
        ("spindle_seed_commands_total", "command", "none"),
        ("spindle_resets_total", "store", "none"),
        (
            "spindle_metrics_scrape_duration_seconds",
            "ingress",
            "seconds",
        ),
        ("spindle_metrics_series_mode", "ingress", "none"),
        ("spindle_events_appended_total", "store", "none"),
        ("spindle_command_failures_total", "command", "none"),
        ("spindle_commands_total", "command", "none"),
    ];
    let fixture = families_fixture();
    let families = fixture["families"].as_array().expect("a list of families");
    for (name, level, unit) in decided {
        let family = families
            .iter()
            .find(|family| family["name"] == name)
            .unwrap_or_else(|| panic!("{name} is in the fixture"));
        assert_eq!(
            (family["level"].as_str(), family["unit"].as_str()),
            (Some(level), Some(unit)),
            "{name}"
        );
    }
}

/// A property of the fixture: a family whose name carries a unit the model specifies (as a `_`
/// separated word) has that unit, and a family with such a unit names it, so a reader can tell
/// the unit from the name as Prometheus' naming convention asks.
#[test]
fn a_unit_the_name_carries_is_the_families_unit() {
    let named = ["seconds", "bytes", "rows", "ticks", "requests"];
    let units = variants("MetricUnit");
    for unit in named {
        assert!(units.iter().any(|specified| specified == unit), "{unit}");
    }
    let fixture = families_fixture();
    for family in fixture["families"].as_array().expect("a list of families") {
        let name = family["name"].as_str().expect("a name");
        let unit = family["unit"].as_str().expect("a unit");
        let words = name.split('_').collect::<Vec<_>>();
        for candidate in named {
            assert_eq!(
                words.contains(&candidate),
                unit == candidate,
                "{name} has unit {unit}"
            );
        }
    }
}

fn in_memory() -> Environment {
    Environment::parse(concat!(
        "format = \"spindle-environment/1\"\n",
        "name = \"observe\"\n",
        "os = \"linux\"\n",
        "arch = \"x86_64\"\n",
        "\n",
        "[provides]\n",
        "\"store.durable\" = [\"memory\"]\n",
        "\"store.ephemeral\" = [\"memory\"]\n",
        "clock = [\"system\"]\n",
        "timer = [\"tokio\"]\n",
        "channel = [\"in-process\"]\n",
        "projection = [\"in-process\"]\n",
        "\"identity.mint\" = [\"uuid-v4\"]\n",
        "\"ingress.network\" = [\"http-loopback\"]\n",
    ))
    .expect("the in-memory environment parses")
}

/// One `Connection: close` request: the status and the body as text.
fn exchange(
    address: SocketAddr,
    method: &str,
    target: &str,
    body: Option<&Value>,
) -> (u16, String) {
    let body = body.map(Value::to_string).unwrap_or_default();
    let mut stream = TcpStream::connect(address).expect("the listener accepts");
    stream
        .set_read_timeout(Some(ARRIVAL))
        .expect("a read timeout");
    write!(
        stream,
        "{method} {target} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .expect("the request is written");
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .expect("the response is read");
    let (head, answered) = response
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("a response without a body: {response}"));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("a response without a status: {head}"));
    (status, answered.to_owned())
}

/// The values of the label `label` on the sample lines of `family` in `exposition`.
fn label_values(exposition: &str, family: &str, label: &str) -> Vec<String> {
    let needle = format!("{label}=\"");
    exposition
        .lines()
        .filter_map(|line| line.strip_prefix(family))
        .filter(|rest| rest.starts_with('{'))
        .filter_map(|rest| {
            let at = rest.find(&needle)? + needle.len();
            let value = &rest[at..];
            Some(value[..value.find('"')?].to_owned())
        })
        .collect()
}

/// The vocabulary names `kind` as a label whose values are `MetricLabelKind`'s, and the scope
/// read the `kind` label of `spindle_http_requests_total` as holding `command` or `view`, "both
/// values of the vocabulary's kind". The exposition writes `kind="console"` for a console route,
/// a value the vocabulary's `kind` does not have: one label name, two sets of values in one
/// exposition.
#[test]
fn every_kind_label_the_exposition_writes_is_a_metric_label_kind() {
    let kinds = variants("MetricLabelKind");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/adversary-w27-u7");
    let ir = spindle_spec::load(&fixture)
        .expect("the fixture compiles")
        .ir;
    let surface = Surface::new(&ir, &["till".to_owned()], None)
        .expect("the till surface is served")
        .with_console(spindle_ingress::HTTP_LOOPBACK)
        .expect("the console is served")
        .observing(16);
    let post = surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == POST)
        .expect("the surface serves Post");
    let (method, path) = (post.method.to_string().to_uppercase(), post.path.clone());
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let mut host = Host::with_retries(
        ir,
        &in_memory(),
        Arc::new(ManualClock::new()),
        state.path(),
        Retries::Retried,
    )
    .unwrap_or_else(|error| panic!("the host admits the fixture: {error}"));
    let listener = Listener::bind_reading(0, surface, host.reader()).expect("the listener binds");
    let address = listener.local_addr();

    let body = json!({ "entry_id": "entry-1", "amount": 10 });
    let asked = thread::spawn(move || exchange(address, &method, &path, Some(&body)));
    listener
        .next(ARRIVAL)
        .expect("the post arrives as an exchange")
        .serve(&mut host);
    let (status, answer) = asked.join().expect("the request thread ends");
    assert!((200..300).contains(&status), "{status} {answer}");

    // A read the listener's reader answers on its own thread (`Listener::bind_reading`).
    let (status, answer) = exchange(address, "GET", "/api/model", None);
    assert_eq!(status, 200, "{answer}");

    let (status, metrics) = exchange(address, "GET", "/__spindle/metrics", None);
    assert_eq!(status, 200, "{metrics}");
    let written = label_values(&metrics, "spindle_http_requests_total", "kind");
    assert!(
        written.iter().any(|kind| kind == "command"),
        "the post is counted: {written:?}\n{metrics}"
    );
    let outside = written
        .iter()
        .filter(|kind| !kind.is_empty() && !kinds.contains(kind))
        .collect::<Vec<_>>();
    assert!(
        outside.is_empty(),
        "spindle_http_requests_total writes kind values {outside:?} that MetricLabelKind {kinds:?} \
         does not have"
    );
}

/// The `description` of the generated type `spindle.observe.<name>`.
fn description(name: &str) -> String {
    schema(name)["$defs"][format!("spindle.observe.{name}")]["description"]
        .as_str()
        .unwrap_or_else(|| panic!("{name} has a description"))
        .to_owned()
}

/// The names between backticks in `text`.
fn quoted(text: &str) -> Vec<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// Round 2. The labels whose values come from the specification, as
/// `spindle_ingress::observe::metrics::SPECIFIED_LABELS` lists them (crate-private, so written
/// here as a literal): an aggregated scrape writes each of them empty.
const SPECIFIED_LABELS: [&str; 7] = [
    "route",
    "operation",
    "command",
    "outcome",
    "event",
    "binding",
    "entity",
];

/// Round 2, the rule as 22766874 rewrote it: "No label value is ... anything else the model
/// does not declare", then the exception "The 18 families ... keep their own labels, some of
/// them with values Spindle defines, not the model: `method`, `class`, `status_class` and
/// `failure`." The 18 families carry seven more labels whose values Spindle defines and the
/// model does not: `carried`, `retried`, `timed`, `source`, `refusal`, `counted` and `mode`
/// (their values are listed in `KEPT_LABELS`, `metrics.rs`). Read literally, the model's rule
/// is broken by every one of them and its exception does not name them.
#[test]
fn the_rules_exception_names_every_label_whose_values_spindle_defines() {
    let text = description("MetricLabel");
    let (_, listed) = text
        .split_once("not the model:")
        .unwrap_or_else(|| panic!("the rule names its exception: {text}"));
    let mut named = quoted(listed);
    named.sort();
    let vocabulary = variants("MetricLabel");
    let fixture = families_fixture();
    // story:control-process-metrics D1: the families the control process of `deploy` writes
    // carry its appended label, which the exception names too.
    let deployment = spindle_ingress::deployment_families();
    let mut spindle_defined = fixture["families"]
        .as_array()
        .expect("a list of families")
        .iter()
        .chain(
            deployment["families"]
                .as_array()
                .expect("a list of families"),
        )
        .flat_map(|family| family["labels"].as_array().expect("labels").clone())
        .map(|label| label.as_str().expect("a label name").to_owned())
        .filter(|label| !SPECIFIED_LABELS.contains(&label.as_str()))
        .filter(|label| !vocabulary.contains(label))
        .collect::<Vec<_>>();
    spindle_defined.sort();
    spindle_defined.dedup();
    assert_eq!(
        named, spindle_defined,
        "the labels the rule's exception names, against the labels of the 18 families whose \
         values neither the specification nor the vocabulary gives"
    );
}

/// Round 2. `kind` is "what `name` names, one of the fixed values of MetricLabelKind", and
/// 22766874 added `console`, which "names nothing of the model". The `name` clause of the
/// vocabulary still lists only the six model constructs, so a family carrying `kind="console"`
/// has no specified `name`, and any value it writes there is something "the model does not
/// declare", which the rule forbids. Each kind is named by the `name` clause.
#[test]
fn every_metric_label_kind_says_what_name_holds_for_it() {
    let text = description("MetricLabel");
    let clause = text
        .split("`name`: ")
        .nth(1)
        .and_then(|rest| rest.split(". ").next())
        .unwrap_or_else(|| panic!("the vocabulary says what `name` holds: {text}"));
    let missing = variants("MetricLabelKind")
        .into_iter()
        .filter(|kind| !clause.contains(kind.as_str()))
        .collect::<Vec<_>>();
    assert!(
        missing.is_empty(),
        "the `name` clause \"{clause}\" says nothing of what `name` holds for kind {missing:?}"
    );
}

/// Round 2, kept: `MetricLabelKind`'s summary says the `kind` label of
/// `spindle_http_requests_total` writes its values, and that label writes a request record's
/// `kind`, a `spindle.observe.OperationKind`. The two enums are declared apart; a variant added
/// to `OperationKind` and not to `MetricLabelKind` brings back round 1's F1.
#[test]
fn every_operation_kind_is_a_metric_label_kind() {
    let kinds = variants("MetricLabelKind");
    let operations = variants("OperationKind");
    assert_eq!(operations, ["command", "view", "console"]);
    for operation in &operations {
        assert!(
            kinds.contains(operation),
            "OperationKind {operation} is not a MetricLabelKind {kinds:?}"
        );
    }
}

/// The label pairs of one sample line's label set `rest` (`{name="value",...}`), in order.
fn label_pairs(rest: &str) -> Vec<(String, String)> {
    let Some(inside) = rest
        .strip_prefix('{')
        .and_then(|rest| rest.split_once('}'))
        .map(|(inside, _)| inside)
    else {
        return Vec::new();
    };
    let mut pairs = Vec::new();
    let mut left = inside;
    while let Some((name, after)) = left.split_once("=\"") {
        let Some(end) = after.find('"') else { break };
        pairs.push((
            name.trim_start_matches(',').to_owned(),
            after[..end].to_owned(),
        ));
        left = &after[end + 1..];
    }
    pairs
}

/// Round 3, the rule as 12e5a206 rewrote it: "No label value is an entity identity, an actor, a
/// path value or anything else the model does not declare", with the exception "The 18 families
/// ... keep their own labels, some of them with values Spindle defines, not the model:" and 11
/// labels. A request to the console is counted by both HTTP families with `route` and
/// `operation` values Spindle defines (`listener.rs`, `noted`: the console's path and
/// `"GET /api/model"`), a path value the model does not declare, and neither label is in the
/// exception. Driven from the exposition: every non-empty label value the two HTTP families
/// write is declared by the model (a route template or operation the surface serves), a
/// `MetricLabelKind` for `kind`, or written under a label the exception names.
#[test]
fn every_http_label_value_the_model_does_not_declare_is_under_a_label_the_exception_names() {
    let text = description("MetricLabel");
    let (_, listed) = text
        .split_once("not the model:")
        .unwrap_or_else(|| panic!("the rule names its exception: {text}"));
    let named = quoted(listed);
    let kinds = variants("MetricLabelKind");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/adversary-w27-u7");
    let ir = spindle_spec::load(&fixture)
        .expect("the fixture compiles")
        .ir;
    let surface = Surface::new(&ir, &["till".to_owned()], None)
        .expect("the till surface is served")
        .with_console(spindle_ingress::HTTP_LOOPBACK)
        .expect("the console is served")
        .observing(16);
    let declared = surface
        .routes()
        .iter()
        .flat_map(|route| [route.path.clone(), route.operation.name().to_string()])
        .collect::<Vec<_>>();
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let host = Host::with_retries(
        ir,
        &in_memory(),
        Arc::new(ManualClock::new()),
        state.path(),
        Retries::Retried,
    )
    .unwrap_or_else(|error| panic!("the host admits the fixture: {error}"));
    let listener = Listener::bind_reading(0, surface, host.reader()).expect("the listener binds");
    let address = listener.local_addr();

    let (status, answer) = exchange(address, "GET", "/api/model", None);
    assert_eq!(status, 200, "{answer}");
    let (status, metrics) = exchange(address, "GET", "/__spindle/metrics", None);
    assert_eq!(status, 200, "{metrics}");

    // Round 5 (D-U2-R4 A, a change the coordinator ordered): the labels the description's console
    // sentence names, read from the model text, hold values Spindle defines on the series of a
    // console request. The sentence is the one that names `console` and says "Spindle defines".
    let console_named = text
        .split(". ")
        .filter(|sentence| sentence.contains("`console`") && sentence.contains("Spindle defines"))
        .flat_map(quoted)
        .collect::<Vec<_>>();

    let series = [
        "spindle_http_requests_total",
        "spindle_http_request_duration_seconds",
    ]
    .into_iter()
    .flat_map(|family| {
        metrics.lines().filter_map(move |line| {
            let rest = line.strip_prefix(family)?;
            let at = rest.find('{')?;
            Some(label_pairs(&rest[at..]))
        })
    })
    .collect::<Vec<_>>();
    let is_console = |pairs: &[(String, String)]| {
        pairs
            .iter()
            .any(|(label, value)| label == "kind" && value == "console")
    };
    // A family without a `kind` label writes a console request's series under the route a
    // `kind="console"` series of the request counter wrote. The duration histogram had none
    // before `story:request-histogram-operation-labels` and now writes `kind` itself.
    let console_routes = series
        .iter()
        .filter(|pairs| is_console(pairs))
        .flat_map(|pairs| pairs.iter().filter(|(label, _)| label == "route"))
        .map(|(_, value)| value.clone())
        .collect::<Vec<_>>();

    let mut console_series = 0;
    let mut outside = Vec::new();
    for pairs in series {
        let console = is_console(&pairs)
            || (pairs.iter().all(|(label, _)| label != "kind")
                && pairs
                    .iter()
                    .any(|(label, value)| label == "route" && console_routes.contains(value)));
        if is_console(&pairs) {
            console_series += 1;
        }
        for (label, value) in pairs {
            let allowed = value.is_empty()
                || label == "le"
                || named.contains(&label)
                || declared.contains(&value)
                || (label == "kind" && kinds.contains(&value))
                || (console && console_named.contains(&label));
            if !allowed && !outside.contains(&(label.clone(), value.clone())) {
                outside.push((label, value));
            }
        }
    }
    assert!(
        console_series > 0,
        "the console request is counted:\n{metrics}"
    );
    assert!(
        outside.is_empty(),
        "the HTTP families write label values {outside:?} that the model does not declare, \
         under labels the rule's exception {named:?} does not name, nor, for a console \
         request's series, its console sentence {console_named:?}"
    );
}
