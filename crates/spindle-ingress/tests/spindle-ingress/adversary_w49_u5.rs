//! Adversary cases for `story:command-input-decimal-text` (wave 49, unit U5): a `Decimal` is
//! read from a command input as the decimal string ESS publishes and still as a JSON number, and
//! every `Decimal` the ingress writes is a decimal string holding the text of the binary64 value
//! the kernel holds, "not the spelling sent" (`"12.50"` sent reads `"12.5"`, `1e2` sent reads
//! `"100.0"`): one value, one text.
//!
//! The fixture `tests/fixtures/locker` (see [`super::binding_shapes`]); the nested shapes case
//! writes a model of its own into a scratch directory under the cargo target directory.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};
use spindle_host::Host;
use spindle_ingress::Surface;

use super::binding_shapes::{binding, host, ir, parsed, send, surface};

const SERIAL: &str = "1b4e28ba-2fa1-41d2-883f-0016d3cca427";

/// `RentLocker` at `POST /lockers`, `TouchLocker` with its rent in the path at
/// `PUT /touch/{value}`, `AllLockers` at `GET /lockers`.
const ROUTES: &str = "  - command: locker.cabinet.RentLocker
    method: post
    path: /lockers
    outcomes:
      rented: {status: 201}
  - command: locker.cabinet.TouchLocker
    method: put
    path: /touch/{value}
    parameters: {value: input.rent}
    outcomes:
      rent-negative: {status: 422}
      touched: {status: 200}
  - view: locker.cabinet.AllLockers
    method: get
    path: /lockers
";

/// The `n`th locker id.
fn locker(n: usize) -> String {
    format!("00000000-0000-4000-8000-{n:012}")
}

/// The input `RentLocker` creates the locker `id` with, its rent the JSON text `rent`.
fn rented(id: &str, rent: &str) -> Value {
    let text = format!(
        r#"{{"locker_id": "{id}", "code": "front door", "open": true, "rent": {rent},
            "since": "2026-11-25T10:00:00Z", "term": "PT30M", "serial": "{SERIAL}",
            "badge": "b-cd"}}"#
    );
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("JSON {text}: {error}"))
}

struct Served {
    surface: Surface,
    host: Host,
    _state: tempfile::TempDir,
}

impl Served {
    fn start() -> Self {
        let ir = ir();
        let bound = binding(&ir, ROUTES);
        let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
        Self {
            surface: surface(&ir, &bound)
                .with_console(spindle_ingress::HTTP_LOOPBACK)
                .expect("the console routes"),
            host: host(&ir, state.path()),
            _state: state,
        }
    }

    /// Rents the locker `id` at `rent` (JSON text): the status and the body.
    fn rent(&mut self, id: &str, rent: &str) -> (u16, Value) {
        let response = send(
            &self.surface,
            &mut self.host,
            "POST",
            "/lockers",
            Some(rented(id, rent)),
        );
        (response.status, parsed(&response))
    }

    /// Touches the locker `id` with the path segment `segment` as its rent: the status and body.
    fn touch(&mut self, id: &str, segment: &str) -> (u16, String) {
        let mut body = rented(id, "0");
        body.as_object_mut().expect("an object").remove("rent");
        let response = send(
            &self.surface,
            &mut self.host,
            "PUT",
            &format!("/touch/{segment}"),
            Some(body),
        );
        (response.status, response.body)
    }

    /// The `rent` of the locker `id`, as `GET /lockers` answers it.
    fn row_rent(&mut self, id: &str) -> Value {
        let response = send(&self.surface, &mut self.host, "GET", "/lockers", None);
        assert_eq!(response.status, 200, "{}", response.body);
        let body = parsed(&response);
        body["rows"]
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["locker_id"] == id))
            .map_or(Value::Null, |row| row["rent"].clone())
    }

    /// The `rent` of the `LockerRented` event of locker `id`, as `GET /api/events` answers it.
    fn event_rent(&mut self, id: &str) -> Value {
        let response = send(&self.surface, &mut self.host, "GET", "/api/events", None);
        assert_eq!(response.status, 200, "{}", response.body);
        let body = parsed(&response);
        body["events"]
            .as_array()
            .and_then(|events| {
                events.iter().find(|event| {
                    event["event"] == "locker.cabinet.LockerRented"
                        && event["payload"]["locker_id"] == id
                })
            })
            .map_or(Value::Null, |event| event["payload"]["rent"].clone())
    }
}

/// Whether `text` matches ESS's `DECIMAL_PATTERN`, `^-?(0|[1-9][0-9]*)(\.[0-9]+)?$`, written
/// here from the pattern, not from the unit's code.
fn in_grammar(text: &str) -> bool {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = unsigned
        .split_once('.')
        .map_or((unsigned, None), |(w, f)| (w, Some(f)));
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    digits(whole) && (whole == "0" || !whole.starts_with('0')) && fraction.is_none_or(digits)
}

/// One value is one binary64 ("`"0.10"` and `1e-1` are one value"), and the wire carries "the
/// decimal text of the value, not the spelling sent". Each group below is one binary64 in several
/// spellings, each admitted; every spelling of one group must read back one text, in the view row
/// and in the published payload. `"100"` and `100` are held as the integer `100`, `"100.0"` and
/// `1e2` as the binary64 `100.0`, and the wire writes the JSON text of each: `"100"` against
/// `"100.0"` for one value. `"9007199254740993"` is held as that integer, which no binary64 is.
#[test]
fn one_decimal_value_answers_one_text_whatever_its_spelling() {
    let groups: [&[&str]; 3] = [
        &[r#""100""#, "100", r#""100.0""#, "1e2"],
        &["\"0\"", "0", "\"0.0\"", "0.0"],
        &[
            r#""9007199254740993""#,
            "9007199254740993",
            r#""9007199254740992.0""#,
            "9007199254740992.0",
        ],
    ];
    let mut served = Served::start();
    let mut failed = Vec::new();
    let mut n = 0;
    for group in groups {
        let mut texts: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for spelling in group {
            n += 1;
            let id = locker(n);
            let (status, body) = served.rent(&id, spelling);
            assert_eq!(status, 201, "{spelling}: {body}");
            let published = body["published"][0]["payload"]["rent"].clone();
            let row = served.row_rent(&id);
            let event = served.event_rent(&id);
            for (place, text) in [("published", published), ("row", row), ("console", event)] {
                texts
                    .entry(text.to_string())
                    .or_default()
                    .push(format!("{spelling} ({place})"));
            }
        }
        if texts.len() != 1 {
            failed.push(format!("one value, {} texts: {texts:?}", texts.len()));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// A command input's `Decimal` is read from a path segment by ESS's `Number::decimal_literal`
/// (`surface.rs`, `read_scalar`) and from a JSON body string by the kernel's new
/// `typed::decimals`: two grammars for one input. The same text must be admitted by both or by
/// neither, and once admitted read back one text. `100` in the path is held as the binary64
/// `100.0` and answers `"100.0"`; `"100"` in the body is held as the integer and answers `"100"`.
/// `0.30000000000000001` matches ESS's `DECIMAL_PATTERN` and is admitted in the body (held as
/// `0.3`), and is refused in the path.
#[test]
fn a_decimal_in_the_path_and_in_the_body_read_alike() {
    let mut failed = Vec::new();
    for (n, text) in ["100", "12.50", "0.30000000000000001", "-0"]
        .into_iter()
        .enumerate()
    {
        let mut served = Served::start();
        let by_body = locker(2 * n + 1);
        let by_path = locker(2 * n + 2);
        let (body_status, body) = served.rent(&by_body, &format!("\"{text}\""));
        let (status, rented) = served.rent(&by_path, "1");
        assert_eq!(status, 201, "{rented}");
        let (path_status, path_body) = served.touch(&by_path, text);
        let body_admitted = body_status == 201;
        let path_admitted = path_status == 200;
        if body_admitted != path_admitted {
            failed.push(format!(
                "{text}: the body answers {body_status} {body}, the path {path_status} \
                 {path_body}"
            ));
            continue;
        }
        if body_admitted {
            let (from_body, from_path) = (served.row_rent(&by_body), served.row_rent(&by_path));
            if from_body != from_path {
                failed.push(format!(
                    "{text}: sent in the body it reads {from_body}, in the path {from_path}"
                ));
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// The boundary values of the binary64 range, each sent as a JSON number: the row answers a
/// string in ESS's `DECIMAL_PATTERN` that parses to the binary64 sent, and that string, sent back
/// as the rent, is admitted and answered as the same string.
#[test]
fn every_boundary_decimal_answers_a_text_in_the_grammar_that_reads_back() {
    let values = [
        "1e16",
        "9999999999999998",
        "9999999999999998.0",
        "1e-5",
        "9.99e-6",
        "-0.0",
        "5e-324",
        "2.2250738585072014e-308",
        "1.7976931348623157e308",
        "-1.7976931348623157e308",
        "0.30000000000000004",
        "1.2345678901234568e20",
        "2.3333333333333335",
    ];
    let mut served = Served::start();
    let mut failed = Vec::new();
    let mut n = 0;
    for value in values {
        n += 1;
        let id = locker(n);
        let (status, body) = served.rent(&id, value);
        assert_eq!(status, 201, "{value}: {body}");
        let Value::String(text) = served.row_rent(&id) else {
            failed.push(format!("{value}: the row answers no string"));
            continue;
        };
        let sent: f64 = value.parse().expect("a binary64");
        if !in_grammar(&text) || text.parse::<f64>().ok() != Some(sent) {
            failed.push(format!("{value}: answered {text:?}"));
            continue;
        }
        n += 1;
        let again = locker(n);
        let (status, body) = served.rent(&again, &json!(text).to_string());
        if status != 201 {
            failed.push(format!(
                "{value}: {text:?} sent back answers {status} {body}"
            ));
            continue;
        }
        let read = served.row_rent(&again);
        if read != json!(text) {
            failed.push(format!("{value}: {text:?} sent back reads {read}"));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// A header an outcome declares from a `Decimal` input (`{source: input.rent}`) is written from
/// the input as the request sent it (`answer.rs`, `declared_headers`, `given`), not from the value
/// the kernel holds: the spelling sent comes back. The header must carry the text the view row
/// answers for the same rent.
#[test]
fn a_header_read_from_a_decimal_input_carries_the_text_of_its_value() {
    let ir = ir();
    let routes = "  - command: locker.cabinet.RentLocker
    method: post
    path: /lockers
    outcomes:
      rented:
        status: 201
        headers:
          X-Rent: {source: input.rent}
  - view: locker.cabinet.AllLockers
    method: get
    path: /lockers
";
    let bound = binding(&ir, routes);
    let state = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a state directory");
    let mut served = Served {
        surface: surface(&ir, &bound),
        host: host(&ir, state.path()),
        _state: state,
    };
    let mut failed = Vec::new();
    for (n, spelling) in [r#""12.50""#, "12.50", r#""100""#, "1e2"]
        .into_iter()
        .enumerate()
    {
        let id = locker(n + 1);
        let response = send(
            &served.surface,
            &mut served.host,
            "POST",
            "/lockers",
            Some(rented(&id, spelling)),
        );
        assert_eq!(response.status, 201, "{spelling}: {}", response.body);
        let header = response
            .headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("x-rent"))
            .map(|(_, value)| value.clone());
        let row = served.row_rent(&id);
        if header.as_deref() != row.as_str() {
            failed.push(format!(
                "{spelling}: the header carries {header:?}, the row {row}"
            ));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

const SYSTEM: &str = "format: ess/35
system: probe
version: v1
summary: Crates holding a Decimal in every shape a payload carries one.
domains:
  - probe.crate
components:
  - component: crates
    summary: Packs crates.
    owns:
      domains:
        - probe.crate
    accepts:
      commands:
        - probe.crate.Pack
    publishes:
      events:
        - probe.crate.Packed
    reached_by: network
";

const DOMAIN: &str = "domain: probe.crate
summary: Crates holding Decimals nested in every shape.
types:
  - name: probe.crate.Price
    kind: newtype
    of: Decimal
  - name: probe.crate.Dear
    kind: newtype
    of: probe.crate.Price
  - name: probe.crate.Line
    kind: struct
    fields:
      - name: cost
        type: Decimal
      - name: rebate
        type: Optional<Decimal>
      - name: label
        type: String
  - name: probe.crate.Mark
    kind: union
    tag: kind
    variants:
      weight: Decimal
      label: String
  - name: probe.crate.Lid
    kind: union
    tag: value
    variants:
      heavy: Decimal
      none: null
errors: []
entities:
  - name: probe.crate.Crate
    identity:
      name: crate_id
      type: String
    fields:
      - name: tare
        type: Optional<Decimal>
    lifecycle:
      initial: Packed
      states: [Packed]
      terminal: [Packed]
events:
  - name: probe.crate.Packed
    fields:
      - name: crate_id
        type: String
      - name: tare
        type: Optional<Decimal>
      - name: dear
        type: probe.crate.Dear
      - name: maybe
        type: Optional<probe.crate.Price>
      - name: lines
        type: List<probe.crate.Line>
      - name: rates
        type: Map<String, List<Decimal>>
      - name: mark
        type: probe.crate.Mark
      - name: lid
        type: probe.crate.Lid
      - name: note
        type: String
commands:
  - name: probe.crate.Pack
    input:
      - name: crate_id
        type: String
      - name: tare
        type: Optional<Decimal>
      - name: dear
        type: probe.crate.Dear
      - name: maybe
        type: Optional<probe.crate.Price>
      - name: lines
        type: List<probe.crate.Line>
      - name: rates
        type: Map<String, List<Decimal>>
      - name: mark
        type: probe.crate.Mark
      - name: lid
        type: probe.crate.Lid
      - name: note
        type: String
    outcomes:
      - name: packed
        creates: probe.crate.Crate
        instance: crate_id
        sets:
          tare: input.tare
        emits: [probe.crate.Packed]
        payload:
          probe.crate.Packed:
            crate_id: input.crate_id
            tare: input.tare
            dear: input.dear
            maybe: input.maybe
            lines: input.lines
            rates: input.rates
            mark: input.mark
            lid: input.lid
            note: input.note
        summary: The crate is packed.
";

/// `spindle_ingress::decimals`, which the console, the published payloads and the egress webhook
/// write an event's payload through, over an event holding a `Decimal` under an `Optional`, a
/// newtype of a newtype, an `Optional` newtype, struct members in a `List`, `List`s in a `Map`
/// and the payload of a union under either tag: every one is a decimal string, `null` stays
/// `null`, and a `String` that spells a number stays as it is.
#[test]
fn every_nested_decimal_of_a_payload_is_a_decimal_string() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a scratch directory");
    std::fs::create_dir(dir.path().join("domains")).expect("the domains directory");
    std::fs::write(dir.path().join("system.yaml"), SYSTEM).expect("the system writes");
    std::fs::write(dir.path().join("domains/crate.yaml"), DOMAIN).expect("the domain writes");
    let ir = spindle_spec::load(dir.path())
        .unwrap_or_else(|error| panic!("the crate model compiles: {error}"))
        .ir;
    let fields = ir
        .events()
        .iter()
        .find_map(|(name, event)| (name.to_string() == "probe.crate.Packed").then_some(event))
        .expect("the model declares the event")
        .fields
        .clone();
    let held: Map<String, Value> = serde_json::from_str(
        r#"{"crate_id": "c1", "tare": 1.5, "dear": 2.25, "maybe": 3.0,
            "lines": [{"cost": 4.5, "rebate": null, "label": "5"}, {"cost": 6, "rebate": 0.5, "label": "x"}],
            "rates": {"a": [7.5, 8]}, "mark": {"kind": "weight", "value": 9.5},
            "lid": {"value": "heavy", "content": 10.5}, "note": "11.5"}"#,
    )
    .expect("an object");
    let written = Value::Object(spindle_ingress::decimals(&ir, &fields, &held));
    assert_eq!(
        written,
        json!({"crate_id": "c1", "tare": "1.5", "dear": "2.25", "maybe": "3.0",
            "lines": [{"cost": "4.5", "rebate": null, "label": "5"},
                      {"cost": "6.0", "rebate": "0.5", "label": "x"}],
            "rates": {"a": ["7.5", "8.0"]}, "mark": {"kind": "weight", "value": "9.5"},
            "lid": {"value": "heavy", "content": "10.5"}, "note": "11.5"}),
        "{written}"
    );
    let absent: Map<String, Value> =
        serde_json::from_str(r#"{"crate_id": "c2", "tare": null, "maybe": null}"#)
            .expect("an object");
    assert_eq!(
        Value::Object(spindle_ingress::decimals(&ir, &fields, &absent)),
        json!({"crate_id": "c2", "tare": null, "maybe": null})
    );
}
