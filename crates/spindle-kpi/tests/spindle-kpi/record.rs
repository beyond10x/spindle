use spindle_kpi_api::{EssPresence, Measurement};

use crate::support::Tree;

fn measurement(tree: &Tree, id: &str) -> Measurement {
    serde_json::from_str(&tree.read(&format!("target/kpi/measured/{id}.json"))).unwrap()
}

#[test]
fn record_writes_one_file_per_figure() {
    let tree = Tree::new("record");
    tree.lane("test", &["t.a", "t.b", "t.c", "t.d", "t.e", "t.f"]);
    let head = tree.commit("lane");

    tree.kpi(&["record", "t.a", "5"], &[]).ok();
    let a = measurement(&tree, "t.a");
    assert_eq!(
        (a.id.0.as_str(), a.value.as_i64(), a.commit.as_str()),
        ("t.a", Some(5), head.as_str())
    );
    assert_eq!(a.run, EssPresence::Absent);
    tree.kpi(&["record", "t.a", "6"], &[("GITHUB_RUN_ID", "42")])
        .ok();
    let a = measurement(&tree, "t.a");
    assert_eq!(
        (a.value.as_i64(), a.run),
        (Some(6), EssPresence::Present("42".to_owned()))
    );

    tree.write("value.txt", " 17\n");
    tree.kpi(&["record", "t.b", "--from-file", "value.txt"], &[])
        .ok();
    assert_eq!(measurement(&tree, "t.b").value.as_i64(), Some(17));

    tree.write("one.bin", "abc");
    tree.kpi(&["record", "t.c", "--bytes-of", "one.bin"], &[])
        .ok();
    assert_eq!(measurement(&tree, "t.c").value.as_i64(), Some(3));

    tree.write("dir/x", "ab");
    tree.write("dir/nested/y", "cdefg");
    tree.kpi(&["record", "t.d", "--bytes-of", "dir", "one.bin"], &[])
        .ok();
    assert_eq!(measurement(&tree, "t.d").value.as_i64(), Some(10));

    // The library writes the same file.
    let path = spindle_kpi::record(&tree.dir, "t.e", 9).unwrap();
    assert_eq!(path, tree.path("target/kpi/measured/t.e.json"));
    assert_eq!(measurement(&tree, "t.e").value.as_i64(), Some(9));
    assert_eq!(measurement(&tree, "t.e").commit, head);

    // Refused, each with exit 2 and no file.
    tree.kpi(&["record", "t.zz", "1"], &[])
        .refused()
        .says("t.zz");
    assert!(!tree.path("target/kpi/measured/t.zz.json").exists());
    assert!(spindle_kpi::record(&tree.dir, "t.zz", 1).is_err());
    tree.write("seven.txt", "seven\n");
    tree.kpi(&["record", "t.f", "--from-file", "seven.txt"], &[])
        .refused();
    tree.kpi(&["record", "t.f", "--bytes-of", "no-such-path"], &[])
        .refused();
    tree.kpi(&["record", "t.f", "1.5"], &[]).refused();
    assert!(!tree.path("target/kpi/measured/t.f.json").exists());

    // One file per figure and nothing else: no temporary file is left.
    let mut names: Vec<String> = std::fs::read_dir(tree.path("target/kpi/measured"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["t.a.json", "t.b.json", "t.c.json", "t.d.json", "t.e.json"]
    );
}
