//! What the player sees of the world.

use hecs::Entity;

use crate::camera::camera;
use crate::cell::{Cell, Rgb};
use crate::entity::{Appearance, Item, Position, SpawnSeq};
use crate::map::{Grid, Tile};
use crate::state::GameState;

/// A `width` × `height` view through the camera following the player
/// (`camera::camera`). Visible tiles show terrain and whatever stands there;
/// remembered tiles show the terrain and the item last seen there, dimmed;
/// never-seen tiles and padding outside the zone stay blank. The player's
/// held light is baked into the colours (`light`).
pub fn render_view(state: &GameState, width: i32, height: i32) -> Grid<Cell> {
    let (mut cells, light) =
        crate::light::render_layers(state, width, height, crate::light::Flicker::REST).flat();
    for y in 0..cells.height {
        for x in 0..cells.width {
            if let (Some(cell), Some(Some(lit))) = (cells.get_mut(x, y), light.get(x, y)) {
                cell.fg = crate::light::tint(cell.fg, *lit);
                cell.bg = crate::light::tint(cell.bg, *lit);
            }
        }
    }
    cells
}

/// `render_view` before light and without the creatures (`creatures`): the
/// ground, with the items and things like a ruin on it.
pub(crate) fn render_ground(state: &GameState, width: i32, height: i32) -> Grid<Cell> {
    let camera = camera(state, width, height);
    // The phase's grade (ADR 0032) is laid on every world cell's colour as it
    // is made; the marks below (telegraph, intent) are the game speaking and
    // set backgrounds only, so they keep their colour. Unseen ground and
    // remembered ground are the palette's dark.
    let palette = crate::phase::palette(state);
    let mut grid = Grid::new(
        camera.width,
        camera.height,
        Cell {
            glyph: ' ',
            fg: Rgb(200, 200, 200),
            bg: palette.dark,
            sprite: None,
        },
    );
    let tiles = state.blueprints.tiles();
    let flag = |flags: &Grid<bool>, x, y| flags.get(x, y) == Some(&true);
    let (salt, walls) = crate::surface::of_place(state);
    for screen_y in 0..camera.height {
        for screen_x in 0..camera.width {
            let (x, y) = camera.screen_to_world((screen_x, screen_y));
            let visible = flag(&state.ground.memory.visible, x, y);
            if !visible && !flag(&state.ground.memory.seen, x, y) {
                continue;
            }
            let tile = state.ground.map.get(x, y).copied().unwrap_or(Tile::Wall);
            let (glyph, fg) = terrain_look(tile);
            // Floor, wall and chasm draw their still look (docs/plans/
            // terrain-look.md): a glyph, and a shade of the colour above.
            let (glyph, fg) = crate::surface::look(&state.ground.map, (x, y), salt, walls).map_or(
                (glyph, fg),
                |look| {
                    let shaded = |c: u8| (u16::from(c) * u16::from(look.shade) / 100) as u8;
                    (look.glyph, Rgb(shaded(fg.0), shaded(fg.1), shaded(fg.2)))
                },
            );
            let remembered = state
                .ground
                .memory
                .remembered_items
                .get(x, y)
                .and_then(Option::as_ref)
                .filter(|_| !visible);
            let (glyph, fg) = remembered.map_or((glyph, fg), |look| (look.glyph, look.fg));
            // The tile's own colour, dimmed and varied by position, lies
            // under it: floor, wall and water then read apart at a glance.
            let bg = wash(fg, (x, y));
            let fg = palette.world(fg);
            let bg = palette.world(bg);
            if let Some(cell) = grid.get_mut(screen_x, screen_y) {
                cell.glyph = glyph;
                cell.fg = if visible { fg } else { palette.remember(fg) };
                cell.bg = if visible { bg } else { palette.remember(bg) };
                cell.sprite = tiles.terrain(tile).filter(|_| visible);
            }
        }
    }

    mark_danger(&mut grid, state, &camera);

    // Items, then things like a ruin: the ground a creature stands over. A
    // thing on a wall (a sconce) is not ground: it leaves the wall's glyph,
    // and `mounted` lists it to draw over the wall.
    let mut shown: Vec<(Position, Cell, u8)> = state
        .select::<(
            &Position,
            &Appearance,
            Option<&Item>,
            Option<&crate::entity::Health>,
        )>()
        .iter()
        .filter(|(pos, _, item, creature)| {
            (item.is_some()
                || (creature.is_none() && Tile::is_open(state.ground.map.get(pos.x, pos.y))))
                && flag(&state.ground.memory.visible, pos.x, pos.y)
                && !crate::fov::hidden_in_grass(state, **pos)
        })
        .map(|(pos, look, item, _)| {
            let shows = Cell {
                glyph: look.glyph,
                fg: palette.world(look.fg),
                bg: look.bg,
                sprite: look.sprite.as_deref().and_then(|name| tiles.id(name)),
            };
            (*pos, shows, u8::from(item.is_none()))
        })
        .collect();
    shown.sort_by_key(|&(_, _, layer)| layer);
    for (pos, shows, _) in shown {
        let (screen_x, screen_y) = camera.world_to_screen((pos.x, pos.y));
        if let Some(cell) = grid.get_mut(screen_x, screen_y) {
            cell.glyph = shows.glyph;
            cell.fg = shows.fg;
            // No sprite of its own: its glyph, not the ground's sprite.
            cell.sprite = shows.sprite;
        }
    }

    grid
}

/// The things on a wall in view (a sconce, a mounted torch: no `Item`, no
/// `Health`, on a tile that is not `Tile::is_open`), each to be drawn over
/// its wall, never in place of it (docs/plans/fixed-lights.md, Decisions).
pub(crate) fn mounted(state: &GameState, width: i32, height: i32) -> Vec<crate::light::Mounted> {
    let camera = camera(state, width, height);
    let palette = crate::phase::palette(state);
    let tiles = state.blueprints.tiles();
    state
        .select::<(&Position, &Appearance)>()
        .without::<&Item>()
        .without::<&crate::entity::Health>()
        .iter()
        .filter(|(pos, _)| {
            state.ground.memory.visible.get(pos.x, pos.y) == Some(&true)
                && !Tile::is_open(state.ground.map.get(pos.x, pos.y))
        })
        .map(|(pos, look)| crate::light::Mounted {
            at: camera.world_to_screen((pos.x, pos.y)),
            glyph: look.glyph,
            fg: palette.world(look.fg),
            sprite: look.sprite.as_deref().and_then(|name| tiles.id(name)),
        })
        .collect()
}

/// The creatures in view, each as the cell it draws over the ground, in the
/// order the world holds them (a later one is drawn over an earlier one on
/// the same tile). Split from the ground so a frontend can move them.
pub(crate) fn creatures(state: &GameState, width: i32, height: i32) -> Vec<crate::light::Creature> {
    let camera = camera(state, width, height);
    let palette = crate::phase::palette(state);
    let tiles = state.blueprints.tiles();
    state
        .select::<(
            hecs::Entity,
            &Position,
            &Appearance,
            &SpawnSeq,
            &crate::entity::Health,
            Option<&crate::entity::Dozing>,
        )>()
        .without::<&Item>()
        .iter()
        .filter(|(_, pos, ..)| {
            state.ground.memory.visible.get(pos.x, pos.y) == Some(&true)
                && !crate::fov::hidden_in_grass(state, **pos)
        })
        .map(
            |(entity, pos, look, who, _, asleep)| crate::light::Creature {
                at: (pos.x, pos.y),
                screen: camera.world_to_screen((pos.x, pos.y)),
                who: *who,
                cell: creature_cell(look, asleep.is_some(), &palette, tiles),
                open: !crate::effect::openings(state.reads(), entity, state.now).is_empty(),
            },
        )
        .collect()
}

/// What a figure that is no creature draws as, under the current phase's
/// grade: a scene's figure (docs/plans/first-scene.md), which a frontend lays
/// on the map itself since there is no entity to render.
pub fn figure_cell(state: &GameState, look: &Appearance) -> Cell {
    creature_cell(
        look,
        false,
        &crate::phase::palette(state),
        state.blueprints.tiles(),
    )
}

/// What a creature with this `look` draws as.
fn creature_cell(
    look: &Appearance,
    asleep: bool,
    palette: &crate::phase::Palette,
    tiles: &crate::tiles::Tiles,
) -> Cell {
    Cell {
        glyph: look.glyph,
        // A sleeper's glyph is dimmed: it isn't doing anything.
        fg: if asleep {
            dim(palette.world(look.fg))
        } else {
            palette.world(look.fg)
        },
        bg: look.bg,
        sprite: look.sprite.as_deref().and_then(|name| tiles.id(name)),
    }
}

/// What `entity` draws as now, for an effect that outlives it (a death).
pub(crate) fn glyph_of(state: &GameState, entity: Entity) -> Option<Cell> {
    let look = state.part::<Appearance>(entity)?;
    let asleep = state
        .entity(entity)
        .is_some_and(|view| view.satisfies::<&crate::entity::Dozing>());
    Some(creature_cell(
        &look,
        asleep,
        &crate::phase::palette(state),
        state.blueprints.tiles(),
    ))
}

/// The ground a wind-up will strike.
pub const TELEGRAPH_BG: Rgb = Rgb(110, 20, 20);

/// The ground a hostile's forecast shot, spell or technique would strike:
/// dimmer than `TELEGRAPH_BG` and ochre, not red, so a promised blow stands
/// out from a forecast one.
pub const INTENT_BG: Rgb = Rgb(70, 50, 10);

/// How much of a tile's colour its ground keeps, in percent, before the
/// per-tile jitter.
const WASH: u16 = 12;

/// The dim wash of a colour, laid under it as ground: a hash of the tile
/// varies its depth by up to eight percent more, so a floor reads as ground
/// and not one slab. No RNG: the same tile always looks the same (ADR 0003).
pub(crate) fn wash(Rgb(r, g, b): Rgb, (x, y): (i32, i32)) -> Rgb {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    let keep = WASH + u16::try_from(h % 9).unwrap_or(0);
    let keep = |c: u8| u8::try_from(u32::from(c) * u32::from(keep) / 100).unwrap_or(0);
    Rgb(keep(r), keep(g), keep(b))
}

/// Remembered terrain: half brightness.
fn dim(Rgb(r, g, b): Rgb) -> Rgb {
    Rgb(r / 2, g / 2, b / 2)
}

/// A tile's plain look, before `surface` shades it.
fn terrain_look(tile: Tile) -> (char, Rgb) {
    match tile {
        Tile::Floor => ('.', Rgb(90, 90, 90)),
        Tile::Wall => ('#', Rgb(140, 140, 140)),
        Tile::StairsDown => ('>', Rgb(240, 220, 80)),
        Tile::StairsUp => ('<', Rgb(240, 220, 80)),
        Tile::Door => ('+', Rgb(170, 120, 60)),
        Tile::DoorOpen => ('⊓', Rgb(170, 120, 60)),
        Tile::Chasm => (':', Rgb(70, 70, 120)),
        Tile::Grass => ('"', Rgb(70, 150, 60)),
        Tile::Rubble => (',', Rgb(150, 130, 100)),
        Tile::Workbench => ('=', Rgb(170, 130, 80)),
        Tile::DeepWater => ('~', Rgb(60, 110, 200)),
        // Drawn as rubble is, a step heavier (docs/look.md has no rule yet
        // for ground that blocks walking but not sight).
        Tile::Boulder => ('●', Rgb(175, 155, 125)),
        Tile::Rope => ('⌇', Rgb(170, 120, 60)),
        // [Claude] draft: a slit in the wall's colour.
        Tile::Slit => ('\'', Rgb(140, 140, 140)),
    }
}

/// Marks the ground a wind-up will strike (red, docs/plans/fights.md), then
/// the ground a hostile in view would strike if it acted now (ochre, never
/// over a promised blow; docs/plans/intents.md). Read from the world each
/// call, never stored.
fn mark_danger(grid: &mut Grid<Cell>, state: &GameState, camera: &crate::camera::Camera) {
    for (x, y) in crate::technique::telegraphed(state) {
        let (screen_x, screen_y) = camera.world_to_screen((x, y));
        if let Some(cell) = grid.get_mut(screen_x, screen_y) {
            cell.bg = TELEGRAPH_BG;
        }
    }
    for sighted in crate::ai::intents(state) {
        for (x, y) in sighted.intent.tiles {
            if state.ground.memory.visible.get(x, y) != Some(&true) {
                continue;
            }
            let (screen_x, screen_y) = camera.world_to_screen((x, y));
            if let Some(cell) = grid.get_mut(screen_x, screen_y)
                && cell.bg != TELEGRAPH_BG
            {
                cell.bg = INTENT_BG;
            }
        }
    }
}
