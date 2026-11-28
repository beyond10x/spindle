//! Adversary cases for `story:toolchain-install` (wave 36, unit 2): `toolchain install` against a
//! recorded release directory, a stub `cosign` on a private `PATH`, and, for the `https://` source,
//! TLS release servers on 127.0.0.1 this file runs, their CA trusted through `SSL_CERT_FILE`
//! (read by `rustls-native-certs`). No case reaches the network; every wait is bounded well below
//! the runner's 60 s.

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write as _};
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

const TARGET: &str = env!("SPINDLE_TARGET");
const ANSWER: Duration = Duration::from_secs(10);

fn archive_name(version: &str) -> String {
    format!("b10x-spindle-{version}-{TARGET}.tar.gz")
}

fn binary_bytes(version: &str) -> Vec<u8> {
    format!("#!/bin/sh\necho 'b10x-spindle {version}'\n").into_bytes()
}

fn sha256_hex(bytes: &[u8]) -> String {
    ess_conformance::known_failures::sha256(bytes)
        .trim_start_matches("sha256:")
        .to_owned()
}

/// The gzipped tar archive a release publishes: `b10x-spindle-<v>-<target>/b10x-spindle`.
fn archive(version: &str) -> Vec<u8> {
    let package = archive_name(version);
    let package = package.trim_end_matches(".tar.gz");
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    let bytes = binary_bytes(version);
    let mut header = tar::Header::new_gnu();
    header.set_size(bytes.len() as u64);
    header.set_mode(0o755);
    header.set_cksum();
    builder
        .append_data(
            &mut header,
            format!("{package}/b10x-spindle"),
            bytes.as_slice(),
        )
        .expect("appending the binary");
    builder
        .into_inner()
        .expect("the tar stream")
        .finish()
        .expect("the gzip stream")
}

/// A private release directory, cache, `PATH` (with a stub `cosign` that verifies everything)
/// and working directory.
struct Bench {
    _dir: tempfile::TempDir,
    root: PathBuf,
    releases: PathBuf,
    cache: PathBuf,
    bin: PathBuf,
    work: PathBuf,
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
            root,
            _dir: dir,
        };
        for directory in [&bench.releases, &bench.bin, &bench.work] {
            fs::create_dir_all(directory).expect("a bench directory");
        }
        let cosign = bench.bin.join("cosign");
        fs::write(&cosign, "#!/bin/sh\nexit 0\n").expect("the stub cosign");
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&cosign, fs::Permissions::from_mode(0o755)).expect("chmod");
        bench
    }

    /// Publishes `version` into `releases`: its archive, `SHA256SUMS` and a bundle beside each.
    fn publish_into(releases: &Path, version: &str) {
        let directory = releases.join(version);
        fs::create_dir_all(&directory).expect("the release directory");
        let name = archive_name(version);
        let bytes = archive(version);
        fs::write(directory.join(&name), &bytes).expect("writing the archive");
        fs::write(
            directory.join("SHA256SUMS"),
            format!("{}  {name}\n", sha256_hex(&bytes)),
        )
        .expect("writing SHA256SUMS");
        for asset in [name.as_str(), "SHA256SUMS"] {
            fs::write(directory.join(format!("{asset}.sigstore.json")), "{}\n")
                .expect("writing a bundle");
        }
    }

    fn publish(&self, version: &str) {
        Self::publish_into(&self.releases, version);
    }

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

    fn cached(&self, version: &str) -> PathBuf {
        self.cache.join(version).join("b10x-spindle")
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

fn run(command: &mut Command) -> Output {
    command.output().expect("running b10x-spindle")
}

/// A test CA and a certificate it issued for 127.0.0.1.
struct Authority {
    ca: String,
    certificate: CertificateDer<'static>,
    key: PrivatePkcs8KeyDer<'static>,
}

impl Authority {
    fn generate() -> Self {
        let ca_key = rcgen::KeyPair::generate().expect("a CA key");
        let mut ca = rcgen::CertificateParams::new(Vec::<String>::new()).expect("CA parameters");
        ca.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        ca.key_usages = vec![
            rcgen::KeyUsagePurpose::KeyCertSign,
            rcgen::KeyUsagePurpose::CrlSign,
        ];
        ca.distinguished_name
            .push(rcgen::DnType::CommonName, "toolchain test CA");
        let ca = rcgen::CertifiedIssuer::self_signed(ca, ca_key).expect("the CA signs itself");
        let key = rcgen::KeyPair::generate().expect("a server key");
        let mut server =
            rcgen::CertificateParams::new(vec!["127.0.0.1".to_owned()]).expect("server parameters");
        server.extended_key_usages = vec![rcgen::ExtendedKeyUsagePurpose::ServerAuth];
        let certificate = server
            .signed_by(&key, &*ca)
            .expect("the CA issues the server certificate");
        Self {
            ca: ca.pem(),
            certificate: certificate.der().clone(),
            key: PrivatePkcs8KeyDer::from(key.serialize_der()),
        }
    }
}

/// What a release server answers for one path.
#[derive(Clone)]
enum Answer {
    File(PathBuf),
    Redirect(String),
}

/// A TLS server on 127.0.0.1: a path in `routes` answered as it says, `/releases/<rest>` from the
/// file `<files>/<rest>`, anything else 404. It records every request line it decrypts.
struct Server {
    address: SocketAddr,
    routes: Arc<Mutex<HashMap<String, Answer>>>,
    requested: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn start(authority: &Authority, files: Option<PathBuf>) -> Self {
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .expect("the default protocol versions")
        .with_no_client_auth()
        .with_single_cert(
            vec![authority.certificate.clone()],
            PrivateKeyDer::Pkcs8(authority.key.clone_key()),
        )
        .expect("the server certificate and key");
        let config = Arc::new(config);
        let listener = TcpListener::bind("127.0.0.1:0").expect("the server binds");
        let address = listener.local_addr().expect("the server has an address");
        let routes: Arc<Mutex<HashMap<String, Answer>>> = Arc::default();
        let requested: Arc<Mutex<Vec<String>>> = Arc::default();
        let (served, recorded) = (Arc::clone(&routes), Arc::clone(&requested));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                let config = Arc::clone(&config);
                let routes = Arc::clone(&served);
                let recorded = Arc::clone(&recorded);
                let files = files.clone();
                std::thread::spawn(move || {
                    let _ = stream.set_read_timeout(Some(ANSWER));
                    let Ok(connection) = rustls::ServerConnection::new(config) else {
                        return;
                    };
                    let tls = rustls::StreamOwned::new(connection, stream);
                    answer(tls, &routes, files.as_deref(), &recorded);
                });
            }
        });
        Self {
            address,
            routes,
            requested,
        }
    }

    fn route(&self, path: &str, answer: Answer) {
        self.routes
            .lock()
            .expect("the routes")
            .insert(path.to_owned(), answer);
    }

    fn requested(&self) -> Vec<String> {
        self.requested.lock().expect("the record").clone()
    }
}

fn answer(
    tls: rustls::StreamOwned<rustls::ServerConnection, std::net::TcpStream>,
    routes: &Mutex<HashMap<String, Answer>>,
    files: Option<&Path>,
    recorded: &Mutex<Vec<String>>,
) {
    let mut reader = BufReader::new(tls);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() || line.is_empty() {
        return;
    }
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).is_err() {
            return;
        }
        if header.trim_end().is_empty() {
            break;
        }
    }
    let line = line.trim_end().to_owned();
    recorded.lock().expect("the record").push(line.clone());
    let path = line.split(' ').nth(1).unwrap_or("/").to_owned();
    let found = routes.lock().expect("the routes").get(&path).cloned();
    let found = found.or_else(|| {
        let rest = path.strip_prefix("/releases/")?;
        Some(Answer::File(files?.join(rest)))
    });
    let mut tls = reader.into_inner();
    let _ = match found {
        Some(Answer::Redirect(location)) => write!(
            tls,
            "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        ),
        Some(Answer::File(file)) if file.is_file() => {
            let body = fs::read(&file).expect("a served file");
            write!(
                tls,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .and_then(|()| tls.write_all(&body))
        }
        _ => write!(
            tls,
            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        ),
    };
    tls.conn.send_close_notify();
    let _ = tls.flush();
}

/// `install` over `https://` from `origin`, its CA trusted through `SSL_CERT_FILE`.
fn https_install(bench: &Bench, authority: &Authority, origin: &Server, version: &str) -> Output {
    let ca = bench.root.join("ca.pem");
    fs::write(&ca, &authority.ca).expect("writing the CA");
    run(bench
        .command(&["toolchain", "install", version])
        .env(
            "SPINDLE_TOOLCHAIN_BASE_URL",
            format!("https://{}/releases", origin.address),
        )
        .env("SSL_CERT_FILE", &ca))
}

/// The cli reference this unit regenerated states `2` as "a release cached without a signature
/// (`toolchain install`)", and the acceptance has an unknown version exit 1. A version that is not
/// `X.Y.Z` is refused by clap, which exits 2: a CI step that accepts 2 as "cached, unsigned" goes
/// on with nothing cached. The same text in the pin file exits 1.
#[test]
fn a_malformed_version_argument_exits_1_as_the_same_pin_does_not_2() {
    let bench = Bench::new();
    bench.publish("0.30.0");
    fs::write(
        bench.work.join("spindle-toolchain.toml"),
        "format = \"spindle-toolchain/1\"\nversion = \"v0.30.0\"\n",
    )
    .expect("writing the pin");
    let pinned = run(&mut bench.command(&["toolchain", "install"]));
    assert_eq!(pinned.status.code(), Some(1), "{}", text(&pinned));

    let named = run(&mut bench.command(&["toolchain", "install", "v0.30.0"]));
    assert!(!bench.cached("0.30.0").exists(), "{}", text(&named));
    assert_eq!(
        named.status.code(),
        Some(1),
        "nothing was cached, yet the exit status is the one documented for a release cached \
         without a signature: {}",
        text(&named)
    );
}

/// D5: redirects are followed over HTTPS. A `Location` of `//host:port/path` is a network-path
/// reference (RFC 3986 4.2): the next request goes to that host over the same scheme.
#[test]
fn an_https_install_follows_a_protocol_relative_redirect_to_the_host_it_names() {
    let bench = Bench::new();
    let authority = Authority::generate();
    let assets = bench.root.join("assets");
    Bench::publish_into(&assets, "0.30.0");
    let origin = Server::start(&authority, Some(assets.clone()));
    let mirror = Server::start(&authority, None);
    let name = archive_name("0.30.0");
    mirror.route(
        &format!("/blobs/{name}"),
        Answer::File(assets.join("0.30.0").join(&name)),
    );
    origin.route(
        &format!("/releases/0.30.0/{name}"),
        Answer::Redirect(format!("//{}/blobs/{name}", mirror.address)),
    );
    let output = https_install(&bench, &authority, &origin, "0.30.0");
    assert_eq!(
        output.status.code(),
        Some(0),
        "origin saw {:?}, mirror saw {:?}: {}",
        origin.requested(),
        mirror.requested(),
        text(&output)
    );
    assert_eq!(
        fs::read(bench.cached("0.30.0")).expect("the cached binary"),
        binary_bytes("0.30.0")
    );
}

/// D5: `SPINDLE_TOOLCHAIN_BASE_URL` takes a `file://` URL. A file URL percent-encodes a byte a URL
/// cannot carry (RFC 8089, RFC 3986 2.1), so a directory with a space is `%20` in it.
#[test]
fn a_percent_encoded_file_url_reads_the_directory_it_names() {
    let bench = Bench::new();
    let spaced = bench.root.join("release mirror");
    Bench::publish_into(&spaced, "0.30.0");
    let url = format!("file://{}/release%20mirror", bench.root.display());
    let output = run(bench
        .command(&["toolchain", "install", "0.30.0"])
        .env("SPINDLE_TOOLCHAIN_BASE_URL", &url));
    assert_eq!(output.status.code(), Some(0), "{url}: {}", text(&output));
    assert_eq!(
        fs::read(bench.cached("0.30.0")).expect("the cached binary"),
        binary_bytes("0.30.0")
    );
}

// ---- round 2: against d2903f853 ----

/// An origin that redirects the archive of 0.30.0 to `location(mirror)`, and a mirror that serves
/// the archive at `/blobs/<archive>` only.
fn redirected_install(location: impl Fn(&Server, &str) -> String) -> (Output, Vec<String>, Bench) {
    let bench = Bench::new();
    let authority = Authority::generate();
    let assets = bench.root.join("assets");
    Bench::publish_into(&assets, "0.30.0");
    let origin = Server::start(&authority, Some(assets.clone()));
    let mirror = Server::start(&authority, None);
    let name = archive_name("0.30.0");
    mirror.route(
        &format!("/blobs/{name}"),
        Answer::File(assets.join("0.30.0").join(&name)),
    );
    origin.route(
        &format!("/releases/0.30.0/{name}"),
        Answer::Redirect(location(&mirror, &name)),
    );
    let output = https_install(&bench, &authority, &origin, "0.30.0");
    let requested = mirror.requested();
    (output, requested, bench)
}

/// RFC 3986 5.2.2: a reference with an authority takes `remove_dot_segments(R.path)` as the
/// target's path, so `//mirror/x/../blobs/a` asks the mirror for `/blobs/a`.
#[test]
fn a_network_path_redirect_has_its_dot_segments_removed() {
    let (output, requested, bench) =
        redirected_install(|mirror, name| format!("//{}/x/../blobs/{name}", mirror.address));
    assert_eq!(
        output.status.code(),
        Some(0),
        "mirror saw {requested:?}: {}",
        text(&output)
    );
    assert!(bench.cached("0.30.0").is_file());
}

/// RFC 3986 5.2.2: a reference with a scheme takes `remove_dot_segments(R.path)` too.
#[test]
fn an_absolute_redirect_has_its_dot_segments_removed() {
    let (output, requested, bench) = redirected_install(|mirror, name| {
        format!("https://{}/x/./../blobs/{name}", mirror.address)
    });
    assert_eq!(
        output.status.code(),
        Some(0),
        "mirror saw {requested:?}: {}",
        text(&output)
    );
    assert!(bench.cached("0.30.0").is_file());
}

/// RFC 3986 3.1: a scheme is case-insensitive. `HTTPS://` is taken; `FILE://` is refused as if it
/// were plain http.
#[test]
fn an_uppercase_file_scheme_reads_the_directory_it_names() {
    let bench = Bench::new();
    bench.publish("0.30.0");
    let url = format!("FILE://{}", bench.releases.display());
    let output = run(bench
        .command(&["toolchain", "install", "0.30.0"])
        .env("SPINDLE_TOOLCHAIN_BASE_URL", &url));
    assert_eq!(output.status.code(), Some(0), "{url}: {}", text(&output));
}

/// RFC 8089 2: `file:/path`, a file URL without an authority, names the local path; it is read
/// as the relative directory `file:/path` instead.
#[test]
fn a_file_url_without_an_authority_reads_the_directory_it_names() {
    let bench = Bench::new();
    bench.publish("0.30.0");
    let url = format!("file:{}", bench.releases.display());
    let output = run(bench
        .command(&["toolchain", "install", "0.30.0"])
        .env("SPINDLE_TOOLCHAIN_BASE_URL", &url));
    assert_eq!(output.status.code(), Some(0), "{url}: {}", text(&output));
}
