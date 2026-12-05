---
permalink: roguelike/plans/ripple
title: ripple
type: plan
status: done
open_slices: 0
---

# Plan: ripple

Summary: A hit on the standing figure sends one slow, faint pale ring out over the ground, pushing the glyphs it crosses; `gui --bottom` starts beside it.

## Goal

The Stillness's guardian answers every blow with something to see. Look only: no rule reads it.

## Decisions

- [decision] **A `Ripples` part, and `Fx::Ripple` from `Damage`'s Do.** Every blow, shot or spell that reaches a creature with the part, absorbed or not; not a bleed, a fall or a miss. The effect carries its tile, so a killing blow still ripples.
- [decision] **The ring is not light.** The owner ruled that it may brighten ground with no source (look rules 4 and 5 are about light), because the game may look cool.
- [decision] **One pale cool colour**, not a phase's: nothing in the Stillness is warm but the held light. The numbers are in `gui/src/ripple.rs`.
- [decision] **The shape is the reference's** (opencode's `go-upsell-art.ts`): a soft crest and long tail, slow and faint, flat per half-tile column like a terminal cell. The owner found a bright half-second flash nothing like it.
- [decision] **One ring a blow, and it pushes the glyphs outward** (the gravitational wave), not the reference's train of three that moves nothing: the owner's ruling.
- [decision] **No key cuts a ring**; it plays on the frame clock apart from the turn's motions. Motion off (F3, `--still`) draws none.
- [decision] **`gui --bottom` is a flag, not a key**, so play never reaches it. Its game is never saved.

- [decision] **What ripples stands fast.** A blow gives it no recoil; a faint double of its glyph, half again as big, appears a little off, in a varying direction on the side away from the visitor (up to 80° either way), and slides back as it fades (half a second). One double. Look only: shoves and other rules move it as before (the owner's ruling).

## Slices

### 1. The game says when it is hit — done (development)

### 2. The ring — done (development)

### 3. Start beside it — done (development)

## Out of scope

- A sound for it.
- Other creatures rippling.
- Pushing creatures that are sliding or leaning.
- The reference's shimmer across the logo (here, the figure's glyph).

## Connections

Exempt: look only; no system takes it as input.

## Relations

- part_of [[Plans]]
