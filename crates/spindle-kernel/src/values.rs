//! The value one determined field takes: an event's payload field, an error's field, or a field
//! `sets:` writes.
//!
//! Only the sources Spindle's own specification and the `rally` example use,
//! `{append: input.<path>}`, and a field or the state of the row an input field names
//! (`{related: {via: input.<field>, field: …}}`), or of the row a reference of that row names
//! (`{related: {via: [input.<field>, <field>], field: …}}`), or of the row a reference stored on
//! the subject names, one hop (`{related: {via: <field>, field: …}}`, outside an error's fields),
//! and what a set outcome changed
//! (`{count: changed}`, `{changed: …}`), a value an expression computes (`{expr: …}`, outside
//! an error), a field of the response the run answers (`{response: …}`, in an event payload),
//! the first element of a list of references that names no row (`{missing: input.<list>}`),
//! an input with a fallback (`{input: f, else: …}`: a literal, another input or a minted value),
//! and a field of the one row a selector selects (`{related: {entity, where, field}}`),
//! are read here; the rest are refused by [`crate::supported`] before a command runs.
//! Numbers are ESS's own [`Number`], so `{increment: N}` adds exactly as ESS adds, an expression
//! is computed by ESS's own evaluator ([`Expr::evaluate`]), and a literal is typed by
//! [`EssIr::literal_primitive`], the one question every ESS consumer asks of a literal.

use std::collections::BTreeMap;

use ess_compiler::EssIr;
use ess_compiler::ir::{
    EntityHandle, EventHandle, ResolvedCommand, ResolvedCondition, ResolvedEffect, ResolvedEntity,
    ResolvedFallback, ResolvedInstance, ResolvedOutcome, ResolvedPayloadField,
    ResolvedPayloadValue, ResolvedRelatedHop, ResolvedRelatedVia, ResolvedRowSelection,
    ResolvedTypeRef,
};
use ess_domain::QualifiedName;
use ess_domain::entity::{Cardinality, RelationKind};
use ess_domain::types::Primitive;
use ess_primitives::expr::{Evaluated, Expr, Reading};
use ess_primitives::facts::{FactPath, Number};
use ess_primitives::node::Node;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::ExecuteError;
use crate::mint::Generator;
use crate::store::{Row, Store};

/// The rows the command's related values read, as the store held them before the command ran:
/// by the entity's name and the identity's JSON text, `None` where no row carries the identity.
pub(crate) type Related = BTreeMap<(String, String), Option<Row>>;

/// The instance a command addresses, as the store held it before the outcome: its identity, as
/// the store keys it, and its row.
#[derive(Clone, Copy)]
pub(crate) struct Held<'a> {
    pub(crate) identity: &'a Value,
    pub(crate) row: &'a Row,
}

/// Reads, before anything is selected or written, every row a `{related: {via: input.<field>,
/// …}}` value of `command` names, in any outcome, struct members included, and through a chain
/// (`via: [input.<field>, <field>]`, ess/22) every row the reference a row read holds names in
/// turn: what those values read is the store as it was before the outcome (ESS
/// `interpret::execute::determined::Reads`, whose read authority is the original store). An input
/// that names no row, being absent or `null`, reads nothing, and so does a row that is not held or
/// a reference a row holds none in.
///
/// A `{related: {via: <field>, …}}` value reads through a reference stored on the subject: the
/// row the `held` subject's field names, and on a creating branch the row the input the branch
/// fills that field from names ([`creation_input`]).
///
/// # Errors
/// [`ExecuteError::Store`] where the store does not read.
pub(crate) fn related(
    ir: &EssIr,
    command: &ResolvedCommand,
    input: &Map<String, Value>,
    held: Option<Held<'_>>,
    store: &mut dyn Store,
) -> Result<Related, ExecuteError> {
    type Read<'f> = (
        &'f ResolvedRelatedVia,
        &'f [ResolvedRelatedHop],
        &'f EntityHandle,
    );
    fn reads<'f>(
        fields: impl IntoIterator<Item = &'f ResolvedPayloadField>,
        found: &mut Vec<Read<'f>>,
    ) {
        for field in fields {
            match &field.value {
                ResolvedPayloadValue::RelatedField {
                    via,
                    through,
                    entity,
                    ..
                }
                | ResolvedPayloadValue::RelatedState {
                    via,
                    through,
                    entity,
                    ..
                } => found.push((via, through, entity)),
                ResolvedPayloadValue::Struct { fields } => reads(fields, found),
                _ => {}
            }
        }
    }
    /// The row of `entity` `identity` names, from `related` where it is read already, else from
    /// the store, kept in `related`.
    fn load(
        related: &mut Related,
        store: &mut dyn Store,
        entity: &str,
        identity: &Value,
    ) -> Result<Option<Row>, ExecuteError> {
        let key = (entity.to_owned(), identity.to_string());
        if let Some(row) = related.get(&key) {
            return Ok(row.clone());
        }
        let row = store.load(entity, identity)?.map(|stored| stored.row);
        related.insert(key, row.clone());
        Ok(row)
    }
    let mut found = Vec::new();
    for outcome in &command.outcomes {
        let mut read = Vec::new();
        reads(
            outcome
                .sets
                .iter()
                .chain(outcome.payload.iter().flat_map(|payload| &payload.fields))
                .chain(&outcome.error_payload),
            &mut read,
        );
        found.extend(read.into_iter().map(|read| (outcome, read)));
    }
    let mut related = Related::new();
    for (outcome, (via, through, last)) in found {
        let addresses = match via {
            ResolvedRelatedVia::Input { field, .. } => Vec::from_iter(read_input(input, field)),
            ResolvedRelatedVia::Subject { field, .. } => held
                .and_then(|held| stored(ir, outcome, field, held))
                .into_iter()
                .chain(creation_input(ir, outcome, field).and_then(|read| read_input(input, read)))
                .collect(),
        };
        for mut address in addresses.into_iter().filter(|address| !address.is_null()) {
            let (first, named) = chain(through, last);
            let mut entity = ir.entity(first);
            let mut row = load(&mut related, store, &entity.name.to_string(), &address)?;
            for (hop, next) in through.iter().zip(named) {
                let Some(held) = row
                    .as_ref()
                    .and_then(|row| reference(entity, hop, &address, row))
                else {
                    break;
                };
                entity = ir.entity(next);
                address = held;
                row = load(&mut related, store, &entity.name.to_string(), &address)?;
            }
        }
    }
    for (field, entity) in missing_reads(command) {
        let Some(Value::Array(elements)) = read_input(input, field) else {
            continue;
        };
        let entity = ir.entity(entity).name.to_string();
        for element in elements {
            let key = (entity.clone(), element.to_string());
            if related.contains_key(&key) {
                continue;
            }
            let row = store.load(&entity, &element)?.map(|stored| stored.row);
            related.insert(key, row);
        }
    }
    Ok(related)
}

/// The entities a related read through `through` names, ending at `last`: the one the first
/// reference names, and the ones the references that follow name in turn. Each hop's entity is the
/// one whose row holds its field (ESS `ResolvedRelatedHop::entity`), the one the reference before
/// it names.
fn chain<'f>(
    through: &'f [ResolvedRelatedHop],
    last: &'f EntityHandle,
) -> (&'f EntityHandle, impl Iterator<Item = &'f EntityHandle>) {
    let first = through.first().map_or(last, |hop| &hop.entity);
    let named = through
        .iter()
        .skip(1)
        .map(|hop| &hop.entity)
        .chain(std::iter::once(last));
    (first, named)
}

/// The identity the reference `hop` holds in `row`, the row of `entity` at `address`: the address
/// itself where `hop` is the identity field, as ESS reads it (`determined::Reads::related`), else
/// the field's value; `None` where the row holds none, or `null`.
fn reference(
    entity: &ResolvedEntity,
    hop: &ResolvedRelatedHop,
    address: &Value,
    row: &Row,
) -> Option<Value> {
    if hop.field == entity.identity.name {
        return Some(address.clone());
    }
    row.fields
        .get(&hop.field)
        .filter(|value| !value.is_null())
        .cloned()
}

/// What the reference `field` stored on `outcome`'s subject holds in the `held` row, as the store
/// held it before the outcome: the identity itself where `field` is the identity field, as ESS's
/// interpreter holds it among the row's fields (`determined::selected_subject`), else the field's
/// value, `null` included; `None` where the row holds none.
fn stored(ir: &EssIr, outcome: &ResolvedOutcome, field: &str, held: Held<'_>) -> Option<Value> {
    let identity = outcome
        .subject
        .as_ref()
        .is_some_and(|subject| ir.entity(&subject.entity).identity.name == field);
    if identity {
        return Some(held.identity.clone());
    }
    held.row.fields.get(field).cloned()
}

/// The input field a creating branch fills its subject's field `field` from, as ESS's interpreter
/// reads a stored reference on a branch that holds no row before it
/// (`determined::Reads::creation_input`): the branch's `sets:` entry for the field, or, where
/// `field` is the identity and references another entity, the creating event's field that
/// publishes it. `None` where `outcome` creates nothing, or fills the field from anything but an
/// input field.
fn creation_input<'o>(ir: &EssIr, outcome: &'o ResolvedOutcome, field: &str) -> Option<&'o str> {
    let subject = outcome
        .subject
        .as_ref()
        .filter(|subject| subject.effect == ResolvedEffect::Creates)?;
    let entity = ir.entity(&subject.entity);
    let source = if entity.identity.name == field {
        entity.relations.iter().find(|relation| {
            relation.kind == RelationKind::References
                && relation.cardinality == Cardinality::One
                && relation.via == field
                && *relation.target.name() != entity.name
        })?;
        let ResolvedInstance::Observed { event, field } = &subject.instance else {
            return None;
        };
        outcome
            .payload
            .iter()
            .filter(|payload| payload.event == *event)
            .flat_map(|payload| &payload.fields)
            .find(|source| source.target == field.name)?
    } else {
        outcome.sets.iter().find(|set| set.target == field)?
    };
    match &source.value {
        ResolvedPayloadValue::InputField { field, .. } => Some(field),
        _ => None,
    }
}

/// What one `{related: {entity, where, field}}` selector (ess/22) selects among the rows the store
/// held before the command ran, as ESS's interpreter reads it
/// (`interpret::execute::row_set::Reader::one`, `ess_compiler::ir::Selected`).
#[derive(Debug, Clone)]
pub(crate) enum Selection {
    /// Exactly one row: its identity and the row.
    One(Value, Row),
    /// No row: the read supplies no value.
    None,
    /// Several rows: the read supplies no value, and no first or latest is chosen.
    Several,
    /// Which row, or how many, the selector leaves open; or it reads `subject.` where no
    /// addressed row is held.
    Unknown,
}

/// What every selector of a command selects, by its entity's name and its predicate's text: the
/// input, the addressed subject and the decision's instant are one per run, so one selector
/// selects one row set however many values read it.
pub(crate) type Selections = BTreeMap<(String, String), Selection>;

/// The key [`Selections`] holds `selection` under.
pub(crate) fn selection_key(ir: &EssIr, selection: &ResolvedRowSelection) -> (String, String) {
    (
        ir.entity(&selection.entity).name.to_string(),
        selection.filter.to_string(),
    )
}

/// Every `{related: {entity, where, field}}` selector of `outcome` (ess/22), in its `sets:`,
/// `affects:` or payload, struct members included.
pub(crate) fn selections(outcome: &ResolvedOutcome) -> Vec<&ResolvedRowSelection> {
    fn reads<'f>(
        fields: impl IntoIterator<Item = &'f ResolvedPayloadField>,
        found: &mut Vec<&'f ResolvedRowSelection>,
    ) {
        for field in fields {
            match &field.value {
                ResolvedPayloadValue::RelatedSelection { selection, .. } => found.push(selection),
                ResolvedPayloadValue::Struct { fields } => reads(fields, found),
                _ => {}
            }
        }
    }
    let mut found = Vec::new();
    reads(
        outcome
            .sets
            .iter()
            .chain(outcome.affects.iter().flat_map(|affect| &affect.sets))
            .chain(outcome.payload.iter().flat_map(|payload| &payload.fields)),
        &mut found,
    );
    found
}

/// Every `{missing: input.<list>}` of `command` (ess/28), with the entity the list names rows of:
/// the entity of its own outcome's `when_related:` guard over that list.
fn missing_reads(command: &ResolvedCommand) -> Vec<(&str, &EntityHandle)> {
    fn reads<'f>(
        fields: impl IntoIterator<Item = &'f ResolvedPayloadField>,
        found: &mut Vec<&'f str>,
    ) {
        for field in fields {
            match &field.value {
                ResolvedPayloadValue::MissingElement { field, .. } => found.push(field),
                ResolvedPayloadValue::Struct { fields } => reads(fields, found),
                _ => {}
            }
        }
    }
    let mut found = Vec::new();
    for outcome in &command.outcomes {
        let ResolvedCondition::Related { via, entity, .. } = &outcome.condition else {
            continue;
        };
        let mut fields = Vec::new();
        reads(
            outcome
                .sets
                .iter()
                .chain(outcome.payload.iter().flat_map(|payload| &payload.fields))
                .chain(&outcome.error_payload),
            &mut fields,
        );
        found.extend(
            fields
                .into_iter()
                .filter(|field| *field == via.field())
                .map(|field| (field, entity)),
        );
    }
    found
}

/// What a determined field may read: the command's input, the addressed instance as it was
/// immediately before the outcome, and the rows its related values name, as they were then.
#[derive(Clone, Copy)]
pub(crate) struct Sources<'a, 'm> {
    pub(crate) ir: &'a EssIr,
    pub(crate) input: &'a Map<String, Value>,
    /// The attributes of the caller the command is sent as; `None` for no caller.
    pub(crate) caller: Option<&'a Map<String, Value>>,
    pub(crate) before: Option<&'a Row>,
    /// The identity of the instance the command addresses, as the store keys it, where one is
    /// held: what a reference stored on the subject holds where it is the identity field.
    pub(crate) addressed: Option<&'a Value>,
    /// The rows the command's related values name, read before the command ran ([`related`]).
    pub(crate) related: &'a Related,
    /// What the command's selectors select, read before the command ran ([`Selections`]).
    pub(crate) selected: &'a Selections,
    /// Whether the fields are a declared error's: there, a field read from the instance is absent
    /// where no instance is held (the unknown-instance arm of a `wrong_state:` refusal, ESS
    /// `error_value`, beyond10x/ess#458) rather than a value nothing determines.
    pub(crate) error: bool,
    /// The identity this outcome minted for the instance it creates, under the identity field's
    /// name, where these fields are the top-level fields of the creating event: what
    /// `{generated: true}` in a field of that name reads there, and nowhere else.
    pub(crate) minted: Option<(&'a str, &'a Value)>,
    /// The identity this outcome minted, with the event that publishes it, whatever fields these
    /// are: what a `{payload: <Event>.<field>}` read of the creating event sees.
    pub(crate) creation: Option<(&'a EventHandle, &'a str, &'a Value)>,
    /// The outcome the fields are this run's of: where `{payload: <Event>.<field>}` finds the
    /// source it reads.
    pub(crate) outcome: &'a ResolvedOutcome,
    /// The entity, event or error whose fields these are, as a generated field's mint is asked
    /// for it.
    pub(crate) owner: &'a QualifiedName,
    /// The values this run mints for its generated fields, each once.
    pub(crate) generator: &'a Generator<'m>,
    /// How many rows a set outcome changed, where these are its fields: what `{count: changed}`
    /// reads. A `{changed: …}` field reads [`Self::before`], the changed row as it was before the
    /// outcome with its identity among its fields.
    pub(crate) changed: Option<usize>,
    /// The response this run answers, once it is prepared: what `{response: <field>}` reads.
    /// `None` before it is prepared and where the outcome answers none.
    pub(crate) response: Option<&'a Map<String, Value>>,
}

impl<'a> Sources<'a, '_> {
    /// The value `field` takes; `None` where it is absent.
    pub(crate) fn value(
        &self,
        field: &ResolvedPayloadField,
    ) -> Result<Option<Value>, ExecuteError> {
        match &field.value {
            ResolvedPayloadValue::InputField { field: read, .. } => {
                Ok(read_input(self.input, read))
            }
            ResolvedPayloadValue::Literal { value } => literal(self.ir, field, value).map(Some),
            ResolvedPayloadValue::SubjectField { .. }
            | ResolvedPayloadValue::SubjectState { .. }
                if self.error && self.before.is_none() =>
            {
                Ok(None)
            }
            // A stored field read as the row holds it: a field it does not hold is absent, and one
            // it holds as `null` (an established row's) is `null`, as ESS's `determined::subject`
            // reads it; the same for a changed row and a related or selected row below.
            ResolvedPayloadValue::SubjectField {
                field: read,
                type_ref,
            } => self.checked(
                field,
                type_ref,
                self.before(field)?.fields.get(read).cloned(),
            ),
            ResolvedPayloadValue::SubjectState { .. } => {
                Ok(Some(Value::String(self.before(field)?.state.clone())))
            }
            // ESS `emit` holds the changed row an occurrence is for as the row before the outcome.
            ResolvedPayloadValue::ChangedField {
                field: read,
                type_ref,
            } => self.checked(
                field,
                type_ref,
                self.before(field)?.fields.get(read).cloned(),
            ),
            ResolvedPayloadValue::ChangedState { .. } => {
                Ok(Some(Value::String(self.before(field)?.state.clone())))
            }
            ResolvedPayloadValue::ChangedCount => self
                .changed
                .map(|count| Some(Value::from(count)))
                .ok_or_else(|| ExecuteError::NoValue {
                    what: format!(
                        "`{}`, which counts the rows changed by an outcome that changes no set",
                        field.target
                    ),
                }),
            ResolvedPayloadValue::Expression { expr, .. } if !self.error => {
                self.expression(field, expr)
            }
            ResolvedPayloadValue::Increment { by } => self.increment(field, by).map(Some),
            ResolvedPayloadValue::Append { field: read, .. } => self.append(field, read).map(Some),
            ResolvedPayloadValue::Generated { .. }
                if self
                    .minted
                    .is_some_and(|(identity, _)| identity == field.target) =>
            {
                Ok(self.minted.map(|(_, value)| value.clone()))
            }
            ResolvedPayloadValue::Generated { present } => self.generated(field, *present),
            ResolvedPayloadValue::InputOrGenerated {
                field: read,
                otherwise: None,
                ..
            } => match read_input(self.input, read) {
                Some(value) => Ok(Some(value)),
                None => self.generated(field, false),
            },
            // ESS's interpreter (`interpret::execute::value`): the input where the request sends
            // it, else the literal written after `else:`, read against the field's type, or the
            // other input `else:` names, which the request must send.
            ResolvedPayloadValue::InputOrGenerated {
                field: read,
                otherwise: Some(otherwise),
                ..
            } => match read_input(self.input, read) {
                Some(value) => Ok(Some(value)),
                None => match otherwise {
                    ResolvedFallback::Literal(text) => literal(self.ir, field, text).map(Some),
                    ResolvedFallback::Input { input } => read_input(self.input, &input.field)
                        .map(Some)
                        .ok_or_else(|| ExecuteError::NoValue {
                            what: format!(
                                "`{}`, whose required fallback `input.{}` the request does not \
                                 send",
                                field.target, input.field
                            ),
                        }),
                },
            },
            ResolvedPayloadValue::PayloadRead {
                event, field: read, ..
            } => {
                let source = self
                    .outcome
                    .payload
                    .iter()
                    .filter(|payload| payload.event == *event)
                    .flat_map(|payload| &payload.fields)
                    .find(|source| source.target == *read)
                    .ok_or_else(|| ExecuteError::NoValue {
                        what: format!(
                            "`{}`, which stores `{}.{read}` the outcome does not fill",
                            field.target,
                            event.name()
                        ),
                    })?;
                Sources {
                    owner: event.name(),
                    error: false,
                    minted: self
                        .creation
                        .filter(|(creating, _, _)| *creating == event)
                        .map(|(_, name, value)| (name, value)),
                    ..*self
                }
                .value(source)
            }
            ResolvedPayloadValue::CallerAttribute {
                attribute,
                type_ref,
            } => self.caller_value(attribute, type_ref),
            ResolvedPayloadValue::RelatedField {
                via,
                through,
                entity,
                field: read,
                type_ref,
            } => {
                let value = self.related(field, via, through, entity, Some(read))?;
                self.checked(field, type_ref, value)
            }
            ResolvedPayloadValue::RelatedState {
                via,
                through,
                entity,
                type_ref,
            } => {
                let value = self.related(field, via, through, entity, None)?;
                self.checked(field, type_ref, value)
            }
            ResolvedPayloadValue::RelatedSelection {
                selection,
                field: read,
                type_ref,
            } => {
                let value = self.selected(field, selection, read)?;
                self.checked(field, type_ref, value)
            }
            ResolvedPayloadValue::ResponseField {
                field: read,
                type_ref,
            } => self.response_field(field, read, type_ref),
            ResolvedPayloadValue::MissingElement { field: read, .. } => Ok(self.missing(read)),
            ResolvedPayloadValue::EmptyList => Ok(Some(Value::Array(Vec::new()))),
            ResolvedPayloadValue::Cleared => Ok(None),
            ResolvedPayloadValue::Struct { fields } => {
                // A member is never the minted identity: only the top-level field `instance:`
                // names on the creating event is (ESS `interpret::execute::emit`).
                let members_sources = Sources {
                    minted: None,
                    ..*self
                };
                let mut members = Map::new();
                for member in fields {
                    if let Some(value) = members_sources.value(member)? {
                        members.insert(member.target.clone(), value);
                    }
                }
                Ok(Some(Value::Object(members)))
            }
            other => Err(ExecuteError::Unsupported {
                construct: format!("the value source {}", other.describe()),
            }),
        }
    }

    /// Every field in `fields` that holds a value, by target.
    pub(crate) fn object(
        &self,
        fields: &[ResolvedPayloadField],
    ) -> Result<Map<String, Value>, ExecuteError> {
        let mut object = Map::new();
        for field in fields {
            if let Some(value) = self.value(field)? {
                object.insert(field.target.clone(), value);
            }
        }
        Ok(object)
    }

    /// `value`, read from a row for `field` from a field of type `source`, checked where `field`
    /// fills its target through a declared conversion, as ESS's interpreter checks every row read
    /// (`interpret::execute::determined::checked_read`): a value must be one of `source` and of
    /// the target's type, and an absent one is absent only where `source` admits absence. The
    /// value is passed on unchanged. ESS refuses one that is not as a request that is not what
    /// the model declares (`Undetermined::Request`), so the kernel answers
    /// [`ExecuteError::InvalidInput`], before anything is written; no message names the value.
    fn checked(
        &self,
        field: &ResolvedPayloadField,
        source: &ResolvedTypeRef,
        value: Option<Value>,
    ) -> Result<Option<Value>, ExecuteError> {
        let Some(conversion) = &field.conversion else {
            return Ok(value);
        };
        let refused = |why: String| {
            ExecuteError::InvalidInput(format!(
                "`{}`, read from a row through the conversion `{conversion}`, {why}",
                field.target
            ))
        };
        match &value {
            Some(held) => {
                crate::typed::validate(self.ir, source, held).map_err(|_| {
                    refused(format!("holds no value of its source type `{source}`"))
                })?;
                crate::typed::validate(self.ir, &field.target_type, held).map_err(|_| {
                    refused(format!(
                        "holds a value its target type `{}` does not admit",
                        field.target_type
                    ))
                })?;
            }
            None if crate::typed::validate(self.ir, source, &Value::Null).is_ok() => {}
            None => {
                return Err(refused(format!(
                    "holds no value, and its source type `{source}` is required"
                )));
            }
        }
        Ok(value)
    }

    /// The value this run mints for the generated `field`; a declared error's apart from the
    /// run's sequence ([`crate::Mint::error_uuid`]).
    fn generated(
        &self,
        field: &ResolvedPayloadField,
        present: bool,
    ) -> Result<Option<Value>, ExecuteError> {
        self.generator.generated(
            self.ir,
            self.outcome.name.as_str(),
            self.owner,
            field,
            present,
            self.error,
        )
    }

    /// `{caller: <attribute>}` (ess/16), as ESS reads it (`interpret::execute::caller::Caller::
    /// value`): the caller's value, absent where the caller carries none and the attribute is
    /// `Optional`. A required attribute the command is sent without is a request that cannot be
    /// answered, refused before anything is written.
    fn caller_value(
        &self,
        attribute: &str,
        type_ref: &ResolvedTypeRef,
    ) -> Result<Option<Value>, ExecuteError> {
        match self
            .caller
            .and_then(|caller| caller.get(attribute))
            .filter(|value| !value.is_null())
        {
            Some(value) => {
                let refused = |error: String| {
                    ExecuteError::InvalidInput(format!("the caller's `{attribute}`: {error}"))
                };
                crate::typed::validate(self.ir, type_ref, value).map_err(refused)?;
                let held = crate::typed::integers(self.ir, type_ref, value).map_err(refused)?;
                Ok(Some(held))
            }
            None if type_ref.is_optional() => Ok(None),
            None => Err(ExecuteError::InvalidInput(format!(
                "the command reads the caller attribute `{attribute}`, and it is sent as no \
                 caller that carries it"
            ))),
        }
    }

    /// `{related: {via: input.<via>, field: <read>}}` (ess/16), or the held state where `read` is
    /// `None` (ess/28), as ESS reads it (`interpret::execute::determined::Reads::related`): the
    /// field of the `entity` row the input names, as the store held it before the command ran;
    /// through a chain (`via: [input.<via>, <hop>]`, ess/22), the field of the row the reference
    /// `hop` of that row names, each row as the store held it then ([`related`]).
    /// An `Optional` input or reference left absent names no row and the value is absent; a
    /// required reference a row holds no value in, and an identity no row carries, determine
    /// nothing; a held reference that is not a value of its type is refused as the request's, as
    /// ESS refuses it (`Undetermined::Request`). A field that is the row's identity reads the
    /// identity itself.
    ///
    /// `{related: {via: <via>, …}}` reads the first address from a reference stored on the
    /// subject instead ([`Self::stored_reference`]).
    fn related(
        &self,
        field: &ResolvedPayloadField,
        via: &ResolvedRelatedVia,
        through: &[ResolvedRelatedHop],
        entity: &EntityHandle,
        read: Option<&str>,
    ) -> Result<Option<Value>, ExecuteError> {
        let first = match via {
            ResolvedRelatedVia::Input { field: via, .. } => read_input(self.input, via),
            ResolvedRelatedVia::Subject {
                field: via,
                type_ref,
            } => self.stored_reference(field, via, type_ref)?,
        };
        let Some(mut address) = first else {
            return Ok(None);
        };
        let (first, named) = chain(through, entity);
        let mut entity = self.ir.entity(first);
        let mut row = self.row(field, entity, &address, &via.to_string())?;
        for (hop, next) in through.iter().zip(named) {
            let Some(held) = reference(entity, hop, &address, row) else {
                if hop.type_ref.is_optional() {
                    return Ok(None);
                }
                return Err(ExecuteError::NoValue {
                    what: format!(
                        "`{}`, which reads the row `{hop}` names, and the `{}` row {address} \
                         holds none",
                        field.target, entity.name
                    ),
                });
            };
            crate::typed::validate(self.ir, &hop.type_ref, &held).map_err(|error| {
                ExecuteError::InvalidInput(format!(
                    "`{}`, which reads the row `{hop}` names: {error}",
                    field.target
                ))
            })?;
            entity = self.ir.entity(next);
            row = self.row(field, entity, &held, &format!("{via} through `{hop}`"))?;
            address = held;
        }
        Ok(match read {
            None => Some(Value::String(row.state.clone())),
            Some(read) if read == entity.identity.name => Some(address),
            Some(read) => row.fields.get(read).cloned(),
        })
    }

    /// The identity a reference stored on the subject (`{related: {via: <via>, …}}`) names, as
    /// ESS reads it (`determined::Reads::related`): the subject row's field as the store held it
    /// before the outcome ([`stored`]); on a creating branch, which holds no row before, the input
    /// the branch fills the field from ([`creation_input`]). An `Optional` reference that holds
    /// no value, or `null`, names no row and the value is absent; a required one that holds none
    /// determines nothing; one that is not a value of its type is refused as the request's
    /// (`stored_reference`, `sent_reference`, `Undetermined::Request`).
    fn stored_reference(
        &self,
        field: &ResolvedPayloadField,
        via: &str,
        type_ref: &ResolvedTypeRef,
    ) -> Result<Option<Value>, ExecuteError> {
        let held = match (self.before, self.addressed) {
            (Some(row), Some(identity)) => {
                stored(self.ir, self.outcome, via, Held { identity, row })
            }
            (Some(row), None) => row.fields.get(via).cloned(),
            (None, _) => creation_input(self.ir, self.outcome, via)
                .and_then(|read| borrowed_input(self.input, read))
                .cloned(),
        };
        match held {
            Some(held) if !(held.is_null() && type_ref.is_optional()) => {
                crate::typed::validate(self.ir, type_ref, &held).map_err(|error| {
                    ExecuteError::InvalidInput(format!(
                        "`{}`, which reads the row `subject.{via}` names: {error}",
                        field.target
                    ))
                })?;
                Ok(Some(held))
            }
            _ if type_ref.is_optional() => Ok(None),
            _ => Err(ExecuteError::NoValue {
                what: format!(
                    "`{}`, which reads the row `subject.{via}` names, and it holds none",
                    field.target
                ),
            }),
        }
    }

    /// The row of `entity` that `address` names, read before the command ran ([`related`]), for
    /// the value of `field`; `named_by` says what named it. None carrying it determines nothing.
    fn row(
        &self,
        field: &ResolvedPayloadField,
        entity: &ResolvedEntity,
        address: &Value,
        named_by: &str,
    ) -> Result<&'a Row, ExecuteError> {
        self.related
            .get(&(entity.name.to_string(), address.to_string()))
            .and_then(Option::as_ref)
            .ok_or_else(|| ExecuteError::NoValue {
                what: format!(
                    "`{}`, which reads the `{}` row {named_by} names, and none carries {address}",
                    field.target, entity.name
                ),
            })
    }

    /// `{related: {entity, where, field: <read>}}` (ess/22), as ESS reads it
    /// (`interpret::execute::row_set::Reader::one`, `determined::selected`): the field of the one
    /// row the selector selected among those the store held before the command ran
    /// ([`Selections`]), the identity field reading the identity itself. No row, or several,
    /// determines nothing, and an `Optional` target does not make that absence; a selection the
    /// selector leaves open decides nothing.
    fn selected(
        &self,
        field: &ResolvedPayloadField,
        selection: &ResolvedRowSelection,
        read: &str,
    ) -> Result<Option<Value>, ExecuteError> {
        let entity = self.ir.entity(&selection.entity);
        let no_value = |why: &str| ExecuteError::NoValue {
            what: format!(
                "`{}`, which reads `{read}` of the one `{}` whose stored fields satisfy `{}`: {why}",
                field.target, entity.name, selection.filter
            ),
        };
        match self.selected.get(&selection_key(self.ir, selection)) {
            Some(Selection::One(identity, row)) => Ok(if read == entity.identity.name {
                Some(identity.clone())
            } else {
                row.fields.get(read).cloned()
            }),
            Some(Selection::None) | None => Err(no_value("none is")),
            Some(Selection::Several) => Err(no_value("several are, and none is chosen")),
            Some(Selection::Unknown) => Err(ExecuteError::Undecidable {
                outcome: self.outcome.name.as_str().to_owned(),
                why: Some(format!(
                    "which `{}` row `{}` selects for `{}` is not known",
                    entity.name, selection.filter, field.target
                )),
            }),
        }
    }

    /// `{missing: input.<read>}` (ess/28), as ESS reads it
    /// (`interpret::execute::determined::Reads::missing_element`): the first element, in list
    /// order, of the list input `read` that names no row of the entity the outcome's
    /// `when_related:` guard over that list reads, as the store held it before the command ran
    /// ([`related`]); no value where every element names one or the outcome guards no such list.
    fn missing(&self, read: &str) -> Option<Value> {
        let ResolvedCondition::Related { via, entity, .. } = &self.outcome.condition else {
            return None;
        };
        if via.field() != read {
            return None;
        }
        let entity = self.ir.entity(entity).name.to_string();
        let Some(Value::Array(elements)) = read_input(self.input, read) else {
            return None;
        };
        elements.into_iter().find(|element| {
            !matches!(
                self.related.get(&(entity.clone(), element.to_string())),
                Some(Some(_))
            )
        })
    }

    /// `{response: <read>}`, as ESS reads it (`interpret::execute::determined::response`): the
    /// value this run answers in the response field `read`, a value of the field's type and of
    /// the target's. A field the answer leaves absent is absent where its type admits absence, as
    /// ESS reads an input's presence, and determines nothing where it does not; a response not
    /// prepared determines nothing either. No message names an answered value: a one-time one
    /// must reach none.
    fn response_field(
        &self,
        field: &ResolvedPayloadField,
        read: &str,
        type_ref: &ResolvedTypeRef,
    ) -> Result<Option<Value>, ExecuteError> {
        let no_value = |why: &str| ExecuteError::NoValue {
            what: format!(
                "`{}`, which reads the response field `{read}`, {why}",
                field.target
            ),
        };
        let answer = self
            .response
            .ok_or_else(|| no_value("and the outcome answers no response"))?;
        match answer.get(read).filter(|value| !value.is_null()) {
            Some(value) => {
                for kind in [type_ref, &field.target_type] {
                    crate::typed::validate(self.ir, kind, value)
                        .map_err(|_| no_value("whose answered value is not one of its type"))?;
                }
                Ok(Some(value.clone()))
            }
            None if crate::typed::validate(self.ir, type_ref, &Value::Null).is_ok() => Ok(None),
            None => Err(no_value("which the answer leaves absent")),
        }
    }

    fn before(&self, field: &ResolvedPayloadField) -> Result<&'a Row, ExecuteError> {
        self.before.ok_or_else(|| ExecuteError::NoValue {
            what: format!("`{}`, which reads an instance none holds", field.target),
        })
    }

    fn increment(&self, field: &ResolvedPayloadField, by: &str) -> Result<Value, ExecuteError> {
        let no_value = || ExecuteError::NoValue {
            what: format!("the previous `{}` plus {by}", field.target),
        };
        let held = self
            .before(field)?
            .fields
            .get(&field.target)
            .filter(|value| !value.is_null())
            .ok_or_else(no_value)?;
        let previous = serde_json::from_value::<Number>(held.clone()).map_err(|_| no_value())?;
        let step = Number::decimal_literal(by).ok_or_else(no_value)?;
        let sum = previous.checked_add(step).ok_or_else(no_value)?;
        match self.ir.literal_primitive(&field.target_type) {
            Some(Primitive::Integer) => sum.as_i64().map(Value::from).ok_or_else(no_value),
            _ => serde_json::to_value(sum).map_err(|_| no_value()),
        }
    }

    /// `{expr: "<expression>"}` (ess/27, G1), as ESS computes it (`interpret::execute::determined::
    /// expression`): ESS's own evaluator over `input.<path>` from the command's input and
    /// `subject.<field>` from the instance as it was before the outcome, the result spelled as
    /// ESS spells it. An absent read, or a zero divisor outside `coalesce`, leaves the field
    /// absent. A read of an instance none holds, a value past a bound (an Integer past `i64`, an
    /// instant past what RFC 3339 spells) or one with no spelling determines nothing: the
    /// evaluator is exact and checked, and never wraps or saturates.
    fn expression(
        &self,
        field: &ResolvedPayloadField,
        expr: &Expr,
    ) -> Result<Option<Value>, ExecuteError> {
        let read = |path: &FactPath| -> Option<Option<&Value>> {
            let text = path.to_string();
            if let Some(read) = text.strip_prefix("input.") {
                return Some(borrowed_input(self.input, read));
            }
            if let Some(read) = text.strip_prefix("subject.") {
                return self.before.map(|row| row.fields.get(read));
            }
            None
        };
        compute(self.ir, &field.target_type, expr, &read).map_err(|why| ExecuteError::NoValue {
            what: format!(
                "`{}`, the value `{expr}` computes, which {why}",
                field.target
            ),
        })
    }

    /// `{append: input.<read>}` (ess/31), as ESS determines it (`interpret::execute::determined::
    /// append`): the list the instance held in the target before the outcome, with the input
    /// element last. A held `null` reads as empty; a list the instance does not hold reads as
    /// empty where the target is `Optional<List<…>>` and determines nothing where it is required. Over a `List<Optional<T>>` an element
    /// the caller did not send appends `null`; over a list of required elements it determines
    /// nothing. The list is checked against the target's type where `sets:` is written.
    fn append(&self, field: &ResolvedPayloadField, read: &str) -> Result<Value, ExecuteError> {
        let no_value = || ExecuteError::NoValue {
            what: format!("the previous `{}` with input.{read} appended", field.target),
        };
        let optional_element = matches!(
            field.target_type.required(),
            ResolvedTypeRef::List { of } if of.is_optional()
        );
        let element = match read_input(self.input, read) {
            Some(element) => element,
            None if optional_element => Value::Null,
            None => return Err(no_value()),
        };
        let mut items = match self.before.and_then(|row| row.fields.get(&field.target)) {
            Some(Value::Array(items)) => items.clone(),
            Some(Value::Null) => Vec::new(),
            None if field.target_type.is_optional() => Vec::new(),
            _ => return Err(no_value()),
        };
        items.push(element);
        Ok(Value::Array(items))
    }
}

/// The input value at `read`: a field, or a member reached through `.`-separated segments.
/// `None` where a member on the way is missing, or the value is `null`.
pub(crate) fn read_input(input: &Map<String, Value>, read: &str) -> Option<Value> {
    let mut segments = read.split('.');
    let mut value = input.get(segments.next()?)?;
    for segment in segments {
        value = value.as_object()?.get(segment)?;
    }
    (!value.is_null()).then(|| value.clone())
}

/// [`read_input`], borrowed: an expression reads a scalar, and copies nothing else of the input.
fn borrowed_input<'v>(input: &'v Map<String, Value>, read: &str) -> Option<&'v Value> {
    let mut segments = read.split('.');
    let mut value = input.get(segments.next()?)?;
    for segment in segments {
        value = value.as_object()?.get(segment)?;
    }
    Some(value)
}

/// Why an expression determines no value ([`compute`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Undetermined {
    /// It reads a value nothing observed, or passes a bound of its type: ESS's
    /// [`Evaluated::Unknown`].
    Unknown,
    /// Its value has no spelling of its type: an `Integer` past `i64`, a `Decimal` with more
    /// places than a written number keeps, a negative `Duration`.
    Unspelled,
}

impl std::fmt::Display for Undetermined {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unknown => "reads an undetermined value or passes a bound of its type",
            Self::Unspelled => "has no spelling of its type",
        })
    }
}

/// The value `expr` computes for a field of type `target`, by ESS's own evaluator
/// ([`Expr::evaluate`]), spelled as ESS spells it ([`Evaluated::to_node`]): `None` where it is
/// absent (an absent `Optional` read, or a zero divisor outside `coalesce`). An `Integer` field's
/// value is written as the integer, as `{increment: …}` writes one; ESS's `Number` writes an
/// integral value as `2.0`, one number either way. The one computation of a value expression
/// for a command's outcome (`sets:`, `payload:`) and a view's computed field.
///
/// `read` answers each path the expression reads: `None` where nothing is observed there
/// (unknown), `Some(None)` where it is absent, and `Some(Some(value))` for a value, read as ESS
/// reads a document's value ([`Reading::of_node`]: `null` absent, a list or a mapping unknown).
///
/// # Errors
/// [`Undetermined`], where the value is unknown or has no spelling of its type.
pub fn compute<'v>(
    ir: &EssIr,
    target: &ResolvedTypeRef,
    expr: &Expr,
    read: &dyn Fn(&FactPath) -> Option<Option<&'v Value>>,
) -> Result<Option<Value>, Undetermined> {
    let reads = |path: &FactPath| -> Reading {
        match read(path) {
            Some(Some(value)) => reading(value),
            Some(None) => Reading::Absent,
            None => Reading::Unknown,
        }
    };
    match expr.evaluate(&reads) {
        Evaluated::Unknown => Err(Undetermined::Unknown),
        evaluated => match evaluated.to_node() {
            Some(Node::Null) => Ok(None),
            Some(Node::Number(number))
                if ir.literal_primitive(target) == Some(Primitive::Integer) =>
            {
                number
                    .as_i64()
                    .map(|integer| Some(Value::from(integer)))
                    .ok_or(Undetermined::Unspelled)
            }
            Some(node) => serde_json::to_value(node)
                .map(Some)
                .map_err(|_| Undetermined::Unspelled),
            None => Err(Undetermined::Unspelled),
        },
    }
}

/// What an expression reads `value` as ([`Reading::of_node`]): `null` is absent, a scalar its
/// value, and a list or a mapping no operand, read as unknown without being copied.
fn reading(value: &Value) -> Reading {
    match value {
        Value::Array(_) | Value::Object(_) => Reading::Unknown,
        scalar => {
            Node::deserialize(scalar).map_or(Reading::Unknown, |node| Reading::of_node(&node))
        }
    }
}

/// The typed value a literal written in the model denotes, read against the field it fills: a
/// `Boolean`, `Integer` or `Decimal` as that value, everything else (text, an enum variant, a
/// state) as the text itself.
fn literal(ir: &EssIr, field: &ResolvedPayloadField, text: &str) -> Result<Value, ExecuteError> {
    let refused = || ExecuteError::Unsupported {
        construct: format!(
            "the literal `{text}` over `{}` in `{}`",
            field.target_type, field.target
        ),
    };
    match ir.literal_primitive(&field.target_type) {
        None => Ok(Value::String(text.to_owned())),
        Some(Primitive::Boolean) => match text {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            _ => Err(refused()),
        },
        Some(Primitive::Integer) => text
            .parse::<i64>()
            .ok()
            .filter(|number| number.to_string() == text)
            .map(Value::from)
            .ok_or_else(refused),
        Some(Primitive::Decimal) => Number::decimal_literal(text)
            .and_then(|number| serde_json::to_value(number).ok())
            .ok_or_else(refused),
        Some(_) => Err(refused()),
    }
}
