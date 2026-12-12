//! Pins `rq`'s inheritance rule against `game`'s on the real content, and the commands built
//! on it.

use game::Blueprints;
use rq::index::Index;
use rq::resolve;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../data")
}

/// A variant's name from its `Debug` text: `Health(Health { .. })` and `Hostile` alike.
fn variant(debug: &str) -> String {
    debug
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .next()
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn resolution_matches_game() {
    let game = Blueprints::load(&data()).expect("data loads");
    let index = Index::load(&data());
    assert!(index.errors.is_empty(), "{:?}", index.errors);
    let mut checked = 0;
    for entry in index.entries.iter().filter(|e| e.group == "entities") {
        let ours = resolve::resolve(&index, entry);
        assert!(
            ours.problems.is_empty(),
            "{}: {:?}",
            entry.key,
            ours.problems
        );
        let theirs = game.get(&entry.key).expect("game has the entity");

        let mut want: BTreeSet<String> = theirs
            .components
            .iter()
            .map(|c| variant(&format!("{c:?}")))
            .collect();
        for (present, name) in [
            (theirs.on_hit.is_some(), "OnHit"),
            (theirs.summon.is_some(), "Summon"),
            (theirs.skills.is_some(), "Skills"),
            (theirs.trains.is_some(), "Trains"),
            (theirs.style.is_some(), "Style"),
            (theirs.lesson.is_some(), "Lesson"),
            (theirs.technique.is_some(), "Technique"),
            (theirs.teaches.is_some(), "Teaches"),
        ] {
            if present {
                want.insert(name.to_owned());
            }
        }
        let got: BTreeSet<String> = ours.parts.iter().map(|p| p.name.clone()).collect();
        assert_eq!(got, want, "parts of {}", entry.key);

        let names = |ids: &[game::BlueprintId]| -> Vec<String> {
            ids.iter()
                .filter_map(|id| game.by_id(*id))
                .map(|b| b.name.clone())
                .collect()
        };
        let listed =
            |l: &Option<resolve::Listed>| l.as_ref().map(|l| l.items.clone()).unwrap_or_default();
        assert_eq!(
            listed(&ours.equipment),
            names(&theirs.equipment),
            "equipment of {}",
            entry.key
        );
        assert_eq!(
            listed(&ours.spells),
            names(&theirs.spells),
            "spells of {}",
            entry.key
        );
        assert_eq!(
            listed(&ours.techniques),
            names(&theirs.techniques),
            "techniques of {}",
            entry.key
        );
        checked += 1;
    }
    assert!(checked > 50, "only {checked} entities checked");
}

#[test]
fn has_lists_an_inherited_part_with_the_parents_path() {
    let index = Index::load(&data());
    let out = resolve::has(&index, "Health", false);
    let line = out
        .iter()
        .find(|l| l.contains("[NimbleDoll]"))
        .expect("NimbleDoll has Health");
    assert!(line.contains("Doll.ron"), "{line}");
    assert!(line.contains("(from Doll)"), "{line}");
    let written = resolve::has(&index, "Health", true);
    assert!(!written.iter().any(|l| l.contains("[NimbleDoll]")));
}

#[test]
fn tree_names_each_child() {
    let index = Index::load(&data());
    let out = resolve::tree(&index, Some("Creature"))
        .expect("Creature exists")
        .join("\n");
    let mut children = 0;
    for e in index.entries.iter().filter(|e| e.group == "entities") {
        let r = resolve::resolve(&index, e);
        if r.chain.get(1).is_some_and(|p| p == "Creature") {
            children += 1;
            assert!(
                out.contains(&format!("  {}", e.key)),
                "{} missing from\n{out}",
                e.key
            );
        }
    }
    assert!(children > 1);
}

#[test]
fn values_has_a_line_per_entity_with_the_part() {
    let index = Index::load(&data());
    let with = resolve::has(&index, "Health", false).len();
    let lines = resolve::values(&index, "Health.max").expect("spec parses");
    assert_eq!(lines.len(), with);
    // Numbers are in numeric order, not text order.
    let nums: Vec<f64> = lines
        .iter()
        .filter_map(|l| l.split("  ").nth(1)?.parse().ok())
        .collect();
    assert!(nums.windows(2).all(|w| w[0] <= w[1]), "{nums:?}");
}

#[test]
fn a_cycle_or_missing_parent_is_a_hit() {
    let dir = std::env::temp_dir().join(format!("rq-cycle-{}", std::process::id()));
    let ents = dir.join("entities");
    std::fs::create_dir_all(&ents).unwrap();
    std::fs::write(ents.join("A.ron"), "(inherits: \"B\", components: [])").unwrap();
    std::fs::write(ents.join("B.ron"), "(inherits: \"A\", components: [])").unwrap();
    std::fs::write(ents.join("C.ron"), "(inherits: \"Nope\", components: [])").unwrap();
    let index = Index::load(&dir);
    let a = resolve::show_name(&index, "A").unwrap().join("\n");
    assert!(a.contains("inheritance cycle: A -> B -> A"), "{a}");
    let c = resolve::show_name(&index, "C").unwrap().join("\n");
    assert!(c.contains("C.ron:1") && c.contains("no such entity"), "{c}");
    let _ = std::fs::remove_dir_all(&dir);
}
