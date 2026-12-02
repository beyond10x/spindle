//! The one test binary of `spindle-kpi`: each case on a temporary git repository under
//! `CARGO_TARGET_TMPDIR` holding a stub lane schema, catalogue and baseline; no network.

mod adversary;
mod adversary_w51_u2;
mod adversary_w52_u1;
mod adversary_w53_u2;
mod adversary_w54_u2;
mod check;
mod empty;
mod measure;
mod not_held;
mod record;
mod support;
mod take;
mod writers;
