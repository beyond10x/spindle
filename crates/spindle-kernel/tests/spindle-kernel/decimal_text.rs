//! A command input admits a `Decimal` as the decimal string ESS publishes (`"1.50"`, ESS's
//! `DECIMAL_PATTERN` `^-?(0|[1-9][0-9]*)(\.[0-9]+)?$`) and still as a JSON number
//! (`story:command-input-decimal-text`). The string is held as the number of the same spelling,
//! at every depth: a newtype of `Decimal`, whose invariant reads the number, a `List` element, a
//! struct member and a `Map` value. A string the pattern refuses is refused naming the field.
//!
//! The fixture `tests/fixtures/decimal-text` declares one command, `probe.till.Pay`, which creates
//! a payment holding every value given and publishes its id and amount.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use spindle_kernel::{ExecuteError, Executed, MemoryStore, Store};

use super::adversary_w27_u5::{parsed, send};

const PAY: &str = "probe.till.Pay";
const PAYMENT: &str = "probe.till.Payment";

fn ir() -> spindle_spec::EssIr {
    spindle_spec::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/decimal-text"),
    )
    .expect("the decimal-text fixture compiles")
    .ir
}

/// A `Pay` input for `id`, every value a number, with `changed` written over it (JSON text,
/// parsed so each number keeps its spelling).
fn pay(id: &str, changed: &str) -> Value {
    let mut input = parsed(&format!(
        r#"{{"payment_id": "{id}", "amount": 1, "tip": 0, "parts": [1],
            "split": {{"share": 1}}, "rates": {{"base": 1}}}}"#
    ));
    let Value::Object(changed) = parsed(changed) else {
        panic!("the change is an object");
    };
    input
        .as_object_mut()
        .expect("the input is an object")
        .extend(changed);
    input
}

fn held(store: &mut MemoryStore, id: &str) -> BTreeMap<String, Value> {
    store
        .load(PAYMENT, &json!(id))
        .expect("the store reads")
        .unwrap_or_else(|| panic!("the payment {id} is held"))
        .row
        .fields
}

fn paid(ir: &spindle_spec::EssIr, store: &mut MemoryStore, input: &Value) -> Executed {
    let executed = send(ir, store, PAY, input).unwrap_or_else(|error| panic!("{input}: {error}"));
    assert_eq!(executed.outcome, "paid", "{input}");
    executed
}

#[test]
fn a_decimal_input_in_its_published_spelling_is_admitted() {
    let ir = ir();
    let mut store = MemoryStore::default();

    let executed = paid(&ir, &mut store, &pay("p1", r#"{"amount": "1.50"}"#));
    assert_eq!(
        held(&mut store, "p1").get("amount"),
        Some(&parsed("1.50")),
        "the row holds the number 1.50"
    );
    assert_eq!(
        executed.events[0].payload.get("amount"),
        Some(&parsed("1.50")),
        "the event holds the number 1.50"
    );

    let executed = paid(&ir, &mut store, &pay("p2", r#"{"amount": 1.5}"#));
    assert_eq!(
        held(&mut store, "p2").get("amount"),
        Some(&parsed("1.5")),
        "a JSON number is held as written"
    );
    assert_eq!(
        executed.events[0].payload.get("amount"),
        Some(&parsed("1.5"))
    );
}

#[test]
fn a_decimal_string_at_any_depth_is_admitted() {
    let ir = ir();
    let mut store = MemoryStore::default();

    paid(
        &ir,
        &mut store,
        &pay(
            "p1",
            r#"{"tip": "2.50", "parts": ["1.5", 2], "split": {"share": "0.25"},
                "rates": {"base": "-0.75"}}"#,
        ),
    );
    let row = held(&mut store, "p1");
    assert_eq!(
        row.get("tip"),
        Some(&parsed("2.50")),
        "a newtype of Decimal"
    );
    assert_eq!(
        row.get("parts"),
        Some(&parsed("[1.5, 2]")),
        "List<Decimal> elements"
    );
    assert_eq!(
        row.get("split"),
        Some(&parsed(r#"{"share": 0.25}"#)),
        "a struct member"
    );
    assert_eq!(
        row.get("rates"),
        Some(&parsed(r#"{"base": -0.75}"#)),
        "a Map value"
    );

    let refused = send(&ir, &mut store, PAY, &pay("p2", r#"{"tip": "-1"}"#));
    match refused {
        Err(ExecuteError::InvalidInput(why)) => {
            assert!(
                why.contains("`tip`") && why.contains("value >= 0"),
                "the invariant refuses -1, naming the field: {why}"
            );
        }
        other => panic!("a tip of \"-1\" is refused by the invariant: {other:?}"),
    }
}

#[test]
fn a_decimal_input_that_is_not_a_decimal_is_refused_400() {
    let ir = ir();
    let mut store = MemoryStore::default();
    for text in ["1.5x", "1e2", "01.5", ".5", "", "1.", "+1", " 1"] {
        let input = pay("p1", &json!({"amount": text}).to_string());
        match send(&ir, &mut store, PAY, &input) {
            Err(ExecuteError::InvalidInput(why)) => assert!(
                why.contains("`amount`"),
                "{text:?} is refused naming the field: {why}"
            ),
            other => panic!("{text:?} is refused as no Decimal: {other:?}"),
        }
    }
    assert!(
        store
            .scan(PAYMENT)
            .expect("the store scans")
            .rows
            .is_empty(),
        "nothing was created"
    );
}
