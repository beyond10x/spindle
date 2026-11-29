//! The catalogue is derived from the compiled IR.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use spindle_kernel::{ExecuteError, StoreError};
use spindle_telemetry::{Failure, Kind, Source, catalogue};

fn manifest() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn rally() -> PathBuf {
    manifest().join("../../examples/rally/ess")
}

fn relay() -> PathBuf {
    manifest().join("../spindle-capability/tests/fixtures/relay")
}

fn names(ir: &spindle_spec::EssIr, component: &str) -> BTreeSet<String> {
    let catalogue = catalogue(ir, component).expect("the component exists");
    assert_eq!(catalogue.component, component);
    let names = catalogue
        .counters
        .iter()
        .map(|counter| counter.name.clone())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        names.len(),
        catalogue.counters.len(),
        "no name is catalogued twice in {component}"
    );
    names
}

#[test]
fn every_command_outcome_and_event_of_a_component_has_a_counter() {
    for path in [rally(), relay()] {
        let loaded = spindle_spec::load(&path).expect("the specification compiles");
        let ir = &loaded.ir;
        assert!(!ir.components().is_empty());
        for component in ir.components().values() {
            let name = component.name.as_str();
            let catalogued = names(ir, name);
            let mut expected = BTreeSet::new();
            for accepted in &component.accepts {
                let command = ir.command(accepted);
                assert!(!command.outcomes.is_empty());
                for outcome in &command.outcomes {
                    expected.insert(format!("command.{accepted}.{}", outcome.name));
                    for event in &outcome.emits {
                        expected.insert(format!("event.{event}.appended"));
                    }
                }
                for failure in Failure::ALL {
                    if failure != Failure::UnknownCommand {
                        expected.insert(format!("command.{accepted}.failed.{}", failure.as_str()));
                    }
                }
                expected.insert(format!("command.{accepted}.duration_us"));
                // story:store-and-kernel-durations: the decision, the store's time left out.
                expected.insert(format!("command.{accepted}.decision.duration_us"));
            }
            for event in &component.publishes {
                expected.insert(format!("event.{event}.appended"));
            }
            // story:store-and-kernel-durations: each event's appends without a row, and each
            // owned entity's reads and writes.
            let events = expected
                .iter()
                .filter_map(|name| name.strip_prefix("event.")?.strip_suffix(".appended"))
                .map(|event| format!("event.{event}.append.duration_us"))
                .collect::<Vec<_>>();
            expected.extend(events);
            for entity in ir
                .entities()
                .values()
                .filter(|entity| component.owns.contains(&entity.domain))
            {
                expected.insert(format!("store.{}.read.duration_us", entity.name));
                expected.insert(format!("store.{}.append.duration_us", entity.name));
            }
            let missing = expected.difference(&catalogued).collect::<Vec<_>>();
            assert!(
                missing.is_empty(),
                "{name} has no counter for {missing:?}; it has {catalogued:?}"
            );
        }
    }
}

#[test]
fn every_binding_and_timer_of_a_component_has_its_counters() {
    let loaded = spindle_spec::load(&rally()).expect("rally compiles");
    let table = names(&loaded.ir, "rally-table");
    for name in [
        "timer.tick.fired",
        "timer.tick.late",
        "timer.tick.dropped",
        "binding.west-watches.sent",
        "binding.west-watches.redelivered",
        "binding.west-watches.dropped",
        "binding.east-watches.sent",
        "binding.west-moves.delivered",
        "binding.west-moves.dropped",
        "binding.east-moves.delivered",
        // story:binding-external-timer-durations D4.
        "binding.west-moves.delivery.duration_us",
        "binding.east-moves.delivery.duration_us",
        "binding.tick.tick_lag_us",
        "store.rows_written",
        "store.bytes_written",
    ] {
        assert!(table.contains(name), "rally-table lacks {name}: {table:?}");
    }
    assert!(
        !table.contains("binding.west-watches.delivered")
            && !table.contains("binding.west-watches.delivery.duration_us"),
        "the table sends west-watches and never receives it"
    );
    let west = names(&loaded.ir, "rally-player-west");
    for name in [
        "binding.west-watches.delivered",
        "binding.west-watches.delivery.duration_us",
        "binding.west-moves.sent",
        "binding.west-moves.redelivered",
    ] {
        assert!(west.contains(name), "rally-player-west lacks {name}");
    }
    assert!(
        west.iter()
            .all(|name| !name.starts_with("timer.") && !name.ends_with(".tick_lag_us")),
        "the west player accepts no periodic command: {west:?}"
    );
    assert!(west.iter().all(|name| !name.contains("east-")));

    let catalogue = catalogue(&loaded.ir, "rally-table").expect("rally-table exists");
    for counter in &catalogue.counters {
        let expected = if counter.name.starts_with("command.") {
            Source::Kernel
        } else if counter.name.starts_with("event.") || counter.name.starts_with("store.") {
            Source::Store
        } else if counter.name.starts_with("binding.") && counter.name.ends_with(".tick_lag_us") {
            // story:binding-external-timer-durations D4: a periodic binding's tick lag is named
            // under its binding and measured by the timer.
            Source::Timer
        } else if counter.name.starts_with("binding.") {
            Source::Channel
        } else if counter.name.starts_with("view.") {
            // story:view-read-families: each view of an entity it owns.
            Source::View
        } else {
            Source::Timer
        };
        assert_eq!(counter.source, expected, "{}", counter.name);
        // A duration histogram ends in `.duration_us`, the tick lag in `.tick_lag_us` (D4).
        let histogram =
            counter.name.ends_with(".duration_us") || counter.name.ends_with(".tick_lag_us");
        assert_eq!(
            counter.kind,
            if histogram {
                Kind::Histogram
            } else {
                Kind::Counter
            },
            "{}",
            counter.name
        );
    }
}

#[test]
fn the_catalogue_serialises_as_name_kind_and_source() {
    let loaded = spindle_spec::load(&rally()).expect("rally compiles");
    let catalogue = catalogue(&loaded.ir, "rally-table").expect("rally-table exists");
    let json = serde_json::to_value(&catalogue).expect("the catalogue serialises");
    assert_eq!(json["component"], "rally-table");
    let first = &json["counters"][0];
    assert_eq!(
        first.as_object().map(|object| object.len()),
        Some(3),
        "{first}"
    );
    assert!(first["name"].is_string());
    assert!(first["kind"] == "counter" || first["kind"] == "histogram");
    assert_eq!(first["source"], "kernel");
}

/// story:view-read-families: each view whose source entity a component owns has, on that
/// component and no other, its answered and refused read counters, its rows returned counter and
/// its read histogram, measured by the view source; and no counter of any other view.
#[test]
fn every_view_of_an_owned_entity_has_its_read_counters() {
    for path in [rally(), relay()] {
        let loaded = spindle_spec::load(&path).expect("the specification compiles");
        let ir = &loaded.ir;
        let mut catalogued_views = 0;
        for component in ir.components().values() {
            let name = component.name.as_str();
            let catalogue = catalogue(ir, name).expect("the component exists");
            let mut expected = BTreeSet::new();
            for view in ir
                .views()
                .values()
                .filter(|view| component.owns.contains(&ir.entity(&view.source).domain))
            {
                for suffix in ["answered", "refused", "rows_returned", "duration_us"] {
                    expected.insert(format!("view.{}.{suffix}", view.name));
                }
            }
            let held = catalogue
                .counters
                .iter()
                .filter(|counter| counter.name.starts_with("view."))
                .map(|counter| {
                    assert_eq!(counter.source.to_string(), "view", "{}", counter.name);
                    assert_eq!(
                        counter.kind,
                        if counter.name.ends_with(".duration_us") {
                            Kind::Histogram
                        } else {
                            Kind::Counter
                        },
                        "{}",
                        counter.name
                    );
                    counter.name.clone()
                })
                .collect::<BTreeSet<_>>();
            assert_eq!(held, expected, "{name}");
            catalogued_views += expected.len() / 4;
        }
        assert!(
            catalogued_views > 0 || ir.views().is_empty(),
            "{}: every view is catalogued on its owner",
            path.display()
        );
    }
    let loaded = spindle_spec::load(&rally()).expect("rally compiles");
    let table = names(&loaded.ir, "rally-table");
    for name in [
        "view.rally.table.MatchState.answered",
        "view.rally.table.MatchState.refused",
        "view.rally.table.MatchState.rows_returned",
        "view.rally.table.MatchState.duration_us",
    ] {
        assert!(table.contains(name), "rally-table lacks {name}: {table:?}");
    }
}

#[test]
fn an_unknown_component_has_no_catalogue() {
    let loaded = spindle_spec::load(&rally()).expect("rally compiles");
    assert!(catalogue(&loaded.ir, "nowhere").is_none());
}

#[test]
fn every_kernel_failure_is_named_as_the_kernel_names_it() {
    let every = [
        ExecuteError::UnknownCommand("c".to_owned()),
        ExecuteError::Unsupported {
            construct: "c".to_owned(),
        },
        ExecuteError::InvalidInput("c".to_owned()),
        ExecuteError::Undecidable {
            outcome: "o".to_owned(),
            why: None,
        },
        ExecuteError::Undecided {
            capability: "c".to_owned(),
            reason: "r".to_owned(),
        },
        ExecuteError::NoValue {
            what: "w".to_owned(),
        },
        ExecuteError::InvalidValue("v".to_owned()),
        ExecuteError::BrokenInvariant {
            instance: "i".to_owned(),
            invariant: "v".to_owned(),
        },
        ExecuteError::Undeclared {
            command: "c".to_owned(),
            reason: "r".to_owned(),
            held: None,
        },
        ExecuteError::Store(StoreError::Backend("b".to_owned())),
        ExecuteError::NotGranted {
            actor: "a".to_owned(),
        },
    ];
    let mapped = every
        .iter()
        .map(|error| {
            let failure = Failure::from(error);
            assert_eq!(failure.as_str(), error.kind());
            failure
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(
        mapped,
        Failure::ALL.into_iter().collect(),
        "every failure is one kernel error"
    );
}
