//! A product made once per test run and read by every test process that needs it
//! (`story:test-step-headroom`).
//!
//! Under nextest each test is a process of its own, so an in-process cache would build the
//! product once per test. Instead the first process to need it takes an exclusive lock on a file
//! in the store, builds into a directory of its own beside the published one and publishes it with
//! one `rename` under its key, a digest of what it is made from. Every other process blocks on the
//! same lock, then reads the published copy. A copy under another key is removed when a new one is
//! published, so each product has a store of its own.
//!
//! The test binaries of `spindle-conformance`, `spindle-cli` and `spindle-kernel` include this
//! file as the module `once_per_run`.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The counter file: one line per build, `<key> <process id>`.
pub const BUILDS: &str = "builds";
/// The file of a published copy that holds its key.
pub const KEY: &str = "key";
/// The lock file every process takes before it builds or reads.
pub const LOCK: &str = "lock";

/// What `read` makes of the copy published under `key` in `store`, read under the lock. Where no
/// copy is published under `key`, `build` first writes one into an empty directory, which is then
/// published.
pub fn read<T>(
    store: &Path,
    key: &str,
    build: impl FnOnce(&Path),
    read: impl FnOnce(&Path) -> T,
) -> T {
    fs::create_dir_all(store).expect("the product's store");
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(store.join(LOCK))
        .expect("the product's lock file");
    lock.lock().expect("the product's lock");
    let dir = store.join(key);
    if !dir.join(KEY).is_file() {
        publish(store, key, build);
    }
    let read = read(&dir);
    drop(lock);
    read
}

/// Builds the product into a directory of its own and publishes it under `key`; the caller holds
/// the lock.
fn publish(store: &Path, key: &str, build: impl FnOnce(&Path)) {
    let building = store.join(format!(".building-{}", std::process::id()));
    let _ = fs::remove_dir_all(&building);
    fs::create_dir_all(&building).expect("the build directory");
    build(&building);
    fs::write(building.join(KEY), key).expect("writing the key");
    let published = store.join(key);
    let _ = fs::remove_dir_all(&published);
    fs::rename(&building, &published).expect("publishing the product");
    let mut builds = OpenOptions::new()
        .create(true)
        .append(true)
        .open(store.join(BUILDS))
        .expect("the build counter");
    writeln!(builds, "{key} {}", std::process::id()).expect("counting the build");
    for entry in fs::read_dir(store).expect("the product's store").flatten() {
        let name = entry.file_name();
        if name != LOCK && name != BUILDS && name.to_str() != Some(key) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// The directory of the workspace.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The lines of the workspace manifest that pin ESS's crates.
pub fn ess_pin() -> String {
    fs::read_to_string(root().join("Cargo.toml"))
        .expect("the workspace manifest")
        .lines()
        .filter(|line| line.starts_with("ess-"))
        .map(|line| format!("{line}\n"))
        .collect()
}

/// A key: the digest of `extra` and of every file under each of `dirs`, in name order, as its
/// path relative to its directory and its bytes.
pub fn digest(extra: &str, dirs: &[PathBuf]) -> String {
    let mut bytes = extra.as_bytes().to_vec();
    for dir in dirs {
        digest_dir(dir, dir, &mut bytes);
    }
    let digest = ess_conformance::known_failures::sha256(&bytes);
    digest.strip_prefix("sha256:").unwrap_or(&digest).to_owned()
}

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
