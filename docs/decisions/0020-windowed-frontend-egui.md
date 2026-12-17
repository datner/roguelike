---
permalink: roguelike/decisions/0020-windowed-frontend-egui
title: 0020-windowed-frontend-egui
type: adr
status: accepted
---

# 0020 — Windowed frontend on egui, with a line for moving to Bevy

> `term` no longer exists (`cleanup` plan): read "term stays" below as history.

Date: 2026-10-21

## Context

Terminal cells make the game awkward to play: everything, map, panels,
overlays and cursors, is squeezed into one character grid. The
keyboard-centric controls are not the problem and stay; the mouse is a
complement. The vision also wants lighting, animated tiles, damage
numbers and hit effects. ADR 0001 kept room for a windowed frontend; this
is it. Plan: `docs/plans/gui.md`.

The candidates were eframe/egui, macroquad and Bevy.

## Decision

- [decision] **A new crate, `gui`, on eframe/egui**, beside `term`, with the same rules: it depends on `game`, sends `PlayerAction`s, reads plain views, never names hecs, `Command` or `Entity` (checked by `scripts/check.sh`). `term` stays and keeps working.
- [why] Most of the game's interaction is panels and lists, where egui is strongest and macroquad weakest. Bevy draws effects best but costs slow compiles, breaking releases and a second ECS.
- [why] UI written for egui moves into Bevy through `bevy_egui` almost unchanged, so starting on egui risks only the map renderer.
- [decision] **Keyboard first.** Every action has a key, and the keyboard flow (choosers, cursors, overlays) is designed first; the mouse adds hover and click shortcuts onto the same flows, never a mouse-only action.
- [decision] @effective[2026-10-21,2026-11-16) **The map is drawn with egui's painter**: tile quads with per-vertex colours for light, glyphs (later sprites) on top, a fixed tile size scaled by zoom. No custom wgpu shaders.
- [decision] **Effects are frontend state driven by data from `game`.** `game` reports what happened and where (generalising `ranged::Trail`); the frontend animates it on its own clock. Animation never feeds back into the simulation, so determinism is untouched.
- [decision] **Light is computed in `game`.** Light levels per tile are simulation (sight, later stealth); the frontend only decides how they look.

## When to move to `bevy_egui` (superseded by ADR 0031)

The owner decided against the move (ADR 0031). The list as it was written:

- [decision] @effective[2026-10-21,2026-11-16) Light that must blend smoothly across tiles beyond per-vertex interpolation: soft falloff that ignores tile edges, flicker with blurred edges, coloured light mixing from many sources.
- [decision] @effective[2026-10-21,2026-11-16) Glow, bloom, a CRT look, distortion, or any full-screen post-process.
- [decision] @effective[2026-10-21,2026-11-16) Particles: more than a few dozen short-lived sprites at once (blood, sparks, spell trails, weather).
- [decision] @effective[2026-10-21,2026-11-16) The first wgpu paint callback (`egui::PaintCallback`) or hand-written shader in `gui`.
- [decision] @effective[2026-10-21,2026-11-16) `gui`'s effects code becoming its own scene system: sprite batching, layers with z-order, tweening engines, a camera with smooth motion.
- [decision] @effective[2026-10-21,2026-11-16) Frame time over ~8 ms on a full zone view in a release build.
- [decision] @effective[2026-10-21,2026-11-16) Audio beyond one-shot sounds per event (mixing, spatial sound, music that reacts to play).

- [why] Any one of these triggers means building engine features by hand.

The move then
costs the map renderer and the effects layer; panels carry over through
`bevy_egui`.

## Consequences

- Real panels, readable text, tooltips and scrollable lists are cheap, and
  so are mouse shortcuts layered on the keyboard flows.
- Lighting stays per-tile tinting, with smooth gradients only through
  vertex colours. Animated tiles, damage numbers, flashes and shake are
  plain frontend tweens.
- (History: `term` is deleted, `cleanup` plan.) Two frontends: every user-visible feature needs UI in both until `term`
  is retired or frozen. That decision waits until `gui` covers everything
  `term` does.
- `gui` can't be run by an agent. Its logic is tested headless; drawing is
  checked by the user.

## Relations
- part_of [[Decisions]]
- relates_to [[gdd]]
- relates_to [[0001-workspace-and-rendering-seam]]
- relates_to [[gui]]
