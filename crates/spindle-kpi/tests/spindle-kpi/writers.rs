//! Statement 2 of `story:kpi-ratchet-check`: `spindle-kpi record` is the one writer of
//! `target/kpi/measured/`, and `task check` starts from an empty one and checks last.

use std::fs;
use std::path::{Path, PathBuf};

use crate::support::Tree;

const MEASURED: &str = "target/kpi/measured";

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// The files the scan reads: `Taskfile.yml`, every file under `scripts/` and `.github/workflows/`,
/// and every `*.rs`, `*.ts` and `*.sh` outside `crates/spindle-kpi`, `target/` and `node_modules/`.
fn scanned(root: &Path) -> Vec<PathBuf> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                let name = entry.file_name();
                if name == "target"
                    || name == "node_modules"
                    || name == ".git"
                    || rel == "crates/spindle-kpi"
                {
                    continue;
                }
                walk(root, &path, out);
            } else if kind.is_file() {
                let source = [".rs", ".ts", ".sh"].iter().any(|ext| rel.ends_with(ext));
                let listed = rel == "Taskfile.yml"
                    || rel.starts_with("scripts/")
                    || rel.starts_with(".github/workflows/");
                if source || listed {
                    out.push(path);
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

fn mentions(token: &str) -> bool {
    token
        .trim_matches(|c| c == '"' || c == '\'' || c == '(' || c == ')' || c == ',' || c == ';')
        .contains(MEASURED)
}

/// Whether a line writes to `target/kpi/measured`: a redirect `>` or `>>`, `tee`, `cp` or `mv` with
/// the path as their target, or `fs::write`, `File::create`, `create_dir` or `writeFileSync` on it.
/// A line that only mentions the path is not a writer.
fn writes(line: &str) -> bool {
    if !line.contains(MEASURED) {
        return false;
    }
    if ["fs::write", "File::create", "create_dir", "writeFileSync"]
        .iter()
        .any(|call| line.contains(call))
    {
        return true;
    }
    // Redirects: the word after `>` or `>>`.
    let mut rest = line;
    while let Some(at) = rest.find('>') {
        let after = rest[at + 1..].trim_start_matches('>').trim_start();
        if let Some(target) = after.split_whitespace().next()
            && mentions(target)
        {
            return true;
        }
        rest = &rest[at + 1..];
    }
    // tee, cp and mv: each simple command of the line.
    for command in line.split(['|', ';', '&']) {
        let words: Vec<&str> = command.split_whitespace().collect();
        let Some(at) = words.iter().position(|w| matches!(*w, "tee" | "cp" | "mv")) else {
            continue;
        };
        let args: Vec<&str> = words[at + 1..]
            .iter()
            .copied()
            .filter(|w| !w.starts_with('-'))
            .collect();
        let target = if words[at] == "tee" {
            args.iter().any(|w| mentions(w))
        } else {
            args.last().is_some_and(|w| mentions(w))
        };
        if target {
            return true;
        }
    }
    false
}

/// Each writer aimed at `target/kpi/measured` under `root`, as `<file>:<line>`.
fn writers(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for path in scanned(root) {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        for (n, line) in text.lines().enumerate() {
            if writes(line) {
                found.push(format!(
                    "{}:{}",
                    path.strip_prefix(root).unwrap().display(),
                    n + 1
                ));
            }
        }
    }
    found
}

#[test]
fn no_measurement_is_written_outside_spindle_kpi() {
    let root = workspace();
    assert!(
        root.join("Taskfile.yml").is_file(),
        "{} is not the workspace root",
        root.display()
    );
    assert_eq!(
        writers(&root),
        Vec::<String>::new(),
        "a writer of target/kpi/measured outside crates/spindle-kpi"
    );

    // Green: a task naming the directory and a workflow step uploading it write nothing.
    let tree = Tree::new("writers-green");
    tree.write("Taskfile.yml", "tasks:\n  check:kpi:\n    vars:\n      MEASURED: '{{.MEASURED | default \"target/kpi/measured\"}}'\n    cmds:\n      - rm -rf target/kpi/measured/\n");
    tree.write(".github/workflows/ci.yml", "jobs:\n  check:\n    steps:\n      - uses: actions/upload-artifact@v4\n        with:\n          path: target/kpi/measured/\n");
    tree.write(
        "scripts/read.sh",
        "cat target/kpi/measured/x.json > out.json\ncp target/kpi/measured/x.json elsewhere/\n",
    );
    assert_eq!(writers(&tree.dir), Vec::<String>::new());

    // Red: a script that writes a measurement fails naming its file and line.
    let tree = Tree::new("writers-red");
    tree.write(
        "scripts/x.sh",
        "#!/bin/sh\necho 1 > target/kpi/measured/x.json\n",
    );
    assert_eq!(writers(&tree.dir), ["scripts/x.sh:2"]);

    // The rest of the class, one line each.
    let tree = Tree::new("writers-class");
    tree.write(
        "scripts/all.sh",
        "echo 1 >> target/kpi/measured/a.json\necho 1 | tee target/kpi/measured/b.json\ncp x.json \"target/kpi/measured/c.json\"\nmv -f x.json target/kpi/measured/\n",
    );
    tree.write(
        "crates/other/src/lib.rs",
        "fn f() {\n    std::fs::write(\"target/kpi/measured/d.json\", b\"1\").unwrap();\n    std::fs::File::create(\"target/kpi/measured/e.json\").unwrap();\n    std::fs::create_dir(\"target/kpi/measured\").unwrap();\n}\n",
    );
    tree.write(
        "website/x.ts",
        "writeFileSync('target/kpi/measured/f.json', '1');\n",
    );
    tree.write("target/ignored.sh", "echo 1 > target/kpi/measured/g.json\n");
    tree.write(
        "crates/spindle-kpi/src/own.rs",
        "std::fs::write(\"target/kpi/measured/h.json\", b\"1\");\n",
    );
    assert_eq!(
        writers(&tree.dir),
        [
            "crates/other/src/lib.rs:2",
            "crates/other/src/lib.rs:3",
            "crates/other/src/lib.rs:4",
            "scripts/all.sh:1",
            "scripts/all.sh:2",
            "scripts/all.sh:3",
            "scripts/all.sh:4",
            "website/x.ts:1",
        ]
    );
}

/// The commands of the task `check` in `Taskfile.yml`, each as written after `- `.
fn check_commands(taskfile: &str) -> Vec<String> {
    let mut lines = taskfile.lines().skip_while(|l| *l != "  check:");
    assert!(lines.next().is_some(), "Taskfile.yml has no task check");
    let mut commands = Vec::new();
    let mut in_cmds = false;
    for line in lines {
        let indent = line.len() - line.trim_start().len();
        if !line.trim().is_empty() && indent <= 2 {
            break;
        }
        if line.trim() == "cmds:" {
            in_cmds = true;
        } else if in_cmds && indent == 6 && line.trim_start().starts_with("- ") {
            commands.push(line.trim_start()[2..].to_owned());
        } else if in_cmds && indent == 4 {
            in_cmds = false;
        }
    }
    commands
}

#[test]
fn task_check_removes_measurements_first_and_checks_last() {
    let taskfile = fs::read_to_string(workspace().join("Taskfile.yml")).unwrap();
    let commands = check_commands(&taskfile);
    assert!(commands.len() > 2, "{commands:?}");
    assert_eq!(
        commands.first().unwrap(),
        "rm -rf target/kpi/measured/",
        "{commands:?}"
    );
    assert_eq!(commands.last().unwrap(), "task: check:kpi", "{commands:?}");
    assert_eq!(
        commands[commands.len() - 2],
        "task: check:the_tests_pass_within_the_budget",
        "{commands:?}"
    );
}

/// The adversary's cases (wave 48, U3): writers of the story's class that the line scan does not
/// find. rustfmt splits a call that does not fit one line, so `fs::write` and its path land on two
/// lines.
#[test]
fn a_writer_split_over_lines_by_rustfmt_is_found() {
    let tree = Tree::new("writers-adv-rustfmt");
    tree.write(
        "crates/other/src/lib.rs",
        "fn f() {\n    std::fs::write(\n        \"target/kpi/measured/d.json\",\n        serde_json::to_string(&measurement).unwrap(),\n    )\n    .unwrap();\n}\n",
    );
    assert_ne!(
        writers(&tree.dir),
        Vec::<String>::new(),
        "an fs::write rustfmt split over lines is not found"
    );
}

/// `cp -t` and `mv --target-directory=` name their target before the source.
#[test]
fn a_cp_or_mv_naming_its_target_directory_by_flag_is_found() {
    let tree = Tree::new("writers-adv-target-flag");
    tree.write(
        "scripts/flag.sh",
        "cp -t target/kpi/measured/ x.json\nmv --target-directory=target/kpi/measured x.json\n",
    );
    assert_eq!(writers(&tree.dir), ["scripts/flag.sh:1", "scripts/flag.sh:2"]);
}
