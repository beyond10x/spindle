//! The integration tests of `spindle-control`, one module per former `tests/*.rs` file, linked into
//! one test binary (`story:one-test-binary-per-crate`). Test names are unchanged under their
//! module path.

mod adversary_control;
mod adversary_w36_u1;
mod adversary_w43_u1;
mod adversary_w44_u1;
mod control;
mod deadline;
mod unknown_component;
