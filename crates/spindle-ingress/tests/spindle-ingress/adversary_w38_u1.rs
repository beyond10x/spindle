//! Adversary of wave 38, unit 1 (`story:refused-bound-marks-an-unknown-commit`): a request
//! record's `refused_bound` entry is marked `"committed": "unknown"` where the kernel rejected
//! the bound command as `store` because its store could not say whether the commit landed.
//!
//! The cases drive the record from what the unit's documents say about it: the website's concept
//! page (`website/docs/concepts/observe.md`), the field summary of `spindle.observe.RefusedBound`
//! (`ess/domains/observe.yaml`), and the metrics family `spindle_bound_refusals_total`, whose
//! labels the unit kept (D3). The host's fixtures `retry` (`record-filing`, `on_failure: retry`)
//! and `adversary-w35-u3` (`record-filing`, `on_failure: {escalate}`) carry each filing to the
//! ledger's `Record`, whose store answers each commit as scripted.

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use spindle_capability::Environment;
use spindle_host::{Host, ManualClock, Stores};
use spindle_ingress::console;
use spindle_ingress::{Listener, Surface};
use spindle_kernel::{
    Change, Committed, DeadLetter, Event, External, MemoryStore, Origin, Reading, Removal, Scan,
    Scanned, Store, StoreError, Stored, Write as Written,
};

const RECORD: &str = "filing.ledger.Record";
const FAMILY: &str = "spindle_bound_refusals_total";

/// How the ledger's store answers one commit.
#[derive(Debug, Clone, Copy)]
enum Answer {
    /// The commit lands, and the store then says it cannot tell whether it did, as a PostgreSQL
    /// store's whose deadline fired after COMMIT was sent and the server committed it.
    Landed,
    /// The store fails the write, and says so: nothing landed.
    Backend,
    /// The store is busy: nothing landed.
    Busy,
}

/// A memory store whose next commits answer as `script` says, then as the memory store does.
struct Scripted {
    inner: MemoryStore,
    script: Arc<Mutex<VecDeque<Answer>>>,
}

impl Scripted {
    fn next(&self) -> Option<Answer> {
        self.script.lock().expect("the script").pop_front()
    }

    fn answered(
        &mut self,
        write: impl FnOnce(&mut MemoryStore) -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        match self.next() {
            None => write(&mut self.inner),
            Some(Answer::Landed) => {
                write(&mut self.inner)?;
                Err(StoreError::Unknown(
                    "commit outcome unknown; reconnect and resolve the same command identity"
                        .to_owned(),
                ))
            }
            Some(Answer::Backend) => Err(StoreError::Backend("the disk is full".to_owned())),
            Some(Answer::Busy) => Err(StoreError::Busy("the database is locked".to_owned())),
        }
    }
}

impl Store for Scripted {
    fn load(&mut self, entity: &str, identity: &Value) -> Result<Option<Stored>, StoreError> {
        self.inner.load(entity, identity)
    }

    fn commit(&mut self, change: &Change) -> Result<(), StoreError> {
        self.answered(|inner| inner.commit(change))
    }

    fn remove(&mut self, removal: &Removal) -> Result<(), StoreError> {
        self.answered(|inner| inner.remove(removal))
    }

    fn commit_all(&mut self, writes: &[Written]) -> Result<(), StoreError> {
        self.answered(|inner| inner.commit_all(writes))
    }

    fn scan(&mut self, entity: &str) -> Result<Scan, StoreError> {
        self.inner.scan(entity)
    }

    fn reading(&mut self) -> Option<Arc<dyn Reading>> {
        self.inner.reading()
    }

    fn attribute(&mut self, origin: Option<Origin>) {
        self.inner.attribute(origin);
    }

    fn outcome(&mut self, outcome: &str) {
        self.inner.outcome(outcome);
    }

    fn commit_events(&mut self, events: &[Event], scanned: &[Scanned]) -> Result<(), StoreError> {
        self.answered(|inner| inner.commit_events(events, scanned))
    }

    fn events_after(&mut self, position: u64, limit: usize) -> Result<Vec<Committed>, StoreError> {
        self.inner.events_after(position, limit)
    }

    fn events_head(&mut self) -> Result<u64, StoreError> {
        self.inner.events_head()
    }

    fn events_id(&mut self) -> Result<u64, StoreError> {
        self.inner.events_id()
    }

    fn keep_dead_letter(&mut self, letter: &DeadLetter) -> Result<u64, StoreError> {
        self.inner.keep_dead_letter(letter)
    }

    fn dead_letters(&mut self) -> Result<Vec<(u64, DeadLetter)>, StoreError> {
        self.inner.dead_letters()
    }

    fn take_dead_letter(&mut self, id: u64) -> Result<Option<DeadLetter>, StoreError> {
        self.inner.take_dead_letter(id)
    }
}

fn environment() -> Environment {
    Environment::parse(concat!(
        "format = \"spindle-environment/1\"\n",
        "name = \"adversary-w38-u1\"\n",
        "os = \"linux\"\n",
        "arch = \"x86_64\"\n",
        "\n",
        "[provides]\n",
        "\"store.durable\" = [\"elsewhere\"]\n",
        "\"store.ephemeral\" = [\"elsewhere\"]\n",
        "clock = [\"system\"]\n",
        "timer = [\"tokio\"]\n",
        "channel = [\"in-process\"]\n",
        "projection = [\"in-process\"]\n",
        "\"identity.mint\" = [\"uuid-v4\"]\n",
        "\"ingress.network\" = [\"http-loopback\"]\n",
        "\"external.*\" = [\"operator-prompt\"]\n",
    ))
    .expect("the environment parses")
}

fn host_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../spindle-host/tests/fixtures/{name}"))
}

/// One `Connection: close` request: the status and the body as text.
fn send(address: SocketAddr, method: &str, target: &str, body: Option<&Value>) -> (u16, String) {
    let mut stream = TcpStream::connect(address).expect("the listener accepts");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("a read timeout");
    let body = body.map(Value::to_string).unwrap_or_default();
    write!(
        stream,
        "{method} {target} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .expect("the request is written");
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .expect("the response is read");
    let (head, body) = response
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("a response without a body: {response}"));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("a response without a status: {head}"));
    (status, body.to_owned())
}

/// What one filing, `filing.desk.File` served over an observing surface of the host of
/// `fixture`, left behind: the host, the request log and the metrics, the ledger's store
/// answering its commits as `script` says.
struct Filed {
    host: Host,
    log: Value,
    metrics: String,
}

impl Filed {
    fn run(fixture: &str, script: &[Answer]) -> Self {
        let ir = spindle_spec::load(&host_fixture(fixture))
            .unwrap_or_else(|error| panic!("the fixture {fixture} compiles: {error:?}"))
            .ir;
        let surface = Surface::new(&ir, &["desk".to_owned()], None)
            .expect("the desk surface is served")
            .observing(16);
        let path = surface
            .routes()
            .iter()
            .find(|route| route.operation.name() == "filing.desk.File")
            .expect("the surface serves File")
            .path
            .clone();
        let ledger = Scripted {
            inner: MemoryStore::default(),
            script: Arc::new(Mutex::new(script.iter().copied().collect())),
        };
        let stores = Stores::from([
            (
                "desk".to_owned(),
                Box::new(MemoryStore::default()) as Box<dyn Store>,
            ),
            ("ledger".to_owned(), Box::new(ledger) as Box<dyn Store>),
        ]);
        // The ledger takes every entry: `held` is never chosen.
        let decider = move |_question: &External<'_>| -> Result<bool, String> { Ok(false) };
        let mut host = Host::supplied(
            ir,
            &environment(),
            Arc::new(ManualClock::new()),
            Some(Box::new(decider)),
            stores,
        )
        .unwrap_or_else(|error| panic!("the host opens on the supplied stores: {error}"));
        let listener =
            Listener::bind_reading(0, surface, host.reader()).expect("the listener binds");
        let address = listener.local_addr();
        let asked =
            thread::spawn(move || send(address, "POST", &path, Some(&json!({"filing_id": "f-1"}))));
        listener
            .next(Duration::from_secs(10))
            .expect("the filing arrives as an exchange")
            .serve(&mut host);
        let (status, body) = asked.join().expect("the filing ends");
        assert!((200..300).contains(&status), "{status} {body}");
        let (logged, log) = send(address, "GET", "/__spindle/requests", None);
        assert_eq!(logged, 200, "{log}");
        let (scraped, metrics) = send(address, "GET", "/__spindle/metrics", None);
        assert_eq!(scraped, 200, "{metrics}");
        Self {
            host,
            log: serde_json::from_str(&log).unwrap_or_else(|error| panic!("{error}: {log}")),
            metrics,
        }
    }

    /// The filing's `refused_bound` entry of `Record`.
    fn entry(&self) -> Value {
        let record = self.log["requests"]
            .as_array()
            .expect("requests")
            .iter()
            .find(|record| record["method"] == "POST")
            .unwrap_or_else(|| panic!("the filing is recorded: {}", self.log));
        record["refused_bound"]
            .as_array()
            .expect("a refused_bound list")
            .iter()
            .find(|entry| entry["command"] == RECORD)
            .unwrap_or_else(|| panic!("{RECORD} is listed: {record}"))
            .clone()
    }

    /// Every series of `spindle_bound_refusals_total`, as lines.
    fn refusal_series(&self) -> Vec<&str> {
        self.metrics
            .lines()
            .filter(|line| line.starts_with(&format!("{FAMILY}{{")))
            .collect()
    }
}

/// `website/docs/concepts/observe.md` (§ request log, `refused_bound`): a refused command shows in
/// `GET /api/events` by its absence alone, "except one marked `"committed": "unknown"`, whose
/// events are listed where its commit landed". Where the commit did land (a PostgreSQL COMMIT the
/// server applied after the deadline fired), its events are committed, and `GET /api/events` lists
/// them beside the marked entry (round 2 of `story:refused-bound-marks-an-unknown-commit`, F1:
/// the page's claim corrected, this case rewritten to hold it).
#[test]
fn a_marked_command_whose_commit_landed_has_its_events_listed() {
    let mut filed = Filed::run("retry", &[Answer::Landed]);
    let entry = filed.entry();
    assert_eq!(entry["kind"], "store", "{entry}");
    assert_eq!(entry["committed"], "unknown", "{entry}");

    let answer = console::events(&mut filed.host);
    let events = answer.body.unwrap_or_default();
    let listed: Vec<&Value> = events["events"]
        .as_array()
        .expect("events")
        .iter()
        .filter(|event| event["command"] == RECORD)
        .collect();
    assert_eq!(
        listed
            .iter()
            .map(|event| &event["event"])
            .collect::<Vec<_>>(),
        [&json!("filing.ledger.Recorded")],
        "the concept page says a command marked committed unknown has its events listed where \
         its commit landed: {events}"
    );
}

/// `ess/domains/observe.yaml`, `spindle.observe.RefusedBound.committed`: "the command may have
/// been written, so it was not retried, and its dead letter, where one is kept, is marked the
/// same". A binding that escalates (`on_failure: {escalate: ...}`) keeps no dead letter of the
/// command it escalated, while its entry is still marked (round 2 of
/// `story:refused-bound-marks-an-unknown-commit`, F2: the summary corrected, this case rewritten
/// to hold it).
#[test]
fn an_escalated_marked_command_keeps_no_dead_letter() {
    let mut filed = Filed::run("adversary-w35-u3", &[Answer::Landed]);
    let entry = filed.entry();
    assert_eq!(entry["kind"], "store", "{entry}");
    assert_eq!(entry["committed"], "unknown", "{entry}");

    let answer = console::dead_letters(&mut filed.host);
    let body = answer.body.unwrap_or_default();
    assert_eq!(answer.status, 200, "{body}");
    let letters: Vec<&Value> = body["dead_letters"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|letter| letter["command"] == RECORD)
        .collect();
    assert_eq!(
        letters,
        Vec::<&Value>::new(),
        "an escalating binding keeps no dead letter of the marked command: {body}"
    );
}

/// A store rejection whose outcome the store knew (it failed the write and said so) wrote
/// nothing: the entry has `kind: "store"` and no `committed` key. The unit's own negative case
/// reads an outcome's refusal, which cannot carry the key; this one reads the kernel's `store`
/// rejection, which carries it only where the commit is unknown.
#[test]
fn a_store_rejection_whose_commit_is_known_has_no_committed_key() {
    let filed = Filed::run("retry", &[Answer::Backend; 5]);
    let entry = filed.entry();
    assert_eq!(entry["kind"], "store", "{entry}");
    assert_eq!(entry["attempts"], 5, "retried to the last attempt: {entry}");
    assert!(
        entry.get("committed").is_none(),
        "a write the store failed and said so wrote nothing: {entry}"
    );
    assert_eq!(
        filed.refusal_series(),
        [format!(
            "{FAMILY}{{binding=\"record-filing\",command=\"{RECORD}\",refusal=\"store\"}} 1"
        )]
    );
}

/// A retried bound command (`on_failure: retry`) whose first attempt the store answered busy and
/// whose second it could not say landed is not sent again, is marked on its entry with both
/// attempts counted, and is counted once in `spindle_bound_refusals_total` as `refusal="store"`,
/// with no other label (D3).
#[test]
fn a_retried_command_whose_last_attempt_is_unknown_is_marked_and_counted_as_store() {
    let filed = Filed::run("retry", &[Answer::Busy, Answer::Landed]);
    let entry = filed.entry();
    assert_eq!(
        entry,
        json!({
            "binding": "record-filing",
            "component": "ledger",
            "command": RECORD,
            "caused_by": "filing.desk.File",
            "kind": "store",
            "committed": "unknown",
            "attempts": 2,
        })
    );
    assert_eq!(
        filed.refusal_series(),
        [format!(
            "{FAMILY}{{binding=\"record-filing\",command=\"{RECORD}\",refusal=\"store\"}} 1"
        )]
    );
}
