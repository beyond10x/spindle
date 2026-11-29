//! Every `Decimal` the ingress writes is the decimal string ESS publishes (`"12.50"`), and a
//! command input reads one so (`story:command-input-decimal-text`): view rows, plain and
//! aggregate, a command's published payloads and error fields, and the console's event list and
//! instance history. The string is the decimal text of the value, not the spelling sent: one
//! text per binary64, the text serde_json writes for it as a JSON number, as ESS's interpreter
//! answers it (`"12.50"` and `12.5` both answer `"12.5"`, `1e2` answers `"100.0"`, an integral
//! sum `"13.0"`).
//!
//! The fixture `tests/fixtures/locker` (see [`super::binding_shapes`]): `RentLocker` publishes
//! `LockerRented` with the locker's `rent`, `TouchLocker` refuses a negative rent with
//! `RentNegative` naming it, every view lists `rent`, and `TotalRent` sums it.

use std::path::Path;

use serde_json::{Value, json};
use spindle_host::Host;
use spindle_ingress::{HTTP_LOOPBACK, Response, Surface};

use super::binding_shapes::{Contract, binding, host, ir, parsed, send, surface};

const FIRST: &str = "6f9619ff-8b86-4d01-b42d-00c04fc964ff";
const SECOND: &str = "0e2a7d4e-3c1b-4f5a-9d8e-7a6b5c4d3e2f";
const SERIAL: &str = "1b4e28ba-2fa1-41d2-883f-0016d3cca427";

/// `RentLocker` at `POST /lockers`, `TouchLocker` at `PUT /lockers/{id}/touch`, refusing a
/// negative rent `422`, `AllLockers` at `GET /lockers` and `TotalRent` at `GET /rent`.
const ROUTES: &str = "  - command: locker.cabinet.RentLocker
    method: post
    path: /lockers
    outcomes:
      rented: {status: 201}
  - command: locker.cabinet.TouchLocker
    method: put
    path: /lockers/{id}/touch
    parameters: {id: input.locker_id}
    outcomes:
      rent-negative: {status: 422}
      touched: {status: 200}
  - view: locker.cabinet.AllLockers
    method: get
    path: /lockers
  - view: locker.cabinet.TotalRent
    method: get
    path: /rent
";

/// The input `RentLocker` creates the locker `id` with, its rent the JSON text `rent`.
fn rented(id: &str, rent: &str) -> Value {
    let text = format!(
        r#"{{"locker_id": "{id}", "code": "front door", "open": true, "rent": {rent},
            "since": "2026-11-25T10:00:00Z", "term": "PT30M", "serial": "{SERIAL}",
            "badge": "b-cd"}}"#
    );
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("JSON {text}: {error}"))
}

/// The served locker: its contract, its surface (the console routes beside it) and a host in a
/// state directory of its own.
struct Served {
    contract: Contract,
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
            contract: Contract::of(&ir, &bound),
            surface: surface(&ir, &bound)
                .with_console(HTTP_LOOPBACK)
                .expect("the console routes"),
            host: host(&ir, state.path()),
            _state: state,
        }
    }

    /// Sends `body` (JSON text, so a number keeps its spelling) to `target`.
    fn send_body(&mut self, method: &str, target: &str, body: &Value) -> Response {
        send(
            &self.surface,
            &mut self.host,
            method,
            target,
            Some(body.clone()),
        )
    }

    /// Rents the locker `id` at `rent` (JSON text), answering the body, checked against the
    /// contract.
    fn rent(&mut self, id: &str, rent: &str) -> Value {
        let response = self.send_body("POST", "/lockers", &rented(id, rent));
        assert_eq!(response.status, 201, "{}", response.body);
        let body = parsed(&response);
        self.contract
            .validate("locker.cabinet.RentLocker", 201, &body);
        body
    }

    fn get(&mut self, target: &str) -> Value {
        let response = send(&self.surface, &mut self.host, "GET", target, None);
        assert_eq!(response.status, 200, "{target}: {}", response.body);
        parsed(&response)
    }
}

/// The value of `field` in the row of `rows` whose `locker_id` is `id`.
fn row_field<'a>(rows: &'a Value, id: &str, field: &str) -> &'a Value {
    rows.as_array()
        .and_then(|rows| rows.iter().find(|row| row["locker_id"] == id))
        .map_or(&Value::Null, |row| &row[field])
}

#[test]
fn a_view_row_answers_a_decimal_as_a_decimal_string() {
    let mut served = Served::start();
    served.rent(FIRST, r#""12.50""#);
    served.rent(SECOND, "12.5");
    let body = served.get("/lockers");
    served
        .contract
        .validate("locker.cabinet.AllLockers", 200, &body);
    assert_eq!(
        row_field(&body["rows"], FIRST, "rent"),
        &json!("12.5"),
        "{body}"
    );
    assert_eq!(
        row_field(&body["rows"], SECOND, "rent"),
        &json!("12.5"),
        "{body}"
    );
}

#[test]
fn a_command_answer_publishes_a_decimal_as_a_decimal_string() {
    let mut served = Served::start();
    let body = served.rent(FIRST, r#""12.50""#);
    assert_eq!(
        body["published"][0]["event"], "locker.cabinet.LockerRented",
        "{body}"
    );
    assert_eq!(
        body["published"][0]["payload"]["rent"],
        json!("12.5"),
        "{body}"
    );
}

#[test]
fn an_error_field_answers_a_decimal_as_a_decimal_string() {
    let mut served = Served::start();
    served.rent(FIRST, "12.5");
    let mut touch = rented(FIRST, r#""-12.50""#);
    touch
        .as_object_mut()
        .expect("an object")
        .remove("locker_id");
    let refused = served.send_body("PUT", &format!("/lockers/{FIRST}/touch"), &touch);
    assert_eq!(refused.status, 422, "{}", refused.body);
    let body = parsed(&refused);
    served
        .contract
        .validate("locker.cabinet.TouchLocker", 422, &body);
    assert_eq!(body["error"], "locker.cabinet.RentNegative", "{body}");
    assert_eq!(body["payload"]["rent"], json!("-12.5"), "{body}");
}

#[test]
fn an_aggregate_decimal_is_a_decimal_string() {
    for (rents, total) in [
        (["\"12.50\"", "0.25"], "12.75"),
        (["12.5", "\"0.5\""], "13.0"),
    ] {
        let mut served = Served::start();
        served.rent(FIRST, rents[0]);
        served.rent(SECOND, rents[1]);
        let body = served.get("/rent");
        served
            .contract
            .validate("locker.cabinet.TotalRent", 200, &body);
        assert_eq!(body["rows"], json!([{"total": total}]), "{rents:?}: {body}");
    }
}

#[test]
fn console_events_carry_a_decimal_string() {
    let mut served = Served::start();
    served.rent(FIRST, r#""12.50""#);
    let events = served.get("/api/events");
    assert_eq!(
        events["events"][0]["payload"],
        json!({"locker_id": FIRST, "rent": "12.5"}),
        "{events}"
    );
    let history = served.get(&format!(
        "/api/history?entity=locker.cabinet.Locker&identity={FIRST}"
    ));
    assert_eq!(
        history["events"][0]["payload"],
        json!({"locker_id": FIRST, "rent": "12.5"}),
        "{history}"
    );
}

/// The decimal string `"12.50"` sent is answered `"12.5"`, the text of its value, in the command's
/// answer and in its view row.
#[test]
fn a_decimal_string_sent_as_12_50_is_answered_12_5() {
    let mut served = Served::start();
    let body = served.rent(FIRST, r#""12.50""#);
    assert_eq!(
        body["published"][0]["payload"]["rent"],
        json!("12.5"),
        "{body}"
    );
    let rows = served.get("/lockers");
    assert_eq!(
        row_field(&rows["rows"], FIRST, "rent"),
        &json!("12.5"),
        "{rows}"
    );
}

/// The JSON number `1e2` sent is answered `"100.0"`, the text serde_json writes for the binary64
/// `100`, in the command's answer and in its view row.
#[test]
fn a_decimal_number_sent_as_1e2_is_answered_100_0() {
    let mut served = Served::start();
    let body = served.rent(FIRST, "1e2");
    assert_eq!(
        body["published"][0]["payload"]["rent"],
        json!("100.0"),
        "{body}"
    );
    let rows = served.get("/lockers");
    assert_eq!(
        row_field(&rows["rows"], FIRST, "rent"),
        &json!("100.0"),
        "{rows}"
    );
}

#[test]
fn a_malformed_decimal_string_is_answered_400() {
    let mut served = Served::start();
    let response = served.send_body("POST", "/lockers", &rented(FIRST, r#""1.5x""#));
    assert_eq!(response.status, 400, "{}", response.body);
    let refused = parsed(&response)["refused"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        refused.contains("rent"),
        "the refusal names rent: {refused}"
    );
}

/// The repository's root, from this crate's manifest directory.
fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

#[test]
fn the_specification_page_names_the_decimal_string() {
    let page = read("website/docs/concepts/specification.md");
    assert!(
        page.contains("a `Decimal` as a decimal string"),
        "the page says how a Decimal is answered"
    );
    assert!(
        !page.contains("a `Decimal` as ESS writes it"),
        "the page no longer says a Decimal is answered as ESS writes it"
    );
}

#[test]
fn the_status_row_names_the_decimal_string() {
    let status = read("crates/spindle-docs/src/status.rs");
    let label = "\"Decimals on the wire\",";
    let at = status
        .find(label)
        .unwrap_or_else(|| panic!("status.rs holds a row labelled {label}"));
    let detail = status[at + label.len()..]
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    assert!(
        detail.contains("as a decimal string"),
        "the row's text says so: {detail}"
    );
    let shapes = read("crates/spindle-ingress/tests/spindle-ingress/binding_shapes.rs");
    let doc: String = shapes
        .lines()
        .take_while(|line| line.starts_with("//!"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !doc.contains("leave out `rent`"),
        "binding_shapes.rs's module doc no longer says the views leave out rent"
    );
}
