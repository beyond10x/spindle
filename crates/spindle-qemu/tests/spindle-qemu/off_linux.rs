//! Off Linux the QEMU launcher and the guest init refuse by name (`story:macos-host-builds`).
//! On every host, Linux included, the probe binary keeps its product defaults
//! (`story:test-step-headroom`): it runs no VM.

#[cfg(not(target_os = "linux"))]
use std::io::ErrorKind;
#[cfg(not(target_os = "linux"))]
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::process::Command;

#[cfg(not(target_os = "linux"))]
use spindle_qemu::{
    Artifact, LINUX_ONLY, LaunchError, LaunchPlan, Network, QemuLauncher, Resources,
};

/// `story:test-step-headroom` (D2): how long `serve` waits for its reply to be acknowledged and
/// `call` for its end of stream is `--linger`, 5 s unless given, as in a guest.
#[test]
fn the_probe_lingers_five_seconds_by_default() {
    for subcommand in ["serve", "call"] {
        let output = Command::new(env!("CARGO_BIN_EXE_spindle-qemu-probe"))
            .args([subcommand, "--help"])
            .output()
            .expect("the probe runs");
        assert!(output.status.success(), "{output:?}");
        let help = String::from_utf8_lossy(&output.stdout);
        let linger = help
            .lines()
            .find(|line| line.trim_start().starts_with("--linger <SECONDS>"))
            .unwrap_or_else(|| panic!("{subcommand} takes --linger <SECONDS>: {help}"));
        assert!(
            linger.contains("[default: 5]"),
            "{subcommand} lingers 5 s by default: {linger}"
        );
    }
}

#[cfg(not(target_os = "linux"))]
#[test]
fn a_launch_is_refused_as_unsupported_at_its_first_spawn() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a directory");
    let initramfs = dir.path().join("guest.cpio");
    std::fs::write(&initramfs, b"").expect("an initramfs");
    let plan = LaunchPlan {
        instance_id: "off-linux-0".to_owned(),
        component: "rally-table".to_owned(),
        settings: Vec::new(),
        artifact: Artifact::Guest {
            kernel: dir.path().join("vmlinuz"),
            initramfs,
            cmdline: "-- /bin/true".to_owned(),
        },
        request: Resources {
            vcpus: 1,
            memory_mib: 256,
            disk_mib: 0,
        },
        listen: SocketAddr::from(([10, 77, 0, 2], 7000)),
        peers: Vec::new(),
    };
    let network = Network::multicast(SocketAddrV4::new(Ipv4Addr::new(239, 255, 77, 1), 7001), 24);
    let mut launcher = QemuLauncher::new(dir.path().join("work"), network);
    let launched = launcher.launch(&plan);
    match launched {
        Err(LaunchError::Io { source, .. }) => {
            assert_eq!(source.kind(), ErrorKind::Unsupported, "{source}");
            assert_eq!(source.to_string(), LINUX_ONLY);
        }
        Err(other) => panic!("refused, but not as unsupported: {other}"),
        Ok(_) => panic!("a QEMU microVM was launched off Linux"),
    }
}

#[cfg(not(target_os = "linux"))]
#[test]
fn the_guest_init_exits_with_status_2() {
    let output = Command::new(env!("CARGO_BIN_EXE_spindle-qemu-init"))
        .output()
        .expect("the guest init runs");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("Linux guest only"),
        "{output:?}"
    );
}
