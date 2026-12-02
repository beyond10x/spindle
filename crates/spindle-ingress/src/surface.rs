//! The routes one listener serves, read from ESS: the routes `ess generate --kind openapi`
//! publishes, with an `ess-http/1` binding's in place of those it names.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use ess_compiler::EssIr;
use ess_gen::http::{Binding, Flat, Shape};
use ess_http::{
    Body, Empty, Encoding, Header, Method, Operation, ResponseEncoding, Segment, Unknown,
    ViewAnswer,
};
use serde_json::{Map, Value};

use crate::console::Console;
use crate::health::SeedState;
use crate::observe::metrics::SeriesMode;
use crate::observe::topology::Routed;
use crate::observe::{Recorder, Reserved};
use crate::router::BODY_LIMIT;

/// What the refusal of a `form` or `query` key no field of the request declares says after
/// `{at}.{key}`: the request log elides the key, which the caller sent ([`crate::observe`]).
pub(crate) const NO_FIELD_NAMED: &str = ": no field of this request is named so";

/// What the refusal of a member or key the path carries with another value says after
/// `{at}.{key}`, on a route that ignores unknown members, as ESS's served application words it
/// (`http::echoed`, beyond10x/ess#752).
pub(crate) const ECHOED: &str = ": the path carries this field with another value";

/// Whether a request's `member` holds what the path's `carried` value does, as ESS's served
/// application compares them (`http::same_value`, beyond10x/ess#752): the same JSON value, or two
/// numbers that denote one integer (`2` and `2.0`).
pub(crate) fn same_value(member: &Value, carried: &Value) -> bool {
    fn integer(number: &serde_json::Number) -> Option<i64> {
        number.as_i64().or_else(|| {
            number
                .as_f64()
                .filter(|float| float.fract() == 0.0 && float.abs() < 9_007_199_254_740_992.0)
                .map(|float| float as i64)
        })
    }
    match (member, carried) {
        (Value::Number(one), Value::Number(other)) if one != other => {
            integer(one).is_some_and(|one| Some(one) == integer(other))
        }
        _ => member == carried,
    }
}

/// One path variable of a route: the input field it carries and how its text is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variable {
    /// Its position among the path's segments.
    pub position: usize,
    /// The input field or view parameter it carries.
    pub field: String,
    /// How its text is read ([`ess_gen::http::scalar`]).
    pub flat: Flat,
    /// Whether the field is a `Decimal` (through newtypes): its text is read as the exact decimal
    /// number it spells, as a query value is ([`Queried::decimal`]).
    pub decimal: bool,
    /// Whether the field is a `Timestamp` (through newtypes): text that is not an RFC 3339
    /// `date-time` is refused ([`date_time`]).
    pub instant: bool,
}

/// One parameter of a view read from the query string: the parameter, its wire name, how its
/// text is read and whether the key repeats once per element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Queried {
    /// The view parameter it carries.
    pub field: String,
    /// The query key it is read under: the parameter's wire name.
    pub wire: String,
    /// How its text is read ([`ess_gen::http::scalar`]): the value's, or each element's for a
    /// list.
    pub flat: Flat,
    /// Whether the parameter is a `List<T>`, `Optional` or not, which ESS publishes as the key
    /// repeated once per element (`style: form`, `explode: true`, beyond10x/ess#438).
    pub list: bool,
    /// Whether the value, or each element, is a `Decimal` (through newtypes): its text is read as
    /// the exact decimal number it spells ([`Queried::value`]).
    pub decimal: bool,
}

impl Queried {
    /// One value, or one element of a list, read from its decoded `text`: as [`read`] reads it,
    /// except that decimal text for a `Decimal` is the number it spells
    /// ([`ess_primitives::facts::Number::decimal_literal`], as the kernel reads a decimal
    /// literal), the value ESS's interpreter and the host's parameter check take. Text that is not
    /// a decimal literal stays a string, for the host's check to refuse naming the parameter.
    /// `None` for empty text.
    fn value(&self, text: String) -> Option<Value> {
        read_scalar(self.flat, self.decimal, text)
    }
}

/// One scalar read from its decoded `text`: as [`read`] reads it, except that, where `decimal`,
/// decimal text is the number it spells ([`ess_primitives::facts::Number::decimal_literal`], as the
/// kernel reads a decimal literal). `None` for empty text.
fn read_scalar(flat: Flat, decimal: bool, text: String) -> Option<Value> {
    if decimal
        && let Some(number) = ess_primitives::facts::Number::decimal_literal(&text)
            .and_then(|number| serde_json::to_value(number).ok())
    {
        return Some(number);
    }
    read(flat, text)
}

/// One input field of a `form` or `query` request: the key it is sent under, the field it fills,
/// how its text is read ([`ess_gen::http::flat`]), and whether the path carries it instead.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Parameter {
    wire: String,
    field: String,
    flat: Flat,
    shape: Shape,
    carried: bool,
}

/// One route: a method and path of a served component and the command or view behind it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// The component whose surface it is on.
    pub component: String,
    /// The method.
    pub method: Method,
    /// The path template: the binding's, or the one ESS derives for an operation no binding
    /// names.
    pub path: String,
    /// The command or view it serves.
    pub operation: Operation,
    /// The domain that declares the command or view, by its qualified name, as the
    /// specification gives it.
    pub domain: String,
    segments: Vec<Segment>,
    /// Whether an `ess-http/1` binding declares it: a declared template's literals are compared
    /// with a request segment in its [`literal_spelling`]; a derived route's path exactly.
    declared: bool,
    variables: Vec<Variable>,
    queried: Vec<Queried>,
    statuses: BTreeMap<String, u16>,
    input: Vec<String>,
    encoding: Encoding,
    unknown: Unknown,
    parameters: Vec<Parameter>,
    /// The input fields a command's binding reads from the query string beside its body
    /// (`request.query`, beyond10x/ess#754), in the order listed ([`Route::query_input`]).
    beside: Vec<Parameter>,
    /// The input field a `json` request's bare body is the value of (`request.body:
    /// input.<field>`), and whether the body is required ([`Route::bare_body`]).
    bare: Option<(String, bool)>,
    /// The outcomes answered with the command's response beside the envelope.
    responding: Vec<String>,
    /// The outcomes the binding answers with a body other than the envelope, each with it:
    /// `response`, `response.<field>`, either under one member, `{<member>: error}` or `none`.
    bodies: BTreeMap<String, Body>,
    /// The outcomes the binding answers with response headers, each with them by name, in name
    /// order ([`Route::headers`]).
    headers: BTreeMap<String, BTreeMap<String, Header>>,
    /// What a view answers its rows as ([`Route::view_answer`]): `rows`, `array` or `single`,
    /// bare or under one member, with a `single` route's answer for no row.
    view_answer: ViewAnswer,
    /// A `single` view route's answer when the view holds no row.
    empty: Option<Empty>,
    unserved: Option<Unserved>,
    /// The command's outcomes not run, in declaration order, each with why.
    refused: Vec<(String, Unserved)>,
    caller: Option<Caller>,
    not_granted: bool,
    /// Whether each request proves its own caller ([`Surface::proving_callers`]).
    proves: bool,
    /// The caller attributes the command reads where the route neither fixes a caller nor has
    /// each request prove one, for which it is not served ([`Route::reads_caller`]).
    unproven: Vec<String>,
}

/// An actor and caller a surface sends commands as: fixed for the whole run
/// ([`Surface::fixing_caller`], [`Surface::fixing_callers`]), a test-backend switch, not
/// authentication; or proven by each request in the header a trusted proxy sets
/// ([`Surface::proving_callers`], [`Caller::proven`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    /// The qualified name of the actor.
    pub actor: String,
    /// The caller's attributes, by declared attribute name.
    pub attributes: Map<String, Value>,
}

impl Caller {
    /// The caller a header `value` proves, as [`Surface::proving_callers`] reads it: one JSON
    /// object, `{"actor": "<qualified actor>", "caller": {"<attribute>": <value>}}`, `caller` left
    /// out for an actor with no attribute. `None` for any other value: not UTF-8 JSON, not an
    /// object, an object at any depth naming a member twice under any spelling of its name
    /// ([`unique_members`]), `actor` missing or not a string, `caller` not an object, or any other
    /// member. The caller is not bound here against a model; [`crate::answer`] binds it before it
    /// is used.
    pub fn proven(value: &[u8]) -> Option<Self> {
        let Ok(Value::Object(mut proof)) = serde_json::from_slice::<Value>(value) else {
            return None;
        };
        if !unique_members(std::str::from_utf8(value).ok()?) {
            return None;
        }
        let Some(Value::String(actor)) = proof.remove("actor") else {
            return None;
        };
        let attributes = match proof.remove("caller") {
            None => Map::new(),
            Some(Value::Object(attributes)) => attributes,
            Some(_) => return None,
        };
        proof.is_empty().then_some(Self { actor, attributes })
    }

    /// Whether `ir` declares this caller's actor and binds its attributes as the kernel binds a
    /// caller ([`spindle_kernel::caller_binds`]).
    pub(crate) fn binds(&self, ir: &EssIr) -> bool {
        self.fixed(ir).is_ok()
    }

    /// Refuses this caller, fixed for a whole run ([`Surface::fixing_callers`]), where `ir` would
    /// refuse it on the first command sent as it: an actor `ir` does not declare
    /// ([`Unfixed::Undeclared`]), or attributes that are not a caller of that actor's by the
    /// kernel's own binding ([`Unfixed::Unbound`], [`spindle_kernel::caller_binds`]). `run`
    /// (`--fixed-actor`, `--fixed-caller`) and every in-process host check their fixed callers
    /// with it, each naming the caller in its own words.
    ///
    /// # Errors
    /// [`Unfixed::Undeclared`] or [`Unfixed::Unbound`].
    pub fn fixed(&self, ir: &EssIr) -> Result<(), Unfixed> {
        if !ir
            .actors()
            .keys()
            .any(|name| name.to_string() == self.actor)
        {
            return Err(Unfixed::Undeclared {
                actor: self.actor.clone(),
            });
        }
        spindle_kernel::caller_binds(ir, Some(&self.actor), Some(&self.attributes)).map_err(
            |error| Unfixed::Unbound {
                actor: self.actor.clone(),
                why: error.to_string(),
            },
        )
    }

    /// Refuses `callers`, in the order a run is given them, where one actor is given twice: the
    /// second would never be sent as, since each operation is sent as the first its grant names
    /// ([`Surface::fixing_callers`]).
    ///
    /// # Errors
    /// [`Unfixed::Twice`], naming the first actor given a second time.
    pub fn repeated(callers: &[Caller]) -> Result<(), Unfixed> {
        for (position, caller) in callers.iter().enumerate() {
            if callers[..position]
                .iter()
                .any(|earlier| earlier.actor == caller.actor)
            {
                return Err(Unfixed::Twice {
                    actor: caller.actor.clone(),
                });
            }
        }
        Ok(())
    }
}

/// Why a caller fixed for a whole run is refused before anything is served ([`Caller::fixed`],
/// [`Caller::repeated`]). Its text is the reason alone; each host names the caller before it in
/// its own words (`run`: `--fixed-actor <actor>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unfixed {
    /// The actor is given twice.
    Twice {
        /// The actor.
        actor: String,
    },
    /// The specification declares no such actor.
    Undeclared {
        /// The actor.
        actor: String,
    },
    /// The attributes are not a caller of the actor's, by the kernel's binding.
    Unbound {
        /// The actor.
        actor: String,
        /// The kernel's refusal.
        why: String,
    },
}

impl Unfixed {
    /// The actor refused.
    pub fn actor(&self) -> &str {
        match self {
            Self::Twice { actor } | Self::Undeclared { actor } | Self::Unbound { actor, .. } => {
                actor
            }
        }
    }
}

impl fmt::Display for Unfixed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Twice { .. } => {
                formatter.write_str("is given twice; the first would always be sent as")
            }
            Self::Undeclared { .. } => {
                formatter.write_str("the specification declares no such actor")
            }
            Self::Unbound { why, .. } => formatter.write_str(why),
        }
    }
}

impl std::error::Error for Unfixed {}

/// Whether every object in `json`, text that parses as JSON, names each member once: each name
/// is compared once its escapes are decoded, so `"actor"` and `"actor"` are the same member.
/// A parser keeps one of two same-named members, and which one differs between parsers, so a
/// proxy and this ingress could read two different callers from one value.
fn unique_members(json: &str) -> bool {
    // Per open object, the names seen and whether a name comes next; `None` for an array.
    let mut open: Vec<Option<(std::collections::BTreeSet<String>, bool)>> = Vec::new();
    let bytes = json.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'{' => open.push(Some((std::collections::BTreeSet::new(), true))),
            b'[' => open.push(None),
            b'}' | b']' => {
                open.pop();
            }
            b',' => {
                if let Some(Some((_, name_next))) = open.last_mut() {
                    *name_next = true;
                }
            }
            b':' => {
                if let Some(Some((_, name_next))) = open.last_mut() {
                    *name_next = false;
                }
            }
            b'"' => {
                let start = at;
                at += 1;
                while at < bytes.len() && bytes[at] != b'"' {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
                if let Some(Some((seen, true))) = open.last_mut() {
                    let Some(Ok(name)) = json.get(start..=at).map(serde_json::from_str::<String>)
                    else {
                        return false;
                    };
                    if !seen.insert(name) {
                        return false;
                    }
                }
            }
            _ => {}
        }
        at += 1;
    }
    true
}

/// Why a route is kept but its operation not served.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unserved {
    /// The command's or view's route uses what this ingress does not serve, named. A request for
    /// it is answered `501` before anything is read or written.
    Ingress(String),
    /// The kernel does not run the command or the outcome, as its text: for a command, one it
    /// cannot select among the outcomes of ([`selects`](spindle_kernel::selects)) or none of whose
    /// outcomes it takes ([`takes`](spindle_kernel::takes)); a request for it is answered as
    /// before this was known: the host refuses it before anything is read or written, `501`
    /// naming the construct. For an outcome ([`Route::refused`]), one it does not take.
    Kernel(String),
    /// The host's [`reads`](spindle_host::reads) refuses the view, as its text, or, on a surface
    /// made [`Surface::reaching`], [`reads_reaching`](spindle_host::reads_reaching): a view that
    /// reads an entity owned by a component neither reached nor running the route, which runs in
    /// another process. A request for it is answered as before this was known: the host refuses
    /// it before reading anything, `501` naming the construct or the view.
    Host(String),
}

impl fmt::Display for Unserved {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ingress(what) => write!(formatter, "this ingress does not serve {what}"),
            Self::Kernel(refused) | Self::Host(refused) => formatter.write_str(refused),
        }
    }
}

impl Route {
    /// Why the operation is not served; `None` for one that is.
    pub fn unserved(&self) -> Option<&Unserved> {
        self.unserved.as_ref()
    }

    /// The line naming the operation as not served, `` not served: view `<name>` at GET <path>:
    /// <reason> ``, the reason [`Route::unserved`] as text; `None` for one that is served. `run`
    /// prints it at startup, `admit` prints it for a view, and `GET /api/served` answers the same
    /// reason ([`crate::console::served`]).
    pub fn not_served(&self) -> Option<String> {
        self.unserved.as_ref().map(|why| {
            format!(
                "not served: {} at {} {}: {why}",
                self.operation,
                self.method.as_str().to_uppercase(),
                self.path
            )
        })
    }

    /// The command's outcomes the route does not run, in declaration order, each with why:
    /// [`Unserved::Ingress`] for one this ingress does not answer as the binding lists it,
    /// [`Unserved::Kernel`] for one the kernel does not take ([`spindle_kernel::takes`]). The
    /// route is served: a request whose selected outcome is one of these answers `501` naming it,
    /// and nothing is written; every other outcome answers as declared. Empty for a view and for
    /// an operation not served at all ([`Route::unserved`]).
    pub fn refused(&self) -> &[(String, Unserved)] {
        &self.refused
    }

    /// What this ingress does not serve of each outcome it refuses, by outcome name: the kernel
    /// refuses one where it is selected, before anything is written
    /// ([`spindle_kernel::execute_refusing`]).
    pub(crate) fn refusing(&self) -> BTreeMap<String, String> {
        self.refused
            .iter()
            .filter(|(_, why)| matches!(why, Unserved::Ingress(_)))
            .map(|(outcome, why)| (outcome.clone(), why.to_string()))
            .collect()
    }

    /// The status the command's outcome `outcome` answers: the binding's where it lists one, ESS's
    /// derived status otherwise.
    pub fn status(&self, outcome: &str) -> Option<u16> {
        self.statuses.get(outcome).copied()
    }

    /// Whether the command's outcome `outcome` answers with the command's response under
    /// `response`, beside the envelope: a branch that returns it, from `ess/22`
    /// ([`ess_http::status::answers_with_response`]).
    pub(crate) fn responds(&self, outcome: &str) -> bool {
        self.responding
            .iter()
            .any(|responding| responding == outcome)
    }

    /// What a view route answers its rows as: `rows` (the default, and on every derived route),
    /// `array` or `single`, bare or under one member (ESS 0.99.0, beyond10x/ess#755), with a
    /// `single` route's answer when the view holds no row. ESS's default `rows` on a command.
    pub(crate) fn view_answer(&self) -> (&ViewAnswer, Option<&Empty>) {
        (&self.view_answer, self.empty.as_ref())
    }

    /// The body the binding answers the command's outcome `outcome` with where it is not the
    /// envelope: [`Body::Response`], [`Body::ResponseField`], [`Body::Wrapped`], [`Body::Error`] or
    /// [`Body::None`]. `None` for an outcome answered with the envelope.
    pub(crate) fn body(&self, outcome: &str) -> Option<&Body> {
        self.bodies.get(outcome)
    }

    /// The response headers the binding declares for the command's outcome `outcome`, by name in
    /// name order, as ESS compiles them: a literal, a scalar the outcome supplies, or a
    /// `WWW-Authenticate` challenge. `None` for an outcome the binding declares none for.
    pub(crate) fn headers(&self, outcome: &str) -> Option<&BTreeMap<String, Header>> {
        self.headers.get(outcome)
    }

    /// Whether the binding declares response headers for any of the command's outcomes
    /// ([`Route::headers`]).
    pub(crate) fn declares_headers(&self) -> bool {
        !self.headers.is_empty()
    }

    /// The path's variables.
    pub fn variables(&self) -> &[Variable] {
        &self.variables
    }

    /// The view parameters read from the query string: every one the path does not carry. Empty
    /// for a command.
    pub fn queried(&self) -> &[Queried] {
        &self.queried
    }

    /// The view parameters `query`, a request's query string, carries, by parameter name, as
    /// ESS's served application reads them (`http::query_object`): each key and value
    /// form-decoded (`+` and `%XX`), a key no parameter has as its wire name ignored, a value read
    /// as [`ess_gen::http::Flat`] says, a `Decimal`'s decimal text as the number it spells. A
    /// `List<T>` parameter is read as ESS publishes it, the key
    /// repeated once per element (`tags=a&tags=b`), each element read as `T` in the order given;
    /// `tags=a,b` is the one element `a,b`. A parameter the query leaves out is left out, for the
    /// host to refuse where it is required.
    ///
    /// # Errors
    /// Naming the parameter, under `query.`: a key that is not a list's given more than once, a
    /// value that is not percent-encoded UTF-8, an empty value for a parameter that is not a
    /// `String`, or an empty element of a list of any type.
    pub fn parameters(&self, query: &str) -> Result<Map<String, Value>, String> {
        let mut read = Map::new();
        for queried in &self.queried {
            let found: Vec<&str> = query
                .split('&')
                .filter(|pair| !pair.is_empty())
                .map(|pair| pair.split_once('=').unwrap_or((pair, "")))
                .filter(|(key, _)| form_decoded(key).as_deref() == Some(queried.wire.as_str()))
                .map(|(_, value)| value)
                .collect();
            let place = format!("query.{}", queried.wire);
            let text = |raw: &str| {
                form_decoded(raw).ok_or_else(|| {
                    format!("{place}: expected percent-encoded UTF-8 text, found {raw:?}")
                })
            };
            if queried.list {
                if found.is_empty() {
                    continue;
                }
                let elements = found
                    .into_iter()
                    .map(|raw| {
                        let element = text(raw)?;
                        if element.is_empty() {
                            return Err(format!("{place}: expected an element, found empty text"));
                        }
                        queried.value(element).ok_or_else(|| {
                            format!("{place}: expected an element, found empty text")
                        })
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                read.insert(queried.field.clone(), Value::Array(elements));
                continue;
            }
            let raw = match found.as_slice() {
                [] => continue,
                [raw] => *raw,
                several => {
                    return Err(format!(
                        "{place}: expected one value, found {}",
                        several.len()
                    ));
                }
            };
            let value = queried
                .value(text(raw)?)
                .ok_or_else(|| format!("{place}: expected a value, found empty text"))?;
            read.insert(queried.field.clone(), value);
        }
        Ok(read)
    }

    /// The input fields a command declares, by name: its published `Input` is closed, so a
    /// request carrying any other is refused. Empty for a view.
    pub fn input(&self) -> &[String] {
        &self.input
    }

    /// How a command's request carries its input ([`ess_gen::http::request`]): ESS's own `json`
    /// body, an `application/x-www-form-urlencoded` body, or the query string.
    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// What a command's request does with a member or key no input field names
    /// ([`ess_gen::http::request`]): refuse it, or ignore it (`unknown: ignore`).
    pub fn unknown(&self) -> Unknown {
        self.unknown
    }

    /// A `form` body or a query string, `text`, read as the command's input, as ESS's served
    /// application reads it (`ess-synth` `http::flat_object`): keys and values form-decoded (`+`
    /// and `%XX`, UTF-8), each value read by its field's [`Flat`], a `List` field the array of
    /// its key's values (empty when absent), any other field present once at most. A key no field
    /// declares, the path carries, or that does not decode is refused naming it under `at`, or
    /// dropped where the binding says `unknown: ignore`: there a key the path carries is dropped
    /// only when its value, read by its field's [`Flat`], is the one `carried` holds
    /// ([`same_value`]), and refused naming it otherwise, as ESS 0.99.0's served application
    /// holds it (`http::echoed_keys`, beyond10x/ess#752).
    pub(crate) fn flat_input(
        &self,
        text: &str,
        at: &str,
        carried: &Map<String, Value>,
    ) -> Result<Map<String, Value>, String> {
        self.flat_read(&self.parameters, text, at, carried)
    }

    /// Whether the command's binding reads input fields from the query string beside its `json`
    /// or `form` body (`request.query`, beyond10x/ess#754).
    pub(crate) fn reads_query_beside_body(&self) -> bool {
        !self.beside.is_empty()
    }

    /// The input field a `json` request's bare body is the value of (`request.body:
    /// input.<field>`, [`ess_gen::http::bare_body`]), by name, and whether the body is required
    /// ([`ess_gen::http::body_required_without`] the fields the path and the query string carry);
    /// `None` where the body is an object of input fields.
    pub(crate) fn bare_body(&self) -> Option<(&str, bool)> {
        self.bare
            .as_ref()
            .map(|(field, required)| (field.as_str(), *required))
    }

    /// The input fields the binding lists under `request.query`, read from `query`, a request's
    /// query string, as ESS 0.99.1's served application reads them (`http::flat_object` with the
    /// listed fields alone, under `query`, the path not consulted): as [`Route::flat_input`] reads
    /// a query string, so a key no listed field names is refused, or dropped under
    /// `unknown: ignore`, a field other than a `List` given twice is refused, and a `List` field
    /// is the array of its repeated key's values, empty when absent. A listed field the query
    /// leaves out is left out, for the kernel to refuse where it is required.
    pub(crate) fn query_input(&self, query: &str) -> Result<Map<String, Value>, String> {
        self.flat_read(&self.beside, query, "query", &Map::new())
    }

    /// The first field the binding lists under `request.query`, in the order listed, that
    /// `input`, the command's input read from its body, holds: under its wire name, or under its
    /// own name, which is how this ingress reads a `json` member. Named as the body named it; a
    /// `form` body's input holds each key under its field's name, so it is named by its wire name.
    /// ESS's served application refuses a body naming such a field (`http::with_query`).
    pub(crate) fn queried_member(&self, input: &Map<String, Value>) -> Option<&str> {
        self.beside.iter().find_map(|parameter| {
            if input.contains_key(&parameter.wire) {
                Some(parameter.wire.as_str())
            } else if input.contains_key(&parameter.field) {
                Some(if self.encoding == Encoding::Form {
                    parameter.wire.as_str()
                } else {
                    parameter.field.as_str()
                })
            } else {
                None
            }
        })
    }

    /// [`Route::flat_input`] over `parameters`.
    fn flat_read(
        &self,
        parameters: &[Parameter],
        text: &str,
        at: &str,
        carried: &Map<String, Value>,
    ) -> Result<Map<String, Value>, String> {
        let ignore = self.unknown == Unknown::Ignore;
        let mut found: Vec<Vec<String>> = vec![Vec::new(); parameters.len()];
        for pair in text.split('&').filter(|pair| !pair.is_empty()) {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            let Some(key) = form_decoded(key) else {
                if ignore {
                    continue;
                }
                return Err(format!("{at}: a key is not percent-encoded UTF-8: {key:?}"));
            };
            let place = format!("{at}.{key}");
            let index = parameters
                .iter()
                .position(|parameter| parameter.wire == key);
            let on_path = index.is_some_and(|index| parameters[index].carried);
            let Some(index) = index.filter(|_| !on_path) else {
                if ignore {
                    if let Some(parameter) = index.map(|index| &parameters[index]) {
                        let text = form_decoded(value).ok_or_else(|| {
                            format!("{place}: expected percent-encoded UTF-8 text, found {value:?}")
                        })?;
                        let held = carried.get(&parameter.field);
                        if !read(parameter.flat, text)
                            .zip(held)
                            .is_some_and(|(read, held)| same_value(&read, held))
                        {
                            return Err(format!("{place}{ECHOED}"));
                        }
                    }
                    continue;
                }
                return Err(if on_path {
                    format!("{place}: the path carries this field, so it is not a parameter here")
                } else {
                    format!("{place}{NO_FIELD_NAMED}")
                });
            };
            let value = form_decoded(value).ok_or_else(|| {
                format!("{place}: expected percent-encoded UTF-8 text, found {value:?}")
            })?;
            found[index].push(value);
        }
        let mut input = Map::new();
        for (parameter, values) in parameters.iter().zip(found) {
            if parameter.carried {
                continue;
            }
            let place = format!("{at}.{}", parameter.wire);
            let flat = |text: String| {
                read(parameter.flat, text)
                    .ok_or_else(|| format!("{place}: expected a value, found the empty text"))
            };
            match parameter.shape {
                Shape::List => {
                    let items = values
                        .into_iter()
                        .map(flat)
                        .collect::<Result<Vec<_>, String>>()?;
                    input.insert(parameter.field.clone(), Value::Array(items));
                }
                Shape::One | Shape::Optional => match values.len() {
                    0 => {}
                    1 => {
                        let value = values.into_iter().next().unwrap_or_default();
                        input.insert(parameter.field.clone(), flat(value)?);
                    }
                    several => {
                        return Err(format!("{place}: expected one value, found {several}"));
                    }
                },
            }
        }
        Ok(input)
    }

    /// The fixed caller this route's operation is sent or read as: the first whose actor its
    /// grant names, else the first fixed; `None` where the surface fixes none.
    pub fn caller(&self) -> Option<&Caller> {
        self.caller.as_ref()
    }

    /// Whether the grant check refuses every request for this route, `403` "not granted", before
    /// anything of the request is read, as ESS's served surface checks the grant first: with a
    /// fixed caller, a command its actor's `may:` does not name or a read-granted view (ess/22
    /// `may:` naming a view, `x-ess-may-read`) it may not read, the refusal naming that actor;
    /// without one, a command some actor's `may:` names or a read-granted view, refused as a
    /// request authenticated as no caller (`"actor": null`). Always `false` on a route whose
    /// requests prove their caller ([`Route::proves`]), which checks each request's.
    pub fn not_granted(&self) -> bool {
        self.not_granted
    }

    /// Whether each request for this route proves its own caller ([`Surface::proving_callers`]):
    /// one that proves none is refused, and the route fixes no caller.
    pub fn proves(&self) -> bool {
        self.proves
    }

    /// The caller attributes the command reads, for which the route is not served because it
    /// neither fixes a caller ([`Surface::fixing_callers`]) nor has each request prove one
    /// ([`Surface::proving_callers`]); empty for every other route. The reason
    /// ([`Route::unserved`]) names the attributes and no setting of a host; `run` names its own
    /// settings beside it.
    pub fn reads_caller(&self) -> &[String] {
        &self.unproven
    }

    /// The input `path` carries in its variables, read as [`ess_gen::http::Flat`] says; `None`
    /// when `path` does not match the template or leaves a variable's segment empty (ESS's
    /// served application matches only a variable holding a segment that is not empty),
    /// `Some(Err)` when a variable's text is malformed. A declared template's literals are
    /// compared with `path` in its [`literal_spelling`], as ESS's served application compares
    /// them, so `/things/%7Emodules` matches `/things/~modules`; a variable is read from the raw
    /// segment, every escape decoded ([`decoded`]). Nothing is read from a matched path for an
    /// operation the ingress does not serve or one the grant check refuses
    /// ([`Route::not_granted`]): both are refused before their request is read. Nor is it on a
    /// route whose requests prove their caller: [`crate::answer`] reads it ([`Route::read_path`])
    /// once the caller and its grant are checked.
    fn carried(&self, path: &str) -> Option<Result<Map<String, Value>, String>> {
        let spelled;
        let compared = if self.declared {
            spelled = literal_spelling(path);
            spelled.as_str()
        } else {
            path
        };
        if !ess_gen::http::template_matches(&self.segments, compared) {
            return None;
        }
        let given: Vec<&str> = path.strip_prefix('/').unwrap_or(path).split('/').collect();
        if self.variables.iter().any(|variable| {
            given
                .get(variable.position)
                .is_none_or(|text| text.is_empty())
        }) {
            return None;
        }
        if matches!(self.unserved, Some(Unserved::Ingress(_))) || self.not_granted || self.proves {
            return Some(Ok(Map::new()));
        }
        Some(self.read_path(path))
    }

    /// The input `path`, which matches the route's template, carries in its variables; the
    /// refusal's text where a variable's text is malformed. Each segment is percent-decoded and
    /// read as ESS 0.99.0's generated servers read it (`http::path_value`, beyond10x/ess#755): by
    /// its [`Flat`], a `Decimal`'s decimal text as the number it spells, and a `Timestamp`'s
    /// text refused unless it is an RFC 3339 `date-time` ([`date_time`]); every other text is left
    /// to the input or parameter check, which refuses it `400` naming the field.
    pub(crate) fn read_path(&self, path: &str) -> Result<Map<String, Value>, String> {
        let given: Vec<&str> = path.strip_prefix('/').unwrap_or(path).split('/').collect();
        let mut carried = Map::new();
        for variable in &self.variables {
            let Some(text) = given.get(variable.position).and_then(|text| decoded(text)) else {
                return Err(format!(
                    "the path segment for {} is not percent-encoded UTF-8",
                    variable.field
                ));
            };
            if variable.instant && !text.is_empty() && !date_time(&text) {
                return Err(format!(
                    "the path segment for {} is not an RFC 3339 instant: {text:?}",
                    variable.field
                ));
            }
            match read_scalar(variable.flat, variable.decimal, text) {
                Some(value) => carried.insert(variable.field.clone(), value),
                None => return Err(format!("the path carries no {}", variable.field)),
            };
        }
        Ok(carried)
    }
}

/// `text` with each `%XX` escape of an RFC 3986 unreserved character (ALPHA / DIGIT / `-` / `.` /
/// `_` / `~`, §2.3) decoded and every other escape left as written (§6.2.2.2): the spelling ESS
/// 0.99.0's served application compares a request segment with a literal in
/// (`literal_spelling` in the server `ess generate synthesize --http` emits,
/// `docs/design/http-presentation-binding.md`, "Path templates"). ESS publishes it only as
/// emitted source, not as a function this crate can call, so it is written here to the same rule.
/// It decodes no `/`, so `text` keeps its segments.
fn literal_spelling(text: &str) -> String {
    let bytes = text.as_bytes();
    let digit = |at: usize| {
        bytes
            .get(at)
            .and_then(|byte| char::from(*byte).to_digit(16))
    };
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escaped = match (bytes[index], digit(index + 1), digit(index + 2)) {
            (b'%', Some(high), Some(low)) => u8::try_from(high * 16 + low)
                .ok()
                .filter(|byte| byte.is_ascii_alphanumeric() || b"-._~".contains(byte)),
            _ => None,
        };
        if let Some(byte) = escaped {
            out.push(byte);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// A path segment with every `%XX` decoded, as ESS's served application decodes it; `None` where
/// an escape is not two hexadecimal digits or the bytes are not UTF-8. A `+` stays a `+`.
pub(crate) fn decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let high = char::from(*bytes.get(index + 1)?).to_digit(16)?;
            let low = char::from(*bytes.get(index + 2)?).to_digit(16)?;
            out.push(u8::try_from(high * 16 + low).ok()?);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// A `form` or query key or value with every `+` a space and every `%XX` decoded, as ESS's
/// served application decodes one; `None` where an escape is not two hexadecimal digits or the
/// bytes are not UTF-8.
pub(crate) fn form_decoded(text: &str) -> Option<String> {
    decoded(&text.replace('+', " "))
}

/// One scalar read from flat text, as ESS's served applications read it: any text for a
/// `String`; for anything else empty text is malformed (`None`), an `Integer` in exact decimal
/// text a JSON number and a `Boolean` `true` or `false`, every other text left a string for the
/// kernel's input check to refuse by name.
fn read(flat: Flat, text: String) -> Option<Value> {
    match flat {
        Flat::String => Some(Value::String(text)),
        _ if text.is_empty() => None,
        Flat::Integer if whole(&text) => {
            Some(text.parse::<i64>().map_or(Value::String(text), Value::from))
        }
        Flat::Integer => Some(Value::String(text)),
        Flat::Boolean => Some(match text.as_str() {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            _ => Value::String(text),
        }),
        Flat::Text => Some(Value::String(text)),
    }
}

/// Whether `type_ref`, under `Optional`, `List` and newtypes, is the primitive named `primitive`
/// (`Decimal`, `Timestamp`); the newtype chain is walked as [`ess_gen::http::scalar`] walks it.
fn is_primitive(ir: &EssIr, type_ref: &ess_compiler::ir::ResolvedTypeRef, primitive: &str) -> bool {
    use ess_compiler::ir::{ResolvedBody, ResolvedTypeRef};
    match type_ref {
        ResolvedTypeRef::Primitive { name } => name.as_str() == primitive,
        ResolvedTypeRef::Optional { of } | ResolvedTypeRef::List { of } => {
            is_primitive(ir, of, primitive)
        }
        ResolvedTypeRef::Declared { name } => match &ir.named_type(name).body {
            ResolvedBody::Newtype { of, .. } => is_primitive(ir, of, primitive),
            _ => false,
        },
        ResolvedTypeRef::Map { .. } => false,
    }
}

/// Whether `text` is an RFC 3339 `date-time` (§5.6), as ESS 0.99.0's generated servers read a
/// `Timestamp` (`json::timestamp_at`, `date_time` in the server `ess generate synthesize --http`
/// emits): a date that exists, `T` and `Z` in either case, a fraction of any number of digits, an
/// offset `Z` or `±hh:mm`, and a leap second only on the last minute of a UTC day. ESS publishes
/// it only as emitted source, so it is written here to the same rule.
pub(crate) fn date_time(text: &str) -> bool {
    let bytes = text.as_bytes();
    let digits = |from: usize, to: usize| -> Option<u32> {
        let part = bytes.get(from..to)?;
        part.iter().all(u8::is_ascii_digit).then(|| {
            part.iter()
                .fold(0, |held, digit| held * 10 + u32::from(digit - b'0'))
        })
    };
    if bytes.len() < 20
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !matches!(bytes[10], b'T' | b't')
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return false;
    }
    let (Some(year), Some(month), Some(day)) = (digits(0, 4), digits(5, 7), digits(8, 10)) else {
        return false;
    };
    let (Some(hour), Some(minute), Some(second)) = (digits(11, 13), digits(14, 16), digits(17, 19))
    else {
        return false;
    };
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    if day == 0 || day > days || hour > 23 || minute > 59 || second > 60 {
        return false;
    }
    let mut at = 19;
    if bytes[at] == b'.' {
        at += 1;
        let fraction = at;
        while bytes.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        if at == fraction {
            return false;
        }
    }
    let day_minutes = 24 * 60;
    let utc = match bytes.get(at) {
        Some(b'Z' | b'z') if at + 1 == bytes.len() => hour * 60 + minute,
        Some(sign @ (b'+' | b'-')) if at + 6 == bytes.len() && bytes[at + 3] == b':' => {
            let (Some(offset_hour), Some(offset_minute)) =
                (digits(at + 1, at + 3), digits(at + 4, at + 6))
            else {
                return false;
            };
            if offset_hour > 23 || offset_minute > 59 {
                return false;
            }
            let local = hour * 60 + minute + day_minutes;
            let offset = offset_hour * 60 + offset_minute;
            if *sign == b'+' {
                (local - offset) % day_minutes
            } else {
                (local + offset) % day_minutes
            }
        }
        _ => return false,
    };
    second < 60 || utc == day_minutes - 1
}

/// Exact decimal text: an optional `-` and one or more ASCII digits.
fn whole(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// What a request's method and path resolve to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved<'a> {
    /// The route the request is for, and the input its path carries.
    Found(&'a Route, Map<String, Value>),
    /// The path matches a route whose variable it holds malformed.
    Malformed(&'a Route, String),
    /// A console route ([`Surface::with_console`]).
    Console(Console),
    /// A path under the reserved prefix `/__spindle/`, matched before any other route, with the
    /// recorder on or off ([`Surface::observing`]).
    Reserved(Reserved),
    /// The path is served, under these methods only: sorted, each once.
    WrongMethod(Vec<Method>),
    /// No route has the path.
    NotFound,
}

/// Why a surface cannot be served.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SurfaceError {
    /// The specification declares no component of this name.
    NoComponent(String),
    /// Two served components claim one method and path.
    Collision {
        /// The method.
        method: Method,
        /// The path.
        path: String,
        /// The components that both claim it.
        components: [String; 2],
    },
    /// A route the binding or ESS publishes would be shadowed by a console route.
    Shadowed {
        /// The console route.
        console: Console,
        /// The command or view whose route it would shadow.
        operation: String,
        /// That route's method.
        method: Method,
        /// That route's path template.
        path: String,
    },
    /// A route the binding or ESS publishes lies under the reserved prefix `/__spindle/`, or at a
    /// probe's alias `/livez` or `/readyz`, which the run's own routes hold.
    Reserved {
        /// The command or view.
        operation: String,
        /// Its method.
        method: Method,
        /// Its path template.
        path: String,
    },
    /// The route of an operation uses what this ingress does not serve, named.
    Unsupported {
        /// The command or view.
        operation: String,
        /// What it uses.
        what: String,
    },
    /// The header a caller is proven in ([`Surface::proving_callers`]) and the header the proxy
    /// presents its secret in ([`Surface::secret_header`], [`Surface::SECRET_HEADER`] unless
    /// named) are not two headers a proxy can carry: one is no HTTP field name, one is a header no
    /// proxy forwards or the listener reads itself (`Connection`, `Transfer-Encoding`,
    /// `Content-Length`, `Host` and the like), the caller's is spelled
    /// [`Surface::SECRET_HEADER`], or both name one header, case aside. Its text names the one
    /// at fault.
    Header {
        /// The header a caller is proven in, as given or as the surface holds it; `None` on a
        /// surface that proves no caller.
        header: Option<String>,
        /// The header the proxy presents its secret in.
        secret_header: String,
    },
    /// The proxy's secret ([`Surface::proving_callers`]) is empty or holds a byte that is no
    /// visible ASCII character, so no header could carry it. The secret is not held here.
    Secret,
}

impl fmt::Display for SurfaceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoComponent(name) => write!(formatter, "no component {name}"),
            Self::Collision {
                method,
                path,
                components: [first, second],
            } => write!(
                formatter,
                "{first} and {second} both claim {} {path}; one listener cannot serve both",
                method.as_str().to_uppercase()
            ),
            Self::Shadowed {
                console,
                operation,
                method,
                path,
            } => write!(
                formatter,
                "the console route {console} would shadow {operation}, which is served at {} {path}; the console's paths are fixed, so the binding must serve it at another path",
                method.as_str().to_uppercase()
            ),
            Self::Reserved {
                operation,
                method,
                path,
            } if !crate::observe::under_prefix(path) => {
                write!(
                    formatter,
                    "{operation} is served at {} {path}, which this run reserves for its own probe; the binding must serve it at another path",
                    method.as_str().to_uppercase()
                )
            }
            Self::Reserved {
                operation,
                method,
                path,
            } => write!(
                formatter,
                "{operation} is served at {} {path}, under /{}/, which this run reserves for its own routes; the binding must serve it at another path",
                method.as_str().to_uppercase(),
                crate::observe::RESERVED_SEGMENT
            ),
            Self::Unsupported { operation, what } => {
                write!(formatter, "{operation}: this ingress does not serve {what}")
            }
            Self::Header {
                header,
                secret_header,
            } => header_refusal(formatter, header.as_deref(), secret_header),
            Self::Secret => formatter.write_str(
                "the proxy's secret is empty or holds a byte that is no visible ASCII character",
            ),
        }
    }
}

/// The text of [`SurfaceError::Header`], naming the header at fault: the caller's `header` where
/// it is no field name, no proxy carries it or it is spelled [`Surface::SECRET_HEADER`]; else
/// `secret_header` where it is no field name or no proxy carries it; else both, which name one
/// header.
fn header_refusal(
    formatter: &mut fmt::Formatter<'_>,
    header: Option<&str>,
    secret_header: &str,
) -> fmt::Result {
    const NO_FIELD: &str = "one or more of the token characters of RFC 9110 §5.6.2";
    const UNCARRIED: &str = "a header no proxy forwards as it came (RFC 9110 §7.6.1) or that the \
                             listener reads itself to frame or route the request";
    let beside = header.map_or_else(String::new, |header| {
        format!(", beside the caller's header `{header}`")
    });
    match header {
        Some(header) if !field_name(header) => write!(
            formatter,
            "the caller's header `{header}` is no HTTP header name: {NO_FIELD}"
        ),
        Some(header) if uncarried(header) => write!(
            formatter,
            "the caller's header `{header}` is {UNCARRIED}: name another"
        ),
        Some(header) if header.eq_ignore_ascii_case(Surface::SECRET_HEADER) => write!(
            formatter,
            "the caller's header `{header}` is spelled as the default header of the proxy's \
             secret and stays refused, whatever header carries the secret (`{secret_header}`)"
        ),
        _ if !field_name(secret_header) => write!(
            formatter,
            "the proxy's secret header `{secret_header}` is no HTTP header name{beside}: \
             {NO_FIELD}"
        ),
        _ if uncarried(secret_header) => write!(
            formatter,
            "the proxy's secret header `{secret_header}` is {UNCARRIED}{beside}: name another"
        ),
        Some(header) => write!(
            formatter,
            "the caller's header `{header}` and the proxy's secret header `{secret_header}` name \
             one header, case aside: the proxy must send two"
        ),
        None => write!(
            formatter,
            "the proxy's secret header `{secret_header}` is refused"
        ),
    }
}

impl std::error::Error for SurfaceError {}

/// The bounds a listener serves a surface within ([`Surface::limited`],
/// `story:listener-limits`); [`Limits::DEFAULT`] where none are given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// How many connections the listener holds at once; one over it waits in the kernel's
    /// backlog until one of them closes. Read as at least 1.
    pub connections: usize,
    /// The most bytes a request's head may take, its start line and headers; a larger one is
    /// answered `431` and its connection closed.
    pub head_bytes: usize,
    /// The most headers a request may carry; one with more is answered `431` and its connection
    /// closed.
    pub headers: usize,
    /// How long a request waits for its answer, counted from the end of its body read: one no
    /// thread has taken by then is answered `503` with `committed: false` and never handed, one
    /// already taken `504`, its command still completing.
    pub request_time: Duration,
    /// How long a connection may take to send a request's head, the next one of a keep-alive
    /// connection included, and to complete its TLS handshake; how long a request's body may
    /// pause between two of its pieces, refused `408` past it, as is a body that takes over
    /// [`Limits::body_read`] in all; and how long a write of its answer may make no progress, as
    /// to a client that never reads. A connection slower in any of them is closed or refused, so
    /// an idle or stalled connection holds a place of [`Limits::connections`] for at most this
    /// long.
    pub head_read: Duration,
    /// How long a request's whole body may take to arrive once its head has; a slower one is
    /// refused `408` (`story:test-step-headroom`). No flag of `run` sets it: a served run keeps
    /// the default, the listener's `BODY_READ`.
    pub body_read: Duration,
}

impl Limits {
    /// 512 connections, a head of 64 KiB and 100 headers, 30 s per request, 10 s per head and
    /// 10 s per body.
    pub const DEFAULT: Self = Self {
        connections: 512,
        head_bytes: 64 * 1024,
        headers: 100,
        request_time: Duration::from_secs(30),
        head_read: Duration::from_secs(10),
        body_read: Duration::from_secs(10),
    };
}

impl Default for Limits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Every route of the served components, component by component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surface {
    routes: Vec<Route>,
    console: bool,
    recorder: Option<Recorder>,
    panel: Option<&'static str>,
    /// The header each request proves its caller in, lowercase ([`Surface::proving_callers`]).
    caller_header: Option<String>,
    /// The secret the proxy presents in the secret header on each such request.
    caller_secret: Option<Secret>,
    /// The header the proxy presents the secret in, as given ([`Surface::secret_header`]);
    /// [`Surface::SECRET_HEADER`] unless one is named.
    secret_header: String,
    /// Every request must carry the secret, refused before anything is read without it
    /// ([`Surface::requiring_secret`]).
    secret_required: bool,
    /// What verifies the bearer token each request carries ([`Surface::verifying_tokens`]).
    caller_token: Option<Tokens>,
    /// The body `GET /api/served` answers, computed once the console routes are added
    /// ([`Surface::with_console`]); `None` without them.
    served: Option<Arc<str>>,
    /// The run's seed, which `GET /__spindle/seed` and `GET /__spindle/ready` read
    /// ([`Surface::with_seed`]); `None` for a run without one.
    seed: Option<SeedState>,
    /// The bounds its listener serves it within ([`Surface::limited`]).
    limits: Limits,
}

/// The proxy's secret: never written by `Debug`, so no surface printed for a diagnosis shows it.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Secret(String);

impl Secret {
    /// The secret itself, to compare a request's with; only the listener reads a request's
    /// headers.
    #[cfg_attr(not(feature = "listener"), allow(dead_code))]
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(..)")
    }
}

/// A bearer token that verifies nothing: its signature, issuer, audience, expiry or form fails
/// the check of a [`CallerToken`]. It carries no reason, so no answer or line can repeat the
/// token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unverified;

/// What verifies the bearer token a request carries and maps it to a caller
/// ([`Surface::verifying_tokens`]): a signed token checked against the issuer's keys, its claims
/// mapped to an actor and its attributes. `run --caller-token` provides one; this crate holds
/// none, so it builds without any token library.
pub trait CallerToken: Send + Sync {
    /// The caller `token` proves: `Ok(Some)` for a token that verifies and maps to a caller the
    /// model binds, `Ok(None)` for one that verifies and maps to none, `Err` for one that does not
    /// verify. The run's own routes under `/__spindle/` open to `Ok(Some)` as it is; a command or
    /// view binds the caller again, as every proven caller is.
    ///
    /// # Errors
    /// [`Unverified`] for a token that does not verify.
    fn caller(&self, token: &str) -> Result<Option<Caller>, Unverified>;
}

/// A surface's [`CallerToken`]: equal only to itself, and never written by `Debug`.
#[derive(Clone)]
pub(crate) struct Tokens(Arc<dyn CallerToken>);

impl Tokens {
    /// The verifier.
    #[cfg_attr(not(feature = "listener"), allow(dead_code))]
    pub(crate) fn verifier(&self) -> &dyn CallerToken {
        &*self.0
    }
}

impl PartialEq for Tokens {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Tokens {}

impl fmt::Debug for Tokens {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Tokens(..)")
    }
}

/// Whether `reserved` is one of the probes a surface [`Surface::verifying_tokens`] answers
/// without a token: `/__spindle/live`, `/__spindle/ready` and `/__spindle/seed`.
#[cfg_attr(not(feature = "listener"), allow(dead_code))]
pub(crate) fn probe(reserved: Option<Reserved>) -> bool {
    matches!(
        reserved,
        Some(Reserved::Live | Reserved::Ready | Reserved::Seed)
    )
}

/// Whether `reserved` is one of the probes a surface [`Surface::proving_callers`] answers without
/// the proxy's secret: `/__spindle/live` and `/__spindle/ready`, and their aliases `/livez` and
/// `/readyz`. The seed's state, which carries its counts, is not one
/// (`story:probes-answer-without-a-caller`, D1).
#[cfg_attr(not(feature = "listener"), allow(dead_code))]
pub(crate) fn health(reserved: Option<Reserved>) -> bool {
    matches!(reserved, Some(Reserved::Live | Reserved::Ready))
}

/// The constructors of a [`Surface`] whose commands run on a store reaching the stores of a set of
/// components, and whose views are read by a host running them and each route's own component
/// ([`Surface::reaching`]).
#[derive(Debug, Clone, Copy)]
pub struct Reaching<'r> {
    reached: &'r BTreeSet<String>,
}

impl Reaching<'_> {
    /// [`Surface::fixing_callers`], reaching the stores of the components
    /// [`Surface::reaching`] names.
    ///
    /// # Errors
    /// As [`Surface::new`].
    pub fn fixing_callers(
        self,
        ir: &EssIr,
        components: &[String],
        binding: Option<&Binding>,
        callers: &[Caller],
    ) -> Result<Surface, SurfaceError> {
        Surface::routed(ir, components, binding, callers, false, Some(self.reached))
    }

    /// [`Surface::proving_callers`], reaching the stores of the components
    /// [`Surface::reaching`] names.
    ///
    /// # Errors
    /// As [`Surface::proving_callers`].
    pub fn proving_callers(
        self,
        ir: &EssIr,
        components: &[String],
        binding: Option<&Binding>,
        header: &str,
        secret: &str,
    ) -> Result<Surface, SurfaceError> {
        Surface::proving(ir, components, binding, header, secret, Some(self.reached))
    }

    /// [`Surface::verifying_tokens`], reaching the stores of the components
    /// [`Surface::reaching`] names.
    ///
    /// # Errors
    /// As [`Surface::new`].
    pub fn verifying_tokens(
        self,
        ir: &EssIr,
        components: &[String],
        binding: Option<&Binding>,
        verifier: Arc<dyn CallerToken>,
    ) -> Result<Surface, SurfaceError> {
        Surface::verifying(ir, components, binding, verifier, Some(self.reached))
    }
}

impl Surface {
    /// The header a proxy presents the secret in on each request to a surface made
    /// [`Surface::proving_callers`], unless [`Surface::secret_header`] names another; a request
    /// without it, or with another value, proves no caller.
    pub const SECRET_HEADER: &'static str = "Spindle-Proxy-Secret";

    /// The surface of `components`: for each, the operations ESS derives for it, its accepted
    /// commands and, where it is `reached_by: network`, the views of the domains it owns.
    ///
    /// Each operation is served where [`ess_gen::http::bound_routes`] puts it, which is where
    /// `ess generate --kind openapi` (with `--http`, where a binding is given) publishes it:
    /// without a binding, or for an operation the binding does not name, ESS's derived route and
    /// status; for one it names, the binding's method and path, its path variables read into the
    /// input, the request it declares (`json`, `form` or `query`) and the status it lists for an
    /// outcome ([`ess_gen::http::listed`]).
    ///
    /// No caller is fixed, so no request proves an actor: a command some actor's `may:` names and
    /// a read-granted view are refused as ESS refuses a request authenticated as no caller, `403`
    /// `{"refused": "not granted", "actor": null}`, before anything is read
    /// ([`Route::not_granted`]); a command and a view no actor's grant names are served as no
    /// caller.
    ///
    /// A command or view this ingress cannot route keeps its route and is marked
    /// [`Unserved::Ingress`]: for a command, an outcome that answers with the command's retained
    /// result, or the caller attributes it reads where no caller is fixed; for a view, one
    /// answered other than as `rows`, or a parameter in the query string that no single scalar
    /// value carries; for either, a standard refusal the binding answers its own way or a path
    /// variable that is not a scalar. A command the kernel cannot select among the outcomes of
    /// ([`selects`](spindle_kernel::selects)) is marked [`Unserved::Kernel`], and a view the
    /// host's [`reads`](spindle_host::reads) refuses [`Unserved::Host`]. A command's outcome
    /// answered with a redirect or the `text` encoding, or one the kernel does not take
    /// ([`takes`](spindle_kernel::takes)) refuses that outcome alone ([`Route::refused`]); a
    /// command none of whose outcomes is left is marked as a whole.
    ///
    /// # Errors
    /// [`SurfaceError::NoComponent`] for a name `ir` does not declare,
    /// [`SurfaceError::Collision`] when two components claim one route,
    /// [`SurfaceError::Reserved`] for a route whose first segment is `__spindle`, and
    /// [`SurfaceError::Unsupported`] for a binding that answers a standard refusal its own way
    /// for every operation or declares a request body limit other than [`BODY_LIMIT`], or a path
    /// that is not a template.
    pub fn new(
        ir: &EssIr,
        components: &[String],
        binding: Option<&Binding>,
    ) -> Result<Self, SurfaceError> {
        Self::routed(ir, components, binding, &[], false, None)
    }

    /// [`Surface::new`], every command sent as `caller`: a command that reads its caller is
    /// served rather than marked [`Unserved::Ingress`], and the grant check still runs on each
    /// one. The caller is not checked here; bind it first ([`spindle_kernel::caller_binds`]).
    ///
    /// # Errors
    /// As [`Surface::new`].
    pub fn fixing_caller(
        ir: &EssIr,
        components: &[String],
        binding: Option<&Binding>,
        caller: &Caller,
    ) -> Result<Self, SurfaceError> {
        Self::routed(
            ir,
            components,
            binding,
            std::slice::from_ref(caller),
            false,
            None,
        )
    }

    /// [`Surface::new`], each command sent as the first of `callers` whose actor's `may:` names
    /// it, and each read-granted view read as the first that may read it ([`Route::caller`]). An
    /// operation none of them may run is sent as the first, so it answers ESS's standard refusal
    /// naming that actor and writes nothing. A command that reads its caller is served rather than
    /// marked [`Unserved::Ingress`]. With no callers this is [`Surface::new`]. The callers are not
    /// checked here; bind each first ([`spindle_kernel::caller_binds`]).
    ///
    /// # Errors
    /// As [`Surface::new`].
    pub fn fixing_callers(
        ir: &EssIr,
        components: &[String],
        binding: Option<&Binding>,
        callers: &[Caller],
    ) -> Result<Self, SurfaceError> {
        Self::routed(ir, components, binding, callers, false, None)
    }

    /// [`Surface::new`], each request for a command or view proving its own caller in the header
    /// `header` ([`Caller::proven`]), which a proxy in front of the listener sets once it has
    /// authenticated the request, beside `secret` in [`Surface::SECRET_HEADER`] (or the header
    /// [`Surface::secret_header`] names), by which the
    /// proxy is trusted: the listener reads both, and a command that reads its caller is served
    /// rather than marked [`Unserved::Ingress`]. Each request's caller is bound against the
    /// model before it is used, and the grant check runs as for a fixed caller: a command its
    /// actor's `may:` does not name, or a read-granted view it may not read, answers ESS's standard
    /// `403` naming that actor. A request without the header, with it more than once, or with a
    /// value that proves no caller of the model, and one whose secret is missing, given more than
    /// once or another (compared in time that depends only on the lengths), answers the standard
    /// refusal for a request authenticated as no caller, `403`
    /// `{"refused": "not granted", "actor": null}`, and nothing is read or written; no default
    /// caller is taken. The console routes and those under `/__spindle/` serve operator tooling
    /// behind the proxy: each answers a request that carries the secret, with or without a caller,
    /// and refuses one without it the same way, doing nothing; the probes and their aliases
    /// `/livez` and `/readyz` answer without it. A request [`crate::route`] answers
    /// carries no header, so there every request but one for a path no route has is refused.
    ///
    /// The headers are trusted only because the proxy sets them: the listener must be reachable
    /// only through the proxy, and the proxy must remove both from every request it forwards
    /// before setting its own.
    ///
    /// # Errors
    /// As [`Surface::new`]; [`SurfaceError::Header`] for a `header` that is no HTTP field name,
    /// is a header no proxy forwards as it came or the listener reads itself, or is
    /// [`Surface::SECRET_HEADER`], and [`SurfaceError::Secret`] for a `secret` that is empty or
    /// holds a byte that is no visible ASCII character.
    pub fn proving_callers(
        ir: &EssIr,
        components: &[String],
        binding: Option<&Binding>,
        header: &str,
        secret: &str,
    ) -> Result<Self, SurfaceError> {
        Self::proving(ir, components, binding, header, secret, None)
    }

    /// The surfaces whose commands run on a store reaching the stores of the components `reached`
    /// names, as a host running them in one process hands the kernel
    /// ([`spindle_kernel::execute_reaching`]): a command reading an entity one of them owns (a
    /// value, a `when_related:` guard, a row set) is served, where a surface made otherwise
    /// reaches the store of the component running it alone and marks it [`Unserved::Kernel`]
    /// ([`spindle_kernel::takes_reaching`]). A view is read the same way: one that reads an entity
    /// (its source, or one a reference names) owned by a component neither `reached` nor the
    /// route's own names is marked [`Unserved::Host`] with the host's refusal
    /// ([`spindle_host::reads_reaching`]), where a surface made otherwise reads every component's
    /// store and marks none (`story:cross-component-view-refused`). An empty set reaches each
    /// route's own component alone, as `run --front` builds its surface. Each constructor of
    /// [`Reaching`] is the one of [`Surface`] of its name.
    #[must_use]
    pub fn reaching(reached: &BTreeSet<String>) -> Reaching<'_> {
        Reaching { reached }
    }

    /// [`Surface::proving_callers`], reaching the stores `reached` names, or the running
    /// component's alone.
    fn proving(
        ir: &EssIr,
        components: &[String],
        binding: Option<&Binding>,
        header: &str,
        secret: &str,
        reached: Option<&BTreeSet<String>>,
    ) -> Result<Self, SurfaceError> {
        if !field_name(header)
            || uncarried(header)
            || header.eq_ignore_ascii_case(Self::SECRET_HEADER)
        {
            return Err(SurfaceError::Header {
                header: Some(header.to_owned()),
                secret_header: Self::SECRET_HEADER.to_owned(),
            });
        }
        if secret.is_empty() || !secret.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(SurfaceError::Secret);
        }
        let mut surface = Self::routed(ir, components, binding, &[], true, reached)?;
        surface.caller_header = Some(header.to_ascii_lowercase());
        surface.caller_secret = Some(Secret(secret.to_owned()));
        Ok(surface)
    }

    /// [`Surface::new`], each request proving its own caller by the bearer token it carries,
    /// `Authorization: Bearer <token>`, which `verifier` checks and maps to a caller
    /// ([`CallerToken`]): a command that reads its caller is served rather than marked
    /// [`Unserved::Ingress`], each request's caller is bound against the model before it is used,
    /// and the grant check runs as for a fixed caller.
    ///
    /// Its listener reads nothing of a request whose token is missing, given more than once or
    /// does not verify: it answers `401` with `WWW-Authenticate: Bearer`
    /// ([`crate::Answer::unauthenticated`]) on every route, the console routes and a path no
    /// route has included, and neither records nor counts it. Only `/__spindle/live`,
    /// `/__spindle/ready` and `/__spindle/seed`, the probes, answer without one. A token that
    /// verifies and maps to no caller of the model answers the standard refusal for a request
    /// authenticated as no caller, `403` `{"refused": "not granted", "actor": null}`, on a
    /// command or view, and nothing is read or written; it is refused so on every route under
    /// `/__spindle/` but the probes too, reading nothing they hold, and is not recorded there.
    /// Off loopback such a surface is served only over TLS (`Listener::bind_reading_on_tls`). A
    /// request [`crate::route`] answers carries no header, so there every request but the probes
    /// is refused `401`.
    ///
    /// # Errors
    /// As [`Surface::new`].
    pub fn verifying_tokens(
        ir: &EssIr,
        components: &[String],
        binding: Option<&Binding>,
        verifier: Arc<dyn CallerToken>,
    ) -> Result<Self, SurfaceError> {
        Self::verifying(ir, components, binding, verifier, None)
    }

    /// [`Surface::verifying_tokens`], reaching the stores `reached` names, or the running
    /// component's alone.
    fn verifying(
        ir: &EssIr,
        components: &[String],
        binding: Option<&Binding>,
        verifier: Arc<dyn CallerToken>,
        reached: Option<&BTreeSet<String>>,
    ) -> Result<Self, SurfaceError> {
        let mut surface = Self::routed(ir, components, binding, &[], true, reached)?;
        surface.caller_token = Some(Tokens(verifier));
        Ok(surface)
    }

    /// Whether each request proves its caller by a bearer token ([`Surface::verifying_tokens`]).
    pub fn verifies_tokens(&self) -> bool {
        self.caller_token.is_some()
    }

    /// The verifier of each request's bearer token, where the surface was made
    /// [`Surface::verifying_tokens`]; only the listener reads a request's headers.
    #[cfg_attr(not(feature = "listener"), allow(dead_code))]
    pub(crate) fn caller_token(&self) -> Option<&Tokens> {
        self.caller_token.as_ref()
    }

    /// The secret the proxy presents on each request, where the surface was made
    /// [`Surface::proving_callers`]; only the listener reads a request's headers.
    #[cfg_attr(not(feature = "listener"), allow(dead_code))]
    pub(crate) fn caller_secret(&self) -> Option<&Secret> {
        self.caller_secret.as_ref()
    }

    /// The header each request proves its caller in, lowercase, where the surface was made
    /// [`Surface::proving_callers`].
    pub fn caller_header(&self) -> Option<&str> {
        self.caller_header.as_deref()
    }

    /// This surface presenting the proxy's secret in the header `name` rather than
    /// [`Surface::SECRET_HEADER`]: a request with the secret there proves its caller, and one
    /// with it in [`Surface::SECRET_HEADER`] alone presents no secret. On a surface not made
    /// [`Surface::proving_callers`] the name is held and read by nothing.
    ///
    /// # Errors
    /// [`SurfaceError::Header`], holding both names, for a `name` that is no HTTP field name, is
    /// a header no proxy forwards as it came or the listener reads itself (`Connection`,
    /// `Transfer-Encoding`, `Content-Length`, `Host` and the like), or names the caller's header,
    /// case aside. A caller header spelled [`Surface::SECRET_HEADER`] was refused already by
    /// [`Surface::proving_callers`].
    pub fn secret_header(mut self, name: &str) -> Result<Self, SurfaceError> {
        let header = self.caller_header.clone();
        if !field_name(name)
            || uncarried(name)
            || header
                .as_deref()
                .is_some_and(|header| name.eq_ignore_ascii_case(header))
        {
            return Err(SurfaceError::Header {
                header,
                secret_header: name.to_owned(),
            });
        }
        name.clone_into(&mut self.secret_header);
        Ok(self)
    }

    /// The header the proxy presents its secret in: [`Surface::SECRET_HEADER`], or the one
    /// [`Surface::secret_header`] names.
    pub fn proxy_secret_header(&self) -> &str {
        &self.secret_header
    }

    /// This surface refusing every request that does not carry the proxy's secret in its secret
    /// header ([`Surface::proxy_secret_header`]) `403` `{"refused": "not granted", "actor":
    /// null}` before anything else of it is read or checked: its path, method, body and caller, on every route,
    /// the console routes and those under `/__spindle/` included, but the probes
    /// `/__spindle/live`, `/__spindle/ready`, `/livez` and `/readyz`, which answer without it
    /// (`story:probes-answer-without-a-caller`). Its listener serves it so
    /// wherever it is bound; one bound off loopback (`exposed`, feature `listener`) always does. A
    /// surface not made [`Surface::proving_callers`] has no secret to require, and no listener
    /// binds it once it requires one.
    #[must_use]
    pub fn requiring_secret(mut self) -> Self {
        self.secret_required = true;
        self
    }

    /// Whether every request must carry the secret ([`Surface::requiring_secret`]).
    #[cfg_attr(not(feature = "listener"), allow(dead_code))]
    pub(crate) fn secret_required(&self) -> bool {
        self.secret_required
    }

    /// This surface served within `limits` (`story:listener-limits`): its listener holds at most
    /// [`Limits::connections`] connections, answers a head over [`Limits::head_bytes`] or
    /// [`Limits::headers`] `431`, closes a connection that sends no head within
    /// [`Limits::head_read`], and answers every request within [`Limits::request_time`] of the end
    /// of its body read. Without it, [`Limits::DEFAULT`].
    #[must_use]
    pub fn limited(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The bounds its listener serves it within ([`Surface::limited`]).
    pub fn limits(&self) -> Limits {
        self.limits
    }

    fn routed(
        ir: &EssIr,
        components: &[String],
        binding: Option<&Binding>,
        callers: &[Caller],
        proves: bool,
        reached: Option<&BTreeSet<String>>,
    ) -> Result<Self, SurfaceError> {
        if let Some(binding) = binding
            && let Some(key) = binding.ir().refusals().keys().next()
        {
            return Err(SurfaceError::Unsupported {
                operation: "the binding".to_owned(),
                what: format!("its own answer to the standard refusal {key}"),
            });
        }
        if let Some(binding) = binding
            && let Some(limits) = binding.ir().limits()
            && limits.request_bytes != BODY_LIMIT as u64
        {
            return Err(SurfaceError::Unsupported {
                operation: "the binding".to_owned(),
                what: format!(
                    "a request body limit of {} bytes, where this ingress reads {BODY_LIMIT}",
                    limits.request_bytes
                ),
            });
        }
        let mut routes: Vec<Route> = Vec::new();
        for name in components {
            let component = ir
                .components()
                .values()
                .find(|component| component.name.as_str() == name)
                .ok_or_else(|| SurfaceError::NoComponent(name.clone()))?;
            for bound in ess_gen::http::bound_routes(ir, component, binding) {
                let route = route(ir, name, &bound, callers, proves, reached)?;
                if Reserved::of(&route.path).is_some() {
                    return Err(SurfaceError::Reserved {
                        operation: route.operation.to_string(),
                        method: route.method,
                        path: route.path,
                    });
                }
                if let Some(taken) = routes.iter().find(|taken| {
                    taken.method == route.method && same_template(&taken.segments, &route.segments)
                }) {
                    return Err(SurfaceError::Collision {
                        method: route.method,
                        path: route.path,
                        components: [taken.component.clone(), route.component],
                    });
                }
                routes.push(route);
            }
        }
        Ok(Self {
            routes,
            console: false,
            recorder: None,
            panel: None,
            caller_header: None,
            caller_secret: None,
            secret_header: Self::SECRET_HEADER.to_owned(),
            secret_required: false,
            caller_token: None,
            served: None,
            seed: None,
            limits: Limits::DEFAULT,
        })
    }

    /// This surface recording the requests its listener answers, the last `capacity` of them
    /// (held to 1 through [`REQUESTS_MOST`](crate::REQUESTS_MOST)) and the totals per
    /// [`Class`](crate::Class), and answering `GET /__spindle/requests` with them. Clones share
    /// the one recorder. The recorder holds every route, each a `routes` edge of
    /// `GET /__spindle/topology`, also one answered `501`.
    #[must_use]
    pub fn observing(self, capacity: usize) -> Self {
        self.observing_series(capacity, SeriesMode::PerCommand)
    }

    /// This surface [`Surface::observing`] the last `capacity` requests, its metrics written as
    /// `series` says: each label whose value comes from the specification its own series
    /// ([`SeriesMode::PerCommand`]), or every one of them written empty and the series summed
    /// ([`SeriesMode::Aggregated`]). The request log and the topology are the same in either
    /// mode.
    #[must_use]
    pub fn observing_series(mut self, capacity: usize, series: SeriesMode) -> Self {
        let routes = self
            .routes
            .iter()
            .map(|route| Routed {
                method: route.method.as_str().to_uppercase(),
                path: route.path.clone(),
                operation: route.operation.name().to_string(),
                kind: match route.operation {
                    Operation::Command(_) => "command",
                    Operation::View(_) => "view",
                },
            })
            .collect();
        self.recorder = Some(Recorder::new(capacity).routing(routes).with_series(series));
        self
    }

    /// This surface, where it is [`Surface::observing`], keeping one span tree per request it
    /// records (`story:request-span-tree`): each record names its `trace_id`, and
    /// `GET /__spindle/traces/{trace_id}` answers the `spindle.observe.Trace` while the record is
    /// in the ring. The thread that answers a request collects its spans
    /// ([`spindle_telemetry::spans`]); each span's domain and component are read from `ir`, the
    /// model the surface was made from. A surface that does not observe is returned as it is.
    #[cfg(feature = "listener")]
    #[must_use]
    pub fn tracing(mut self, ir: &EssIr) -> Self {
        self.recorder = self.recorder.map(|recorder| recorder.tracing(ir));
        self
    }

    /// This surface, where it is [`Surface::tracing`], handing each trace it records to a queue
    /// of at most `capacity` traces, and the queue's receiving end, which an exporter drains
    /// (`story:otlp-trace-export`): the listener thread never waits on the queue, and a trace
    /// that finds it full is dropped and counted in `spindle_trace_exports_total`. A surface that
    /// does not trace is returned as it is, with no queue.
    #[cfg(feature = "listener")]
    #[must_use]
    pub fn exporting_traces(mut self, capacity: usize) -> (Self, Option<crate::TraceExports>) {
        if !self.recorder.as_ref().is_some_and(Recorder::traces) {
            return (self, None);
        }
        let Some(recorder) = self.recorder.take() else {
            return (self, None);
        };
        let (recorder, exports) = recorder.exporting(capacity);
        self.recorder = Some(recorder);
        (self, Some(exports))
    }

    /// The recorder, where the surface was made [`Surface::observing`]; `None` otherwise.
    pub fn recorder(&self) -> Option<&Recorder> {
        self.recorder.as_ref()
    }

    /// This surface answering `GET /__spindle/ui`, where it is [`Surface::observing`], with
    /// `page`: the observe panel, one HTML page that loads nothing beside itself, answered with
    /// [`PANEL_POLICY`](crate::PANEL_POLICY). Without one an observing surface answers that
    /// route `503`.
    #[must_use]
    pub fn with_panel(mut self, page: &'static str) -> Self {
        self.panel = Some(page);
        self
    }

    /// The panel page, where the surface was given one ([`Surface::with_panel`]).
    pub fn panel(&self) -> Option<&'static str> {
        self.panel
    }

    /// This surface answering `GET /__spindle/seed` with what the run's seed publishes on `seed`,
    /// and `GET /__spindle/ready` `200` only once it reads ended, with or without a recorder
    /// (`story:seed-readiness`). Without one both answer as a run without a seed: `{"state":
    /// "none"}`, and ready.
    #[must_use]
    pub fn with_seed(mut self, seed: SeedState) -> Self {
        self.seed = Some(seed);
        self
    }

    /// The run's seed, where the surface was given one ([`Surface::with_seed`]).
    pub fn seed(&self) -> Option<&SeedState> {
        self.seed.as_ref()
    }

    /// This surface with the [`Console`] routes added where `implementation`, what
    /// `ingress.network` is bound to, is [`HTTP_LOOPBACK`](crate::HTTP_LOOPBACK); for any other
    /// implementation the surface is returned as it is, and no console route exists.
    ///
    /// A surface never given this call has no console route either: each console path then
    /// resolves as any other path, to a route that carries it or to `404`, whatever secret the
    /// request carries. `run --console off` serves such a surface, as `run` does by default where
    /// it listens off loopback (`exposed`, feature `listener`); it makes this call on a copy
    /// first, so a route at a console path is refused there too.
    ///
    /// # Errors
    /// [`SurfaceError::Shadowed`] when a route the binding or ESS publishes has a path a console
    /// route also has, under any method: the console never shadows one.
    pub fn with_console(mut self, implementation: &str) -> Result<Self, SurfaceError> {
        if implementation != crate::HTTP_LOOPBACK {
            return Ok(self);
        }
        for console in Console::ALL {
            if let Some(route) = self
                .routes
                .iter()
                .find(|route| route.carried(console.path()).is_some())
            {
                return Err(SurfaceError::Shadowed {
                    console,
                    operation: route.operation.to_string(),
                    method: route.method,
                    path: route.path.clone(),
                });
            }
        }
        self.console = true;
        self.served = Some(crate::console::served(&self).to_string().into());
        Ok(self)
    }

    /// The body `GET /api/served` answers, where the surface has the console routes.
    pub(crate) fn served(&self) -> Option<Arc<str>> {
        self.served.clone()
    }

    /// Every route, component by component.
    pub fn routes(&self) -> &[Route] {
        &self.routes
    }

    /// Every route, component by component and, within one, in name order: commands, then
    /// views, each by qualified name, as the compiled model's maps hold them. The order
    /// [`Surface::unserved`] names them in, and `GET /api/served` lists them in.
    pub fn operations(&self) -> Vec<&Route> {
        let mut operations: Vec<&Route> = self.routes.iter().collect();
        let component = |route: &Route| {
            self.routes
                .iter()
                .position(|first| first.component == route.component)
        };
        operations.sort_by_cached_key(|route| (component(route), route.operation.to_string()));
        operations
    }

    /// Every route whose operation is not served, in the order of [`Surface::operations`].
    pub fn unserved(&self) -> Vec<&Route> {
        self.operations()
            .into_iter()
            .filter(|route| route.unserved.is_some())
            .collect()
    }

    /// What a served run reports before it listens, one line each: every operation not served
    /// ([`Route::not_served`], in the order of [`Surface::unserved`]), then every outcome of a
    /// served command answered `501` where a request selects it ([`Route::refused`]), route by
    /// route. `run` prints each on stderr; a wasm host hands them to its caller.
    pub fn report(&self) -> Vec<String> {
        let unserved = self.unserved().into_iter().filter_map(Route::not_served);
        let refused = self.routes.iter().flat_map(|route| {
            route.refused().iter().map(move |(outcome, why)| {
                format!(
                    "unsupported outcome `{}/{outcome}` at {} {}, answered 501 where a request \
                     selects it: {why}",
                    route.operation.name(),
                    route.method.as_str().to_uppercase(),
                    route.path
                )
            })
        });
        unserved.chain(refused).collect()
    }

    /// Whether the surface serves no operation, one of them one the ingress cannot route: a run
    /// that would is refused before it listens, with [`Surface::report`]'s lines and
    /// [`Surface::serves_nothing_reason`].
    pub fn serves_nothing(&self) -> bool {
        let unserved = self.unserved();
        !unserved.is_empty()
            && unserved.len() == self.routes.len()
            && unserved
                .iter()
                .any(|route| matches!(route.unserved(), Some(Unserved::Ingress(_))))
    }

    /// Why a run serving `components` is refused where [`Surface::serves_nothing`].
    pub fn serves_nothing_reason(components: &[String]) -> String {
        format!(
            "{} serves no operation: each one above is one this ingress cannot route or the \
             kernel does not run",
            components.join(", ")
        )
    }

    /// The route a request with `method` (compared exactly, RFC 9110 §9.1) and `path` is for.
    /// Compiling the binding refuses two templates of one method that are the same but for
    /// variable names (`ESS-HTTP-010`) or that cross (`ESS-HTTP-011`); from ESS 0.89.0 it admits a
    /// nested pair, where one template holds the literal at every position the two differ. Of the
    /// routes of `method` that match, the one ESS's dispatch order tries first answers
    /// ([`ess_gen::http::dispatch_order`]): the more specific of a nested pair, whatever order the
    /// routes are declared or held in, and otherwise the first. A path no route of `method`
    /// matches answers the methods of the routes that do, sorted and each once, as ESS's served
    /// application names them in `Allow`. A console route, where the surface has
    /// them, is matched exactly by path and method, and a console path under another method
    /// answers every method the console serves there (`GET, POST` at `/api/clock`); no other route
    /// shares its path ([`Surface::with_console`]). A
    /// path under the reserved prefix `/__spindle/` is matched before either, with or without a
    /// recorder, so that it never reaches a route of the specification.
    pub fn resolve(&self, method: &str, path: &str) -> Resolved<'_> {
        if let Some(reserved) = Reserved::of(path) {
            return Resolved::Reserved(reserved);
        }
        if self.console {
            let mut at_path = Console::ALL
                .into_iter()
                .filter(|console| console.path() == path)
                .peekable();
            if at_path.peek().is_some() {
                let mut methods = Vec::new();
                for console in at_path {
                    if console.method().as_str().to_uppercase() == method {
                        return Resolved::Console(console);
                    }
                    methods.push(console.method());
                }
                // As every other path: sorted, each method once.
                methods.sort_unstable_by_key(|method| method.as_str());
                methods.dedup();
                return Resolved::WrongMethod(methods);
            }
        }
        let mut served = Vec::new();
        let mut matched = Vec::new();
        for route in &self.routes {
            let Some(carried) = route.carried(path) else {
                continue;
            };
            if route.method.as_str().to_uppercase() == method {
                matched.push((route, carried));
            } else {
                served.push(route.method);
            }
        }
        let rows: Vec<(&str, &str)> = matched
            .iter()
            .map(|(route, _)| (route.method.as_str(), route.path.as_str()))
            .collect();
        if let Some(&first) = ess_gen::http::dispatch_order(&rows).first() {
            let (route, carried) = matched.swap_remove(first);
            return match carried {
                Ok(carried) => Resolved::Found(route, carried),
                Err(why) => Resolved::Malformed(route, why),
            };
        }
        if served.is_empty() {
            Resolved::NotFound
        } else {
            // As ESS's served application names them in `Allow`: sorted, each method once.
            served.sort_unstable_by_key(|method| method.as_str());
            served.dedup();
            Resolved::WrongMethod(served)
        }
    }
}

/// Whether two templates name one route under ESS's rule (ESS-HTTP-010): the same segments, the
/// variable names erased.
fn same_template(left: &[Segment], right: &[Segment]) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|pair| match pair {
            (Segment::Variable(_), Segment::Variable(_)) => true,
            (left, right) => left == right,
        })
}

/// Whether `byte` is a token character (RFC 9110 §5.6.2), what an HTTP field name is made of.
fn token(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte)
}

/// The headers no proxy forwards as they came (hop-by-hop, RFC 9110 §7.6.1, and those RFC 9112
/// and RFC 7230 §6.1 name with them) and those the listener reads itself to frame or route a
/// request: neither can carry a caller's proof or the proxy's secret.
const UNCARRIED_HEADERS: [&str; 13] = [
    "connection",
    "keep-alive",
    "proxy-connection",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
    "proxy-authenticate",
    "proxy-authorization",
    "content-length",
    "content-type",
    "host",
    "expect",
];

/// Whether `name` is an HTTP field name: one or more token characters.
fn field_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(token)
}

/// Whether `name` is one of [`UNCARRIED_HEADERS`], case aside.
fn uncarried(name: &str) -> bool {
    UNCARRIED_HEADERS
        .iter()
        .any(|header| name.eq_ignore_ascii_case(header))
}

/// One route of `component`, owned: served, or kept and marked [`Unserved`] with what it uses
/// that this ingress, the kernel or the host does not run. Where `proves`, each request proves its
/// own caller ([`Route::proves`]). A command runs on a store reaching the stores `reached` names,
/// or the running component's alone ([`refuse`]). A view is read by a host running the components
/// `reached` names and `component` ([`spindle_host::reads_reaching`]), or, where none is named,
/// by one running every component ([`spindle_host::reads`]).
///
/// # Errors
/// [`SurfaceError::Unsupported`] when the route's path is not a template ESS reads, so that no
/// request can be matched to it.
fn route(
    ir: &EssIr,
    component: &str,
    bound: &ess_gen::http::Route<'_>,
    callers: &[Caller],
    proves: bool,
    reached: Option<&BTreeSet<String>>,
) -> Result<Route, SurfaceError> {
    let operation = bound.serves.operation();
    let path = bound.path.clone();
    let segments = ess_http::template(&path).map_err(|reasons| SurfaceError::Unsupported {
        operation: operation.to_string(),
        what: format!("the path {path}: {reasons:?}"),
    })?;
    let caller = chosen(ir, &operation, callers);
    let domain = match bound.serves {
        ess_gen::http::Served::Command(handle) => ir.command(handle).domain.name().to_string(),
        ess_gen::http::Served::View(handle) => ir.view(handle).domain.name().to_string(),
    };
    let mut route = Route {
        component: component.to_owned(),
        method: bound.method.binding(),
        path,
        operation,
        domain,
        segments,
        declared: bound.declared.is_some(),
        variables: Vec::new(),
        queried: Vec::new(),
        statuses: BTreeMap::new(),
        input: Vec::new(),
        encoding: Encoding::Json,
        unknown: Unknown::Refuse,
        parameters: Vec::new(),
        beside: Vec::new(),
        bare: None,
        responding: Vec::new(),
        bodies: BTreeMap::new(),
        headers: BTreeMap::new(),
        view_answer: ViewAnswer::default(),
        empty: None,
        unserved: None,
        refused: Vec::new(),
        caller: caller.cloned(),
        not_granted: false,
        proves,
        unproven: Vec::new(),
    };
    route.not_granted = match (&route.operation, caller) {
        (Operation::Command(command), Some(caller)) => !may_run(ir, &caller.actor, command),
        (Operation::Command(command), None) => !proves && run_granted(ir, command),
        (Operation::View(view), Some(caller)) => !may_read(ir, &caller.actor, view),
        (Operation::View(view), None) => !proves && read_granted(ir, view),
    };
    match (served(ir, bound, &mut route), &route.operation) {
        (Err(what), _) => {
            route.variables.clear();
            route.queried.clear();
            route.statuses.clear();
            route.responding.clear();
            route.bodies.clear();
            route.headers.clear();
            route.view_answer = ViewAnswer::default();
            route.empty = None;
            route.refused.clear();
            route.unserved = Some(Unserved::Ingress(what));
        }
        (Ok(()), Operation::Command(_)) => {
            if let ess_gen::http::Served::Command(handle) = bound.serves {
                refuse(ir, ir.command(handle), &mut route, reached);
            }
        }
        (Ok(()), Operation::View(view)) => {
            // The route's own component runs where the route is served, so it is reached.
            let read = match reached {
                Some(reached) => {
                    let mut reached = reached.clone();
                    reached.insert(component.to_owned());
                    spindle_host::reads_reaching(ir, view, &reached)
                }
                None => spindle_host::reads(ir, view),
            };
            if let Err(refused) = read {
                route.unserved = Some(Unserved::Host(refused.to_string()));
            }
        }
    }
    Ok(route)
}

/// Whether some declared actor's `may:` names `command`: ESS's served surface then checks every
/// request's grant, and one that proves no caller is refused.
fn run_granted(ir: &EssIr, command: &str) -> bool {
    ir.actors().values().any(|declared| {
        declared
            .may
            .iter()
            .any(|granted| granted.name().to_string() == command)
    })
}

/// Whether `view` is read-granted: some declared actor's `may:` names it
/// ([`ess_compiler::ir::ResolvedActor::may_read`]); a view no actor names is open.
fn read_granted(ir: &EssIr, view: &str) -> bool {
    ir.actors().values().any(|declared| {
        declared
            .may_read
            .iter()
            .any(|granted| granted.name().to_string() == view)
    })
}

/// The fixed caller `operation` is sent or read as: the first of `callers` whose actor may run the
/// command or read the view, else the first, whom the grant check then refuses; `None` without
/// callers. A view no actor's grant names is open, so the first may read it.
fn chosen<'a>(ir: &EssIr, operation: &Operation, callers: &'a [Caller]) -> Option<&'a Caller> {
    let granted = |caller: &&Caller| match operation {
        Operation::Command(command) => may_run(ir, &caller.actor, command),
        Operation::View(view) => may_read(ir, &caller.actor, view),
    };
    callers.iter().find(granted).or_else(|| callers.first())
}

/// Whether `actor` may send `command`: a declared actor whose `may:` names it
/// ([`ess_compiler::ir::ResolvedActor::may`]), the grant the kernel checks before it runs one.
pub(crate) fn may_run(ir: &EssIr, actor: &str, command: &str) -> bool {
    ir.actors().iter().any(|(name, declared)| {
        name.to_string() == actor
            && declared
                .may
                .iter()
                .any(|granted| granted.name().to_string() == command)
    })
}

/// Whether `actor` may read `view`, by ESS's read grants: a view no actor's `may:` names is open
/// to every actor; a read-granted one only to an actor whose `may:` names it
/// ([`ess_compiler::ir::ResolvedActor::may_read`]).
pub(crate) fn may_read(ir: &EssIr, actor: &str, view: &str) -> bool {
    if !read_granted(ir, view) {
        return true;
    }
    ir.actors().iter().any(|(name, declared)| {
        name.to_string() == actor
            && declared
                .may_read
                .iter()
                .any(|granted| granted.name().to_string() == view)
    })
}

/// Marks what the route of `command`, once [`served`] filled it, does not run. Each outcome the
/// kernel does not take on a store reaching the stores `reached` names
/// ([`spindle_kernel::takes_reaching`]), or the running component's alone
/// ([`spindle_kernel::takes`]), is refused beside those this ingress does not
/// answer, in declaration order. Where the kernel cannot select among the outcomes
/// ([`spindle_kernel::selects`]) or none is left to serve, the whole route is marked instead: by
/// what this ingress does not serve, first, which is answered before the request is read, else
/// by what the kernel does not run.
fn refuse(
    ir: &EssIr,
    command: &ess_compiler::ir::ResolvedCommand,
    route: &mut Route,
    reached: Option<&BTreeSet<String>>,
) {
    let mut refused = Vec::new();
    for outcome in &command.outcomes {
        let name = outcome.name.to_string();
        let taken = match reached {
            Some(reached) => spindle_kernel::takes_reaching(ir, command, outcome, reached),
            None => spindle_kernel::takes(ir, command, outcome),
        };
        if let Some(at) = route.refused.iter().position(|(listed, _)| *listed == name) {
            refused.push(route.refused.remove(at));
        } else if let Err(why) = taken {
            refused.push((name, Unserved::Kernel(why.to_string())));
        }
    }
    let selection = spindle_kernel::selects(command).err();
    let none_left = !command.outcomes.is_empty() && refused.len() == command.outcomes.len();
    if selection.is_none() && !none_left {
        route.refused = refused;
        return;
    }
    let ingress = refused
        .iter()
        .find(|(_, why)| matches!(why, Unserved::Ingress(_)))
        .map(|(_, why)| why.clone());
    if let Some(why) = ingress {
        route.variables.clear();
        route.statuses.clear();
        route.responding.clear();
        route.bodies.clear();
        route.headers.clear();
        route.unserved = Some(why);
    } else {
        route.unserved = selection
            .map(|refused| Unserved::Kernel(refused.to_string()))
            .or_else(|| refused.into_iter().next().map(|(_, why)| why));
    }
}

/// Fills `route`'s variables, input, request (with the fields a `json` or `form` request reads
/// from the query string beside its body, `request.query`: [`Route::query_input`]), statuses, the
/// bodies its outcomes answer other than with the envelope and the headers they declare, a view's
/// answer form and its `single`
/// route's answer for no row, and lists among its refused outcomes
/// each one answered with a redirect or the `text` encoding ([`unwritten`]), or
/// without a status; `Err` names what it uses that this ingress does not serve: a view answered
/// with another representation its query selects, a standard
/// refusal the binding answers its own way, a request body limit other than [`BODY_LIMIT`], a
/// `multipart` request, a command whose outcome answers with its retained result, a path variable
/// or a view parameter in the query string that is not a scalar, or a command that reads its
/// caller where the route neither fixes a caller nor has each request prove one
/// ([`Surface::proving_callers`], design §11), whose attributes it keeps for
/// [`Route::reads_caller`].
fn served(ir: &EssIr, bound: &ess_gen::http::Route<'_>, route: &mut Route) -> Result<(), String> {
    for (variable, field) in ess_gen::http::path_fields(ir, bound) {
        let position = route
            .segments
            .iter()
            .position(|segment| *segment == Segment::Variable(variable.clone()))
            .ok_or_else(|| format!("the variable {variable}"))?;
        let flat = ess_gen::http::scalar(ir, &field.type_ref)
            .ok_or_else(|| format!("{} in the path, which is not a scalar", field.name))?;
        route.variables.push(Variable {
            position,
            field: field.name.clone(),
            flat,
            decimal: is_primitive(ir, &field.type_ref, "Decimal"),
            instant: is_primitive(ir, &field.type_ref, "Timestamp"),
        });
    }
    if let Some(declared) = bound.declared
        && let Some(key) = declared.refusals.keys().next()
    {
        return Err(format!("its own answer to the standard refusal {key}"));
    }
    match bound.serves {
        ess_gen::http::Served::Command(handle) => {
            let read = spindle_kernel::caller_reads(ir, ir.command(handle));
            if !read.is_empty() && route.caller.is_none() && !route.proves {
                route.unproven = read.iter().map(ToString::to_string).collect();
                return Err(format!(
                    "the caller attributes it reads ({}), which no HTTP caller proves here",
                    read.iter()
                        .map(|attribute| format!("`{attribute}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            route.input = ir
                .command(handle)
                .input
                .iter()
                .map(|field| field.name.clone())
                .collect();
            let request = ess_gen::http::request(bound);
            if request.encoding == Encoding::Multipart {
                return Err("a `multipart/form-data` request".to_owned());
            }
            let mut outside = ess_gen::http::carried(ir, bound);
            outside.extend(ess_gen::http::queried(bound.declared));
            route.bare =
                ess_gen::http::bare_body(ir.command(handle), bound.declared).map(|field| {
                    (
                        field.name.clone(),
                        ess_gen::http::body_required_without(ir.command(handle), &outside),
                    )
                });
            route.beside = request
                .query_fields()
                .filter_map(|name| {
                    ir.command(handle)
                        .input
                        .iter()
                        .find(|field| field.name == name)
                })
                .map(|field| {
                    let (shape, flat) = ess_gen::http::flat(ir, &field.type_ref)
                        .unwrap_or((Shape::One, Flat::Text));
                    Parameter {
                        wire: ess_gen::schema::wire_field_name(field).to_owned(),
                        field: field.name.clone(),
                        flat,
                        shape,
                        carried: false,
                    }
                })
                .collect();
            if let Some(limits) = bound.declared.and_then(|declared| declared.limits)
                && limits.request_bytes != BODY_LIMIT as u64
            {
                return Err(format!(
                    "a request body limit of {} bytes, where this ingress reads {BODY_LIMIT}",
                    limits.request_bytes
                ));
            }
            route.encoding = request.encoding;
            route.unknown = request.unknown;
            if request.encoding != Encoding::Json {
                let carried = ess_gen::http::carried(ir, bound);
                route.parameters = ir
                    .command(handle)
                    .input
                    .iter()
                    .map(|field| {
                        let (shape, flat) = ess_gen::http::flat(ir, &field.type_ref)
                            .unwrap_or((Shape::One, Flat::Text));
                        Parameter {
                            wire: ess_gen::schema::wire_field_name(field).to_owned(),
                            field: field.name.clone(),
                            flat,
                            shape,
                            carried: carried.contains(field.name.as_str()),
                        }
                    })
                    .collect();
            }
            for outcome in &ir.command(handle).outcomes {
                if outcome.retains_result {
                    return Err(format!(
                        "{}, which answers with the command's response",
                        outcome.name
                    ));
                }
                if ess_http::status::answers_with_response(ir, outcome) {
                    route.responding.push(outcome.name.to_string());
                }
                let status = match ess_gen::http::listed(bound, outcome) {
                    Some(listed) => match unwritten(listed) {
                        Some(what) => Err(format!("{} answered {what}", outcome.name)),
                        None => {
                            if listed.body != Body::Envelope {
                                route
                                    .bodies
                                    .insert(outcome.name.to_string(), listed.body.clone());
                            }
                            if !listed.headers.is_empty() {
                                route
                                    .headers
                                    .insert(outcome.name.to_string(), listed.headers.clone());
                            }
                            Ok(listed.status)
                        }
                    },
                    None => ess_http::status::outcome_status(ir, outcome)
                        .parse()
                        .map_err(|_| format!("{} without a status", outcome.name)),
                };
                match status {
                    Ok(status) => {
                        route.statuses.insert(outcome.name.to_string(), status);
                    }
                    Err(what) => route
                        .refused
                        .push((outcome.name.to_string(), Unserved::Ingress(what))),
                }
            }
        }
        ess_gen::http::Served::View(handle) => {
            if let Some(declared) = bound.declared {
                route.view_answer = declared.body.clone();
                route.empty = declared.empty.clone();
                if !declared.representations.is_empty() {
                    return Err(
                        "a view whose query selects another representation of its rows, such as CSV"
                            .to_owned(),
                    );
                }
            }
            for param in &ir.view(handle).params {
                if route
                    .variables
                    .iter()
                    .any(|variable| variable.field == param.name)
                {
                    continue;
                }
                // ESS 0.88.0: `ess_gen::http::flat` reads no `Optional<List<T>>`, which
                // `openapi::view_parameters` publishes as a list (`is_list`); the `Optional` is
                // stripped first, and the host checks presence against the declared type.
                let (list, flat) = match ess_gen::http::flat(ir, param.type_ref.required()) {
                    Some((Shape::List, flat)) => (true, flat),
                    Some((Shape::One | Shape::Optional, flat)) => (false, flat),
                    None => {
                        return Err(format!(
                            "the parameter {}, which no single query value carries",
                            param.name
                        ));
                    }
                };
                route.queried.push(Queried {
                    field: param.name.clone(),
                    wire: ess_gen::schema::wire_field_name(param).to_owned(),
                    flat,
                    list,
                    decimal: is_primitive(ir, &param.type_ref, "Decimal"),
                });
            }
        }
    }
    Ok(())
}

/// What of `listed`, a command outcome's answer as the binding lists it, this ingress does not
/// write, in words; `None` where it writes all of it: the status with the envelope,
/// `response`, `response.<field>`, the error object `{<member>: error}` or `none` as
/// `application/json` or no body, with the headers it declares ([`Route::headers`]). Each of a
/// redirect and a response encoding other than `json` is named.
///
/// Every member of the answer is read by name, so a member a later ESS adds fails to compile here
/// rather than going unwritten unnamed.
fn unwritten(listed: &ess_http::Outcome) -> Option<String> {
    let ess_http::Outcome {
        status: _,
        body,
        encoding,
        headers: _,
        redirect,
    } = listed;
    let mut what = Vec::new();
    match body {
        Body::Envelope
        | Body::Response
        | Body::ResponseField(_)
        | Body::Wrapped { .. }
        | Body::None
        | Body::Error { .. } => {}
    }
    match encoding {
        ResponseEncoding::Json => {}
        ResponseEncoding::Text => what.push(format!("in the `{encoding}` encoding")),
    }
    if redirect.is_some() {
        what.push("with a redirect".to_owned());
    }
    match what.split_last() {
        None => None,
        Some((last, [])) => Some(last.clone()),
        Some((last, rest)) => Some(format!("{} and {last}", rest.join(", "))),
    }
}

#[cfg(test)]
mod tests {
    use super::{Caller, Flat, Queried, Surface, date_time, same_value, unique_members};
    use serde_json::{Value, json};

    #[test]
    fn a_path_echo_is_the_same_value_or_a_number_denoting_the_same_integer() {
        for (member, carried) in [
            (json!("t1"), json!("t1")),
            (json!(2), json!(2)),
            (json!(2.0), json!(2)),
            (json!(-0.0), json!(0)),
            (json!(true), json!(true)),
        ] {
            assert!(same_value(&member, &carried), "{member} and {carried}");
        }
        for (member, carried) in [
            (json!("t2"), json!("t1")),
            (json!("2"), json!(2)),
            (json!(2.5), json!(2)),
            (json!(3), json!(2)),
            (json!(null), json!("t1")),
        ] {
            assert!(!same_value(&member, &carried), "{member} and {carried}");
        }
    }

    #[test]
    fn a_member_named_twice_at_any_depth_or_spelling_is_found() {
        for twice in [
            r#"{"actor": "A", "actor": "B"}"#,
            r#"{"actor": "A", "actor": "B"}"#,
            r#"{"actor": "A", "caller": {"id": 1, "id": 2}}"#,
            r#"{"actor": "A", "caller": {"list": [{"x": 1, "x": 2}]}}"#,
        ] {
            assert!(!unique_members(twice), "{twice}");
            assert_eq!(Caller::proven(twice.as_bytes()), None, "{twice}");
        }
    }

    #[test]
    fn names_in_values_and_in_sibling_objects_are_not_members_named_twice() {
        for once in [
            r#"{"actor": "actor", "caller": {"actor": "\"actor\": {\"a\": 1, \"a\": 2}"}}"#,
            r#"{"actor": "A", "caller": {"rows": [{"id": 1}, {"id": 2}], "id": 3}}"#,
            r#"{"actor": "A", "caller": {"k\"ey": 1, "key": 2}}"#,
        ] {
            assert!(unique_members(once), "{once}");
        }
        assert!(
            Caller::proven(br#"{"actor": "A", "caller": {"actor": "B"}}"#).is_some(),
            "an attribute may share the name actor"
        );
    }

    #[test]
    fn a_surface_without_observe_holds_no_recorder() {
        let ir = spindle_spec::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/desk"),
        )
        .expect("the desk fixture compiles")
        .ir;
        let surface = Surface::new(&ir, &["desk".to_owned()], None).expect("the desk is served");
        assert!(surface.recorder().is_none());
        let console = surface
            .clone()
            .with_console(crate::HTTP_LOOPBACK)
            .expect("the console is added");
        assert!(console.recorder().is_none(), "the console adds no recorder");
        let observed = surface.observing(3);
        assert_eq!(observed.recorder().map(crate::Recorder::capacity), Some(3));
    }

    fn queried(decimal: bool) -> Queried {
        Queried {
            field: "amount".to_owned(),
            wire: "amount".to_owned(),
            flat: Flat::Text,
            list: false,
            decimal,
        }
    }

    #[test]
    fn an_instant_is_read_as_rfc_3339_spells_it() {
        for admitted in [
            "2026-11-25T10:00:00Z",
            "2026-11-25t10:00:00z",
            "2024-02-29T23:59:59.123456789+01:00",
            "2026-12-31T23:59:60Z",
            "2026-12-31T22:59:60-01:00",
        ] {
            assert!(date_time(admitted), "{admitted}");
        }
        for refused in [
            "yesterday",
            "2026-11-25",
            "2026-11-25T10:00:00",
            "2025-02-29T10:00:00Z",
            "2026-11-25T24:00:00Z",
            "2026-11-25T10:00:00.Z",
            "2026-11-25T10:00:60Z",
            "2026-11-25T10:00:00+1:00",
            "2026-11-25 10:00:00Z",
        ] {
            assert!(!date_time(refused), "{refused}");
        }
    }

    #[test]
    fn decimal_text_is_read_as_the_number_it_spells_and_nothing_else_is() {
        let amount = queried(true);
        assert_eq!(amount.value("3.25".to_owned()), Some(json!(3.25)));
        assert_eq!(
            amount.value("-2".to_owned()),
            Some(json!(-2.0)),
            "ESS's `Number` writes a decimal as binary64, as the kernel writes one"
        );
        for text in ["abc", "1e3", ".5", "01", "+1", "3.2.5"] {
            assert_eq!(
                amount.value(text.to_owned()),
                Some(Value::String(text.to_owned())),
                "`{text}` is no decimal literal, so it stays text for the host to refuse"
            );
        }
        assert_eq!(amount.value(String::new()), None, "empty text is malformed");
        assert_eq!(
            queried(false).value("3.25".to_owned()),
            Some(Value::String("3.25".to_owned())),
            "only a `Decimal` is read as a number"
        );
    }
}
