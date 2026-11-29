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

/// The calls that write a file or make a directory.
const CALLS: [&str; 4] = ["fs::write", "File::create", "create_dir", "writeFileSync"];

/// The statement that starts at line `at`: the line, joined with the lines a trailing `\` continues
/// it onto, and, when it opens one of `CALLS`, with the lines up to that call's closing parenthesis
/// (rustfmt splits a call that does not fit one line). At most 64 lines.
fn statement(lines: &[&str], at: usize) -> (String, usize) {
    let mut text = lines[at].to_owned();
    let mut next = at + 1;
    let limit = (at + 64).min(lines.len());
    while text.ends_with('\\') && next < limit {
        text.pop();
        text.push(' ');
        text.push_str(lines[next]);
        next += 1;
    }
    let Some(call) = CALLS.iter().filter_map(|c| text.find(c)).min() else {
        return (text, next);
    };
    let (mut opened, mut depth) = (false, 0i32);
    let count = |part: &str, opened: &mut bool, depth: &mut i32| {
        for c in part.chars() {
            match c {
                '(' => {
                    *opened = true;
                    *depth += 1;
                }
                ')' => *depth -= 1,
                _ => {}
            }
        }
    };
    count(&text[call..], &mut opened, &mut depth);
    // rustfmt keeps a call's `(` on its line; a name without one (a comment, a path) joins nothing.
    while opened && depth > 0 && next < limit {
        text.push(' ');
        text.push_str(lines[next]);
        count(lines[next], &mut opened, &mut depth);
        next += 1;
    }
    (text, next)
}

/// The target a `cp`, `mv`, `install` or `ln` names: `-t <dir>`, `-t<dir>`, a short-option cluster
/// ending in `t` then `<dir>`, `--target-directory=<dir>` or `--target-directory <dir>`, else its
/// last operand.
fn copy_target<'a>(args: &[&'a str]) -> Option<&'a str> {
    let mut operands = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let word = args[i];
        if let Some(dir) = word.strip_prefix("--target-directory=") {
            return Some(dir);
        }
        if word == "--target-directory" {
            return args.get(i + 1).copied();
        }
        if let Some(cluster) = word.strip_prefix('-').filter(|c| !c.starts_with('-')) {
            if let Some(t) = cluster.find('t') {
                let rest = &cluster[t + 1..];
                return if rest.is_empty() {
                    args.get(i + 1).copied()
                } else {
                    Some(rest)
                };
            }
        } else if !word.starts_with("--") {
            operands.push(word);
        }
        i += 1;
    }
    operands.last().copied()
}

/// Whether a statement writes to `target/kpi/measured`: a redirect `>` or `>>`, `tee`, `cp`, `mv`,
/// `install` or `ln` with the path as their target, or one of `CALLS` on it. A statement that only
/// mentions the path is not a writer.
fn writes(line: &str) -> bool {
    if !line.contains(MEASURED) {
        return false;
    }
    if CALLS.iter().any(|call| line.contains(call)) {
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
        let Some(at) = words
            .iter()
            .position(|w| matches!(*w, "tee" | "cp" | "mv" | "install" | "ln"))
        else {
            continue;
        };
        let args = &words[at + 1..];
        let target = if words[at] == "tee" {
            args.iter().any(|w| !w.starts_with('-') && mentions(w))
        } else {
            copy_target(args).is_some_and(mentions)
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
        let lines: Vec<&str> = text.lines().collect();
        // Each statement once, at its first line; the lines it joined are not read again alone.
        let mut n = 0;
        while n < lines.len() {
            let (statement, next) = statement(&lines, n);
            if writes(&statement) {
                found.push(format!(
                    "{}:{}",
                    path.strip_prefix(root).unwrap().display(),
                    n + 1
                ));
            }
            n = next;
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
    assert_eq!(
        writers(&tree.dir),
        ["scripts/flag.sh:1", "scripts/flag.sh:2"]
    );
}

/// The rest of both classes the adversary's two cases are members of: a statement split over lines
/// (each call of `CALLS`, a shell line continued by `\`) is found at its first line, and a copy whose
/// target a flag names (`-t<dir>`, a cluster ending in `t`, `--target-directory <dir>`, `install`
/// and `ln`) is found; a split call or a copy that only reads the directory is not.
#[test]
fn every_split_statement_and_target_flag_of_the_class_is_found() {
    let tree = Tree::new("writers-class-split");
    tree.write(
        "crates/other/src/lib.rs",
        "fn f() {\n    std::fs::File::create(\n        root.join(\"target/kpi/measured/a.json\"),\n    )\n    .unwrap();\n    std::fs::create_dir_all(\n        \"target/kpi/measured\",\n    )\n    .unwrap();\n    let x = std::fs::read(\n        \"target/kpi/measured/b.json\",\n    );\n    // create_dir is named here without a call\n    let y = \"target/kpi/measured\";\n}\n",
    );
    tree.write(
        "website/x.ts",
        "writeFileSync(\n  'target/kpi/measured/c.json',\n  '1',\n);\n",
    );
    tree.write(
        "scripts/split.sh",
        "cp x.json \\\n  target/kpi/measured/\necho 1 \\\n  > target/kpi/measured/d.json\ncp \\\n  target/kpi/measured/e.json out/\n",
    );
    tree.write(
        "scripts/flags.sh",
        "cp -ttarget/kpi/measured x.json\nmv -ft target/kpi/measured x.json\ncp --target-directory target/kpi/measured x.json\ninstall -t target/kpi/measured x.json\nln -s x.json target/kpi/measured/x.json\ncp -t out/ target/kpi/measured/x.json\n",
    );
    assert_eq!(
        writers(&tree.dir),
        [
            "crates/other/src/lib.rs:2",
            "crates/other/src/lib.rs:6",
            "scripts/flags.sh:1",
            "scripts/flags.sh:2",
            "scripts/flags.sh:3",
            "scripts/flags.sh:4",
            "scripts/flags.sh:5",
            "scripts/split.sh:1",
            "scripts/split.sh:3",
            "website/x.ts:1",
        ]
    );
}
