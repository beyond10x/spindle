//! Adversary round 1 of `story:deployed-queue-gauges` (wave 58, U1), D1: which values of
//! `SPINDLE_TELEMETRY_READS` make a frame carry `queues`. The unit's cases read `queues`, unset
//! and `parts`; a launcher may name several fields, and a value an older or a hand-written
//! launcher sets may be malformed. In process; no socket is opened.

use std::sync::Arc;

use spindle_telemetry::{
    BindingGauge, Counters, ENV_TELEMETRY, ENV_TELEMETRY_READS, QueueReading, SenderOptions,
    Transmitter, catalogue,
};

fn counters() -> Arc<Counters> {
    let rally = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rally/ess");
    let loaded = spindle_spec::load(&rally).expect("rally compiles");
    Arc::new(Counters::new(
        catalogue(&loaded.ir, "rally-table").expect("rally-table exists"),
    ))
}

fn reading() -> QueueReading {
    QueueReading {
        outbox: None,
        unacknowledged: Vec::new(),
        pending_ticks: vec![BindingGauge {
            binding: "tick".to_owned(),
            value: 1,
        }],
    }
}

/// Whether a frame of an instance launched with `SPINDLE_TELEMETRY_READS` set to `reads` carries
/// the reading of its source.
fn carries(counters: &Arc<Counters>, reads: &str) -> bool {
    let options = SenderOptions::from_lookup(|name| match name {
        ENV_TELEMETRY => Some("unix:telemetry.sock".to_owned()),
        "SPINDLE_INSTANCE_ID" => Some("rally-table-0".to_owned()),
        ENV_TELEMETRY_READS => Some(reads.to_owned()),
        _ => None,
    })
    .expect("the variables are read")
    .expect("an endpoint is given")
    .with_queues(reading);
    let frame = Transmitter::new(Arc::clone(counters), options).frame();
    match frame.queues {
        Some(queues) => {
            assert_eq!(queues, reading(), "{reads:?}");
            true
        }
        None => false,
    }
}

/// D1: `queues` named among other words, in any place and with spaces around it, is read; a
/// value that does not name the word `queues` exactly (another case, a prefix, another
/// separator, an empty value) sends no reading, so a collector that did not ask is never sent one.
#[test]
fn the_reads_variable_names_queues_among_other_words_or_not_at_all() {
    let counters = counters();
    for reads in [
        "queues",
        "parts,queues",
        "queues,parts",
        " queues ",
        "parts, queues",
        ",queues,",
    ] {
        assert!(carries(&counters, reads), "{reads:?} names queues");
    }
    for reads in [
        "",
        ",",
        "parts",
        "QUEUES",
        "Queues",
        "queue",
        "queues2",
        "queues;parts",
        "queues parts",
        "parts:queues",
    ] {
        assert!(!carries(&counters, reads), "{reads:?} does not name queues");
    }
}
