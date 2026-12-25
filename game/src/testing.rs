//! Helpers for other crates' tests, behind the `testing` feature that only their dev-dependencies turn on: a frontend's flow test sets up what play would take many turns to reach. Never in play.

use crate::spawn::Spawn;
use crate::state::GameState;
use crate::view::ItemRef;

/// Down to `floor` of the dive the player is on, then one figure of `kind`
/// (0 a hall with pillars, 1 a hall with a pool, 2 the stairs at an approach's
/// end) laid by the floor's own code, whatever the dungeon's `figures` say (the frozen `fixtures/data/` has
/// none). The player stands in the figure's middle with its creatures gone and
/// all round it seen: a frontend's shot of a figure. `None` if it fit nowhere.
pub fn lay_figure(state: &mut GameState, floor: u32, kind: usize) -> Option<(i32, i32)> {
    let crate::dive::Place::Floor {
        dungeon,
        phase,
        dive,
        ..
    } = state.place.clone()
    else {
        return None;
    };
    // A later dive rerolls the floor, for one with room for the figure away
    // from the map's edges, where the camera would stop short of centring it.
    let mut tiles = Vec::new();
    for dive in dive..dive + 40 {
        crate::dive::go(state, dungeon.clone(), phase.clone(), dive, floor);
        let player = state.player();
        let arrival = state
            .part::<crate::entity::Position>(player)
            .map(|at| (at.x, at.y))?;
        let mut terrain = state.board.terrain.clone();
        let mut stream = state.rngs.map.clone();
        let laid = crate::figure::lay(&mut terrain, &mut stream, kind, &[arrival]);
        let (w, h) = (terrain.width, terrain.height);
        let central = !laid.is_empty()
            && laid
                .iter()
                .all(|&(x, y)| (30..w - 30).contains(&x) && (17..h - 17).contains(&y));
        if central {
            state.board.terrain = terrain;
            state.rngs.map = stream;
            tiles = laid;
            break;
        }
    }
    if tiles.is_empty() {
        return None;
    }
    let n = i32::try_from(tiles.len()).ok()?;
    let (sx, sy) = tiles
        .iter()
        .fold((0, 0), |(sx, sy), &(x, y)| (sx + x, sy + y));
    let centre = (sx / n, sy / n);
    // The floor tile nearest the middle: a pool or a pillar may stand there.
    let stand = (0..state.board.terrain.height)
        .flat_map(|y| (0..state.board.terrain.width).map(move |x| (x, y)))
        .filter(|&(x, y)| state.board.terrain.get(x, y) == Some(&crate::map::Tile::Floor))
        .min_by_key(|&(x, y)| (x - centre.0).pow(2) + (y - centre.1).pow(2))?;
    clear_creatures(state);
    for y in stand.1 - 16..=stand.1 + 16 {
        for x in stand.0 - 30..=stand.0 + 30 {
            state.board.memory.seen.set(x, y, true);
        }
    }
    put_player(state, stand);
    Some(stand)
}

/// One of blueprint `name` in the player's pack, as if picked up.
pub fn give(state: &mut GameState, name: &str) -> Option<ItemRef> {
    let player = state.player();
    let thing = state
        .spawn(Spawn::blueprint(name).carried_by(player))
        .ok()?;
    ItemRef::of(state.reads(), thing)
}

/// A smoke pot's patch (radius 2) `ahead` tiles east of the player, drawn as
/// `Smoke.ron` does (the frozen `fixtures/data/` has no `Smoke`): a
/// frontend's shot of smoke.
pub fn lay_smoke(state: &mut GameState, ahead: i32) {
    let Some(from) = state
        .part::<crate::entity::Position>(state.player())
        .map(|p| (p.x, p.y))
    else {
        return;
    };
    let at = (from.0 + ahead, from.1);
    use crate::cell::Rgb;
    use crate::entity::{Appearance, Area, Hits, Lasts, Name, Obscures, Shape};
    use crate::time::Tick;
    let area = Area {
        shape: Shape::Burst { radius: 2 },
        hits: Hits::All,
        falloff: 0,
    };
    for (x, y) in crate::laid::covered(state, area, at) {
        let puff = Spawn::blank()
            .with(Name("smoke".into()))
            .with(Appearance {
                glyph: '▒',
                fg: Rgb(150, 150, 150),
                bg: Rgb(0, 0, 0),
                sprite: None,
            })
            .with(Obscures)
            .with(Lasts {
                start: Tick(0),
                duration: 2000,
            })
            .at(x, y);
        let _ = state.spawn(puff);
    }
}

/// The character holds the way-landing `floor` of `dungeon`, as if a hold were fixed there.
pub fn hold_landing(state: &mut GameState, dungeon: &str, floor: u32) {
    state.kept_mut().held.insert((dungeon.to_string(), floor));
}

/// The player stands at `at`, on whatever is there.
pub fn put_player(state: &mut GameState, at: (i32, i32)) {
    let player = state.player();
    state.stand(player, at);
}

/// A wall sconce on the wall at `at` (docs/plans/fixed-lights.md)
/// drafts it (the frozen `fixtures/data/` has no fixture blueprint): a
/// frontend's shot of a fixture drawn over its wall.
pub fn mount_sconce(state: &mut GameState, at: (i32, i32)) {
    use crate::cell::Rgb;
    use crate::entity::{Appearance, Light, Name};
    let sconce = Spawn::blank()
        .with(Name("wall sconce".into()))
        .with(Appearance {
            glyph: 'Y',
            fg: Rgb(255, 170, 60),
            bg: Rgb(0, 0, 0),
            sprite: None,
        })
        .with(Light {
            radius: 6,
            tint: Rgb(255, 150, 50),
            tint_bp: 3500,
        })
        .at(at.0, at.1);
    let _ = state.spawn(sconce);
}

/// Every light that is carried (no `Position`: a torch in the hero's hand) is
/// put out, so a shot of a fixed light shows only that light's pool.
pub fn snuff_held_lights(state: &mut GameState) {
    use crate::entity::{Light, Position};
    let held: Vec<_> = state
        .select::<(hecs::Entity, &Light)>()
        .without::<&Position>()
        .iter()
        .map(|(entity, _)| entity)
        .collect();
    for entity in held {
        state.forget::<Light>(entity);
    }
}

/// Width and height of the room `lay_pit` makes.
pub const PIT_ROOM: (i32, i32) = (19, 13);

/// A walled corridor from `at` east, `DARK_HALL` long, the player at its west
/// end with their light put out and a goblin scout, torch lit, down it: what a
/// doused player sees of a lit creature, the near dark dim beside it. All of it
/// seen; nothing else in it. Returns the scout's tile.
pub fn lay_dark_hall(state: &mut GameState, at: (i32, i32)) -> Option<(i32, i32)> {
    use crate::map::Tile;
    let doomed: Vec<hecs::Entity> = state
        .select::<(hecs::Entity, &crate::entity::Position)>()
        .iter()
        .filter(|(e, p)| {
            *e != state.player()
                && (at.0 - 2..at.0 + DARK_HALL + 2).contains(&p.x)
                && (at.1 - 2..at.1 + 3).contains(&p.y)
        })
        .map(|(e, _)| e)
        .collect();
    for e in doomed {
        state.drop_entity(e);
    }
    for y in -1..=1 {
        for x in -1..=DARK_HALL {
            let wall = y != 0 || x == -1 || x == DARK_HALL;
            let tile = if wall { Tile::Wall } else { Tile::Floor };
            state.board.terrain.set(at.0 + x, at.1 + y, tile);
            state.board.memory.seen.set(at.0 + x, at.1 + y, true);
        }
    }
    snuff_held_lights(state);
    put_player(state, at);
    let scout = (at.0 + 7, at.1);
    state
        .spawn(Spawn::blueprint("GoblinScout").at(scout.0, scout.1))
        .ok()?;
    Some(scout)
}

/// Length of the corridor `lay_dark_hall` makes.
pub const DARK_HALL: i32 = 17;

/// A walled `PIT_ROOM` at `at` with a 7 × 7 chasm in its middle, the rest plain
/// floor, all of it seen and nothing else in it. Returns the floor tile beside
/// the pit's west edge, where the player stands: a frontend's shot of what a
/// chasm's inside looks like, which a rift 1 or 2 wide has none of.
pub fn lay_pit(state: &mut GameState, at: (i32, i32)) -> (i32, i32) {
    use crate::map::Tile;
    let (w, h) = PIT_ROOM;
    let doomed: Vec<hecs::Entity> = state
        .select::<(hecs::Entity, &crate::entity::Position)>()
        .iter()
        .filter(|(e, p)| {
            *e != state.player()
                && (at.0..at.0 + w).contains(&p.x)
                && (at.1..at.1 + h).contains(&p.y)
        })
        .map(|(e, _)| e)
        .collect();
    for e in doomed {
        state.drop_entity(e);
    }
    for y in at.1 - 8..at.1 + h + 8 {
        for x in at.0 - 8..at.0 + w + 8 {
            state.board.memory.seen.set(x, y, false);
        }
    }
    for y in 0..h {
        for x in 0..w {
            let edge = x == 0 || y == 0 || x == w - 1 || y == h - 1;
            let pit = (6..13).contains(&x) && (3..10).contains(&y);
            let tile = if edge {
                Tile::Wall
            } else if pit {
                Tile::Chasm
            } else {
                Tile::Floor
            };
            state.board.terrain.set(at.0 + x, at.1 + y, tile);
            state.board.memory.seen.set(at.0 + x, at.1 + y, true);
        }
    }
    (at.0 + 4, at.1 + h / 2)
}

/// Width and height of the room `lay_shapes` makes: four 18 × 9 rooms that
/// share their walls, 35 × 17 in all.
pub const SHAPES_ROOM: (i32, i32) = (35, 17);

/// A walled 35 × 17 arena with its top-left at `at`, in four rooms that meet
/// at an opening in the middle, each holding one shape made by the floor's own
/// code: a rift (top left), a pool (top right), a glade (bottom left) and a
/// rubble fall (bottom right). Everything that stood in it is gone, all of it
/// counts as seen, and the player stands in the opening. Where the player
/// stands: a frontend's shot of the shapes.
pub fn lay_shapes(state: &mut GameState, at: (i32, i32), seed: u64) -> (i32, i32) {
    use crate::map::Tile;
    const STRIDE: (i32, i32) = (17, 8);
    let (w, h) = SHAPES_ROOM;
    let doomed: Vec<hecs::Entity> = state
        .select::<(hecs::Entity, &crate::entity::Position)>()
        .iter()
        .filter(|(e, p)| {
            *e != state.player()
                && (at.0..at.0 + w).contains(&p.x)
                && (at.1..at.1 + h).contains(&p.y)
        })
        .map(|(e, _)| e)
        .collect();
    for e in doomed {
        state.drop_entity(e);
    }
    // What the real floor showed around the arena is forgotten, so the shot
    // holds the arena and nothing outside its walls.
    for y in at.1 - 8..at.1 + h + 8 {
        for x in at.0 - 8..at.0 + w + 8 {
            state.board.memory.seen.set(x, y, false);
        }
    }
    let rooms = [
        (Tile::Chasm, (0, 0)),
        (Tile::DeepWater, (1, 0)),
        (Tile::Grass, (0, 1)),
        (Tile::Rubble, (1, 1)),
    ];
    for (tile, (cx, cy)) in rooms {
        let room = crate::dive::sample_room(tile, STRIDE.0 + 1, STRIDE.1 + 1, seed);
        for y in 0..room.height {
            for x in 0..room.width {
                let Some(&t) = room.get(x, y) else { continue };
                let (wx, wy) = (at.0 + cx * STRIDE.0 + x, at.1 + cy * STRIDE.1 + y);
                state.board.terrain.set(wx, wy, t);
                state.board.memory.seen.set(wx, wy, true);
            }
        }
    }
    let middle = (at.0 + STRIDE.0, at.1 + STRIDE.1);
    for dy in -1..=1 {
        for dx in -1..=1 {
            state
                .board
                .terrain
                .set(middle.0 + dx, middle.1 + dy, Tile::Floor);
        }
    }
    middle
}

/// The creature at `at` left open (an `OffBalance` on it, as a trip leaves
/// it): a frontend's shot of the `!` over it. Whether one stood there.
pub fn unbalance(state: &mut GameState, at: (i32, i32)) -> bool {
    let Some(creature) = crate::technique::creature_at(state, at) else {
        return false;
    };
    if let Some(reeling) = state.blueprints.id("OffBalance") {
        state.run(
            crate::verbs::ApplyEffect {
                target: creature,
                blueprint: reeling,
                giver: None,
            }
            .into(),
        );
    }
    state.fx_mut().clear();
    true
}

/// `count` of blueprint `name` asleep (`Sleeps` with this `hears`, no ambush
/// bonus), lying together: the first on the nearest open, empty tile in the
/// player's view (not in grass, which hides who lies in it) at least `from`
/// tiles from the player, the rest on the nearest such tiles to it, each ring
/// by rows. A sleeping group to explore round or to look at: in view, because
/// a run walks round only the sleepers it sees, and together, so there is a
/// side of it to pass to. Where each lies.
pub fn sleeping_group(
    state: &mut GameState,
    name: &str,
    hears: i32,
    from: i32,
    count: usize,
) -> Vec<(i32, i32)> {
    sleeping_group_toward(state, name, hears, from, count, (0, 0))
}

/// `sleeping_group`, its first sleeper on the player's `toward` side (a sign
/// per axis, 0 for either): a group lying where a run will pass it.
pub fn sleeping_group_toward(
    state: &mut GameState,
    name: &str,
    hears: i32,
    from: i32,
    count: usize,
    toward: (i32, i32),
) -> Vec<(i32, i32)> {
    let Some(me) = state
        .part::<crate::entity::Position>(state.player())
        .map(|pos| (pos.x, pos.y))
    else {
        return Vec::new();
    };
    let far = |at: (i32, i32), to: (i32, i32)| (at.0 - to.0).abs().max((at.1 - to.1).abs());
    let fits = |state: &GameState, (x, y): (i32, i32)| {
        far((x, y), me) >= from
            && crate::map::Tile::is_open(state.board.terrain.get(x, y))
            && crate::map::Tile::is_transparent(state.board.terrain.get(x, y))
            && state.board.memory.visible.get(x, y) == Some(&true)
            && !state.at((x, y)).occupied()
    };
    // Tiles round `center` from ring `start` outward, each ring by rows.
    let reach = state.board.terrain.width.max(state.board.terrain.height);
    let rings = move |center: (i32, i32), start: i32| {
        (start..=start + reach).flat_map(move |ring| {
            (center.1 - ring..=center.1 + ring).flat_map(move |y| {
                (center.0 - ring..=center.0 + ring)
                    .map(move |x| (x, y))
                    .filter(move |&at| far(at, center) == ring)
            })
        })
    };
    let side = |at: (i32, i32)| {
        (at.0 - me.0).signum() * toward.0 >= toward.0.abs()
            && (at.1 - me.1).signum() * toward.1 >= toward.1.abs()
    };
    let Some(first) = rings(me, from).find(|&at| side(at) && fits(state, at)) else {
        return Vec::new();
    };
    let mut placed = Vec::new();
    for at in std::iter::once(first).chain(rings(first, 1)) {
        if placed.len() == count {
            break;
        }
        if fits(state, at) {
            let spawn = Spawn::blueprint(name)
                .at(at.0, at.1)
                .with(crate::entity::Sleeps { hears, hit_bp: 0 })
                .with(crate::entity::Dozing);
            if state.spawn(spawn).is_ok() {
                placed.push(at);
            }
        }
    }
    placed
}

/// `hostile_along`, and the creature gets the `Opportunist` part: the frozen
/// `fixtures/data/` creatures lack it, so `front` flow tests of the free-blow
/// warning (docs/plans/opportunity.md) call this instead of regenerating them.
pub fn opportunist_along(
    state: &mut GameState,
    name: &str,
    dir: (i32, i32),
    reach: i32,
) -> Option<(i32, i32)> {
    let at = hostile_along(state, name, dir, reach)?;
    let foe = state
        .select::<(hecs::Entity, &crate::entity::Position)>()
        .iter()
        .find(|(entity, pos)| (pos.x, pos.y) == at && *entity != state.player())
        .map(|(entity, _)| entity)?;
    state.give(foe, crate::entity::Opportunist);
    Some(at)
}

/// One of blueprint `name`, awake, on the open tile furthest from the player
/// along `dir` (a unit step) within `reach` tiles, with a clear line to the
/// player; an archer's quiver is stocked. Where it stands: a hostile whose
/// forecast to look at.
pub fn hostile_along(
    state: &mut GameState,
    name: &str,
    dir: (i32, i32),
    reach: i32,
) -> Option<(i32, i32)> {
    let me = state
        .part::<crate::entity::Position>(state.player())
        .map(|pos| (pos.x, pos.y))?;
    let mut spot = None;
    for step in 1..=reach {
        let at = (me.0 + dir.0 * step, me.1 + dir.1 * step);
        if !crate::map::Tile::is_open(state.board.terrain.get(at.0, at.1)) {
            break;
        }
        spot = Some(at);
    }
    let at = spot?;
    let hostile = state.spawn(Spawn::blueprint(name).at(at.0, at.1)).ok()?;
    let quiver = crate::equipment::equipped(state.reads(), hostile)
        .into_iter()
        .map(|(item, _)| item)
        .find(|&item| {
            state
                .entity(item)
                .is_some_and(|view| view.has::<crate::entity::Quiver>())
        });
    if let Some(quiver) = quiver {
        for _ in 0..4 {
            let _ = state.spawn(Spawn::blueprint("Arrow").carried_by(quiver));
        }
    }
    Some(at)
}

/// Queues a martial spark for the player, as a full meter would: a frontend's
/// flow test sees it told without earning the charge.
pub fn spark(state: &mut GameState) {
    let learner = state.player();
    state
        .commands_mut()
        .push_back(crate::command::Command::Spark {
            learner,
            domain: crate::skill::Domain::Martial,
        });
}

/// Sets the player's `skill` (by name) to `level`, as if risen to it: a
/// frontend's flow test brings an idea to half its requirements. Whether the
/// skill exists and the player learns.
pub fn set_skill(state: &mut GameState, skill: &str, level: u32) -> bool {
    let Some(id) = state.blueprints.skills().id(skill) else {
        return false;
    };
    let player = state.player();
    let Some(mut skills) = state
        .part::<crate::entity::Skills>(player)
        .map(|s| (*s).clone())
    else {
        return false;
    };
    skills.set(id, crate::skill::xp_for(level));
    state.give(player, skills);
    true
}

/// The first dive's sign (a `BlueFlame` of the `FirstSign` vault) on the open
/// tile furthest from the player along `dir` within `reach`: a frontend's flow
/// test of the first sign coming into view. Where it lies.
pub fn lay_sign(state: &mut GameState, dir: (i32, i32), reach: i32) -> Option<(i32, i32)> {
    let me = crate::fx::player_at(state)?;
    let mut spot = None;
    for step in 1..=reach {
        let at = (me.0 + dir.0 * step, me.1 + dir.1 * step);
        if !crate::map::Tile::is_open(state.board.terrain.get(at.0, at.1)) {
            break;
        }
        spot = Some(at);
    }
    let at = spot?;
    let thing = crate::vault::Thing {
        blueprint: Some("BlueFlame".into()),
        ..Default::default()
    };
    state
        .spawn(Spawn::blueprint("BlueFlame").at(at.0, at.1))
        .ok()?;
    state.vaults_mut().push(crate::vault::Placed {
        key: crate::vault::FIRST_DIVE[1].into(),
        footprint: vec![at],
        things: vec![(at, thing)],
    });
    Some(at)
}

/// Down to `floor` of the dive with the Caves' deep as `data/` has it (docs/plans/strata.md):
/// mirrored by `[(6, 0), (7, 90), (9, 100)]`, even walls from floor 7, figures and the stairs'
/// approach as the curves say (the frozen `fixtures/data/` has none of it). Creatures gone and
/// the whole floor seen: a frontend's shot of a floor whole, the symmetry being the point.
/// `false` if the player is not on a cave floor.
pub fn mirrored_deep(state: &mut GameState, floor: u32) -> bool {
    let crate::dive::Place::Floor {
        dungeon,
        phase,
        dive,
        ..
    } = state.place.clone()
    else {
        return false;
    };
    let mut dungeons: std::collections::BTreeMap<String, crate::dungeon::Dungeon> =
        crate::dungeon::all(&state.blueprints)
            .map(|(key, found)| (key.to_string(), found.clone()))
            .collect();
    let Some(found) = dungeons.get_mut(&dungeon) else {
        return false;
    };
    let crate::dungeon::Generator::Cave(params) = &mut found.generator else {
        return false;
    };
    params.mirror = crate::dungeon::Amount::Curve(vec![(6, 0), (7, 90), (9, 100)]);
    found.walls = crate::dungeon::ByDepth::ByFloor(vec![
        (1, crate::surface::Walls::Rock),
        (7, crate::surface::Walls::Even),
    ]);
    found.figures = crate::dungeon::Amount::Curve(vec![(4, 0), (5, 1), (9, 5)]);
    found.approach_stairs = 7;
    let Ok(blueprints) = crate::dungeon::with_dungeons(state.blueprints.clone(), dungeons) else {
        return false;
    };
    state.blueprints = blueprints;
    crate::dive::go(state, dungeon, phase, dive, floor);
    clear_creatures(state);
    for y in 0..state.board.terrain.height {
        for x in 0..state.board.terrain.width {
            state.board.memory.seen.set(x, y, true);
        }
    }
    true
}

/// Down to `floor` of the dive, its map replaced by a warren (the frozen `fixtures/data/` has
/// none) with one barricade across a tunnel's mouth; the player stands two tiles from it with
/// all round it seen and the creatures gone: a frontend's shot of a barricade. Returns the
/// barricade's tile, `None` if no warren had a tunnel mouth.
pub fn lay_barricade(state: &mut GameState, floor: u32) -> Option<(i32, i32)> {
    let crate::dive::Place::Floor {
        dungeon,
        phase,
        dive,
        ..
    } = state.place.clone()
    else {
        return None;
    };
    crate::dive::go(state, dungeon, phase, dive, floor);
    let params = crate::CaveParams {
        wall_chance: crate::dungeon::Amount::Flat(52),
        warren: crate::dungeon::Amount::Flat(6),
        mirror: crate::dungeon::Amount::Flat(0),
        iterations: 5,
        wall_birth: 5,
        wall_survival: 4,
        min_floor_fraction: 0.35,
        width: state.board.terrain.width,
        height: state.board.terrain.height,
    };
    for seed in 0..60 {
        let (mut terrain, stream) = crate::generate_cave(seed, &params, floor);
        let mouths: Vec<(i32, i32)> = (0..terrain.height)
            .flat_map(|y| (0..terrain.width).map(move |x| (x, y)))
            .filter(|&(x, y)| crate::zone::is_mouth(&terrain, x, y))
            .collect();
        let Some(&at) = mouths.get(mouths.len() / 2) else {
            continue;
        };
        terrain.set(at.0, at.1, crate::map::Tile::Rubble);
        let stand = (-2..=2)
            .flat_map(|dy| (-2..=2).map(move |dx| (at.0 + dx, at.1 + dy)))
            .filter(|&(x, y)| terrain.get(x, y) == Some(&crate::map::Tile::Floor))
            .min_by_key(|&(x, y)| ((x - at.0).pow(2) + (y - at.1).pow(2) - 4).abs())?;
        state.board.terrain = terrain;
        state.rngs.map = stream;
        clear_creatures(state);
        for y in at.1 - 16..=at.1 + 16 {
            for x in at.0 - 30..=at.0 + 30 {
                state.board.memory.seen.set(x, y, true);
            }
        }
        put_player(state, stand);
        return Some(at);
    }
    None
}

/// Every creature but the player is gone, as if it had never been: a
/// frontend's flow test ends a fight without fighting it.
pub fn clear_creatures(state: &mut GameState) {
    let gone: Vec<hecs::Entity> = state
        .select::<(
            hecs::Entity,
            &crate::entity::Health,
            &crate::entity::Position,
        )>()
        .iter()
        .filter(|(e, ..)| *e != state.player())
        .map(|(e, ..)| e)
        .collect();
    for entity in gone {
        state.drop_entity(entity);
    }
}

/// Everything asleep wakes, as if each had been struck.
pub fn wake_all(state: &mut GameState) {
    let sleepers: Vec<hecs::Entity> = state
        .select::<hecs::Entity>()
        .with::<&crate::entity::Dozing>()
        .iter()
        .collect();
    for actor in sleepers {
        state.run(
            crate::verbs::Wake {
                actor,
                harmed: false,
            }
            .into(),
        );
    }
}
