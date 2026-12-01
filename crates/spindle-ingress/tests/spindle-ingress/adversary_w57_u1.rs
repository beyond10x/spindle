//! Adversary cases for `story:component-process-observe`, D4: the topology of a host that runs one
//! component of a split run. The unit's own case reads `notes`, whose one binding every component
//! keeps; these read rally and `adversary-served-cascade`, where a component keeps some bindings
//! and leaves out others, and state each component's binding nodes and external nodes as literal
//! sets. No process starts and no listener binds: each host is in memory and each request goes
//! through the transport-free router.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;
use spindle_capability::Environment;
use spindle_host::{Host, ManualClock};
use spindle_ingress::{Request, Surface, route};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every store in memory, the channel over `tcp` and every external cause answered by an
/// operator, as a component host of rally or of the cascade needs it.
fn split_in_memory() -> Environment {
    Environment::parse(concat!(
        "format = \"spindle-environment/1\"\n",
        "name = \"adversary-w57-u1\"\n",
        "os = \"linux\"\n",
        "arch = \"x86_64\"\n",
        "\n",
        "[provides]\n",
        "\"store.durable\" = [\"memory\"]\n",
        "\"store.ephemeral\" = [\"memory\"]\n",
        "clock = [\"system\"]\n",
        "timer = [\"tokio\"]\n",
        "channel = [\"tcp\"]\n",
        "projection = [\"in-process\"]\n",
        "\"identity.mint\" = [\"uuid-v4\"]\n",
        "\"ingress.network\" = [\"http-loopback\"]\n",
        "\"external.*\" = [\"operator-prompt\"]\n",
    ))
    .expect("the environment parses")
}

/// The topology `component` of the specification at `spec` answers, run alone, behind a surface
/// of `routed` (its own routes, or none for a component reached in process only).
fn topology_of(spec: &str, component: &str, routed: &[&str]) -> Value {
    let ir = spindle_spec::load(&root().join(spec))
        .unwrap_or_else(|error| panic!("{spec} compiles: {error}"))
        .ir;
    let routed = routed
        .iter()
        .map(|name| (*name).to_owned())
        .collect::<Vec<_>>();
    let surface = Surface::new(&ir, &routed, None)
        .expect("the surface is routed")
        .observing(16);
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    // Every external cause is answered `false` here, as `--answer-default` would answer it; the
    // topology reads no answer.
    let decider = |_: &spindle_kernel::External<'_>| -> Result<bool, String> { Ok(false) };
    let mut host = Host::component_deciding(
        ir,
        &split_in_memory(),
        Arc::new(ManualClock::new()),
        state.path(),
        component,
        Box::new(decider),
    )
    .unwrap_or_else(|error| panic!("{component} is admitted: {error}"));
    let routed = route(
        &surface,
        &mut host,
        Request {
            method: "GET".to_owned(),
            path: "/__spindle/topology".to_owned(),
            query: String::new(),
            content_type: None,
            body: Vec::new(),
        },
    );
    assert_eq!(
        routed.response.status, 200,
        "{component}: {}",
        routed.response.body
    );
    serde_json::from_str(&routed.response.body).expect("the topology is JSON")
}

/// The ids of the nodes of `kind`.
fn nodes(topology: &Value, kind: &str) -> BTreeSet<String> {
    topology["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .filter(|node| node["kind"] == kind)
        .map(|node| node["id"].as_str().expect("an id").to_owned())
        .collect()
}

/// The `(from, to)` of each edge of `kind`.
fn edges(topology: &Value, kind: &str) -> BTreeSet<(String, String)> {
    topology["edges"]
        .as_array()
        .expect("edges")
        .iter()
        .filter(|edge| edge["kind"] == kind)
        .map(|edge| {
            (
                edge["from"].as_str().expect("from").to_owned(),
                edge["to"].as_str().expect("to").to_owned(),
            )
        })
        .collect()
}

fn set<const N: usize>(items: [&str; N]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn pairs<const N: usize>(items: [(&str, &str); N]) -> BTreeSet<(String, String)> {
    items
        .iter()
        .map(|(from, to)| ((*from).to_owned(), (*to).to_owned()))
        .collect()
}

/// D4 A: "a binding is kept where the event it carries or the command it invokes is kept". In
/// rally the table keeps all five bindings (`tick` invokes its `Tick`, the two `*-watches` carry
/// its `BallMoved`, the two `*-moves` invoke its `MovePaddle`); each player keeps exactly the two
/// that touch its own domain, and none of the other player's. The `carries` and `invokes` edges are
/// exactly those whose both ends the process keeps.
#[test]
fn adversary_w57_u1_each_rally_process_keeps_exactly_its_bindings() {
    const RALLY: &str = "examples/rally/ess";
    let table = topology_of(RALLY, "rally-table", &["rally-table"]);
    assert_eq!(
        nodes(&table, "binding"),
        set([
            "binding:east-moves",
            "binding:east-watches",
            "binding:tick",
            "binding:west-moves",
            "binding:west-watches",
        ]),
        "the table keeps every binding that carries one of its events or invokes one of its \
         commands: {table}"
    );
    assert_eq!(
        edges(&table, "invokes"),
        pairs([
            ("binding:east-moves", "command:rally.table.MovePaddle"),
            ("binding:tick", "command:rally.table.Tick"),
            ("binding:west-moves", "command:rally.table.MovePaddle"),
        ]),
        "{table}"
    );
    assert_eq!(
        edges(&table, "carries"),
        pairs([
            ("event:rally.table.BallMoved", "binding:east-watches"),
            ("event:rally.table.BallMoved", "binding:west-watches"),
        ]),
        "{table}"
    );

    for (player, own, other) in [
        ("rally-player-west", "west", "east"),
        ("rally-player-east", "east", "west"),
    ] {
        let topology = topology_of(RALLY, player, &[]);
        let moves = format!("binding:{own}-moves");
        let watches = format!("binding:{own}-watches");
        let observe = format!("command:rally.{own}.ObserveBall");
        let requested = format!("event:rally.{own}.PaddleMoveRequested");
        let domain = format!("domain:rally.{own}");
        assert_eq!(
            nodes(&topology, "binding"),
            set([moves.as_str(), watches.as_str()]),
            "{player} keeps its own two bindings, and neither the table's `tick` nor \
             {other}'s: {topology}"
        );
        assert_eq!(
            edges(&topology, "invokes"),
            pairs([(watches.as_str(), observe.as_str())]),
            "{player}: {topology}"
        );
        assert_eq!(
            edges(&topology, "carries"),
            pairs([(requested.as_str(), moves.as_str())]),
            "{player}: {topology}"
        );
        assert_eq!(
            nodes(&topology, "domain"),
            set([domain.as_str()]),
            "{player}: {topology}"
        );
    }
}

/// D4 A on `adversary-served-cascade`: `desk` keeps `audit-taken` by the event it carries and
/// `audit` by the command it invokes; the external cause of `relay.audit.Audit` and its `asks`
/// edge are `audit`'s alone, and `desk` holds no node of `relay.audit`.
#[test]
fn adversary_w57_u1_the_cascade_external_cause_stays_with_its_component() {
    const CASCADE: &str = "crates/spindle-cli/tests/fixtures/adversary-served-cascade";
    let desk = topology_of(CASCADE, "desk", &["desk"]);
    let audit = topology_of(CASCADE, "audit", &[]);
    assert_eq!(
        nodes(&desk, "binding"),
        set(["binding:audit-taken"]),
        "{desk}"
    );
    assert_eq!(
        nodes(&audit, "binding"),
        set(["binding:audit-taken"]),
        "{audit}"
    );
    assert!(nodes(&desk, "external").is_empty(), "{desk}");
    assert!(edges(&desk, "asks").is_empty(), "{desk}");
    assert!(edges(&desk, "invokes").is_empty(), "{desk}");
    assert_eq!(
        edges(&desk, "carries"),
        pairs([("event:relay.desk.Taken", "binding:audit-taken")]),
        "{desk}"
    );
    assert!(
        nodes(&audit, "external")
            .iter()
            .all(|id| id.starts_with("external:relay.audit.Audit/"))
            && !nodes(&audit, "external").is_empty(),
        "{audit}"
    );
    assert_eq!(
        edges(&audit, "invokes"),
        pairs([("binding:audit-taken", "command:relay.audit.Audit")]),
        "{audit}"
    );
    assert!(edges(&audit, "carries").is_empty(), "{audit}");
    let routes = edges(&desk, "routes");
    assert!(
        routes.iter().all(|(_, to)| to.contains(":relay.desk.")),
        "desk routes only its own operations: {routes:?}"
    );
}
