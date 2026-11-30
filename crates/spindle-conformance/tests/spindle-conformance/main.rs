//! The integration tests of `spindle-conformance`, one module per former `tests/*.rs` file, linked into
//! one test binary (`story:one-test-binary-per-crate`). Test names are unchanged under their
//! module path.

mod absent_view_fields;
mod adversary_caller;
mod adversary_conform;
mod adversary_conversions;
mod adversary_deletes;
mod adversary_establish;
mod adversary_grants;
mod adversary_refusal;
mod adversary_retry;
mod adversary_w17_conformance;
mod adversary_w29_u1;
mod adversary_w29_u2;
mod adversary_w29_u3;
mod adversary_w30_u2;
mod adversary_w30_u5;
mod adversary_w32_u2;
mod adversary_w50_u2;
mod aggregates;
mod await_system_steps;
mod before_row_and_reference_lists;
mod computed;
mod conversions;
mod escalation;
mod establish;
mod explore;
mod fixture;
mod forcing;
mod gate;
mod grants;
mod held_null;
mod input_list_quantifier;
#[path = "../support/once.rs"]
#[allow(dead_code)]
mod once_per_run;
mod payload_conversions;
mod refusal;
mod retry;
#[path = "../support/suite.rs"]
#[allow(dead_code)]
mod suite_fixture;
mod supplied;
mod view_paging;
