---
permalink: roguelike/decisions/0031-stay-on-eframe
title: 0031-stay-on-eframe
type: adr
status: accepted
---

# 0031 — `gui` stays on eframe/egui; no engine under the look

Date: 2026-11-16

## Context

ADR 0020 listed seven triggers for moving `gui` to `bevy_egui`, and the roadmap's look (smooth
flickering light, sliding motion, weather, sound that mixes) hits four of them. The triggers were written as "this means building engine features by hand".

## Decision

- [decision] **`gui` stays on eframe/egui.** The look, motion, weather and the page are drawn with the `Painter`: light as a subdivided mesh whose vertex colours carry the falloff, particles as quads in one mesh, motion as tweens on the frame clock, as `fx.rs` already does.
- [why] Moving `gui` to an engine (Bevy) costs more than the game wants from it, the owner judged: Bevy 0.20 with `bevy_egui` 0.43 means a second ECS, a port of every panel back to egui 0.36, a new headless shots harness and Bevy's compile times.
- [why] Staying on eframe leaves little to build by hand for the look: egui's `Painter` is a batched 2D triangle renderer with per-vertex colour, textures, rotated text and (through premultiplied colours with zero alpha) additive blending.
- [why] macroquad, the other engine weighed, is worse here: its egui bridge is on egui 0.31, and it draws through its own GL layer, so the `egui_kittest` shots would not carry over.
- [decision] **Sound needs no engine**: an audio crate beside eframe, chosen in the `sound` plan.
- [decision] **What the game gives up** is anything computed per pixel over the whole window: bloom, a curved CRT, distortion, effects that feed on the previous frame, sharp cast shadows, blend modes other than normal and additive.
- [decision] **A wgpu paint callback for the map is allowed** (`egui::PaintCallback`, one shader) when a phase's look needs a per-pixel effect on the map only. It is a step to propose and agree first, not a trigger to leave egui.
- [decision] **Two lines still mean stop and ask about an engine**, before building, not after:
  1. a look the owner wants that needs post-processing over the whole window, panels included;
  2. frame time over ~8 ms on a full map view in a release build that the `Painter` cannot be
     brought under (measured, with weather on).

## Consequences

- egui 0.37, every `gui` test and every shot stay as they are.
- `gui` writes the small parts an engine would give: a tween helper, a particle list, a glyph
  atlas when glyphs must squash or break apart (`motion`).
- egui rebuilds every vertex on the CPU each frame, so particle counts are budgeted (thousands,
  not tens of thousands) and frame time is measured in the slices that add them.
- Animation needs frames: `gui` repaints continuously while something moves and idles
  otherwise.
- Supersedes ADR 0020's "When to move to `bevy_egui`" and its "No custom wgpu shaders"; the
  rest of 0020 stands.

## Relations
- part_of [[Decisions]]
- relates_to [[0020-windowed-frontend-egui]]
- relates_to [[look]]
- relates_to [[roadmap]]
