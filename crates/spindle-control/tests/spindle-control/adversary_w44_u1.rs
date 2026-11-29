//! Adversary cases for `story:control-binds-instance-listeners` (wave 44, unit U1): what holding
//! every planned listener from the plan until the launch costs the control process.

use std::path::{Path, PathBuf};

use spindle_control::{Control, Options, PlacementDocument};
use spindle_target::Artifact;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// The soft limit on open descriptors a Linux login session gets by default (systemd's
/// `DefaultLimitNOFILE=1024:524288`), which `deploy` inherits from the shell that starts it.
const SOFT_LIMIT: u64 = 1024;
/// More `pad` instances than half that limit: each is planned two listeners, its link listener
/// and, `pad` being reached over the network, its ingress.
const INSTANCES: usize = 520;

/// A placement of [`INSTANCES`] `pad` instances on a `QemuMicrovm` target, which this build does
/// not launch: every instance is planned, none is run, and no process is started.
fn many_on_a_vm() -> String {
    let mut text = r#"format = "spindle-placement/1"

[[targets]]
id = "vm"
kind = "QemuMicrovm"
environment = "loopback"
"#
    .to_owned();
    for index in 0..INSTANCES {
        text.push_str(&format!(
            "\n[[instances]]\nid = \"pad-{index}\"\ncomponent = \"pad\"\ntarget = \"vm\"\n"
        ));
    }
    text
}

/// The plan binds two loopback listeners per instance and holds them all until the launch loop
/// reaches each instance. With the default soft descriptor limit, a placement of [`INSTANCES`]
/// instances makes the control process run out of descriptors while planning, so `deploy` fails
/// as a whole where it planned every instance before (the former `free_address` let each port go).
/// Every instance here is refused at launch, so the deployment starts with all of them not run.
///
/// Lowers this test process's own soft limit, which cargo-nextest gives each case alone.
#[cfg(target_os = "linux")]
#[test]
fn a_placement_of_more_instances_than_half_the_descriptor_limit_is_planned() {
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
    let limit = getrlimit(Resource::Nofile);
    if limit.current.is_none_or(|current| current > SOFT_LIMIT) {
        setrlimit(
            Resource::Nofile,
            Rlimit {
                current: Some(SOFT_LIMIT),
                maximum: limit.maximum,
            },
        )
        .expect("the soft descriptor limit is lowered");
    }

    let work = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a work directory");
    let loaded = spindle_spec::load(&root().join("tests/fixtures/notes")).expect("the fixture");
    let text = std::fs::read_to_string(root().join("tests/fixtures/loopback.toml"))
        .expect("the environment is read");
    let environment = spindle_capability::Environment::parse(&text).expect("the environment");
    let placement = PlacementDocument::parse(&many_on_a_vm()).expect("the placement parses");
    let missing = work.path().join("no-such-binary");
    let control = Control::start(
        loaded.ir,
        environment,
        placement,
        Box::new(move |_component: &str| Artifact::HostBinary {
            path: missing.clone(),
            args: Vec::new(),
        }),
        Options::new(work.path()),
    )
    .unwrap_or_else(|error| {
        panic!(
            "a placement of {INSTANCES} instances does not start under a soft limit of \
             {SOFT_LIMIT} descriptors: {error}"
        )
    });
    assert_eq!(
        control.not_run().len(),
        INSTANCES,
        "{:?}",
        control.not_run()
    );
}
