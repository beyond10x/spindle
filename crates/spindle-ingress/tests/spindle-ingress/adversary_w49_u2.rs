//! Adversary, wave 49 unit 2 (`story:run-reads-cloudspec-environment`): the refusal of a caller
//! header that is no HTTP field name.
//!
//! `SurfaceError::Header`'s text picks its wording by whether the caller's header it holds is
//! empty, an empty header standing for "a surface that proves no caller" (`Surface::secret_header`
//! on such a surface). `Surface::proving_callers` refuses an empty caller header with the same
//! variant, so its text blames the proxy's secret header, `Spindle-Proxy-Secret`, which nobody
//! gave and which is a valid name, rather than the empty caller header that was refused.

use std::path::Path;

use spindle_ingress::{Surface, SurfaceError};

#[test]
fn an_empty_caller_header_is_refused_as_the_callers_header() {
    let ir =
        spindle_spec::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/grants"))
            .unwrap_or_else(|error| panic!("the grants fixture compiles: {error:?}"))
            .ir;
    let refused = match Surface::proving_callers(
        &ir,
        &["ledger".to_owned()],
        None,
        "",
        "proxy-secret-31d7",
    ) {
        Ok(_) => panic!("an empty caller header is refused"),
        Err(refused @ SurfaceError::Header { .. }) => refused,
        Err(other) => panic!("an empty caller header is a header refusal: {other}"),
    };
    let text = refused.to_string();
    assert!(
        !text.contains("for the proxy's secret"),
        "the refusal of an empty caller header blames the proxy's secret header \
         ({}), which was not given and is a field name: {text}",
        Surface::SECRET_HEADER
    );
    assert!(
        text.contains("caller"),
        "the refusal names the caller's header: {text}"
    );
}
