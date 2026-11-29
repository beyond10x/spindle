//! Adversary cases for `story:command-input-decimal-text` (wave 49, unit U5): a command input
//! admits a `Decimal` as a string in ESS's `DECIMAL_PATTERN` (`^-?(0|[1-9][0-9]*)(\.[0-9]+)?$`)
//! at any depth and holds the number that text parses to, so a string and the number it spells
//! are held, keyed and compared alike; a string the pattern refuses is refused naming the field.
//!
//! The model is written per test into a scratch directory under the cargo target directory.

use serde_json::{Value, json};
use spindle_kernel::{ExecuteError, MemoryStore, Store};

use super::adversary_w27_u5::{parsed, send};

const SYSTEM: &str = "format: ess/35
system: probe
version: v1
summary: Crates holding a Decimal in every shape an input carries one, and scales keyed by one.
domains:
  - probe.crate
components:
  - component: crates
    summary: Packs crates and sets scales.
    owns:
      domains:
        - probe.crate
    accepts:
      commands:
        - probe.crate.Pack
        - probe.crate.Weigh
        - probe.crate.Reweigh
    publishes:
      events:
        - probe.crate.Packed
        - probe.crate.Weighed
        - probe.crate.Reweighed
    reached_by: network
";

const DOMAIN: &str = "domain: probe.crate
summary: Crates holding Decimals nested in every shape, and scales keyed by a Decimal.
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
    lifecycle:
      initial: Packed
      states: [Packed]
      terminal: [Packed]
  - name: probe.crate.Scale
    identity:
      name: grams
      type: Decimal
    fields:
      - name: note
        type: Optional<String>
    lifecycle:
      initial: Set
      states: [Set]
      terminal: [Set]
events:
  - name: probe.crate.Packed
    fields:
      - name: crate_id
        type: String
  - name: probe.crate.Weighed
    fields:
      - name: grams
        type: Decimal
  - name: probe.crate.Reweighed
    fields:
      - name: grams
        type: Decimal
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
    outcomes:
      - name: packed
        creates: probe.crate.Crate
        instance: crate_id
        sets:
          tare: input.tare
          dear: input.dear
          maybe: input.maybe
          lines: input.lines
          rates: input.rates
          mark: input.mark
          lid: input.lid
        emits: [probe.crate.Packed]
        payload:
          probe.crate.Packed:
            crate_id: input.crate_id
        summary: The crate is packed.
  - name: probe.crate.Weigh
    input:
      - name: grams
        type: Decimal
    outcomes:
      - name: weighed
        creates: probe.crate.Scale
        instance: grams
        emits: [probe.crate.Weighed]
        payload:
          probe.crate.Weighed:
            grams: input.grams
        summary: A scale is set at the weight.
  - name: probe.crate.Reweigh
    input:
      - name: grams
        type: Decimal
      - name: note
        type: String
    outcomes:
      - name: reweighed
        updates: probe.crate.Scale
        instance: grams
        sets:
          note: input.note
        emits: [probe.crate.Reweighed]
        payload:
          probe.crate.Reweighed:
            grams: input.grams
        summary: The scale at the weight is noted.
";

const CRATE: &str = "probe.crate.Crate";
const PACK: &str = "probe.crate.Pack";
const WEIGH: &str = "probe.crate.Weigh";
const REWEIGH: &str = "probe.crate.Reweigh";

/// The model, in a directory of its own.
fn ir() -> (tempfile::TempDir, spindle_spec::EssIr) {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a scratch directory");
    std::fs::create_dir(dir.path().join("domains")).expect("the domains directory");
    std::fs::write(dir.path().join("system.yaml"), SYSTEM).expect("the system writes");
    std::fs::write(dir.path().join("domains/crate.yaml"), DOMAIN).expect("the domain writes");
    let ir = spindle_spec::load(dir.path())
        .unwrap_or_else(|error| panic!("the crate model compiles: {error}"))
        .ir;
    (dir, ir)
}

/// A `Pack` input for `id`, every `Decimal` the JSON text `decimal` maps its number to.
fn pack(id: &str, decimal: impl Fn(&str) -> String) -> Value {
    parsed(&format!(
        r#"{{"crate_id": "{id}", "tare": {tare}, "dear": {dear}, "maybe": {maybe},
            "lines": [{{"cost": {cost}, "rebate": null}}, {{"cost": {six}, "rebate": {half}}}],
            "rates": {{"a": [{rate}, {eight}]}},
            "mark": {{"kind": "weight", "value": {mark}}},
            "lid": {{"value": "heavy", "content": {lid}}}}}"#,
        tare = decimal("1.5"),
        dear = decimal("2.25"),
        maybe = decimal("3.0"),
        cost = decimal("4.5"),
        six = decimal("6"),
        half = decimal("0.5"),
        rate = decimal("7.5"),
        eight = decimal("8"),
        mark = decimal("9.5"),
        lid = decimal("10.5"),
    ))
}

fn row(store: &mut MemoryStore, id: &str) -> Value {
    let fields = store
        .load(CRATE, &json!(id))
        .expect("the store reads")
        .unwrap_or_else(|| panic!("the crate {id} is held"))
        .row
        .fields;
    serde_json::to_value(fields).expect("the row is JSON")
}

/// Every `Decimal` sent as its string at every depth (an `Optional`, a newtype of a newtype, an
/// `Optional` newtype, struct members in a `List`, `List`s in a `Map`, a union's payload under
/// the tag `kind` and under the tag `value`) is held as the number sent as a number is.
#[test]
fn every_nested_decimal_string_is_held_as_the_number_it_spells() {
    let (_dir, ir) = ir();
    let mut store = MemoryStore::default();
    let as_text = pack("text", |number| format!("\"{number}\""));
    let as_number = pack("number", str::to_owned);
    for input in [&as_text, &as_number] {
        let executed =
            send(&ir, &mut store, PACK, input).unwrap_or_else(|error| panic!("{input}: {error}"));
        assert_eq!(executed.outcome, "packed", "{input}");
    }
    assert_eq!(row(&mut store, "text"), row(&mut store, "number"));
}

/// A `Decimal` identity sent as a string names the instance its number names: `"1.50"` creates
/// the scale `1.5` reweighs and `"1.5"` reweighs, and `"100"` the one `1e2` reweighs.
#[test]
fn a_decimal_identity_sent_as_a_string_names_the_instance_its_number_names() {
    let (_dir, ir) = ir();
    let mut store = MemoryStore::default();
    for (created, named) in [
        (r#""1.50""#, ["1.5", r#""1.5""#, "1.50"]),
        (r#""100""#, ["1e2", r#""100.0""#, "100"]),
    ] {
        let weigh = parsed(&format!(r#"{{"grams": {created}}}"#));
        let executed =
            send(&ir, &mut store, WEIGH, &weigh).unwrap_or_else(|error| panic!("{weigh}: {error}"));
        assert_eq!(executed.outcome, "weighed", "{weigh}");
        for grams in named {
            let reweigh = parsed(&format!(r#"{{"grams": {grams}, "note": "seen"}}"#));
            let executed = send(&ir, &mut store, REWEIGH, &reweigh)
                .unwrap_or_else(|error| panic!("{reweigh}: {error}"));
            assert_eq!(executed.outcome, "reweighed", "{created} then {reweigh}");
        }
    }
}

/// Strings outside ESS's `DECIMAL_PATTERN` are refused naming the field, and a string inside it
/// whose value no binary64 holds is refused too rather than held as text or as infinity; strings
/// inside it are admitted.
#[test]
fn the_decimal_grammar_refuses_and_admits_as_ess_publishes_it() {
    let (_dir, ir) = ir();
    let mut store = MemoryStore::default();
    let huge = format!("1{}", "0".repeat(400));
    let tiny = format!("0.{}1", "0".repeat(400));
    let refused = [
        "1e",
        "1e2",
        "0x10",
        "NaN",
        "Infinity",
        "-Infinity",
        "-",
        "--1",
        "-.5",
        "1_000",
        "1,5",
        "00",
        "-01",
        "1.5.5",
        "1 ",
        "\t1",
        "\u{663}",
        "\u{ff11}",
        "1\u{0}",
        huge.as_str(),
        &format!("-{huge}"),
    ];
    let mut failed = Vec::new();
    for (n, text) in refused.into_iter().enumerate() {
        let mut input = pack(&format!("r{n}"), str::to_owned);
        input["tare"] = json!(text);
        match send(&ir, &mut store, PACK, &input) {
            Err(ExecuteError::InvalidInput(why)) if why.contains("`tare`") => {}
            other => failed.push(format!("{text:?} is not refused naming tare: {other:?}")),
        }
    }
    for (n, text) in [
        "-0",
        "0",
        "0.0",
        "-0.0",
        "123456789012345678901234567890",
        tiny.as_str(),
    ]
    .into_iter()
    .enumerate()
    {
        let mut input = pack(&format!("a{n}"), str::to_owned);
        input["tare"] = json!(text);
        if let Err(error) = send(&ir, &mut store, PACK, &input) {
            failed.push(format!("{text:?} is refused: {error}"));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
