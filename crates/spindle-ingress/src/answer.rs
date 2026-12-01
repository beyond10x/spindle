//! One request's answer, from the host that runs the command or reads the view.

use std::borrow::Cow;

use ess_compiler::EssIr;
use ess_compiler::ir::{ResolvedCommand, ResolvedError, ResolvedField};
use ess_gen::http::{FORBIDDEN, NOT_GRANTED};
use ess_http::{
    AnswerSource, Body, Challenge, Encoding, Header, Operation, Param, RefusalBody, Unknown,
    ViewBody,
};
use serde_json::{Map, Value, json};
use spindle_host::{Failed, Host, HostError, Listed, Reader};
use spindle_kernel::{DeclaredError, Event, ExecuteError, Provenance, Sender, StoreError};

use crate::observe::{Answered, RefusedBound};
use crate::surface::{Caller, ECHOED, Route, Unserved, may_read, may_run, same_value};

/// What the refusal of a JSON body's key the command declares no input field for says between
/// the command and the key: the request log elides the key, which the caller sent
/// ([`crate::observe`]).
pub(crate) const NO_INPUT_FIELD: &str = " declares no input field ";

/// A status, the JSON body written under it, where it has one, and the response headers the
/// binding declares for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// The HTTP status.
    pub status: u16,
    /// The body, written as `application/json`; `None` for an answer with no body and no
    /// `Content-Type`, as a binding's `body: none` declares.
    pub body: Option<Value>,
    /// The response headers the binding declares for the outcome answered, as `(name, value)`
    /// in name order, each value one a header carries ([`declared_headers`]); empty for every
    /// other answer.
    pub headers: Vec<(String, String)>,
}

impl Answer {
    /// A refusal this surface makes rather than the specification, at `status`:
    /// `{"refused": <detail>}`, as ESS's served applications write one.
    pub fn refusal(status: u16, detail: impl Into<String>) -> Self {
        Self {
            status,
            body: Some(json!({"refused": detail.into()})),
            headers: Vec::new(),
        }
    }

    /// ESS's standard refusal for an actor no grant admits, on a command or a read-granted view:
    /// `403` `{"refused": "not granted", "actor": <actor>}`.
    pub fn not_granted(actor: &str) -> Self {
        Self {
            status: FORBIDDEN.parse().unwrap_or(403),
            body: Some(json!({"refused": NOT_GRANTED, "actor": actor})),
            headers: Vec::new(),
        }
    }

    /// ESS's standard refusal for a request authenticated as no caller, on a route whose requests
    /// prove their caller ([`Route::proves`]) where this one proves none: `403`
    /// `{"refused": "not granted", "actor": null}`.
    pub fn not_proven() -> Self {
        Self {
            status: FORBIDDEN.parse().unwrap_or(403),
            body: Some(json!({"refused": NOT_GRANTED, "actor": null})),
            headers: Vec::new(),
        }
    }

    /// The refusal of a request whose bearer token is missing or does not verify, on a surface
    /// made [`Surface::verifying_tokens`](crate::Surface::verifying_tokens): `401`
    /// `{"refused": "unauthenticated"}` with `WWW-Authenticate: Bearer`, before anything else of
    /// the request is read.
    pub fn unauthenticated() -> Self {
        Self {
            status: 401,
            body: Some(json!({"refused": "unauthenticated"})),
            headers: vec![("www-authenticate".to_owned(), "Bearer".to_owned())],
        }
    }

    /// The `501` the contract declares on every command: the realization is unfinished.
    /// `committed` says whether the command's effect was written before it stopped.
    pub fn unfinished(detail: impl Into<String>, committed: bool) -> Self {
        Self {
            status: 501,
            body: Some(json!({"refused": detail.into(), "committed": committed})),
            headers: Vec::new(),
        }
    }

    /// The `503` of a command whose store did not answer within its deadline
    /// ([`StoreError::Busy`]), as behind a lock another database session holds: nothing was
    /// written, so `committed` is `false`, and the same request may be sent again
    /// (`story:new-leader-write-while-old-paused`).
    pub fn busy(detail: impl Into<String>) -> Self {
        Self {
            status: 503,
            body: Some(json!({"refused": detail.into(), "committed": false})),
            headers: Vec::new(),
        }
    }

    /// The `500` of a command whose store cannot say whether its write landed
    /// ([`StoreError::Unknown`]), as a PostgreSQL commit whose deadline fired after COMMIT was
    /// sent: `committed` is the string `"unknown"`, never `false`, since the write may have
    /// landed, so a caller reads before it sends the same request again
    /// (`story:unknown-commit-answered-as-unknown`).
    pub fn unknown(detail: impl Into<String>) -> Self {
        Self {
            status: 500,
            body: Some(json!({"refused": detail.into(), "committed": "unknown"})),
            headers: Vec::new(),
        }
    }
}

/// Answers one request for `route`, whose path carries `carried`, whose query string (after the
/// `?`, still percent-encoded) is `query`, whose `Content-Type` is `content_type` and whose body
/// is `body`, by running it on `host`.
///
/// A command reads its input as its route's request declares ([`Route::encoding`]): by
/// default its body as a JSON object, the `{command}.Input` ESS publishes, less the fields the
/// path carries, an empty body the empty input and the `Content-Type` not read; for `form`, an
/// `application/x-www-form-urlencoded` body, any other `Content-Type` refused `400` as ESS's
/// served application refuses it; for `query`, the query string, the body not read. A `form` or
/// `query` value is read by its field's type as a path variable is. A field the command does not
/// declare, or one both the path and the request carry, is refused `400`. It answers the status the
/// route gives the outcome the model selected ([`Route::status`]: the binding's, else ESS's
/// derived one) with the envelope ESS publishes for it: `outcome`, `published` (each event as
/// `{"event", "payload"}`, in emit order), on a refusing outcome `error`, the error's
/// qualified name, with `payload` where the kernel determined its fields, none for the
/// `wrong_state:` answer to an identity no record carries, and on an outcome that
/// returns the command's response (`returns: true`, `200`) `response`, the values the kernel
/// chose for its declared fields, each under its wire name and written as ESS publishes it at
/// every depth. An outcome the binding answers with another body
/// ([`Route::body`]) answers its status with that body alone, as ESS's served application writes
/// it: `response` the command's response, `response.<field>` the value of that one field (`null`
/// where the outcome answers no response), `{<member>: error}` on a refusing outcome an object
/// whose `<member>` is the error's wire name beside the error's fields under their wire names, and
/// `none` no body and no `Content-Type`. A refusal answered so writes nothing, as under the
/// envelope. Beside either, an outcome the binding declares response headers for answers them
/// ([`Answer::headers`]), as ESS's served application writes them; one whose value, read from
/// the request or the outcome, a header cannot carry answers `501` naming the header, with
/// `committed` saying whether the outcome's effect was written, and none of its headers.
///
/// A view answers `200` with the body ESS publishes for it, `{"rows": [...]}`, every row it
/// holds for its parameters: those `carried` holds from the path, and those `query` holds
/// ([`Route::parameters`]), read by [`spindle_host::Host::list_with`]. A paged view answers the
/// page its page and size ask for, and `total` beside the rows where it declares `total: true`
/// ([`spindle_host::Host::listed_with`]). A required parameter left out, one
/// not of its declared type or breaking its newtype, a page without its size or one the view
/// refuses, or a malformed query value is refused `400`, naming it. A filter the model leaves
/// unknown for a row is refused, as ESS's interpreter refuses the read: `400` where an `Optional`
/// parameter the read left out leaves it unknown, naming the parameter and the two guarded forms
/// of the filter (`{all: [defined(param.<name>), <filter>]}` and
/// `{any: [{not: defined(param.<name>)}, <filter>]}`), and `501` for any other cause.
///
/// A body that is not a JSON object, or input the kernel refuses, is refused `400`. A command the
/// kernel does not run answers `501` with `committed: false`; one whose store did not answer
/// within its deadline answers `503` with `committed: false` ([`Answer::busy`]); one whose store
/// cannot say whether its write landed, as a PostgreSQL commit whose deadline fired after COMMIT
/// was sent, answers `500` with `committed: "unknown"` ([`Answer::unknown`]): the write may have
/// landed, so a caller reads before it sends again; one whose effect
/// was written and whose consequences could not be carried answers `501` with `committed: true`. A
/// view the host cannot answer is refused `501`, naming what it does not read.
///
/// A command is sent as the route's fixed caller ([`Route::caller`]), else as no caller. The grant
/// is checked first, as ESS's served surface checks it, before the body, the query string or the
/// path variables are read ([`Route::not_granted`]): a command the fixed actor's `may:` does not
/// name, or a read-granted view it may not read, answers ESS's standard refusal, `403`
/// `{"refused": "not granted", "actor": <actor>}`; without a fixed caller, a command some actor's
/// `may:` names, or a read-granted view, answers the refusal for a request authenticated as no
/// caller, `403` `{"refused": "not granted", "actor": null}`. Nothing is read or written. A
/// command and a view no actor's grant names are answered as no caller.
///
/// On a route whose requests prove their caller ([`Route::proves`]) this function is handed no
/// proof, so it answers every request `403` `{"refused": "not granted", "actor": null}`
/// ([`Answer::not_proven`]); the listener hands the router the caller each request proves.
///
/// An operation the route marks [`Unserved::Ingress`] answers `501` with `committed: false`,
/// naming the operation and what it uses, before the body is read or the host asked. A request
/// whose selected outcome the route refuses ([`Route::refused`]: one this ingress does not answer
/// as the binding lists it, or one the kernel does not take) answers `501` with
/// `committed: false`, naming the outcome and what it lacks, and nothing is minted or written;
/// every other outcome of the command answers as above.
pub fn answer(
    host: &mut Host,
    route: &Route,
    carried: &Map<String, Value>,
    query: &str,
    content_type: Option<&str>,
    body: &[u8],
) -> Answer {
    answered(host, route, carried, query, content_type, body).0
}

/// [`answer`], and every command a binding invoked on the way that did not execute: each was
/// dropped, and none runs again.
pub fn answered(
    host: &mut Host,
    route: &Route,
    carried: &Map<String, Value>,
    query: &str,
    content_type: Option<&str>,
    body: &[u8],
) -> (Answer, Vec<Failed>) {
    let (answer, failed, _) = answering(
        host,
        route,
        None,
        Carried::Read(carried),
        query,
        content_type,
        body,
    );
    (answer, failed)
}

/// The input a request's path carries in its route's variables: read by the router
/// ([`crate::Resolved::Found`]), or, on a route whose requests prove their caller
/// ([`Route::proves`]), the request's path itself, read only once the caller and its grant are
/// checked.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Carried<'a> {
    /// What the router read from the path.
    Read(&'a Map<String, Value>),
    /// The request's path, not yet read.
    Unread(&'a str),
}

/// [`answered`], and who answered: the model where the command's envelope found a status for the
/// outcome it selected, with that outcome and the events it published, or where the view gave
/// its rows; the ingress for every other answer.
///
/// On a route whose requests prove their caller ([`Route::proves`]) the request is sent or read
/// as `proven`, the caller its header proves ([`Caller::proven`]), once the model binds it
/// ([`Caller::binds`]); with no caller proven, or one the model does not bind, it is refused
/// [`Answer::not_proven`] before anything else is read, run or written. A command the proven
/// actor's `may:` does not name, or a read-granted view it may not read, answers
/// [`Answer::not_granted`] naming it, before its body, query string or path is read: the router
/// leaves the path unread on such a route ([`Carried::Unread`]).
pub(crate) fn answering(
    host: &mut Host,
    route: &Route,
    proven: Option<&Caller>,
    carried: Carried<'_>,
    query: &str,
    content_type: Option<&str>,
    body: &[u8],
) -> (Answer, Vec<Failed>, Answered) {
    let (caller, carried) = match answered_as(host.ir(), route, proven, carried) {
        Ok(answered_as) => answered_as,
        Err(refusal) => return (refusal, Vec::new(), Answered::ingress()),
    };
    match &route.operation {
        Operation::Command(command) => {
            let input = match (route.encoding(), route.bare_body()) {
                (Encoding::Json, Some((field, required))) => {
                    bare_input(field, required, body).map(|input| (input, None))
                }
                (Encoding::Json, None) => input(body).and_then(|input| {
                    let named = route.queried_member(&input).map(str::to_owned);
                    ignoring(route, &carried, input).map(|input| (input, named))
                }),
                (Encoding::Form, _) => form(route, &carried, content_type, body).map(|input| {
                    let named = route.queried_member(&input).map(str::to_owned);
                    (input, named)
                }),
                (Encoding::Query, _) => route
                    .flat_input(query, "query", &carried)
                    .map(|input| (input, None))
                    .map_err(|detail| Answer::refusal(400, detail)),
                (Encoding::Multipart, _) => Err(Answer::refusal(
                    501,
                    "a `multipart/form-data` request is not served".to_owned(),
                )),
            }
            .and_then(|(input, named)| beside(route, query, &carried, input, named.as_deref()));
            match input {
                Ok(input) => run(host, route, caller, command, &carried, input),
                Err(refusal) => (refusal, Vec::new(), Answered::ingress()),
            }
        }
        Operation::View(view) => {
            let (answer, answered) = match viewed(route, &carried, query) {
                Ok(given) => {
                    let rows = host.listed_with(view, &given);
                    listed(route, wired(host.ir(), view, rows))
                }
                Err(refusal) => (refusal, Answered::ingress()),
            };
            (answer, Vec::new(), answered)
        }
    }
}

/// [`answering`] for a request for the view route `route`, read beside the host's thread through
/// its `reader` ([`Reader::list_with`]): the caller proven, the grants checked and the parameters
/// read exactly as [`answering`] checks and reads them, before anything is read. `None` for a
/// route that is no view.
#[cfg_attr(not(feature = "listener"), allow(dead_code))]
pub(crate) fn reading(
    reader: &Reader,
    route: &Route,
    proven: Option<&Caller>,
    carried: Carried<'_>,
    query: &str,
) -> Option<(Answer, Answered)> {
    let Operation::View(view) = &route.operation else {
        return None;
    };
    let carried = match answered_as(reader.ir(), route, proven, carried) {
        Ok((_, carried)) => carried,
        Err(refusal) => return Some((refusal, Answered::ingress())),
    };
    Some(match viewed(route, &carried, query) {
        Ok(given) => listed(
            route,
            wired(reader.ir(), view, reader.listed_with(view, &given)),
        ),
        Err(refusal) => (refusal, Answered::ingress()),
    })
}

/// Who a request is answered as, and the input its path carries ([`answered_as`]).
pub(crate) type AnsweredAs<'a> = (Option<&'a Caller>, Cow<'a, Map<String, Value>>);

/// Who a request for `route` on a model `ir` is answered as, and the input its path carries: on
/// a route whose requests prove their caller, `proven` once the model binds it, and otherwise the
/// route's fixed caller, if any. The refusal, before anything is read, run or written, in this
/// order: [`Answer::not_proven`] where no caller is proven or the model does not bind it; the
/// grant check ([`granted`]), as ESS's served surface checks the grant first; and the `501` of an
/// operation this ingress does not route ([`Unserved::Ingress`]), so a granted command that reads
/// its caller, served without one, is refused `403` rather than naming what it reads. Only then
/// is a path the router left unread read ([`Carried::Unread`]), `400` for a variable that does
/// not read.
pub(crate) fn answered_as<'a>(
    ir: &EssIr,
    route: &'a Route,
    proven: Option<&'a Caller>,
    carried: Carried<'a>,
) -> Result<AnsweredAs<'a>, Answer> {
    let caller = if route.proves() {
        Some(
            proven
                .filter(|caller| caller.binds(ir))
                .ok_or_else(Answer::not_proven)?,
        )
    } else {
        route.caller()
    };
    granted(ir, route, caller)?;
    if let Some(unserved @ Unserved::Ingress(_)) = route.unserved() {
        return Err(Answer::unfinished(
            format!("{}: {unserved}", route.operation),
            false,
        ));
    }
    let carried = match carried {
        Carried::Read(carried) => Cow::Borrowed(carried),
        Carried::Unread(path) => Cow::Owned(
            route
                .read_path(path)
                .map_err(|why| Answer::refusal(400, why))?,
        ),
    };
    Ok((caller, carried))
}

/// ESS's grant check, before anything of the request is read: a route the check refuses
/// whatever the request ([`Route::not_granted`]) answers [`Answer::not_granted`] naming the fixed
/// caller's actor, or [`Answer::not_proven`] without one; on a route whose requests prove their
/// caller, a command the proven actor's `may:` does not name, or a read-granted view it may not
/// read, answers [`Answer::not_granted`] naming it.
fn granted(ir: &EssIr, route: &Route, caller: Option<&Caller>) -> Result<(), Answer> {
    if route.not_granted() {
        return Err(caller.map_or_else(Answer::not_proven, |caller| {
            Answer::not_granted(&caller.actor)
        }));
    }
    if let Some(caller) = caller.filter(|_| route.proves()) {
        let may = match &route.operation {
            Operation::Command(command) => may_run(ir, &caller.actor, command),
            Operation::View(view) => may_read(ir, &caller.actor, view),
        };
        if !may {
            return Err(Answer::not_granted(&caller.actor));
        }
    }
    Ok(())
}

/// The parameter values a read at `route` is given: those the path carries and those the query
/// string holds ([`Route::parameters`]); `400` for a query string that does not read.
fn viewed(
    route: &Route,
    carried: &Map<String, Value>,
    query: &str,
) -> Result<Map<String, Value>, Answer> {
    let mut given = carried.clone();
    given.extend(
        route
            .parameters(query)
            .map_err(|why| Answer::refusal(400, why))?,
    );
    Ok(given)
}

/// `rows`, rows of the view `view` as the host lists them under its fields' declared names, each
/// field written under its wire name and its value by its type ([`crate::wire::fields`]), as
/// ESS's projected row schema declares it and its generated servers answer it; the compiled IR
/// carries the name (`naming.wire`), and ESS's interpreter, which answers semantic rows, never
/// applies it (`story:view-field-wire-names`). A field without a wire name keeps its name. The
/// total a paged view answers beside its rows is kept.
fn wired(ir: &EssIr, view: &str, listed: Result<Listed, HostError>) -> Result<Listed, HostError> {
    let Some(declared) = ir
        .views()
        .iter()
        .find_map(|(name, declared)| (name.to_string() == view).then_some(declared))
    else {
        return listed;
    };
    listed.map(|listed| Listed {
        rows: listed
            .rows
            .iter()
            .map(|row| crate::wire::fields(ir, &declared.fields, row))
            .collect(),
        total: listed.total,
    })
}

/// The answer to a view read at `route` that listed `listed`, answered by the model, in the form
/// the route declares ([`shaped`]); `400` for parameter values the view refuses, a page or size
/// among them, and `501` for a view the host cannot read.
fn listed(route: &Route, listed: Result<Listed, HostError>) -> (Answer, Answered) {
    match listed {
        Ok(listed) => (shaped(route, listed), Answered::model(None, Vec::new())),
        Err(error @ HostError::Parameters { .. }) => {
            (Answer::refusal(400, error.to_string()), Answered::ingress())
        }
        Err(error) => (Answer::refusal(501, error.to_string()), Answered::ingress()),
    }
}

/// `rows`, a view's rows, answered as `route` declares, as ESS 0.99.0's generated server writes
/// each form (`ess generate synthesize --http`, beyond10x/ess#755): `rows`, the default,
/// `200` `{"rows": [...]}`; `array` `200` with the rows bare; `single` `200` with the first row
/// bare, or, where the view holds none, the route's `empty` status with no body or its one literal
/// member. Under a member, `{<member>: array}` and `{<member>: single}` answer the bare form's
/// value as that one member of an object; the `empty` answer of a wrapped `single` is not wrapped.
/// A `single` route without `empty`, which ESS does not compile, answers as `rows`, as ESS's
/// server does.
///
/// A view declaring `paging: {total: true}` answers `{"rows": [...], "total": n}`, the total
/// beside the rows, as ESS publishes a paged answer (`ess-gen` `src/openapi.rs`, `paged_schema`);
/// ESS binds such a view to `rows` only (`ESS-HTTP-024`, `ESS-HTTP-035`).
fn shaped(route: &Route, listed: Listed) -> Answer {
    let Listed { rows, total } = listed;
    let answer = |body| Answer {
        status: 200,
        body: Some(body),
        headers: Vec::new(),
    };
    let held = match route.view_answer() {
        (form, _) if form.form == ViewBody::Array => {
            Value::Array(rows.into_iter().map(Value::Object).collect())
        }
        (form, Some(empty)) if form.form == ViewBody::Single => match rows.into_iter().next() {
            Some(row) => Value::Object(row),
            None => {
                return Answer {
                    status: empty.status,
                    body: match &empty.body {
                        RefusalBody::None => None,
                        RefusalBody::Literal { member, text } => Some(json!({member: text})),
                    },
                    headers: Vec::new(),
                };
            }
        },
        _ => {
            return answer(match total {
                Some(total) => json!({"rows": rows, "total": total}),
                None => json!({"rows": rows}),
            });
        }
    };
    match &route.view_answer().0.member {
        None => answer(held),
        Some(member) => answer(Value::Object(Map::from_iter([(member.clone(), held)]))),
    }
}

fn run(
    host: &mut Host,
    route: &Route,
    caller: Option<&Caller>,
    command: &str,
    carried: &Map<String, Value>,
    mut input: Map<String, Value>,
) -> (Answer, Vec<Failed>, Answered) {
    if let Some(field) = input
        .keys()
        .find(|field| !route.input().iter().any(|declared| declared == *field))
    {
        return (
            Answer::refusal(400, format!("{command}{NO_INPUT_FIELD}{field}")),
            Vec::new(),
            Answered::ingress(),
        );
    }
    for (field, value) in carried {
        if input.contains_key(field) {
            return (
                Answer::refusal(
                    400,
                    format!("{field} is carried in the path, and the body carries it too"),
                ),
                Vec::new(),
                Answered::ingress(),
            );
        }
        input.insert(field.clone(), value.clone());
    }
    let given = if route.declares_headers() {
        input.clone()
    } else {
        Map::new()
    };
    // One request id per HTTP request: every event the command and what it leads to commit
    // records it beside the caller (`story:events-record-their-caller`).
    let cause = Provenance::Request(Sender {
        actor: caller.map(|caller| caller.actor.clone()),
        attributes: caller
            .map(|caller| caller.attributes.clone())
            .unwrap_or_default(),
        request: Some(Sender::new_request()),
    });
    let answer = match host.submit_caused(
        command,
        input,
        caller.map(|caller| caller.actor.as_str()),
        caller.map(|caller| &caller.attributes),
        &route.refusing(),
        cause,
    ) {
        Ok(report) => {
            let (answer, mut answered) = match report.ran.first() {
                Some(ran) => match envelope(
                    host.ir(),
                    route,
                    command,
                    &ran.executed.outcome,
                    &ran.executed.events,
                    None,
                    ran.executed.response.as_ref(),
                    &given,
                ) {
                    Ok(answer) => (
                        answer,
                        selected(route, &ran.executed.outcome, &ran.executed.events),
                    ),
                    Err(unfinished) => (unfinished, Answered::ingress()),
                },
                None => (
                    Answer::unfinished(format!("{command} ran and reported nothing"), true),
                    Answered::ingress(),
                ),
            };
            // Every command an event binding invoked on the way whose outcome refused it is the
            // request's; the kernel's rejections are among `failed`, which `Pending::serve` reads.
            answered.refused_bound = report
                .refused
                .iter()
                .filter_map(RefusedBound::refused)
                .collect();
            return (answer, report.failed, answered);
        }
        Err(HostError::CommandRefused { outcome, error, .. }) => {
            let (answer, answered) = match envelope(
                host.ir(),
                route,
                command,
                &outcome,
                &[],
                Some(&error),
                None,
                &given,
            ) {
                Ok(answer) => (answer, selected(route, &outcome, &[])),
                Err(unfinished) => (unfinished, Answered::ingress()),
            };
            return (answer, Vec::new(), answered);
        }
        Err(HostError::Execute { error, .. }) => match *error {
            ExecuteError::InvalidInput(detail) => {
                Answer::refusal(400, format!("invalid input: {detail}"))
            }
            ExecuteError::NotGranted { actor } => Answer::not_granted(&actor),
            busy @ ExecuteError::Store(StoreError::Busy(_)) => Answer::busy(busy.to_string()),
            unknown @ ExecuteError::Store(StoreError::Unknown(_)) => {
                Answer::unknown(unknown.to_string())
            }
            other => Answer::unfinished(other.to_string(), false),
        },
        Err(error @ HostError::NotAccepted(_)) => Answer::unfinished(error.to_string(), false),
        // What ran before the stop is committed, and so is what it reported as not executed: the
        // unmet binding inputs among it are the request's ([`crate::observe::UnmetInput::of`]).
        Err(HostError::Runaway {
            deliveries,
            bindings,
            failed,
        }) => {
            let error = HostError::Runaway {
                deliveries,
                bindings,
                failed: Vec::new(),
            };
            return (
                Answer::unfinished(error.to_string(), true),
                failed,
                Answered::ingress(),
            );
        }
        Err(error) => Answer::unfinished(error.to_string(), true),
    };
    (answer, Vec::new(), Answered::ingress())
}

/// Who answered a command that selected `outcome`, publishing `events`: the model, where the
/// route gives the outcome a status and so answers its envelope; the ingress, where it does not.
fn selected(route: &Route, outcome: &str, events: &[Event]) -> Answered {
    if route.status(outcome).is_some() {
        Answered::model(
            Some(outcome.to_owned()),
            events.iter().map(|event| event.name.clone()).collect(),
        )
    } else {
        Answered::ingress()
    }
}

/// The command's input: the body as a JSON object, the empty object for an empty body.
fn input(body: &[u8]) -> Result<Map<String, Value>, Answer> {
    if body.iter().all(u8::is_ascii_whitespace) {
        return Ok(Map::new());
    }
    match serde_json::from_slice::<Value>(body) {
        Ok(Value::Object(input)) => Ok(input),
        Ok(other) => Err(Answer::refusal(
            400,
            format!("the body is not a JSON object: {other}"),
        )),
        Err(error) => Err(Answer::refusal(
            400,
            format!("the body is not JSON: {error}"),
        )),
    }
}

/// The command's input from a `json` request whose bare body is the value of `field`
/// (`request.body: input.<field>`), as ESS 0.99.1's served application reads it (`ess-synth`
/// `http/bound.rs`: the object holding `field` alone, its value `http::json_body`): any JSON
/// value, an object or an array included, is that one field's value, for the kernel to check
/// against its type. A body empty or all whitespace is the input `{}` where the body is not
/// `required`, and refused `400` where it is, as a body that is not UTF-8 or not JSON is.
fn bare_input(field: &str, required: bool, body: &[u8]) -> Result<Map<String, Value>, Answer> {
    let text = std::str::from_utf8(body)
        .map_err(|error| Answer::refusal(400, format!("the body is not UTF-8: {error}")))?;
    if !required && text.trim().is_empty() {
        return Ok(Map::new());
    }
    let value = serde_json::from_str::<Value>(text)
        .map_err(|error| Answer::refusal(400, format!("the body is not JSON: {error}")))?;
    Ok(Map::from_iter([(field.to_owned(), value)]))
}

/// A `json` command input read where the binding says `unknown: ignore`, as ESS 0.99.0's served
/// application reads it (`http::ignoring`, beyond10x/ess#752): a member the path carries is
/// dropped when it holds the path's value ([`same_value`]) and refused `400` naming it otherwise,
/// and a member no input field names is dropped, at the top level only. Every other route's input
/// is returned as it is, for [`run`] to refuse a member it does not take.
fn ignoring(
    route: &Route,
    carried: &Map<String, Value>,
    mut input: Map<String, Value>,
) -> Result<Map<String, Value>, Answer> {
    if route.unknown() != Unknown::Ignore {
        return Ok(input);
    }
    for (field, held) in carried {
        if let Some(member) = input.remove(field)
            && !same_value(&member, held)
        {
            return Err(Answer::refusal(400, format!("body.{field}{ECHOED}")));
        }
    }
    input.retain(|field, _| route.input().iter().any(|declared| declared == field));
    Ok(input)
}

/// The command's input from a `form` body: refused `400` unless `content_type` is
/// `application/x-www-form-urlencoded` (its parameters and case ignored) and the body UTF-8, as
/// ESS's served application refuses it (`ess-synth` `http::content_type_is`, `http::body_text`).
fn form(
    route: &Route,
    carried: &Map<String, Value>,
    content_type: Option<&str>,
    body: &[u8],
) -> Result<Map<String, Value>, Answer> {
    let declared = content_type.is_some_and(|value| {
        value
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .eq_ignore_ascii_case(FORM)
    });
    if !declared {
        return Err(Answer::refusal(400, format!("the body is not `{FORM}`")));
    }
    let text = std::str::from_utf8(body)
        .map_err(|error| Answer::refusal(400, format!("the body is not UTF-8: {error}")))?;
    route
        .flat_input(text, "body", carried)
        .map_err(|detail| Answer::refusal(400, detail))
}

/// `input`, a command's input read from its `json` or `form` body, joined with the fields the
/// binding lists under `request.query`, read from `query` ([`Route::query_input`]), as ESS 0.99.1's
/// served application joins them (`http::with_path`, then `http::flat_object` and
/// `http::with_query`, beyond10x/ess#754): a field `carried`, the path's, that the body names too
/// is refused first, as [`run`] refuses it; then the query string is read, and `named`, a listed
/// field the body names ([`Route::queried_member`]), is refused `400` `body.<name>`, whether the
/// query carries the field or not. A route that lists none keeps `input` as it is and reads
/// nothing from the query string.
fn beside(
    route: &Route,
    query: &str,
    carried: &Map<String, Value>,
    mut input: Map<String, Value>,
    named: Option<&str>,
) -> Result<Map<String, Value>, Answer> {
    if !route.reads_query_beside_body() {
        return Ok(input);
    }
    if let Some(field) = carried.keys().find(|field| input.contains_key(*field)) {
        return Err(Answer::refusal(
            400,
            format!("{field} is carried in the path, and the body carries it too"),
        ));
    }
    let read = route
        .query_input(query)
        .map_err(|detail| Answer::refusal(400, detail))?;
    if let Some(name) = named {
        return Err(Answer::refusal(
            400,
            format!("body.{name}: the query carries this field, so the body does not"),
        ));
    }
    input.extend(read);
    Ok(input)
}

/// The media type of a `form` request body.
const FORM: &str = "application/x-www-form-urlencoded";

/// The envelope ESS publishes for `outcome` of `command`, at the status `route` gives it, or the
/// body the binding answers in its place ([`bare`]), with the headers the binding declares for
/// the outcome, read from `given`, the command's input, and the outcome ([`declared_headers`]).
/// The command's response, in either, is written as ESS publishes it ([`Written`]).
///
/// `Err` is the ingress's `501`, `committed` where the outcome is no refusal: for an outcome the
/// command does not declare, and for one whose header a value cannot be written in.
#[allow(clippy::too_many_arguments)]
fn envelope(
    ir: &EssIr,
    route: &Route,
    command: &str,
    outcome: &str,
    emitted: &[Event],
    refusal: Option<&DeclaredError>,
    response: Option<&Map<String, Value>>,
    given: &Map<String, Value>,
) -> Result<Answer, Answer> {
    let Some(status) = route.status(outcome) else {
        return Err(Answer::unfinished(
            format!("{command} selected {outcome}, which it does not declare"),
            refusal.is_none(),
        ));
    };
    let written = Written::of(ir, command);
    let headers = declared_headers(route, outcome, &written, given, refusal, response)
        .map_err(|detail| Answer::unfinished(detail, refusal.is_none()))?;
    if let Some(body) = bare(route, outcome, response, refusal, &written) {
        return Ok(Answer {
            status,
            body,
            headers,
        });
    }
    let mut body = Map::new();
    body.insert("outcome".to_owned(), Value::String(outcome.to_owned()));
    body.insert(
        "published".to_owned(),
        Value::Array(
            emitted
                .iter()
                .map(|event| {
                    json!({
                        "event": event.name,
                        "payload": crate::wire::payload(ir, &event.name, &event.payload),
                    })
                })
                .collect(),
        ),
    );
    if let Some(refusal) = refusal {
        body.insert("error".to_owned(), Value::String(refusal.name.clone()));
        if !refusal.fields.is_empty() && !refusal.unknown_instance {
            body.insert(
                "payload".to_owned(),
                Value::Object(written.error_fields(outcome, refusal)),
            );
        }
    }
    if let Some(response) = response.filter(|_| route.responds(outcome)) {
        body.insert(
            "response".to_owned(),
            Value::Object(written.response(response)),
        );
    }
    Ok(Answer {
        status,
        body: Some(Value::Object(body)),
        headers,
    })
}

/// The headers the binding declares for `outcome` ([`Route::headers`]), as ESS's served
/// application writes them (`ess-synth` `rust/http/bound.rs`, `outcome_arm`): in name order, a
/// literal as compiled, a source as the text of the scalar it reads ([`scalar_text`]), left out
/// where that is absent, and a `WWW-Authenticate` challenge as [`challenge`] writes it. A source
/// reads `given`, the command's input with what the path carries, `response` where the outcome
/// answers it, the fields `refusal` carries, each written as ESS publishes it ([`Written`]), or
/// the error's wire name.
///
/// `Err` names the header or challenge param whose value a header cannot carry
/// ([`field_value`], [`challenge`]); such a value is never written, cut or re-encoded, so a
/// value from the request cannot end its header line or start another.
fn declared_headers(
    route: &Route,
    outcome: &str,
    written: &Written<'_>,
    given: &Map<String, Value>,
    refusal: Option<&DeclaredError>,
    response: Option<&Map<String, Value>>,
) -> Result<Vec<(String, String)>, String> {
    let Some(declared) = route.headers(outcome) else {
        return Ok(Vec::new());
    };
    let response = response.filter(|_| route.responds(outcome));
    let carried = refusal.filter(|refusal| !refusal.unknown_instance);
    let read = |source: &AnswerSource| -> Option<String> {
        match source {
            AnswerSource::Input(field) => given
                .get(field)
                .map(|given| written.input(field, given))
                .as_ref()
                .and_then(scalar_text),
            AnswerSource::Response(field) => response
                .and_then(|response| response.get(field))
                .map(|held| written.field(field, held))
                .as_ref()
                .and_then(scalar_text),
            AnswerSource::Error(field) => carried
                .and_then(|refusal| written.error_field(outcome, refusal, field))
                .as_ref()
                .and_then(scalar_text),
            AnswerSource::ErrorWire => Some(written.error_wire(outcome, refusal)),
        }
    };
    let mut headers = Vec::with_capacity(declared.len());
    for (name, header) in declared {
        let value = match header {
            Header::Literal(text) => Some(text.clone()),
            Header::Source(source) => read(source)
                .map(|value| field_value(name, value))
                .transpose()?,
            Header::Challenge(declared) => Some(challenge(declared, read)?),
        };
        if let Some(value) = value {
            headers.push((name.clone(), value));
        }
    }
    Ok(headers)
}

/// A scalar a header reads, as text, as ESS's served application writes it (`ess-synth`
/// `http::scalar_text`): a string as itself, a number as its spelling, a boolean as `true` or
/// `false`; `None` for anything else, an absent optional's `null` among it.
fn scalar_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(value) => Some(value.to_string()),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

/// `value` for the header `name` where it is field-value text (RFC 9110 §5.5), as ESS's served
/// application checks it (`ess-synth` `http::push_header`): no control character other than a
/// horizontal tab, so it cannot end its header line or start another, and no space or tab at
/// either end, which a reader strips. `Err` names the header and the character, not the value.
fn field_value(name: &str, value: String) -> Result<String, String> {
    if let Some(found) = value.chars().find(|c| c.is_control() && *c != '\t') {
        return Err(format!(
            "header `{name}` would hold {found:?}, which is not field-value text"
        ));
    }
    if value.starts_with([' ', '\t']) || value.ends_with([' ', '\t']) {
        return Err(format!(
            "header `{name}` would start or end with a space or a tab, which a reader strips"
        ));
    }
    Ok(value)
}

/// One RFC 9110 §11.6.1 challenge, as ESS's served application writes it (`ess-synth`
/// `http::challenge`): the scheme, then each param present as `name="value"` in name order,
/// separated by `, `, each value a quoted string whose `"` and `\` are escaped so that no value
/// can leave it. A param whose source `read` finds absent is left out.
///
/// `Err` names a param whose value holds a control character other than a horizontal tab,
/// which a quoted string cannot carry.
fn challenge(
    declared: &Challenge,
    read: impl Fn(&AnswerSource) -> Option<String>,
) -> Result<String, String> {
    let mut out = declared.scheme.clone();
    let mut first = true;
    for (name, param) in &declared.params {
        let value = match param {
            Param::Literal(text) => text.clone(),
            Param::Source(source) => match read(source) {
                Some(value) => value,
                None => continue,
            },
        };
        if let Some(found) = value.chars().find(|c| c.is_control() && *c != '\t') {
            return Err(format!(
                "challenge param `{name}` would hold {found:?}, which a quoted string cannot \
                 carry"
            ));
        }
        out.push_str(if first { " " } else { ", " });
        first = false;
        out.push_str(name);
        out.push_str("=\"");
        for c in value.chars() {
            if c == '"' || c == '\\' {
                out.push('\\');
            }
            out.push(c);
        }
        out.push('"');
    }
    Ok(out)
}

/// The body the binding answers `outcome` with in place of the envelope, where it does
/// ([`Route::body`]): `Some(None)` for `none`; for `response`, or `response.<field>`, the response,
/// or the value of the one field the body names (by its declared name), bare and written as ESS
/// publishes it, `null` where `response` holds none; for `{<member>: response}` or
/// `{<member>: response.<field>}` an object whose one `member` holds that bare value (ESS 0.99.0,
/// beyond10x/ess#755); for `{<member>: error}` the error object ([`Written::error_object`]).
/// `None` for an outcome answered with the envelope.
fn bare(
    route: &Route,
    outcome: &str,
    response: Option<&Map<String, Value>>,
    refusal: Option<&DeclaredError>,
    written: &Written<'_>,
) -> Option<Option<Value>> {
    match route.body(outcome)? {
        Body::None => Some(None),
        Body::Response => Some(Some(response.map_or(Value::Null, |response| {
            Value::Object(written.response(response))
        }))),
        Body::ResponseField(field) => Some(Some(
            response
                .and_then(|response| response.get(field))
                .map_or(Value::Null, |held| written.field(field, held)),
        )),
        Body::Wrapped { member, field } => {
            let held = match field {
                None => response.map_or(Value::Null, |response| {
                    Value::Object(written.response(response))
                }),
                Some(field) => response
                    .and_then(|response| response.get(field))
                    .map_or(Value::Null, |held| written.field(field, held)),
            };
            let mut wrapped = Map::new();
            wrapped.insert(member.clone(), held);
            Some(Some(Value::Object(wrapped)))
        }
        Body::Error { member } => Some(Some(written.error_object(outcome, member, refusal))),
        Body::Envelope => None,
    }
}

/// How the response of one command is written on the wire: each declared field under its wire
/// name, its value as ESS publishes it at every depth ([`crate::wire`]). The kernel keys its
/// response by declared name; the mapping is made here, where the answer is written, so the
/// envelope's `response` and a bare body never disagree.
struct Written<'ir> {
    ir: &'ir EssIr,
    command: Option<&'ir ResolvedCommand>,
    fields: &'ir [ResolvedField],
}

impl<'ir> Written<'ir> {
    /// The response fields of `command`, by qualified name; none for a name the IR does not
    /// declare, whose response is then written as it is.
    fn of(ir: &'ir EssIr, command: &str) -> Self {
        let command = ir
            .commands()
            .values()
            .find(|declared| declared.name.to_string() == command);
        let fields = command.map_or(&[][..], |declared| declared.response.as_slice());
        Self {
            ir,
            command,
            fields,
        }
    }

    /// The error that `outcome` of the command declares, where it names one.
    fn declared_error(&self, outcome: &str) -> Option<&'ir ResolvedError> {
        self.command
            .and_then(|command| {
                command
                    .outcomes
                    .iter()
                    .find(|declared| declared.name.to_string() == outcome)
            })
            .and_then(|outcome| outcome.error.as_ref())
            .map(|error| self.ir.error(error))
    }

    /// The fields `refusal` carries, each under its wire name and written as ESS publishes it:
    /// the envelope's `payload`, whose schema keys them as the error object's are keyed.
    fn error_fields(&self, outcome: &str, refusal: &DeclaredError) -> Map<String, Value> {
        let fields = self
            .declared_error(outcome)
            .map_or(&[][..], |error| error.fields.as_slice());
        crate::wire::fields(self.ir, fields, &refusal.fields)
    }

    /// The error object a binding's `{<member>: error}` answers `outcome` with, as ESS's served
    /// application writes it (`ess-synth` `http::error_object`, `ess-gen`
    /// `openapi::error_object`): `<member>` the wire name of the error the outcome reports
    /// (`naming.wire`, else its local name), beside the fields `refusal` carries, each under its
    /// wire name and written as ESS publishes it. No fields for the `wrong_state:` answer to an
    /// identity no record carries, which ESS answers without a payload.
    fn error_object(&self, outcome: &str, member: &str, refusal: Option<&DeclaredError>) -> Value {
        let declared = self.declared_error(outcome);
        let mut object = Map::new();
        object.insert(
            member.to_owned(),
            Value::String(self.error_wire(outcome, refusal)),
        );
        if let Some(refusal) = refusal.filter(|refusal| !refusal.unknown_instance) {
            let fields = declared.map_or(&[][..], |error| error.fields.as_slice());
            object.extend(crate::wire::fields(self.ir, fields, &refusal.fields));
        }
        Value::Object(object)
    }

    /// The wire name of the error `outcome` reports (`naming.wire`, else its local name), as
    /// `{<member>: error}` and `error.wire` write it; empty where the outcome reports none.
    fn error_wire(&self, outcome: &str, refusal: Option<&DeclaredError>) -> String {
        self.declared_error(outcome).map_or_else(
            || {
                refusal.map_or_else(String::new, |refusal| {
                    refusal
                        .name
                        .rsplit('.')
                        .next()
                        .unwrap_or_default()
                        .to_owned()
                })
            },
            |error| error.naming.wire_or(&error.name).to_owned(),
        )
    }

    /// The value of the field declared `field` that `refusal` carries, written as ESS publishes
    /// it; `None` where it carries none.
    fn error_field(&self, outcome: &str, refusal: &DeclaredError, field: &str) -> Option<Value> {
        let held = refusal.fields.get(field)?;
        Some(
            self.declared_error(outcome)
                .and_then(|error| error.fields.iter().find(|declared| declared.name == field))
                .map_or_else(
                    || held.clone(),
                    |declared| crate::wire::value(self.ir, &declared.type_ref, held),
                ),
        )
    }

    /// The whole response, keyed by wire name.
    fn response(&self, response: &Map<String, Value>) -> Map<String, Value> {
        crate::wire::fields(self.ir, self.fields, response)
    }

    /// The value `held` of the response field declared `field`, as written on the wire.
    fn field(&self, field: &str, held: &Value) -> Value {
        self.fields
            .iter()
            .find(|declared| declared.name == field)
            .map_or_else(
                || held.clone(),
                |declared| crate::wire::value(self.ir, &declared.type_ref, held),
            )
    }

    /// The value `given` of the command's input field `field` as the request sent it, with a
    /// `Decimal` written as the text of the value the kernel holds ([`crate::wire::input`]).
    fn input(&self, field: &str, given: &Value) -> Value {
        self.command
            .and_then(|command| command.input.iter().find(|declared| declared.name == field))
            .map_or_else(
                || given.clone(),
                |declared| crate::wire::input(self.ir, &declared.type_ref, given),
            )
    }
}
