//! `find`, `refs` and `twin` on the real content, and `twin` on a tree the test builds (the
//! real drift changes as fixtures are refreshed).

use rq::index::Index;
use rq::search;
use std::path::{Path, PathBuf};
use std::process::Command;

fn rq(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_rq"))
        .args(args)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(".."))
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
    )
}

#[test]
fn find_names_the_entry_and_field() {
    let (code, out) = rq(&["find", "THE THING THEY WERE GOOD AT"]);
    assert_eq!(code, 0);
    assert!(out.contains("telling/angles/ironic"), "{out}");
    let (_, out) = rq(&["find", "an excuse"]);
    assert!(out.contains("telling/angles/ironic .shuns[2]"), "{out}");
}

#[test]
fn refs_lists_data_then_rust() {
    let (code, out) = rq(&["refs", "Goblin"]);
    assert_eq!(code, 0);
    let data = out.find("data/entities/GoblinBrute.ron").expect(&out);
    let rust = out.find("game/src/base/vault.rs").expect(&out);
    assert!(data < rust, "{out}");
}

fn tree(root: &Path, text: &str) {
    std::fs::create_dir_all(root.join("entities")).unwrap();
    std::fs::write(root.join("entities/A.ron"), "(\n    hp: 1,\n)\n").unwrap();
    std::fs::write(root.join("entities/B.ron"), text).unwrap();
}

#[test]
fn twin_prints_only_the_changed_entry() {
    let base: PathBuf = std::env::temp_dir().join(format!("rq-twin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (d, f) = (base.join("data"), base.join("fixtures"));
    tree(&d, "(\n    hp: 2,\n)\n");
    tree(&f, "(\n    hp: 3,\n)\n");
    let out = search::twin(&Index::load(&d), &Index::load(&f), &[]);
    std::fs::remove_dir_all(&base).unwrap();
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out[0].starts_with("entities/B\n"), "{out:?}");
    assert!(
        out[0].contains("hp: 2") && out[0].contains("hp: 3"),
        "{out:?}"
    );
}
