---
name: add-building
description: Add or change a camp building (a smithy, cottage, shrine...) or a household that raises it. Use when asked for a new building, a new layout of one, more rooms in one, or a household that settles at camp. Mostly one RON file; no Rust unless the format lacks a field.
---

# Add a building

A building is one file, `data/camp/buildings/ID.ron`, whose `id` equals the file stem. A household (`data/camp/households.ron`, one line each) names the buildings it raises. Furniture is `add-furniture`. Spec: `docs/specs/camp-generation.md` (Content, Furnishing, Rooms and growing in place).

## Furniture you can name in a legend

Every blueprint below has `Furniture`; the legend value is its file name (`"CoalHeap"`). Use these before asking for a new one (skill `add-furniture`); `rq show NAME` gives its glyph and parts. Walkable ones (no `BlocksMovement`) are marked `~`; `k` keeps other furniture one tile clear.

- **Sleep:** Bed, Cot, Bunk, Hammock, Pallet~, Bedroll~
- **Sit and eat:** Table, Chair, Stool, Bench, Counter, Desk, GamingTable
- **Store:** Chest, Cupboard, Wardrobe, Dresser, Shelf, Bookcase, Larder, Strongbox, Pegboard, Barrel, Crates, Sacks, Jug
- **Wash and look:** Basin, Tub, Mirror, Rug~
- **Fire and cook:** Hearth k, Oven, Cauldron k, Spit, Candle, ChoppingBlock, Churn, Mortar, Quern
- **Smith and fit:** Forge, Anvil, Bellows, Vise, Grindstone, Workbench k, Kiln k, Rack, Sawhorse, Trough
- **Cloth, leather, clay:** Loom, SpinningWheel, Spindle, TanningRack, PottersWheel, DryingLine~
- **Trade and sign:** Scales, Sign, Cart, Ladder, Lectern, Globe, Awning~
- **Shrine:** Altar, Reliquary, Bell, Censer, Font, Statue, Pillar, Post, SkullRack
- **Grave and marker:** Headstone, Cairn, Sundial
- **Music:** Drum, Harp
- **Back of the lot and yard:** Well, Woodpile, CoalHeap, Haystack, Trellis, Beehive, Scarecrow, Stump, Coop, Kennel, Manger, HitchingPost
- **Light** (each carries a `Light` part): Sconce, StandingTorch, HangingLamp, FirePit, Taper
- **Wall decor:** Banner~, Tapestry~, Map~, Trophy, WeaponDisplay, Shield, Portrait
- **Ruin and decay** (for `Struggling`, `Shuttered` and `Ruin` stages): Rubble~, BrokenChair~, Cobweb~, Bones~, Ash~, Rot~, OverturnedTable, SplinteredBarrel~
- **Healer and alchemist:** Alembic, Retort, Crucible, Athanor k, ScryingBowl, HerbRack, PotionShelf, Bandages~, Sickbed
- **Butcher and fisher:** MeatHook, SmokingRack, Slab, SaltingTub, FishRack, Net~, Boat
- **Grim:** Stocks, Pillory, Gallows, Gibbet, Cage, Manacles, BrandingIron
- **Yard and farm:** Compost, RainBarrel, WaterButt, Bucket, Fence, Gate~, Firewood, Scythe, Plough, Seedbed~, Dovecote, Windchime
- **Training:** Target, StrawDummy, Quintain, Weights, SparRing~
- **Camp only:** BuildingSite~ (a staked lot, never a building's piece)

## Steps

1. **Read two examples**, not the spec: `rq show smithy` (core, wall piece, outside piece near water, yard) and `rq show alehouse` (rooms with `room:` pieces, `around` chairs). `rq names` lists the others.
2. **Write the file**, copying:

```ron
Building(
    id: "smithy",
    legend: {'^': "Forge", '&': "Anvil", '-': "Counter", '%': "Barrel"},   // local glyph: furniture blueprint
    core: ["^&"],                // stamped against a real wall; ' ' is anything, '.' must stay floor
    size: (w: (5, 8), h: (4, 6)),  // inside floor, a range each
    wing: 30,                    // % chance of a second rectangle (an L); omit for none
    open_side: true,             // one side open to the street; omit for a walled door
    door: Side,                  // Street | Side | Back; omit for the default
    rooms: [(kind: "common", min: 9, outer: true), (kind: "storeroom", min: 3)],  // first = the door's room; omit for one floor
    pieces: [
        (inside: true,  stamp: ["-"],  wall: true),                      // keeps to a wall
        (inside: true,  stamp: ["o"],  around: [(glyph: 'r', count: (1, 2))], room: Some("common")),
        (inside: false, stamp: ["%"],  count: (0, 2)),                   // outside, at the wall
        (inside: false, stamp: ["uu"], near: Some(Water)),               // near Water | Road | Entrance | Rock
    ],
    yard: Some(70),              // % chance of a fenced yard behind the open side
)
```

   - Keep `size` modest: the smallest value must fit the smallest lot, or the household waits. Core extent + 2 must fit `size`'s smallest (a load check).
   - A piece's `room` must be a kind in `rooms`, and only on `inside: true`.
   - A core may be any width or height that fits `size` (core extent + 2 must be at most the smallest `size`); a 5-wide core `⚑*_*⚑` works. Rooms are the usual way to fail the 90% build test: `rooms` with `door: Side` built only half the seeds (the `still`), and the default street door built all; keep a room's `min` small (3 to 9) and try the default door first.
   - Stamps are rows of legend glyphs; a piece that fits nowhere is dropped, never forced, so list more than you need.
3. **Give it a household** if nothing raises it: add a line to `data/camp/households.ron` copying a neighbour (`buildings: [front, rest...]`, `back: [Garden|Coop|Pen]`, `wants: [Near(...)/Away(...)]`). A new household changes who comes and when: its `trade`, `from`, `upkeep` and `slots` are prosperity's. Stop and ask the owner before adding one, and run `balance` after. To vary an existing household's look, edit its building instead.
4. **Never touch the inn's buildings** (`lean-to`, `alehouse`, `crossroads`) without reading `rooms::grow`: each grows into the next in place, so their cores and rooms must stay compatible.
5. **Check.**
   - `cargo_test` package `game`, filter `camp::`: the catalogue loads (legend names a `Furniture` blueprint, glyphs in the legend, core fits, rooms listed) and twenty households settle and pass every check.
   - See it: `CAMPLAB_BLESS=1 cargo test -p camplab` rewrites `camplab/snapshots/*.txt`; read the diff (`git diff camplab/snapshots`) for the building you changed and keep the blessed files in the commit. camplab itself is a window: never run it.
   - `project_check` (changed). A changed building moves no balance numbers; run `balance` only if you added or edited a household.

## Don'ts

- Don't hardcode: no Rust for a building, a room kind or a piece. A missing field (a variant, a back piece) is a plan slice (`docs/plans/building-variety.md`), not a hack.
- Don't invent a room kind without adding it to `docs/glossary.md`'s `room` entry.
- Don't copy to `fixtures/data/` unless the format changed (`scripts/fixtures.sh FILE...`).
- A load error names the building and the check; fix the data, not the check.
