---
permalink: roguelike/plans/ripple
title: ripple
type: plan
status: done
open_slices: 0
---

# Plan: ripple

Summary: A hit on the standing figure sends a slow train of faint pale rings out over the ground; `gui --bottom` starts beside it.

## Goal

The Stillness's guardian answers every blow with something to see. Look only: no rule reads it.

## Decisions

- [decision] **A `Ripples` part, and `Fx::Ripple` from `Damage`'s Do.** Every blow, shot or spell that reaches a creature with the part, absorbed or not; not a bleed, a fall or a miss. The effect carries its tile, so a killing blow still ripples.
- [decision] **The ring is not light.** The owner ruled that it may brighten ground with no source (look rules 4 and 5 are about light), because the game may look cool.
- [decision] **One pale cool colour**, not a phase's: nothing in the Stillness is warm but the held light. The numbers are in `gui/src/ripple.rs`.
- [decision] **The shape is the reference's** (opencode's `go-upsell-art.ts`): three rings a third of a life apart, a soft crest and long tail, slow and faint, flat per half-tile column like a terminal cell. No glyph is moved. The owner found the first version (a bright half-second flash that pushed glyphs) nothing like it.
- [decision] **No key cuts a ring**; it plays on the frame clock apart from the turn's motions. Motion off (F3, `--still`) draws none.
- [decision] **`gui --bottom` is a flag, not a key**, so play never reaches it. Its game is never saved.

## Slices

### 1. The game says when it is hit — done (development)

### 2. The ring — done (development)

### 3. Start beside it — done (development)

## Out of scope

- A sound for it.
- Other creatures rippling.
- The reference's shimmer across the logo (here, the figure's glyph).

## Connections

Exempt: look only; no system takes it as input.

## Relations

- part_of [[Plans]]
