//! Values the kernel holds, written as ESS publishes them on the wire: each declared field under
//! its wire name ([`ess_gen::schema::wire_field_name`]), each enum variant in its wire spelling
//! ([`ess_domain::types::EnumVariant::wire`]) and each `Decimal` as a decimal string
//! ([`decimal`]), at every depth. The kernel keys and spells values by their declared names and
//! holds a `Decimal` as a JSON number; only what this ingress writes is mapped.

use ess_compiler::EssIr;
use ess_compiler::ir::{ResolvedBody, ResolvedField, ResolvedTypeRef};
use serde_json::{Map, Value};

/// Whether a message is written with ESS's wire names, or under its declared names with only its
/// `Decimal`s written as decimal strings.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Names {
    Wire,
    Declared,
}

/// `values`, members of a message whose fields are `fields`, keyed by each field's wire name and
/// each value written by its type ([`value`]). A member no field declares is kept as it is.
pub(crate) fn fields(
    ir: &EssIr,
    fields: &[ResolvedField],
    values: &Map<String, Value>,
) -> Map<String, Value> {
    members(ir, fields, values, Names::Wire)
}

/// `values`, members of a message whose fields are `fields` (an event's payload), under the names
/// they are held by, with every `Decimal` at any depth written as the decimal string ESS publishes
/// (as a view row or a response writes one) and nothing renamed: what the console's event list and history, a command's
/// published payloads and the egress webhook's `fields` carry. A member no field declares is kept
/// as it is.
#[must_use]
pub fn decimals(
    ir: &EssIr,
    fields: &[ResolvedField],
    values: &Map<String, Value>,
) -> Map<String, Value> {
    members(ir, fields, values, Names::Declared)
}

/// `payload`, the payload of the event named `event`, by [`decimals`] over the fields the model
/// declares for it; kept as it is for an event the model does not declare.
pub(crate) fn payload(ir: &EssIr, event: &str, payload: &Map<String, Value>) -> Map<String, Value> {
    let declared = ir
        .events()
        .iter()
        .find_map(|(name, declared)| (name.to_string() == event).then_some(declared));
    match declared {
        Some(declared) => decimals(ir, &declared.fields, payload),
        None => payload.clone(),
    }
}

fn members(
    ir: &EssIr,
    fields: &[ResolvedField],
    values: &Map<String, Value>,
    names: Names,
) -> Map<String, Value> {
    values
        .iter()
        .map(
            |(name, held)| match fields.iter().find(|field| field.name == *name) {
                Some(field) => (
                    match names {
                        Names::Wire => ess_gen::schema::wire_field_name(field).to_owned(),
                        Names::Declared => name.clone(),
                    },
                    written(ir, &field.type_ref, held, names),
                ),
                None => (name.clone(), held.clone()),
            },
        )
        .collect()
}

/// `held`, a value of `type_ref`, as written on the wire: a struct's members by wire name, an enum
/// variant in its wire spelling, a `Decimal` as a decimal string ([`decimal`]), through
/// `Optional`, `List`, `Map` values, newtypes and a union's payload. A value not of the shape its
/// type has is kept as it is.
pub(crate) fn value(ir: &EssIr, type_ref: &ResolvedTypeRef, held: &Value) -> Value {
    written(ir, type_ref, held, Names::Wire)
}

fn written(ir: &EssIr, type_ref: &ResolvedTypeRef, held: &Value, names: Names) -> Value {
    match (type_ref, held) {
        // `Primitive::Decimal`, by the name a specification writes it: this crate does not depend
        // on `ess-domain`, which declares the type.
        (ResolvedTypeRef::Primitive { name }, Value::Number(number))
            if name.as_str() == "Decimal" =>
        {
            Value::String(decimal(number))
        }
        (ResolvedTypeRef::Primitive { .. }, _)
        | (ResolvedTypeRef::Optional { .. }, Value::Null) => held.clone(),
        (ResolvedTypeRef::Optional { of }, _) => written(ir, of, held, names),
        (ResolvedTypeRef::List { of }, Value::Array(items)) => Value::Array(
            items
                .iter()
                .map(|item| written(ir, of, item, names))
                .collect(),
        ),
        (ResolvedTypeRef::Map { value: of, .. }, Value::Object(entries)) => Value::Object(
            entries
                .iter()
                .map(|(key, entry)| (key.clone(), written(ir, of, entry, names)))
                .collect(),
        ),
        (ResolvedTypeRef::Declared { name }, _) => body(ir, &ir.named_type(name).body, held, names),
        (ResolvedTypeRef::List { .. } | ResolvedTypeRef::Map { .. }, _) => held.clone(),
    }
}

/// `number`, a `Decimal` the kernel holds, as the decimal text of its value, not the spelling a
/// caller sent: the text serde_json writes for it as a JSON number, the text ESS's interpreter
/// answers it as a number, so `"12.50"` sent is `"12.5"` and `1e2` sent is `"100.0"` (both are
/// held as one binary64). Where that text is outside the grammar ESS publishes for a `Decimal`
/// (`ess-gen`'s `DECIMAL_PATTERN`, `^-?(0|[1-9][0-9]*)(\.[0-9]+)?$`), an exponent such as `1e20`,
/// it is ESS's exact text of the value instead
/// ([`ess_primitives::facts::Number::exact_text`], never an exponent).
fn decimal(number: &serde_json::Number) -> String {
    let spelled = number.to_string();
    if decimal_text(&spelled) {
        return spelled;
    }
    serde_json::from_value::<ess_primitives::facts::Number>(Value::Number(number.clone()))
        .map_or(spelled, ess_primitives::facts::Number::exact_text)
}

/// Whether `text` matches ESS's `DECIMAL_PATTERN`, `^-?(0|[1-9][0-9]*)(\.[0-9]+)?$`.
fn decimal_text(text: &str) -> bool {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = match unsigned.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (unsigned, None),
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    digits(whole) && (whole == "0" || !whole.starts_with('0')) && fraction.is_none_or(digits)
}

fn body(ir: &EssIr, declared: &ResolvedBody, held: &Value, names: Names) -> Value {
    match (declared, held) {
        (ResolvedBody::Newtype { of, .. }, _) => written(ir, of, held, names),
        (
            ResolvedBody::Struct {
                fields: declared, ..
            },
            Value::Object(members),
        ) => Value::Object(self::members(ir, declared, members, names)),
        (ResolvedBody::Enum { variants }, Value::String(text)) if names == Names::Wire => variants
            .iter()
            .find(|variant| variant.name() == text)
            .map_or_else(
                || held.clone(),
                |variant| Value::String(variant.wire().to_owned()),
            ),
        (ResolvedBody::Union { tag, variants }, Value::Object(members)) => {
            let content = if tag == "value" { "content" } else { "value" };
            let payload = members
                .get(tag)
                .and_then(Value::as_str)
                .and_then(|label| variants.get(label))
                .and_then(Option::as_ref);
            Value::Object(
                members
                    .iter()
                    .map(|(key, member)| match payload {
                        Some(payload) if key == content => {
                            (key.clone(), written(ir, payload, member, names))
                        }
                        _ => (key.clone(), member.clone()),
                    })
                    .collect(),
            )
        }
        (
            ResolvedBody::Struct { .. } | ResolvedBody::Enum { .. } | ResolvedBody::Union { .. },
            _,
        ) => held.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::fields;
    use ess_compiler::ir::ResolvedBody;
    use serde_json::json;

    const SYSTEM: &str = "format: ess/34
system: shelf
version: v1
summary: A crate holding a tag and labels.
domains: [shelf.crate]
";

    const DOMAIN: &str = "domain: shelf.crate
summary: Crates.
types:
  - name: shelf.crate.Kind
    kind: enum
    variants:
      - name: big
        wire: BIG
      - name: small
  - name: shelf.crate.Tag
    kind: struct
    fields:
      - name: tag_code
        type: String
        naming: {wire: tagCode}
      - name: kind
        type: shelf.crate.Kind
  - name: shelf.crate.Label
    kind: union
    tag: kind
    variants:
      tagged: shelf.crate.Tag
      blank: null
  - name: shelf.crate.Holder
    kind: struct
    fields:
      - name: held_tag
        type: shelf.crate.Tag
        naming: {wire: heldTag}
      - name: labels
        type: List<shelf.crate.Label>
      - name: spare
        type: Optional<shelf.crate.Kind>
";

    #[test]
    fn every_declared_name_is_written_in_its_wire_form_at_every_depth() {
        let ir = spindle_spec::compile(
            &["system.yaml".to_owned(), "domains/crate.yaml".to_owned()],
            &[SYSTEM.to_owned(), DOMAIN.to_owned()],
        )
        .expect("the model compiles");
        let holder = ir
            .types()
            .iter()
            .find(|(name, _)| name.to_string() == "shelf.crate.Holder")
            .map(|(_, declared)| &declared.body);
        let Some(ResolvedBody::Struct {
            fields: declared, ..
        }) = holder
        else {
            panic!("the model declares the struct Holder");
        };
        let held = json!({
            "held_tag": {"tag_code": "t", "kind": "big"},
            "labels": [
                {"kind": "tagged", "value": {"tag_code": "u", "kind": "small"}},
                {"kind": "blank"}
            ],
            "spare": "big"
        });
        let held = held.as_object().expect("an object");
        assert_eq!(
            serde_json::Value::Object(fields(&ir, declared, held)),
            json!({
                "heldTag": {"tagCode": "t", "kind": "BIG"},
                "labels": [
                    {"kind": "tagged", "value": {"tagCode": "u", "kind": "small"}},
                    {"kind": "blank"}
                ],
                "spare": "BIG"
            })
        );
        let spare = json!({"spare": null});
        assert_eq!(
            serde_json::Value::Object(fields(&ir, declared, spare.as_object().expect("an object"))),
            json!({"spare": null}),
            "an absent optional stays null"
        );
    }

    /// A response's `Decimal` field, written by [`fields`] as `Written::response` writes it: its
    /// value's decimal text, not its spelling, and an exponent in ESS's exact text. The values
    /// are parsed from text, as a request's body is.
    #[test]
    fn a_decimal_response_field_is_a_decimal_string() {
        let ir = spindle_spec::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/locker"),
        )
        .expect("the locker fixture compiles")
        .ir;
        let locker = ir
            .entities()
            .values()
            .find(|entity| entity.name.to_string() == "locker.cabinet.Locker")
            .expect("the fixture declares the locker");
        for (held, answered) in [
            (r#"{"rent": 12.50}"#, json!({"rent": "12.5"})),
            (r#"{"rent": 1e2}"#, json!({"rent": "100.0"})),
            (
                r#"{"rent": 1e20}"#,
                json!({"rent": "100000000000000000000"}),
            ),
            (r#"{"rent": -0.5}"#, json!({"rent": "-0.5"})),
        ] {
            let held: serde_json::Map<String, serde_json::Value> =
                serde_json::from_str(held).expect("an object");
            assert_eq!(
                serde_json::Value::Object(fields(&ir, &locker.fields, &held)),
                answered,
                "{held:?}"
            );
        }
    }
}
