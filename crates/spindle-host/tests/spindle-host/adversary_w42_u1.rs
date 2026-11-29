//! Adversary cases of wave 42 unit U1 (`story:view-read-families`): the rows a paged read
//! returns are the rows of its page, not its total, on the host's thread and beside it.
//!
//! `tests/fixtures/adversary-w26-u2` declares one component, `bench`, keeping cards, and the
//! view `org.bench.Paged`, `paging: {page: page, size: size, total: true}`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value, json};
use spindle_capability::Environment;
use spindle_host::{Host, ManualClock, Stores};
use spindle_kernel::MemoryStore;

const BENCH: &str = "bench";
const PAGED: &str = "org.bench.Paged";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/adversary-w26-u2")
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        other => panic!("not an object: {other}"),
    }
}

fn supplied() -> Environment {
    Environment::parse(concat!(
        "format = \"spindle-environment/1\"\n",
        "name = \"adversary-w42-u1\"\n",
        "os = \"linux\"\n",
        "arch = \"x86_64\"\n",
        "\n",
        "[provides]\n",
        "\"store.durable\" = [\"supplied\"]\n",
        "\"store.ephemeral\" = [\"supplied\"]\n",
        "clock = [\"system\"]\n",
        "channel = [\"in-process\"]\n",
        "projection = [\"in-process\"]\n",
    ))
    .expect("the supplied environment parses")
}

/// A host on a memory store holding five cards.
fn host() -> Host {
    let ir = spindle_spec::load(&fixture())
        .expect("the adversary-w26-u2 fixture compiles")
        .ir;
    let mut host = Host::supplied(
        ir,
        &supplied(),
        Arc::new(ManualClock::new()),
        None,
        Stores::from([(
            BENCH.to_owned(),
            Box::new(MemoryStore::default()) as Box<dyn spindle_kernel::Store>,
        )]),
    )
    .unwrap_or_else(|error| panic!("the host opens: {error}"));
    for (id, title) in [
        ("c1", "a"),
        ("c2", "b"),
        ("c3", "c"),
        ("c4", "d"),
        ("c5", "e"),
    ] {
        host.submit(
            "org.bench.AddCard",
            object(json!({"card_id": id, "title": title, "rank": 1, "amount": 1.0, "slots": []})),
        )
        .unwrap_or_else(|error| panic!("{id} is added: {error}"));
    }
    host
}

fn counter(host: &Host, name: &str) -> u64 {
    host.counters(BENCH)
        .expect("the bench runs")
        .value(name)
        .unwrap_or_else(|| panic!("the bench catalogues no counter {name}"))
}

/// The acceptance's "the rows of the answered page, `Listed.rows.len()`, not its `total`": a
/// page of 2 of 5 rows adds 2, through `Host::listed_with` and through `Reader::listed_with`.
/// No case of the unit reads a paged view, so `Listed::returned` answering the total stays green
/// in its own suite.
#[test]
fn a_paged_read_returns_the_rows_of_its_page_not_its_total() {
    let mut host = host();
    let page = object(json!({"page": 1, "size": 2}));
    let listed = host
        .listed_with(PAGED, &page)
        .unwrap_or_else(|error| panic!("the page is read: {error}"));
    assert_eq!(listed.rows.len(), 2, "{listed:?}");
    assert_eq!(listed.total, Some(5), "{listed:?}");
    assert_eq!(counter(&host, "view.org.bench.Paged.rows_returned"), 2);

    let beside = host
        .reader()
        .listed_with(PAGED, &page)
        .unwrap_or_else(|error| panic!("the reader reads the page: {error}"));
    assert_eq!(beside.rows.len(), 2, "{beside:?}");
    assert_eq!(beside.total, Some(5), "{beside:?}");
    assert_eq!(counter(&host, "view.org.bench.Paged.rows_returned"), 4);
    assert_eq!(counter(&host, "view.org.bench.Paged.answered"), 2);
}
