---
permalink: roguelike/plans/building-variety
title: building-variety
type: plan
status: open
open_slices: 5
---

# Plan: building variety

Summary: Camp buildings differ by trade and by seed: a larger furniture set, more room kinds, two or three layouts of each building, and a back that holds what the household's trade makes, all as data on the camp-growth seams.

Read first: `docs/specs/camp-generation.md` (Content, Furnishing, The back of a lot, Rooms and growing in place), `docs/plans/camp-growth.md`, `docs/plans/prosperity.md`, `docs/glossary.md` (piece, room, household, lot), ADR 0004, ADR 0042, `game/src/base/camp/` (`building.rs`, `shell.rs`, `rooms.rs`, `household.rs`), `data/camp/`.
Crate: game (layer 9); the module is `game/src/base/camp/`.

## Goal

Every household today raises the same two or three buildings: a smithy is always a forge, anvil and counter, and a cottage is a bed, a table and chairs. Camp-growth built the machinery (legends, pieces, rooms, a back); this plan fills it. Content leads, and code is added only where data cannot say it: a building with alternate layouts, and a piece that stands in the back of the lot.

## Decisions

- [decision] **Content first, three small seams.** The furniture set, room kinds and richer buildings are data on the existing `Building` and `Piece`. Code changes only for variants (slice 4) and back pieces (slice 5).
- [why] The camp-growth spec already made furniture blueprints, legends per building and room kinds free strings, so most of the variety needs no new type.
- [decision] **No new household draws.** Households, trades, `from`, `upkeep` and slots stay as prosperity has them; this plan changes what a household's buildings look like, not who comes or when.
- [why] A new household moves prosperity's numbers and needs the balance bench; a richer building does not. Healer, library and stable households wait for settlers.
- [decision] **A variant is a building the household may raise in place of another.** A household's `buildings` entry names a building; a building may list `variants` (building ids of the same role), and the seeded camp stream picks one when the household settles. The pick is stored with the settled building, so a stored camp never redraws.
- [why] `Household::found` already opens a variant household that shares buildings; this does the same one level down, and keeps the household's trade, wants and slots out of it. The inn's tiers stay single buildings: they grow in place into the next tier, so a variant there would break `rooms::grow`.
- [decision] **A piece may stand in the back.** `Piece.back: bool` puts an outside piece in the lot's back, at the far end from the street, as a pen is. A smith's coal heap and a trader's crates are then data.
- [why] This is camp-growth's own follow-up (a back by its trade); a `Back` variant per trade would grow a closed enum with every trade.
- [decision] **Furniture has the part it needs and no more.** New furniture is `Furniture`, `BlocksMovement` (or `walkable` for a rug), `KeepsClear` where a table, bench or heap needs room, `Name` and `Appearance`. No part for use or contents: containers and what furniture does are a later design talk.
- [why] Furniture that does things (a bed that rests, a chest that holds) crosses items, crafting and the camp places; the owner has not asked for it, and the look comes first.
- [decision] **Room kinds are strings a building lists.** New kinds are `workshop`, `storeroom`, `study`, `loft`; the glossary's list (`common`, `kitchen`, `bedroom`, `hall`) grows by them. The common room stays the first listed and the one the door opens into.
- [decision] **Ruin and struggling looks are not here.** Prosperity slice 5 owns what a `Struggling`, `Shuttered` or `Ruin` building looks like.

## Slices

Each slice ends with `scripts/check.sh --changed` green and a commit, and is marked done here first. Camplab's golden snapshots change with any building; regenerate them with the slice and read the diff.

### 1. Furniture set — open (development)

Needs: none
Scout: `cargo rq names`, `cargo rq show Chair Barrel Hearth Counter Bed Candle`, `cargo rq refs Furniture`, `scripts/item.sh KeepsClear`
Writes: `data/entities/*.ron` (new), `fixtures/data/entities/*.ron` if the fixtures twin lists furniture (`cargo rq twin`), `docs/glossary.md` (furniture line)

- Add furniture entities, each a file in the style of `Chair.ron` with a distinct glyph and colour inside its group, and `KeepsClear(1)` only for fires and workbenches: Workbench, Loom, Rack (tools or weapons), Kiln, Shelf, Chest, Stool, Bench, Rug (`walkable`), Cradle, Crates, Scales, Sign, Reliquary, Bell, Well, Woodpile, CoalHeap, DryingLine, Scarecrow.
  Why: the legend maps one char to one blueprint, and a glyph clashing inside one building's legend is a load error, so choose across the set, not per file.
- If a new glyph reads like terrain (a wall or tree), pick another; check `data/tiles.ron`.
- Test that every entity added loads with `Furniture` and a unique `Name`.

Done when: the new entities load, the test passes, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 2. Richer buildings, same shape — open (development)

Needs: 1
Scout: `cargo rq refs smithy house cottage shrine cook trader`, `scripts/item.sh Building Room Piece`, `scripts/doc.sh docs/specs/camp-generation.md "Rooms and growing in place"`
Writes: `data/camp/buildings/{smithy,house,cottage,shrine,cook,trader}.ron`, `docs/glossary.md` (room kinds), camplab goldens

- Give each existing building a second room where its size allows, with `rooms` and `room:` pieces: smithy (`workshop` common, a `storeroom` with Rack and Shelf), house and cottage (`common`, `bedroom`, Chest and Stool, Rug in common), shrine (`common` with Bench and Reliquary, a `study` with Shelf), trader (`common` counter, `storeroom` with Crates and Shelf), cook (`common`, `storeroom` with Barrel and Shelf).
- Raise the size ranges only as much as a second room needs (`min` cells per room); keep every `size` inside the smallest lot the camp cuts.
  Why: a building that cannot fit a lot is a household that waits.
- Add the new room kinds to the glossary's `room` entry.
- Run the camp tests over several world seeds; a household that now fails to settle means the sizes are too large.

Done when: every building loads, the camp tests pass over the existing seeds, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 3. Backs by trade — open (design)

Needs: 1
Scout: `scripts/item.sh Piece Back --range household`, `scripts/doc.sh docs/specs/camp-generation.md "The back of a lot"`, `cargo rq refs Garden`
Writes: `game/src/base/camp/building.rs`, `game/src/base/camp/household.rs` (back laying), `data/camp/buildings/{smithy,trader,cook,shrine}.ron`, `docs/specs/camp-generation.md` (Data), camplab goldens

- Add `Piece.back: bool` (serde default false), valid only on `inside: false` pieces; load validation rejects it on an inside piece.
- Place a `back` piece after the pen and coop and before the garden, in the part of the lot farthest from the street, under the same reach and keep-clear rules; a piece that fits nowhere is dropped with a note, as ever.
- If the lot's back has no room, drop the piece and leave the garden; never shrink the garden below its row rule.
- Give the smith a CoalHeap and a quench Trough, the trader Crates and Scales, the cook a Woodpile, the shrine a Bell.
- Test that a back piece lands behind its building, never on a lane, and that two seeds give two layouts.

Done when: back pieces appear in a camplab render of each trade, the tests pass, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 4. Variants — open (design)

Needs: 2
Scout: `scripts/item.sh settle Household Building --range`, `rg -n "buildings" game/src/base/camp/household.rs game/src/base/camp/layout.rs`, `scripts/item.sh Settled`
Writes: `game/src/base/camp/building.rs`, `game/src/base/camp/household.rs`, `game/src/base/camp/layout.rs` (the stored pick), `game/src/save` (version bump if `Settled` changes), `data/camp/buildings/*.ron` (new variants), `docs/specs/camp-generation.md`, `docs/glossary.md` (variant)

- Add `Building.variants: Vec<String>`; load validation requires each to be a building of its own with no `variants` and the same `core` kind of use (it lists its own legend).
- On `settle`, draw one of the building and its variants from the CAMP stream and raise it; store the chosen id in `Settled` so a loaded camp never draws again.
  Why: the layout is stored, never regenerated from seeds.
- Never draw for the inn's tiers or any building a `rise` will grow.
- Write two variants for each of smithy, house and cottage: a long hall with the door on the long side, and a compact one with a loft room; give each its own legend and pieces.
- If the stored layout's format changes, bump the save version and carry old camps over with no variant.
- Test that the same seed picks the same variant, a loaded camp keeps it, and the inn never varies.

Done when: the tests above pass, a camplab render shows more than one smithy shape over ten seeds, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 5. Look at the result — open (development)

Needs: 3, 4
Scout: `ls scripts/camplab*`, `scripts/shots.sh --help`
Writes: `docs/plans/building-variety.md`, `docs/specs/camp-generation.md`, shots if the camp floor drawing changes

- Render a camp of eight seeds with camplab and read the output for what repeats, what crowds and what never fits; fix building data, not code.
- If a glyph or colour clashes in the gui's camp view, run `scripts/shots.sh --check` and show the owner a cropped shot.
- Record what the owner wants next (containers, interactive furniture, doors and windows) as follow-ups here.

Done when: camplab over eight seeds shows no dropped core, no lot left waiting from size, the owner has seen a shot, `scripts/check.sh --changed` is green, the slice is marked done and committed.

## Out of scope

- Containers and furniture that does something (rest, craft, hold): a design talk.
- New households (healer, library, stable) and anything in prosperity's draw.
- Door, window and wall variants: `space-api.md` leaves them out.
- Looks for `Struggling`, `Shuttered` and `Ruin` (prosperity slice 5), and wear indoors.
- Upper storeys and stairs.

## Connections

**Reads**
- settlers: `settle` raises a household's building, now one of its variants *(planned: building-variety 4)*
- dives: `camp_floor` draws the camp from the stored layout, which now keeps the variant *(planned: building-variety 4)*

**Read by**
- settlers: a ruin's stage keeps the building it was raised as, so a later look can read its variant *(planned: building-variety 4)*
- legacy: a ruin spot's kept record reads the building the household raised, so a ruin keeps its variant *(planned: building-variety 4)*

## Relations

- part_of [[Plans]]
- builds_on [[camp-generation]]
- builds_on [[camp-growth]]
- builds_on [[prosperity]]
- builds_on [[0004-data-driven-blueprints]]
- builds_on [[0042-content-loads-in-one-phase]]
- relates_to [[building-generation]]
