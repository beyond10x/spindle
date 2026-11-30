//! The integration tests of `spindle-capability`, one module per former `tests/*.rs` file, linked into
//! one test binary (`story:one-test-binary-per-crate`). Test names are unchanged under their
//! module path.

mod admission;
mod adversary_generated;
mod egress;
mod environment;
mod error_fields;
mod generated;
mod mint;
