//! The static guest binaries: `b10x-spindle`, this crate's init and its probe, built for
//! `x86_64-unknown-linux-musl` by `task vm:guest-binaries` (the first step of `task check:vm`)
//! and looked up here. The lookup does not check that a binary is current: a VM run outside
//! `task check:vm` runs `task vm:guest-binaries` first, or it boots whatever an earlier build left.

use std::path::{Path, PathBuf};

/// The Rust target every guest binary is built for.
pub const GUEST_TARGET: &str = "x86_64-unknown-linux-musl";

/// The environment variable naming the directory of the static guest binaries. `task check:vm`
/// sets it, over any value of the caller, to where its build put them.
pub const GUEST_BIN_DIR: &str = "SPINDLE_GUEST_BIN_DIR";

/// Guest binaries that are not where they were looked up.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "{} {} missing: `task check:vm` builds the guest binaries (`cargo build --locked --release \
     --target {GUEST_TARGET}`) and sets {GUEST_BIN_DIR} to where they are; a VM run outside it \
     runs `task vm:guest-binaries` first, as the lookup does not check that they are current",
    .paths.iter().map(|path| path.display().to_string()).collect::<Vec<_>>().join(", "),
    if .paths.len() == 1 { "is" } else { "are" }
)]
pub struct MissingBinaries {
    /// Each path where a binary was expected and none is.
    pub paths: Vec<PathBuf>,
}

/// Paths of the static guest binaries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticBinaries {
    /// `spindle-qemu-init`, the guest's `/init`.
    pub init: PathBuf,
    /// `b10x-spindle`.
    pub spindle: PathBuf,
    /// `spindle-qemu-probe`, a network and resource probe for guests.
    pub probe: PathBuf,
}

impl StaticBinaries {
    /// The guest binaries in [`GUEST_BIN_DIR`], or, when it is unset, in the release
    /// [`GUEST_TARGET`] directory of the workspace at `workspace`. Builds nothing, and does not
    /// check that the binaries are current with the tree.
    pub fn locate(workspace: &Path) -> Result<Self, MissingBinaries> {
        let dir = std::env::var_os(GUEST_BIN_DIR)
            .map(PathBuf::from)
            .unwrap_or_else(|| workspace.join("target").join(GUEST_TARGET).join("release"));
        Self::in_dir(&dir)
    }

    /// The guest binaries in `dir`. Builds nothing.
    pub fn in_dir(dir: &Path) -> Result<Self, MissingBinaries> {
        let binaries = Self {
            init: dir.join("spindle-qemu-init"),
            spindle: dir.join("b10x-spindle"),
            probe: dir.join("spindle-qemu-probe"),
        };
        let paths: Vec<PathBuf> = [&binaries.init, &binaries.spindle, &binaries.probe]
            .into_iter()
            .filter(|path| !path.is_file())
            .cloned()
            .collect();
        if paths.is_empty() {
            Ok(binaries)
        } else {
            Err(MissingBinaries { paths })
        }
    }
}
