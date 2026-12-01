//! An `[http.<name>]` call's own bounds (`story:test-step-headroom`, D2): the longest pause
//! between two posts of one event is the call's `backoff_cap_ms`, 5000 where the table names none.

use spindle_capability::{BACKOFF_CAP_MS, Environment, EnvironmentError, MAX_BACKOFF_CAP_MS};

/// A document whose `[egress]` posts one event to the call `hook`, the table ending in `rest`.
fn document(rest: &str) -> String {
    format!(
        "format = \"spindle-environment/1\"\nname = \"test\"\nos = \"linux\"\narch = \"x86_64\"\n\n\
         [provides]\n\"store.durable\" = [\"sqlite\"]\n\n[egress]\n\"relay.source.Pulsed\" = \
         \"hook\"\n\n[http.hook]\nmethod = \"POST\"\nurl = \"http://127.0.0.1:1/events\"\n\
         timeout_ms = 1000\n{rest}"
    )
}

#[test]
fn an_http_call_backs_off_at_most_five_seconds_by_default() {
    assert_eq!(BACKOFF_CAP_MS, 5000);
    let environment = Environment::parse(&document("")).expect("a call without a cap");
    assert_eq!(environment.http["hook"].backoff_cap_ms, 5000);
    let written = toml::to_string(&environment).expect("the document writes");
    assert!(
        !written.contains("backoff_cap_ms"),
        "a call at the default writes no cap: {written}"
    );

    let short = Environment::parse(&document("backoff_cap_ms = 300\n")).expect("a short cap");
    assert_eq!(short.http["hook"].backoff_cap_ms, 300);
    let longest = Environment::parse(&document(&format!(
        "backoff_cap_ms = {MAX_BACKOFF_CAP_MS}\n"
    )))
    .expect("the longest cap");
    assert_eq!(longest.http["hook"].backoff_cap_ms, MAX_BACKOFF_CAP_MS);

    for outside in [0, MAX_BACKOFF_CAP_MS + 1] {
        let refused = Environment::parse(&document(&format!("backoff_cap_ms = {outside}\n")));
        assert!(
            matches!(
                &refused,
                Err(EnvironmentError::HttpBackoffCap { name, backoff_cap_ms })
                    if name == "hook" && *backoff_cap_ms == outside
            ),
            "{outside}: {refused:?}"
        );
        let message = refused.expect_err("refused").to_string();
        assert!(
            message.contains("[http.hook] backoff_cap_ms"),
            "the refusal names the field: {message}"
        );
    }
}
