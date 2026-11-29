//! Admission per component: every component of the system is admitted on its own.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use ess_compiler::EssIr;
use spindle_capability::{Admission, Binding, Capability, Environment, Requirements};
use spindle_timer::Instant;

/// What each component was admitted with, by component name.
pub type Placements = BTreeMap<String, Vec<Binding>>;

/// An environment refused at least one component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The environment's name.
    pub environment: String,
    /// Every refused component, with every capability it lacks, in capability order.
    pub missing: BTreeMap<String, Vec<Capability>>,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "refused on {}: no implementation for", self.environment)?;
        for (component, missing) in &self.missing {
            let names = missing
                .iter()
                .map(Capability::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            write!(f, "\n  {component}: {names}")?;
        }
        Ok(())
    }
}

thread_local! {
    /// How many times [`admit`] or [`admit_timed`] ran on this thread.
    static ADMISSIONS: Cell<u64> = const { Cell::new(0) };
}

/// What `run` returns, and how many times [`admit`] ran on this thread while it ran: the work a
/// test bounds where a wall-clock bound would depend on the machine.
#[doc(hidden)]
pub fn admissions<R>(run: impl FnOnce() -> R) -> (R, u64) {
    let before = ADMISSIONS.with(Cell::get);
    let result = run();
    (result, ADMISSIONS.with(Cell::get) - before)
}

/// Admits every component of `ir` against `environment`, each with the capabilities it needs
/// when it runs on its own ([`spindle_capability::derive`] with the component).
///
/// # Errors
/// A [`Refusal`] naming every component the environment cannot run and everything each lacks.
pub fn admit(ir: &EssIr, environment: &Environment) -> Result<Placements, Refusal> {
    admitting(ir, environment, false).map(|(placements, _)| placements)
}

/// [`admit`], with how long each placed component's admission took (its requirements derived
/// and matched against `environment`), by component name: the durations a host opened through
/// [`crate::Host::with_stores`] keeps ([`crate::Reader::admission_durations`]). Counted by
/// [`admissions`] as [`admit`] is.
///
/// # Errors
/// As [`admit`].
pub(crate) fn admit_timed(
    ir: &EssIr,
    environment: &Environment,
) -> Result<(Placements, BTreeMap<String, Duration>), Refusal> {
    admitting(ir, environment, true)
}

/// [`admit`], each placed component's admission timed where `timed`.
fn admitting(
    ir: &EssIr,
    environment: &Environment,
    timed: bool,
) -> Result<(Placements, BTreeMap<String, Duration>), Refusal> {
    admitting_with(
        ir,
        environment,
        timed,
        |ir, name| spindle_capability::derive(ir, Some(name)),
        spindle_capability::admit,
    )
}

/// [`admitting`], each component's requirements derived by `derive` and matched by `admit`: a
/// component's time spans both, from before `derive` to after `admit`. A test gives slow steps
/// to hold the span to that.
fn admitting_with(
    ir: &EssIr,
    environment: &Environment,
    timed: bool,
    derive: impl Fn(&EssIr, &str) -> Option<Requirements>,
    admit: impl Fn(&Requirements, &Environment) -> Admission,
) -> Result<(Placements, BTreeMap<String, Duration>), Refusal> {
    ADMISSIONS.with(|count| count.set(count.get() + 1));
    let mut placements = Placements::new();
    let mut durations = BTreeMap::new();
    let mut missing = BTreeMap::new();
    for component in ir.components().values() {
        let name = component.name.as_str();
        let started = timed.then(Instant::now);
        let Some(requirements) = derive(ir, name) else {
            continue;
        };
        match admit(&requirements, environment) {
            Admission::Admitted { bindings } => {
                placements.insert(name.to_owned(), bindings);
                if let Some(started) = started {
                    durations.insert(name.to_owned(), started.elapsed());
                }
            }
            Admission::Refused { missing: lacks } => {
                missing.insert(name.to_owned(), lacks);
            }
        }
    }
    if missing.is_empty() {
        Ok((placements, durations))
    } else {
        Err(Refusal {
            environment: environment.name.clone(),
            missing,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use spindle_capability::Environment;

    use super::admitting_with;

    /// How long each slow step of the case takes.
    const STEP: Duration = Duration::from_millis(20);

    /// story:admission-durations, round 2: a component's admission time spans deriving its
    /// requirements and matching them against the environment. With each step held for
    /// [`STEP`], the time is at least both; a timer started after `derive`, or read before
    /// `admit` ends, is shorter.
    #[test]
    fn an_admission_time_spans_the_derivation_and_the_match() {
        let ir = spindle_spec::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/notebooks"),
        )
        .expect("the notebooks fixture compiles")
        .ir;
        let environment = Environment::parse(concat!(
            "format = \"spindle-environment/1\"\n",
            "name = \"memory\"\n",
            "os = \"linux\"\n",
            "arch = \"x86_64\"\n",
            "\n",
            "[provides]\n",
            "\"store.durable\" = [\"memory\"]\n",
            "\"store.ephemeral\" = [\"memory\"]\n",
            "\"identity.mint\" = [\"uuid-v4\"]\n",
            "clock = [\"system\"]\n",
            "channel = [\"in-process\"]\n",
            "projection = [\"in-process\"]\n",
        ))
        .expect("the environment parses");
        let (placements, durations) = admitting_with(
            &ir,
            &environment,
            true,
            |ir, name| {
                std::thread::sleep(STEP);
                spindle_capability::derive(ir, Some(name))
            },
            |requirements, environment| {
                let admission = spindle_capability::admit(requirements, environment);
                std::thread::sleep(STEP);
                admission
            },
        )
        .unwrap_or_else(|refusal| panic!("the environment admits the notebooks: {refusal}"));
        assert_eq!(
            durations.keys().collect::<Vec<_>>(),
            placements.keys().collect::<Vec<_>>(),
            "one time per placed component"
        );
        for (component, took) in &durations {
            assert!(
                *took >= STEP * 2,
                "{component} took {took:?}, less than its derivation and its match"
            );
        }
    }
}
