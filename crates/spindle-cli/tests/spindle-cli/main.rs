//! The integration tests of `spindle-cli`, one module per former `tests/*.rs` file, linked into
//! one test binary (`story:one-test-binary-per-crate`). Test names are unchanged under their
//! module path.

mod absent_optional_guard;
mod admit;
mod adversary2_console_paths;
mod adversary2_http_cause;
mod adversary_binding_where;
mod adversary_caller;
mod adversary_console;
mod adversary_control;
mod adversary_delete;
mod adversary_external_answers;
mod adversary_fixed_caller;
mod adversary_form_query;
mod adversary_http_cause;
mod adversary_ingress;
mod adversary_outcome_bodies;
mod adversary_outcome_scoped_refusal;
mod adversary_postgres;
mod adversary_processes;
mod adversary_processes2;
mod adversary_prometheus;
mod adversary_replay;
mod adversary_responses;
mod adversary_served_decisions;
mod adversary_state_move;
mod adversary_topology;
mod adversary_topology_emitted;
mod adversary_trusted_caller;
mod adversary_unserved;
mod adversary_unserved_base;
mod adversary_view_list_parameter;
mod adversary_w17_conform;
mod adversary_w21_state_lock;
mod adversary_w25_mint;
mod adversary_w25_mint_r2;
mod adversary_w26_u3;
mod adversary_w26_u4;
mod adversary_w27_u1;
mod adversary_w27_u3;
mod adversary_w28_u1;
mod adversary_w28_u2;
mod adversary_w28_u6;
mod adversary_w28_u7;
mod adversary_w29_u1;
mod adversary_w30_u12;
mod adversary_w30_u5;
mod adversary_w30_u9;
mod adversary_w31_u3;
mod adversary_w31_u4;
mod adversary_w31_u5;
mod adversary_w31_u6;
mod adversary_w31_u7;
mod adversary_w32_u2;
mod adversary_w32_u3;
mod adversary_w33_u4;
mod adversary_w35_u1;
mod adversary_w36_u2;
mod adversary_w39_u1;
mod adversary_w42_u1;
mod adversary_w44_u1;
mod adversary_w45_u2;
mod adversary_w46_u1;
mod adversary_w46_u2;
mod adversary_w48_u1;
mod adversary_w48_u2;
mod adversary_w49_u1;
mod adversary_w49_u2;
mod adversary_w49_u4;
mod adversary_w50_u1;
mod adversary_w55_u1;
mod adversary_w56_u1;
mod adversary_w56_u2;
mod adversary_w57_u1;
mod adversary_w59_u1;
mod adversary_w60_u1;
mod adversary_w61_u1;
mod adversary_world;
mod adversary_world_spec;
mod binding_shapes;
mod binding_where;
mod caller;
mod caller_token;
mod clock_and_mint;
mod cloudspec_environment;
mod cloudspec_events;
mod component_observe;
mod concurrent_reads;
mod conform;
mod console;
mod console_off;
mod console_pages;
mod database_grant_lock;
mod dead_letters;
mod decisions;
mod deletes;
mod deploy;
mod egress;
mod error_object_bodies;
mod escalation;
mod fixed_caller;
mod fixed_callers;
mod form_query;
mod format_range;
mod front;
mod http_cause;
mod ingress;
mod json_logs;
mod listener_limits;
mod listener_tls;
mod map_input_guard;
mod metrics;
mod mint;
mod observe;
mod observe_panel;
#[path = "../../../spindle-conformance/tests/support/once.rs"]
#[allow(dead_code)]
mod once_per_run;
mod otlp_export;
mod outcome_bodies;
mod outcome_scoped_refusal;
mod periodic_bindings;
mod play;
mod postgres;
mod processes;
mod rally_page;
mod rejected_line;
mod replay;
mod request_spans;
mod response_source;
mod responses;
mod route_precedence;
mod run;
mod run_component;
mod scenario_reads;
mod seed;
mod served_decisions;
mod served_operations;
mod served_world;
mod spec_change;
mod split_causes;
mod split_restart;
mod split_view;
mod state_lock;
mod state_move;
mod stdin_bindings;
mod stdin_lines;
#[path = "../../../spindle-conformance/tests/support/suite.rs"]
#[allow(dead_code)]
mod suite_fixture;
mod tls_cause;
mod toolchain;
mod topology;
mod trace_nouns;
mod trusted_caller;
mod unserved;
mod view_field_filters;
mod view_list_parameter;

/// The PostgreSQL advisory lock a case holds while it runs `GRANT … ON DATABASE` or drops a role
/// granted on the database: each rewrites the one test database's row, and two at once fail with
/// "tuple concurrently updated" (`database_grant_lock` checks every test holds it).
const DATABASE_GRANT_LOCK: i64 = 5_312_021_917;

/// The statements that drop `role`, what it owns and what it was granted, in one transaction
/// under [`DATABASE_GRANT_LOCK`]: the drop revokes its grant on the database.
fn role_dropped(role: &str) -> String {
    format!(
        "SELECT pg_advisory_xact_lock({DATABASE_GRANT_LOCK}); DROP OWNED BY {role}; DROP ROLE \
         {role}"
    )
}

/// `error` with the server's own words: its message, SQLSTATE, detail and hint where the server
/// answered, which tokio_postgres's `Display` hides behind "db error".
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

/// The statement that leaves `role` only `SELECT` on the migration metadata of every component
/// in `schema` (`<prefix>_schema_version`, `<prefix>_projection_registry`,
/// `<prefix>_settlement_floor`): eventlog's hosted open refuses a role that can write them.
fn metadata_read_only(schema: &str, role: &str) -> String {
    format!(
        "DO $$ DECLARE t text; BEGIN FOR t IN SELECT format('%I.%I', schemaname, tablename) FROM \
         pg_tables WHERE schemaname = '{schema}' AND (tablename LIKE '%\\_schema\\_version' OR \
         tablename LIKE '%\\_projection\\_registry' OR tablename LIKE '%\\_settlement\\_floor') \
         LOOP EXECUTE 'REVOKE INSERT, UPDATE, DELETE, TRUNCATE ON ' || t || ' FROM {role}'; END \
         LOOP; END $$"
    )
}
