---
title: camp-generation
type: note
permalink: roguelike/specs/camp-generation
---

# Camp generation: technical spec

How the camp lays out its lots, households, buildings, furniture and paths, for the rewrite the [[camp-growth]] plan builds. `camplab/` (2026-12-18) is the proof of concept this rests on: it proved the approach and is not code to port. Every section says what the rewrite does and, where camplab did otherwise, why the rewrite differs. Sources and other games: [[building-generation]].

## What camplab proved

- Lots cut Watabou-style from the land between roads, split further only where newcomers come, read as a settlement; buildings scored onto open ground read as scattered.
- A household (a trade's workshop on the frontage, its house behind, a back that stretches to the lot's edge) fills its lot, so plots read as used. Households without a trade (labourer, porter, student) are a cottage and a big back.
- A building is a core stamped against a wall, a generated shell (one or two rectangles) round it, and pieces of furniture inside: a rigid stamp, turned at random, with loose glyphs gathered round it (`o` with 1-4 `r`). One kind of piece covers tables with chairs, long beds and troughs; only a yard was special, and only because rooms were not built.
- Every fault the owner found was a missing check, fixed by stating it: land shut inside a building, a core leaning on the open side, chairs by the fire, a yard with no way in. The checks below are that list.
- Placement order matters more than placement cleverness: beds found no wall once tables had the floor.
- 80×30 is too small to judge growth: 10 buildings fill it and no density gradient shows. 160×60 is the smallest site where a dense heart and loose edges can show.

## Where it lives

- A module directory `game/src/camp/`, replacing `game/src/camp.rs`: `site.rs` (the land, loaded), `layout.rs` (the stored camp), `lots.rs`, `household.rs`, `shell.rs`, `rooms.rs`, `furnish.rs`, `back.rs`, `wear.rs`, `check.rs`. The scene and first-dive parts of today's `camp.rs` move to `camp/scene.rs` unchanged.
- Generation is pure functions over plain grids: no ECS, no `GameState`. It takes a site, the stored layout, content and an RNG, and returns a new layout or a refusal with its reason. The game turns a layout into a `Floor` and spawns furniture through blueprints when the camp floor is built (`dive::camp_floor`), so mutation stays in the command queue (invariant 2).
- camplab is rewritten as a thin frontend over these functions, reading `data/` (development) or `fixtures/data/` (its snapshot tests). Nothing of its generator survives.

## Data

### Content

- **The site** stays hand-drawn: `data/camp.ron` grows to a 160×60 layout (owner, 2026-12-18) of the land only: rock, water, trees, the road in, dungeon entrances, the legacy ruin spots (`x`), and the inn's ground (a marked area held for the inn's three stages: `Camp.inn`, never cut into lots; the inn stands there, `Settled.lot` `None`). camplab generated land as a stand-in; the game never does.
- **Furniture is blueprints.** A piece of furniture is an entity in `data/entities/` (Bed, Table, Chair, Anvil, Forge, Oven, Counter, Altar, Candle, Barrel, Trough, Coop, ...) with `Name`, `Appearance` and new parts: `Furniture` (marker; blocks walking unless `walkable`) and `KeepsClear(u8)` (tiles round it no other furniture takes, both ways: a fire's 1). camplab named glyphs in a catalogue-wide table; in the game the blueprint carries its name (display data in its own entry, per one concern per part) and its glyph.
- **Buildings** are `data/camp/buildings/*.ron`, one file each:

```ron
Building(
    id: "smithy",
    legend: { '^': "Forge", '&': "Anvil", '-': "Counter", 'u': "Trough" },
    core: ["^&"],              // stamped against a real wall
    size: (w: (5, 8), h: (4, 6)),
    wing: 30,                  // % chance of a second rectangle
    open_side: true,
    door: Street,              // Street | Side | Back, relative to the lot's street
    pieces: [
        (inside: true, stamp: ["-"], wall: true),
        (inside: false, stamp: ["uu"], near: Water),
        (inside: false, stamp: ["%"], count: (0, 2)),
    ],
    yard: Some(70),            // % chance; the yard opens behind the open side
    rooms: [],                 // e.g. [(kind: "common", min: 9, outer: true), (kind: "kitchen", min: 3)]
)
```

  The legend is per building: a stamp's characters are local names for blueprints, so two buildings never fight over a glyph. Load validation (ADR 0042, one phase): every legend id is a known blueprint with `Furniture`, the core fits the smallest shell, and a piece's stamp is non-empty. A piece may name its room (`room: Some("kitchen")`, inside pieces only), which must be one its building lists; the first room listed is the common room the door opens into.
- **Households** are `data/camp/households.ron`: `id`, `buildings` (front first), `back` (`Garden`, `Coop`, `Pen`), `wants` (`Near`/`Away` of `Water`, `Road`, `Entrance`, `Rock`, `Household(id)`), `once`. A lasting household's `tiers` each name their building (`building`); the inn's first is `lean-to`, its `buildings`. Prosperity's newcomer is a household; its base or service trade is the household's.

### The stored camp

The layout is **stored, never regenerated from seeds**. camplab regenerated everything from `(seed, index)`; in the game a content change (a new piece, a wider smithy) would then move every standing building. The lineage file keeps:

```rust
pub struct CampLayout {
    pub lots: Vec<Lot>,                 // index is LotId; never removed or renumbered
    pub lanes: CellSet,                 // every cut's alley: reserved access, never drawn
    pub households: Vec<Settled>,
    pub wear: Vec<u8>,                  // per site cell
}
pub struct Lot { pub cells: CellSet, pub taken: Option<HouseholdId> }
pub struct Settled {
    pub id: HouseholdId,                // monotonic, never reused
    pub kind: String,                   // households.ron id
    pub lot: Option<LotId>,             // None: the inn, on the held ground
    pub buildings: Vec<Standing>,
    pub back: Vec<(Cell, BackTile)>,
}
pub struct Standing {
    pub kind: String,                   // building id
    pub tiles: Vec<(Cell, ShellTile)>,  // wall, floor, door, open side, fence, yard
    pub pieces: Vec<(Cell, String)>,    // blueprint id per furniture tile
    pub door_out: Cell,
    pub stage: Stage,                   // Thriving | Struggling | Shuttered | Ruin (prosperity)
    pub rooms: Vec<(String, Vec<Cell>)>, // each room's kind and floor, the common room first
}
```

- `CellSet` is a bitset over the site (160×60 = 9600 bits), not `BTreeSet<(i32, i32)>`: lot cells, lanes and occupancy are set operations, done thousands of times per placement. camplab's `BTreeMap<P, char>` per building and `Vec<bool>` rebuilt per call were most of its slowness.
- A building is a small local grid with an origin while it is generated, and flattened to cells when stored.
- Bumps `LINEAGE_VERSION`. **In the save:** the layout lives in a sidecar, `<character>.camp`, beside `<character>.ron` (`save::camp_to_ron`, versioned by `CAMP_VERSION`). The core save is untouched, so `save, load, save` stays byte-identical (ADR 0008). Minecraft does the same: `level.dat` for the metadata, generated terrain in separate region files; Dwarf Fortress and RimWorld store generated state rather than a seed. A load reads the sidecar, never the lineage file (ADR 0026); a missing or other-version sidecar is an ungrown camp. `bury` writes the life's layout to `lineage.camp`, which the next life starts from.
- **Packed:** a `CellSet` is written `(width, height, runs)`, runs being `(start, len)` over row-major cell indices, and `wear` as `(value, count)` runs, so a camp is a few hundred bytes, not a line per word or cell. The sidecar is compact RON.

## Determinism

- A new stream `CAMP` in `rng.rs` (invariant 3). Each operation seeds its own `Pcg64` from `mix(world_seed, CAMP, cycle, household_id)`, so placing one household never shifts another's draws. camplab seeded by `placed.len()`, so removing one building reshuffled everything after it.
- No `HashMap`; iteration is over bitsets and `Vec`s in index order. Ties break on cell order (row-major), never on a float compare of equal scores.

## The algorithms

### Lots

- **First cut**, once, when the site loads into a fresh lineage: the buildable land, less a one-tile verge along roads and entrances (the setback), split into connected parts, each cut while it is over a stop size re-rolled per cut (`160 × 2^(2u)` cells, u uniform). A cut crosses the longest bounding-box side at 30-70% along; the cut line is stored in `lanes`. A piece under 12 cells goes back to the land.
- **Split on demand**: a chosen lot is cut again while it is bigger than the household needs times a factor that grows with distance from the inn (`1.3 + d/10`, d in tiles), keeping the piece that scores best and fronts a road, a worn path or a lane. Density comes from this factor, not from per-building wants.
- A lot is a cell set, never a rectangle: water and rock bite into it, which is where a grid gets the irregularity Watabou's angled cuts give him.
- A ruined household frees its lot when its last building is a ruin; a freed lot is never merged back. A ruin's lot is a site with its list partly met (prosperity).

### Placing a household

1. Candidate lots: free, fronting a road (≤ 2 tiles), a worn path or a lane (≤ 1), and at least the household's footprint (its buildings' largest sizes plus 16 cells of back if it has one).
2. Score each by the household's wants (distance maps, computed once per placement for the targets named), plus a small seeded jitter. Try the best; on failure try the next, up to 8.
3. Split the lot on demand (above).
4. **Fit the buildings by enumeration, not random tries.** camplab threw 200-500 random origins at each building; most landed outside the lot or on a wall, and the result still sat at a random point inside the lot, which is why it read as arbitrary.
   - The front building: every position whose street-facing wall lies on the lot's frontage edge, every shell size in range, both mirrorings. Score by frontage length used and by its wants; take the best.
   - Each further building: first every position sharing a wall with one already placed (a lean-to: walls overlap into one shared wall, the one-tile gap waived within a household), then positions one tile off. Score by shared wall length (strongly), then by depth behind the front (a house sits behind its shop). camplab weighted sharing too weakly against its jitter and rarely shared a wall.
   - Neighbouring households in the dense heart (factor at its minimum) may share a party wall the same way; the check below still holds.
5. Lay out the back (below), then wear the household's paths (below).
6. Run the checks. A failure rejects this lot and tries the next; never a partial household.

### The shell

- One rectangle, or two overlapping (an L), sizes from the building's ranges; walls are cells with a non-shell 8-neighbour.
- **Rock counts as wall**: a shell cell against site rock reuses it (the inn's back against the cliff). camplab never did.
- The door: on the wall facing the building's `door` preference relative to the street (Street, Side, Back), on a wall cell with floor inside and walkable ground outside.
- The open side: the yard's side when there is a yard (the side is chosen first, and a yard whose side cannot be left open is dropped with a note); otherwise any side but the door's, at least two straight wall cells.
- The core: stamped where every core tile is floor and some tile touches a **real wall** (not the open side; camplab's bug).

### Furnishing

- Order: the core, then pieces with `wall: true`, then free pieces, then outside pieces. camplab placed in catalogue order, and beds found no wall left.
- Candidates: every floor cell × 4 turns, shuffled by the seeded RNG, tried until one fits; a piece that fits nowhere is dropped with a note, never forced.
- **Reach without re-flooding.** camplab re-ran a flood fill after every tile tried (O(n) per try, thousands of tries). The rewrite keeps the floor as a graph and computes its articulation points (Tarjan, O(n)) once per placed piece: a stamp may not cover an articulation point, the door's inside tile or a reserved core tile, and every furniture tile must keep a floor neighbour that stays reached. Placing a piece changes the graph, so recompute after each placement, not after each try.
- `around` glyphs go on free floor touching the stamp, one at a time, under the same reach rule and keep-clear; fewer than a glyph's minimum rejects the piece.
- Keep-clear: a tile is refused if any furniture within `max(KeepsClear of either)` tiles (Chebyshev) is another piece; floors, walls, doors and the piece's own tiles do not count; the core is stamped whole.
- An undo restores what was there. camplab removed the tile, leaving a hole that showed the land (grass inside the inn).

### The back of a lot

- Pen (a fenced 4×3, either turn) and coop (a 2-tile stamp) at the far end from the street; a garden of rows over the rest, rows along the lot's long axis.
- **The garden is capped**: at most three times the house's footprint; the rest of the lot stays grass, the household's common ground. camplab gardened every free cell, and an edge cottage got a field.
- A one-tile verge of soil along every path and round every building, so rows never run into a lane.

### Paths: a wear field

- `wear: Vec<u8>` per site cell, stored. On each homecoming cycle, every door walks to the inn and to its nearest entrance by A* with cost `base(terrain) × (1 − wear/400)`, so people follow trodden ground and new paths join old ones. Each cell walked gains wear; every cell decays by a little each cycle and by the gap's size across a gap (prosperity: a long gap grasses the camp over).
- Drawn by threshold: grass, trodden, path. Lanes appear only where a door's walk uses one: a dead-end close to a door, never a road to nowhere.
- camplab recomputed a shortest path from each door to the nearest road from scratch on every change; paths never joined, never faded, and could not record history.

## The checks

Each is a function in `camp/check.rs` returning `Result<(), Fault>`, run on every generated household before it is kept, and run by the tests over many seeds. A failure is a rejected placement, never a shipped one.

1. Every floor tile of a building is reached from its door; every furniture tile touches a reached floor.
2. No land is shut inside a building's bounds.
3. Every dungeon entrance and every standing door is reached from the road, walking.
4. A core touches a real wall.
5. Nothing stands within another piece's keep-clear distance (core tiles excepted among themselves).
6. A yard is behind its building's open side and has a gate to walkable ground.
7. Every building of a household lies inside its lot; every back tile too.
8. Buildings of different households keep a one-tile gap, except a party wall in the dense heart.
9. A standing building's cells are on buildable site land or site rock it reuses as wall.

## Failure and budget

- Fallback order for a household: next lot (up to 8), then the household waits: its site stays staked and it tries again next cycle. Never a forced placement; camplab's forced mode is a tool feature only.
- Budget: a placement is bounded by its enumeration (frontage positions × sizes × turns), capped at 4096 candidate shells per building; it runs at homecoming, so the cap is a frame budget, measured by a test with a time ceiling.
- Every drop is a note on the household (`no room for the yard`, `the yard's side could not be left open`), kept in the layout for camplab and a debug view.

## Rooms and growing in place

- A new building with rooms (`rooms::divide`, run by `raise`): guillotine splits across the street axis on whole tiles; each room after the first takes a slab off alternate ends, sized from its `min`, walled off with one doorway into what is left, so the first, the common room, keeps the middle and the front door (a building with rooms puts its door near the middle). A piece that names a room stands only in a room of that kind (`furnish`); the core stands in the common room. camplab put beds in the common room for want of this.
- An extension (the lean-to to alehouse to crossroads inn, `camp::rise` over `rooms::grow`): constrained growth (Lopes et al.), with the standing walls fixed: each room the next building lists that the standing one lacks is seeded just outside a wall of the common room or a hall, grows as a rectangle along that wall as far as the ground allows (the held ground's whole depth), then away from it to its area; one cell of that wall becomes its doorway. Only the grown rooms are furnished; what stood keeps its furniture. The inn's held ground is 14×5, so the stages are common; common and kitchen; common, kitchen and one bedroom, each growing sideways (docs/plans/camp-growth.md, slice 7). `rooms::fault` judges a building's rooms: every floor in exactly one, each room after the first with one doorway into the common room or a hall.
- Nothing raises the inn's tier yet; calling `rise` when it does is prosperity's.

## Testing

- `game` tests load `data/` through `testkit::data()` and pin no numbers: they run the checks over 200 seeds of growing a camp to 20 households, and assert counts only as ratios (most households placed).
- camplab carries the ASCII golden snapshots: fixed seeds over `fixtures/data/`, exported as text, compared byte for byte; a change to the generator shows as a diff a person reads. This is how a layout change is *seen* (memory: seen before done).
- The gui shot of the camp (`scripts/shots.sh`) is the look's check.

## Relations

- relates_to [[camp-growth]]
- relates_to [[prosperity]]
- relates_to [[building-generation]]
