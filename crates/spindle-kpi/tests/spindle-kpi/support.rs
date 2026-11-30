use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A temporary git repository laid out as the workspace: lane schemas, catalogues, baselines.
pub struct Tree {
    pub dir: PathBuf,
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

pub const SCHEMAS: &str = "ess/generated/jsonschema/schema/types";

impl Tree {
    pub fn new(name: &str) -> Tree {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "spindle-kpi-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let tree = Tree { dir };
        tree.write(".gitignore", "/target/\n");
        tree.git(&["init", "-q", "-b", "main"]);
        tree
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.dir.join(rel)
    }

    pub fn write(&self, rel: &str, text: &str) {
        let path = self.path(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    pub fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.path(rel)).unwrap()
    }

    pub fn json(&self, rel: &str) -> Value {
        serde_json::from_str(&self.read(rel)).unwrap()
    }

    pub fn write_json(&self, rel: &str, value: &Value) {
        self.write(
            rel,
            &format!("{}\n", serde_json::to_string_pretty(value).unwrap()),
        );
    }

    /// The generated schema of `spindle.kpi_<lane>.Figure` with these variants.
    pub fn lane(&self, lane: &str, variants: &[&str]) {
        self.write_json(
            &format!("{SCHEMAS}/spindle.kpi_{lane}.Figure.schema.json"),
            &json!({
                "$ref": format!("#/$defs/spindle.kpi_{lane}.Figure"),
                "$defs": { format!("spindle.kpi_{lane}.Figure"): { "type": "string", "enum": variants } }
            }),
        );
    }

    pub fn catalogue(&self, lane: &str, figures: Vec<Value>) {
        self.write_json(
            &format!("ess/kpi/{lane}.json"),
            &json!({ "lane": lane, "figures": figures }),
        );
    }

    pub fn baseline(&self, lane: &str, figures: Vec<Value>) {
        self.write_json(
            &format!("kpi/baseline/{lane}.json"),
            &json!({ "lane": lane, "figures": figures }),
        );
    }

    pub fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(&self.dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "kpi")
            .env("GIT_AUTHOR_EMAIL", "kpi@example.invalid")
            .env("GIT_COMMITTER_NAME", "kpi")
            .env("GIT_COMMITTER_EMAIL", "kpi@example.invalid")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    /// Commits everything and answers the new commit.
    pub fn commit(&self, message: &str) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// Runs `spindle-kpi` in the tree, off CI unless `env` names `GITHUB_ACTIONS`.
    pub fn kpi(&self, args: &[&str], env: &[(&str, &str)]) -> Run {
        let mut command = Command::new(env!("CARGO_BIN_EXE_spindle-kpi"));
        command
            .args(args)
            .current_dir(&self.dir)
            .env_remove("GITHUB_ACTIONS")
            .env_remove("GITHUB_RUN_ID");
        for (key, value) in env {
            command.env(key, value);
        }
        Run(command.output().unwrap())
    }

    pub fn record(&self, id: &str, value: i64) {
        self.kpi(&["record", id, &value.to_string()], &[]).ok();
    }

    pub fn check(&self, lanes: &str) -> Run {
        self.kpi(
            &[
                "check",
                "--job",
                "gate",
                "--lane",
                lanes,
                "--against",
                "none",
            ],
            &[],
        )
    }
}

pub struct Run(pub Output);

impl Run {
    pub fn code(&self) -> i32 {
        self.0.status.code().unwrap_or(-1)
    }

    pub fn stdout(&self) -> String {
        String::from_utf8_lossy(&self.0.stdout).into_owned()
    }

    pub fn text(&self) -> String {
        format!(
            "{}{}",
            self.stdout(),
            String::from_utf8_lossy(&self.0.stderr)
        )
    }

    /// The violation lines `kpi: <rule> <id>: <detail>`, as (rule, id).
    pub fn violations(&self) -> Vec<(String, String)> {
        const RULES: [&str; 6] = [
            "worse",
            "improved-not-taken",
            "missing",
            "baseline-worse-without-decision",
            "stale",
            "unmatched",
        ];
        self.stdout()
            .lines()
            .filter_map(|line| {
                let rest = line.strip_prefix("kpi: ")?;
                let (rule, rest) = rest.split_once(' ')?;
                if !RULES.contains(&rule) {
                    return None;
                }
                let (id, _) = rest.split_once(": ")?;
                Some((rule.to_owned(), id.to_owned()))
            })
            .collect()
    }

    pub fn ok(&self) -> &Self {
        assert_eq!(self.code(), 0, "{}", self.text());
        self
    }

    pub fn fails(&self, expected: &[(&str, &str)]) -> &Self {
        assert_eq!(self.code(), 1, "{}", self.text());
        let mut expected: Vec<(String, String)> = expected
            .iter()
            .map(|(r, i)| ((*r).to_owned(), (*i).to_owned()))
            .collect();
        expected.sort();
        let mut found = self.violations();
        found.sort();
        assert_eq!(found, expected, "{}", self.text());
        self
    }

    pub fn refused(&self) -> &Self {
        assert_eq!(self.code(), 2, "{}", self.text());
        self
    }

    pub fn says(&self, needle: &str) -> &Self {
        assert!(
            self.text().contains(needle),
            "expected {needle:?} in:\n{}",
            self.text()
        );
        self
    }
}

/// A catalogue entry of job `gate`.
pub fn figure(id: &str, lane: &str, better: &str, kind: &str, tolerance: Value) -> Value {
    json!({
        "id": id, "lane": lane, "job": "gate", "unit": "count", "better": better, "kind": kind,
        "measured_by": "a stub", "tolerance": tolerance
    })
}

pub fn entry(id: &str, value: i64) -> Value {
    json!({ "id": id, "value": value })
}

/// One lane `test` with one exact figure `t.<better>` per direction, each at `value`, committed.
pub fn two_directions(name: &str, tolerance: Value, value: i64) -> Tree {
    let tree = Tree::new(name);
    tree.lane("test", &["t.lower", "t.higher"]);
    tree.catalogue(
        "test",
        vec![
            figure("t.lower", "test", "lower", "exact", tolerance.clone()),
            figure("t.higher", "test", "higher", "exact", tolerance),
        ],
    );
    tree.baseline(
        "test",
        vec![entry("t.lower", value), entry("t.higher", value)],
    );
    tree.commit("lane test");
    tree
}
