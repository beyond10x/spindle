//! The conformance product of a specification, made once per test run and read by every test
//! that needs it (`story:test-step-headroom`): the suite [`spindle_conformance::synthesize`]
//! writes, its refusals, and the suite `ess conform synthesize` writes where `ess` is on `PATH`.
//! It is published as [`crate::once_per_run`] publishes a product, under the digest of the
//! specification's files, the ESS pin, the `ess` on `PATH` and the sources that synthesise it.
//!
//! The loaded specification is not stored: ESS's IR is not read back from JSON, and loading
//! `ess/` takes some 20 ms, where synthesising its suite takes most of a second.
//!
//! `spindle-conformance`'s and `spindle-cli`'s test binaries both include this file, beside
//! `once.rs`, and share one store under the workspace's test target directory.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use ess_conformance::AdmittedSuite;

use crate::once_per_run::{self, root};

const SUITE: &str = "suite.json";
const REFUSALS: &str = "refusals.json";
const ESS_SUITE: &str = "ess-suite.json";

/// What the key is a digest of besides the files, so a change of the layout moves it.
const FORMAT: &str = "spindle-conformance-test-suite/1";

/// A published copy of the product.
pub struct Suite {
    /// The digest the copy is published under.
    pub key: String,
    /// The published directory.
    pub dir: PathBuf,
    /// The suite `spindle_conformance::synthesize` wrote, as canonical JSON.
    pub suite: String,
    /// Its refusals: each one's code and the refusal as ESS prints it.
    pub refusals: Vec<(String, String)>,
    /// The suite `ess conform synthesize` wrote; `None` where no `ess` is on `PATH`, or for
    /// [`library_of`].
    pub ess_suite: Option<String>,
}

impl Suite {
    /// The published suite file, to pass as `--suite`.
    pub fn path(&self) -> PathBuf {
        self.dir.join(SUITE)
    }

    /// The suite, admitted.
    pub fn admitted(&self) -> AdmittedSuite {
        AdmittedSuite::from_json(&self.suite).expect("the published suite is admitted")
    }
}

/// The product of `ess/`, in the store every test of this workspace shares.
pub fn ess() -> Suite {
    of(
        &root().join("ess"),
        &Path::new(env!("CARGO_TARGET_TMPDIR")).join("conformance-suite"),
    )
}

/// The product of the specification `spec` (a directory with `ess-inputs.yaml`), built in
/// `store` if no copy is published under its current key, then read.
pub fn of(spec: &Path, store: &Path) -> Suite {
    of_with(spec, store, true)
}

/// [`of`] without the suite `ess conform synthesize` writes ([`Suite::ess_suite`] is `None`): for
/// a copy of a specification a test writes, which only the library's suite is read of. Give each
/// copy a store of its own: publishing a copy removes the others of its store.
pub fn library_of(spec: &Path, store: &Path) -> Suite {
    of_with(spec, store, false)
}

fn of_with(spec: &Path, store: &Path, with_ess: bool) -> Suite {
    let key = key_of(spec);
    once_per_run::read(
        store,
        &key,
        |building| build(spec, building, with_ess),
        |dir| {
            let read = |name: &str| fs::read_to_string(dir.join(name));
            Suite {
                suite: read(SUITE).expect("the published suite"),
                refusals: serde_json::from_str(&read(REFUSALS).expect("the published refusals"))
                    .expect("the refusals are JSON"),
                ess_suite: read(ESS_SUITE).ok(),
                key: key.clone(),
                dir: dir.to_path_buf(),
            }
        },
    )
}

/// Writes the product of `spec` into `building`. With `with_ess`, `ess conform synthesize`
/// writes its suite beside it.
fn build(spec: &Path, building: &Path, with_ess: bool) {
    let name = spec.file_name().expect("the specification's name");
    let ess_out = building.join(ESS_SUITE);
    // Without `with_ess` nothing is started, as where no `ess` is on `PATH`.
    let ess = if with_ess {
        Command::new("ess")
            .current_dir(spec.parent().expect("the specification's directory"))
            .args(["conform", "synthesize", "--path"])
            .arg(name)
            .arg("--scenarios")
            .arg(name)
            .arg("--out")
            .arg(&ess_out)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
    } else {
        Err(std::io::ErrorKind::NotFound.into())
    };
    // The Gate lane installs `ess`; a lane without it (macOS) has no suite of ESS's to hold.
    let ess = match ess {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        ess => Some(ess.expect("ess starts")),
    };

    let loaded = spindle_spec::load(spec).expect("the specification loads");
    let synthesis = spindle_conformance::synthesize(&loaded).expect("the suite synthesises");
    let suite = synthesis
        .suite
        .to_canonical_json()
        .expect("the suite serialises");
    let refusals = synthesis
        .refusals
        .iter()
        .map(|refusal| (refusal.code().to_string(), refusal.to_string()))
        .collect::<Vec<_>>();
    fs::write(building.join(SUITE), suite).expect("writing the suite");
    fs::write(
        building.join(REFUSALS),
        serde_json::to_string(&refusals).expect("the refusals serialise"),
    )
    .expect("writing the refusals");
    if let Some(ess) = ess {
        let output = ess.wait_with_output().expect("ess ends");
        assert!(
            output.status.success(),
            "ess conform synthesize exits 0: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// The key of the product of `spec`: the digest of its files, the ESS pin, the `ess` on `PATH`
/// and the sources of `spindle-spec` and `spindle-conformance`.
pub fn key_of(spec: &Path) -> String {
    let root = root();
    once_per_run::digest(
        &format!("{FORMAT}\n{}{}", once_per_run::ess_pin(), ess_on_path()),
        &[
            spec.to_path_buf(),
            root.join("crates/spindle-spec/src"),
            root.join("crates/spindle-conformance/src"),
        ],
    )
}

/// The `ess` the build runs: its path, size and modification time, or `none`.
fn ess_on_path() -> String {
    let paths = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&paths)
        .map(|dir| dir.join("ess"))
        .find_map(|path| {
            let meta = fs::metadata(&path).ok().filter(fs::Metadata::is_file)?;
            Some(format!(
                "ess {} {} {:?}\n",
                path.display(),
                meta.len(),
                meta.modified().ok()
            ))
        })
        .unwrap_or_else(|| "ess none\n".to_owned())
}
