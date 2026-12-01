//! `story:admission-durations`: a host opened through [`Host::with_stores`], the path of
//! `run --observe`, keeps how long each component's admission took; a host opened through
//! [`Host::new`] or [`Host::supplied`] keeps none; a component host, opened through
//! [`Host::component`], keeps its own component's (`story:component-process-observe`, D8).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use spindle_capability::Environment;
use spindle_host::{Host, ManualClock, Retries, Stores};
use spindle_kernel::{MemoryStore, Store};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Rally's model and the laptop environment, which admits every one of its components.
fn rally() -> (ess_compiler::EssIr, Environment) {
    let loaded = spindle_spec::load(&root().join("examples/rally/ess")).expect("rally compiles");
    let text = std::fs::read_to_string(root().join("examples/environments/laptop.toml"))
        .expect("laptop.toml reads");
    (
        loaded.ir,
        Environment::parse(&text).expect("an environment"),
    )
}

#[test]
fn a_host_opened_with_stores_times_each_component_admission() {
    let (ir, environment) = rally();
    let placed = spindle_host::admit(&ir, &environment)
        .expect("laptop admits rally")
        .into_keys()
        .collect::<Vec<_>>();
    assert_eq!(placed.len(), 3, "rally places three components: {placed:?}");
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let host = Host::with_stores(
        ir,
        &environment,
        Arc::new(ManualClock::new()),
        state.path(),
        None,
        Retries::Retried,
        Stores::new(),
    )
    .expect("laptop admits rally");
    let reader = host.reader();
    let durations = reader.admission_durations();
    assert_eq!(
        durations.keys().cloned().collect::<Vec<_>>(),
        placed,
        "one duration per placed component"
    );
    for (component, took) in durations {
        assert!(*took > Duration::ZERO, "{component} took {took:?}");
    }
    assert_eq!(
        host.reader().admission_durations(),
        durations,
        "every reader reads the same durations"
    );
}

/// `story:component-process-observe` (D8): a component host, the host of `run --component`, times
/// its own component's admission and only that one.
#[test]
fn a_component_host_times_its_own_admission() {
    let loaded = spindle_spec::load(&root().join("examples/rally/ess")).expect("rally compiles");
    let text = std::fs::read_to_string(root().join("examples/environments/laptop-processes.toml"))
        .expect("laptop-processes.toml reads");
    let environment = Environment::parse(&text).expect("an environment");
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let host = Host::component(
        loaded.ir,
        &environment,
        Arc::new(ManualClock::new()),
        state.path(),
        "rally-table",
    )
    .unwrap_or_else(|error| panic!("laptop-processes admits the table: {error}"));
    let reader = host.reader();
    let durations = reader.admission_durations();
    assert_eq!(
        durations.keys().cloned().collect::<Vec<_>>(),
        ["rally-table".to_owned()],
        "one duration, the table's"
    );
    for (component, took) in durations {
        assert!(*took > Duration::ZERO, "{component} took {took:?}");
    }
}

#[test]
fn a_host_opened_or_supplied_reports_no_admission_durations() {
    let (ir, environment) = rally();
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let opened = Host::new(ir, &environment, Arc::new(ManualClock::new()), state.path())
        .expect("laptop admits rally");
    assert!(
        opened.reader().admission_durations().is_empty(),
        "Host::new (open) times no admission: {:?}",
        opened.reader().admission_durations()
    );

    let notebooks =
        spindle_spec::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/notebooks"))
            .expect("the notebooks fixture compiles")
            .ir;
    let elsewhere = Environment::parse(concat!(
        "format = \"spindle-environment/1\"\n",
        "name = \"elsewhere\"\n",
        "os = \"linux\"\n",
        "arch = \"x86_64\"\n",
        "\n",
        "[provides]\n",
        "\"store.durable\" = [\"elsewhere\"]\n",
        "\"store.ephemeral\" = [\"elsewhere\"]\n",
        "\"identity.mint\" = [\"uuid-v4\"]\n",
        "clock = [\"system\"]\n",
        "channel = [\"in-process\"]\n",
        "projection = [\"in-process\"]\n",
    ))
    .expect("the environment parses");
    let supplied = Host::supplied(
        notebooks,
        &elsewhere,
        Arc::new(ManualClock::new()),
        None,
        Stores::from([(
            "desk".to_owned(),
            Box::new(MemoryStore::default()) as Box<dyn Store>,
        )]),
    )
    .unwrap_or_else(|error| panic!("the host opens on the supplied store: {error}"));
    assert!(
        supplied.reader().admission_durations().is_empty(),
        "Host::supplied times no admission: {:?}",
        supplied.reader().admission_durations()
    );
}
