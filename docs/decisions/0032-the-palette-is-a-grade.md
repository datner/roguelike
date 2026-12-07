---
permalink: roguelike/decisions/0032-the-palette-is-a-grade
title: 0032-the-palette-is-a-grade
type: adr
status: accepted
---

# 0032 — The palette is a grade a phase carries; look only

Date: 2026-11-16

## Context

The art direction (`docs/look.md`) gives each phase its own colours, and the owner ruled Ash for
the Stillness on the mock shots. Content (`Appearance`, terrain) already has colours of its own.

## Decision

- [decision] **A phase carries a `Palette` in `data/phases.ron`**: `sat`, `tone`, `gain`, `contrast`, `dark`, `remembered` (how the world's colours are graded), and `dim`, `light`, `light_deep`, `light_pale` (for the frontend's light). A missing field is the identity, today's colours; only the Stillness is filled until the other editions.
- [why] A palette that replaced the content's own colours would need a sweep over blueprints for every phase and every new thing.
- [why] Percents are integers so `Phase` stays `Eq`.
- [decision] **`game` grades world cells** (`Palette::world`, in `render_unlit`) as their colours are made: terrain, remembered ground and items, creatures. Marks that are the game speaking (telegraph, intent, cursor) set backgrounds after the grade and keep their colour. The item colours the panels show are graded by the same function (`ItemView`), so the page and the map agree. `Palette::grade` is the grade without `gain`, for text.
- [decision] **The palette is look only.** No rule reads it, it is not saved, sight and light strength are unchanged, and it draws no randomness; the invariants on determinism and time are untouched.
- [decision] **The mock renderer reads the same `Palette`** from `data/phases.ron` and calls the same functions. Only the mock's own marks (blood, intent) stay in `docs/look/scenes/marks.palette`.
- [why] A mock shot and the game cannot drift.

## Consequences

- A new phase's look is one record; content written later is graded for free.
- The grade rounds to bytes once, so a mock and a game cell can differ by one level at most.
- `dim` and the light's three colours are data `game` does not read yet: the frontend's light
  (slice 3 of plan `look`) does.

## Addendum (2026-12-07): a palette may deepen

- [decision] **`sat_at_top` makes a palette's saturation fall with the floor**, from it at the top of a dive to `sat` at the bottom (`phase::palette`); `None`, the default, keeps `sat` everywhere.
- [why] The Stillness is ash, but a dive should start in colour and lose it going down: the owner asked for depth to be felt, and a fixed monochrome from the first floor made the whole dive look the same.
- [decision] **Camp is the top.** A palette that deepens reads its top value at camp, since camp is no floor of a dive.
- [why] The one place that reads a floor's depth is the palette's own, and camp has none to be at.

## Relations
- part_of [[Decisions]]
- relates_to [[0020-windowed-frontend-egui]]
- relates_to [[look]]
