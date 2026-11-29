//! The tick driver of every loop that fires periodic bindings: the served `run`, `run --component`
//! and `play --component` (`story:periodic-bindings-in-run`). Each binding's host context is read
//! from the settings `host_context_<field>`, its start and its due ticks go through the functions
//! here, so the loops cannot drift apart.

use std::fmt;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, anyhow};
use ess_compiler::ir::{ResolvedBody, ResolvedTypeRef};
use ess_domain::types::Primitive;
use serde_json::{Map, Value};
use spindle_host::{Host, HostError, Report};
use spindle_spec::EssIr;
use spindle_target::{ENV_SETTING_PREFIX, env_name};

/// The prefix of the setting that carries one host context field: `host_context_<field>`.
pub(crate) const SETTING_PREFIX: &str = "host_context_";

/// How deep a chain of newtypes is followed to its base type.
const MAX_TYPE_DEPTH: usize = 64;

/// The setting that carries the host context field `field`: `host_context_<field>`.
pub(crate) fn setting(field: &str) -> String {
    format!("{SETTING_PREFIX}{field}")
}

/// The variable the setting of the host context field `field` arrives in:
/// `SPINDLE_SETTING_HOST_CONTEXT_<FIELD>`.
pub(crate) fn variable(field: &str) -> String {
    format!("{ENV_SETTING_PREFIX}{}", env_name(&setting(field)))
}

/// What a run is, as far as its periodic bindings go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// A served `run` on the system clock.
    Served,
    /// `run --component`.
    Component,
    /// `run --stdin`, or a run of a specification nothing in which requires `ingress.network`.
    Stdin,
    /// `run --scenario`.
    Scenario,
    /// `run --clock`: a manual clock.
    Clock,
}

impl Mode {
    /// The mode of a `run` given `--component`, `--stdin`, `--scenario` and `--clock` as these
    /// say.
    pub(crate) fn of(component: bool, stdin: bool, scenario: bool, clock: bool) -> Self {
        if scenario {
            Self::Scenario
        } else if stdin {
            Self::Stdin
        } else if clock {
            Self::Clock
        } else if component {
            Self::Component
        } else {
            Self::Served
        }
    }
}

/// Whether a run in `mode` starts its periodic bindings: only one on the wall clock, served or
/// `--component`.
pub(crate) fn starts_bindings(mode: Mode) -> bool {
    matches!(mode, Mode::Served | Mode::Component)
}

/// Why a periodic binding has no host context: each of its fields that has no value, in the order
/// the binding declares them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Missing {
    /// The binding.
    pub binding: String,
    /// Each host context field without a value; never empty.
    pub fields: Vec<Unset>,
}

/// One host context field without a value, and the variable it is read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unset {
    /// The host context field.
    pub field: String,
    /// The variable it is read from.
    pub variable: String,
    /// Where the variable is set but is no value of the field's type: why.
    pub unparsed: Option<String>,
}

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "periodic binding {} is not started:", self.binding)?;
        for (at, unset) in self.fields.iter().enumerate() {
            let Unset {
                field,
                variable,
                unparsed,
            } = unset;
            let setting = setting(field);
            let between = if at == 0 { " " } else { "; " };
            match unparsed {
                None => write!(
                    f,
                    "{between}its host context field {field} has no value, give it in the setting \
                     {setting} ({variable})"
                )?,
                Some(why) => write!(
                    f,
                    "{between}its host context field {field}, read from the setting {setting} \
                     ({variable}), {why}"
                )?,
            }
        }
        Ok(())
    }
}

/// One periodic binding's host context: its fields by name, each value read from its setting.
pub(crate) type Context = Map<String, Value>;

/// The host context of each periodic binding of `ir`, by binding, in name order: one JSON object
/// of its fields, each read through `lookup` from its variable ([`variable`]) and parsed by its
/// type ([`field_value`]), or every field that has no value or no value of its type. An empty
/// value counts as none.
pub(crate) fn contexts(
    ir: &EssIr,
    lookup: impl Fn(&str) -> Option<String>,
) -> Vec<(String, Result<Context, Missing>)> {
    ir.bindings()
        .values()
        .filter_map(|binding| {
            let periodic = binding.cause.periodic()?;
            let name = binding.name.as_str().to_owned();
            let mut context = Map::new();
            let mut unset = Vec::new();
            for field in &periodic.context {
                let variable = variable(&field.name);
                let unparsed = match lookup(&variable).filter(|raw| !raw.is_empty()) {
                    None => None,
                    Some(raw) => match field_value(ir, &field.type_ref, &raw) {
                        Ok(value) => {
                            context.insert(field.name.clone(), value);
                            continue;
                        }
                        Err(error) => Some(format!("{error:#}")),
                    },
                };
                unset.push(Unset {
                    field: field.name.clone(),
                    variable,
                    unparsed,
                });
            }
            let context = if unset.is_empty() {
                Ok(context)
            } else {
                Err(Missing {
                    binding: name.clone(),
                    fields: unset,
                })
            };
            Some((name, context))
        })
        .collect()
}

/// The value of one host context field of type `type_ref` given as `raw`: the text as given where
/// the type is `String` underneath `Optional` and every newtype, else `raw` parsed as JSON; either
/// one a value of `type_ref` as the kernel checks every command input ([`spindle_kernel::admits`]:
/// each primitive, a newtype's prefix, alphabet and invariants, an enum's variants, a struct's
/// members).
///
/// # Errors
/// `raw` that does not parse as JSON, for a field whose type is not `String`, and a value that is
/// not one of `type_ref`, naming the type.
pub(crate) fn field_value(ir: &EssIr, type_ref: &ResolvedTypeRef, raw: &str) -> Result<Value> {
    let value = if base(ir, type_ref) == Some(Primitive::String) {
        Value::String(raw.to_owned())
    } else {
        serde_json::from_str(raw).context("does not parse as JSON")?
    };
    spindle_kernel::admits(ir, type_ref, &value)
        .map_err(|why| anyhow!("is not a value of its type {type_ref}: {why}"))?;
    Ok(value)
}

/// The primitive `type_ref` is underneath `Optional` and every newtype; `None` for an enum, a
/// struct, a list or anything else that is not a primitive.
fn base(ir: &EssIr, type_ref: &ResolvedTypeRef) -> Option<Primitive> {
    let mut current = type_ref.required();
    for _ in 0..=MAX_TYPE_DEPTH {
        match current {
            ResolvedTypeRef::Primitive { name } => return Some(*name),
            ResolvedTypeRef::Declared { name } => match &ir.named_type(name).body {
                ResolvedBody::Newtype { of, .. } => current = of.required(),
                _ => return None,
            },
            _ => return None,
        }
    }
    None
}

/// Starts the periodic binding `binding` of `host` at its clock's instant, with `context` as its
/// host context.
///
/// # Errors
/// As [`Host::start`].
pub(crate) fn start(
    host: &mut Host,
    binding: &str,
    context: Map<String, Value>,
) -> Result<(), HostError> {
    host.start(binding, context)
}

/// One periodic binding a run did not start, and the line that says why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NotStarted {
    /// The binding.
    pub binding: String,
    /// The host context field without a value, where that is why.
    pub missing: Option<Missing>,
    /// The line that says why.
    pub line: String,
}

/// Starts each periodic binding `host` hosts whose host context `lookup` gives in full
/// ([`contexts`]); answers each it did not start, with why. A binding the IR declares that
/// `host` does not host (another component's, in `run --component`) is left out.
pub(crate) fn start_hosted(
    host: &mut Host,
    lookup: impl Fn(&str) -> Option<String>,
) -> Vec<NotStarted> {
    let hosted = host.periodic();
    let mut not_started = Vec::new();
    for (binding, context) in contexts(host.ir(), lookup) {
        if !hosted.contains(&binding) {
            continue;
        }
        let started = match context {
            Ok(context) => start(host, &binding, context),
            Err(missing) => {
                not_started.push(NotStarted {
                    binding,
                    line: missing.to_string(),
                    missing: Some(missing),
                });
                continue;
            }
        };
        if let Err(error) = started {
            not_started.push(NotStarted {
                line: format!("periodic binding {binding} is not started: {error}"),
                binding,
                missing: None,
            });
        }
    }
    not_started
}

/// The setting `lookup` reads from this process's environment: the variable's value, where it is
/// set and UTF-8.
pub(crate) fn environment(variable: &str) -> Option<String> {
    std::env::var(variable).ok()
}

/// Runs the ticks of `host` due at `now`, read from the clock the host was built with, and
/// answers their report; `None` where no tick is due.
///
/// # Errors
/// As [`Host::advance`].
pub(crate) fn due(host: &mut Host, now: Instant) -> Result<Option<Report>, HostError> {
    if host.next_deadline().is_some_and(|deadline| deadline <= now) {
        host.advance().map(Some)
    } else {
        Ok(None)
    }
}

/// How long a wall-clock loop may wait at `now` before it looks again: `poll`, or less where the
/// next deadline, `deadline`, comes sooner; zero once it has passed.
pub(crate) fn wait(deadline: Option<Instant>, now: Instant, poll: Duration) -> Duration {
    deadline.map_or(poll, |deadline| {
        deadline.saturating_duration_since(now).min(poll)
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::{Duration, Instant};

    use ess_compiler::ir::ResolvedTypeRef;
    use ess_domain::types::Primitive;
    use serde_json::json;

    use super::{Mode, Unset, contexts, field_value, starts_bindings, wait};

    const VARIABLE: &str = "SPINDLE_SETTING_HOST_CONTEXT_MATCH_ID";

    fn rally() -> spindle_spec::EssIr {
        spindle_spec::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rally/ess"))
            .expect("rally compiles")
            .ir
    }

    /// The type rally's `tick` declares for its host context field `match_id`.
    fn match_id_type(ir: &spindle_spec::EssIr) -> ResolvedTypeRef {
        ir.bindings()
            .values()
            .find(|binding| binding.name.as_str() == "tick")
            .and_then(|binding| binding.cause.periodic())
            .and_then(|periodic| {
                periodic
                    .context
                    .iter()
                    .find(|field| field.name == "match_id")
            })
            .map(|field| field.type_ref.clone())
            .expect("tick declares match_id")
    }

    /// story:periodic-bindings-in-run, D1 and D2: the setting gives `tick` its context; an empty
    /// value or none names the binding, the field and the variable.
    #[test]
    fn a_context_is_read_from_settings() {
        let ir = rally();
        let given = contexts(&ir, |variable| {
            (variable == VARIABLE).then(|| "m1".to_owned())
        });
        assert_eq!(given.len(), 1, "rally has one periodic binding: {given:?}");
        let (binding, context) = &given[0];
        assert_eq!(binding, "tick");
        let context = context.as_ref().expect("tick has its context");
        assert_eq!(json!(context), json!({"match_id": "m1"}));

        for lookup in [Some(String::new()), None] {
            let given = contexts(&ir, |_| lookup.clone());
            assert_eq!(given.len(), 1);
            let (binding, context) = &given[0];
            assert_eq!(binding, "tick");
            let missing = context.as_ref().expect_err("no value, no context");
            assert_eq!(missing.binding, "tick");
            assert_eq!(
                missing.fields,
                [Unset {
                    field: "match_id".to_owned(),
                    variable: VARIABLE.to_owned(),
                    unparsed: None,
                }]
            );
            let line = missing.to_string();
            for named in ["tick", "match_id", VARIABLE] {
                assert!(line.contains(named), "{line:?} names {named}");
            }
        }
    }

    /// D1: a newtype of `String` resolves to `String`, and takes the value as given.
    #[test]
    fn a_newtype_of_string_takes_the_value_as_given() {
        let ir = rally();
        let match_id = match_id_type(&ir);
        assert!(
            matches!(match_id, ResolvedTypeRef::Declared { .. }),
            "match_id is the declared rally.table.MatchId: {match_id:?}"
        );
        assert_eq!(
            field_value(&ir, &match_id, "m1").expect("a MatchId"),
            json!("m1")
        );
    }

    /// D1: `String` takes the value as given, any other type parses it as JSON, and a value that
    /// does not parse names the parse.
    #[test]
    fn a_value_is_parsed_by_its_field_type() {
        let ir = rally();
        let string = ResolvedTypeRef::Primitive {
            name: Primitive::String,
        };
        let integer = ResolvedTypeRef::Primitive {
            name: Primitive::Integer,
        };
        assert_eq!(
            field_value(&ir, &string, "m1").expect("a String"),
            json!("m1")
        );
        assert_eq!(
            field_value(&ir, &integer, "3").expect("an Integer"),
            json!(3)
        );
        let error = field_value(&ir, &integer, "three").expect_err("three is no JSON");
        let said = format!("{error:#}");
        assert!(
            said.contains("does not parse as JSON") && said.contains("expected"),
            "{said:?} names the parse"
        );
    }

    /// D1 against every primitive of the IR: a value parses only where it is one of the field's
    /// type, and one that is not names the type. The match has no wildcard arm, so a primitive
    /// added to the IR does not build until it is given its values here.
    #[test]
    fn each_primitive_takes_only_its_values() {
        let ir = rally();
        for &primitive in Primitive::ALL {
            let (taken, refused): (&[&str], &[&str]) = match primitive {
                Primitive::String => (&["m1", "3", "true", "\"m1\"", "{}"], &[]),
                Primitive::Boolean => (&["true", "false"], &["1", "\"true\"", "yes", "{}"]),
                Primitive::Integer => (&["3", "-4", "3.0"], &["3.5", "\"3\"", "true", "{}"]),
                Primitive::Decimal => (&["3.5", "3"], &["\"3.5\"", "true", "{}", "3,5"]),
                Primitive::Binary64 => (&["3.5", "-0.0", "3"], &["\"3.5\"", "true", "{}"]),
                Primitive::Timestamp => (&["\"2026-02-01T00:00:00Z\""], &["3", "true", "{}"]),
                Primitive::Duration => (&["\"PT1S\""], &["1", "true", "{}"]),
                Primitive::Uuid => (
                    &["\"123e4567-e89b-42d3-a456-426614174000\""],
                    &["\"not-a-uuid\"", "3", "{}"],
                ),
                Primitive::Bytes => (&["\"aGk=\""], &["\"%%\"", "3", "{}"]),
                Primitive::Json => (&["{}", "3", "\"m1\"", "[true]"], &["not json", "{"]),
            };
            let type_ref = ResolvedTypeRef::Primitive { name: primitive };
            for raw in taken {
                assert!(
                    field_value(&ir, &type_ref, raw).is_ok(),
                    "{raw} is a {primitive}: {:?}",
                    field_value(&ir, &type_ref, raw)
                );
            }
            for raw in refused {
                let error = field_value(&ir, &type_ref, raw)
                    .expect_err(&format!("{raw} is no {primitive}"));
                let said = format!("{error:#}");
                assert!(
                    said.contains("does not parse as JSON")
                        || said.contains(&format!("is not a value of its type {primitive}")),
                    "{said:?} names the parse or the type"
                );
            }
        }
    }

    /// D1, D2: a value of the wrong type is a missing field, its line naming the field's type.
    #[test]
    fn a_value_of_another_type_is_named_with_the_type() {
        let ir = spindle_spec::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/adversary-w46-u1"),
        )
        .expect("the fixture compiles")
        .ir;
        let given = contexts(&ir, |variable| match variable {
            "SPINDLE_SETTING_HOST_CONTEXT_TAG" => Some("m1".to_owned()),
            "SPINDLE_SETTING_HOST_CONTEXT_COUNT" => Some("true".to_owned()),
            _ => None,
        });
        let missing = given[0].1.as_ref().expect_err("true is no Count");
        assert_eq!(missing.fields.len(), 1, "{missing:?}");
        assert_eq!(missing.fields[0].field, "count");
        let line = missing.to_string();
        for named in [
            "pulse",
            "count",
            "SPINDLE_SETTING_HOST_CONTEXT_COUNT",
            "beat.clock.Count",
        ] {
            assert!(line.contains(named), "{line:?} names {named}");
        }
    }

    /// D3: the wait is the smaller of the poll and the time to the next deadline, and zero once
    /// the deadline has passed.
    #[test]
    fn the_wait_ends_at_the_next_deadline() {
        let now = Instant::now();
        let poll = Duration::from_millis(50);
        assert_eq!(wait(None, now, poll), poll);
        assert_eq!(wait(Some(now + Duration::from_secs(1)), now, poll), poll);
        assert_eq!(
            wait(Some(now + Duration::from_millis(20)), now, poll),
            Duration::from_millis(20)
        );
        assert_eq!(wait(Some(now), now, poll), Duration::ZERO);
        assert_eq!(
            wait(Some(now), now + Duration::from_millis(5), poll),
            Duration::ZERO
        );
    }

    /// D5: only a wall-clock run starts its bindings.
    #[test]
    fn only_a_wall_clock_run_starts_bindings() {
        assert!(starts_bindings(Mode::of(false, false, false, false)));
        assert!(starts_bindings(Mode::of(true, false, false, false)));
        assert_eq!(Mode::of(false, false, false, false), Mode::Served);
        assert_eq!(Mode::of(true, false, false, false), Mode::Component);
        for (mode, named) in [
            (Mode::of(false, true, false, false), Mode::Stdin),
            (Mode::of(false, false, true, false), Mode::Scenario),
            (Mode::of(false, false, false, true), Mode::Clock),
        ] {
            assert_eq!(mode, named);
            assert!(!starts_bindings(mode), "{mode:?} starts no binding");
        }
    }

    /// Adversary cases of wave 46 U1 (story:periodic-bindings-in-run, D1, D2, D3) on the fixture
    /// `tests/fixtures/adversary-w46-u1`: one periodic binding `pulse` whose host context holds
    /// `tag` (a newtype of a newtype of `String`) and `count` (a newtype of `Integer`).
    mod adversary_w46_u1 {
        use std::path::Path;
        use std::time::{Duration, Instant};

        use ess_compiler::ir::ResolvedTypeRef;
        use serde_json::json;

        use super::super::{Unset, contexts, field_value, wait};

        const TAG: &str = "SPINDLE_SETTING_HOST_CONTEXT_TAG";
        const COUNT: &str = "SPINDLE_SETTING_HOST_CONTEXT_COUNT";

        fn fixture() -> spindle_spec::EssIr {
            spindle_spec::load(
                &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/adversary-w46-u1"),
            )
            .expect("the fixture compiles")
            .ir
        }

        /// The type `pulse` declares for its host context field `field`.
        fn field_type(ir: &spindle_spec::EssIr, field: &str) -> ResolvedTypeRef {
            ir.bindings()
                .values()
                .find(|binding| binding.name.as_str() == "pulse")
                .and_then(|binding| binding.cause.periodic())
                .and_then(|periodic| periodic.context.iter().find(|f| f.name == field))
                .map(|f| f.type_ref.clone())
                .unwrap_or_else(|| panic!("pulse declares {field}"))
        }

        /// D1: a chain of newtypes resolves to `String`, which takes the value as given, a JSON
        /// text included.
        #[test]
        fn adversary_a_chain_of_newtypes_of_string_takes_the_value_as_given() {
            let ir = fixture();
            let tag = field_type(&ir, "tag");
            assert_eq!(field_value(&ir, &tag, "m1").expect("a Tag"), json!("m1"));
            assert_eq!(
                field_value(&ir, &tag, "\"m1\"").expect("a Tag"),
                json!("\"m1\"")
            );
            assert_eq!(field_value(&ir, &tag, "3").expect("a Tag"), json!("3"));
        }

        /// D1: a newtype of `Integer` parses the value as JSON; text that is no JSON names the
        /// parse.
        #[test]
        fn adversary_a_newtype_of_integer_parses_the_value() {
            let ir = fixture();
            let count = field_type(&ir, "count");
            assert_eq!(field_value(&ir, &count, "3").expect("a Count"), json!(3));
            assert!(
                field_value(&ir, &count, "three").is_err(),
                "three is no Count"
            );
        }

        /// D1: "a field's type resolves ... to its base type", "any other base type parses it as
        /// JSON", "a value that does not parse is treated as D2's missing field". A value that is
        /// JSON but not of the field's type (`true`, `"3"`, `3.5` for a newtype of `Integer`) does
        /// not parse by that type; taken, it reaches `Host::start` (which checks presence only)
        /// and every tick then invokes `Pulse` with an input of the wrong type.
        #[test]
        fn adversary_a_value_not_of_the_field_type_does_not_parse() {
            let ir = fixture();
            let count = field_type(&ir, "count");
            for raw in ["true", "\"3\"", "3.5", "{}"] {
                let parsed = field_value(&ir, &count, raw);
                assert!(
                    parsed.is_err(),
                    "{raw} is no beat.clock.Count (a newtype of Integer), yet field_value \
                     answered {parsed:?}"
                );
            }
        }

        /// D2: "a periodic binding with a field that has no setting is not started. One line on
        /// stderr names the binding, the field and the variable": with neither setting, what
        /// `contexts` answers for `pulse` names each field without a value and its variable, not
        /// only the first.
        #[test]
        fn adversary_each_field_without_a_setting_is_named() {
            let ir = fixture();
            let given = contexts(&ir, |_| None);
            assert_eq!(given.len(), 1, "one periodic binding: {given:?}");
            let (binding, context) = &given[0];
            assert_eq!(binding, "pulse");
            let missing = context.as_ref().expect_err("no setting, no context");
            let said = missing.to_string();
            for (field, variable) in [("tag", TAG), ("count", COUNT)] {
                assert!(
                    said.contains(variable),
                    "{field} has no setting either, yet the line names only {:?}: {said:?}",
                    missing.fields
                );
            }
        }

        /// D1, D2: one field given, the other not: the context is missing the other, by name.
        #[test]
        fn adversary_the_field_without_a_setting_is_the_one_named() {
            let ir = fixture();
            let given = contexts(&ir, |variable| (variable == TAG).then(|| "m1".to_owned()));
            let missing = given[0].1.as_ref().expect_err("count has no setting");
            assert_eq!(
                missing.fields,
                [Unset {
                    field: "count".to_owned(),
                    variable: COUNT.to_owned(),
                    unparsed: None,
                }]
            );
            let given = contexts(&ir, |variable| match variable {
                TAG => Some("m1".to_owned()),
                COUNT => Some("4".to_owned()),
                _ => None,
            });
            let context = given[0].1.as_ref().expect("both given");
            assert_eq!(json!(context), json!({"tag": "m1", "count": 4}));
        }

        /// D3: `wait` at the poll's own length, just past it, and long after the deadline.
        #[test]
        fn adversary_the_wait_at_its_bounds() {
            let now = Instant::now();
            let poll = Duration::from_millis(50);
            assert_eq!(wait(Some(now + poll), now, poll), poll);
            assert_eq!(
                wait(Some(now + poll + Duration::from_nanos(1)), now, poll),
                poll
            );
            assert_eq!(
                wait(Some(now + poll - Duration::from_nanos(1)), now, poll),
                poll - Duration::from_nanos(1)
            );
            assert_eq!(
                wait(Some(now), now + Duration::from_secs(3600), poll),
                Duration::ZERO
            );
            assert_eq!(wait(Some(now), now, Duration::ZERO), Duration::ZERO);
        }
    }
}
