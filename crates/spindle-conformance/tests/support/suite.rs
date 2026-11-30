//! The conformance product of a specification, made once per test run and read by every test
//! that needs it (`story:test-step-headroom`): the suite [`spindle_conformance::synthesize`]
//! writes, its refusals, and the suite `ess conform synthesize` writes where `ess` is on `PATH`.
//!
//! Under nextest each test is a process of its own, so an in-process cache would build the
//! product once per test. Instead the first process to need it takes an exclusive lock on a file
//! in the store, builds into a directory of its own beside the published one and publishes it with
//! one `rename` under its key: the digest of the specification's files, the ESS pin and the
//! sources that synthesise it. Every other process blocks on the same lock, then reads the
//! published copy. A copy under another key is removed when a new one is published.
//!
//! The loaded specification is not stored: ESS's IR is not read back from JSON, and loading
//! `ess/` takes some 20 ms, where synthesising its suite takes most of a second.
//!
//! `spindle-conformance`'s and `spindle-cli`'s test binaries both include this file and share one
//! store under the workspace's test target directory.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use ess_conformance::AdmittedSuite;

/// The counter file: one line per build, `<key> <process id>`.
pub const BUILDS: &str = "builds";
/// The file of a published copy that holds its key.
pub const KEY: &str = "key";
/// The lock file every process takes before it builds or reads.
pub const LOCK: &str = "lock";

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
    /// The suite `ess conform synthesize` wrote; `None` where no `ess` is on `PATH`.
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

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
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
    let key = key_of(spec);
    fs::create_dir_all(store).expect("the fixture store");
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(store.join(LOCK))
        .expect("the fixture's lock file");
    lock.lock().expect("the fixture's lock");
    let dir = store.join(&key);
    if !dir.join(KEY).is_file() {
        build(spec, store, &key);
    }
    let read = |name: &str| fs::read_to_string(dir.join(name));
    let suite = Suite {
        suite: read(SUITE).expect("the published suite"),
        refusals: serde_json::from_str(&read(REFUSALS).expect("the published refusals"))
            .expect("the refusals are JSON"),
        ess_suite: read(ESS_SUITE).ok(),
        key,
        dir,
    };
    drop(lock);
    suite
}

/// Builds the product of `spec` into a directory of its own and publishes it under `key`; the
/// caller holds the lock.
fn build(spec: &Path, store: &Path, key: &str) {
    let building = store.join(format!(".building-{}", std::process::id()));
    let _ = fs::remove_dir_all(&building);
    fs::create_dir_all(&building).expect("the build directory");

    let name = spec.file_name().expect("the specification's name");
    let ess_out = building.join(ESS_SUITE);
    let ess = Command::new("ess")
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
        .spawn();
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
    fs::write(building.join(KEY), key).expect("writing the key");

    let published = store.join(key);
    let _ = fs::remove_dir_all(&published);
    fs::rename(&building, &published).expect("publishing the fixture");
    let mut builds = OpenOptions::new()
        .create(true)
        .append(true)
        .open(store.join(BUILDS))
        .expect("the build counter");
    writeln!(builds, "{key} {}", std::process::id()).expect("counting the build");
    for entry in fs::read_dir(store).expect("the fixture store").flatten() {
        let name = entry.file_name();
        if name != LOCK && name != BUILDS && name.to_str() != Some(key) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// The key of the product of `spec`: the digest of its files, the ESS pin, the `ess` on `PATH`
/// and the sources of `spindle-spec` and `spindle-conformance`.
pub fn key_of(spec: &Path) -> String {
    let root = root();
    let mut bytes = Vec::new();
    bytes.extend_from_slice(FORMAT.as_bytes());
    let manifest = fs::read_to_string(root.join("Cargo.toml")).expect("the workspace manifest");
    for line in manifest.lines().filter(|line| line.starts_with("ess-")) {
        bytes.extend_from_slice(line.as_bytes());
        bytes.push(b'\n');
    }
    bytes.extend_from_slice(ess_on_path().as_bytes());
    for dir in [
        spec.to_path_buf(),
        root.join("crates/spindle-spec/src"),
        root.join("crates/spindle-conformance/src"),
    ] {
        digest_dir(&dir, &dir, &mut bytes);
    }
    let digest = ess_conformance::known_failures::sha256(&bytes);
    digest.strip_prefix("sha256:").unwrap_or(&digest).to_owned()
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

/// Appends every file under `dir`, in name order, as its path relative to `base` and its bytes.
fn digest_dir(base: &Path, dir: &Path, bytes: &mut Vec<u8>) {
    let mut entries = fs::read_dir(dir)
        .expect("a directory the key reads")
        .map(|entry| entry.expect("a directory entry").path())
        .collect::<Vec<_>>();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            digest_dir(base, &path, bytes);
        } else {
            let relative = path.strip_prefix(base).unwrap_or(&path);
            let content = fs::read(&path).expect("a file the key reads");
            bytes.extend_from_slice(relative.to_string_lossy().as_bytes());
            bytes.push(0);
            bytes.extend_from_slice(&content.len().to_le_bytes());
            bytes.extend_from_slice(&content);
        }
    }
}
