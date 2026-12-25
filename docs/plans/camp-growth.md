---
permalink: roguelike/plans/camp-growth
title: camp-growth
type: plan
status: open
open_slices: 1
---

# Plan: camp growth

Summary: The camp is a stored layout on a larger hand-drawn site, where households settle on lots cut from the land between the roads, build their workshop, house and back to fill them, and wear the paths between them, so the camp grows as a place shaped by who came.
Read first: `docs/specs/camp-generation.md` (the design and every lesson of camplab), `docs/research/building-generation.md`, `docs/plans/prosperity.md`, ADR 0005, ADR 0042, `game/src/base/camp/` (`mod.rs`, `layout.rs`, `wear.rs`), `game/src/dive.rs` (`camp_floor`).
Crate: game (layer 9); the module is `game/src/base/camp/` (`game/src/camp/mod.rs` only keeps the old path), and it moves with base only if a base-lift cut lifts it.

## Goal

Prosperity decides who comes and why; this plan decides where they go and what they build. Today's camp is one fixed 44×12 map. After this plan, a household arriving at a homecoming takes a lot, builds into it and fills it, and the camp's layout records its history. camplab (`camplab/`, 2026-12-18) proved the approach by eye and is rewritten, not ported: the spec lists what it got wrong.

## Decisions

- [decision] **Households take lots, not buildings.** A household (a trade's workshop and house, or a cottage with no trade) takes one lot, its first building on the frontage, the rest behind and leaning on it, its back (garden, coop, pen) filling the rest up to a cap.
- [why] Owner, 2026-12-18: buildings that do not spread to use their lot look arbitrarily placed. camplab showed households filling lots read as a settlement; free placement and building-per-lot did not.
- [decision] **Lots are cut Watabou-style, over the camp's history.** The first cut splits the land between the roads to a re-rolled stop size; a chosen lot splits further only when a household comes, more finely near the inn.
- [why] His towns look grown from the cutting, not from simulation; spreading the cuts over time lets the layout record when each part filled in, and density follows from the split factor, not from wants.
- [decision] **Lanes are worn, never drawn.** A cut's alley is reserved access; it shows only where a door's walk uses it.
- [why] Owner, 2026-12-18: roads leading nowhere are odd. A worn lane ends at the door of whoever made it.
- [decision] **Paths are a stored wear field that fades.** Walking raises wear, every cycle lowers it a little, a gap lowers it by its size.
- [why] New paths join old ones, unused ones grass over, and the gap rule reads on the ground.
- [decision] **The layout is stored, never regenerated from seeds.** The lineage file keeps lots, lanes, households with their tiles and pieces, and wear.
- [why] A content change would otherwise move every standing building; the camp is history, not a function of its seed.
- [decision] **During a life the save carries the camp; the lineage file only hands it over.** A new life reads the layout from the lineage once; the save keeps it from then on; burying writes it back to the lineage.
- [why] ADR 0026: after a game starts the lineage file is never read again for that character. Slice 5 grew the layout but nothing kept it, so the camp reset on every load and every new life (T74's hand-back, 2026-12-25).
- [decision] **The site is hand-drawn and larger; the camp is generated on it.** 160×60 (owner, 2026-12-18).
- [why] camplab: 80×30 holds ten buildings and shows no density gradient; 160×60 is the smallest where a heart and edges show.
- [decision] **Furniture is blueprints, and a building's glyphs are a per-building legend of blueprint ids.** `Furniture` and `KeepsClear(u8)` are new parts.
- [why] Content is data (invariant 4); a name lives on the thing (one concern per part); a per-building legend keeps two buildings from fighting over a glyph.
- [decision] **A fault is a check, not a cleverer generator.** The nine checks of the spec run on every placement and in tests over many seeds; a failed placement tries the next lot, then waits a cycle; nothing is forced.
- [why] Every camplab fault the owner found was a missing check.
- [decision] **Generation is pure functions over grids, outside the ECS.** The game spawns furniture from the stored layout when it builds the camp floor.
- [why] Mutation stays in the command queue (invariant 2), and camplab and tests run the same code without a `GameState`.
- [decision] **camplab stays as the generator's dev tool,** rewritten over `game::camp`, and carries the ASCII golden snapshots.
- [why] A layout change is seen before it is done (memory: seen before done); text is what Claude can read and a person can diff.

## Slices

### 1. The seam: a stored layout on a larger site — done (design)

Needs: none
Scout: `scripts/item.sh --range CampDef Camp CampFile load parse entrance_at game/src/camp.rs`; `scripts/item.sh --range camp_floor game/src/dive.rs`; `scripts/item.sh --range Rngs Stream game/src/rng.rs`; `scripts/item.sh --range build_ruins LINEAGE_VERSION game/src/legacy.rs`; `cargo rq show camp`; `rg -n 'camp' gui/src/app/shots.rs`
Writes: `game/src/camp/` (from `game/src/camp.rs`: `mod.rs`, `scene.rs`, `site.rs`, `layout.rs`), `game/src/rng.rs`, `game/src/legacy.rs`, `game/src/dive.rs`, `data/camp.ron`, `fixtures/data/camp.ron`, `docs/MAP.md`, the camp shot references

- Draw `data/camp.ron` at 160×60: land only, the entrances, the ruin spots, the inn's ground.
- Move `camp.rs` into `game/src/camp/` with the scene and first-dive code unchanged in `scene.rs`.
- Add `CampLayout`, `Lot`, `Settled`, `Standing` and `CellSet` as the spec writes them; keep the layout in the lineage file; bump `LINEAGE_VERSION`.
- Add the `CAMP` stream and the per-operation seeding of the spec.
- Build the camp floor from the site plus the layout (empty for now) in `camp_floor`.
- Test that an empty layout round-trips the lineage file and that the camp floor of a fresh lineage matches the site.

Done when: the tests pass, the camp shot is updated and seen, `scripts/check.sh` is green, the slice is marked done and committed.

### 2. Lots and the wear field — done (development)

Needs: 1
Task: T71
Scout: `scripts/item.sh --range CampLayout CellSet game/src/camp/layout.rs`; `scripts/item.sh --range camp_floor game/src/dive.rs`
Writes: `game/src/camp/lots.rs`, `game/src/camp/wear.rs`, `game/src/camp/check.rs`, `game/src/camp/layout.rs`, `game/src/dive.rs`

- Write the first cut and the split on demand as the spec gives them, storing every alley in `lanes`.
- Write the wear field: the walk from each door to the inn and nearest entrance, the cost, the per-cycle decay and the gap decay, and its drawing by threshold.
- Write checks 3 and 9.
- Test over 200 seeds of the shipped site that lots cover the buildable land less the verge, never overlap, and stay at least 12 cells; that wear decays to nothing over enough empty cycles.

Done when: the tests pass, `scripts/check.sh` is green, the slice is marked done and committed.

### 3. Furniture as blueprints, buildings and households as data — done (development)

Needs: 1
Task: T72
Scout: `cargo rq show Campfire AbandonedCamp`; `scripts/item.sh --range Name Appearance game/src/entity.rs`; `cargo rq has Name`
Writes: `game/src/entity.rs`, `game/src/camp/mod.rs`, `data/entities/` (the furniture), `data/camp/buildings/*.ron`, `data/camp/households.ron`, the same under `fixtures/data/`, `docs/glossary.md`

- Add `Furniture` and `KeepsClear(u8)` parts and the furniture blueprints camplab's catalogue used.
- Port camplab's six buildings and seven households to the spec's formats, each glyph through the building's legend.
- Validate at load (ADR 0042): legend ids are furniture blueprints, a core fits the smallest shell, a household names known buildings.
- Test that the shipped content loads and that each validation refuses a bad file.

Done when: the tests pass, `scripts/check.sh` is green, the slice is marked done and committed.

### 4. Shells and furnishing — done (design)

Needs: 3
Task: T73
Scout: `scripts/item.sh --range CampLayout Standing game/src/camp/layout.rs`; `rg -n 'fn ' camplab/src/layout.rs`
Writes: `game/src/camp/shell.rs`, `game/src/camp/furnish.rs`, `game/src/camp/check.rs`

- Write the shell, the door by preference, the open side and yard, the core against a real wall, rock reused as wall, as the spec gives them.
- Write furnishing in the spec's order, with candidates enumerated and shuffled, reach by articulation points, `around`, keep-clear, and undo that restores.
- Write checks 1, 2, 4, 5 and 6.
- Test each check over 200 seeds of every shipped building on a fixed plot, and that the alehouse gets a bed in most of them.

Done when: the tests pass, `scripts/check.sh` is green, the slice is marked done and committed.

### 5. Households settle — done (design)

Needs: 2, 4
Task: T74
Scout: `scripts/item.sh --range CampLayout Settled game/src/base/camp/layout.rs`; `scripts/item.sh --range camp_floor game/src/dive.rs`; `scripts/item.sh --range cycle game/src/base/camp/wear.rs`; `scripts/map.sh --sigs game/src/base/camp/`
Writes: `game/src/base/camp/household.rs`, `game/src/base/camp/back.rs`, `game/src/base/camp/check.rs`, `game/src/base/camp/mod.rs`, `game/src/dive.rs`

- Write placing a household as the spec's six steps, with the front by frontage enumeration and the rest by lean-to first.
- Write the back with its cap and verges; checks 7 and 8.
- Spawn each standing building's furniture through its blueprints when the camp floor is built.
- Call `wear::cycle` at each homecoming with the gap's size, so doors wear their paths and a gap grasses them over (slice 2 wrote it; nothing calls it yet, and before this slice there are no doors to walk). Built: `dive::ascend` calls it with a gap of 0, since a homecoming within a life crosses no gap; passing the gap between lives is prosperity's slice 5 (The gap), and writing the grown layout back to the lineage file is not done by anything yet.
- Add `settle(layout, site, content, household, rng) -> Result<CampLayout, Refusal>` as the one entry prosperity calls, and a test-only `grow(n)`.
- Test over 200 seeds that growing 20 households on the shipped site places most of them and passes every check, and the time ceiling for one placement.

Done when: the tests pass, `scripts/check.sh` is green, the slice is marked done and committed.

### 6. camplab over the game — done (development)

Needs: 5
Task: T75
Scout: `scripts/map.sh --sigs camplab/src/`; `scripts/item.sh --range settle game/src/base/camp/household.rs`
Writes: `camplab/` (rewritten), `camplab/snapshots/*.txt`, `Cargo.toml`

- Rewrite camplab over `game::camp`: buildings mode previews a building on a plot, camp mode grows households on the shipped site, both export text; drop its own generator and catalogue.
- Add ASCII golden snapshots of fixed seeds over `fixtures/data/`, compared byte for byte in camplab's tests.
- Show the owner a grown camp's export and its gui-grid view before handing back.

Done when: the snapshot tests pass, the owner has seen a grown camp, `scripts/check.sh` is green, the slice is marked done and committed.

### 7. Rooms and growing in place — open (design)

Needs: 5, 8
Task: T76
Scout: `scripts/item.sh --range Standing game/src/base/camp/layout.rs`; `cargo rq show camp`
Writes: `game/src/base/camp/rooms.rs`, `game/src/base/camp/shell.rs`, `game/src/base/camp/furnish.rs`, `data/camp/buildings/*.ron`

Settled (T76's block, 2026-12-25): the inn stands on `Camp.inn` (its held ground), never on a cut lot; `settle` places a `lasting` household there. Each inn `Tier` names its building (`building: String`): new `lean-to.ron` and `crossroads.ron`, `alehouse.ron` the middle stage, and `cook` leaves the inn's list. A `Building` lists its rooms (`rooms: [(kind: "common", count: (1, 1), min: 9, outer: true), …]`) and a `Piece` names its room (`room: Option<String>`), checked at load against its building's list. Rooms are walled off with one doorway each, every room reached through the common room or a hall. Nothing raises an inn stage yet (`prosperity::due` only moves it down): this slice writes a pure `grow(standing, next building, ground, rng)` and tests it over the three stages; calling it when the inn rises is a prosperity follow-up, out of scope here. The held ground stays 14×5 (no redraw, Out of scope), so the stages' room lists fit it: lean-to = common; alehouse = common + kitchen; crossroads = common + kitchen + one bedroom, each growth sideways with a hall strip where needed.

- Divide a new building's shell into rooms and assign room types; a piece belongs to a room type.
- Grow the inn in place through its three stages by constrained growth around its standing walls, on its held ground.
- Test that a room type's pieces stand only in its rooms and that each inn stage keeps every standing wall of the last.

Done when: the tests pass, a camplab ASCII snapshot of each inn stage is committed for the owner to see at landing, `scripts/check.sh` is green, the slice is marked done and committed.

### 8. The camp in the save — done (development)

Needs: 5
Task: T167
Scout: `scripts/item.sh --range set_layout layout game/src/base/camp/mod.rs`; `scripts/item.sh --range load save_on_quit bury front/src/saves.rs`; `scripts/item.sh --range lineage_and_camp game/src/start.rs`; `scripts/item.sh --range to_ron read_raw SAVE_VERSION game-core/src/base/save.rs`; `scripts/map.sh --sigs game/src/save.rs`
Writes: `game/src/save.rs`, `game-core/src/base/save.rs`, `front/src/saves.rs`, `docs/specs/camp-generation.md`

- Write the camp layout into the save and read it back on load; bump `SAVE_VERSION`. `GameState.given` stays unsaved: the layout is game's type and the save writer is game-core's, so game wraps the core save with the layout rather than game-core learning the camp.
  **Research first, then adopt.** Your first call is one `web` subagent with this question: how do roguelikes and other tile-map games persist a generated, grown world layout (a settlement or town map with lots, lanes and buildings) in a save? Ask about the shape of the stored data (what is stored versus rebuilt on load, how the layout is versioned, how it stays deterministic and round-trips byte for byte) and about where it lives (inside the one save document, or a separate file beside it). Don't invent a scheme: adopt what established projects do and cite what you found in the commit.
  **Our own wrinkle, separate from that question.** `CampLayout` is `game`'s type and the save writer is `game-core`'s, so whatever shape the research gives you, `game` has to hand it to the writer without `game-core` naming the type. A separate document written beside the save is allowed: the layout and the core save share no data, so they need not share a file. Whatever you choose, `save, load, save` stays byte-identical (ADR 0008; `a_save_loads_into_the_same_game` in `game/src/properties.rs` is the check, run it by name with `cargo_test`). Ruled out: a comment line, a trailing text line, or any bytes the core reader skips; a first attempt did that (`// camp: `), broke that test (seed 8942) and was thrown out. If the choice needs a `game-core` change outside `Writes:` or a design call, `block` with the options instead of choosing.
- Drop the lineage overlay in `saves::load`: a loaded life reads nothing from the lineage file (ADR 0026).
- In `bury`, write the life's layout to `lineage.camp` beside the purse, before the save is removed.
- Change the spec's "the save carries nothing new" line to the decision above.
- Test that a camp grown by `grow(n)` survives a save round-trip unchanged, that a load ignores a different `lineage.camp`, and that a buried life's layout is the next life's starting layout.

Done when: the tests pass, `scripts/check.sh` is green, the slice is marked done and committed.

## Out of scope

- Who comes, when, and what keeps them (prosperity).
- Declining buildings' looks per stage beyond storing the stage (prosperity slice 5).
- Moving the camp's entrances or redrawing the site after slice 1.

## Follow-ups

- camplab's slowness is not carried: the spec's bitsets, enumeration and articulation points replace it; measure against the time ceiling, not by feel.
- A household's back by its trade (a smith's coal heap, a trader's crates).

## Connections

**Reads**
- settlers: `settle` takes the household prosperity draws at a homecoming *(planned: prosperity 3)*
- legacy: the gap's size decays the wear field; ruin spots on the site stay legacy's *(planned: camp-growth 5)*
- dives: each homecoming cycle walks every door, raising wear *(planned: camp-growth 5)*

**Read by**
- dives: `camp_floor` builds the camp floor from the site and the stored layout
- legacy: the lineage file keeps the layout across lives; burying writes it back, and a life's save carries it meanwhile *(planned: camp-growth 8)*
- settlers: a household that cannot settle waits, its site staked *(planned: camp-growth 5)*

## Relations

- part_of [[Plans]]
- builds_on [[camp-generation]]
- builds_on [[building-generation]]
- builds_on [[prosperity]]
- builds_on [[0005-rng-streams]]
- builds_on [[0042-content-loads-in-one-phase]]
- relates_to [[dives]]
- relates_to [[legacy]]
