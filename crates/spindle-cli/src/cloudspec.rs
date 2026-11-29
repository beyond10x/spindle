//! The `CLOUDSPEC_ESS_*` variables cloudspec's generated Kubernetes manifests set, as `run` reads
//! those that map to no flag (`story:run-reads-cloudspec-environment`, D2): the proxy's secret
//! (`CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN`), the retired single-header variable, and every set
//! variable `run` does not act on, named in one stderr line. The four that map to a flag
//! (`<SPEC>`, `--port`, `--trusted-caller-header`, `--trusted-caller-secret-header`) clap reads
//! (`spindle_cli::cli`), and a flag given wins.

use std::collections::BTreeSet;
use std::ffi::OsString;

use anyhow::{Result, bail};

/// The prefix of every variable cloudspec sets for the runtime.
const PREFIX: &str = "CLOUDSPEC_ESS_";

/// The proxy's secret itself, in place of `--trusted-caller-secret <FILE>`.
pub(crate) const TOKEN: &str = "CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN";

/// The header carrying the caller's JSON, read by clap as `--trusted-caller-header`.
pub(crate) const CALLER_HEADER: &str = "CLOUDSPEC_ESS_CALLER_HEADER";

/// The single header of cloudspec's earlier trusted caller, carrying a secret and no caller: not
/// read.
pub(crate) const SINGLE_HEADER: &str = "CLOUDSPEC_ESS_TRUSTED_CALLER_HEADER";

/// The variables `run` acts on: the four clap reads as the defaults of flags, and the token.
const ACTED_ON: [&str; 5] = [
    "CLOUDSPEC_ESS_SYSTEM_DIR",
    "CLOUDSPEC_ESS_PORT",
    CALLER_HEADER,
    "CLOUDSPEC_ESS_SECRET_HEADER",
    TOKEN,
];

/// What `run` read of the `CLOUDSPEC_ESS_*` variables clap does not read. No value but the
/// token's is held.
#[derive(Debug, Default)]
pub(crate) struct Variables {
    /// [`TOKEN`], where set, empty included.
    token: Option<OsString>,
    /// Whether [`SINGLE_HEADER`] is set.
    single_header: bool,
    /// Every other set `CLOUDSPEC_ESS_*` variable `run` does not act on, by name.
    unacted: BTreeSet<String>,
}

impl Variables {
    /// The variables of this process's environment.
    pub(crate) fn read() -> Self {
        Self::of(std::env::vars_os())
    }

    /// The variables of `environment`, each a name and its value.
    fn of(environment: impl IntoIterator<Item = (OsString, OsString)>) -> Self {
        let mut variables = Self::default();
        for (name, value) in environment {
            let name = name.to_string_lossy();
            if !name.starts_with(PREFIX) {
                continue;
            }
            if name == TOKEN {
                variables.token = Some(value);
            } else if name == SINGLE_HEADER {
                variables.single_header = true;
            } else if !ACTED_ON.contains(&name.as_ref()) {
                variables.unacted.insert(name.into_owned());
            }
        }
        variables
    }

    /// Whether [`TOKEN`] is set.
    pub(crate) fn token_set(&self) -> bool {
        self.token.is_some()
    }

    /// The token as the proxy's secret, checked as `--trusted-caller-secret`'s file is
    /// ([`crate::serve::secret`]); `None` where it is not set.
    ///
    /// # Errors
    /// A token that is not UTF-8, is empty once one trailing newline is dropped, or holds a byte
    /// that is no visible ASCII character; the message names [`TOKEN`], never its value.
    pub(crate) fn token(&self) -> Option<Result<String>> {
        let token = self.token.as_ref()?;
        Some(match token.to_str() {
            Some(text) => crate::serve::secret(text, TOKEN),
            None => Err(anyhow::anyhow!(
                "{TOKEN} holds a byte that is no visible ASCII character, which no header carries"
            )),
        })
    }

    /// The line naming, sorted, each set variable `run` does not act on, [`SINGLE_HEADER`] among
    /// them where a caller header is given; `None` where there is none.
    ///
    /// # Errors
    /// [`SINGLE_HEADER`] set where no caller header is given (`caller_header` false): a proxy
    /// that sends one header proves no caller.
    pub(crate) fn unacted(&self, caller_header: bool) -> Result<Option<String>> {
        if self.single_header && !caller_header {
            bail!(
                "{SINGLE_HEADER} is set and no caller header is given: this run reads the \
                 caller's JSON from {CALLER_HEADER} (--trusted-caller-header) and the proxy's \
                 secret from {TOKEN}, and a proxy sending one header proves no caller"
            );
        }
        let mut named = self.unacted.clone();
        if self.single_header {
            named.insert(SINGLE_HEADER.to_owned());
        }
        if named.is_empty() {
            return Ok(None);
        }
        let names: Vec<&str> = named.iter().map(String::as_str).collect();
        Ok(Some(format!(
            "{} set; run does not act on {}: each is ignored",
            names.join(", "),
            if names.len() == 1 { "it" } else { "them" }
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(pairs: &[(&str, &str)]) -> Variables {
        Variables::of(
            pairs
                .iter()
                .map(|(name, value)| (OsString::from(name), OsString::from(value))),
        )
    }

    #[test]
    fn only_the_variables_run_does_not_act_on_are_named() {
        let variables = of(&[
            ("CLOUDSPEC_ESS_ZONE", "a"),
            ("CLOUDSPEC_ESS_PORT", "8080"),
            ("CLOUDSPEC_ESS_SYSTEM_DIR", "/etc"),
            (CALLER_HEADER, "X-Caller"),
            ("CLOUDSPEC_ESS_SECRET_HEADER", "X-Token"),
            (TOKEN, "t"),
            ("CLOUDSPEC_ESS_AREA", "b"),
            ("CLOUDSPEC_OTHER", "c"),
            ("HOME", "/home"),
        ]);
        assert_eq!(
            variables
                .unacted(false)
                .expect("no single header")
                .as_deref(),
            Some(
                "CLOUDSPEC_ESS_AREA, CLOUDSPEC_ESS_ZONE set; run does not act on them: each is ignored"
            )
        );
        assert!(variables.token_set());
    }

    #[test]
    fn the_single_header_needs_a_caller_header_and_is_then_named() {
        let variables = of(&[(SINGLE_HEADER, "X-Secret")]);
        assert!(variables.unacted(false).is_err());
        assert_eq!(
            variables.unacted(true).expect("a caller header").as_deref(),
            Some(
                "CLOUDSPEC_ESS_TRUSTED_CALLER_HEADER set; run does not act on it: each is ignored"
            )
        );
        assert_eq!(of(&[]).unacted(false).expect("nothing set"), None);
    }
}
