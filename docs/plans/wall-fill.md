---
permalink: roguelike/plans/wall-fill
title: wall-fill
type: plan
status: done
open_slices: 0
---

# Plan: wall-fill

Summary: Box-drawing, block and Legacy Computing glyphs on the map are stretched to fill their whole tile, so Castle walls join with no gaps, and cave walls are carved from solid blocks and diagonal half-tiles picked from their neighbours instead of a field of `#`.
Read first: docs/look.md (Rules of the look; the ground look paragraph), docs/plans/terrain-look.md (Decisions: ground look, masonry), docs/decisions/0044-the-gui-font.md, `gui/src/map_view.rs` (`glyph`, `draw`), `game/src/surface.rs` (`look`, `masonry`).

## Goal

JuliaMono draws every glyph 0.6 em wide, so on the map's square 18 × 18 tile a glyph is about 10.8 px wide with 7 px of black beside it, and its rows do not meet either. Glyphs made to tile (box lines, blocks, the Legacy Computing wedges) therefore never join: the Castle's box walls show as a dashed frame, and a solid block reads as a row of bricks. The glyph study (2026-12-16, crops in `/tmp/glyphcmp/out3/walls@2x.png`, rendered as `map_view` draws) showed every candidate leaving gaps. Stretch exactly those glyphs to their tile, then use what that opens: cave walls drawn as carved rock.

## Decisions

**Fill glyphs**: the glyphs drawn stretched to their whole tile.

- [decision] **A fill glyph is one in Box Drawing (U+2500–U+257F), Block Elements (U+2580–U+259F), Legacy Computing's tiling part (U+1FB00–U+1FBAF: sextants, wedges, eighths, shades, diagonals) or the four full-tile triangles `◢ ◣ ◤ ◥` (U+25E2–U+25E5).** `gui` decides it from the codepoint, in one function `map_view::fills(char) -> bool`; `Cell` and `game` do not change.
- [why] How a glyph sits in a tile is drawing, the frontend's business (ADR 0001, 0020). These ranges are exactly the glyphs Unicode made to tile edge to edge; every other glyph (letters, `#`, `■`, `☺`, and Legacy Computing's symbols from U+1FBB0 on, such as the doll's stick figure `🯆`) keeps its shape and stays centred.
- [decision] **A fill glyph is mapped from its block cell to the tile, not from its own ink.** The block cell is the ink rectangle of `█` (U+2588) at the map font, which by definition is the whole block cell. Every fill glyph is laid out, then its mesh is scaled and moved so that rectangle lands exactly on the tile rect; x and y scale separately.
- [why] Mapping each glyph's own ink would blow `═` up into a full-tile slab. Using `█`'s box keeps a line a line, a half block a half, and a wedge's slope where the font put it. Box lines come out about 1.7 times thicker across than along; that is the cost of a square tile, and it still reads as a line.
- [decision] **The four triangles `◢ ◣ ◤ ◥` map from their own ink box instead.** They are Geometric Shapes, not block elements: JuliaMono draws them in a square from the baseline up (`◣ ◤ ◥` at 0..1200 × 0..1100 units, `◢` inset to 50..1150 × -20..1080), while the block cell of `█` is 0..1200 × -450..1900. Mapped by the block cell they cover under half the tile's height and float above its foot.
- [why] The first preview did exactly that, and the owner saw that the slopes did not join the blocks beside them (2026-12-17). Mapped from their ink, all four fill the tile corner to corner, and `look` confirmed they meet the solid blocks edge to edge (`/tmp/glyphcmp/out7/cave-solid@3x.png`). Every Legacy Computing wedge (U+1FB3C–U+1FB6F) is drawn on the block cell, so the block-cell rule holds for them (measured: each wedge's ink is the full cell or a part of it on the cell's own lines).
- [decision] **Stretch the glyph's mesh, not a picture of it.** `map_view::glyph` lays the character out as a galley (`painter.layout_no_wrap`), copies its row mesh, maps each vertex's position through the block-cell transform, and adds the mesh with the font texture. Non-fill glyphs keep `painter.text` as now. The block cell is measured once per font size (the layout of `█`), not per tile.
- [why] It is still the one typeface (look rule 1: forbids a second typeface and art that replaces the glyph), drawn from the font's own outlines, so a sprite-free frontend and every shot get it. egui's `TSTransform` scales uniformly only, so the x and y scale go through the vertices.
- [decision] **Fill applies wherever `map_view::glyph` draws on the map**: ground, things and mounted things alike. Smoke `▒` and the chasm rim `░` therefore fill their tile too, which is wanted: smoke fills a tile, and the rim reads as an edge.

**Cave walls**: how `Walls::Rock` and `Walls::Even` draw once fill exists. The style is the owner's pick (below, Open); the shape rule is decided.

- [decision] **A rock face takes its shape from its 4 orthogonal neighbours.** A face (`surface::is_face`) with open ground on exactly two adjacent orthogonal sides (N and E, E and S, S and W, or W and N) and wall on the other two is an outer corner and draws the half-tile triangle filled toward its walls: open N+E draws `◣`, E+S `◤`, S+W `◥`, W+N `◢`. Every other face draws the face glyph. A wall that is no face keeps `#` (never in view).
- [why] Cave walls dug by `dive::build` step diagonally; a triangle on each outer step turns a staircase of squares into a slope, which is what makes it read as carved rock and not masonry. Open ground means any tile that is not `Wall` (off the map counts as wall), as `is_face` already treats it.
- [decision] **The face glyph is `█`, solid** (the owner, 2026-12-17, from the crops `cave-solid`, `cave-shade` and `cave-grain`).
- [why] It read most as carved rock, its slopes were crispest, and it left the most contrast for the floor and the creatures; `▓` was busier and the mixed grain read as noise.
- [decision] **Shade stays as the ground look has it**: `Rock` 85 to 100% by the hash, `Even` at `EVEN_SHADE`, before light and phase. Only the glyph changes.
- [why] Brightness variation over solid shapes is what keeps a block wall from reading as one flat slab (terrain-look: "brightness, never hue").

## Slices

### 1. Fill glyphs — done (development)

Needs: none
Task: T54
Scout: `scripts/item.sh --range glyph draw draw_mounted map_font gui/src/map_view.rs`, `rg -n 'map_view::glyph|glyph\(painter|fn glyph' gui/src`, `ls ~/.cargo/registry/src/*/epaint-0.37*/src/text/text_layout_types.rs`
Writes: `gui/src/map_view.rs`, `gui/src/theme.rs` (coverage test), `docs/look.md`, `gui/tests/snapshots/*.png` (the shots `scripts/shots.sh --check` reports), `docs/MAP.md`

- Add `fn fills(ch: char) -> bool` in `gui/src/map_view.rs` with the ranges in Decisions.
- In `map_view::glyph`, if `fills(ch)`, draw the stretched mesh as in Decisions; else keep `painter.text`. Read the galley's row mesh API in epaint 0.37 (`Galley.rows`, the row's `visuals.mesh`) from the registry source before writing.
  Why: egui moved its text types between versions; the code must match 0.37, not memory.
- Measure the block cell from `█` once per `FontId` (a small cache on the painter's side, or computed in `draw` and passed in); never per tile.
- Test in `map_view::tests`, with the bundled font loaded as the gui tests load it: `█`, `◢`, `◣`, `◤` and `◥` each drawn in a tile cover the tile rect to within 0.5 px on each side (their mesh's bounding box); `═` spans the tile's full width and stays thinner than a third of its height; `║` spans its full height; `.` is not a fill glyph and is drawn as before.
- Extend `theme::font_coverage` with a test that `█ ═ ║ ◢ ◣ ◤ ◥ ▓ ▒ ░` are in the font.
- Add one sentence to docs/look.md's ground look paragraph: box, block and Legacy Computing glyphs are stretched to fill their tile; everything else stays centred.
- Run `scripts/shots.sh --check`; `--update` the shots it reports (castle, pit, terrain, sconce, slits at least) and commit them.

Done when: the tests above pass, `scripts/shots.sh --check` is clean after the update, `scripts/check.sh --changed` is green, the slice is marked done and committed. Image check below.

### 2. Carved cave walls — done (development)

Needs: 1
Task: T55
Scout: `scripts/item.sh --range look is_face masonry game/src/surface.rs`, `scripts/item.sh --range rock_shade_varies_but_is_still even_walls_draw_one_shade game/src/surface.rs`, `cargo rq find 'walls:'`
Writes: `game/src/surface.rs`, `docs/look.md`, `docs/plans/terrain-look.md` (a pointer under its walls decision), `gui/tests/snapshots/*.png`, `docs/MAP.md`

- Add `fn rock(map: &Terrain, at: (i32, i32), h: u64) -> char` in `game/src/surface.rs`: `#` for a wall that is no face, the outer-corner triangle per Decisions, else `█`.
- In `look`, use it for `Walls::Rock` and `Walls::Even`; shade unchanged.
- Test: a 3 × 3 wall block with floor around it draws `◢ ◣ ◤ ◥` on its four corners per the rule and the face glyph on its sides, its centre `#`; a straight wall draws only the face glyph; `Even` draws the same glyphs at one shade. Update `rock_shade_varies_but_is_still` if it pins `#`.
- Replace `#` with the new rule in docs/look.md's ground look paragraph.
- Run `scripts/shots.sh --check`; `--update` the cave and camp shots it reports.

Done when: the tests above pass, the shots are updated, `scripts/check.sh --changed` is green, the slice is marked done and committed. Image check below.

## Image checks

The main session sends `look` the crops each slice's report names, one question a line:

- Slice 1: Do Castle walls join into unbroken lines at corners, tees and doors? Is any centred glyph (floor dot, creature, item) changed in size or place? Does smoke fill its tile?
- Slice 2: Do cave walls read as solid rock with sloped corners, and is the floor beside them still readable? Is any wall brighter than the lit floor?

## Out of scope

- Item and furniture glyph swaps: the `map-glyphs` plan.
- Two-tile slopes from the Legacy Computing wedges (U+1FB3C–U+1FB67): a later pass once slice 2 is seen.
- Sprites (ADR 0023) and the palette.
- Any gameplay change: walls stay `Tile::Wall`.

## Connections

Exempt: frontend drawing and the ground look of terrain-look; it adds no system, and no rule reads a glyph.

## Relations

- part_of [[Plans]]
- builds_on [[terrain-look]]
- builds_on [[Art direction]]
- builds_on [[0044-the-gui-font]]
- relates_to [[look]]
