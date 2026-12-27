//! Starting a game: the named starts, which name the systems; core's `GameState::empty` takes the
//! registrations. Free functions over core's API, since a rule is no inherent method of a core
//! type.

mod populate;

use crate::base::resolve::Mutate;
use crate::blueprint::{BlueprintError, Blueprints};
use crate::entity::Position;
use crate::map::Terrain;
use crate::rng::Rngs;
use crate::state::GameState;

#[cfg(test)]
pub(crate) use populate::{occupied, place, place_vault_things};
pub(crate) use populate::{populate, stock_quivers, stock_quivers_of};

/// The first floor of the first dungeon (`dive::build`), filled from
/// the dungeon's spawn table by the spawn stream.
pub fn new(seed: u64, blueprints: Blueprints) -> Result<GameState, BlueprintError> {
    new_as(seed, blueprints, None)
}

/// `new`, the player starting as `origin` (a key in `data/origins.ron`;
/// `None` for the first). The world is the same for every origin.
pub fn new_as(
    seed: u64,
    blueprints: Blueprints,
    origin: Option<&str>,
) -> Result<GameState, BlueprintError> {
    new_in_lineage(seed, blueprints, origin, &[])
}

/// `new_as`, finding at camp the ruins of the lineage's past lives
/// (`records`, newest first; docs/plans/legacy.md). Records are an input
/// like the seed: the same ones give the same game.
pub fn new_in_lineage(
    seed: u64,
    blueprints: Blueprints,
    origin: Option<&str>,
    records: &[crate::legacy::Record],
) -> Result<GameState, BlueprintError> {
    let lineage = crate::legacy::Lineage {
        records: records.to_vec(),
        ..Default::default()
    };
    new_of(seed, blueprints, origin, &lineage)
}

/// `new_in_lineage` from the whole lineage file: its lives and the camp they grew, which
/// the camp floor is built from (docs/specs/camp-generation.md, The stored camp).
pub fn new_of(
    seed: u64,
    blueprints: Blueprints,
    origin: Option<&str>,
    lineage: &crate::legacy::Lineage,
) -> Result<GameState, BlueprintError> {
    let records = lineage.records.as_slice();
    // Time has passed since the last life: the camp has declined by the gap's size and the
    // purse drained, before this life finds either.
    let (camp, purse) =
        crate::legacy::after_gap(seed, &blueprints, records, &lineage.camp, &lineage.purse);
    let purse = &purse;
    let mut state = bare_in(seed, blueprints, origin, &camp)?;
    // What an earlier life was shown, this one has seen.
    let kept = state.beside().kept;
    // The camp's coin outlives whoever brought it.
    kept.purse = purse.clone();
    kept.hints.extend(
        records
            .iter()
            .flat_map(|record| record.hints.iter().cloned()),
    );
    // What an earlier life met and brought home, this one knows.
    kept.met_guardians.extend(
        records
            .iter()
            .flat_map(|record| record.met_guardians.iter().cloned()),
    );
    kept.known_relics.extend(
        records
            .iter()
            .flat_map(|record| record.brought_home.iter().cloned()),
    );
    // A lineage's first character is held to the camp's first dive.
    kept.first_dive_fixed = records.is_empty();
    // The last life's spent holds lie where it fixed them, as signs (`remains::lay`).
    kept.signs.extend(lineage.signs.iter().cloned());
    // Their box waits at the inn for this life alone; `build_ruins` lays its tally.
    kept.left_box = lineage.left_box.clone();
    kept.keeper = lineage.keeper;
    // If nobody came home while the first character lived, she is here by now; either way she
    // speaks after the camp's own line (`populate`), so what she says is kept until it is logged.
    let known = kept.keeper.is_some();
    let arriving = crate::base::telling::keeper::arrive(&mut state);
    populate(&mut state)?;
    let said = match records.first() {
        Some(last) if known => {
            let heard = crate::legacy::heard_at_inn(&state, last);
            crate::base::telling::keeper::greet(&state, heard)
        }
        _ => arriving,
    };
    for line in said {
        state.log.push_kind(line, crate::state::LineKind::Speech);
    }
    crate::legacy::build_ruins(&mut state, records)?;
    let deepest = crate::legacy::deepest(records);
    state.give(state.player(), deepest);
    let bar = crate::legacy::bar(&state.blueprints, records);
    state.give(state.player(), bar);
    Ok(state)
}

/// Just the starting place and the player: camp if the content has one,
/// else the first dungeon's first floor, on its stairs up. No other
/// entities.
pub fn bare(seed: u64, blueprints: Blueprints) -> Result<GameState, BlueprintError> {
    bare_as(seed, blueprints, None)
}

/// A developer's shortcut (`gui --bottom`): dives straight to a bottom
/// and stands the player beside its guardian (`dive::to_bottom`).
pub fn to_bottom(state: &mut GameState) -> bool {
    crate::dive::to_bottom(state)
}

/// `bare`, the player starting as `origin`.
pub fn bare_as(
    seed: u64,
    blueprints: Blueprints,
    origin: Option<&str>,
) -> Result<GameState, BlueprintError> {
    bare_in(
        seed,
        blueprints,
        origin,
        &crate::camp::CampLayout::default(),
    )
}

/// `bare_as`, its camp grown as `layout` (the lineage's) says.
fn bare_in(
    seed: u64,
    blueprints: Blueprints,
    origin: Option<&str>,
    layout: &crate::camp::CampLayout,
) -> Result<GameState, BlueprintError> {
    if let Some(camp) = crate::camp::camp(&blueprints) {
        let start = crate::dive::start(seed, camp, layout);
        let mut rngs = Rngs::new(seed, 0);
        rngs.map = start.map_stream;
        rngs.spawn = start.spawn_stream;
        let (x, y) = start.arrival;
        let mut state = with_map(seed, rngs, start.map, Position { x, y }, blueprints, origin)?;
        state.place = crate::dive::Place::Camp;
        crate::camp::set_layout(&mut state, layout.clone());
        return Ok(state);
    }
    let dungeon = crate::dungeon::first(&blueprints)
        .ok_or(BlueprintError::NoDungeon)?
        .to_string();
    let found = crate::dungeon::dungeon(&blueprints, &dungeon)
        .ok_or(BlueprintError::NoDungeon)?
        .clone();
    let phase = crate::phase::list(&blueprints)
        .first()
        .map(|phase| phase.key.clone())
        .unwrap_or_default();
    let floor = crate::dive::build(
        seed,
        &found,
        &dungeon,
        &phase,
        1,
        1,
        Some(&crate::base::vault::Stamp {
            vaults: crate::vault::vaults(&blueprints),
            rarities: blueprints.rarities(),
            first: false,
        }),
    );
    let mut rngs = Rngs::new(seed, 0);
    rngs.map = floor.map_stream;
    rngs.spawn = floor.spawn_stream;
    let (x, y) = floor.arrival;
    let mut state = with_map(seed, rngs, floor.map, Position { x, y }, blueprints, origin)?;
    let board = &mut state.beside().board;
    board.vaults = floor.vaults;
    board.halls = floor.halls;
    state.place = crate::dive::Place::Floor {
        dungeon,
        phase,
        dive: 1,
        floor: 1,
    };
    Ok(state)
}

pub(crate) fn with_map(
    seed: u64,
    rngs: Rngs,
    terrain: Terrain,
    player_at: Position,
    blueprints: Blueprints,
    origin: Option<&str>,
) -> Result<GameState, BlueprintError> {
    // The first dungeon until the caller says where this is.
    let first_phase = crate::phase::list(&blueprints)
        .first()
        .map(|phase| phase.key.clone())
        .unwrap_or_default();
    let place = crate::dive::Place::Floor {
        dungeon: crate::dungeon::first(&blueprints)
            .unwrap_or_default()
            .to_string(),
        phase: first_phase.clone(),
        dive: 1,
        floor: 1,
    };
    let mut state = GameState::empty(
        seed,
        terrain,
        rngs,
        blueprints,
        place,
        first_phase,
        event_registry(),
        crate::assembly::route::ROUTING,
    );
    state.log.push(format!("Seed: {seed}"));
    let player = crate::base::origin::spawn_player(&mut state, origin, player_at)?;
    state.seat_player(player);
    state.give(state.player(), crate::telling::Ledger::default());
    stock_quivers(&mut state)?;
    crate::fov::update(&mut state);
    Ok(state)
}

/// Every event handler in the game. Handlers are code, so a loaded save
/// rebuilds this rather than persisting it.
pub(crate) fn event_registry() -> crate::event::EventRegistry {
    let mut events = crate::event::EventRegistry::new();
    crate::combat::register(&mut events);
    crate::spell::register(&mut events);
    crate::style::register(&mut events);
    crate::sleep::register(&mut events);
    crate::ai::register(&mut events);
    crate::laid::register(&mut events);
    crate::opportunity::register(&mut events);
    #[cfg(test)]
    crate::testkit::register(&mut events);
    events
}
