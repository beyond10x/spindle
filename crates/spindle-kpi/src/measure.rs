//! `measure`: readers of a test run's own reports, each recording its figures through
//! [`crate::record`] (`story:kpi-test-figures`), so no figure is read by a shell pipeline.
//!
//! - [`nextest`]: the run and skipped counts of a `cargo nextest list --message-format json`.
//! - [`junit`]: the slowest test of a cargo-nextest JUnit report.

pub mod junit;
pub mod nextest;
