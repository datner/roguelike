//! Camp (docs/plans/dives.md): the safe place between dives, drawn in `data/camp.ron` as rows of characters. Each entrance is stairs down into a dungeon; a workbench is where things are made (docs/plans/crafting.md). Nothing hostile and nothing left there persists yet.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::blueprint::{BlueprintError, Blueprints};
use crate::entity::Appearance;
use crate::map::{Grid, Map, Tile};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct CampDef {
    arrival: String,
    /// The scene a lineage's first character arrives to; its beats are logged
    /// in order in place of `arrival`. Absent, they get `arrival`.
    #[serde(default)]
    first_arrival: Option<Scene>,
    /// `#` wall, `.` floor, `@` where you stand on arriving, `x` a ruin spot
    /// (floor), `=` a workbench, and an entrance's character for its stairs.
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
    walls: crate::surface::Walls,
}

/// What a lineage's first dive is fixed to, until its character first comes
/// home: the phase waited for (a key in `data/phases.ron`) and the dungeon
/// entered (one of the camp's entrances).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FirstDive {
    pub phase: String,
    pub dungeon: String,
}

/// A scene (docs/glossary.md): one figure on the camp's map and the beats he
/// plays. Presentation only: no rule reads it and nothing in it is an entity,
/// so a game that skips it is the same game (docs/plans/first-scene.md).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    /// His look, written as a blueprint writes its `Appearance`.
    pub figure: Appearance,
    pub stands: (i32, i32),
    pub leaves_to: (i32, i32),
    /// Fixed lines, not a telling, since one of them is wrong on purpose
    /// (docs/gdd.md, The first dive). Exactly one `Leave`, and it is last.
    pub beats: Vec<Beat>,
    /// His walk from `stands` to `leaves_to`, both included: computed at load,
    /// so data names two tiles and never a route that the layout can outgrow.
    #[serde(skip)]
    pub path: Vec<(i32, i32)>,
}

/// One step of a `Scene`, with the text it shows and logs.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub enum Beat {
    /// A caption.
    Narrate(String),
    /// The figure's words.
    Say(String),
    /// A caption while the figure walks out.
    Leave(String),
}

impl Beat {
    pub fn text(&self) -> &str {
        match self {
            Self::Narrate(text) | Self::Say(text) | Self::Leave(text) => text,
        }
    }
}

/// The camp, checked: its map, where you arrive, and which dungeon each
/// entrance leads into.
#[derive(Debug, Clone, PartialEq)]
pub struct Camp {
    pub arrival_line: String,
    /// The one-armed man's leaving, if content has it.
    first_arrival: Option<Scene>,
    pub map: Map,
    pub arrival: (i32, i32),
    pub entrances: Vec<((i32, i32), String)>,
    /// Where past lives' ruins go (docs/plans/legacy.md), nearest the
    /// arrival first (ties by row, then column), so the newest is nearest
    /// the fire.
    pub ruins: Vec<(i32, i32)>,
    /// The first dive's fix, if content has one.
    pub first_dive: Option<FirstDive>,
    /// How its walls are drawn.
    pub walls: crate::surface::Walls,
}

/// The fix on `state`'s first dive, while it holds: the camp has one, and this character is a
/// lineage's first and has not yet come home.
pub(crate) fn fix(state: &crate::state::GameState) -> Option<&FirstDive> {
    if !state.kept.first_dive_fixed {
        return None;
    }
    state.blueprints.camp()?.first_dive.as_ref()
}

/// The words of the game's own reason `name`, from `data/reasons.ron`.
pub(crate) fn words(state: &crate::state::GameState, name: &str) -> String {
    let reasons = state.blueprints.reasons();
    reasons.words(reasons.own(name), "", "")
}

impl Camp {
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

/// `scene` checked against the camp's `map`, with its figure's walk: the
/// shortest, stepping as the player does (eight ways, a fixed neighbour order
/// breaking ties).
fn staged(mut scene: Scene, map: &Map) -> Result<Scene, BlueprintError> {
    let leaves = scene
        .beats
        .iter()
        .filter(|beat| matches!(beat, Beat::Leave(_)))
        .count();
    if leaves != 1 || !matches!(scene.beats.last(), Some(Beat::Leave(_))) {
        return Err(bad(
            "first_arrival's beats need exactly one Leave, and it must be last",
        ));
    }
    for (name, (x, y)) in [("stands", scene.stands), ("leaves_to", scene.leaves_to)] {
        if !Tile::is_open(map.get(x, y)) {
            return Err(bad(format!(
                "first_arrival's {name} {:?} is not a tile one can stand on",
                (x, y)
            )));
        }
    }
    let mut path = crate::vault::shortest(map, scene.stands, scene.leaves_to)
        .ok_or_else(|| bad("first_arrival has no path from stands to leaves_to"))?;
    path.reverse();
    scene.path = path;
    Ok(scene)
}

/// `camp.ron`, if there is one, unchecked: `Blueprints::from_content` runs
/// `load` on it once the dungeons are in.
#[derive(Debug, Clone)]
pub(crate) struct CampFile(Option<CampDef>);

impl crate::content::Table for CampFile {
    const NAME: &'static str = "camp";

    fn needs() -> Vec<std::any::TypeId> {
        vec![std::any::TypeId::of::<
            BTreeMap<String, crate::dungeon::Dungeon>,
        >()]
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
        if blueprints.dungeon(dungeon).is_none() {
            return Err(bad(format!(
                "an entrance leads into unknown dungeon {dungeon:?}"
            )));
        }
    }
    if let Some(fixed) = &def.first_dive {
        if !blueprints
            .phases()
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
    let mut map = Grid::new(width, height, Tile::Wall);
    let mut arrival = None;
    let mut entrances = Vec::new();
    let mut ruins = Vec::new();
    for (y, row) in (0..).zip(&def.layout) {
        for (x, ch) in (0..).zip(row.chars()) {
            let tile = match ch {
                '=' => Tile::Workbench,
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
                other => match crate::vault::mark(other) {
                    crate::vault::Mark::Tile(tile) => tile,
                    crate::vault::Mark::Thing(key) => {
                        let dungeon = def.entrances.get(&key).ok_or_else(|| {
                            bad(format!(
                                "{key:?} in row {y} is not a terrain mark or an entrance"
                            ))
                        })?;
                        entrances.push(((x, y), dungeon.clone()));
                        Tile::StairsDown
                    }
                    crate::vault::Mark::Keep => {
                        return Err(bad(format!("a space in row {y} lays nothing")));
                    }
                },
            };
            map.set(x, y, tile);
        }
    }
    let arrival = arrival.ok_or_else(|| bad("the layout has no @"))?;
    let keep = blueprints.legacy().keep;
    if ruins.len() < keep {
        return Err(bad(format!(
            "a lineage keeps {keep} lives, so the layout needs {keep} ruin spots (x)"
        )));
    }
    ruins.sort_by_key(|&(x, y)| (crate::ranged::distance(arrival, (x, y)), y, x));
    let first_arrival = match def.first_arrival {
        Some(scene) => Some(staged(scene, &map)?),
        None => None,
    };
    Ok(Camp {
        arrival_line: def.arrival,
        first_arrival,
        map,
        arrival,
        entrances,
        ruins,
        first_dive: def.first_dive,
        walls: def.walls,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::state::tests::test_blueprints;

    /// A camp for tests: a small room, the entrance to the test dungeon
    /// two steps east of where you arrive.
    pub(crate) fn test_camp() -> Camp {
        let def = CampDef {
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
            walls: crate::surface::Walls::default(),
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
            arrival: String::new(),
            first_arrival: None,
            layout: layout.iter().map(|row| row.to_string()).collect(),
            entrances: BTreeMap::from([('1', dungeon.to_string())]),
            first_dive: None,
            walls: crate::surface::Walls::default(),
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
            arrival: String::new(),
            first_arrival: None,
            layout: vec!["@\"~,1".to_string()],
            entrances: BTreeMap::from([('1', "Test".to_string())]),
            first_dive: None,
            walls: crate::surface::Walls::default(),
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
            arrival: String::new(),
            first_arrival: None,
            layout: vec!["@.?".to_string()],
            entrances: BTreeMap::new(),
            first_dive: None,
            walls: crate::surface::Walls::default(),
        };
        let Err(BlueprintError::BadCamp(message)) = parse(def, &test_blueprints()) else {
            panic!("a ? is no terrain and no entrance");
        };
        assert!(message.contains("'?'"), "{message}");
    }

    #[test]
    fn ruin_spots_come_nearest_the_arrival_first_and_must_cover_the_kept_lives() {
        let data = Blueprints::load(&crate::testkit::data()).unwrap();
        let def = |layout: &[&str]| CampDef {
            arrival: String::new(),
            first_arrival: None,
            layout: layout.iter().map(|row| row.to_string()).collect(),
            entrances: BTreeMap::new(),
            first_dive: None,
            walls: crate::surface::Walls::default(),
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
        records: &[crate::legacy::Record],
    ) -> crate::state::GameState {
        let state = crate::state::GameState::new_in_lineage(3, blueprints, None, records).unwrap();
        let (x, y) = state
            .blueprints
            .camp()
            .and_then(|camp| camp.entrances.iter().find(|(_, d)| d == dungeon))
            .map(|(at, _)| *at)
            .expect("the camp has that entrance");
        *state
            .world
            .get::<&mut crate::entity::Position>(state.player)
            .unwrap() = crate::entity::Position { x, y };
        state
    }

    fn shipped() -> Blueprints {
        Blueprints::load(&crate::testkit::data()).unwrap()
    }

    #[test]
    fn a_first_character_is_held_to_the_first_dive_until_they_come_home() {
        use crate::input::PlayerAction;
        let blueprints = shipped();
        let fixed = blueprints
            .camp()
            .and_then(|camp| camp.first_dive.clone())
            .expect("the shipped camp fixes the first dive");
        let other = blueprints
            .camp()
            .and_then(|camp| camp.entrances.iter().find(|(_, d)| *d != fixed.dungeon))
            .map(|(_, d)| d.clone())
            .expect("another entrance");
        let mut state = at_entrance(blueprints, &other, &[]);
        let before = state.now;
        crate::time::take_turn(&mut state, PlayerAction::Descend);
        assert_eq!(state.place, crate::dive::Place::Camp);
        assert_eq!(state.now, before);
        let shut = words(&state, crate::reason::WAY_SHUT);
        assert_eq!(crate::testkit::last_log(&state), shut);

        let refused: Vec<_> = crate::phase::phases(&state)
            .into_iter()
            .filter_map(|view| view.refused)
            .collect();
        assert!(!refused.is_empty());
        assert!(
            refused
                .iter()
                .all(|why| *why == words(&state, crate::reason::SKY_HOLDS))
        );
        let index = (0..)
            .zip(state.blueprints.phases())
            .find(|(_, phase)| phase.key != fixed.phase)
            .map(|(index, _)| index)
            .unwrap();
        crate::time::take_turn(&mut state, PlayerAction::WaitForPhase(index));
        assert_ne!(state.phase, state.blueprints.phases()[index as usize].key);

        // One dive home opens both.
        let player = state.player;
        let mut state = at_entrance(shipped(), &fixed.dungeon, &[]);
        crate::time::take_turn(&mut state, PlayerAction::Descend);
        assert!(matches!(state.place, crate::dive::Place::Floor { .. }));
        crate::dive::ascend(&mut state, player);
        let open = crate::phase::phases(&state);
        assert!(open.iter().all(|view| view.refused.is_none()));
    }

    /// The shipped `FirstSign` vault is met on a first dive, and seeing its thing logs the
    /// shipped `FirstSign` hint.
    #[test]
    fn the_first_sign_is_met_on_the_first_dive_with_its_hint() {
        use crate::input::PlayerAction;
        let blueprints = shipped();
        let fixed = crate::testkit::first_dive(&blueprints);
        let text = blueprints
            .hints()
            .all()
            .iter()
            .find(|hint| hint.trigger == crate::hint::Trigger::FirstSign)
            .map(|hint| hint.text.clone())
            .expect("a shipped hint for the first sign");
        let mut state = at_entrance(blueprints, &fixed.dungeon, &[]);
        crate::time::take_turn(&mut state, PlayerAction::Descend);
        let sign = loop {
            let found = state
                .vaults
                .iter()
                .find(|placed| placed.key == crate::vault::FIRST_DIVE[1])
                .and_then(|placed| placed.things.first().map(|(at, _)| *at));
            if let Some(at) = found {
                break at;
            }
            let crate::dive::Place::Floor { floor, .. } = state.place else {
                panic!("left the dive before the sign");
            };
            let landing = state
                .blueprints
                .dungeon(&fixed.dungeon)
                .is_some_and(|dungeon| dungeon.is_landing(floor));
            assert!(!landing, "no sign above the first landing");
            let stairs = (0..state.map.height)
                .flat_map(|y| (0..state.map.width).map(move |x| (x, y)))
                .find(|&(x, y)| state.map.get(x, y) == Some(&crate::map::Tile::StairsDown))
                .expect("stairs down");
            *state
                .world
                .get::<&mut crate::entity::Position>(state.player)
                .unwrap() = crate::entity::Position {
                x: stairs.0,
                y: stairs.1,
            };
            crate::time::take_turn(&mut state, PlayerAction::Descend);
        };
        let seen = |state: &crate::state::GameState| {
            state
                .log
                .recent_with_kind(10_000)
                .filter(|(line, ..)| **line == text)
                .count()
        };
        assert_eq!(seen(&state), 0, "the hint waits for the sign");
        *state
            .world
            .get::<&mut crate::entity::Position>(state.player)
            .unwrap() = crate::entity::Position {
            x: sign.0,
            y: sign.1,
        };
        state.run(crate::command::Command::UpdateFov);
        assert_eq!(seen(&state), 1);
    }

    /// Dives from the entrance by the stairs until the first way-landing, and returns what each
    /// floor above it held: its vaults, and whether the stairs down are reached from the
    /// arrival without stepping on a given vault's footprint (`None` if it is not there).
    fn dive_to_landing(
        seed: u64,
        records: &[crate::legacy::Record],
        round: &str,
    ) -> (Vec<String>, Option<bool>) {
        use crate::input::PlayerAction;
        let blueprints = shipped();
        let fixed = crate::testkit::first_dive(&blueprints);
        let state = crate::state::GameState::new_in_lineage(seed, blueprints, None, records);
        let mut state = state.unwrap();
        let entrance = state
            .blueprints
            .camp()
            .and_then(|camp| camp.entrances.iter().find(|(_, d)| *d == fixed.dungeon))
            .map(|(at, _)| *at)
            .expect("the camp has that entrance");
        *state
            .world
            .get::<&mut crate::entity::Position>(state.player)
            .unwrap() = crate::entity::Position {
            x: entrance.0,
            y: entrance.1,
        };
        let mut keys = Vec::new();
        let mut went_round = None;
        loop {
            crate::time::take_turn(&mut state, PlayerAction::Descend);
            let crate::dive::Place::Floor { floor, .. } = state.place else {
                panic!("left the dive before the landing");
            };
            if state
                .blueprints
                .dungeon(&fixed.dungeon)
                .is_some_and(|dungeon| dungeon.is_landing(floor))
            {
                return (keys, went_round);
            }
            keys.extend(state.vaults.iter().map(|placed| placed.key.clone()));
            let stairs = (0..state.map.height)
                .flat_map(|y| (0..state.map.width).map(move |x| (x, y)))
                .find(|&(x, y)| state.map.get(x, y) == Some(&crate::map::Tile::StairsDown))
                .expect("stairs down");
            if let Some(vault) = state.vaults.iter().find(|placed| placed.key == round) {
                let start = *state
                    .world
                    .get::<&crate::entity::Position>(state.player)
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
                            && (crate::map::Tile::is_open(state.map.get(at.0, at.1))
                                || state.map.get(at.0, at.1) == Some(&crate::map::Tile::Door))
                        {
                            seen.push(at);
                        }
                    }
                }
                went_round = Some(seen.contains(&stairs));
            }
            *state
                .world
                .get::<&mut crate::entity::Position>(state.player)
                .unwrap() = crate::entity::Position {
                x: stairs.0,
                y: stairs.1,
            };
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
        let first = crate::state::GameState::new_in_lineage(0, shipped(), None, &[]).unwrap();
        let records = [crate::legacy::record(&first, "Old")];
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
        let fixed = shipped()
            .camp()
            .and_then(|camp| camp.first_dive.clone())
            .expect("the shipped camp fixes the first dive");
        let mut state = at_entrance(shipped(), &fixed.dungeon, &[]);
        crate::time::take_turn(&mut state, PlayerAction::Descend);
        assert!(matches!(state.place, crate::dive::Place::Floor { .. }));
        let player = state.player;
        let at = *state
            .world
            .get::<&crate::entity::Position>(player)
            .expect("the player has a position");
        state.map.set(at.x, at.y, Tile::Rope);
        crate::time::take_turn(&mut state, PlayerAction::Ascend);
        assert_eq!(state.place, crate::dive::Place::Camp);
        assert!(!state.kept.first_dive_fixed);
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
        let first = crate::state::GameState::new(3, shipped()).unwrap();
        let record = crate::legacy::record(&first, "Before");
        let state = at_entrance(blueprints, "Castle", std::slice::from_ref(&record));
        assert!(fix(&state).is_none());
        assert!(
            crate::phase::phases(&state)
                .iter()
                .all(|view| view.refused.is_none())
        );
        assert!(crate::dive::fixed_entrance_refusal(&state, state.player).is_none());
    }

    /// The log's lines after the seed, oldest first, hints left out.
    fn opening(state: &crate::state::GameState) -> Vec<String> {
        let mut lines: Vec<String> = state
            .log
            .recent_with_kind(usize::MAX / 2)
            .filter(|(_, _, kind)| *kind != crate::state::LineKind::Hint)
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
        let camp = shipped().camp().cloned().unwrap();
        let scene = camp.scene().expect("the shipped camp has his scene");
        let said: Vec<String> = scene.beats.iter().map(|b| b.text().to_string()).collect();
        let first = crate::state::GameState::new_in_lineage(3, shipped(), None, &[]).unwrap();
        let log = opening(&first);
        assert!(log.starts_with(&said), "{log:?}");
        assert!(!log.contains(&camp.arrival_line), "{log:?}");

        let record = crate::legacy::record(&first, "Before");
        let later = crate::state::GameState::new_in_lineage(
            3,
            shipped(),
            None,
            std::slice::from_ref(&record),
        )
        .unwrap();
        let log = opening(&later);
        assert_eq!(log.first(), Some(&camp.arrival_line), "{log:?}");
        assert!(said.iter().all(|line| !log.contains(line)), "{log:?}");
    }

    #[test]
    fn the_shipped_scene_walks_from_where_he_stands_to_where_he_leaves() {
        let camp = shipped().camp().cloned().unwrap();
        let scene = camp.scene().expect("the shipped camp has his scene");
        assert_eq!(scene.path.first(), Some(&scene.stands));
        assert_eq!(scene.path.last(), Some(&scene.leaves_to));
        for step in scene.path.windows(2) {
            assert_eq!(crate::ranged::distance(step[0], step[1]), 1, "{step:?}");
            assert!(Tile::is_open(camp.map.get(step[1].0, step[1].1)));
        }
    }

    #[test]
    fn a_bad_scene_fails_at_load() {
        let blueprints = test_blueprints();
        let load = |stands: (i32, i32), leaves_to: (i32, i32), beats: Vec<Beat>| {
            let def = CampDef {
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
                walls: crate::surface::Walls::default(),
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
        let mut camp = blueprints.camp().cloned().unwrap();
        camp.first_dive = None;
        let state = at_entrance(blueprints.with_camp(Some(camp)), "Castle", &[]);
        assert!(
            crate::phase::phases(&state)
                .iter()
                .all(|view| view.refused.is_none())
        );
        assert!(crate::dive::fixed_entrance_refusal(&state, state.player).is_none());
    }

    #[test]
    fn a_first_dive_must_name_a_known_phase_and_an_entrance() {
        let blueprints = test_blueprints();
        let def = |phase: &str, dungeon: &str| CampDef {
            arrival: String::new(),
            first_arrival: None,
            layout: vec!["@.1".to_string()],
            entrances: BTreeMap::from([('1', "Test".to_string())]),
            first_dive: Some(FirstDive {
                phase: phase.to_string(),
                dungeon: dungeon.to_string(),
            }),
            walls: crate::surface::Walls::default(),
        };
        let Err(BlueprintError::BadCamp(why)) = parse(def("Nowhere", "Test"), &blueprints) else {
            panic!("unknown phase");
        };
        assert!(why.contains("unknown phase"), "{why}");
    }

    #[test]
    fn the_shipped_camp_loads() {
        let data = crate::testkit::data();
        let blueprints = Blueprints::load(&data).unwrap();
        let camp = blueprints.camp().expect("a camp ships");
        assert!(camp.entrances.iter().any(|(_, dungeon)| dungeon == "Caves"));
    }
}
