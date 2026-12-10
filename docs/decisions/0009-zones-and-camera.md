---
permalink: roguelike/decisions/0009-zones-and-camera
title: 0009-zones-and-camera
type: adr
status: accepted
---

# 0009 — Zones, per-zone seeds, and the camera in `game`

Date: 2026-09-28

## Context
The fixed 40×20 room fit on screen and ignored its seed.

## Decision
- [decision] **Discrete fixed-size zones.** A zone is 160×60 tiles (constants in `game/src/zone.rs`), addressed by `ZoneCoord`. Only `(0, 0)` exists now; it is the whole map and saves as before.
- [why] Zones: we want generated caves bigger than the screen, and a path to a Qud-style world of many zones without building it yet.
- [decision] **A floor's size is its generator's.** `CaveParams` and `RoomsParams` carry `width` and `height`, defaulting to `ZONE_WIDTH` × `ZONE_HEIGHT`, so a dungeon's data sizes its floors and one that names none is laid out as before.
- [why] Floors: docs/plans/longer-floors.md needs floors longer than a zone without moving any seed of the existing dungeons.
- [decision] **Per-location seeds.** A zone's seed is the world seed mixed with the zone's x, then y, where mixing `s` with `v` is `splitmix64(s ^ splitmix64(v))`, written out in `game/src/zone.rs`. Never `std::hash`, whose algorithms may change between releases. A zone therefore regenerates identically from the world seed alone, whichever zones were visited first.
- [decision] **Streams.** The map and spawn streams (ADR 0005) are seeded from the zone seed; combat stays on the world seed. Generation attempt `n` uses the zone seed mixed with `n`, on the map stream id; the accepted attempt's stream becomes the map stream.
- [decision] **Cave generator.** Random fill, cellular-automata smoothing with a solid border, then only the largest 8-connected floor region (matching movement) is kept. If it covers less than `min_floor_fraction`, retry with the next derived seed, up to a fixed number of attempts, then settle for the largest. Tuning is data (`data/cave.ron`, ADR 0004).
- [decision] **Camera in `game`.** The view `game/src/state/render.rs` renders is exactly the viewport, centred on the player and clamped to the zone; a viewport larger than the zone centres it with blank padding. `game/src/camera.rs` holds the only screen↔world conversion. `gui` only says how many tiles fit (`gui/src/map_view.rs`).

## Consequences
- Every frontend gets identical scrolling for free; a frontend can't show
  tiles the camera didn't pick.
- Changing `data/cave.ron`, the mixing function or the generator's draw
  order changes every seeded world. Saves are unaffected: they store the
  map, not the seed-derived result.
- Tests other than the generator's use a hand-built room, so tuning the
  generator can't break them.
- Multiple zones, edge transitions and per-zone saves will need zone
  identity in `GameState` and the save format; revisit then. A deadzone
  camera would change only `game/src/camera.rs`.

## Relations
- part_of [[Decisions]]
- relates_to [[0005-rng-streams]]
- relates_to [[0004-data-driven-blueprints]]
