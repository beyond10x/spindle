//! The control process holds two listeners per instance reached over the network, one per other
//! instance, from the plan until the launch: a placement that needs more descriptors than the
//! process may open is refused before anything is bound, naming the count of instances, the
//! descriptors needed and the limit.

use std::path::{Path, PathBuf};
use std::process::Command;

use spindle_control::{Control, ControlError, Options, PlacementDocument};
use spindle_target::Artifact;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// Set in the child this case starts, which lowers its own hard limit.
const CHILD: &str = "SPINDLE_CONTROL_TEST_DESCRIPTOR_CHILD";
/// The hard and soft limit on open descriptors the child sets itself.
const LIMIT: u64 = 128;
/// `pad` instances, each planned its link listener and its ingress: 200 listeners, more than
/// [`LIMIT`].
const INSTANCES: usize = 100;

/// A placement of [`INSTANCES`] `pad` instances on a `QemuMicrovm` target, which this build does
/// not launch, so no process is started.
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

/// Runs in a child of the test binary, which lowers its hard limit: a limit lowered there cannot
/// be raised again, and `cargo test` runs every case of the binary in one process.
#[test]
fn a_placement_needing_more_descriptors_than_the_hard_limit_is_refused_naming_them() {
    if std::env::var_os(CHILD).is_none() {
        let name = "descriptors::a_placement_needing_more_descriptors_than_the_hard_limit_is_refused_naming_them";
        let output = Command::new(std::env::current_exe().expect("the test binary"))
            .args(["--exact", name, "--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            .output()
            .expect("the test binary runs");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success() && stdout.contains("test result: ok. 1 passed"),
            "the child under a hard limit of {LIMIT} failed or ran no case ({}):\n{stdout}\n{stderr}",
            output.status
        );
        return;
    }

    use rustix::process::{Resource, Rlimit, setrlimit};
    setrlimit(
        Resource::Nofile,
        Rlimit {
            current: Some(LIMIT),
            maximum: Some(LIMIT),
        },
    )
    .expect("the hard descriptor limit is lowered");

    let work = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a work directory");
    let loaded = spindle_spec::load(&root().join("tests/fixtures/notes")).expect("the fixture");
    let text = std::fs::read_to_string(root().join("tests/fixtures/loopback.toml"))
        .expect("the environment is read");
    let environment = spindle_capability::Environment::parse(&text).expect("the environment");
    let placement = PlacementDocument::parse(&many_on_a_vm()).expect("the placement parses");
    let missing = work.path().join("no-such-binary");
    let refused = Control::start(
        loaded.ir,
        environment,
        placement,
        Box::new(move |_component: &str| Artifact::HostBinary {
            path: missing.clone(),
            args: Vec::new(),
        }),
        Options::new(work.path()),
    )
    .expect_err("a placement needing more descriptors than the limit is refused");

    // A plan that bound before it counted would fail on the first bind past the limit instead,
    // as an `Io` error naming the bind.
    let message = refused.to_string();
    match refused {
        ControlError::Descriptors {
            instances,
            needed,
            limit,
        } => {
            assert_eq!(instances, INSTANCES, "{message}");
            assert_eq!(limit, LIMIT, "{message}");
            assert!(
                needed > LIMIT && needed >= 2 * INSTANCES as u64,
                "{message}"
            );
            for named in [INSTANCES.to_string(), needed.to_string(), LIMIT.to_string()] {
                assert!(message.contains(&named), "{named} is not named: {message}");
            }
        }
        other => panic!("refused for another reason: {other}"),
    }
}
