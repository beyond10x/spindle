//! `story:toolchain-install`: `b10x-spindle toolchain install | list | which`.
//!
//! Every case runs the binary against a recorded release directory given as a `file://` base
//! (`SPINDLE_TOOLCHAIN_BASE_URL`), a private cache directory and a private `PATH` that holds, where
//! a case wants one, a POSIX sh stub `cosign` that records each call's arguments. No case reaches
//! the network.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The target the binary under test was built for, as its release archives are named.
const TARGET: &str = env!("SPINDLE_TARGET");
/// The version of the binary under test.
const THIS: &str = env!("CARGO_PKG_VERSION");
const ISSUER: &str = "https://token.actions.githubusercontent.com";
/// The line the stub `cosign` writes after each call's arguments.
const END: &str = "<end>";

/// A private release directory, cache, `PATH` and working directory.
struct Bench {
    _dir: tempfile::TempDir,
    root: PathBuf,
    releases: PathBuf,
    cache: PathBuf,
    bin: PathBuf,
    work: PathBuf,
    log: PathBuf,
}

/// How a release is published.
struct Publish<'a> {
    version: &'a str,
    target: &'a str,
    /// Whether each asset carries `<asset>.sigstore.json`.
    bundles: bool,
}

impl<'a> Publish<'a> {
    fn signed(version: &'a str) -> Self {
        Self {
            version,
            target: TARGET,
            bundles: true,
        }
    }

    fn unsigned(version: &'a str) -> Self {
        Self {
            bundles: false,
            ..Self::signed(version)
        }
    }
}

fn archive_name(version: &str, target: &str) -> String {
    format!("b10x-spindle-{version}-{target}.tar.gz")
}

/// What the archive of `version` holds as its `b10x-spindle`.
fn binary_bytes(version: &str) -> Vec<u8> {
    format!("#!/bin/sh\necho 'b10x-spindle {version}'\n").into_bytes()
}

fn sha256_hex(bytes: &[u8]) -> String {
    ess_conformance::known_failures::sha256(bytes)
        .trim_start_matches("sha256:")
        .to_owned()
}

impl Bench {
    fn new() -> Self {
        let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a temporary directory");
        let root = dir.path().canonicalize().expect("the temporary directory");
        let bench = Self {
            releases: root.join("releases"),
            cache: root.join("cache"),
            bin: root.join("bin"),
            work: root.join("work"),
            log: root.join("cosign.log"),
            root,
            _dir: dir,
        };
        for directory in [&bench.releases, &bench.bin, &bench.work] {
            fs::create_dir_all(directory).expect("a bench directory");
        }
        bench
    }

    /// Publishes a release: the archive for its target, `SHA256SUMS` in `sha256sum` format and,
    /// where it says so, a bundle beside each of them.
    fn publish(&self, release: &Publish<'_>) -> PathBuf {
        let directory = self.releases.join(release.version);
        fs::create_dir_all(&directory).expect("the release directory");
        let name = archive_name(release.version, release.target);
        let package = name.trim_end_matches(".tar.gz");
        let mut archive = tar::Builder::new(flate2::write::GzEncoder::new(
            Vec::new(),
            flate2::Compression::fast(),
        ));
        let bytes = binary_bytes(release.version);
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        archive
            .append_data(
                &mut header,
                format!("{package}/b10x-spindle"),
                bytes.as_slice(),
            )
            .expect("appending the binary");
        let archive = archive
            .into_inner()
            .expect("the tar stream")
            .finish()
            .expect("the gzip stream");
        fs::write(directory.join(&name), &archive).expect("writing the archive");
        fs::write(
            directory.join("SHA256SUMS"),
            format!("{}  {name}\n", sha256_hex(&archive)),
        )
        .expect("writing SHA256SUMS");
        if release.bundles {
            for asset in [name.as_str(), "SHA256SUMS"] {
                fs::write(directory.join(format!("{asset}.sigstore.json")), "{}\n")
                    .expect("writing a bundle");
            }
        }
        directory
    }

    /// A stub `cosign` on the private `PATH`: records its arguments, one per line, and exits 1 for
    /// a call whose arguments contain `refuse`, 0 otherwise.
    fn cosign(&self, refuse: Option<&str>) {
        let mut script = format!(
            "#!/bin/sh\nfor argument in \"$@\"; do printf '%s\\n' \"$argument\" >> '{log}'; done\n\
             printf '%s\\n' '{END}' >> '{log}'\n",
            log = self.log.display()
        );
        if let Some(refuse) = refuse {
            script.push_str(&format!(
                "case \"$*\" in *'{refuse}'*) echo 'Error: none of the expected identities matched' >&2; exit 1;; esac\n"
            ));
        }
        script.push_str("exit 0\n");
        let path = self.bin.join("cosign");
        let mut file = fs::File::create(&path).expect("writing the stub cosign");
        file.write_all(script.as_bytes())
            .expect("writing the stub cosign");
        drop(file);
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
    }

    /// Each call the stub `cosign` recorded, its arguments in order.
    fn cosign_calls(&self) -> Vec<Vec<String>> {
        let Ok(text) = fs::read_to_string(&self.log) else {
            return Vec::new();
        };
        let mut calls = Vec::new();
        let mut call = Vec::new();
        for line in text.lines() {
            if line == END {
                calls.push(std::mem::take(&mut call));
            } else {
                call.push(line.to_owned());
            }
        }
        calls
    }

    /// `b10x-spindle` with nothing of the caller's environment: the private `PATH`, `HOME`, cache
    /// and release base, in the working directory.
    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"));
        command
            .args(arguments)
            .env_clear()
            .env("PATH", &self.bin)
            .env("HOME", self.root.join("home"))
            .env("SPINDLE_TOOLCHAIN_DIR", &self.cache)
            .env(
                "SPINDLE_TOOLCHAIN_BASE_URL",
                format!("file://{}", self.releases.display()),
            )
            .current_dir(&self.work);
        command
    }

    fn spindle(&self, arguments: &[&str]) -> Output {
        self.command(arguments)
            .output()
            .expect("running b10x-spindle")
    }

    /// Writes `spindle-toolchain.toml` pinning `version` into `directory`, and returns its path.
    fn pin(&self, directory: &Path, version: &str) -> PathBuf {
        fs::create_dir_all(directory).expect("the pin's directory");
        let path = directory.join("spindle-toolchain.toml");
        fs::write(
            &path,
            format!("format = \"spindle-toolchain/1\"\nversion = \"{version}\"\n"),
        )
        .expect("writing the pin");
        path
    }

    fn cached(&self, version: &str) -> PathBuf {
        self.cache.join(version).join("b10x-spindle")
    }

    /// Every entry of the cache directory, hidden ones included.
    fn cache_entries(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(&self.cache) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .map(|entry| {
                entry
                    .expect("a cache entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }
}

fn text(output: &Output) -> String {
    format!(
        "status: {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_exit(output: &Output, code: i32) {
    assert_eq!(output.status.code(), Some(code), "{}", text(output));
}

fn assert_nothing_cached(bench: &Bench) {
    assert_eq!(
        bench.cache_entries(),
        Vec::<String>::new(),
        "nothing is cached, and no staging directory is left"
    );
}

#[test]
fn install_fetches_the_host_archive_checks_sha256sums_and_caches_it() {
    let bench = Bench::new();
    bench.publish(&Publish::signed("0.30.0"));
    bench.cosign(None);
    let output = bench.spindle(&["toolchain", "install", "0.30.0"]);
    assert_exit(&output, 0);
    let cached = bench.cached("0.30.0");
    assert_eq!(
        fs::read(&cached).expect("the cached binary"),
        binary_bytes("0.30.0"),
        "{}",
        text(&output)
    );
    use std::os::unix::fs::PermissionsExt as _;
    let mode = fs::metadata(&cached)
        .expect("metadata")
        .permissions()
        .mode();
    assert_ne!(mode & 0o111, 0, "the cached binary is executable");
    assert_eq!(
        bench.cache_entries(),
        ["0.30.0"],
        "no staging directory is left"
    );
    assert!(
        stdout(&output).contains(&cached.display().to_string()),
        "{}",
        text(&output)
    );
}

#[test]
fn install_refuses_a_wrong_sha256sums_entry_naming_the_asset() {
    let bench = Bench::new();
    let directory = bench.publish(&Publish::signed("0.30.0"));
    let name = archive_name("0.30.0", TARGET);
    fs::write(
        directory.join("SHA256SUMS"),
        format!("{}  {name}\n", "0".repeat(64)),
    )
    .expect("rewriting SHA256SUMS");
    bench.cosign(None);
    let output = bench.spindle(&["toolchain", "install", "0.30.0"]);
    assert_exit(&output, 1);
    assert!(stderr(&output).contains(&name), "{}", text(&output));
    assert!(stderr(&output).contains("SHA256SUMS"), "{}", text(&output));
    assert_nothing_cached(&bench);
}

#[test]
fn a_second_install_of_a_cached_version_fetches_nothing() {
    let bench = Bench::new();
    let directory = bench.publish(&Publish::signed("0.30.0"));
    bench.cosign(None);
    assert_exit(&bench.spindle(&["toolchain", "install", "0.30.0"]), 0);
    let calls = bench.cosign_calls().len();
    fs::remove_dir_all(&directory).expect("removing the recorded release");
    let output = bench.spindle(&["toolchain", "install", "0.30.0"]);
    assert_exit(&output, 0);
    assert!(
        stdout(&output).contains("already cached"),
        "{}",
        text(&output)
    );
    assert_eq!(bench.cosign_calls().len(), calls, "nothing verified again");
    assert_eq!(
        fs::read(bench.cached("0.30.0")).expect("the cached binary"),
        binary_bytes("0.30.0")
    );
}

#[test]
fn list_prints_the_cached_versions_oldest_first() {
    let bench = Bench::new();
    bench.publish(&Publish::signed("0.29.0"));
    bench.publish(&Publish::signed("0.9.0"));
    bench.cosign(None);
    assert_exit(&bench.spindle(&["toolchain", "install", "0.29.0"]), 0);
    assert_exit(&bench.spindle(&["toolchain", "install", "0.9.0"]), 0);
    let output = bench.spindle(&["toolchain", "list"]);
    assert_exit(&output, 0);
    let listed: Vec<String> = stdout(&output).lines().map(str::to_owned).collect();
    assert_eq!(
        listed,
        [
            format!("0.9.0\t{}", bench.cached("0.9.0").display()),
            format!("0.29.0\t{}", bench.cached("0.29.0").display()),
        ],
        "{}",
        text(&output)
    );
}

#[test]
fn which_names_the_version_and_its_reason() {
    let bench = Bench::new();
    let output = bench.spindle(&["toolchain", "which"]);
    assert_exit(&output, 0);
    let cached = bench.cached(THIS);
    assert_eq!(
        stdout(&output),
        format!(
            "b10x-spindle {THIS}\nreason: this b10x-spindle\nbinary: {} (not cached)\n",
            cached.display()
        ),
        "{}",
        text(&output)
    );
    bench.publish(&Publish::signed(THIS));
    bench.cosign(None);
    assert_exit(&bench.spindle(&["toolchain", "install", THIS]), 0);
    let output = bench.spindle(&["toolchain", "which"]);
    assert_exit(&output, 0);
    assert_eq!(
        stdout(&output),
        format!(
            "b10x-spindle {THIS}\nreason: this b10x-spindle\nbinary: {} (cached)\n",
            cached.display()
        ),
        "{}",
        text(&output)
    );
}

#[test]
fn install_of_an_unknown_version_exits_1_naming_it() {
    let bench = Bench::new();
    bench.publish(&Publish::signed("0.30.0"));
    bench.cosign(None);
    let output = bench.spindle(&["toolchain", "install", "9.9.9"]);
    assert_exit(&output, 1);
    assert!(stderr(&output).contains("9.9.9"), "{}", text(&output));
    assert_nothing_cached(&bench);
}

#[test]
fn install_for_a_target_with_no_archive_exits_1_naming_the_target() {
    let bench = Bench::new();
    let other = "riscv64gc-unknown-none-elf";
    assert_ne!(other, TARGET);
    bench.publish(&Publish {
        target: other,
        ..Publish::signed("0.30.0")
    });
    bench.cosign(None);
    let output = bench.spindle(&["toolchain", "install", "0.30.0"]);
    assert_exit(&output, 1);
    assert!(stderr(&output).contains(TARGET), "{}", text(&output));
    assert_nothing_cached(&bench);
}

#[test]
fn which_names_the_pinned_version_and_the_pin_file() {
    let bench = Bench::new();
    let pin = bench.pin(&bench.work, "0.29.0");
    let below = bench.work.join("nested/deeper");
    fs::create_dir_all(&below).expect("a directory below the pin");
    let output = bench
        .command(&["toolchain", "which"])
        .current_dir(&below)
        .output()
        .expect("running b10x-spindle");
    assert_exit(&output, 0);
    assert_eq!(
        stdout(&output),
        format!(
            "b10x-spindle 0.29.0\nreason: pinned in {}\nbinary: {} (not cached)\n",
            pin.display(),
            bench.cached("0.29.0").display()
        ),
        "{}",
        text(&output)
    );
}

#[test]
fn the_nearest_pin_file_wins_over_a_farther_one() {
    let bench = Bench::new();
    bench.pin(&bench.work, "0.29.0");
    let inner = bench.work.join("inner");
    let nearer = bench.pin(&inner, "0.30.0");
    let below = inner.join("deeper");
    fs::create_dir_all(&below).expect("a directory below the pins");
    let output = bench
        .command(&["toolchain", "which"])
        .current_dir(&below)
        .output()
        .expect("running b10x-spindle");
    assert_exit(&output, 0);
    let printed = stdout(&output);
    assert!(
        printed.starts_with(&format!(
            "b10x-spindle 0.30.0\nreason: pinned in {}\n",
            nearer.display()
        )),
        "{}",
        text(&output)
    );
}

#[test]
fn which_with_a_version_names_the_given_version_over_the_pin() {
    let bench = Bench::new();
    bench.pin(&bench.work, "0.29.0");
    let output = bench.spindle(&["toolchain", "which", "0.30.0"]);
    assert_exit(&output, 0);
    assert_eq!(
        stdout(&output),
        format!(
            "b10x-spindle 0.30.0\nreason: the argument\nbinary: {} (not cached)\n",
            bench.cached("0.30.0").display()
        ),
        "{}",
        text(&output)
    );
}

#[test]
fn install_without_a_version_installs_the_pinned_one() {
    let bench = Bench::new();
    bench.publish(&Publish::signed("0.29.0"));
    bench.publish(&Publish::signed("0.30.0"));
    bench.cosign(None);
    bench.pin(&bench.work, "0.29.0");
    let output = bench.spindle(&["toolchain", "install"]);
    assert_exit(&output, 0);
    assert_eq!(bench.cache_entries(), ["0.29.0"], "{}", text(&output));
    let output = bench.spindle(&["toolchain", "install", "0.30.0"]);
    assert_exit(&output, 0);
    assert_eq!(
        bench.cache_entries(),
        ["0.29.0", "0.30.0"],
        "an explicit version wins over the pin: {}",
        text(&output)
    );
}

#[test]
fn install_refuses_a_bundle_that_does_not_verify_naming_the_asset() {
    let bench = Bench::new();
    bench.publish(&Publish::signed("0.30.0"));
    let name = archive_name("0.30.0", TARGET);
    bench.cosign(Some(&format!("{name}.sigstore.json")));
    let output = bench.spindle(&["toolchain", "install", "0.30.0"]);
    assert_exit(&output, 1);
    assert!(stderr(&output).contains(&name), "{}", text(&output));
    assert_nothing_cached(&bench);
}

#[test]
fn install_without_cosign_refuses_a_signed_release_naming_cosign() {
    let bench = Bench::new();
    bench.publish(&Publish::signed("0.30.0"));
    let output = bench.spindle(&["toolchain", "install", "0.30.0"]);
    assert_exit(&output, 1);
    assert!(stderr(&output).contains("cosign"), "{}", text(&output));
    assert_nothing_cached(&bench);
}

#[test]
fn install_of_a_release_without_a_bundle_caches_it_names_the_missing_signature_and_exits_2() {
    let bench = Bench::new();
    bench.publish(&Publish::unsigned("0.28.0"));
    let name = archive_name("0.28.0", TARGET);
    let output = bench.spindle(&["toolchain", "install", "0.28.0"]);
    assert_exit(&output, 2);
    assert_eq!(
        fs::read(bench.cached("0.28.0")).expect("the cached binary"),
        binary_bytes("0.28.0"),
        "{}",
        text(&output)
    );
    let named: Vec<&str> = std::str::from_utf8(&output.stderr)
        .expect("UTF-8")
        .lines()
        .filter(|line| line.contains(&format!("{name}.sigstore.json")))
        .collect();
    assert_eq!(named.len(), 1, "{}", text(&output));

    let listed = bench.spindle(&["toolchain", "list"]);
    assert_exit(&listed, 0);
    assert_eq!(
        stdout(&listed),
        format!("0.28.0\t{}\tunsigned\n", bench.cached("0.28.0").display()),
        "{}",
        text(&listed)
    );
    let which = bench.spindle(&["toolchain", "which", "0.28.0"]);
    assert_exit(&which, 0);
    assert!(
        stdout(&which).contains(&format!(
            "binary: {} (cached, unsigned)",
            bench.cached("0.28.0").display()
        )),
        "{}",
        text(&which)
    );
    assert_eq!(bench.cosign_calls(), Vec::<Vec<String>>::new());
}

#[test]
fn install_of_a_signed_era_release_without_a_bundle_exits_1_naming_the_asset() {
    let bench = Bench::new();
    bench.publish(&Publish::unsigned("0.29.0"));
    bench.cosign(None);
    let output = bench.spindle(&["toolchain", "install", "0.29.0"]);
    assert_exit(&output, 1);
    assert!(
        stderr(&output).contains(&format!("{}.sigstore.json", archive_name("0.29.0", TARGET))),
        "{}",
        text(&output)
    );
    assert_nothing_cached(&bench);
}

#[test]
fn install_calls_cosign_with_the_release_workflow_identity_and_issuer() {
    let bench = Bench::new();
    bench.publish(&Publish::signed("0.30.0"));
    bench.cosign(None);
    assert_exit(&bench.spindle(&["toolchain", "install", "0.30.0"]), 0);
    let identity = "^https://github\\.com/beyond10x/spindle/\\.github/workflows/release\\.yml@refs/(tags/0\\.30\\.0|heads/main)$";
    let calls = bench.cosign_calls();
    let mut verified: Vec<String> = Vec::new();
    for call in &calls {
        assert_eq!(call.len(), 8, "{call:?}");
        assert_eq!(call[0], "verify-blob", "{call:?}");
        assert_eq!(call[1], "--bundle", "{call:?}");
        assert_eq!(call[3], "--certificate-identity-regexp", "{call:?}");
        assert_eq!(call[4], identity, "{call:?}");
        assert_eq!(call[5], "--certificate-oidc-issuer", "{call:?}");
        assert_eq!(call[6], ISSUER, "{call:?}");
        assert_eq!(call[2], format!("{}.sigstore.json", call[7]), "{call:?}");
        let asset = Path::new(&call[7])
            .file_name()
            .expect("an asset file")
            .to_string_lossy()
            .into_owned();
        verified.push(asset);
    }
    verified.sort();
    let mut expected = vec![archive_name("0.30.0", TARGET), "SHA256SUMS".to_owned()];
    expected.sort();
    assert_eq!(verified, expected);
}

#[test]
fn the_cache_directory_follows_spindle_toolchain_dir_then_xdg_cache_home_then_home() {
    let bench = Bench::new();
    bench.publish(&Publish::signed("0.30.0"));
    bench.cosign(None);

    let output = bench.spindle(&["toolchain", "install", "0.30.0"]);
    assert_exit(&output, 0);
    assert!(bench.cached("0.30.0").is_file(), "{}", text(&output));

    let xdg = bench.root.join("xdg");
    let output = bench
        .command(&["toolchain", "install", "0.30.0"])
        .env("SPINDLE_TOOLCHAIN_DIR", "relative/cache")
        .env("XDG_CACHE_HOME", &xdg)
        .output()
        .expect("running b10x-spindle");
    assert_exit(&output, 0);
    assert!(
        xdg.join("b10x-spindle/toolchains/0.30.0/b10x-spindle")
            .is_file(),
        "{}",
        text(&output)
    );

    let output = bench
        .command(&["toolchain", "install", "0.30.0"])
        .env_remove("SPINDLE_TOOLCHAIN_DIR")
        .env("XDG_CACHE_HOME", "relative/xdg")
        .output()
        .expect("running b10x-spindle");
    assert_exit(&output, 0);
    assert!(
        bench
            .root
            .join("home/.cache/b10x-spindle/toolchains/0.30.0/b10x-spindle")
            .is_file(),
        "{}",
        text(&output)
    );
    assert!(
        !bench.work.join("relative").exists(),
        "a relative directory is never used"
    );
}

#[test]
fn a_plain_http_base_is_refused_naming_the_url() {
    let bench = Bench::new();
    let base = "http://127.0.0.1:9/releases";
    let output = bench
        .command(&["toolchain", "install", "0.30.0"])
        .env("SPINDLE_TOOLCHAIN_BASE_URL", base)
        .output()
        .expect("running b10x-spindle");
    assert_exit(&output, 1);
    assert!(stderr(&output).contains(base), "{}", text(&output));
    assert_nothing_cached(&bench);
}

#[test]
fn a_toolchain_command_line_clap_refuses_exits_1_never_2() {
    let bench = Bench::new();
    for arguments in [
        &["toolchain", "install", "v0.30.0"][..],
        &["toolchain", "install", "0.30.0", "extra"],
        &["toolchain", "install", "--no-such-flag"],
        &["toolchain", "which", "0.30"],
        &["toolchain", "list", "extra"],
        &["toolchain", "no-such-command"],
        &["toolchain"],
    ] {
        let output = bench.spindle(arguments);
        assert_exit(&output, 1);
        assert!(
            !stderr(&output).is_empty(),
            "{arguments:?}: {}",
            text(&output)
        );
    }
    assert_nothing_cached(&bench);
    assert_exit(&bench.spindle(&["toolchain", "install", "--help"]), 0);
}

#[test]
fn a_file_url_naming_another_host_is_refused_naming_it() {
    let bench = Bench::new();
    bench.publish(&Publish::signed("0.30.0"));
    bench.cosign(None);
    let base = format!("file://mirror.test{}", bench.releases.display());
    let output = bench
        .command(&["toolchain", "install", "0.30.0"])
        .env("SPINDLE_TOOLCHAIN_BASE_URL", &base)
        .output()
        .expect("running b10x-spindle");
    assert_exit(&output, 1);
    assert!(stderr(&output).contains("mirror.test"), "{}", text(&output));
    assert_nothing_cached(&bench);

    let output = bench
        .command(&["toolchain", "install", "0.30.0"])
        .env(
            "SPINDLE_TOOLCHAIN_BASE_URL",
            format!("file://localhost{}", bench.releases.display()),
        )
        .output()
        .expect("running b10x-spindle");
    assert_exit(&output, 0);
}
