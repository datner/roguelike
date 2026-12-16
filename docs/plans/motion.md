---
permalink: roguelike/plans/motion
title: motion
type: plan
status: done
open_slices: 0
---

# Plan: motion — nothing teleports, the ground is alive, and a blow has weight
Summary: On the one floor of 0.0, creatures slide between tiles, an attack leans in and the struck recoils, a heavy blow holds a frame, a death is seen, water and grass move, and dust hangs in the held light; all of it drawn by `gui` from `game::fx` on the frame clock, with a tool that captures thirty seconds of it for the gate.
Read first: `docs/gdd.md` (Look and sound), `docs/look.md` (Rules of the look; The built game, beside its mocks), `docs/bible.md` (Look and sound, the Stillness), `gui/CLAUDE.md`, ADR 0022, ADR 0031, `docs/plans/look.md` (Decisions).

## Goal

A turn today is a still picture replaced by another: the visitor is on one tile and then on the
next, a hit is a flash and a number. The GDD's direction is that nothing teleports and the
ground is alive, and the 0.0 gate asks that thirty seconds of a fight make a stranger ask what
it is. When this plan is built the same turns are seen to happen: who moved, who struck whom
and how hard, who died, and a floor that is not a frozen grid between turns. The rules of the
game do not change by one number.

## Decisions

- [decision] **Motion is the frontend's, from the effects stream.** `game` stays instantaneous and deterministic; it says what happened in `game::fx` (ADR 0022) and `gui` plays it on the frame clock. Nothing in `game` waits for an animation or reads a clock. The stream gains what motion needs and nothing else: `Fx::Move { who, from, to, how }` (`how`: step, shoved, leapt), `Fx::Strike { from, at, weight }`, and `Fx::Death` carries the glyph that died and the tile the killing blow came from. `who` is the entity's `SpawnSeq`, so `gui` can follow one creature across several effects without an `Entity`.
- [decision] **A blow's weight is the game's to say**, in three steps, from numbers combat already has: `Light` (under 15% of the struck's full health, or any miss, graze or blocked blow), `Solid`, and `Heavy` (40% or more of full health, or a blow that spent an opening). Why in `game`: weight is a fact about the blow, and `sound` will read the same field.
- [decision] **Lengths follow importance** (GDD): the times below are constants in `gui/src/fx.rs`, in one table, tuned by the owner's play, not by the bench.

| Motion | Length | Shape |
| --- | --- | --- |
| a step | 90 ms | the glyph eases from tile to tile; the player's and every creature's in view at once |
| a shove or leap | 140 ms | the same, faster in and slow to stop |
| a lean | 120 ms | the attacker moves a third of a tile toward the struck and back; contact at 50 ms |
| a recoil | 110 ms | from contact, the struck moves a fifth of a tile away and back (a quarter and 160 ms when `Heavy`) |
| the held frame | 0, 40 or 110 ms | at contact, by weight: every motion on the map stops, the struck tile is in reverse video |
| a flight | 40 ms a tile, at most 200 ms | a missile crosses its line; a line glyph (`- \| / \`) turns along it, so a lance shot north reads `\|`. The cap keeps a long shot from flying on after the turn's steps. What else it carries (a halo, a wake, a shine) is its entity's `FlightLook`, so each spell reads as its own |
| a death | 450 ms | after the recoil: the glyph holds, then sinks through the palette's blood colour to the ground beneath |
| the player's death | 1.5 s | the same, slower, the light closing to nothing before the account |

  A light hit is over in about 200 ms and a heavy kill in under a second; only the player's
  death takes the GDD's second and a half.
- [decision] **Input never waits.** A key pressed during motion is taken at once: the motion in play finishes instantly (as `Effects::finish` does today) and the turn resolves. The one exception is the held frame, which a held-down key's repeats do not cut, so walking into a fight by holding a direction still shows the blow; a fresh press cuts it. A turn's effects play in the order the stream gives them, one actor's lean and recoil after another's, and a turn whose motions would total over 600 ms plays its creature actors together instead. Auto runs (explore, travel, rest) shorten a step to the auto step's delay and skip leans of things out of view.
- [decision] **The view slides, not only the visitor.** The camera follows the player (`game::camera`), so when it scrolls every tile jumps a cell. `gui` eases the camera's origin over the step's length, and draws creatures at eased positions over the ground that is under them. For that the grid must give the ground beneath a creature: `render_layers` returns the creature glyphs as a separate list (tile, cell, `SpawnSeq`), and the cell grid without them. Why not ease only glyphs: a scroll that jumps while the visitor glides reads as a stutter.
- [decision] **A death is seen and is not bright.** The red flash on a dying tile is dropped (look rule 7: blood is dull, no red glow). The glyph recoils, holds for the blow's held frame, and sinks through the palette's blood colour into the ground; what it leaves (a corpse, blood) is already on the grid beneath.
- [decision] **The living ground, in the Stillness, moves slowly and slightly.** The bible has the Stillness nearly without sound; its motion is the same. Each is a function of the tile and the frame clock, never of `GameState.rngs`:
  - *Water* swaps between `~` and `≈` and breathes a tenth in brightness, each tile on its own
    slow period (4 to 7 s, from a hash of its position), so a pool never pulses as one.
  - *Grass* leans (`"` to `'` and back, 300 ms) when something steps onto it or off it, read
    from `Fx::Move`, on tiles in view. The GDD's "grass bends where something hides" waits for
    hiding to be a rule: nothing hides today, and a tell with no rule behind it would lie.
  - *Embers* are not on this floor; they belong to fire and to the Embers (out of scope).
- [decision] **One weather: dust in the light.** In the Caves in the Stillness the air holds dust that is seen only inside the held light: sparse `·` motes (about one to twelve lit tiles), drawn between glyphs at sub-cell positions, as bright as the light is strong where they hang, drifting a tile in ten seconds and turning when the visitor passes. Weather is data: a phase in `data/phases.ron` carries `weather: Some((kind: Dust, density, drift))` and the other phases carry `None` until `seasons-seen`. It is the frontend's (a rule never reads it), and it is the only motion that plays when nothing has happened.
- [decision] **Motion can be turned off.** One key (F3) and a `--still` flag set every length to nil and stop the ground and the dust; the light's flicker stays.
- [why] Motion can be turned off: a player who is made ill by motion, and shots that must not move.
- [decision] **The frame budget holds** (ADR 0031): under 8 ms a frame on a full map view in release, with a step, a blow, water and dust all in play. Measured in slice 7 by the test that measured the flicker; if it cannot be held, stop and say which motion costs it.
- [decision] **Shots are strips on the stopped clock.** Each motion gets a strip (four or five frames at named times) so a change is checked without running the window. A strip sets the stopped clock and `App.started` before its first frame (the `fx` flake of `look` slice 5).
- [decision] **The gate needs a capture.** `scripts/capture.sh` plays a recorded fight (a seed and a key list) through the headless window at 30 frames a second on a stepped clock and writes the frames, then `ffmpeg` (added to the dev shell) joins them into an mp4 and a gif. Why here: the gate's first line is a thirty-second capture, and nobody may run the window from a session.

## Slices

### 1. The stream says what moved — done

- Add `Fx::Move`, `Fx::Strike` with `Weight`, and the glyph and source tile on `Fx::Death`
  (Decisions, Motion is the frontend's; A blow's weight); push them where a position changes
  and where a blow resolves, seen-only as `fx::at` already rules.
- Return creature glyphs apart from the ground from `render_layers` (Decisions, The view
  slides); keep `gui` drawing exactly as today from the two.
- Test in `game`: a step, a shove and a leap each give one `Move` with the right ends; weights
  at their three bounds, built from a state and not from `data/` numbers; an unseen move gives
  nothing; the stream draws no randomness (same seed and inputs, same state).
- Write the ADR (motion is drawn from `fx`; `game` never waits; weight is the game's) and the
  glossary entries (weight, held frame, strip).

Done when: every shot still passes `scripts/shots.sh --check` unchanged, the tests pass,
`scripts/check.sh` is green, the slice is marked done and committed.

### 2. Slides — done (design)

- Ease creature glyphs and the camera origin over a step (Decisions, Lengths; The view
  slides); shoves and leaps by their own row; auto runs by the auto step's delay.
- Apply the input rule: a press finishes motion in play (Decisions, Input never waits).
- Add the `slide` strip shot (a step east with the camera scrolling, five frames).
- Test in `gui`: at half a step's length the glyph is drawn between its tiles and the ground
  under both is ground; a key during a slide resolves the turn that frame; with motion off the
  frame equals today's.

Done when: the `slide` strip shows the visitor and a goblin between tiles, the tests pass,
`scripts/shots.sh --check` and `scripts/check.sh` are green, the slice is marked done and
committed.

### 3. Blows — done (design)

- Draw the lean, the recoil and the held frame by weight from `Fx::Strike` (Decisions,
  Lengths); order a turn's blows and apply the 600 ms rule and the held-key rule.
- Fit the existing rising numbers, outcome words and shake to the contact moment, not the
  effect's start.
- Add the `blow` strip shot (a heavy blow: before, lean, contact held, recoil, after).
- Test: contact falls at the lean's 50 ms; a `Heavy` blow stops every other motion for its
  hold; a held key's repeat does not cut the hold and a fresh press does; a turn of five
  blows is over inside 600 ms.

Done when: the `blow` strip reads as a hit without the numbers, the tests pass, both checks
are green, the slice is marked done and committed.

### 4. Deaths — done (development)

- Replace the red flash with the sinking death (Decisions, A death is seen); the player's
  death closes the light over 1.5 s before the account shows.
- Add the `dying` strip shot; update `fx` and `death` references.
- Test: no frame of a death draws a colour outside the palette's blood and the glyph's own;
  any key during the player's death goes straight to the account.

Done when: the `dying` strip shows no bright red, the tests pass, both checks are green, the
slice is marked done and committed.

### 5. The living ground — done (development)

- Draw water's swap and breath from the tile and the clock (Decisions, The living ground).
- Draw grass leaning from `Fx::Move`.
- Add the `ground` strip shot (water at three times; grass as something leaves it).
- Test: two water tiles side by side are out of step; grass leans only on tiles in view;
  with motion off the ground is still.

Done when: the `ground` strip shows a pool that is not uniform, the tests pass, both checks
are green, the slice is marked done and committed.

### 6. Dust — done (development)

- Add `weather` to the phase data and its loader, `Dust` for the Stillness (hand-edit
  `fixtures/data/phases.ron`; do not run `scripts/fixtures.sh`).
- Draw the motes inside the held light only (Decisions, One weather), from the clock and a
  hash, turning near the visitor.
- Add the `dust` strip shot, cropped to the pool.
- Test: no mote is drawn on a tile the light does not reach; the count follows the density;
  a phase without weather draws none.

Done when: the `dust` strip shows motes only inside the pool, the tests pass, both checks are
green, the slice is marked done and committed.

### 7. Proof and the capture — done (development)

- Add the motion toggle (F3, `--still`) with its binding in `gui/src/input.rs` and README
  Controls.
- Measure the frame time with every motion in play (Decisions, The frame budget) and report it.
- Add `scripts/capture.sh` and `ffmpeg` in the flake's dev shell; record one thirty-second
  fight on the floor to `docs/look/capture.mp4` (kept out of git if over 5 MB; say where it is).
- Update `docs/gdd.md` (Look and sound `Now:` lines), `docs/look.md` (motion's strips beside
  the rules), `gui/CLAUDE.md`, `README.md` and `docs/roadmap.md`; run `scripts/plans.sh --sync`.

Done when: the capture exists and plays, the frame time is under 8 ms and reported, the docs
are updated, both checks are green, the slice is marked done and committed.

## Out of scope

- Sound (`sound`): it reads the same stream and the same weight.
- Fire's moving light, embers, and the other phases' weather and ground (`seasons-seen`).
- Sprites' animation (ADR 0023; the atlas is a placeholder).
- Any rule change: timings, damage, what is seen. Grass that gives away what hides in it comes
  with the plan that adds hiding.
- Particles beyond the dust, screen-wide post-processing, a wgpu callback (ADR 0031).
- Motion on the page, the title or the menus.

## Connections

Exempt: a frontend plan; motion is drawn from what the rules already did and no rule reads it.

It reads, without changing them: combat (a blow's damage, outcome and spent opening become
`Weight`), ai and movement (a changed position becomes `Fx::Move`), health (a death) and phases
(`weather` in the phase data). `sound` (planned) reads
`Fx::Strike`'s weight and `Fx::Move`.

## Relations

- part_of [[Plans]]
- builds_on [[roadmap]]
- builds_on [[gdd]]
- builds_on [[bible]]
- builds_on [[look]]
- builds_on [[0022-effects-stream]]
- builds_on [[0031-stay-on-eframe]]
- builds_on [[0032-the-palette-is-a-grade]]
- relates_to [[intents]]
- relates_to [[Engine line]]
- relates_to [[GUI terminal look]]
