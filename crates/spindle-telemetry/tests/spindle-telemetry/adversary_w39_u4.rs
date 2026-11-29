//! Adversary, wave 39 unit 4 (`story:store-and-kernel-durations`): the `domain` label of the
//! decision and store histograms is the domain by its qualified name
//! (`spindle.observe.MetricLabel`), written as a literal, not read back from the catalogue.

use std::path::Path;

use spindle_telemetry::{Key, StoreOp, catalogue};

#[test]
fn the_decision_and_store_keys_carry_the_qualified_domain() {
    let rally = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rally/ess");
    let loaded = spindle_spec::load(&rally).expect("rally compiles");
    let catalogue = catalogue(&loaded.ir, "rally-table").expect("rally-table exists");
    let keys = catalogue
        .counters
        .iter()
        .map(|counter| counter.key.clone())
        .collect::<Vec<_>>();
    for expected in [
        Key::Decision {
            domain: "rally.table".to_owned(),
            command: "rally.table.OpenMatch".to_owned(),
        },
        Key::Stored {
            domain: "rally.table".to_owned(),
            name: "rally.table.Match".to_owned(),
            op: StoreOp::Read,
        },
        Key::Stored {
            domain: "rally.table".to_owned(),
            name: "rally.table.Match".to_owned(),
            op: StoreOp::Append,
        },
    ] {
        assert!(keys.contains(&expected), "{expected:?} in {keys:#?}");
    }
}
