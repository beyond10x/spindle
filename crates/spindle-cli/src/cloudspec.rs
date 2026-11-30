//! The `CLOUDSPEC_ESS_*` variables cloudspec's generated Kubernetes manifests set, as `run` reads
//! those that map to no flag (`story:run-reads-cloudspec-environment`, D2): the proxy's secret
//! (`CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN`), the retired single-header variable, and every set
//! variable `run` does not act on, named in one stderr line. The four that map to a flag
//! (`<SPEC>`, `--port`, `--trusted-caller-header`, `--trusted-caller-secret-header`) clap reads
//! (`spindle_cli::cli`), and a flag given wins.
//!
//! The event delivery and the state directory are read here too
//! (`story:run-reads-cloudspec-events-environment`, D1, D2): [`STATE_DIR`] stands for a served
//! run's `--state` where state is kept in `sqlite`, and each consumer of the single form
//! ([`EVENTS_URL`], [`EVENTS`], [`EVENTS_TIMEOUT_MS`]) or of the list [`CONSUMERS`] (with
//! `CLOUDSPEC_ESS_EVENTS_<NAME>_URL`, `_EVENTS` and `_TIMEOUT_MS` per consumer) is one `POST`
//! call the run's egress posts to ([`Consumer`]). No value of these variables is printed: a
//! refusal names the variable.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use spindle_capability::{BACKOFF_CAP_MS, HttpCall};

/// The prefix of every variable cloudspec sets for the runtime.
const PREFIX: &str = "CLOUDSPEC_ESS_";

/// The proxy's secret itself, in place of `--trusted-caller-secret <FILE>`.
pub(crate) const TOKEN: &str = "CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN";

/// The header carrying the caller's JSON, read by clap as `--trusted-caller-header`.
pub(crate) const CALLER_HEADER: &str = "CLOUDSPEC_ESS_CALLER_HEADER";

/// The single header of cloudspec's earlier trusted caller, carrying a secret and no caller: not
/// read.
pub(crate) const SINGLE_HEADER: &str = "CLOUDSPEC_ESS_TRUSTED_CALLER_HEADER";

/// The variables `run` acts on: the four clap reads as the defaults of flags, and the token.
const ACTED_ON: [&str; 5] = [
    "CLOUDSPEC_ESS_SYSTEM_DIR",
    "CLOUDSPEC_ESS_PORT",
    CALLER_HEADER,
    "CLOUDSPEC_ESS_SECRET_HEADER",
    TOKEN,
];

/// The directory a served run keeps its SQLite state in, as `--state <DIR>`.
pub(crate) const STATE_DIR: &str = "CLOUDSPEC_ESS_STATE_DIR";

/// The URL of the single consumer's call.
pub(crate) const EVENTS_URL: &str = "CLOUDSPEC_ESS_EVENTS_URL";

/// The single consumer's events: a comma list of qualified event names, or `*`.
pub(crate) const EVENTS: &str = "CLOUDSPEC_ESS_EVENTS";

/// The single consumer's `timeout_ms`.
pub(crate) const EVENTS_TIMEOUT_MS: &str = "CLOUDSPEC_ESS_EVENTS_TIMEOUT_MS";

/// The names of several consumers, each with its own three variables.
pub(crate) const CONSUMERS: &str = "CLOUDSPEC_ESS_EVENTS_CONSUMERS";

/// The five fixed names of the event delivery and the state directory, in the order a refusal
/// names the first one set.
const FIXED: [&str; 5] = [EVENTS_URL, EVENTS, EVENTS_TIMEOUT_MS, CONSUMERS, STATE_DIR];

/// The call name of the single consumer; a listed consumer's is `cloudspec-events-<name>`.
pub(crate) const CALL: &str = "cloudspec-events";

/// A consumer's `timeout_ms` where its variable is unset.
const TIMEOUT_MS: u64 = 2000;

/// The longest `timeout_ms` a call may take, as an `[http.<name>]` call's.
const MAX_TIMEOUT_MS: u64 = 30_000;

/// The longest consumer name: a Kubernetes part name.
const MAX_NAME: usize = 63;

/// The events a consumer is posted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Events {
    /// `*`: every event a component of the specification publishes. Each name given beside it is
    /// still checked against the specification, as a [`Events::Named`] name is.
    Every(Vec<String>),
    /// Each qualified event name, as given.
    Named(Vec<String>),
}

/// One consumer the variables name: one `POST` call of the run's egress.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Consumer {
    /// The call's name, the key of its saved cursor: [`CALL`] or `cloudspec-events-<name>`.
    pub(crate) call: String,
    /// The variable holding its URL, named in a refusal of the URL.
    pub(crate) url_variable: String,
    /// The variable holding its events, named in a refusal of an event.
    pub(crate) events_variable: String,
    url: String,
    /// The events it is posted.
    pub(crate) events: Events,
    timeout_ms: u64,
}

impl Consumer {
    /// The call, as an `[http.<name>]` table would declare it: `POST`, its URL and timeout, no
    /// secret and no `ca_file`.
    pub(crate) fn http(&self) -> HttpCall {
        HttpCall {
            method: "POST".to_owned(),
            url: self.url.clone(),
            timeout_ms: self.timeout_ms,
            backoff_cap_ms: BACKOFF_CAP_MS,
            secret_env: None,
            ca_file: None,
        }
    }
}

/// What `run` read of the `CLOUDSPEC_ESS_*` variables clap does not read. No value but the
/// token's, the state directory and the consumers' is held.
#[derive(Debug)]
pub(crate) struct Variables {
    /// [`TOKEN`], where set, empty included.
    token: Option<OsString>,
    /// Whether [`SINGLE_HEADER`] is set.
    single_header: bool,
    /// [`STATE_DIR`], where set.
    state_dir: Option<PathBuf>,
    /// Each of the [`FIXED`] names that is set, in that order.
    fixed: Vec<&'static str>,
    /// The consumers, or why the variables naming them, or an empty [`STATE_DIR`], are refused.
    consumers: std::result::Result<Vec<Consumer>, String>,
    /// Every other set `CLOUDSPEC_ESS_*` variable `run` does not act on, by name.
    unacted: BTreeSet<String>,
}

impl Default for Variables {
    fn default() -> Self {
        Self {
            token: None,
            single_header: false,
            state_dir: None,
            fixed: Vec::new(),
            consumers: Ok(Vec::new()),
            unacted: BTreeSet::new(),
        }
    }
}

/// Whether `name` is a Kubernetes part name: `[a-z0-9]([a-z0-9-]*[a-z0-9])?`, at most
/// [`MAX_NAME`] characters.
fn part_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    let edge = |byte: &u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    !bytes.is_empty()
        && bytes.len() <= MAX_NAME
        && bytes.first().is_some_and(edge)
        && bytes.last().is_some_and(edge)
        && bytes.iter().all(|byte| edge(byte) || *byte == b'-')
}

/// The prefix of the variables of the consumer `name`: `CLOUDSPEC_ESS_EVENTS_<NAME>`, upper-cased
/// and each `-` written `_`.
fn consumer_prefix(name: &str) -> String {
    format!("{EVENTS}_{}", name.to_ascii_uppercase().replace('-', "_"))
}

/// The text of the set variable `name`, refused where it is not UTF-8.
fn text<'a>(
    set: &'a BTreeMap<String, OsString>,
    name: &str,
) -> std::result::Result<Option<&'a str>, String> {
    set.get(name)
        .map(|value| value.to_str().ok_or_else(|| format!("{name} is not UTF-8")))
        .transpose()
}

/// The consumer whose variables are `url`, `events` and `timeout`, posted as `call`; `None` where
/// none of the three is set.
fn consumer(
    set: &BTreeMap<String, OsString>,
    call: String,
    [url, events, timeout]: [&str; 3],
) -> std::result::Result<Option<Consumer>, String> {
    let (given_url, given_events) = (text(set, url)?, text(set, events)?);
    let given_timeout = text(set, timeout)?;
    let (address, listed) = match (given_url, given_events) {
        (Some(address), Some(listed)) => (address, listed),
        (None, None) if given_timeout.is_none() => return Ok(None),
        (Some(_), None) => {
            return Err(format!(
                "{url} is set without {events}: a consumer is posted the events {events} names, \
                 a comma list of qualified event names or *"
            ));
        }
        (None, Some(_)) => {
            return Err(format!(
                "{events} is set without {url}: a consumer's events are posted to the URL {url} \
                 names"
            ));
        }
        (None, None) => {
            return Err(format!("{timeout} is set without {url} and {events}"));
        }
    };
    let names: Vec<&str> = listed.split(',').map(str::trim).collect();
    if names.iter().any(|name| name.is_empty()) {
        return Err(format!(
            "{events} holds an empty event name: it is a comma list of qualified event names, \
             or *"
        ));
    }
    let every = names.contains(&"*");
    let named = names
        .into_iter()
        .filter(|name| *name != "*")
        .map(str::to_owned)
        .collect();
    let chosen = if every {
        Events::Every(named)
    } else {
        Events::Named(named)
    };
    let timeout_ms = match given_timeout {
        None => TIMEOUT_MS,
        Some(given) => given
            .parse::<u64>()
            .ok()
            .filter(|milliseconds| (1..=MAX_TIMEOUT_MS).contains(milliseconds))
            .ok_or_else(|| {
                format!("{timeout} is no whole number of milliseconds from 1 to {MAX_TIMEOUT_MS}")
            })?,
    };
    Ok(Some(Consumer {
        call,
        url_variable: url.to_owned(),
        events_variable: events.to_owned(),
        url: address.to_owned(),
        events: chosen,
        timeout_ms,
    }))
}

/// The consumers `set` names, and each variable they were read from.
fn consumers(
    set: &BTreeMap<String, OsString>,
) -> (std::result::Result<Vec<Consumer>, String>, Vec<String>) {
    let single = [EVENTS_URL, EVENTS, EVENTS_TIMEOUT_MS];
    let Some(list) = set.get(CONSUMERS) else {
        let read = consumer(set, CALL.to_owned(), single).map(|found| found.into_iter().collect());
        return (read, Vec::new());
    };
    let mut read = Vec::new();
    let listed = listed(set, list, &mut read);
    (listed, read)
}

/// The consumers [`CONSUMERS`] lists as `list`, each variable read added to `read`.
fn listed(
    set: &BTreeMap<String, OsString>,
    list: &OsString,
    read: &mut Vec<String>,
) -> std::result::Result<Vec<Consumer>, String> {
    if let Some(given) = [EVENTS_URL, EVENTS, EVENTS_TIMEOUT_MS]
        .iter()
        .find(|name| set.contains_key(**name))
    {
        return Err(format!(
            "{CONSUMERS} and {given} are both set: the consumers are named in one form, \
             {EVENTS_URL} with {EVENTS} for one, or {CONSUMERS} with {EVENTS}_<NAME>_URL and \
             {EVENTS}_<NAME>_EVENTS for each"
        ));
    }
    let list = list
        .to_str()
        .ok_or_else(|| format!("{CONSUMERS} is not UTF-8"))?;
    let names: Vec<&str> = list.split(',').collect();
    let mut seen = BTreeSet::new();
    for (index, name) in names.iter().enumerate() {
        let place = index + 1;
        if name.is_empty() {
            return Err(format!(
                "{CONSUMERS} names an empty consumer (name {place}): it is a comma list of \
                 consumer names"
            ));
        }
        if !part_name(name) {
            return Err(format!(
                "{CONSUMERS} names a consumer (name {place}) that is no Kubernetes part name: \
                 lower-case letters, digits and `-`, starting and ending with a letter or a \
                 digit, at most {MAX_NAME} characters"
            ));
        }
        if !seen.insert(*name) {
            return Err(format!("{CONSUMERS} names a consumer twice (name {place})"));
        }
    }
    let mut found = Vec::with_capacity(names.len());
    for (index, name) in names.iter().enumerate() {
        let prefix = consumer_prefix(name);
        let [url, events, timeout] = [
            format!("{prefix}_URL"),
            format!("{prefix}_EVENTS"),
            format!("{prefix}_TIMEOUT_MS"),
        ];
        read.extend([url.clone(), events.clone(), timeout.clone()]);
        let Some(each) = consumer(set, format!("{CALL}-{name}"), [&url, &events, &timeout])? else {
            return Err(format!(
                "{CONSUMERS} names a consumer (name {}) whose {url} and {events} are not set",
                index + 1
            ));
        };
        found.push(each);
    }
    Ok(found)
}

impl Variables {
    /// The variables of this process's environment.
    pub(crate) fn read() -> Self {
        Self::of(std::env::vars_os())
    }

    /// The variables of `environment`, each a name and its value.
    fn of(environment: impl IntoIterator<Item = (OsString, OsString)>) -> Self {
        let mut variables = Self::default();
        let mut set = BTreeMap::new();
        for (name, value) in environment {
            let name = name.to_string_lossy();
            if !name.starts_with(PREFIX) {
                continue;
            }
            if name == TOKEN {
                variables.token = Some(value);
            } else if name == SINGLE_HEADER {
                variables.single_header = true;
            } else if !ACTED_ON.contains(&name.as_ref()) {
                set.insert(name.into_owned(), value);
            }
        }
        variables.fixed = FIXED
            .into_iter()
            .filter(|name| set.contains_key(*name))
            .collect();
        let state_dir = set.remove(STATE_DIR);
        let empty_state_dir = state_dir.as_ref().is_some_and(|value| value.is_empty());
        variables.state_dir = state_dir.map(PathBuf::from);
        let (consumers, read) = consumers(&set);
        // An empty directory is refused as `--state ""` is: it would keep the state in the
        // working directory.
        variables.consumers = if empty_state_dir {
            Err(format!(
                "{STATE_DIR} is empty: it names the directory a served run keeps its state in, as \
                 --state does, and an empty value names none"
            ))
        } else {
            consumers
        };
        for name in FIXED.iter().copied().chain(read.iter().map(String::as_str)) {
            set.remove(name);
        }
        variables.unacted = set.into_keys().collect();
        variables
    }

    /// The first of the event and state variables that is set, in the order
    /// [`EVENTS_URL`], [`EVENTS`], [`EVENTS_TIMEOUT_MS`], [`CONSUMERS`], [`STATE_DIR`]: each is
    /// read only by a run serving the whole specification over HTTP.
    pub(crate) fn served_only(&self) -> Option<&'static str> {
        self.fixed.first().copied()
    }

    /// The consumers the variables name, none where none is set.
    ///
    /// # Errors
    /// Why the variables naming them, or an empty [`STATE_DIR`], are refused, naming the variable
    /// and never its value.
    pub(crate) fn consumers(&self) -> std::result::Result<&[Consumer], &str> {
        self.consumers.as_deref().map_err(String::as_str)
    }

    /// [`STATE_DIR`], where set.
    pub(crate) fn state_dir(&self) -> Option<&Path> {
        self.state_dir.as_deref()
    }

    /// Whether [`TOKEN`] is set.
    pub(crate) fn token_set(&self) -> bool {
        self.token.is_some()
    }

    /// The token as the proxy's secret, checked as `--trusted-caller-secret`'s file is
    /// ([`crate::serve::secret`]); `None` where it is not set.
    ///
    /// # Errors
    /// A token that is not UTF-8, is empty once one trailing newline is dropped, or holds a byte
    /// that is no visible ASCII character; the message names [`TOKEN`], never its value.
    pub(crate) fn token(&self) -> Option<Result<String>> {
        let token = self.token.as_ref()?;
        Some(match token.to_str() {
            Some(text) => crate::serve::secret(text, TOKEN),
            None => Err(anyhow::anyhow!(
                "{TOKEN} holds a byte that is no visible ASCII character, which no header carries"
            )),
        })
    }

    /// The line naming, sorted, each set variable `run` does not act on, [`SINGLE_HEADER`] among
    /// them where a caller header is given; `None` where there is none.
    ///
    /// # Errors
    /// [`SINGLE_HEADER`] set where no caller header is given (`caller_header` false): a proxy
    /// that sends one header proves no caller.
    pub(crate) fn unacted(&self, caller_header: bool) -> Result<Option<String>> {
        if self.single_header && !caller_header {
            bail!(
                "{SINGLE_HEADER} is set and no caller header is given: this run reads the \
                 caller's JSON from {CALLER_HEADER} (--trusted-caller-header) and the proxy's \
                 secret from {TOKEN}, and a proxy sending one header proves no caller"
            );
        }
        let mut named = self.unacted.clone();
        if self.single_header {
            named.insert(SINGLE_HEADER.to_owned());
        }
        if named.is_empty() {
            return Ok(None);
        }
        let names: Vec<&str> = named.iter().map(String::as_str).collect();
        Ok(Some(format!(
            "{} set; run does not act on {}: each is ignored",
            names.join(", "),
            if names.len() == 1 { "it" } else { "them" }
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(pairs: &[(&str, &str)]) -> Variables {
        Variables::of(
            pairs
                .iter()
                .map(|(name, value)| (OsString::from(name), OsString::from(value))),
        )
    }

    #[test]
    fn only_the_variables_run_does_not_act_on_are_named() {
        let variables = of(&[
            ("CLOUDSPEC_ESS_ZONE", "a"),
            ("CLOUDSPEC_ESS_PORT", "8080"),
            ("CLOUDSPEC_ESS_SYSTEM_DIR", "/etc"),
            (CALLER_HEADER, "X-Caller"),
            ("CLOUDSPEC_ESS_SECRET_HEADER", "X-Token"),
            (TOKEN, "t"),
            ("CLOUDSPEC_ESS_AREA", "b"),
            ("CLOUDSPEC_OTHER", "c"),
            ("HOME", "/home"),
        ]);
        assert_eq!(
            variables
                .unacted(false)
                .expect("no single header")
                .as_deref(),
            Some(
                "CLOUDSPEC_ESS_AREA, CLOUDSPEC_ESS_ZONE set; run does not act on them: each is ignored"
            )
        );
        assert!(variables.token_set());
    }

    #[test]
    fn the_single_header_needs_a_caller_header_and_is_then_named() {
        let variables = of(&[(SINGLE_HEADER, "X-Secret")]);
        assert!(variables.unacted(false).is_err());
        assert_eq!(
            variables.unacted(true).expect("a caller header").as_deref(),
            Some(
                "CLOUDSPEC_ESS_TRUSTED_CALLER_HEADER set; run does not act on it: each is ignored"
            )
        );
        assert_eq!(of(&[]).unacted(false).expect("nothing set"), None);
    }

    const URL: &str = "http://127.0.0.1:8081/inbox";
    const OPENED: &str = "tasks.board.TaskOpened";

    /// The refusal of `pairs`, which must be refused.
    fn refusal(pairs: &[(&str, &str)]) -> String {
        of(pairs)
            .consumers()
            .expect_err("the variables are refused")
            .to_owned()
    }

    /// The consumers of `pairs`, which must be taken.
    fn taken(pairs: &[(&str, &str)]) -> Vec<Consumer> {
        of(pairs)
            .consumers()
            .unwrap_or_else(|refused| panic!("the variables are taken: {refused}"))
            .to_vec()
    }

    #[test]
    fn a_timeout_out_of_range_is_refused_naming_the_variable() {
        for timeout in ["0", "30001", "x"] {
            let refused = refusal(&[
                (EVENTS_URL, URL),
                (EVENTS, OPENED),
                (EVENTS_TIMEOUT_MS, timeout),
            ]);
            assert!(refused.contains(EVENTS_TIMEOUT_MS), "{refused}");
            assert!(!refused.contains(&format!(" {timeout} ")), "{refused}");
        }
        let refused = refusal(&[
            (CONSUMERS, "audit"),
            ("CLOUDSPEC_ESS_EVENTS_AUDIT_URL", URL),
            ("CLOUDSPEC_ESS_EVENTS_AUDIT_EVENTS", "*"),
            ("CLOUDSPEC_ESS_EVENTS_AUDIT_TIMEOUT_MS", "30001"),
        ]);
        assert!(
            refused.contains("CLOUDSPEC_ESS_EVENTS_AUDIT_TIMEOUT_MS"),
            "{refused}"
        );
    }

    #[test]
    fn each_consumer_plans_its_call_with_its_own_timeout() {
        let single = taken(&[(EVENTS_URL, URL), (EVENTS, OPENED)]);
        assert_eq!(single.len(), 1);
        assert_eq!(single[0].call, "cloudspec-events");
        let call = single[0].http();
        assert_eq!(
            (call.method.as_str(), call.url.as_str(), call.timeout_ms),
            ("POST", URL, 2000)
        );
        assert_eq!((call.secret_env, call.ca_file), (None, None));
        assert_eq!(single[0].events, Events::Named(vec![OPENED.to_owned()]));

        let single = taken(&[
            (EVENTS_URL, URL),
            (EVENTS, "*"),
            (EVENTS_TIMEOUT_MS, "1500"),
        ]);
        assert_eq!(single[0].http().timeout_ms, 1500);
        assert_eq!(single[0].events, Events::Every(Vec::new()));
        // A name beside `*` is kept, so it is checked against the specification.
        let single = taken(&[(EVENTS_URL, URL), (EVENTS, "*, tasks.board.Nothing")]);
        assert_eq!(
            single[0].events,
            Events::Every(vec!["tasks.board.Nothing".to_owned()])
        );
        // An empty state directory is refused as `--state ""` is.
        let refused = refusal(&[(STATE_DIR, "")]);
        assert!(refused.contains(STATE_DIR), "{refused}");

        let listed = taken(&[
            (CONSUMERS, "audit,my-part"),
            ("CLOUDSPEC_ESS_EVENTS_AUDIT_URL", URL),
            ("CLOUDSPEC_ESS_EVENTS_AUDIT_EVENTS", "*"),
            ("CLOUDSPEC_ESS_EVENTS_AUDIT_TIMEOUT_MS", "1500"),
            ("CLOUDSPEC_ESS_EVENTS_MY_PART_URL", URL),
            (
                "CLOUDSPEC_ESS_EVENTS_MY_PART_EVENTS",
                "tasks.board.TaskOpened, tasks.board.TaskClosed",
            ),
        ]);
        let planned: Vec<(&str, u64)> = listed
            .iter()
            .map(|consumer| (consumer.call.as_str(), consumer.http().timeout_ms))
            .collect();
        assert_eq!(
            planned,
            [
                ("cloudspec-events-audit", 1500),
                ("cloudspec-events-my-part", 2000)
            ]
        );
        assert_eq!(
            listed[1].events,
            Events::Named(vec![
                "tasks.board.TaskOpened".to_owned(),
                "tasks.board.TaskClosed".to_owned()
            ])
        );
        assert_eq!(listed[1].url_variable, "CLOUDSPEC_ESS_EVENTS_MY_PART_URL");
    }

    #[test]
    fn a_consumer_name_must_be_a_kubernetes_part_name() {
        let longest = "a".repeat(63);
        let over = "a".repeat(64);
        for list in ["Audit", "-a", "a-", "a_b", "", "a,,b", "a,a", over.as_str()] {
            let refused = refusal(&[(CONSUMERS, list)]);
            assert!(refused.contains(CONSUMERS), "{list:?}: {refused}");
        }
        let prefix = consumer_prefix(&longest);
        let (url, events) = (format!("{prefix}_URL"), format!("{prefix}_EVENTS"));
        let taken = taken(&[(CONSUMERS, &longest), (&url, URL), (&events, "*")]);
        assert_eq!(taken[0].call, format!("cloudspec-events-{longest}"));
        assert_eq!(
            consumer_prefix("my-part"),
            "CLOUDSPEC_ESS_EVENTS_MY_PART",
            "`-` is written `_`"
        );
    }

    #[test]
    fn a_half_set_consumer_is_refused_naming_the_missing_variable() {
        assert!(refusal(&[(EVENTS_URL, URL)]).contains(&format!("without {EVENTS}:")));
        assert!(refusal(&[(EVENTS, OPENED)]).contains(&format!("without {EVENTS_URL}:")));
        assert!(refusal(&[(EVENTS_TIMEOUT_MS, "10")]).contains(EVENTS_URL));
        let refused = refusal(&[
            (CONSUMERS, "audit"),
            ("CLOUDSPEC_ESS_EVENTS_AUDIT_URL", URL),
        ]);
        assert!(
            refused.contains("without CLOUDSPEC_ESS_EVENTS_AUDIT_EVENTS"),
            "{refused}"
        );
        let refused = refusal(&[(CONSUMERS, "audit"), (EVENTS_URL, URL), (EVENTS, OPENED)]);
        assert!(
            refused.contains(CONSUMERS) && refused.contains(EVENTS_URL),
            "{refused}"
        );
    }

    #[test]
    fn an_unlisted_consumers_variable_is_named_as_not_acted_on() {
        let variables = of(&[
            (CONSUMERS, "audit"),
            ("CLOUDSPEC_ESS_EVENTS_AUDIT_URL", URL),
            ("CLOUDSPEC_ESS_EVENTS_AUDIT_EVENTS", "*"),
            ("CLOUDSPEC_ESS_EVENTS_OTHER_URL", URL),
            (STATE_DIR, "/var/lib/state"),
        ]);
        assert_eq!(
            variables
                .unacted(false)
                .expect("no single header")
                .as_deref(),
            Some("CLOUDSPEC_ESS_EVENTS_OTHER_URL set; run does not act on it: each is ignored")
        );
        assert_eq!(variables.served_only(), Some(CONSUMERS));
        assert_eq!(variables.state_dir(), Some(Path::new("/var/lib/state")));
        // Without the list no per-consumer variable is read.
        let variables = of(&[("CLOUDSPEC_ESS_EVENTS_AUDIT_URL", URL)]);
        assert_eq!(variables.consumers(), Ok(&[][..]));
        assert_eq!(variables.served_only(), None);
        assert!(
            variables
                .unacted(false)
                .expect("no single header")
                .is_some_and(|line| line.contains("CLOUDSPEC_ESS_EVENTS_AUDIT_URL"))
        );
    }
}
