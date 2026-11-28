//! Embeds the observe panel, `ui/dist-panel/panel.html` as `pnpm build:panel` writes it, into
//! `b10x-spindle`.
//!
//! `$OUT_DIR/panel.rs` holds `PANEL`, the page as one `&'static str`, or `None` without it: the
//! build goes on, and `run --observe` then answers `GET /__spindle/ui` with 503, naming the page
//! (`task build` and `task check` build `ui/` before cargo).
//!
//! `SPINDLE_TARGET` is the target triple the binary is built for, cargo's `TARGET`: the release
//! archive `toolchain install` fetches is the one named for it.

use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let target = std::env::var("TARGET").expect("cargo sets it");
    println!("cargo:rustc-env=SPINDLE_TARGET={target}");
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let page = manifest.join("../../ui/dist-panel/panel.html");
    println!("cargo:rerun-if-changed={}", watched(&page).display());
    let panel = if page.is_file() {
        let absolute = fs::canonicalize(&page).expect("the page exists");
        format!(
            "pub(crate) static PANEL: Option<&str> = Some(include_str!({:?}));\n",
            absolute.to_string_lossy()
        )
    } else {
        println!(
            "cargo:warning=ui/dist-panel/panel.html is missing: run --observe serves no panel; build ui/ first (task check:ui)"
        );
        "pub(crate) static PANEL: Option<&str> = None;\n".to_owned()
    };
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets it"));
    fs::write(out.join("panel.rs"), panel).expect("writing panel.rs");
}

/// What cargo watches for `path`: `path` itself, or while it is missing its nearest existing
/// parent (`ui/dist-panel/` or `ui/`), whose change a later build of `path` is. Cargo reruns a
/// build script on every build while a path it watches is missing, and with it compiles the
/// crate again.
fn watched(path: &Path) -> &Path {
    path.ancestors()
        .find(|ancestor| ancestor.exists())
        .unwrap_or(path)
}
