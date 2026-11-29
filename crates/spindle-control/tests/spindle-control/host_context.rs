//! A placement's instance settings reach the instance as `SPINDLE_SETTING_<NAME>`, the setting
//! `host_context_match_id` among them: `run --component` reads each host context field of a
//! periodic binding there (`story:periodic-bindings-in-run`, D1).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use spindle_control::{Control, Options, PlacementDocument};
use spindle_target::Artifact;

/// How long the instances may take to write what they were given.
const WRITTEN_WITHIN: Duration = Duration::from_secs(20);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// `pad` given the setting `host_context_match_id`, `shelf` not, on one process target.
const PLACEMENT: &str = r#"format = "spindle-placement/1"

[[targets]]
id = "host"
kind = "Process"
environment = "loopback"

[[instances]]
id = "pad-0"
component = "pad"
target = "host"
settings = { host_context_match_id = "m1" }

[[instances]]
id = "shelf-0"
component = "shelf"
target = "host"
"#;

/// Each instance is `sh`, which writes the value of `SPINDLE_SETTING_HOST_CONTEXT_MATCH_ID`, or
/// `unset`, to `<dir>/<component>` and then sleeps until the control process stops it.
fn writing(dir: &Path) -> Box<dyn Fn(&str) -> Artifact + Send> {
    let dir = dir.to_path_buf();
    Box::new(move |component: &str| Artifact::HostBinary {
        path: PathBuf::from("/bin/sh"),
        args: vec![
            "-c".to_owned(),
            "printf %s \"${SPINDLE_SETTING_HOST_CONTEXT_MATCH_ID-unset}\" > \"$1.part\" && \
             mv \"$1.part\" \"$1\" && exec sleep 30"
                .to_owned(),
            "sh".to_owned(),
            dir.join(component).display().to_string(),
        ],
    })
}

/// `a_placement_setting_names_the_context_variable`: a placement whose instance settings hold
/// `host_context_match_id = "m1"` loads, and the instance launched from it has
/// `SPINDLE_SETTING_HOST_CONTEXT_MATCH_ID=m1` in its environment; the instance without the
/// setting has no such variable.
#[test]
fn a_placement_setting_names_the_context_variable() {
    let work = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a work directory");
    let written = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let placement = PlacementDocument::parse(PLACEMENT).expect("the placement loads");
    let pad = placement
        .instances
        .iter()
        .find(|instance| instance.id == "pad-0")
        .expect("pad-0");
    assert_eq!(
        pad.settings
            .get("host_context_match_id")
            .map(String::as_str),
        Some("m1"),
        "the setting loads as one flat name"
    );
    let loaded = spindle_spec::load(&root().join("tests/fixtures/notes")).expect("notes compiles");
    let text = std::fs::read_to_string(root().join("tests/fixtures/loopback.toml"))
        .expect("the environment is read");
    let environment =
        spindle_capability::Environment::parse(&text).expect("the environment parses");
    let control = Control::start(
        loaded.ir,
        environment,
        placement,
        writing(written.path()),
        Options::new(work.path()),
    )
    .expect("the control process starts");

    let deadline = Instant::now() + WRITTEN_WITHIN;
    let read = |component: &str| std::fs::read_to_string(written.path().join(component)).ok();
    let (pad, shelf) = loop {
        if let (Some(pad), Some(shelf)) = (read("pad"), read("shelf")) {
            break (pad, shelf);
        }
        assert!(
            Instant::now() < deadline,
            "both instances write what they were given within {WRITTEN_WITHIN:?}; not run: {:?}",
            control.not_run()
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    control.stop();
    assert_eq!(
        pad, "m1",
        "pad-0 has SPINDLE_SETTING_HOST_CONTEXT_MATCH_ID=m1"
    );
    assert_eq!(shelf, "unset", "shelf-0 was given no such setting");
}
