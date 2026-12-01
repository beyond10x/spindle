//! The integration tests of `spindle-kernel`, one module per former `tests/*.rs` file, linked into
//! one test binary (`story:one-test-binary-per-crate`). Test names are unchanged under their
//! module path.

mod rally_cases;

mod absent_optional;
mod absent_optional_guard;
mod absent_row_field;
#[cfg(feature = "sqlite")]
mod adversary;
mod adversary_admission;
mod adversary_admission_checked;
#[cfg(feature = "sqlite")]
mod adversary_append;
mod adversary_boolean;
mod adversary_bytes;
// `adversary_counts` moved to the unit tests of `src/sqlite.rs`, held in calls of the event
// store instead of time (story:ci-tests-deterministic).
mod adversary_creation_unknown;
#[cfg(feature = "sqlite")]
mod adversary_deletes;
mod adversary_environment;
mod adversary_existing_instance;
mod adversary_expressions;
mod adversary_generated;
mod adversary_guard_now;
mod adversary_launch_admission;
mod adversary_launch_refused;
mod adversary_look_ahead;
mod adversary_mint_text;
mod adversary_placement;
#[cfg(feature = "postgres")]
mod adversary_postgres;
#[cfg(all(feature = "postgres", feature = "sqlite"))]
mod adversary_postgres_named;
#[cfg(feature = "postgres")]
mod adversary_postgres_scan;
mod adversary_rally;
mod adversary_re_key;
mod adversary_related_guards;
mod adversary_related_subject;
mod adversary_related_values;
mod adversary_responses;
mod adversary_row_set;
#[cfg(feature = "sqlite")]
mod adversary_scan_version;
#[cfg(feature = "sqlite")]
mod adversary_secondary_effects;
#[cfg(feature = "sqlite")]
mod adversary_set_outcomes;
#[cfg(all(feature = "postgres", feature = "sqlite"))]
mod adversary_state_move;
#[cfg(feature = "sqlite")]
mod adversary_store_contract;
mod adversary_structured_responses;
#[cfg(feature = "postgres")]
mod adversary_w21_store;
mod adversary_w25_guard;
mod adversary_w25_mint;
#[cfg(feature = "sqlite")]
mod adversary_w25_mint_r2;
#[cfg(feature = "sqlite")]
mod adversary_w26_u1;
mod adversary_w27_u4;
mod adversary_w27_u5;
#[cfg(feature = "sqlite")]
mod adversary_w28_u5;
#[cfg(feature = "sqlite")]
mod adversary_w30_u11;
mod adversary_w30_u3;
mod adversary_w30_u4;
mod adversary_w30_u6;
#[cfg(all(feature = "postgres", feature = "sqlite"))]
mod adversary_w31_u1;
#[cfg(feature = "sqlite")]
mod adversary_w31_u5;
#[cfg(all(feature = "postgres", feature = "sqlite"))]
mod adversary_w31_u8;
#[cfg(feature = "sqlite")]
mod adversary_w32_u3;
mod adversary_w32_u4;
#[cfg(feature = "sqlite")]
mod adversary_w33_u4;
#[cfg(feature = "postgres")]
mod adversary_w39_u3_postgres;
#[cfg(feature = "postgres")]
mod adversary_w40_u1_postgres;
mod adversary_w49_u5;
#[cfg(feature = "postgres")]
mod adversary_w56_u2;
#[cfg(feature = "sqlite")]
mod affects_each;
mod before_row;
mod caller;
mod creation_takes_unknown_row;
mod decimal_identity;
mod decimal_text;
#[cfg(feature = "sqlite")]
mod deletes;
#[cfg(feature = "sqlite")]
mod deployment;
mod error_fields;
mod existing_instance;
mod expressions;
#[cfg(feature = "sqlite")]
mod fit;
mod generated;
mod guard_reads_now;
mod guards;
#[cfg(feature = "sqlite")]
mod held_null;
mod integer_identity;
mod list_append;
#[cfg(feature = "sqlite")]
mod log_streams;
mod map_input_guard;
mod mint;
#[path = "../../../spindle-conformance/tests/support/once.rs"]
#[allow(dead_code)]
mod once_per_run;
mod placement;
#[cfg(feature = "postgres")]
mod postgres;
#[cfg(feature = "postgres")]
mod postgres_reads;
#[cfg(all(unix, feature = "sqlite"))]
mod private_state;
mod provides;
mod rally;
#[cfg(feature = "sqlite")]
mod re_key;
mod reference_list;
mod related_chain_values;
mod related_guards;
mod related_rows_quantifier;
mod related_subject_values;
mod related_values;
mod response_source;
mod responses;
#[cfg(feature = "sqlite")]
mod resting_rows;
mod review_undecidable_disclosure;
mod row_set_guards;
#[cfg(feature = "sqlite")]
mod scan;
#[cfg(feature = "sqlite")]
mod secondary_effects;
#[cfg(feature = "sqlite")]
mod set_outcomes;
#[cfg(feature = "sqlite")]
mod state_change;
#[cfg(all(feature = "postgres", feature = "sqlite"))]
mod state_move;
#[cfg(feature = "sqlite")]
mod store_contract;
mod structured_responses;
mod unsupported;
mod upsert_creation_related_refusal;
#[cfg(feature = "sqlite")]
mod where_selected_values;

/// `error` with the server's own words: its message, SQLSTATE, detail and hint where the server
/// answered, which tokio_postgres's `Display` hides behind "db error".
#[cfg(feature = "postgres")]
fn server_error(error: &tokio_postgres::Error) -> String {
    match error.as_db_error() {
        Some(answered) => format!(
            "{error}: {} (SQLSTATE {}){}{}",
            answered.message(),
            answered.code().code(),
            answered
                .detail()
                .map(|detail| format!("; detail: {detail}"))
                .unwrap_or_default(),
            answered
                .hint()
                .map(|hint| format!("; hint: {hint}"))
                .unwrap_or_default(),
        ),
        None => format!("{error:?}"),
    }
}
