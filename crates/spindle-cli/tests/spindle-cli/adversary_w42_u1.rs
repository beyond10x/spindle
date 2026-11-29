//! Adversary cases of wave 42 unit U1 (`story:view-read-families`): what `play` prints under
//! its first frame, against what the getting-started page says it prints.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const CLEAR: &str = "\x1b[2J\x1b[H";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The names of the `<name> <count>` counter lines of `text`.
fn counter_names(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter_map(|line| line.split_once(' '))
        .filter(|(name, count)| {
            name.contains('.') && !count.is_empty() && count.bytes().all(|b| b.is_ascii_digit())
        })
        .map(|(name, _)| name.to_owned())
        .collect()
}

/// The counter names of the first frame `website/docs/getting-started.md` shows `play`
/// printing: the `text` block holding `store.bytes_written 359`.
fn documented_first_frame() -> BTreeSet<String> {
    let page = std::fs::read_to_string(root().join("website/docs/getting-started.md"))
        .expect("the getting-started page reads");
    let block = page
        .split("```")
        .find(|block| block.starts_with("text") && block.contains("store.bytes_written 359"))
        .expect("the page shows play's first frame");
    counter_names(block)
}

/// What `play` writes up to its second frame, or for 10 s.
fn first_frame() -> String {
    let temporary =
        tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("a temporary directory");
    let mut child = Command::new(env!("CARGO_BIN_EXE_b10x-spindle"))
        .current_dir(root())
        .env("TMPDIR", temporary.path())
        .args([
            "play",
            "examples/rally/ess",
            "--environment",
            "examples/environments/laptop.toml",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("b10x-spindle starts");
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let (send, received) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buffer = [0u8; 4096];
        while let Ok(read) = stdout.read(&mut buffer) {
            if read == 0 || send.send(buffer[..read].to_vec()).is_err() {
                break;
            }
        }
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut written = Vec::new();
    while Instant::now() < deadline && String::from_utf8_lossy(&written).matches(CLEAR).count() < 2
    {
        if let Ok(chunk) = received.recv_timeout(Duration::from_millis(50)) {
            written.extend(chunk);
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    let text = String::from_utf8_lossy(&written).into_owned();
    text.split(CLEAR)
        .nth(1)
        .unwrap_or_else(|| panic!("play drew no frame within 10 s: {text:?}"))
        .to_owned()
}

/// The getting-started page shows the counters `play` prints under its first frame. Each
/// `Host::view` the play loop makes to draw the grid is now a counted view read, so the frame
/// also prints `view.rally.table.MatchState.answered` and `.rows_returned`, which the page does
/// not show.
#[test]
fn play_prints_the_counters_the_getting_started_page_shows() {
    let frame = first_frame();
    let printed = counter_names(&frame);
    let documented = documented_first_frame();
    assert!(
        printed.contains("store.rows_written"),
        "the frame prints its counters: {frame}"
    );
    assert_eq!(
        printed,
        documented,
        "printed but not documented: {:?}; documented but not printed: {:?}\n{frame}",
        printed.difference(&documented).collect::<Vec<_>>(),
        documented.difference(&printed).collect::<Vec<_>>()
    );
}
