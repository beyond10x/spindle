//! The integration tests of `spindle-control`, one module per former `tests/*.rs` file, linked into
//! one test binary (`story:one-test-binary-per-crate`). Test names are unchanged under their
//! module path.

mod adversary_control;
mod adversary_w36_u1;
mod adversary_w43_u1;
// Its one case lowers a descriptor limit on Linux; elsewhere its helpers would go unused.
#[cfg(target_os = "linux")]
mod adversary_w44_u1;
mod control;
mod deadline;
mod descriptors;
mod host_context;
mod unknown_component;
