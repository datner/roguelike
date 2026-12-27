//! The site (docs/specs/camp-generation.md, Content): the camp's land, hand-drawn in
//! `data/camp.ron` as rows of characters, with its entrances, ruin spots and the inn's ground.
//! What grows on it is the stored layout (`camp::layout`), never drawn here.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::layout::CellSet;
use super::scene::{FirstDive, Scene, staged};
use crate::base::blueprint::BlueprintError;
use crate::base::blueprints::Blueprints;
use crate::base::ranged;
use crate::map::{Grid, Terrain, Tile};
use crate::vault;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct CampDef {
    arrival: String,
    /// The scene a lineage's first character arrives to; its beats are logged
    /// in order in place of `arrival`. Absent, they get `arrival`.
    #[serde(default)]
    first_arrival: Option<Scene>,
    /// `#` wall, `.` floor, `@` where you stand on arriving, `x` a ruin spot
    /// (floor), `=` a workbench, `-` the road in and `_` the inn's ground (both
    /// floor), and an entrance's character for its stairs.
    layout: Vec<String>,
    /// Entrance characters, each to the dungeon (`data/dungeons/<Key>.ron`)
    /// it leads into.
    entrances: BTreeMap<char, String>,
    /// Where a lineage's first character's first dive must go (`FirstDive`);
    /// absent, nothing is fixed.
    #[serde(default)]
    first_dive: Option<FirstDive>,
    /// How its walls are drawn (`surface::Walls`).
    #[serde(default)]
    walls: crate::base::surface::Walls,
    /// Who comes to keep the inn; absent, nobody does.
    #[serde(default)]
    keeper: Option<Keeper>,
}

/// The woman who keeps the inn (docs/plans/lineage-first.md, The woman keeps the inn).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keeper {
    /// Her blueprint, stood in the inn once she has come.
    pub blueprint: String,
    /// Logged once, as the player finds her there.
    pub arrives: Vec<String>,
    /// What she asks of each new character: after the man she came for. Fixed lines, not a
    /// telling, since no record holds what she is asking.
    pub asks: Vec<String>,
}

/// The camp, checked: its map, where you arrive, and which dungeon each
/// entrance leads into.
#[derive(Debug, Clone, PartialEq)]
pub struct Camp {
    pub arrival_line: String,
    /// The one-armed man's leaving, if content has it.
    first_arrival: Option<Scene>,
    pub map: Terrain,
    pub arrival: (i32, i32),
    pub entrances: Vec<((i32, i32), String)>,
    /// Where past lives' ruins go (docs/plans/legacy.md), nearest the
    /// arrival first (ties by row, then column), so the newest is nearest
    /// the fire.
    pub ruins: Vec<(i32, i32)>,
    /// The road in (`-`): floor, held from lots, the verge kept along it.
    pub road: CellSet,
    /// The inn's ground (`_`): floor held for the inn's three stages (docs/plans/prosperity.md).
    pub inn: CellSet,
    /// The first dive's fix, if content has one.
    pub first_dive: Option<FirstDive>,
    /// How its walls are drawn.
    pub walls: crate::base::surface::Walls,
    /// Who comes to keep the inn, if content has her.
    pub keeper: Option<Keeper>,
}

impl Camp {
    /// A camp on a made `map` with `road` in and nothing else held: no ruins, no inn, no scene.
    /// For labs and tests that draw a land by hand instead of loading `camp.ron`.
    pub fn made(
        map: Terrain,
        arrival: (i32, i32),
        entrances: Vec<((i32, i32), String)>,
        road: CellSet,
    ) -> Self {
        let inn = CellSet::new(map.width, map.height);
        Self {
            arrival_line: String::new(),
            first_arrival: None,
            map,
            arrival,
            entrances,
            ruins: Vec::new(),
            road,
            inn,
            first_dive: None,
            walls: crate::base::surface::Walls::default(),
            keeper: None,
        }
    }

    /// The scene a lineage's first character arrives to, for a frontend to
    /// play. The game itself only logs its text (`arrival_lines`).
    pub fn scene(&self) -> Option<&Scene> {
        self.first_arrival.as_ref()
    }

    /// What the log opens with on arriving: the text of every beat of the
    /// scene for a lineage's first character (`first`) when the camp has one,
    /// else `arrival`.
    pub fn arrival_lines(&self, first: bool) -> Vec<String> {
        match self.scene() {
            Some(scene) if first => scene
                .beats
                .iter()
                .map(|beat| beat.text().to_string())
                .collect(),
            _ => vec![self.arrival_line.clone()],
        }
    }

    /// The dungeon whose entrance is at `at`.
    pub fn entrance_at(&self, at: (i32, i32)) -> Option<&str> {
        self.entrances
            .iter()
            .find(|(tile, _)| *tile == at)
            .map(|(_, dungeon)| dungeon.as_str())
    }
}

fn bad(why: impl Into<String>) -> BlueprintError {
    BlueprintError::BadCamp(why.into())
}

/// `camp.ron`, if there is one, unchecked: `Blueprints::from_content` runs
/// `load` on it once the dungeons are in.
#[derive(Debug, Clone)]
pub(crate) struct CampFile(Option<CampDef>);

/// The camp (`data/camp.ron`): where a new game starts and dives end;
/// without one, a new game starts on the first dungeon's first floor.
pub fn camp(blueprints: &Blueprints) -> Option<&Camp> {
    blueprints.table::<Option<Camp>>()?.as_ref()
}

/// `blueprints` with `camp` as their camp, unchecked: for tests and the
/// assembly's step.
pub fn with_camp(mut blueprints: Blueprints, camp: Option<Camp>) -> Blueprints {
    blueprints.insert_table(camp);
    blueprints
}

/// The assembly's load step for the camp: checked against the dungeons
/// (`load`), then kept.
pub(crate) fn install(
    blueprints: &mut Blueprints,
    content: &crate::base::content::Content,
) -> Result<(), BlueprintError> {
    let camp = load(content.require::<CampFile>()?, blueprints)?;
    *blueprints = with_camp(std::mem::take(blueprints), camp);
    Ok(())
}

impl crate::content::Table for CampFile {
    const NAME: &'static str = "camp";

    fn needs() -> Vec<std::any::TypeId> {
        vec![std::any::TypeId::of::<crate::base::dungeon::Dungeons>()]
    }

    fn build(
        src: &dyn crate::content::Source,
        _: &crate::content::Content,
    ) -> Result<Self, BlueprintError> {
        crate::content::optional(src, "camp.ron").map(Self)
    }
}

/// The camp of `file`, if it has one. A layout must be rectangular with
/// exactly one `@`, and every entrance must lead into a dungeon
/// `blueprints` has.
pub(crate) fn load(
    file: &CampFile,
    blueprints: &Blueprints,
) -> Result<Option<Camp>, BlueprintError> {
    match &file.0 {
        Some(def) => parse(def.clone(), blueprints).map(Some),
        None => Ok(None),
    }
}

fn parse(def: CampDef, blueprints: &Blueprints) -> Result<Camp, BlueprintError> {
    let height = i32::try_from(def.layout.len()).map_err(|_| bad("too tall"))?;
    let width = def.layout.first().map_or(0, |row| row.chars().count());
    if height == 0 || width == 0 {
        return Err(bad("the layout is empty"));
    }
    if def.layout.iter().any(|row| row.chars().count() != width) {
        return Err(bad("every row of the layout must be as long as the first"));
    }
    for dungeon in def.entrances.values() {
        if crate::base::dungeon::dungeon(blueprints, dungeon).is_none() {
            return Err(bad(format!(
                "an entrance leads into unknown dungeon {dungeon:?}"
            )));
        }
    }
    if let Some(fixed) = &def.first_dive {
        if !crate::base::phase::list(blueprints)
            .iter()
            .any(|phase| phase.key == fixed.phase)
        {
            return Err(bad(format!(
                "first_dive names unknown phase {:?}",
                fixed.phase
            )));
        }
        if !def
            .entrances
            .values()
            .any(|dungeon| *dungeon == fixed.dungeon)
        {
            return Err(bad(format!(
                "first_dive names {:?}, which no entrance leads into",
                fixed.dungeon
            )));
        }
    }
    let width = i32::try_from(width).map_err(|_| bad("too wide"))?;
    let mut terrain = Grid::new(width, height, Tile::Wall);
    let mut arrival = None;
    let mut entrances = Vec::new();
    let mut ruins = Vec::new();
    let mut road = CellSet::new(width, height);
    let mut inn = CellSet::new(width, height);
    for (y, row) in (0..).zip(&def.layout) {
        for (x, ch) in (0..).zip(row.chars()) {
            let tile = match ch {
                '=' => Tile::Workbench,
                '-' => {
                    road.insert((x, y));
                    Tile::Floor
                }
                '_' => {
                    inn.insert((x, y));
                    Tile::Floor
                }
                'x' => {
                    ruins.push((x, y));
                    Tile::Floor
                }
                '@' => {
                    if arrival.replace((x, y)).is_some() {
                        return Err(bad("the layout has more than one @"));
                    }
                    Tile::Floor
                }
                other => match vault::mark(other) {
                    vault::Mark::Tile(tile) => tile,
                    vault::Mark::Thing(key) => {
                        let dungeon = def.entrances.get(&key).ok_or_else(|| {
                            bad(format!(
                                "{key:?} in row {y} is not a terrain mark or an entrance"
                            ))
                        })?;
                        entrances.push(((x, y), dungeon.clone()));
                        Tile::StairsDown
                    }
                    vault::Mark::Keep => {
                        return Err(bad(format!("a space in row {y} lays nothing")));
                    }
                },
            };
            terrain.set(x, y, tile);
        }
    }
    let arrival = arrival.ok_or_else(|| bad("the layout has no @"))?;
    let keep = crate::base::legacy::legacy(blueprints).keep;
    if ruins.len() < keep {
        return Err(bad(format!(
            "a lineage keeps {keep} lives, so the layout needs {keep} ruin spots (x)"
        )));
    }
    ruins.sort_by_key(|&(x, y)| (ranged::distance(arrival, (x, y)), y, x));
    let first_arrival = match def.first_arrival {
        Some(scene) => Some(staged(scene, &terrain)?),
        None => None,
    };
    Ok(Camp {
        arrival_line: def.arrival,
        first_arrival,
        map: terrain,
        arrival,
        entrances,
        ruins,
        road,
        inn,
        first_dive: def.first_dive,
        walls: def.walls,
        keeper: def.keeper,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::scene::{Beat, fix, words};
    use super::*;
    use crate::base::components::Appearance;
    use crate::testkit::test_blueprints;

    /// A camp for tests: a small room, the entrance to the test dungeon
    /// two steps east of where you arrive.
    pub(crate) fn test_camp() -> Camp {
        let def = CampDef {
            keeper: None,
            arrival: "The fire is warm.".into(),
            first_arrival: None,
            layout: vec![
                "#######".into(),
                "#.@.1.#".into(),
                "#.....#".into(),
                "#######".into(),
            ],
            entrances: BTreeMap::from([('1', "Test".to_string())]),
            first_dive: None,
            walls: crate::base::surface::Walls::default(),
        };
        parse(def, &test_blueprints()).unwrap()
    }

    #[test]
    fn a_layout_becomes_a_map_with_its_entrances() {
        let camp = test_camp();
        assert_eq!((camp.map.width, camp.map.height), (7, 4));
        assert_eq!(camp.arrival, (2, 1));
        assert_eq!(camp.map.get(4, 1), Some(&Tile::StairsDown));
        assert_eq!(camp.entrance_at((4, 1)), Some("Test"));
        assert_eq!(camp.entrance_at((3, 1)), None);
    }

    #[test]
    fn a_bad_layout_fails_at_load() {
        let def = |layout: &[&str], dungeon: &str| CampDef {
            keeper: None,
            arrival: String::new(),
            first_arrival: None,
            layout: layout.iter().map(|row| row.to_string()).collect(),
            entrances: BTreeMap::from([('1', dungeon.to_string())]),
            first_dive: None,
            walls: crate::base::surface::Walls::default(),
        };
        let blueprints = test_blueprints();
        let fails = |layout: &[&str], dungeon: &str, why: &str| {
            let Err(BlueprintError::BadCamp(message)) = parse(def(layout, dungeon), &blueprints)
            else {
                panic!("{layout:?} should fail");
            };
            assert!(message.contains(why), "{message}");
        };
        fails(&["#.#", "#@##"], "Test", "as long as");
        fails(&["@.@"], "Test", "more than one");
        fails(&["..1"], "Test", "no @");
        fails(&["@.?"], "Test", "'?'");
        fails(&["@.1"], "Lair", "unknown dungeon");
    }

    #[test]
    fn a_camp_layout_lays_terrain_by_the_vault_legend() {
        let def = CampDef {
            keeper: None,
            arrival: String::new(),
            first_arrival: None,
            layout: vec!["@\"~,1".to_string()],
            entrances: BTreeMap::from([('1', "Test".to_string())]),
            first_dive: None,
            walls: crate::base::surface::Walls::default(),
        };
        let camp = parse(def, &test_blueprints()).unwrap();
        assert_eq!(camp.map.get(1, 0), Some(&Tile::Grass));
        assert_eq!(camp.map.get(2, 0), Some(&Tile::DeepWater));
        assert_eq!(camp.map.get(3, 0), Some(&Tile::Rubble));
        assert_eq!(camp.entrance_at((4, 0)), Some("Test"));
    }

    #[test]
    fn an_unknown_camp_character_fails_to_load() {
        let def = CampDef {
            keeper: None,
            arrival: String::new(),
            first_arrival: None,
            layout: vec!["@.?".to_string()],
            entrances: BTreeMap::new(),
            first_dive: None,
            walls: crate::base::surface::Walls::default(),
        };
        let Err(BlueprintError::BadCamp(message)) = parse(def, &test_blueprints()) else {
            panic!("a ? is no terrain and no entrance");
        };
        assert!(message.contains("'?'"), "{message}");
    }

    #[test]
    fn ruin_spots_come_nearest_the_arrival_first_and_must_cover_the_kept_lives() {
        let data = crate::testkit::blueprints();
        let def = |layout: &[&str]| CampDef {
            keeper: None,
            arrival: String::new(),
            first_arrival: None,
            layout: layout.iter().map(|row| row.to_string()).collect(),
            entrances: BTreeMap::new(),
            first_dive: None,
            walls: crate::base::surface::Walls::default(),
        };
        let camp = parse(def(&["x...x@x.x"]), &data).unwrap();
        assert_eq!(camp.ruins, [(4, 0), (6, 0), (8, 0), (0, 0)]);
        assert_eq!(camp.map.get(4, 0), Some(&Tile::Floor));
        let Err(BlueprintError::BadCamp(why)) = parse(def(&["x.@.x"]), &data) else {
            panic!("three lives kept, two spots");
        };
        assert!(why.contains("ruin spots"), "{why}");
    }

    /// A game in the shipped content, standing on the entrance into `dungeon`.
    fn at_entrance(
        blueprints: Blueprints,
        dungeon: &str,
        records: &[crate::base::legacy::Record],
    ) -> crate::base::state::GameState {
        let mut state = crate::start::new_in_lineage(3, blueprints, None, records).unwrap();
        let (x, y) = crate::base::camp::camp(&state.blueprints)
            .and_then(|camp| camp.entrances.iter().find(|(_, d)| d == dungeon))
            .map(|(at, _)| *at)
            .expect("the camp has that entrance");
        let player = state.player();
        state.stand(player, (x, y));
        state
    }

    fn shipped() -> Blueprints {
        crate::testkit::blueprints()
    }

    #[test]
    fn a_first_character_is_held_to_the_first_dive_until_they_come_home() {
        use crate::input::PlayerAction;
        let blueprints = shipped();
        let fixed = crate::base::camp::camp(&blueprints)
            .and_then(|camp| camp.first_dive.clone())
            .expect("the shipped camp fixes the first dive");
        let other = crate::base::camp::camp(&blueprints)
            .and_then(|camp| camp.entrances.iter().find(|(_, d)| *d != fixed.dungeon))
            .map(|(_, d)| d.clone())
            .expect("another entrance");
        let mut state = at_entrance(blueprints, &other, &[]);
        let before = state.now;
        crate::time::take_turn(&mut state, PlayerAction::Descend);
        assert_eq!(state.place, crate::base::dive::Place::Camp);
        assert_eq!(state.now, before);
        let shut = words(&state, crate::base::reasons::WAY_SHUT);
        assert_eq!(crate::testkit::last_log(&state), shut);

        // One dive home opens both.
        let player = state.player();
        let mut state = at_entrance(shipped(), &fixed.dungeon, &[]);
        crate::time::take_turn(&mut state, PlayerAction::Descend);
        assert!(matches!(
            state.place,
            crate::base::dive::Place::Floor { .. }
        ));
        crate::dive::ascend(&mut state, player);
        assert!(fix(&state).is_none());
    }

    /// The shipped `FirstSign` vault is met on a first dive, and seeing its thing logs the
    /// shipped `FirstSign` hint.
    #[test]
    fn the_first_sign_is_met_on_the_first_dive_with_its_hint() {
        use crate::input::PlayerAction;
        let blueprints = shipped();
        let fixed = crate::testkit::first_dive(&blueprints);
        let text = crate::base::hint::hints(&blueprints)
            .all()
            .iter()
            .find(|hint| hint.trigger == crate::base::hint::Trigger::FirstSign)
            .map(|hint| hint.text.clone())
            .expect("a shipped hint for the first sign");
        let mut state = at_entrance(blueprints, &fixed.dungeon, &[]);
        crate::time::take_turn(&mut state, PlayerAction::Descend);
        let sign = loop {
            let found = state
                .vaults()
                .iter()
                .find(|placed| placed.key == crate::vault::FIRST_DIVE[1])
                .and_then(|placed| placed.things.first().map(|(at, _)| *at));
            if let Some(at) = found {
                break at;
            }
            let crate::base::dive::Place::Floor { floor, .. } = state.place else {
                panic!("left the dive before the sign");
            };
            let landing = crate::base::dungeon::dungeon(&state.blueprints, &fixed.dungeon)
                .is_some_and(|dungeon| dungeon.is_landing(floor));
            assert!(!landing, "no sign above the first landing");
            let stairs = (0..state.board.terrain.height)
                .flat_map(|y| (0..state.board.terrain.width).map(move |x| (x, y)))
                .find(|&(x, y)| {
                    state.board.terrain.get(x, y) == Some(&crate::map::Tile::StairsDown)
                })
                .expect("stairs down");
            state.stand(state.player(), stairs);
            crate::time::take_turn(&mut state, PlayerAction::Descend);
        };
        let seen = |state: &crate::base::state::GameState| {
            state
                .log
                .recent_with_kind(10_000)
                .filter(|(line, ..)| **line == text)
                .count()
        };
        assert_eq!(seen(&state), 0, "the hint waits for the sign");
        state.stand(state.player(), sign);
        state.run(crate::base::command::Command::UpdateFov);
        assert_eq!(seen(&state), 1);
    }

    /// Dives from the entrance by the stairs until the first way-landing, and returns what each
    /// floor above it held: its vaults, and whether the stairs down are reached from the
    /// arrival without stepping on a given vault's footprint (`None` if it is not there).
    fn dive_to_landing(
        seed: u64,
        records: &[crate::base::legacy::Record],
        round: &str,
    ) -> (Vec<String>, Option<bool>) {
        use crate::input::PlayerAction;
        let blueprints = shipped();
        let fixed = crate::testkit::first_dive(&blueprints);
        let state = crate::start::new_in_lineage(seed, blueprints, None, records);
        let mut state = state.unwrap();
        let entrance = crate::base::camp::camp(&state.blueprints)
            .and_then(|camp| camp.entrances.iter().find(|(_, d)| *d == fixed.dungeon))
            .map(|(at, _)| *at)
            .expect("the camp has that entrance");
        state.give(
            state.player(),
            crate::base::entity::Position {
                x: entrance.0,
                y: entrance.1,
            },
        );
        let mut keys = Vec::new();
        let mut went_round = None;
        loop {
            crate::time::take_turn(&mut state, PlayerAction::Descend);
            let crate::base::dive::Place::Floor { floor, .. } = state.place else {
                panic!("left the dive before the landing");
            };
            if crate::base::dungeon::dungeon(&state.blueprints, &fixed.dungeon)
                .is_some_and(|dungeon| dungeon.is_landing(floor))
            {
                return (keys, went_round);
            }
            keys.extend(state.vaults().iter().map(|placed| placed.key.clone()));
            let stairs = (0..state.board.terrain.height)
                .flat_map(|y| (0..state.board.terrain.width).map(move |x| (x, y)))
                .find(|&(x, y)| {
                    state.board.terrain.get(x, y) == Some(&crate::map::Tile::StairsDown)
                })
                .expect("stairs down");
            if let Some(vault) = state.vaults().iter().find(|placed| placed.key == round) {
                let start = *state
                    .part::<crate::base::entity::Position>(state.player())
                    .unwrap();
                let mut seen = vec![(start.x, start.y)];
                let mut next = 0;
                while next < seen.len() {
                    let (x, y) = seen[next];
                    next += 1;
                    for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
                        let at = (x + dx, y + dy);
                        if !seen.contains(&at)
                            && !vault.footprint.contains(&at)
                            && (crate::map::Tile::is_open(state.board.terrain.get(at.0, at.1))
                                || state.board.terrain.get(at.0, at.1)
                                    == Some(&crate::map::Tile::Door))
                        {
                            seen.push(at);
                        }
                    }
                }
                went_round = Some(seen.contains(&stairs));
            }
            state.give(
                state.player(),
                crate::base::entity::Position {
                    x: stairs.0,
                    y: stairs.1,
                },
            );
        }
    }

    /// A first life's first dive holds each of what the one-armed man left, once, above the
    /// first way-landing, and the stairs down never need the footprint of where he lost the arm;
    /// a later character's dive holds neither. Over `testkit::sweep`'s seeds: a few here, all
    /// fifty under the nudge.
    #[test]
    fn the_first_dive_holds_what_he_left() {
        let keys = crate::vault::FIRST_DIVE;
        for seed in crate::testkit::sweep() {
            let (held, round) = dive_to_landing(seed, &[], keys[0]);
            for key in keys {
                assert_eq!(
                    held.iter().filter(|held| *held == key).count(),
                    1,
                    "{key} (seed {seed})"
                );
            }
            assert_eq!(round, Some(true), "round the arm's footprint (seed {seed})");
        }
        let first = crate::start::new_in_lineage(0, shipped(), None, &[]).unwrap();
        let records = [crate::base::legacy::record(&first, "Old")];
        for seed in crate::testkit::sweep() {
            let (held, _) = dive_to_landing(seed, &records, keys[0]);
            assert!(
                held.iter().all(|held| !keys.contains(&held.as_str())),
                "seed {seed}: {held:?}"
            );
        }
    }

    #[test]
    fn a_rope_climbs_home() {
        use crate::input::PlayerAction;
        let fixed = crate::base::camp::camp(&shipped())
            .and_then(|camp| camp.first_dive.clone())
            .expect("the shipped camp fixes the first dive");
        let mut state = at_entrance(shipped(), &fixed.dungeon, &[]);
        crate::time::take_turn(&mut state, PlayerAction::Descend);
        assert!(matches!(
            state.place,
            crate::base::dive::Place::Floor { .. }
        ));
        let player = state.player();
        let at = *state
            .part::<crate::base::entity::Position>(player)
            .expect("the player has a position");
        state.board.terrain.set(at.x, at.y, Tile::Rope);
        crate::time::take_turn(&mut state, PlayerAction::Ascend);
        assert_eq!(state.place, crate::base::dive::Place::Camp);
        assert!(!state.kept().first_dive_fixed);
        assert!(
            state
                .log
                .recent_with_kind(50)
                .any(|(line, _, _)| line.as_str() == "You climb the rope back to camp.")
        );
    }

    #[test]
    fn a_later_character_of_the_lineage_is_never_held() {
        let blueprints = shipped();
        let first = crate::start::new(3, shipped()).unwrap();
        let record = crate::base::legacy::record(&first, "Before");
        let state = at_entrance(blueprints, "Castle", std::slice::from_ref(&record));
        assert!(fix(&state).is_none());
        assert!(crate::dive::fixed_entrance_refusal(&state, state.player()).is_none());
    }

    /// The log's lines after the seed, oldest first, hints left out.
    fn opening(state: &crate::base::state::GameState) -> Vec<String> {
        let mut lines: Vec<String> = state
            .log
            .recent_with_kind(usize::MAX / 2)
            .filter(|(_, _, kind)| *kind != crate::base::state::LineKind::Hint)
            .map(|(line, ..)| line.clone())
            .collect();
        lines.reverse();
        // A new game's log first names its seed.
        lines
            .into_iter()
            .skip_while(|line| line.starts_with("Seed:"))
            .collect()
    }

    #[test]
    fn a_first_character_meets_the_one_armed_man_and_a_later_one_does_not() {
        let camp = crate::base::camp::camp(&shipped()).cloned().unwrap();
        let scene = camp.scene().expect("the shipped camp has his scene");
        let said: Vec<String> = scene.beats.iter().map(|b| b.text().to_string()).collect();
        let first = crate::start::new_in_lineage(3, shipped(), None, &[]).unwrap();
        let log = opening(&first);
        assert!(log.starts_with(&said), "{log:?}");
        assert!(!log.contains(&camp.arrival_line), "{log:?}");

        let record = crate::base::legacy::record(&first, "Before");
        let later = crate::start::new_in_lineage(3, shipped(), None, std::slice::from_ref(&record))
            .unwrap();
        let log = opening(&later);
        assert_eq!(log.first(), Some(&camp.arrival_line), "{log:?}");
        assert!(said.iter().all(|line| !log.contains(line)), "{log:?}");
    }

    #[test]
    fn the_shipped_scene_walks_from_where_he_stands_to_where_he_leaves() {
        let camp = crate::base::camp::camp(&shipped()).cloned().unwrap();
        let scene = camp.scene().expect("the shipped camp has his scene");
        assert_eq!(scene.path.first(), Some(&scene.stands));
        assert_eq!(scene.path.last(), Some(&scene.leaves_to));
        for step in scene.path.windows(2) {
            assert_eq!(ranged::distance(step[0], step[1]), 1, "{step:?}");
            assert!(Tile::is_open(camp.map.get(step[1].0, step[1].1)));
        }
    }

    #[test]
    fn a_bad_scene_fails_at_load() {
        let blueprints = test_blueprints();
        let load = |stands: (i32, i32), leaves_to: (i32, i32), beats: Vec<Beat>| {
            let def = CampDef {
                keeper: None,
                arrival: String::new(),
                first_arrival: Some(Scene {
                    figure: Appearance {
                        glyph: '@',
                        fg: crate::cell::Rgb(1, 2, 3),
                        bg: crate::cell::Rgb(0, 0, 0),
                        sprite: None,
                    },
                    stands,
                    leaves_to,
                    beats,
                    path: Vec::new(),
                }),
                layout: vec!["@..#.".to_string()],
                entrances: BTreeMap::new(),
                first_dive: None,
                walls: crate::base::surface::Walls::default(),
            };
            parse(def, &blueprints)
        };
        let say = || Beat::Say("Hm.".into());
        let leave = || Beat::Leave("He goes.".into());
        let fails = |stands, leaves_to, beats: Vec<Beat>, why: &str| {
            let Err(err) = load(stands, leaves_to, beats) else {
                panic!("should fail: {why}");
            };
            let message = err.to_string();
            assert!(message.contains("camp.ron"), "{message}");
            assert!(message.contains(why), "{message}");
        };
        assert!(load((1, 0), (2, 0), vec![say(), leave()]).is_ok());
        fails((1, 0), (2, 0), vec![], "one Leave");
        fails((1, 0), (2, 0), vec![say()], "one Leave");
        fails((1, 0), (2, 0), vec![leave(), say()], "one Leave");
        fails((1, 0), (2, 0), vec![leave(), leave()], "one Leave");
        fails((3, 0), (2, 0), vec![leave()], "stands");
        fails((9, 0), (2, 0), vec![leave()], "stands");
        fails((1, 0), (3, 0), vec![leave()], "leaves_to");
        fails((1, 0), (4, 0), vec![leave()], "no path");
    }

    #[test]
    fn content_without_a_first_dive_refuses_nothing() {
        let blueprints = shipped();
        let mut camp = crate::base::camp::camp(&blueprints).cloned().unwrap();
        camp.first_dive = None;
        let state = at_entrance(
            crate::base::camp::with_camp(blueprints, Some(camp)),
            "Castle",
            &[],
        );
        assert!(crate::dive::fixed_entrance_refusal(&state, state.player()).is_none());
    }

    #[test]
    fn a_first_dive_must_name_a_known_phase_and_an_entrance() {
        let blueprints = test_blueprints();
        let def = |phase: &str, dungeon: &str| CampDef {
            keeper: None,
            arrival: String::new(),
            first_arrival: None,
            layout: vec!["@.1".to_string()],
            entrances: BTreeMap::from([('1', "Test".to_string())]),
            first_dive: Some(FirstDive {
                phase: phase.to_string(),
                dungeon: dungeon.to_string(),
            }),
            walls: crate::base::surface::Walls::default(),
        };
        let Err(BlueprintError::BadCamp(why)) = parse(def("Nowhere", "Test"), &blueprints) else {
            panic!("unknown phase");
        };
        assert!(why.contains("unknown phase"), "{why}");
    }

    #[test]
    fn the_shipped_camp_loads() {
        let data = crate::testkit::data();
        let blueprints = crate::testkit::load(&data).unwrap();
        let camp = crate::base::camp::camp(&blueprints).expect("a camp ships");
        assert!(camp.entrances.iter().any(|(_, dungeon)| dungeon == "Caves"));
    }
}
