//! `b10x-spindle toolchain` (`story:toolchain-install`): install a released `b10x-spindle` into a
//! cache, list the cached releases, and name the release a project pins.
//!
//! A release is `X.Y.Z`, its assets as `.github/workflows/release.yml` publishes them: the archive
//! `b10x-spindle-X.Y.Z-<target>.tar.gz` holding `b10x-spindle-X.Y.Z-<target>/b10x-spindle`,
//! `SHA256SUMS` in `sha256sum` format, and from 0.29.0 each asset's cosign bundle
//! `<asset>.sigstore.json`. An install checks the archive against `SHA256SUMS` always, and against
//! its bundle and `SHA256SUMS` against its own with the external `cosign` wherever the release
//! signs; a release before 0.29.0 that signs nothing is cached with an `unsigned` marker and
//! named so, and the install exits 2.

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use http_body_util::{BodyExt, Empty, Limited};
use hyper::body::Bytes;
use hyper::header::{ACCEPT, HOST, LOCATION, USER_AGENT};
use hyper::{Request, Uri};
use hyper_util::rt::TokioIo;
use rustls::pki_types::ServerName;
use spindle_cli::cli::{Release, ToolchainCommand};

use crate::calls;

/// Replaces the cache directory, when absolute.
const CACHE: &str = "SPINDLE_TOOLCHAIN_DIR";
/// Replaces the release download base: `https://`, `file://` or a directory.
const BASE_URL: &str = "SPINDLE_TOOLCHAIN_BASE_URL";
const DEFAULT_BASE_URL: &str = "https://github.com/beyond10x/spindle/releases/download";
/// The pin file, the nearest one at or above the working directory.
const PIN_FILE: &str = "spindle-toolchain.toml";
const PIN_FORMAT: &str = "spindle-toolchain/1";
/// The target this binary was built for, as the release names its archives (`build.rs`).
const TARGET: &str = env!("SPINDLE_TARGET");
/// The first release whose every asset carries a cosign bundle.
const FIRST_SIGNED: Release = Release(0, 29, 0);
/// The OIDC issuer of the release workflow's signing certificate.
const ISSUER: &str = "https://token.actions.githubusercontent.com";
const BINARY: &str = "b10x-spindle";
/// Beside a cached binary whose release signs nothing: the line its install printed.
const UNSIGNED: &str = "unsigned";
const SUMS: &str = "SHA256SUMS";
/// The exit status of an install that cached a release with no signature.
const UNSIGNED_EXIT: u8 = 2;
/// A released archive is tens of megabytes; this bounds a hostile or broken source.
const DOWNLOAD_LIMIT: usize = 1 << 30;
const REDIRECTS: usize = 10;
/// How long one asset's download, its redirects included, may take.
const DOWNLOAD_TIME: Duration = Duration::from_secs(600);

/// `b10x-spindle toolchain …`.
pub(crate) fn run(command: &ToolchainCommand) -> Result<ExitCode> {
    match command {
        ToolchainCommand::Install { version } => install(argument(version.as_deref())?),
        ToolchainCommand::List => list(),
        ToolchainCommand::Which { version } => which(argument(version.as_deref())?),
    }
}

/// Whether the command line names `toolchain`: `Cli` has no flag before its command but `--help`
/// and `--version`, so it is the first argument.
pub(crate) fn named() -> bool {
    std::env::args_os()
        .nth(1)
        .is_some_and(|word| word == "toolchain")
}

/// The `VERSION` argument, read here rather than by clap: clap refuses a value with exit 2, which
/// `install` answers for a release cached without a signature, so a malformed one exits 1 as the
/// same text in a pin file does.
fn argument(version: Option<&str>) -> Result<Option<Release>> {
    version
        .map(|text| {
            text.parse()
                .map_err(|error: String| anyhow!("VERSION {error}"))
        })
        .transpose()
}

/// This binary's own release.
fn this() -> Release {
    env!("CARGO_PKG_VERSION")
        .parse()
        .expect("the package version is X.Y.Z")
}

/// Why a release is the one named here.
enum Reason {
    Argument,
    Pinned(PathBuf),
    This,
}

impl std::fmt::Display for Reason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Argument => f.write_str("the argument"),
            Self::Pinned(file) => write!(f, "pinned in {}", file.display()),
            Self::This => f.write_str("this b10x-spindle"),
        }
    }
}

/// The release `version` names, else the nearest pin's, else this binary's.
fn choose(version: Option<Release>) -> Result<(Release, Reason)> {
    if let Some(version) = version {
        return Ok((version, Reason::Argument));
    }
    let from = std::env::current_dir().context("reading the working directory")?;
    match from
        .ancestors()
        .map(|directory| directory.join(PIN_FILE))
        .find(|file| file.is_file())
    {
        Some(file) => Ok((read_pin(&file)?, Reason::Pinned(file))),
        None => Ok((this(), Reason::This)),
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Pin {
    format: String,
    version: String,
}

fn read_pin(file: &Path) -> Result<Release> {
    let text = fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    let pin: Pin = toml::from_str(&text).with_context(|| {
        format!(
            "{} is not a {PIN_FORMAT} document (format = \"{PIN_FORMAT}\", version = \"X.Y.Z\")",
            file.display()
        )
    })?;
    if pin.format != PIN_FORMAT {
        bail!(
            "{} has format {:?}; this b10x-spindle reads {PIN_FORMAT}",
            file.display(),
            pin.format
        );
    }
    pin.version.parse().map_err(|error: String| {
        anyhow!("{} pins version {:?}: {error}", file.display(), pin.version)
    })
}

/// The cache directory: `SPINDLE_TOOLCHAIN_DIR`, else `$XDG_CACHE_HOME/b10x-spindle/toolchains`,
/// else `$HOME/.cache/b10x-spindle/toolchains`, each only when absolute: a relative one would
/// give each directory of a project its own cache, so it counts as unset.
fn cache_root() -> Result<PathBuf> {
    let absolute = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    if let Some(directory) = absolute(CACHE) {
        return Ok(directory);
    }
    let cache = absolute("XDG_CACHE_HOME")
        .or_else(|| absolute("HOME").map(|home| home.join(".cache")))
        .with_context(|| {
            format!("none of {CACHE}, XDG_CACHE_HOME and HOME is an absolute path; set {CACHE}")
        })?;
    Ok(cache.join("b10x-spindle").join("toolchains"))
}

/// A cache entry counts only when its binary is a nonempty executable file; anything else, a
/// crash's leftovers among them, is not cached and is replaced by an install.
fn usable(binary: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    fs::metadata(binary).is_ok_and(|metadata| {
        metadata.is_file() && metadata.len() > 0 && metadata.permissions().mode() & 0o111 != 0
    })
}

/// The line a cached release without a signature was installed with; `None` for a signed one.
fn unsigned_note(entry: &Path) -> Option<String> {
    fs::read_to_string(entry.join(UNSIGNED))
        .ok()
        .map(|note| note.trim().to_owned())
}

/// Cached releases, oldest first, each with its binary and whether it is unsigned.
fn cached(root: &Path) -> Vec<(Release, PathBuf, bool)> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut releases: Vec<_> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let release: Release = entry.file_name().to_str()?.parse().ok()?;
            let binary = entry.path().join(BINARY);
            usable(&binary).then(|| {
                let unsigned = entry.path().join(UNSIGNED).exists();
                (release, binary, unsigned)
            })
        })
        .collect();
    releases.sort_by_key(|(release, _, _)| *release);
    releases
}

fn list() -> Result<ExitCode> {
    let root = cache_root()?;
    let releases = cached(&root);
    if releases.is_empty() {
        eprintln!("no release is cached in {}", root.display());
    }
    for (release, binary, unsigned) in releases {
        if unsigned {
            println!("{release}\t{}\t{UNSIGNED}", binary.display());
        } else {
            println!("{release}\t{}", binary.display());
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn which(version: Option<Release>) -> Result<ExitCode> {
    let (release, reason) = choose(version)?;
    let entry = cache_root()?.join(release.to_string());
    let binary = entry.join(BINARY);
    let state = match (usable(&binary), unsigned_note(&entry)) {
        (false, _) => "not cached",
        (true, None) => "cached",
        (true, Some(_)) => "cached, unsigned",
    };
    println!("b10x-spindle {release}");
    println!("reason: {reason}");
    println!("binary: {} ({state})", binary.display());
    Ok(ExitCode::SUCCESS)
}

fn install(version: Option<Release>) -> Result<ExitCode> {
    let (release, reason) = choose(version)?;
    if let Reason::This = reason {
        bail!(
            "name the release to install: no {PIN_FILE} in {} or a directory above it pins one",
            std::env::current_dir()
                .map(|from| from.display().to_string())
                .unwrap_or_else(|_| "the working directory".to_owned())
        );
    }
    let root = cache_root()?;
    let entry = root.join(release.to_string());
    let binary = entry.join(BINARY);
    if usable(&binary) {
        println!(
            "b10x-spindle {release} is already cached at {}",
            binary.display()
        );
        return Ok(match unsigned_note(&entry) {
            Some(note) => {
                eprintln!("{note}");
                ExitCode::from(UNSIGNED_EXIT)
            }
            None => ExitCode::SUCCESS,
        });
    }
    let source = Source::from_environment()?;
    let unsigned = fetch_and_cache(&source, &root, release)?;
    match unsigned {
        Some(note) => {
            eprintln!("{note}");
            println!(
                "installed b10x-spindle {release} at {} ({UNSIGNED})",
                binary.display()
            );
            Ok(ExitCode::from(UNSIGNED_EXIT))
        }
        None => {
            println!("installed b10x-spindle {release} at {}", binary.display());
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// A directory inside the cache an install is assembled in, removed unless it was moved into
/// place.
struct Staging(PathBuf);

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Fetches, checks and caches `release`; `Some` with the line naming the missing signature where
/// the release signs nothing.
fn fetch_and_cache(source: &Source, root: &Path, release: Release) -> Result<Option<String>> {
    let package = format!("b10x-spindle-{release}-{TARGET}");
    let archive_name = format!("{package}.tar.gz");
    let sums = source.fetch(release, SUMS)?.with_context(|| {
        format!(
            "b10x-spindle {release} is not released at {}: it has no {SUMS}",
            source.base
        )
    })?;
    let stated = std::str::from_utf8(&sums)
        .ok()
        .and_then(|sums| stated_digest(sums, &archive_name))
        .with_context(|| {
            format!(
                "b10x-spindle {release} publishes no archive for {TARGET}: its {SUMS} lists no \
                 {archive_name}"
            )
        })?;
    let archive = source.fetch(release, &archive_name)?.with_context(|| {
        format!("b10x-spindle {release} lists {archive_name} in {SUMS} but publishes no such asset")
    })?;
    let actual = sha256_hex(&archive);
    if actual != stated {
        bail!("refused {archive_name}: its SHA-256 is {actual}, and {SUMS} states {stated}");
    }
    let sums_bundle = source.fetch(release, &bundle_name(SUMS))?;
    let archive_bundle = source.fetch(release, &bundle_name(&archive_name))?;
    let signed = release >= FIRST_SIGNED || sums_bundle.is_some() || archive_bundle.is_some();
    let binary = extract(&archive, &format!("{package}/{BINARY}"))
        .with_context(|| format!("reading {archive_name}"))?;

    fs::create_dir_all(root).with_context(|| format!("creating {}", root.display()))?;
    let staging = Staging(root.join(format!(".{release}.partial-{}", std::process::id())));
    if staging.0.exists() {
        fs::remove_dir_all(&staging.0)
            .with_context(|| format!("clearing {}", staging.0.display()))?;
    }
    fs::create_dir(&staging.0).with_context(|| format!("creating {}", staging.0.display()))?;
    let unsigned = if signed {
        let assets = [
            (archive_name.as_str(), &archive, archive_bundle),
            (SUMS, &sums, sums_bundle),
        ];
        let missing: Vec<String> = assets
            .iter()
            .filter(|(_, _, bundle)| bundle.is_none())
            .map(|(asset, _, _)| bundle_name(asset))
            .collect();
        if !missing.is_empty() {
            bail!(
                "refused b10x-spindle {release}: {} missing, so it carries no signature for \
                 every asset; b10x-spindle {FIRST_SIGNED} and later, and any release that signs \
                 an asset, sign every asset",
                match missing.as_slice() {
                    [one] => format!("{one} is"),
                    more => format!("{} are", more.join(" and ")),
                }
            );
        }
        let checked = staging.0.join("checked");
        fs::create_dir(&checked).with_context(|| format!("creating {}", checked.display()))?;
        for (asset, bytes, bundle) in &assets {
            write(&checked.join(asset), bytes)?;
            if let Some(bundle) = bundle {
                write(&checked.join(bundle_name(asset)), bundle)?;
            }
        }
        for asset in [SUMS, archive_name.as_str()] {
            verify(&checked, asset, release)?;
        }
        fs::remove_dir_all(&checked).with_context(|| format!("removing {}", checked.display()))?;
        None
    } else {
        let note = format!(
            "warning: {} is missing: b10x-spindle {release} predates {FIRST_SIGNED}, the first \
             release that signs its assets, so {archive_name} is checked against {SUMS} only",
            bundle_name(&archive_name)
        );
        write(&staging.0.join(UNSIGNED), format!("{note}\n").as_bytes())?;
        Some(note)
    };
    let staged = staging.0.join(BINARY);
    write(&staged, &binary)?;
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&staged, fs::Permissions::from_mode(0o755))
            .with_context(|| format!("making {} executable", staged.display()))?;
    }
    let destination = root.join(release.to_string());
    if destination.exists() && !usable(&destination.join(BINARY)) {
        // Moved aside rather than deleted in place: a rename is atomic, so an entry another
        // process completed meanwhile is recognised and put back.
        let stale = root.join(format!(".{release}.stale-{}", std::process::id()));
        if fs::rename(&destination, &stale).is_ok() {
            if usable(&stale.join(BINARY)) {
                fs::rename(&stale, &destination).ok();
            }
            fs::remove_dir_all(&stale).ok();
        }
    }
    if let Err(error) = fs::rename(&staging.0, &destination) {
        // Another process installing the same release at the same time is not a failure.
        if !usable(&destination.join(BINARY)) {
            return Err(error).with_context(|| format!("moving into {}", destination.display()));
        }
    }
    Ok(unsigned)
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(path, bytes).with_context(|| format!("writing {}", path.display()))
}

fn bundle_name(asset: &str) -> String {
    format!("{asset}.sigstore.json")
}

/// The identity the release workflow signs `release` with: at its tag, or at `main` for an asset
/// a backfill added.
fn identity(release: Release) -> String {
    let tag = release.to_string().replace('.', "\\.");
    format!(
        "^https://github\\.com/beyond10x/spindle/\\.github/workflows/release\\.yml@refs/\
         (tags/{tag}|heads/main)$"
    )
}

/// `cosign verify-blob` of `asset` in `directory` against its bundle beside it.
fn verify(directory: &Path, asset: &str, release: Release) -> Result<()> {
    let output = std::process::Command::new("cosign")
        .arg("verify-blob")
        .arg("--bundle")
        .arg(directory.join(bundle_name(asset)))
        .arg("--certificate-identity-regexp")
        .arg(identity(release))
        .arg("--certificate-oidc-issuer")
        .arg(ISSUER)
        .arg(directory.join(asset))
        .output();
    let output = match output {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => bail!(
            "refused b10x-spindle {release}: it is signed, and no cosign is on PATH to verify \
             {asset} against {}; install cosign and run again",
            bundle_name(asset)
        ),
        Err(error) => {
            return Err(error).with_context(|| format!("running cosign to verify {asset}"));
        }
    };
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        let said = said.lines().rev().find(|line| !line.trim().is_empty());
        bail!(
            "refused {asset}: cosign verify-blob does not verify it against {} as signed by \
             the release workflow of b10x-spindle {release}{}",
            bundle_name(asset),
            said.map(|line| format!(" ({})", line.trim()))
                .unwrap_or_default()
        );
    }
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    ess_conformance::known_failures::sha256(bytes)
        .trim_start_matches("sha256:")
        .to_owned()
}

/// The digest `sha256sum` output states for `name`, lowercased.
fn stated_digest(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (digest, file) = line.split_once(char::is_whitespace)?;
        let file = file.trim_start();
        let file = file.strip_prefix('*').unwrap_or(file);
        (file == name && digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| digest.to_ascii_lowercase())
    })
}

/// The one regular file at `member` in a gzipped tar archive.
fn extract(archive: &[u8], member: &str) -> Result<Vec<u8>> {
    let mut entries = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    for entry in entries.entries().context("reading the archive")? {
        let entry = entry.context("reading the archive")?;
        if entry.header().entry_type().is_file()
            && entry.path().context("reading the archive")?.as_ref() == Path::new(member)
        {
            let mut bytes = Vec::new();
            entry
                .take(DOWNLOAD_LIMIT as u64)
                .read_to_end(&mut bytes)
                .context("reading the archive")?;
            return Ok(bytes);
        }
    }
    bail!("the archive holds no {member}")
}

/// Where release assets are read from.
struct Source {
    /// As configured, for messages.
    base: String,
    kind: SourceKind,
}

enum SourceKind {
    Https,
    Directory(PathBuf),
}

impl Source {
    /// `SPINDLE_TOOLCHAIN_BASE_URL`, else the release page: `https://`, `file://` or a plain
    /// path; any other scheme, plain `http://` among them, is refused.
    fn from_environment() -> Result<Self> {
        let base = std::env::var(BASE_URL)
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_owned());
        let trimmed = base.trim_end_matches('/').to_owned();
        let file = trimmed
            .get(..5)
            .filter(|scheme| scheme.eq_ignore_ascii_case("file:"))
            .map(|_| &trimmed[5..]);
        let kind = if let Some(rest) = file {
            // `file://<host>/<path>`, or `file:/<path>` with no authority (RFC 8089 2); the
            // slashes `trimmed` lost leave `file:` alone for the root.
            match rest.strip_prefix("//") {
                Some(rest) => SourceKind::Directory(file_path(&base, rest)?),
                None if rest.is_empty() => SourceKind::Directory(PathBuf::from("/")),
                None if rest.starts_with('/') => SourceKind::Directory(file_path(&base, rest)?),
                None => bail!(
                    "{BASE_URL}={base} is refused: a file: URL names an absolute path, \
                     file:///<path> or file:/<path>"
                ),
            }
        } else if trimmed
            .get(..8)
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://"))
        {
            SourceKind::Https
        } else if trimmed.contains("://") {
            bail!(
                "{BASE_URL}={base} is refused: a release is fetched over https:// or read from a \
                 file:// URL or a directory, never over plain http"
            );
        } else {
            SourceKind::Directory(PathBuf::from(&trimmed))
        };
        Ok(Self {
            base: trimmed,
            kind,
        })
    }

    /// One asset of `release`; `None` where the source does not have it.
    fn fetch(&self, release: Release, name: &str) -> Result<Option<Vec<u8>>> {
        match &self.kind {
            SourceKind::Directory(directory) => {
                let path = directory.join(release.to_string()).join(name);
                match fs::read(&path) {
                    Ok(bytes) => Ok(Some(bytes)),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
                    Err(error) => Err(error).with_context(|| format!("reading {}", path.display())),
                }
            }
            SourceKind::Https => https::get(&format!("{}/{release}/{name}", self.base)),
        }
    }
}

/// The directory a `file://` URL names, `rest` being what follows `file://` (RFC 8089): its host
/// empty or `localhost`, any other refused; its path percent-decoded (RFC 3986 2.1).
fn file_path(base: &str, rest: &str) -> Result<PathBuf> {
    use std::os::unix::ffi::OsStringExt as _;
    let (host, path) = match rest.find('/') {
        Some(at) => rest.split_at(at),
        None => (rest, "/"),
    };
    if !(host.is_empty() || host.eq_ignore_ascii_case("localhost")) {
        bail!(
            "{BASE_URL}={base} names the host {host}: a file:// URL is read on this host, so its \
             host is empty or localhost"
        );
    }
    Ok(PathBuf::from(std::ffi::OsString::from_vec(percent_decode(
        path,
    ))))
}

/// `text` with each `%` and two hexadecimal digits replaced by the byte they name; any other `%`
/// is kept as it is.
fn percent_decode(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = bytes
            .get(at + 1..at + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .filter(|pair| pair.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (bytes[at], hex) {
            (b'%', Some(byte)) => {
                decoded.push(byte);
                at += 3;
            }
            (byte, _) => {
                decoded.push(byte);
                at += 1;
            }
        }
    }
    decoded
}

/// `reference`, a redirect's `Location`, resolved against the absolute URL `base` (RFC 3986 5.2):
/// a URL with a scheme, a network-path reference `//host/path` on `base`'s scheme, an absolute
/// path on `base`'s authority, and a relative path merged with `base`'s directory; in each the
/// dot segments of the path are removed (5.2.2, 5.2.4). The fragment is dropped: it is never
/// sent.
fn resolve(base: &str, reference: &str) -> String {
    let reference = reference.split('#').next().unwrap_or_default();
    if has_scheme(reference) {
        return normalise(reference);
    }
    let (scheme, rest) = base.split_once("://").unwrap_or(("https", base));
    if let Some(network) = reference.strip_prefix("//") {
        return normalise(&format!("{scheme}://{network}"));
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let tail = tail.split('#').next().unwrap_or_default();
    let (base_path, base_query) = match tail.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (tail, None),
    };
    let (path, query) = if reference.is_empty() {
        (base_path.to_owned(), base_query)
    } else if let Some(query) = reference.strip_prefix('?') {
        (base_path.to_owned(), Some(query))
    } else {
        let (path, query) = match reference.split_once('?') {
            Some((path, query)) => (path, Some(query)),
            None => (reference, None),
        };
        let merged = if path.starts_with('/') {
            path.to_owned()
        } else if base_path.is_empty() {
            format!("/{path}")
        } else {
            let directory = &base_path[..base_path.rfind('/').map_or(0, |at| at + 1)];
            format!("{directory}{path}")
        };
        (remove_dot_segments(&merged), query)
    };
    let query = query.map(|query| format!("?{query}")).unwrap_or_default();
    format!("{scheme}://{authority}{path}{query}")
}

/// `url`, `scheme://authority/path?query`, with the dot segments of its path removed and its
/// fragment dropped; a URL without `://` or without a path is returned as it is.
fn normalise(url: &str) -> String {
    let url = url.split('#').next().unwrap_or_default();
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let (path, query) = match tail.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (tail, None),
    };
    if path.is_empty() {
        return url.to_owned();
    }
    let query = query.map(|query| format!("?{query}")).unwrap_or_default();
    format!("{scheme}://{authority}{}{query}", remove_dot_segments(path))
}

/// Whether `reference` begins with a scheme, `ALPHA *( ALPHA / DIGIT / "+" / "-" / "." ) ":"`.
fn has_scheme(reference: &str) -> bool {
    let Some(colon) = reference.find(':') else {
        return false;
    };
    let scheme = &reference[..colon];
    scheme
        .bytes()
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic())
        && scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

/// An absolute path without its `.` and `..` segments (RFC 3986 5.2.4).
fn remove_dot_segments(path: &str) -> String {
    let segments: Vec<&str> = path.split('/').collect();
    let last = segments.len() - 1;
    let mut kept: Vec<&str> = Vec::new();
    for (at, segment) in segments.iter().enumerate() {
        match *segment {
            "." => {}
            ".." => {
                if kept.len() > 1 {
                    kept.pop();
                }
            }
            other => kept.push(other),
        }
        if at == last && matches!(*segment, "." | "..") {
            kept.push("");
        }
    }
    let joined = kept.join("/");
    if joined.starts_with('/') {
        joined
    } else {
        format!("/{joined}")
    }
}

/// A GET over verified TLS on the hyper and rustls client of [`calls`], following redirects over
/// `https://` only.
mod https {
    use super::{
        ACCEPT, BodyExt, Bytes, Context, DOWNLOAD_LIMIT, DOWNLOAD_TIME, Empty, HOST, LOCATION,
        Limited, REDIRECTS, Request, Result, ServerName, TokioIo, USER_AGENT, Uri, anyhow, bail,
        calls,
    };

    /// The body at `url`; `None` where it answers 404.
    pub(super) fn get(url: &str) -> Result<Option<Vec<u8>>> {
        let roots = calls::platform_roots();
        if roots.is_empty() {
            bail!("downloading {url}: no trust root of the platform could be read");
        }
        let tls = tokio_rustls::TlsConnector::from(calls::client(roots)?);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .build()
            .context("starting the runtime a download runs on")?;
        runtime
            .block_on(async { tokio::time::timeout(DOWNLOAD_TIME, follow(url, &tls)).await })
            .map_err(|_| {
                anyhow!(
                    "downloading {url}: not done within {} s",
                    DOWNLOAD_TIME.as_secs()
                )
            })?
    }

    async fn follow(url: &str, tls: &tokio_rustls::TlsConnector) -> Result<Option<Vec<u8>>> {
        // The configured base too is requested with its dot segments removed.
        let mut current = super::normalise(url);
        for _ in 0..=REDIRECTS {
            let uri: Uri = current
                .parse()
                .with_context(|| format!("downloading {url}: {current} is not a URL"))?;
            if !uri
                .scheme_str()
                .is_some_and(|scheme| scheme.eq_ignore_ascii_case("https"))
            {
                bail!("downloading {url}: redirected to {current}, which is not https://");
            }
            let (status, location, body) = once(&uri, tls)
                .await
                .with_context(|| format!("downloading {current}"))?;
            match status {
                200 => return Ok(Some(body.to_vec())),
                404 => return Ok(None),
                301 | 302 | 303 | 307 | 308 => {
                    let location = location.with_context(|| {
                        format!("downloading {current}: answered {status} with no Location")
                    })?;
                    // The https check at the top of the loop applies to the resolved URL.
                    current = super::resolve(&current, &location);
                }
                other => bail!("downloading {current}: answered {other}"),
            }
        }
        bail!("downloading {url}: more than {REDIRECTS} redirects")
    }

    /// One GET on its own connection: the status, the `Location` and, for a 200, the body.
    async fn once(
        uri: &Uri,
        tls: &tokio_rustls::TlsConnector,
    ) -> Result<(u16, Option<String>, Bytes)> {
        let authority = uri.authority().context("the URL names no host")?;
        if authority.as_str().contains('@') {
            bail!("the URL carries userinfo");
        }
        let bare = authority
            .host()
            .trim_start_matches('[')
            .trim_end_matches(']');
        let server = ServerName::try_from(bare.to_owned())
            .map_err(|_| anyhow!("{bare} is not a name a certificate can carry"))?;
        let address = format!(
            "{}:{}",
            authority.host(),
            authority.port_u16().unwrap_or(443)
        );
        let stream = tokio::net::TcpStream::connect(&address)
            .await
            .with_context(|| format!("connecting to {address}"))?;
        let stream = tls
            .connect(server, stream)
            .await
            .with_context(|| format!("TLS with {address}"))?;
        let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
            .await
            .context("HTTP with the server")?;
        let connection = tokio::spawn(connection);
        let target = uri.path_and_query().map_or("/", |path| path.as_str());
        let request = Request::builder()
            .uri(target)
            .header(HOST, authority.as_str())
            .header(
                USER_AGENT,
                concat!("b10x-spindle/", env!("CARGO_PKG_VERSION")),
            )
            .header(ACCEPT, "application/octet-stream")
            .body(Empty::<Bytes>::new())
            .context("building the request")?;
        let response = sender
            .send_request(request)
            .await
            .context("sending the request")?;
        let status = response.status().as_u16();
        let location = response
            .headers()
            .get(LOCATION)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        if status != 200 {
            drop(response);
            connection.abort();
            return Ok((status, location, Bytes::new()));
        }
        let body = Limited::new(response.into_body(), DOWNLOAD_LIMIT)
            .collect()
            .await
            .map_err(|error| anyhow!("reading the body: {error}"))?
            .to_bytes();
        Ok((status, location, body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256sums_is_read_as_sha256sum_writes_it() {
        let digest = "a".repeat(64);
        let sums = format!(
            "{}  other.tar.gz\n{digest}  b10x-spindle-1.2.3-x.tar.gz\n{} *binary.tar.gz\n",
            "b".repeat(64),
            "C".repeat(64)
        );
        assert_eq!(
            stated_digest(&sums, "b10x-spindle-1.2.3-x.tar.gz"),
            Some(digest)
        );
        assert_eq!(stated_digest(&sums, "binary.tar.gz"), Some("c".repeat(64)));
        assert_eq!(stated_digest(&sums, "missing.tar.gz"), None);
        assert_eq!(stated_digest("xyz  short.tar.gz\n", "short.tar.gz"), None);
    }

    #[test]
    fn the_identity_matches_the_tag_and_main_only() {
        assert_eq!(
            identity(Release(0, 30, 0)),
            "^https://github\\.com/beyond10x/spindle/\\.github/workflows/release\\.yml@refs/\
             (tags/0\\.30\\.0|heads/main)$"
        );
    }

    #[test]
    fn a_location_resolves_as_rfc_3986_says() {
        let base = "https://origin.test/releases/0.30.0/a.tar.gz?x=1";
        for (reference, resolved) in [
            ("https://cdn.test/blob?sig=2", "https://cdn.test/blob?sig=2"),
            ("http://cdn.test/blob", "http://cdn.test/blob"),
            ("//cdn.test:8443/blob", "https://cdn.test:8443/blob"),
            ("/blobs/a.tar.gz", "https://origin.test/blobs/a.tar.gz"),
            ("b.tar.gz", "https://origin.test/releases/0.30.0/b.tar.gz"),
            (
                "../0.29.0/b.tar.gz",
                "https://origin.test/releases/0.29.0/b.tar.gz",
            ),
            ("./b?y=2#frag", "https://origin.test/releases/0.30.0/b?y=2"),
            ("/a/./b/../../../c", "https://origin.test/c"),
            ("?y=2", "https://origin.test/releases/0.30.0/a.tar.gz?y=2"),
            ("", "https://origin.test/releases/0.30.0/a.tar.gz?x=1"),
            (
                "https://cdn.test/x/./../blob?a=../b",
                "https://cdn.test/blob?a=../b",
            ),
            ("//cdn.test/x/../y/./blob", "https://cdn.test/y/blob"),
            ("https://cdn.test/..", "https://cdn.test/"),
            ("https://cdn.test", "https://cdn.test"),
        ] {
            assert_eq!(resolve(base, reference), resolved, "{reference}");
        }
        assert_eq!(
            normalise("https://origin.test/a/../releases/./0.30.0/SHA256SUMS#f"),
            "https://origin.test/releases/0.30.0/SHA256SUMS"
        );
        assert_eq!(resolve("https://origin.test", "b"), "https://origin.test/b");
    }

    #[test]
    fn a_file_url_names_a_local_directory_percent_decoded() {
        let base = "file://…";
        for (rest, path) in [
            ("/srv/release%20mirror", "/srv/release mirror"),
            ("localhost/srv/r", "/srv/r"),
            ("LOCALHOST/srv/r", "/srv/r"),
            ("/srv/100%", "/srv/100%"),
            ("/srv/%zz%2", "/srv/%zz%2"),
            ("/srv/%C3%A9", "/srv/é"),
        ] {
            assert_eq!(
                file_path(base, rest).expect("a local file URL"),
                PathBuf::from(path),
                "{rest}"
            );
        }
        let refused = file_path(base, "mirror.test/srv/r").expect_err("another host");
        assert!(refused.to_string().contains("mirror.test"), "{refused}");
    }
}
