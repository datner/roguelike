//! camplab over `game::camp`: no generator of its own. Buildings mode raises one building of the
//! catalogue on a plot; camp mode grows households on the shipped site. Both draw to a `Picture`
//! (glyphs and what each is) and export as text, which the golden snapshots in `snapshots/`
//! compare byte for byte (docs/plans/camp-growth.md, slice 6). Household mode (`lab`) settles one
//! household on a made land: rock, a lake, a desire path, a cliff.

pub mod lab;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use game::ComponentDef;
use game::assembly::content;
use game::blueprint::Blueprints;
use game::camp::check;
use game::camp::furnish::{Clearance, furnish};
use game::camp::layout::{BackTile, ShellTile};
use game::camp::shell::{Footprint, Ground, Side, raise};
use game::camp::{self, Camp, CampLayout, CellSet, settlement, wear};
use game::map::{Terrain, Tile};

/// The frozen content camplab and its snapshots read, so a data change never moves a snapshot.
pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/data")
}

/// The shipped content, for the window: what a designer just wrote, never a snapshot's.
pub fn live() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../data")
}

/// Loads the content under `data`.
pub fn load(data: &Path) -> Result<Blueprints, String> {
    content::load(data).map_err(|err| format!("{}: {err}", data.display()))
}

/// What a lab draws: a glyph per cell, what each glyph is, and how the land was cut.
pub struct Picture {
    pub width: i32,
    pub height: i32,
    pub cells: Vec<char>,
    /// Lot number and whether it is taken, per cell.
    pub lots: Vec<Option<(usize, bool)>>,
    /// Every glyph on the picture and what it stands for.
    pub legend: BTreeMap<char, BTreeSet<String>>,
}

impl Picture {
    fn new(width: i32, height: i32) -> Self {
        let n = usize::try_from(width * height).unwrap_or(0);
        Self {
            width,
            height,
            cells: vec![' '; n],
            lots: vec![None; n],
            legend: BTreeMap::new(),
        }
    }

    fn index(&self, (x, y): (i32, i32)) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.width && y < self.height)
            .then(|| usize::try_from(y * self.width + x).unwrap_or(0))
    }

    fn put(&mut self, at: (i32, i32), glyph: char, what: &str) {
        if let Some(i) = self.index(at) {
            self.cells[i] = glyph;
            self.legend
                .entry(glyph)
                .or_default()
                .insert(what.to_string());
        }
    }

    /// The glyph at `at`, a space off the picture.
    pub fn glyph(&self, at: (i32, i32)) -> char {
        self.index(at).map_or(' ', |i| self.cells[i])
    }

    /// What `glyph` stands for, joined, for a hover.
    pub fn name(&self, glyph: char) -> String {
        self.legend
            .get(&glyph)
            .map(|what| what.iter().cloned().collect::<Vec<_>>().join(", "))
            .unwrap_or_default()
    }
}

fn tile_glyph(tile: Tile) -> (char, &'static str) {
    match tile {
        Tile::Floor => ('.', "floor"),
        Tile::Wall => ('#', "wall"),
        Tile::StairsDown => ('>', "stairs down"),
        Tile::StairsUp => ('<', "stairs up"),
        Tile::Door => ('+', "door"),
        Tile::DoorOpen => ('\'', "open door"),
        Tile::Chasm => (':', "chasm"),
        Tile::Grass => ('"', "grass"),
        Tile::Rubble => (',', "rubble"),
        Tile::DeepWater => ('~', "deep water"),
        Tile::Workbench => ('=', "workbench"),
        Tile::Boulder => ('0', "boulder"),
        Tile::Rope => ('|', "rope"),
        Tile::Slit => ('/', "arrow slit"),
    }
}

fn shell_glyph(tile: ShellTile) -> (char, &'static str) {
    match tile {
        ShellTile::Wall => ('#', "wall"),
        ShellTile::Floor => ('.', "floor"),
        ShellTile::Door => ('+', "door"),
        ShellTile::OpenSide => ('\'', "open side"),
        ShellTile::Fence => (';', "fence"),
        ShellTile::Yard => ('_', "yard"),
    }
}

fn back_glyph(tile: BackTile) -> (char, &'static str) {
    match tile {
        BackTile::Garden => ('g', "garden"),
        BackTile::Coop => ('c', "coop"),
        BackTile::Pen => ('p', "pen"),
        BackTile::Fence => ('f', "fence"),
    }
}

/// A furniture blueprint's glyph, `?` for one without an `Appearance`.
fn furniture_glyph(blueprints: &Blueprints, id: &str) -> char {
    blueprints
        .get(id)
        .and_then(|blueprint| {
            blueprint.components.iter().find_map(|part| match part {
                ComponentDef::Appearance(look) => Some(look.glyph),
                _ => None,
            })
        })
        .unwrap_or('?')
}

/// The site with what has grown on it: terrain, the road, worn ground, then each household's
/// back, shells and furniture.
pub fn picture(blueprints: &Blueprints, camp: &Camp, layout: &CampLayout) -> Picture {
    let terrain = layout.lay(&camp.map);
    let mut pic = Picture::new(terrain.width, terrain.height);
    for y in 0..terrain.height {
        for x in 0..terrain.width {
            let at = (x, y);
            let tile = terrain.get(x, y).copied().unwrap_or(Tile::Wall);
            let (glyph, what) = tile_glyph(tile);
            pic.put(at, glyph, what);
            if camp.road.contains(at) && tile == Tile::Floor {
                pic.put(at, '-', "road");
            } else if camp.inn.contains(at) && tile == Tile::Floor {
                pic.put(at, '_', "the inn's ground");
            }
            if layout.bridges.contains(at) {
                pic.put(at, '=', "bridge");
            }
            if matches!(tile, Tile::Floor | Tile::Grass) {
                match wear::ground(wear::at(layout, terrain.width, at)) {
                    wear::Ground::Grass => {}
                    wear::Ground::Trodden => pic.put(at, '`', "trodden ground"),
                    wear::Ground::Path => pic.put(at, '*', "worn path"),
                }
            }
        }
    }
    if let Some(i) = pic.index(camp.arrival) {
        pic.cells[i] = '@';
        pic.legend
            .entry('@')
            .or_default()
            .insert("where you arrive".into());
    }
    for (id, lot) in layout.lots.iter().enumerate() {
        for at in lot.cells.iter() {
            if let Some(i) = pic.index(at) {
                pic.lots[i] = Some((id, lot.taken.is_some()));
            }
        }
    }
    for settled in &layout.households {
        for &(at, tile) in &settled.back {
            let (glyph, what) = back_glyph(tile);
            pic.put(at, glyph, what);
        }
        for building in &settled.buildings {
            for &(at, tile) in &building.tiles {
                let (glyph, what) = shell_glyph(tile);
                pic.put(at, glyph, what);
            }
            for (at, id) in &building.pieces {
                pic.put(*at, furniture_glyph(blueprints, id), id);
            }
        }
    }
    pic
}

/// A picture as text: header, grid, legend, then `extra` (lots, households, notes).
pub fn export(label: &str, pic: &Picture, extra: &str) -> String {
    let mut out = format!("# camplab export: {label}\n\n");
    for row in pic
        .cells
        .chunks(usize::try_from(pic.width).unwrap_or(1).max(1))
    {
        out.extend(row.iter());
        out.push('\n');
    }
    out.push_str("\nlegend:\n");
    for (glyph, what) in &pic.legend {
        let what = what.iter().cloned().collect::<Vec<_>>().join(", ");
        let _ = writeln!(out, "  {glyph} {what}");
    }
    out.push_str(extra);
    out
}

/// How the land was cut: lots as letters (taken in capitals), so a reader sees the cuts.
fn lots_text(pic: &Picture) -> String {
    if pic.lots.iter().all(Option::is_none) {
        return String::new();
    }
    let mut out = String::from("\nlots (a-z free, A-Z taken, cycling; . no lot):\n");
    for row in pic
        .lots
        .chunks(usize::try_from(pic.width).unwrap_or(1).max(1))
    {
        out.extend(row.iter().map(|lot| match lot {
            None => '.',
            Some((id, taken)) => {
                let letter = char::from(b'a' + u8::try_from(id % 26).unwrap_or(0));
                if *taken {
                    letter.to_ascii_uppercase()
                } else {
                    letter
                }
            }
        }));
        out.push('\n');
    }
    out
}

/// A grown camp: the shipped site, what settled and what waited.
pub struct Grown {
    pub layout: CampLayout,
    /// One line per household tried, in order.
    pub log: Vec<String>,
    pub settled: usize,
}

/// Grows `n` households on a fresh camp as prosperity would over `n` cycles: the catalogue's
/// households in turn, a refused one waiting. The same walk as the game's own test grower.
pub fn grow(blueprints: &Blueprints, world_seed: u64, n: usize) -> Result<(Camp, Grown), String> {
    let site = camp::camp(blueprints).ok_or("no camp ships")?.clone();
    let layout = CampLayout::empty(site.map.width, site.map.height);
    grow_on(blueprints, site, layout, world_seed, n, None)
}

/// `grow` on any `site` and starting `layout` (household mode's made lands), only the household
/// `only` names when given.
pub fn grow_on(
    blueprints: &Blueprints,
    site: Camp,
    mut layout: CampLayout,
    world_seed: u64,
    n: usize,
    only: Option<&str>,
) -> Result<(Camp, Grown), String> {
    let households: Vec<_> = settlement(blueprints)
        .households
        .iter()
        .filter(|h| only.is_none_or(|id| h.id == id))
        .cloned()
        .collect();
    if households.is_empty() {
        return Err(format!("no household {:?}", only.unwrap_or("")));
    }
    let mut log = Vec::new();
    let mut settled = 0;
    let mut turn = households.iter().cycle();
    for cycle in 0..n {
        // One lap at most: when every household is `once` and settled, `find` on the endless
        // cycle would never return.
        let Some(household) = turn
            .by_ref()
            .take(households.len())
            .find(|h| !(h.once && layout.households.iter().any(|s| s.kind == h.id)))
        else {
            break;
        };
        let mut rng = camp::seed(world_seed, cycle as u64, camp::household::next_id(&layout));
        match camp::settle(&layout, &site, blueprints, household, &mut rng) {
            Ok(grown) => {
                layout = grown;
                settled += 1;
                log.push(format!("cycle {cycle}: {} settled", household.id));
            }
            Err(refusal) => log.push(format!(
                "cycle {cycle}: {} waits: {}",
                household.id,
                refusal.notes.join("; ")
            )),
        }
    }
    Ok((
        site,
        Grown {
            layout,
            log,
            settled,
        },
    ))
}

/// Camp mode as text: the grown site, the lots, who settled and why the rest waited.
pub fn camp_export(blueprints: &Blueprints, world_seed: u64, n: usize) -> Result<String, String> {
    let (site, grown) = grow(blueprints, world_seed, n)?;
    let pic = picture(blueprints, &site, &grown.layout);
    let mut extra = lots_text(&pic);
    extra.push_str("\nhouseholds:\n");
    for settled in &grown.layout.households {
        let kinds: Vec<&str> = settled.buildings.iter().map(|b| b.kind.as_str()).collect();
        let _ = writeln!(
            extra,
            "  #{} {} on {}: {}",
            settled.id,
            settled.kind,
            settled
                .lot
                .map_or("the inn's ground".to_owned(), |lot| format!("lot {lot}")),
            kinds.join(", ")
        );
    }
    extra.push_str("\nlog:\n");
    for line in &grown.log {
        let _ = writeln!(extra, "  {line}");
    }
    Ok(export(
        &format!(
            "camp seed {world_seed}, {n} cycles, {} settled",
            grown.settled
        ),
        &pic,
        &extra,
    ))
}

/// The inn settled on its held ground and grown in place through its tiers' buildings
/// (`camp::rise`), each stage cropped round the held ground, its rooms listed. A stage that
/// fails ends the export with why.
pub fn inn_export(blueprints: &Blueprints, world_seed: u64) -> Result<String, String> {
    let site = camp::camp(blueprints).ok_or("no camp ships")?.clone();
    let inn = settlement(blueprints)
        .households
        .iter()
        .find(|h| h.lasting)
        .ok_or("no inn ships")?
        .clone();
    let ground: Vec<(i32, i32)> = site.inn.iter().collect();
    let (Some(x0), Some(x1), Some(y0), Some(y1)) = (
        ground.iter().map(|c| c.0).min(),
        ground.iter().map(|c| c.0).max(),
        ground.iter().map(|c| c.1).min(),
        ground.iter().map(|c| c.1).max(),
    ) else {
        return Err("the camp holds no ground for the inn".into());
    };
    let mut out = format!("# camplab export: the inn, seed {world_seed}\n");
    let mut layout = CampLayout::empty(site.map.width, site.map.height);
    for (i, tier) in inn.tiers.iter().enumerate() {
        let mut rng = camp::seed(world_seed, i as u64, 0);
        let grown = if i == 0 {
            camp::settle(&layout, &site, blueprints, &inn, &mut rng)
        } else {
            camp::rise(
                &layout,
                &site,
                blueprints,
                &inn.id,
                &tier.building,
                &mut rng,
            )
        };
        layout = match grown {
            Ok(grown) => grown,
            Err(refusal) => {
                let _ = writeln!(out, "\n{}: failed: {}", tier.name, refusal.notes.join("; "));
                return Ok(out);
            }
        };
        let pic = picture(blueprints, &site, &layout);
        let _ = writeln!(out, "\n## {} ({})\n", tier.name, tier.building);
        for y in y0 - 2..=y1 + 2 {
            out.extend((x0 - 3..=x1 + 3).map(|x| pic.glyph((x, y))));
            out.push('\n');
        }
        if let Some(building) = layout.households.first().and_then(|s| s.buildings.first()) {
            for (kind, cells) in &building.rooms {
                let _ = writeln!(out, "  {kind}: {} cells", cells.len());
            }
        }
    }
    Ok(out)
}

/// The buildings the catalogue holds, by id.
pub fn building_ids(blueprints: &Blueprints) -> Vec<String> {
    settlement(blueprints).buildings.keys().cloned().collect()
}

/// A plot in the preview: floor with a road along the south edge and rock round the rest.
const PLOT: (i32, i32) = (26, 14);

/// Buildings mode: `building` raised and furnished on a plot, drawn.
pub fn preview(blueprints: &Blueprints, id: &str, seed: u64) -> Result<Picture, String> {
    let building = settlement(blueprints)
        .buildings
        .get(id)
        .ok_or_else(|| format!("no building {id:?}"))?;
    let (w, h) = PLOT;
    let mut map = Terrain::new(w, h, Tile::Floor);
    for y in 0..h {
        for x in 0..w {
            if x == 0 || y == 0 || x == w - 1 {
                map.set(x, y, Tile::Wall);
            }
        }
    }
    let mut plot = CellSet::new(w, h);
    let mut road = CellSet::new(w, h);
    for x in 1..w - 1 {
        road.insert((x, h - 1));
        for y in 2..h - 3 {
            plot.insert((x, y));
        }
    }
    let ground = Ground {
        map: &map,
        plot: &plot,
        road: &road,
    };
    let mut rng = camp::seed(seed, 0, 1);
    let footprint = Footprint::roll(building, (3, 3), Side::South, &mut rng);
    let clearance = Clearance::of(building, blueprints);
    let mut shell = raise(building, &footprint, &ground, None, &mut rng)?;
    furnish(&mut shell, building, &clearance, &ground, &mut rng)?;
    check::building(&shell, &clearance, &ground).map_err(|fault| format!("{fault:?}"))?;
    let mut pic = Picture::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let (glyph, what) = tile_glyph(map.get(x, y).copied().unwrap_or(Tile::Wall));
            pic.put(
                (x, y),
                if road.contains((x, y)) { '-' } else { glyph },
                what,
            );
        }
    }
    pic.legend.entry('-').or_default().insert("road".into());
    let (origin, bw, bh) = shell.bounds();
    for y in origin.1..origin.1 + bh {
        for x in origin.0..origin.0 + bw {
            let at = (x, y);
            if let Some(tile) = shell.tile(at) {
                let (glyph, what) = shell_glyph(tile);
                pic.put(at, glyph, what);
            }
            if let Some(item) = shell.item(at) {
                pic.put(at, furniture_glyph(blueprints, &item.id), &item.id);
            }
        }
    }
    Ok(pic)
}

/// Buildings mode as text, with the shell's notes.
pub fn building_export(blueprints: &Blueprints, id: &str, seed: u64) -> Result<String, String> {
    let pic = preview(blueprints, id, seed)?;
    Ok(export(&format!("{id} seed {seed}"), &pic, ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Compares `text` with `snapshots/NAME.txt` byte for byte. `CAMPLAB_BLESS=1` rewrites it,
    /// for a change the owner has looked at.
    fn golden(name: &str, text: &str) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("snapshots")
            .join(format!("{name}.txt"));
        if std::env::var_os("CAMPLAB_BLESS").is_some() {
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("a dir");
            std::fs::write(&path, text).expect("a snapshot");
            return;
        }
        let want = std::fs::read_to_string(&path)
            .unwrap_or_else(|err| panic!("{}: {err} (CAMPLAB_BLESS=1 writes it)", path.display()));
        assert!(
            want == text,
            "{name} moved; look at it, then CAMPLAB_BLESS=1 cargo test -p camplab\n{text}"
        );
    }

    fn data() -> Blueprints {
        load(&fixtures()).expect("fixtures load")
    }

    #[test]
    fn a_grown_camp_seed_4_matches_its_snapshot() {
        golden("camp-4-6", &camp_export(&data(), 4, 6).expect("grows"));
    }

    #[test]
    fn a_grown_camp_seed_9_matches_its_snapshot() {
        golden("camp-9-10", &camp_export(&data(), 9, 10).expect("grows"));
    }

    #[test]
    fn every_building_previews_and_matches_its_snapshot() {
        let blueprints = data();
        for id in building_ids(&blueprints) {
            let mut seeds = (1..=20).filter_map(|seed| {
                building_export(&blueprints, &id, seed)
                    .ok()
                    .map(|text| (seed, text))
            });
            let (seed, text) = seeds.next().unwrap_or_else(|| panic!("{id} never fits"));
            golden(&format!("building-{id}-{seed}"), &text);
        }
    }

    /// The inn's three stages, for the owner to see each grow in place.
    #[test]
    fn the_inn_grows_through_its_stages_matching_its_snapshot() {
        let text = inn_export(&data(), 1).expect("exports");
        golden("inn-1", &text);
        assert!(!text.contains("failed"), "{text}");
    }

    #[test]
    fn growing_twice_gives_the_same_camp() {
        let blueprints = data();
        assert_eq!(
            camp_export(&blueprints, 4, 6).expect("grows"),
            camp_export(&blueprints, 4, 6).expect("grows")
        );
    }

    #[test]
    fn a_camp_settles_someone() {
        let (_, grown) = grow(&data(), 4, 6).expect("grows");
        assert!(grown.settled > 0, "{:?}", grown.log);
    }
}
