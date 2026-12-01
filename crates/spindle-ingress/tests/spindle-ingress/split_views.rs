//! A view that reads an entity owned by a component in another process
//! (`story:cross-component-view-refused`): a surface given the components a host reaches
//! ([`Surface::reaching`]) marks its route [`Unserved::Host`] with the host's refusal, the
//! route's own component counted as reached; a surface given none marks it as before.
//!
//! `spindle-cli`'s fixture `split-view` declares `catalogue`, which owns resources, and `grants`,
//! which owns grants: `access.grants.Grants` reads each grant's resource's name, `LiveGrants`
//! keeps the grants whose resource is active, and `Holders` reads the grants alone.

use std::collections::BTreeSet;
use std::path::Path;

use ess_compiler::EssIr;
use spindle_ingress::{Surface, Unserved};

const GRANTS: &str = "access.grants.Grants";
const LIVE_GRANTS: &str = "access.grants.LiveGrants";
const HOLDERS: &str = "access.grants.Holders";

fn ir() -> EssIr {
    spindle_spec::load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../spindle-cli/tests/fixtures/split-view"),
    )
    .expect("the split-view fixture compiles")
    .ir
}

/// The host's refusal of `view`, which reads the catalogue's resources.
fn across(view: &str) -> String {
    format!(
        "unsupported: view {view} reads access.resources.Resource, owned by component catalogue, \
         which runs in another process"
    )
}

/// What `surface` marks the route of `view`: `None` where it is served.
fn mark(surface: &Surface, view: &str) -> Option<Unserved> {
    surface
        .routes()
        .iter()
        .find(|route| route.operation.name() == view)
        .unwrap_or_else(|| panic!("a route for {view}"))
        .unserved()
        .cloned()
}

#[test]
fn a_view_across_processes_is_unserved_where_reach_is_given() {
    let ir = ir();
    let components = ["grants".to_owned()];
    let grants = BTreeSet::from(["grants".to_owned()]);
    let none = BTreeSet::new();
    for reached in [&grants, &none] {
        let surface = Surface::reaching(reached)
            .fixing_callers(&ir, &components, None, &[])
            .expect("the grants surface is routed");
        for view in [GRANTS, LIVE_GRANTS] {
            assert_eq!(
                mark(&surface, view),
                Some(Unserved::Host(across(view))),
                "{view} reaching {reached:?}"
            );
        }
        assert_eq!(mark(&surface, HOLDERS), None, "reaching {reached:?}");
    }
    let plain = Surface::new(&ir, &components, None).expect("the grants surface is routed");
    for view in [GRANTS, LIVE_GRANTS, HOLDERS] {
        assert_eq!(mark(&plain, view), None, "{view} with no reached set");
    }
}
