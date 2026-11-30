---
permalink: roguelike/decisions/0033-motion-is-drawn-from-fx
title: 0033-motion-is-drawn-from-fx
type: adr
status: accepted
---

# 0033 — Motion is drawn from the effects stream; `game` never waits

Date: 2026-11-16

## Context

The `motion` plan makes turns visible: slides, leans, recoil, a held frame, deaths. The
effects stream (ADR 0022) already carries what the player saw, but only as marks (flights, damage,
outcomes, a bare death), nothing a frontend can move a glyph with.

## Decision

- [decision] Motion is the frontend's. `game` says what happened in `game::fx` and never waits for a drawing, reads a clock or draws randomness for it; `gui` plays the stream on its frame clock.
- [why] `game` resolves a turn in an instant and is deterministic (ADR 0005); an animation takes frames of a clock.
- [decision] The stream gains only what motion needs. `Fx::Move { who, from, to, how }` (`how`: `Step`, `Shoved`, `Leapt`; `who` is the creature's `SpawnSeq`), `Fx::Strike { from, at, weight }`, and `Fx::Death` now carries the glyph that died and the tile the killing blow came from.
- [decision] `Move` is pushed from `command::relocate`, the one place a creature's tile is written in play (steps, swaps, shoves and leaps call it); `Strike` where a blow resolves (a miss at once, a hit in `deal_damage`, once armor has said how much got through). Both are seen-only as `fx::at` rules: a `Move` is seen if either end is in view.
- [decision] Weight is the game's: `Light`, `Solid` or `Heavy`, from numbers combat already has (`fx::weigh`): a share of the struck's full health, a spent opening, a kill from over half health. A weight is a fact about the blow; how long a held frame lasts is `gui`'s.
- [why] A weight is a fact about the blow, so `sound` can read the same field.
- [decision] `render_layers` returns the creatures apart from the ground (`Layers`); `Layers::flat` is the old picture.
- [why] Splitting the creatures from the ground in `render_layers`, so a frontend can draw the creatures at eased positions over what is under them.

## Consequences

- A new way to move a creature calls `relocate`; a stray write to `Position` makes a slide a frontend
  cannot see. Floor changes (`dive`) write positions on a new floor and are no `Move`.
- `DamageCause::Melee` carries whether the blow spent an opening, so the weight is known where the
  damage is.
- No rule, number or RNG draw changed; the stream stays unread by the simulation and unsaved.

## Relations
- part_of [[Decisions]]
- builds_on [[0022-effects-stream]]
- relates_to [[0005-rng-streams]]
- relates_to [[0031-stay-on-eframe]]
- relates_to [[motion]]
