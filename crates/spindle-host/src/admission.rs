//! Admission per component: every component of the system is admitted on its own.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use ess_compiler::EssIr;
use spindle_capability::{Admission, Binding, Capability, Environment};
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
    ADMISSIONS.with(|count| count.set(count.get() + 1));
    let mut placements = Placements::new();
    let mut durations = BTreeMap::new();
    let mut missing = BTreeMap::new();
    for component in ir.components().values() {
        let name = component.name.as_str();
        let started = timed.then(Instant::now);
        let Some(requirements) = spindle_capability::derive(ir, Some(name)) else {
            continue;
        };
        match spindle_capability::admit(&requirements, environment) {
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
