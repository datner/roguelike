---
permalink: roguelike/plans/map-glyphs
title: map-glyphs
type: plan
status: done
open_slices: 0
---

# Plan: map-glyphs

Summary: Items, furniture and two terrain tiles that shared a glyph with grass, water, the dolls or a creature letter get their own JuliaMono glyph, chosen to read by shape at map size; a coverage test keeps every map glyph in the font.
Read first: docs/look.md (Rules of the look), docs/decisions/0044-the-gui-font.md, `state::render::terrain_look`.

## Goal

The glyph study (2026-12-16) found map glyphs that read only by colour or not at all: books and charms drawn `"` like grass, hides and a spell drawn `~` like water, furniture drawn as creature letters (`A` the Pyre and the Ash Giant, `Y` the sconce and the Cave Ape, `u` the brazier), `&` shared by dolls, a rope and an hourglass, `^` by four unrelated things, and `'` and `°` too small to see. Readability beats familiarity (the owner). Every pick below was rendered at map size (18 px JuliaMono on floor dots) and judged against its neighbours; the strips are `/tmp/glyphcmp/out2/*@3x.png` and `/tmp/glyphcmp/out5/*@3x.png`.

## Decisions

- [decision] **A map glyph is told apart by shape, not hue: no two kinds of thing share one where they can stand together** (items with terrain, furniture with creatures). Creature letters stay; a letter is a creature.
- [why] Look rule 8 and the log's "not hue alone" already say colour cannot carry meaning alone; the map had no such rule, and a book on grass vanished.
- [decision] **Missiles keep their line glyphs** (`- | / \`): `gui/src/fx/mod.rs` turns them along the flight line. Javelins and the rooted knife stay `|`, arrows `-`, knives `/` and `\`.
- [decision] **Fixtures stay as they are.** `fixtures/data/` is refreshed only when the data's format changes (CLAUDE.md); this changes values, not format, so `front`/`gui` tests and shots keep the old item glyphs. The two terrain glyphs are in `game` and show in shots.

**The swaps** (the owner gave the pick, 2026-12-17):

| Who | Now | New | Codepoint | Why |
|---|---|---|---|---|
| EdgeManual, FencingManual, Journal, KickingPrimer, LungeTreatise, Memoir, RuinedPage, TalismanOfLight, TriSwordScroll | `"` | `▤` | U+25A4 | grass is `"`; a ruled block reads as a page |
| Charm, RimeCharm | `"` | `◊` | U+25CA | grass; an open diamond |
| ChainLightning | `~` | `ϟ` | U+03DF | water is `~`; a bolt |
| Flint, Ironstone, EmberSlag | `*` | `⬣` | U+2B23 | `*` is every bolt and flame; a lump (`◆` was too close to the charm's `◊`) |
| Pyre | `A` | `▲` | U+25B2 | the Ash Giant's letter |
| Campfire | `^` | `Δ` | U+0394 | `^` was four things; the pyre's fire, open |
| Brazier | `u` | `🝥` | U+1F765 | a creature-like letter; a crucible's funnel |
| WallSconce | `Y` | `Ψ` | U+03A8 | the Cave Ape's letter |
| Lantern | `%` | `⍟` | U+235F | frees `%` for food; a ring with a star (`⊙` was too close to the circlet's `◎`) |
| LoafOfBread | `(` | `◒` | U+25D2 | `(` is blades and the mantle; a half loaf |
| StoppedHourglass | `&` | `⧗` | U+29D7 | the dolls' glyph |
| Doll, ArcherDoll, SkirmisherDoll, SparringDoll | `&` | `🯆` | U+1FBC6 | a stick figure, arms raised: a dummy |
| KnottedRope | `&` | `§` | U+00A7 | the dolls' glyph; a knot |
| EmberCirclet | `^` | `◎` | U+25CE | a ring, not a plain `○` |
| FlintPoint, RatTooth | `'` | `ᐯ` | U+142F | a speck; a clean point (triangles were taken by the fires) |
| Rune, FireRune | `°` | `ᛗ` | U+16D7 | the weakest glyph on the map; sturdy rune strokes |
| RatHide, Vellum | `~` | `⎕` | U+2395 | water; a sheet |
| GoblinBone | `~` | `∞` | U+221E | water; two knobs |
| Sapling | `\|` | `♣` | U+2663 | `\|` is javelins; a leafy shape |
| Torch, MountedTorch | `/` | `⫯` | U+2AEF | the knives' slash; a pin with a ring on top |
| Buckler | `]` | `⊕` | U+2295 | a round shield with its boss (armour keeps `[`) |
| AbandonedCamp | `^` | `⌂` | U+2302 | a hut |
| Tile::DoorOpen (`terrain_look`) | `'` | `⊓` | U+2293 | a speck that was also grass and the slit; an arch |
| Tile::Rope (`terrain_look`) | `\|` | `⌇` | U+2307 | the javelins' bar; wavy |

- [decision] **Kept:** caltrops `^` (alone on it once the others move), the workbench `=` (the only one at camp, and `Π`/`⫪` read as the open door's arch), the slit `'` (a [Claude] draft of its own), every creature letter, smoke `▒`, the player `☺`.
- [decision] **A glyph names the thing's shape, so the buckler is round (`⊕`), and `⛨` (U+26E8, a kite shield with a cross) is kept for a kite shield** (the owner, 2026-12-17). `⛉ ⛊` (U+26C9, U+26CA, plain shields) are left for a tower or heater shield.
- [why] A kite shield on the buckler would leave nothing for the real one; `⊕` read most clearly as round with a boss and unlike the circlet's `◎` (strip `/tmp/glyphcmp/out6/buckler@3x.png`).
- [decision] **Pyre `▲` and campfire `Δ` differ only by fill.** Both are fires you stand by, so the closeness is meaning, not confusion.

## Slices

### 1. The swaps — done (mechanical)

Needs: none
Task: T56
Scout: `scripts/item.sh --range terrain_look game/src/state/render.rs`, `cargo rq values Appearance.glyph`, `rg -n 'DoorOpen|Tile::Rope' game/src --glob '*test*'`, `rg -n 'SOURCE_MARKS|mod font_coverage' gui/src/theme.rs`
Writes: the 40 `data/entities/*.ron` files in the table, `game/src/state/render.rs`, any game test the scout's `rg` shows pinning `'` or `|` for an open door or rope, `gui/src/theme.rs`, `docs/look.md`, `gui/tests/snapshots/*.png` (only those `scripts/shots.sh --check` reports), `docs/MAP.md`

- In each file the table names, set `Appearance(glyph: …)` to the new glyph, at the line `cargo rq values Appearance.glyph` gives. Inheritors (ArmoredDoll, NimbleDoll) follow Doll and need no edit.
- In `terrain_look`, set `Tile::DoorOpen` to `'⊓'` and `Tile::Rope` to `'⌇'`.
- If a game test pins the old open-door or rope glyph, update it to the new one.
- In `gui/src/theme.rs`'s `font_coverage`, add a test `every_map_glyph_is_in_the_font_and_fits_one_cell` that checks, as the source-marks test does, the 24 new glyphs in the table.
  Why: a glyph the font lacks falls back to egui's own font and breaks rule 1 silently (ADR 0044).
- Add the first decision above to docs/look.md's ground look paragraph, one sentence.
- Run `scripts/shots.sh --check`; `--update` the shots it reports (open doors, rope) and commit them.

Done when: `cargo rq values Appearance.glyph` shows every new glyph in the table, the coverage test passes, `scripts/shots.sh --check` is clean, `scripts/check.sh --changed` is green, the slice is marked done and committed.

## Image checks

- Slice 1: In the shots that show an open door or a rope, does the door read as an opening and the rope as a rope, distinct from the wall beside it?

## Out of scope

- Stretching box and block glyphs to their tile, and cave walls: the `wall-fill` plan.
- Refreshing `fixtures/data/` (Decisions).
- Sprites (ADR 0023) and the palette.

## Connections

Exempt: content values and the look; it adds no system, and no rule reads a glyph.

## Relations

- part_of [[Plans]]
- builds_on [[Art direction]]
- builds_on [[0044-the-gui-font]]
- relates_to [[wall-fill]]
- relates_to [[terrain-look]]
