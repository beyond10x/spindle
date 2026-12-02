//! The environment document: which implementations provide which capabilities.

use std::collections::BTreeMap;

use crate::Capability;

/// The longest an HTTP call may take, in milliseconds: a call holds the thread that runs every
/// command of a served run until its reply or its timeout.
pub const MAX_TIMEOUT_MS: u64 = 30_000;

/// The longest pause between two posts of one event to an `[http.<name>]` call, in milliseconds,
/// where the table names no `backoff_cap_ms`.
pub const BACKOFF_CAP_MS: u64 = 5_000;

/// The most `backoff_cap_ms` may be, in milliseconds.
pub const MAX_BACKOFF_CAP_MS: u64 = 60_000;

/// [`BACKOFF_CAP_MS`], for serde.
const fn backoff_cap_ms() -> u64 {
    BACKOFF_CAP_MS
}

/// Whether `value` is [`BACKOFF_CAP_MS`], which a written document leaves out.
fn is_default_backoff_cap(value: &u64) -> bool {
    *value == BACKOFF_CAP_MS
}

/// The format an environment document declares.
pub const FORMAT: &str = "spindle-environment/1";

/// Where Spindle runs, and what it can provide there.
///
/// ```toml
/// format = "spindle-environment/1"
/// name = "laptop"
/// os = "linux"
/// arch = "x86_64"
///
/// [provides]
/// "store.durable" = ["sqlite", "memory"]
/// channel = ["in-process"]
/// "external.*" = ["operator-prompt"]
/// ```
///
/// Each list is in order of preference. A key ending in `.*` provides every capability under
/// that prefix, and an exact key wins over it.
///
/// The runtime keeps `store.durable` in `memory`, `sqlite`, `postgres` or, in the browser,
/// `indexeddb`. `postgres` is an operator's PostgreSQL: the document names only the
/// implementation, and where the database is, and with which role, comes from the settings
/// `database_url`, `database_ca`, `database_schema`, `database_pool` and
/// `database_connections`, never from the document.
///
/// An `external.` key may name an HTTP call the environment declares as `[http.<name>]`; the
/// cause it provides is then answered by that call where the runtime makes one:
///
/// ```toml
/// [provides]
/// "external.shop.order.Place.approved" = ["approvals"]
///
/// [http.approvals]
/// method = "POST"
/// url = "http://127.0.0.1:8080/approvals"
/// timeout_ms = 2000
/// secret_env = "APPROVALS_TOKEN"
/// ```
///
/// `[seed]` names the seed file a served `run` submits at every start:
///
/// ```toml
/// [seed]
/// file = "seed/roles.json"
/// ```
///
/// `[decisions]` names the decisions file `run` answers the external causes bound to
/// [`DECISIONS_FILE`] from, where an `external.` key lists it first and `--decisions` names none:
///
/// ```toml
/// [provides]
/// "external.*" = ["decisions-file"]
///
/// [decisions]
/// file = "decisions/answers.toml"
/// ```
///
/// `[egress]` binds a published event, by its qualified name, to an `[http.<name>]` call the
/// document declares, with method `POST`: a served `run` posts each such event there
/// ([`Environment::egress_of`]). A call an egress names is used, whether or not an `external.` key
/// names it too:
///
/// ```toml
/// [egress]
/// "shop.order.OrderPlaced" = "orders-hook"
///
/// [http.orders-hook]
/// method = "POST"
/// url = "https://hooks.example.org/orders"
/// timeout_ms = 2000
/// ```
///
/// `[observe]` names, as `otlp_traces`, an `[http.<name>]` call the document declares, with
/// method `POST`: a served `run --observe --observe-traces` exports each trace it records there
/// over OTLP/HTTP with JSON. A call it names is used:
///
/// ```toml
/// [observe]
/// otlp_traces = "collector"
///
/// [http.collector]
/// method = "POST"
/// url = "https://otel.example.org/v1/traces"
/// timeout_ms = 2000
/// ```
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Environment {
    /// Always [`FORMAT`].
    pub format: String,
    /// What the environment is called: `laptop`, `microvm-tcp`.
    pub name: String,
    /// The operating system, as Rust's `std::env::consts::OS` spells it.
    pub os: String,
    /// The architecture, as `std::env::consts::ARCH` spells it.
    pub arch: String,
    /// Capability (or `prefix.*`) to implementations, most preferred first.
    #[serde(default)]
    pub provides: BTreeMap<String, Vec<String>>,
    /// The HTTP calls an `external.` key may name, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub http: BTreeMap<String, HttpCall>,
    /// `[seed]`: the seed file a served `run` submits at every start, where `--seed` names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<SeedFile>,
    /// `[decisions]`: the decisions file external causes bound to [`DECISIONS_FILE`] are answered
    /// from, where `--decisions` names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decisions: Option<DecisionsFile>,
    /// `[egress]`: each published event, by qualified name, to the `[http.<name>]` call it is
    /// posted to.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub egress: BTreeMap<String, String>,
    /// `[observe]`: where a served run exports what it observes (`story:otlp-trace-export`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observe: Option<Observe>,
}

/// What a served run exports, and to which call: `[observe]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Observe {
    /// The `[http.<name>]` call each trace is exported to over OTLP/HTTP with JSON, where the
    /// run traces (`run --observe --observe-traces`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub otlp_traces: Option<String>,
}

impl Environment {
    /// The call `[observe] otlp_traces` names, if any.
    pub fn otlp_traces(&self) -> Option<&str> {
        self.observe.as_ref()?.otlp_traces.as_deref()
    }
}

/// One published event an `[egress]` table binds to a call, with the component that publishes
/// it ([`Environment::egress_of`]).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Egress {
    /// The event's qualified name.
    pub event: String,
    /// The component that publishes it: its events are read from that component's store.
    pub component: String,
    /// The `[http.<name>]` call it is posted to.
    pub call: String,
}

/// The implementation that answers an external cause from a decisions file.
pub const DECISIONS_FILE: &str = "decisions-file";

/// The seed file of an environment: `[seed]` with `file`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct SeedFile {
    /// The JSON array of commands, a path relative to where the runtime starts.
    pub file: String,
}

/// The decisions file of an environment: `[decisions]` with `file`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionsFile {
    /// The TOML file of answers, a path relative to where the runtime starts.
    pub file: String,
}

/// An HTTP call that answers external causes: `[http.<name>]`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct HttpCall {
    /// The request method: `POST`, written in any case and sent in uppercase.
    pub method: String,
    /// The URL the request is sent to.
    pub url: String,
    /// How long the call may take, connecting to the last byte of its reply, in milliseconds:
    /// 1 to 30000.
    pub timeout_ms: u64,
    /// The longest pause, in milliseconds, between two posts of one event an `[egress]` entry
    /// sends to this call while it fails: 1 to 60000, [`BACKOFF_CAP_MS`] (5000) where the table
    /// names none (`story:test-step-headroom`).
    #[serde(
        default = "backoff_cap_ms",
        skip_serializing_if = "is_default_backoff_cap"
    )]
    pub backoff_cap_ms: u64,
    /// The environment variable holding the call's secret, never the secret itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret_env: Option<String>,
    /// A PEM file of the certificates an `https://` call's server is verified against, in place
    /// of the platform's trust roots; a path relative to where the runtime starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ca_file: Option<String>,
}

/// Why an environment document was refused.
#[derive(Debug, thiserror::Error)]
pub enum EnvironmentError {
    /// Not TOML, or not this shape: TOML's message and where, never the source line it quotes
    /// nor a quoted value, either of which may hold a credential ([`malformed`]). TOML's error is
    /// not kept as the source, so no chain of causes prints it either.
    #[error("not a spindle environment: {0}")]
    Parse(String),
    /// Another format, or none.
    #[error("format is {found:?}, expected {FORMAT:?}")]
    Format {
        /// What the document declared.
        found: String,
    },
    /// A capability listed with no implementation.
    #[error("{capability} lists no implementation; leave it out instead")]
    EmptyList {
        /// The capability.
        capability: String,
    },
    /// An HTTP call no `external.` key, no `[egress]` entry and no `[observe]` key names.
    #[error(
        "[http.{name}] is named by no `external.` key of provides, no [egress] entry and no \
         [observe] key, so it would never be called"
    )]
    HttpUnused {
        /// The call.
        name: String,
    },
    /// A `[decisions]` table no `external.` key binds to [`DECISIONS_FILE`]: none lists it first,
    /// the implementation admission binds.
    #[error(
        "[decisions] names the file {file}, but no `external.` key of provides lists \
         `decisions-file` first, the implementation admission binds, so it would never be read"
    )]
    DecisionsUnbound {
        /// The file the table names.
        file: String,
    },
    /// An HTTP call named by a key that is not `external.`.
    #[error("{capability} names the HTTP call `{name}`; an HTTP call answers external causes only")]
    HttpNotExternal {
        /// The call.
        name: String,
        /// The key naming it.
        capability: String,
    },
    /// An HTTP call that may take no time, or longer than [`MAX_TIMEOUT_MS`].
    #[error(
        "[http.{name}] timeout_ms is {timeout_ms}; a call may take 1 to 30000 ms, as it \
         holds the thread that runs every command while it waits"
    )]
    HttpTimeout {
        /// The call.
        name: String,
        /// The timeout it declares.
        timeout_ms: u64,
    },
    /// An HTTP call whose longest pause between two posts is 0 or over [`MAX_BACKOFF_CAP_MS`].
    #[error(
        "[http.{name}] backoff_cap_ms is {backoff_cap_ms}; the longest pause between two posts of \
         one event may be 1 to 60000 ms"
    )]
    HttpBackoffCap {
        /// The call.
        name: String,
        /// The cap it declares.
        backoff_cap_ms: u64,
    },
    /// A URL carrying userinfo (`user:password@`); the URL is not repeated, as it holds a secret.
    #[error(
        "[http.{name}] url carries userinfo (`user:password@`): a secret is named by secret_env, \
         never written in the document"
    )]
    UrlUserinfo {
        /// The call.
        name: String,
    },
    /// A plain `http://` URL whose host is not loopback: a call that leaves the host goes over
    /// TLS. The URL is not repeated.
    #[error(
        "[http.{name}] url is http:// to a host that is not loopback (localhost, 127.0.0.0/8, \
         [::1]): a call that leaves the host is made over https://"
    )]
    HttpOffHost {
        /// The call.
        name: String,
    },
    /// A `ca_file` on a plain `http://` call, which no certificate verifies.
    #[error("[http.{name}] names a ca_file, but its url is not https://")]
    HttpCaWithoutTls {
        /// The call.
        name: String,
    },
    /// A `secret_env` that is no variable name; the value is not repeated, in case it is a secret.
    #[error(
        "[http.{name}] secret_env is not an environment variable name (ASCII letters, digits and \
         `_`, not starting with a digit): the document names the variable, never the secret"
    )]
    SecretName {
        /// The call.
        name: String,
    },
    /// An `[egress]` entry naming a call the document does not declare.
    #[error("[egress] posts {event} to `{call}`, but no [http.{call}] table declares that call")]
    EgressCall {
        /// The event.
        event: String,
        /// The call it names.
        call: String,
    },
    /// An `[egress]` call whose method is not `POST`: an event is posted.
    #[error("[http.{call}] is named by [egress], which posts each event: its method must be POST")]
    EgressMethod {
        /// The call.
        call: String,
    },
    /// `[observe] otlp_traces` naming a call the document does not declare.
    #[error(
        "[observe] otlp_traces exports traces to `{call}`, but no [http.{call}] table declares \
         that call"
    )]
    ObserveCall {
        /// The call it names.
        call: String,
    },
    /// An `[observe] otlp_traces` call whose method is not `POST`: each batch of traces is
    /// posted.
    #[error(
        "[http.{call}] is named by [observe] otlp_traces, which posts each batch of traces: its \
         method must be POST"
    )]
    ObserveMethod {
        /// The call.
        call: String,
    },
    /// An `[egress]` entry naming an event no component of the specification publishes.
    #[error(
        "[egress] posts {event}, but no component of the specification publishes an event of \
         that name"
    )]
    EgressUnpublished {
        /// The event.
        event: String,
    },
}

impl From<toml::de::Error> for EnvironmentError {
    fn from(error: toml::de::Error) -> Self {
        Self::Parse(malformed(&error))
    }
}

impl Environment {
    /// Parses and checks an environment document.
    pub fn parse(text: &str) -> Result<Self, EnvironmentError> {
        let environment: Self = toml::from_str(text)?;
        if environment.format != FORMAT {
            return Err(EnvironmentError::Format {
                found: environment.format,
            });
        }
        if let Some((capability, _)) = environment
            .provides
            .iter()
            .find(|(_, implementations)| implementations.is_empty())
        {
            return Err(EnvironmentError::EmptyList {
                capability: capability.clone(),
            });
        }
        environment.check_egress()?;
        environment.check_observe()?;
        environment.check_http()?;
        if let Some(decisions) = &environment.decisions
            && !environment
                .provides
                .iter()
                .any(|(capability, implementations)| {
                    capability.starts_with(Capability::EXTERNAL_PREFIX)
                        && implementations
                            .first()
                            .is_some_and(|name| name == DECISIONS_FILE)
                })
        {
            return Err(EnvironmentError::DecisionsUnbound {
                file: decisions.file.clone(),
            });
        }
        Ok(environment)
    }

    /// Refuses an `[egress]` entry naming a call the document does not declare, or one whose
    /// method is not `POST`.
    fn check_egress(&self) -> Result<(), EnvironmentError> {
        for (event, call) in &self.egress {
            let Some(declared) = self.http.get(call) else {
                return Err(EnvironmentError::EgressCall {
                    event: event.clone(),
                    call: call.clone(),
                });
            };
            if !declared.method.eq_ignore_ascii_case("POST") {
                return Err(EnvironmentError::EgressMethod { call: call.clone() });
            }
        }
        Ok(())
    }

    /// Refuses an `[observe] otlp_traces` naming a call the document does not declare, or one
    /// whose method is not `POST`.
    fn check_observe(&self) -> Result<(), EnvironmentError> {
        let Some(call) = self.otlp_traces() else {
            return Ok(());
        };
        let Some(declared) = self.http.get(call) else {
            return Err(EnvironmentError::ObserveCall {
                call: call.to_owned(),
            });
        };
        if !declared.method.eq_ignore_ascii_case("POST") {
            return Err(EnvironmentError::ObserveMethod {
                call: call.to_owned(),
            });
        }
        Ok(())
    }

    /// Each event the `[egress]` table binds, with the component of `ir` that publishes it and
    /// the call it is posted to, in event order.
    ///
    /// # Errors
    /// [`EnvironmentError::EgressUnpublished`] for an event no component of `ir` publishes.
    pub fn egress_of(&self, ir: &ess_compiler::EssIr) -> Result<Vec<Egress>, EnvironmentError> {
        self.egress
            .iter()
            .map(|(event, call)| egress(ir, event, call))
            .collect()
    }

    /// Each event of `events` posted to `call`, with the component of `ir` that publishes it,
    /// resolved as an `[egress]` entry is ([`Environment::egress_of`]); `None` stands for `*`,
    /// every event a component of `ir` publishes. The document is not read: a call named here
    /// need not be declared in it.
    ///
    /// # Errors
    /// [`EnvironmentError::EgressUnpublished`] for an event no component of `ir` publishes.
    pub fn egress_to(
        ir: &ess_compiler::EssIr,
        events: Option<&[String]>,
        call: &str,
    ) -> Result<Vec<Egress>, EnvironmentError> {
        match events {
            Some(events) => events.iter().map(|event| egress(ir, event, call)).collect(),
            None => Ok(ir
                .components()
                .values()
                .flat_map(|component| {
                    component.publishes.iter().map(|published| Egress {
                        event: published.to_string(),
                        component: component.name.as_str().to_owned(),
                        call: call.to_owned(),
                    })
                })
                .collect()),
        }
    }

    /// Refuses an `[http.<name>]` table no `external.` key, no `[egress]` entry and no
    /// `[observe]` key names, one another key names, one with no time to answer or more than
    /// [`MAX_TIMEOUT_MS`], one whose
    /// `backoff_cap_ms` is 0 or over [`MAX_BACKOFF_CAP_MS`], a URL carrying userinfo, a plain
    /// `http://` URL off loopback or with a `ca_file`, and a `secret_env` that is no variable
    /// name.
    fn check_http(&self) -> Result<(), EnvironmentError> {
        for (name, call) in &self.http {
            let naming: Vec<&String> = self
                .provides
                .iter()
                .filter(|(_, implementations)| implementations.contains(name))
                .map(|(capability, _)| capability)
                .collect();
            if let Some(capability) = naming
                .iter()
                .find(|capability| !capability.starts_with(Capability::EXTERNAL_PREFIX))
            {
                return Err(EnvironmentError::HttpNotExternal {
                    name: name.clone(),
                    capability: (*capability).clone(),
                });
            }
            if naming.is_empty()
                && !self.egress.values().any(|egress| egress == name)
                && self.otlp_traces() != Some(name.as_str())
            {
                return Err(EnvironmentError::HttpUnused { name: name.clone() });
            }
            if !(1..=MAX_TIMEOUT_MS).contains(&call.timeout_ms) {
                return Err(EnvironmentError::HttpTimeout {
                    name: name.clone(),
                    timeout_ms: call.timeout_ms,
                });
            }
            if !(1..=MAX_BACKOFF_CAP_MS).contains(&call.backoff_cap_ms) {
                return Err(EnvironmentError::HttpBackoffCap {
                    name: name.clone(),
                    backoff_cap_ms: call.backoff_cap_ms,
                });
            }
            if userinfo(&call.url) {
                return Err(EnvironmentError::UrlUserinfo { name: name.clone() });
            }
            if let Some(host) = plain_http_host(&call.url) {
                if !loopback_host(host) {
                    return Err(EnvironmentError::HttpOffHost { name: name.clone() });
                }
                if call.ca_file.is_some() {
                    return Err(EnvironmentError::HttpCaWithoutTls { name: name.clone() });
                }
            }
            if call
                .secret_env
                .as_deref()
                .is_some_and(|variable| !variable_name(variable))
            {
                return Err(EnvironmentError::SecretName { name: name.clone() });
            }
        }
        Ok(())
    }

    /// The implementations that provide `capability`, most preferred first: the exact key, or
    /// else the longest `prefix.*` key that covers it.
    pub fn implementations(&self, capability: &str) -> Option<&[String]> {
        if let Some(exact) = self.provides.get(capability) {
            return Some(exact);
        }
        self.provides
            .iter()
            .filter_map(|(key, implementations)| {
                let prefix = key.strip_suffix('*')?;
                (prefix.ends_with('.') && capability.starts_with(prefix))
                    .then_some((prefix.len(), implementations))
            })
            .max_by_key(|(length, _)| *length)
            .map(|(_, implementations)| implementations.as_slice())
    }
}

/// `event` posted to `call`, with the component of `ir` that publishes it.
fn egress(ir: &ess_compiler::EssIr, event: &str, call: &str) -> Result<Egress, EnvironmentError> {
    let component = ir
        .components()
        .values()
        .find(|component| {
            component
                .publishes
                .iter()
                .any(|published| published.to_string() == event)
        })
        .ok_or_else(|| EnvironmentError::EgressUnpublished {
            event: event.to_owned(),
        })?;
    Ok(Egress {
        event: event.to_owned(),
        component: component.name.as_str().to_owned(),
        call: call.to_owned(),
    })
}

/// `error` without the source it quotes: TOML's message, every `"..."` in it and every `` `...` ``
/// holding an `@` elided, then the line and column its first line names. A document is refused
/// as TOML before any `[http]` check runs, so its refusal must not print a URL's userinfo.
fn malformed(error: &toml::de::Error) -> String {
    let message = elided(error.message().trim_end());
    let rendered = error.to_string();
    match rendered
        .lines()
        .next()
        .and_then(|first| first.strip_prefix("TOML parse error at "))
    {
        Some(at) => format!("{message} (at {at})"),
        None => message,
    }
}

/// `message` with the inside of every `"..."` elided, and of every `` `...` `` that holds an
/// `@`: a value TOML or serde quotes back.
fn elided(message: &str) -> String {
    let mut shown = String::with_capacity(message.len());
    let mut rest = message;
    while let Some(start) = rest.find(['"', '`']) {
        let quote = rest[start..].chars().next().unwrap_or('"');
        shown.push_str(&rest[..=start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find(quote) else {
            shown.push_str(if quote == '"' || after.contains('@') {
                "…"
            } else {
                after
            });
            return shown;
        };
        let inside = &after[..end];
        if quote == '"' || inside.contains('@') {
            shown.push('…');
        } else {
            shown.push_str(inside);
        }
        shown.push(quote);
        rest = &after[end + 1..];
    }
    shown.push_str(rest);
    shown
}

/// Whether `url`'s authority carries userinfo: an `@` before the first `/`, `?` or `#` after the
/// scheme.
fn userinfo(url: &str) -> bool {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?', '#'])
        .next()
        .is_some_and(|authority| authority.contains('@'))
}

/// The host of a plain `http://` URL (scheme in any case), as written: `[::1]` keeps its
/// brackets. `None` for any other scheme.
fn plain_http_host(url: &str) -> Option<&str> {
    let (scheme, rest) = url.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = match authority.strip_prefix('[') {
        Some(inside) => inside
            .find(']')
            .map_or(authority, |end| &authority[..end + 2]),
        None => authority.split(':').next().unwrap_or_default(),
    };
    Some(host)
}

/// Whether `host`, as a URL writes it, names this host only: `localhost` (in any case), an IPv4
/// address in `127.0.0.0/8`, or `[::1]`. Nothing is resolved; any other spelling is not loopback.
pub fn loopback_host(host: &str) -> bool {
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    if let Some(inside) = host
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        return inside
            .parse::<std::net::Ipv6Addr>()
            .is_ok_and(|address| address == std::net::Ipv6Addr::LOCALHOST);
    }
    host.parse::<std::net::Ipv4Addr>()
        .is_ok_and(|address| address.is_loopback())
}

/// Whether `name` is a portable environment variable name: ASCII letters, digits and `_`, not
/// starting with a digit.
fn variable_name(name: &str) -> bool {
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && characters.all(|rest| rest.is_ascii_alphanumeric() || rest == '_')
}

#[cfg(test)]
mod tests {
    use super::{Environment, EnvironmentError, HttpCall};

    const HEAD: &str = "format = \"spindle-environment/1\"\nname = \"approvals\"\nos = \"linux\"\narch = \"x86_64\"\n\n";

    fn parse(rest: &str) -> Result<Environment, EnvironmentError> {
        Environment::parse(&format!("{HEAD}{rest}"))
    }

    #[test]
    fn an_external_key_may_name_an_http_call() {
        let environment = parse(
            "[provides]\n\"external.shop.Place.approved\" = [\"approvals\"]\n\n\
             [http.approvals]\nmethod = \"POST\"\nurl = \"http://127.0.0.1:8080/approvals\"\n\
             timeout_ms = 2000\nsecret_env = \"APPROVALS_TOKEN\"\n",
        )
        .expect("the document parses");
        assert_eq!(
            environment.http.get("approvals"),
            Some(&HttpCall {
                method: "POST".to_owned(),
                url: "http://127.0.0.1:8080/approvals".to_owned(),
                timeout_ms: 2000,
                backoff_cap_ms: super::BACKOFF_CAP_MS,
                secret_env: Some("APPROVALS_TOKEN".to_owned()),
                ca_file: None,
            })
        );
        assert_eq!(
            environment.implementations("external.shop.Place.approved"),
            Some(&["approvals".to_owned()][..])
        );
    }

    #[test]
    fn a_document_without_http_reads_and_writes_as_before() {
        let environment =
            parse("[provides]\n\"external.*\" = [\"operator-prompt\"]\n").expect("it parses");
        assert!(environment.http.is_empty());
        let written = toml::to_string(&environment).expect("it serialises");
        assert!(!written.contains("http"), "{written}");
    }

    #[test]
    fn a_seed_table_names_its_file_and_nothing_else() {
        let seeded = parse("[seed]\nfile = \"seed/roles.json\"\n").expect("it parses");
        assert_eq!(
            seeded.seed,
            Some(super::SeedFile {
                file: "seed/roles.json".to_owned()
            })
        );
        assert!(parse("").expect("it parses").seed.is_none());
        assert!(matches!(
            parse("[seed]\nfile = \"a.json\"\nfatal = true\n"),
            Err(EnvironmentError::Parse(_))
        ));
    }

    #[test]
    fn a_decisions_table_names_its_file() {
        let bound = parse(
            "[provides]\n\"external.*\" = [\"decisions-file\"]\n\n\
             [decisions]\nfile = \"decisions/answers.toml\"\n",
        )
        .expect("it parses");
        assert_eq!(
            bound.decisions,
            Some(super::DecisionsFile {
                file: "decisions/answers.toml".to_owned()
            })
        );
        let written = toml::to_string(&bound).expect("it serialises");
        assert_eq!(
            Environment::parse(&written).expect("it reads back"),
            bound,
            "{written}"
        );
        let plain = parse("").expect("it parses");
        assert!(plain.decisions.is_none());
        let written = toml::to_string(&plain).expect("it serialises");
        assert!(!written.contains("decisions"), "{written}");
        assert!(matches!(
            parse(
                "[provides]\n\"external.*\" = [\"decisions-file\"]\n\n\
                 [decisions]\nfile = \"a.toml\"\nfatal = true\n"
            ),
            Err(EnvironmentError::Parse(_))
        ));
    }

    #[test]
    fn a_decisions_table_no_external_key_binds_is_refused() {
        for provides in [
            "",
            "[provides]\n\"external.*\" = [\"operator-prompt\"]\n",
            "[provides]\nchannel = [\"decisions-file\"]\n\"external.*\" = [\"operator-prompt\"]\n",
        ] {
            let refused = parse(&format!(
                "{provides}\n[decisions]\nfile = \"answers.toml\"\n"
            ));
            let Err(error) = refused else {
                panic!("{provides}: a table nothing binds is refused: {refused:?}");
            };
            assert!(
                matches!(error, EnvironmentError::DecisionsUnbound { ref file } if file == "answers.toml"),
                "{provides}: {error:?}"
            );
            assert!(
                error.to_string().contains("decisions-file"),
                "{provides}: the refusal names the implementation: {error}"
            );
        }
        let exact = parse(
            "[provides]\n\"external.*\" = [\"operator-prompt\"]\n\
             \"external.shop.Place.approved\" = [\"decisions-file\"]\n\n\
             [decisions]\nfile = \"answers.toml\"\n",
        );
        assert!(exact.is_ok(), "an exact external key binds it: {exact:?}");
        let unbound = parse("[provides]\n\"external.*\" = [\"decisions-file\"]\n")
            .expect("a binding with no table parses: --decisions names the file");
        assert!(unbound.decisions.is_none());
    }

    #[test]
    fn a_decisions_table_whose_file_is_only_a_later_preference_is_refused() {
        let refused = parse(
            "[provides]\n\"external.*\" = [\"operator-prompt\", \"decisions-file\"]\n\n\
             [decisions]\nfile = \"answers.toml\"\n",
        );
        assert!(
            matches!(refused, Err(EnvironmentError::DecisionsUnbound { ref file }) if file == "answers.toml"),
            "admission binds the first name, so the file would never be read: {refused:?}"
        );
    }

    #[test]
    fn an_http_call_no_external_key_names_is_refused() {
        let unused = parse(
            "[provides]\n\"external.*\" = [\"operator-prompt\"]\n\n\
             [http.approvals]\nmethod = \"POST\"\nurl = \"http://127.0.0.1:1/\"\ntimeout_ms = 1\n",
        );
        assert!(
            matches!(unused, Err(EnvironmentError::HttpUnused { ref name }) if name == "approvals"),
            "{unused:?}"
        );
        let elsewhere = parse(
            "[provides]\nchannel = [\"approvals\"]\n\"external.*\" = [\"approvals\"]\n\n\
             [http.approvals]\nmethod = \"POST\"\nurl = \"http://127.0.0.1:1/\"\ntimeout_ms = 1\n",
        );
        assert!(
            matches!(
                elsewhere,
                Err(EnvironmentError::HttpNotExternal { ref capability, .. }) if capability == "channel"
            ),
            "{elsewhere:?}"
        );
    }

    #[test]
    fn an_http_call_with_no_time_or_a_secret_in_place_of_its_variable_is_refused() {
        let call = |extra: &str| {
            parse(&format!(
                "[provides]\n\"external.*\" = [\"approvals\"]\n\n[http.approvals]\n\
                 method = \"POST\"\nurl = \"http://127.0.0.1:1/\"\n{extra}"
            ))
        };
        assert!(matches!(
            call("timeout_ms = 0\n"),
            Err(EnvironmentError::HttpTimeout { .. })
        ));
        let pasted = call("timeout_ms = 10\nsecret_env = \"s3cr3t-t0ken.value\"\n");
        let Err(error) = pasted else {
            panic!("a secret in place of a variable name is refused: {pasted:?}");
        };
        assert!(matches!(error, EnvironmentError::SecretName { .. }));
        assert!(
            !error.to_string().contains("s3cr3t"),
            "the refusal never repeats the value: {error}"
        );
        assert!(matches!(
            call("timeout_ms = 10\nheaders = {}\n"),
            Err(EnvironmentError::Parse(_))
        ));
    }

    #[test]
    fn a_timeout_above_the_maximum_is_refused() {
        let call = |timeout_ms: u64| {
            parse(&format!(
                "[provides]\n\"external.*\" = [\"approvals\"]\n\n[http.approvals]\n\
                 method = \"POST\"\nurl = \"http://127.0.0.1:1/\"\ntimeout_ms = {timeout_ms}\n"
            ))
        };
        assert!(call(super::MAX_TIMEOUT_MS).is_ok());
        let over = call(super::MAX_TIMEOUT_MS + 1);
        assert!(
            matches!(over, Err(EnvironmentError::HttpTimeout { ref name, .. }) if name == "approvals"),
            "{over:?}"
        );
    }

    #[test]
    fn a_url_carrying_userinfo_is_refused_without_repeating_it() {
        for url in [
            "http://desk-user:desk-password@127.0.0.1:1/approvals",
            "http://desk-password@127.0.0.1:1/",
            "HTTP://u:desk-password@127.0.0.1:1?q=a@b",
        ] {
            let refused = parse(&format!(
                "[provides]\n\"external.*\" = [\"approvals\"]\n\n[http.approvals]\n\
                 method = \"POST\"\nurl = \"{url}\"\ntimeout_ms = 10\n"
            ));
            let Err(error) = refused else {
                panic!("a URL with userinfo is refused: {url}");
            };
            assert!(
                matches!(error, EnvironmentError::UrlUserinfo { ref name } if name == "approvals"),
                "{error:?}"
            );
            assert!(
                !error.to_string().contains("desk-password"),
                "the refusal never repeats the credential: {error}"
            );
        }
        let query = parse(
            "[provides]\n\"external.*\" = [\"approvals\"]\n\n[http.approvals]\n\
             method = \"POST\"\nurl = \"http://127.0.0.1:1/a?to=x@y\"\ntimeout_ms = 10\n",
        );
        assert!(
            query.is_ok(),
            "an @ after the authority is no userinfo: {query:?}"
        );
    }

    /// story:otlp-trace-export D2: a call `[observe] otlp_traces` names is used, though no
    /// `external.` key and no `[egress]` entry names it.
    #[test]
    fn an_otlp_traces_call_is_used() {
        let environment = parse(
            "[provides]\n\"external.*\" = [\"operator-prompt\"]\n\n\
             [observe]\notlp_traces = \"collector\"\n\n\
             [http.collector]\nmethod = \"POST\"\nurl = \"http://127.0.0.1:4318/v1/traces\"\n\
             timeout_ms = 2000\n",
        )
        .expect("the document parses");
        assert_eq!(
            environment
                .observe
                .as_ref()
                .and_then(|observe| observe.otlp_traces.as_deref()),
            Some("collector")
        );
        let written = toml::to_string(&environment).expect("it serialises");
        assert_eq!(
            Environment::parse(&written).expect("it reads back"),
            environment,
            "{written}"
        );
        assert!(parse("").expect("it parses").observe.is_none());
    }

    #[test]
    fn an_undeclared_otlp_traces_call_is_refused() {
        let refused = parse(
            "[provides]\n\"external.*\" = [\"operator-prompt\"]\n\n\
             [observe]\notlp_traces = \"nosuch\"\n",
        );
        let Err(error) = refused else {
            panic!("a call the document does not declare is refused: {refused:?}");
        };
        let shown = error.to_string();
        assert!(
            shown.contains("[observe]") && shown.contains("nosuch"),
            "the refusal names the table and the call: {shown}"
        );
    }

    #[test]
    fn an_otlp_traces_call_not_post_is_refused() {
        let refused = parse(
            "[provides]\n\"external.*\" = [\"operator-prompt\"]\n\n\
             [observe]\notlp_traces = \"collector\"\n\n\
             [http.collector]\nmethod = \"GET\"\nurl = \"http://127.0.0.1:4318/v1/traces\"\n\
             timeout_ms = 2000\n",
        );
        let Err(error) = refused else {
            panic!("a call that is not POST is refused: {refused:?}");
        };
        let shown = error.to_string();
        assert!(
            shown.contains("collector") && shown.contains("POST"),
            "the refusal names the call: {shown}"
        );
        assert!(
            !matches!(error, EnvironmentError::Parse(_)),
            "refused by its check, not as TOML: {shown}"
        );
    }

    /// Guard: `[observe]` holds `otlp_traces` alone.
    #[test]
    fn an_unknown_observe_key_is_refused() {
        let refused = parse(
            "[provides]\n\"external.*\" = [\"collector\"]\n\n\
             [observe]\ntraces = \"collector\"\n\n\
             [http.collector]\nmethod = \"POST\"\nurl = \"http://127.0.0.1:4318/v1/traces\"\n\
             timeout_ms = 2000\n",
        );
        assert!(
            matches!(refused, Err(EnvironmentError::Parse(_))),
            "{refused:?}"
        );
    }

    #[test]
    fn a_document_toml_cannot_read_is_refused_without_quoting_its_source() {
        let url = "http://desk-user:desk-password@127.0.0.1:1/approvals";
        let head = "[provides]\n\"external.*\" = [\"approvals\"]\n\n[http]\n";
        for (mistake, row) in [
            (
                "a negative timeout",
                format!("approvals = {{ method = \"POST\", url = \"{url}\", timeout_ms = -1 }}"),
            ),
            (
                "no timeout",
                format!("approvals = {{ method = \"POST\", url = \"{url}\" }}"),
            ),
            (
                "a misspelt key",
                format!("approvals = {{ method = \"POST\", url = \"{url}\", timeout = 1 }}"),
            ),
            (
                "a bad escape",
                format!("approvals = {{ method = \"POST\", url = \"{url}\\q\", timeout_ms = 1 }}"),
            ),
            (
                "the URL where a number belongs",
                format!("approvals = {{ method = \"POST\", url = \"x\", timeout_ms = \"{url}\" }}"),
            ),
            (
                "the URL as a key",
                format!(
                    "approvals = {{ method = \"POST\", url = \"x\", timeout_ms = 1, \"{url}\" = 1 }}"
                ),
            ),
            (
                "the URL as a number",
                format!("approvals = {{ method = \"POST\", url = {url}, timeout_ms = 1 }}"),
            ),
        ] {
            let refused = parse(&format!("{head}{row}\n"));
            let Err(error @ EnvironmentError::Parse(_)) = refused else {
                panic!("{mistake}: TOML cannot read it: {refused:?}");
            };
            let shown = error.to_string();
            assert!(
                !shown.contains("desk-password"),
                "{mistake}: the refusal quotes the credential: {shown}"
            );
            assert!(
                shown.contains("line 10"),
                "{mistake}: the refusal says where: {shown}"
            );
            assert!(
                std::error::Error::source(&error).is_none(),
                "{mistake}: no cause chain carries TOML's error, which quotes the source line"
            );
        }
    }
}
