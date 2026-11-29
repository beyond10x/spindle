//! Every statement of the workspace's tests that rewrites the test database's own row takes the
//! grant lock first, in the same transaction: a `GRANT` or `REVOKE` on the database, and
//! `DROP OWNED`, which revokes what the role was granted on the database. Two such statements at
//! once fail with "tuple concurrently updated" (SQLSTATE XX000): a serving role's cleanup beside
//! another case's grant failed `task check:postgres` once in two runs.

use std::path::{Path, PathBuf};

/// The statements that rewrite the database's row, as the tests write them.
const ROW_WRITES: [&str; 2] = ["DROP OWNED BY ", " ON DATABASE "];
/// The call that takes the grant lock.
const LOCK: &str = "pg_advisory_xact_lock(";
/// How far before a statement its lock may stand: the statement's own string.
const WINDOW: usize = 200;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every `.rs` file under `directory`, depth first.
fn sources(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(directory).expect("the directory reads") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn every_statement_rewriting_the_database_row_takes_the_grant_lock_first() {
    let mut files = Vec::new();
    for crate_dir in std::fs::read_dir(root().join("crates")).expect("crates/ reads") {
        let tests = crate_dir.expect("an entry").path().join("tests");
        if tests.is_dir() {
            sources(&tests, &mut files);
        }
    }
    let own = Path::new(file!()).file_name().expect("a file name");
    let mut unlocked = Vec::new();
    let mut seen = [0; ROW_WRITES.len()];
    for file in files.iter().filter(|file| file.file_name() != Some(own)) {
        let text = std::fs::read(file).expect("a test source reads");
        for (index, statement) in ROW_WRITES.iter().enumerate() {
            let statement = statement.as_bytes();
            for at in (0..text.len()).filter(|&at| text[at..].starts_with(statement)) {
                seen[index] += 1;
                let before = &text[at.saturating_sub(WINDOW)..at];
                if !before
                    .windows(LOCK.len())
                    .any(|window| window == LOCK.as_bytes())
                {
                    let line = text[..at].iter().filter(|&&byte| byte == b'\n').count() + 1;
                    unlocked.push(format!(
                        "{}:{line}: {}",
                        file.strip_prefix(root()).unwrap_or(file).display(),
                        String::from_utf8_lossy(statement).trim()
                    ));
                }
            }
        }
    }
    assert!(
        seen.iter().all(|&count| count > 0),
        "the check finds each statement somewhere ({seen:?} of {ROW_WRITES:?}): it reads the tests"
    );
    assert!(
        unlocked.is_empty(),
        "statements rewriting the database's row without the grant lock ({LOCK}crate::\
         DATABASE_GRANT_LOCK) before them in the same statement string:\n{}",
        unlocked.join("\n")
    );
}
