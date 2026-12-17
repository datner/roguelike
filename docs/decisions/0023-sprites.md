---
permalink: roguelike/decisions/0023-sprites
title: 0023-sprites
type: adr
status: accepted
---

# 0023 — Sprites named in content, drawn by frontends that can

> `term` no longer exists (`cleanup` plan): read its mentions below as history.

Date: 2026-10-22

## Context

The windowed frontend (ADR 0020) can draw images, and animated tiles were
part of why it was chosen. `term` can only draw glyphs.

## Decision

- [decision] `data/tiles.ron` names an atlas image beside it, the size of one cell (a terminal cell's shape, 8×16), each sprite's frames as atlas cells with a frame time, and which sprite each terrain uses.
- [why] What a thing looks like is content (ADR 0004), and `game` outputs `Grid<Cell>` (ADR 0001).
- [decision] An `Appearance` may name a sprite. Names are checked against the table when blueprints load, so a missing sprite fails at load. Saves keep the name; the save version moved to 27.
- [decision] `Cell.sprite` carries a `SpriteId` (assigned at load, never saved), set only on tiles in view: remembered ground stays dim glyphs. A thing without a sprite shows its glyph, not the ground's sprite.
- [why] Dim remembered glyphs keep memory readable and need no "remembered" flag on the cell.
- [decision] Frontends pick the frame from their own clock (`Sprite::frame`); (`term`, now deleted, ignored sprites.) `gui` loads the atlas with `image` (PNG only), draws sprites shaded by the light, and starts with glyphs: F2 switches, a window setting rather than a game key.

## Consequences

- New art is a PNG and table entries; no code.
- The shipped `data/tiles.png` is a placeholder (floor, wall, exit, the
  player, an animated goblin and torch).
- A sprite is one layer: an item on a floor tile hides the floor's sprite.
  Layers would be a later change to `Cell`.

## Relations
- part_of [[Decisions]]
- relates_to [[0020-windowed-frontend-egui]]
- relates_to [[0004-data-driven-blueprints]]
- relates_to [[0001-workspace-and-rendering-seam]]
