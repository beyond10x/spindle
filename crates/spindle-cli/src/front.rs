//! `run --front` (`story:front-ingress`): no component runs in this process. It serves every
//! command and view route of the components reached over the network, as a served run's listener
//! serves them, and forwards each request to the process of the component whose surface carries
//! the route, at the ingress `SPINDLE_INGRESS_OF_<COMPONENT>` names, with the token of the setting
//! `ingress_token`.
//!
//! The front proves each request's caller with the sources a served run has and checks it and the
//! grant before it forwards anything ([`spindle_ingress::Exchange::answered_as`], D3); the caller
//! travels to the component in [`CALLER_HEADER`] beside the secret of `--front-secret`, which the
//! component trusts (`run --component --trusted-caller-header`, D2). Each forward runs on a thread
//! of its own, so a slow component holds no other's request (D6). It answers `GET /api/model` and
//! `GET /api/served` itself and every other console route `501` (D4). The forwarder lives here, on
//! the hyper client this crate has, so `spindle-ingress` keeps a server-only hyper (D7).

use std::collections::BTreeMap;
use std::io::Write;
use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Bytes;
use hyper::header::{AUTHORIZATION, CONTENT_TYPE, HOST, HeaderValue};
use hyper::{Method, Request};
use hyper_util::rt::TokioIo;
use serde_json::json;
use spindle_ingress::{Answer, Caller, Console, Exchange, Limits, Listener, Response, Surface};
use spindle_spec::EssIr;
use spindle_target::{ENV_INGRESS_OF_PREFIX, ENV_SETTING_PREFIX, env_name};

use crate::log;
use crate::serve::SecretSource;
use crate::{SIGNAL_POLL, SIGNALLED, signals, stopping_on};

/// The header the front sends the caller it proved in, `{"actor", "caller"}`, as
/// `--trusted-caller-header` reads it on the component.
pub(crate) const CALLER_HEADER: &str = "Spindle-Caller";

/// The most bytes of a component's answer the front reads; a longer one answers `502`.
const ANSWER_LIMIT: usize = 16 << 20;

/// What `run --front` serves with.
pub(crate) struct Fronting<'a> {
    /// The components reached over the network ([`crate::serve::networked`]), whose routes the
    /// front serves.
    pub components: Vec<String>,
    pub address: IpAddr,
    pub port: u16,
    /// What `ingress.network` is bound to; `http-loopback` adds the console routes where
    /// `console` holds.
    pub ingress: &'a str,
    pub console: bool,
    pub callers: Vec<Caller>,
    pub caller_header: Option<&'a str>,
    pub proxy_secret: Option<(SecretSource<'a>, String)>,
    pub secret_header: Option<&'a str>,
    pub tokens: Option<(&'a Path, Arc<crate::token::Verifier>)>,
    pub tls: Option<Arc<rustls::ServerConfig>>,
    /// The secret of `--front-secret`, sent to each component beside the caller; given exactly
    /// where the front has a caller source.
    pub front_secret: Option<String>,
    pub drain: Duration,
    pub limits: Limits,
}

/// The secret in the file of `--front-secret`, read as `--trusted-caller-secret`'s is
/// ([`crate::serve::secret`]).
///
/// # Errors
/// A file that cannot be read as UTF-8, is empty once one newline is dropped, or holds a byte that
/// is no visible ASCII character.
pub(crate) fn secret(path: &Path) -> Result<String> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading --front-secret {}", path.display()))?;
    crate::serve::secret(&text, &format!("--front-secret {}", path.display()))
}

/// Where the front reaches each component: the address of every component's ingress, read from
/// `SPINDLE_INGRESS_OF_<COMPONENT>`, and the token from the setting `ingress_token`, each read by
/// `variable`.
///
/// # Errors
/// Naming every component whose variable is unset, not UTF-8, not one address or off loopback,
/// and the token's variable where it is unset or empty.
fn reached(
    components: &[String],
    variable: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Result<(BTreeMap<String, SocketAddr>, String)> {
    let mut addresses = BTreeMap::new();
    let mut missing = Vec::new();
    for component in components {
        let name = format!("{ENV_INGRESS_OF_PREFIX}{}", env_name(component));
        let Some(value) = variable(&name) else {
            missing.push(format!("{component}: {name} is not set"));
            continue;
        };
        let Some(value) = value.to_str() else {
            missing.push(format!("{component}: {name} is not UTF-8"));
            continue;
        };
        match value.trim().parse::<SocketAddr>() {
            Ok(address) if address.ip().is_loopback() => {
                addresses.insert(component.clone(), address);
            }
            Ok(_) => missing.push(format!(
                "{component}: {name}={value} is not a loopback address, and a component's \
                 ingress listens on 127.0.0.1 only"
            )),
            Err(error) => missing.push(format!(
                "{component}: {name}={value} is not an address: {error}"
            )),
        }
    }
    let token_variable = format!(
        "{ENV_SETTING_PREFIX}{}",
        env_name(spindle_control::INGRESS_TOKEN_SETTING)
    );
    let token = variable(&token_variable)
        .and_then(|token| token.into_string().ok())
        .filter(|token| !token.is_empty());
    if token.is_none() {
        missing.push(format!(
            "the token every forwarded request carries: {token_variable} is not set"
        ));
    }
    match token {
        Some(token) if missing.is_empty() => Ok((addresses, token)),
        _ => bail!(
            "the front has no ingress to forward to for:\n  {}",
            missing.join("\n  ")
        ),
    }
}

/// The surface the front serves: the routes of `fronting.components` as each component's own
/// surface has them, with the caller source the front is given, and the console routes where it
/// serves them. Each route reaches its own component alone, as that component's process runs it:
/// a view that reads an entity another component owns is named not served, and its read is still
/// forwarded and answered by the component (`story:cross-component-view-refused`, D2).
fn surface(ir: &EssIr, fronting: &Fronting<'_>) -> Result<Surface> {
    let components = &fronting.components;
    let alone = std::collections::BTreeSet::new();
    let reaching = Surface::reaching(&alone);
    let surface = match (
        fronting.caller_header,
        &fronting.proxy_secret,
        &fronting.tokens,
    ) {
        (None, _, Some((_, verifier))) => reaching.verifying_tokens(
            ir,
            components,
            None,
            Arc::clone(verifier) as Arc<dyn spindle_ingress::CallerToken>,
        )?,
        (Some(header), Some((_, secret)), _) => {
            let proving = reaching.proving_callers(ir, components, None, header, secret)?;
            match fronting.secret_header {
                Some(name) => proving.secret_header(name).map_err(|refused| {
                    anyhow::anyhow!(
                        "--trusted-caller-secret-header {name} and --trusted-caller-header \
                         {header}: {refused}"
                    )
                })?,
                None => proving,
            }
        }
        (Some(header), None, _) => {
            bail!("--trusted-caller-header {header} needs --trusted-caller-secret <FILE>")
        }
        (None, _, None) => reaching.fixing_callers(ir, components, None, &fronting.callers)?,
    };
    // As on a served run, a route at a console path exits 1 with the console on or off.
    let consoled = surface.clone().with_console(fronting.ingress)?;
    let surface = if fronting.console { consoled } else { surface };
    Ok(surface.limited(fronting.limits))
}

/// Serves `fronting.components` of `ir` as their front until SIGINT or SIGTERM, exiting 130 or
/// 143; see the `run` command's help.
///
/// Before it listens it checks each fixed caller against the model, reads every component's
/// address and the token ([`reached`]) and builds its surface, each refusal exiting 1. It prints
/// `{"listening", "components"}` once listening. Each request for a command or view is checked as
/// a served run checks it and, where it is not refused, forwarded on a thread of its own
/// ([`forward`]); `GET /api/model` and `GET /api/served` are answered here and every other
/// console route `501`. Once a signal arrives the listener stops taking work, and the run answers
/// the requests already queued and waits for the forwards under way, for at most
/// `fronting.drain`, before it closes the listener.
pub(crate) fn serve(ir: EssIr, fronting: Fronting<'_>) -> Result<ExitCode> {
    for caller in &fronting.callers {
        crate::serve::fixed(&ir, caller)?;
    }
    let (addresses, token) = reached(&fronting.components, |name| std::env::var_os(name))?;
    let surface = surface(&ir, &fronting)?;
    for line in surface.report() {
        log::warn(line).write();
    }
    if surface.serves_nothing() {
        bail!(Surface::serves_nothing_reason(&fronting.components));
    }
    for (component, address) in &addresses {
        log::info(format!(
            "the routes of {component} are forwarded to its ingress at {address}"
        ))
        .field("component", component.as_str())
        .write();
    }
    if let (Some(header), Some((source, _))) = (fronting.caller_header, &fronting.proxy_secret) {
        log::info(format!(
            "each request's caller is read from its {header} header (--trusted-caller-header) \
             where it carries the proxy's secret, read from {source}, in its {} header, and sent \
             on to the component in {CALLER_HEADER} beside the secret of --front-secret",
            surface.proxy_secret_header()
        ))
        .write();
    }
    if let Some((_, verifier)) = &fronting.tokens {
        log::info(verifier.describe()).write();
    }
    for caller in &fronting.callers {
        log::warn(format!(
            "fixed actor {} (--fixed-actor, --fixed-caller) is sent on to the components in \
             {CALLER_HEADER}: a test backend, not authentication",
            caller.actor
        ))
        .write();
    }
    let model = spindle_ingress::console::model(&ir);
    let served = spindle_ingress::console::served(&surface).to_string();
    let forwarding = Arc::new(Forwarding {
        addresses,
        token,
        secret: fronting.front_secret.clone(),
        request_time: fronting.limits.request_time,
    });
    let signalled = signals()?;
    let listener = Listener::bind_on(
        fronting.address,
        fronting.port,
        surface,
        fronting.tls.clone(),
    )
    .context("binding the HTTP listener")?;
    stopping_on(&listener.stopping())?;
    crate::serve::listening(&listener, &fronting.components)?;
    let stopping = listener.stopping();
    let under_way = Arc::new(AtomicUsize::new(0));
    let mut draining: Option<(ExitCode, Option<Instant>)> = None;
    let code = loop {
        match draining {
            Some((code, Some(until))) if Instant::now() >= until => break code,
            Some(_) => {}
            None => {
                let signal = signalled.load(Ordering::SeqCst);
                if signal != 0 {
                    stopping.store(true, Ordering::SeqCst);
                    let signal = u8::try_from(signal).unwrap_or(u8::MAX - SIGNALLED);
                    let code = ExitCode::from(SIGNALLED.saturating_add(signal));
                    draining = Some((code, Instant::now().checked_add(fronting.drain)));
                    continue;
                }
            }
        }
        let Some(exchange) = listener.next(SIGNAL_POLL) else {
            match draining {
                Some((code, _)) if under_way.load(Ordering::SeqCst) == 0 => break code,
                _ => continue,
            }
        };
        if let Some(console) = exchange.console() {
            match console {
                Console::Model => exchange.reply(found(&model)),
                Console::Served => exchange.reply(found(&served)),
                other => exchange.respond(Answer::unfinished(
                    format!("{other} is not served by the front of a split run"),
                    false,
                )),
            }
            continue;
        }
        match exchange.answered_as(&ir) {
            None => {
                let path = exchange.path().to_owned();
                exchange.respond(Answer::refusal(404, format!("no route serves {path}")));
            }
            Some(Err(refusal)) => exchange.respond(refusal),
            Some(Ok(caller)) => {
                let forwarding = Arc::clone(&forwarding);
                let counted = Arc::clone(&under_way);
                counted.fetch_add(1, Ordering::SeqCst);
                let (sender, received) = std::sync::mpsc::channel::<Exchange>();
                let started = std::thread::Builder::new()
                    .name("spindle-front".to_owned())
                    .spawn(move || {
                        if let Ok(exchange) = received.recv() {
                            forwarding.forward(exchange, caller.as_ref());
                        }
                        counted.fetch_sub(1, Ordering::SeqCst);
                    });
                match started {
                    Ok(_) => {
                        let _ = sender.send(exchange);
                    }
                    Err(error) => {
                        under_way.fetch_sub(1, Ordering::SeqCst);
                        exchange.respond(Answer::busy(format!(
                            "the front could not start a forward: {error}"
                        )));
                    }
                }
            }
        }
    };
    stopping.store(true, Ordering::SeqCst);
    listener.close(crate::serve::CLOSE_GRACE);
    std::io::stdout().flush()?;
    Ok(code)
}

/// `200` with `body` as it is.
fn found(body: &str) -> Response {
    Response {
        status: 200,
        allow: None,
        panel: false,
        metrics: false,
        headers: Vec::new(),
        body: body.to_owned(),
    }
}

/// Where and how the front forwards each request.
struct Forwarding {
    addresses: BTreeMap<String, SocketAddr>,
    token: String,
    secret: Option<String>,
    /// The front's request time ([`Limits::request_time`]): a forward still waiting then is given
    /// up, its request answered `504` by the listener.
    request_time: Duration,
}

/// Why a forward got no answer.
enum Unanswered {
    /// No connection was made: nothing was sent.
    Unreached(String),
    /// The request was or may have been written, and no HTTP answer came back.
    Lost(String),
    /// The component answered with this status and a body over [`ANSWER_LIMIT`].
    OverLimit(u16),
}

impl Forwarding {
    /// Forwards `exchange` to the component whose surface carries its route, as `caller` where
    /// one is given, and answers it with the component's answer: its status and body as they
    /// came. `503` `committed: false` where no connection is made; `502` `committed: "unknown"`
    /// where the request was written and no answer came back (D5); `502` naming the limit where
    /// the answer's body is over [`ANSWER_LIMIT`], `committed: false` for a view and `"unknown"`
    /// for a command.
    fn forward(&self, exchange: Exchange, caller: Option<&Caller>) {
        let Some(component) = exchange.route().map(|route| route.component.clone()) else {
            return exchange.respond(Answer::refusal(404, "no route serves this path"));
        };
        let Some(address) = self.addresses.get(&component).copied() else {
            return exchange.respond(Answer::busy(format!(
                "the front has no address for {component}"
            )));
        };
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(error) => {
                return exchange.respond(Answer::busy(format!(
                    "the front could not start a forward to {component}: {error}"
                )));
            }
        };
        let sent = runtime.block_on(async {
            tokio::time::timeout(self.request_time, self.send(&exchange, address, caller)).await
        });
        match sent {
            Ok(Ok((status, body))) => exchange.reply(Response {
                status,
                allow: None,
                panel: false,
                metrics: false,
                headers: Vec::new(),
                body,
            }),
            Ok(Err(Unanswered::Unreached(error))) => exchange.respond(Answer::busy(format!(
                "{component} did not answer at {address}: {error}"
            ))),
            Ok(Err(Unanswered::Lost(error))) => {
                let mut answer = Answer::unknown(format!(
                    "{component} took the request at {address} and gave no answer: {error}"
                ));
                answer.status = 502;
                exchange.respond(answer);
            }
            Ok(Err(Unanswered::OverLimit(status))) => {
                let detail = format!(
                    "{component} answered {status} at {address} with a body over the front's \
                     limit of 16 MiB ({ANSWER_LIMIT} bytes); the answer is not relayed"
                );
                let view = exchange
                    .route()
                    .is_some_and(|route| matches!(route.operation, ess_http::Operation::View(_)));
                let mut answer = if view {
                    Answer::busy(detail)
                } else {
                    Answer::unknown(detail)
                };
                answer.status = 502;
                exchange.respond(answer);
            }
            Err(_) => exchange.respond(Answer::refusal(
                504,
                format!(
                    "{component} did not answer within the request time of {:?}",
                    self.request_time
                ),
            )),
        }
    }

    /// The request of `exchange` sent to `address` on a connection of its own, as `caller`: its
    /// method, path, query, `Content-Type` and body, the component's `Host` and token, and the
    /// caller beside the front's secret; the status and body of the answer.
    async fn send(
        &self,
        exchange: &Exchange,
        address: SocketAddr,
        caller: Option<&Caller>,
    ) -> Result<(u16, String), Unanswered> {
        let stream = tokio::net::TcpStream::connect(address)
            .await
            .map_err(|error| Unanswered::Unreached(error.to_string()))?;
        let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
            .await
            .map_err(|error| Unanswered::Unreached(error.to_string()))?;
        let connection = tokio::spawn(connection);
        let request = self
            .request(exchange, address, caller)
            .map_err(Unanswered::Unreached)?;
        let response = sender
            .send_request(request)
            .await
            .map_err(|error| Unanswered::Lost(error.to_string()))?;
        let status = response.status().as_u16();
        let body = Limited::new(response.into_body(), ANSWER_LIMIT)
            .collect()
            .await
            .map_err(|error| {
                if error.is::<http_body_util::LengthLimitError>() {
                    Unanswered::OverLimit(status)
                } else {
                    Unanswered::Lost(error.to_string())
                }
            })?
            .to_bytes();
        connection.abort();
        let body = String::from_utf8(body.to_vec())
            .map_err(|_| Unanswered::Lost("its answer's body is not UTF-8".to_owned()))?;
        Ok((status, body))
    }

    /// The request forwarded for `exchange` to `address`; no header of the client's but its
    /// `Content-Type`.
    fn request(
        &self,
        exchange: &Exchange,
        address: SocketAddr,
        caller: Option<&Caller>,
    ) -> Result<Request<Full<Bytes>>, String> {
        let route = exchange.route().ok_or("no route")?;
        let method = Method::from_bytes(route.method.as_str().to_uppercase().as_bytes())
            .map_err(|error| error.to_string())?;
        let target = match exchange.query() {
            "" => exchange.path().to_owned(),
            query => format!("{}?{query}", exchange.path()),
        };
        let mut request = Request::builder()
            .method(method)
            .uri(target)
            .header(HOST, format!("127.0.0.1:{}", address.port()))
            .header(AUTHORIZATION, format!("Bearer {}", self.token));
        if let Some(content_type) = exchange.content_type() {
            request = request.header(
                CONTENT_TYPE,
                HeaderValue::from_str(content_type).map_err(|error| error.to_string())?,
            );
        }
        if let Some(caller) = caller {
            let sent = json!({"actor": caller.actor, "caller": caller.attributes}).to_string();
            request = request.header(CALLER_HEADER, sent);
        }
        if let Some(secret) = &self.secret {
            request = request.header(Surface::SECRET_HEADER, secret.as_str());
        }
        request
            .body(Full::new(Bytes::copy_from_slice(exchange.body())))
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variables(set: &[(&str, &str)]) -> impl Fn(&str) -> Option<std::ffi::OsString> {
        let set: Vec<(String, String)> = set
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        move |name| {
            set.iter()
                .find(|(given, _)| given == name)
                .map(|(_, value)| value.into())
        }
    }

    /// Every component without its address, one off loopback and a missing token are named in one
    /// refusal; with all of them given, each address is read.
    #[test]
    fn every_missing_ingress_is_named() {
        let components = [
            "rally-table".to_owned(),
            "ledger".to_owned(),
            "desk".to_owned(),
        ];
        let error = reached(
            &components,
            variables(&[
                ("SPINDLE_INGRESS_OF_DESK", "10.0.0.1:80"),
                ("SPINDLE_INGRESS_OF_LEDGER", "nowhere"),
            ]),
        )
        .expect_err("refused")
        .to_string();
        for named in [
            "SPINDLE_INGRESS_OF_RALLY_TABLE is not set",
            "SPINDLE_INGRESS_OF_LEDGER=nowhere is not an address",
            "SPINDLE_INGRESS_OF_DESK=10.0.0.1:80 is not a loopback address",
            "SPINDLE_SETTING_INGRESS_TOKEN is not set",
        ] {
            assert!(error.contains(named), "{named}: {error}");
        }
        let (addresses, token) = reached(
            &components[1..],
            variables(&[
                ("SPINDLE_INGRESS_OF_DESK", "127.0.0.1:7001"),
                ("SPINDLE_INGRESS_OF_LEDGER", "127.0.0.1:7002"),
                ("SPINDLE_SETTING_INGRESS_TOKEN", "t"),
            ]),
        )
        .expect("reached");
        assert_eq!(token, "t");
        assert_eq!(
            addresses.get("ledger").map(ToString::to_string).as_deref(),
            Some("127.0.0.1:7002")
        );
    }
}
