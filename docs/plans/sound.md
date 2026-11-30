---
permalink: roguelike/plans/sound
title: sound
type: note
status: done
open_slices: 0
---

# Plan: sound — the floor has air, and every kind of event is heard once
Summary: On the one floor of 0.0, the Stillness has an air (a low room and far drips), each kind of event has one cue timed to its motion, and a fight out of sight is heard through the walls and said in the log; `gui` plays it with `kira` from `game::fx`, every sound a stand-in synthesised from a recipe in data that a recorded file can replace, and the gate's capture carries it.
Read first: `docs/gdd.md` (Look and sound), `docs/bible.md` (Look and sound), `docs/plans/motion.md` (Decisions), `gui/CLAUDE.md` (`fx.rs`), ADR 0022, ADR 0031, ADR 0033, `docs/roadmap.md` (Decisions, on who makes art and sound).

## Goal

The game is silent. The bible asks for a place that is "nearly without sound", where people are
small in it and the place's own sounds are larger and do not answer them; the GDD asks for the
phase's air first, then one sound per kind of event, heard through walls. After this plan a
blow is heard at its contact with its weight, a step is a small thing, the room hums under
it and a drip falls somewhere now and then, and a fight behind a wall is heard and named. No
agent can hear, so every part is checked by numbers and by a file the owner can play.

## Decisions

- [decision] **Sound is the frontend's, from the effects stream.** As motion is (ADR 0033): `game` plays nothing and depends on no audio crate; `gui` hears `game::fx` and the motion plan's timing. `scripts/check.sh`'s boundary step forbids `kira`, `rodio` and `cpal` in `game` and `front`.

- [decision] **The crate is `kira`.** Take the version from `~/.cargo/registry` or crates.io at build time and check its API there, not from memory.
- [why] `kira` is the crate because the plan needs three things `rodio` lacks without building them: mixer sub-tracks (the air, the events and the heard, each with its own level and effects), tweens (the air fading as the visitor dies or the window loses focus) and a filter effect on a track (the heard are low-passed). It plays `StaticSoundData` built from frames in memory, so synthesised sounds need no files. `rodio` is simpler and far more used, and would do if the plan were only "play a file".

- [decision] **Every sound is a stand-in, made from a recipe.** The roadmap recommends art and sound made by people for release, and no agent can judge a recording. So for 0.0 each sound is synthesised at start-up from a recipe (noise, sines, envelopes, a filter): code and numbers, no generated or downloaded audio. A sound is a row in `gui/assets/sounds.ron`: its name and either `Synth(recipe)` or `File("name.ogg")`; replacing a stand-in with a recording is a change to that row and no code. The owner rules on the stand-ins by ear from `scripts/hear.sh`.

**A cue is one kind of event, heard once.** The cues of 0.0, each named for what happened:

| Cue | From | Heard as |
| --- | --- | --- |
| `step` | `Fx::Move` (`Step`) of the visitor | a soft footfall; lower and wetter on water, a brush on grass |
| `shift` | `Fx::Move` of a creature in view | a quieter, drier footfall |
| `thrown` | `Fx::Move` (`Shoved`, `Leapt`) | a scrape, then a landing |
| `blow-light`, `blow-solid`, `blow-heavy` | `Fx::Strike` by `Weight`, at contact | a tick; a thud; a low thud with a tail that rings through the held frame |
| `miss` | an `Outcome` of miss or dodge | a short breath of air |
| `turned` | an `Outcome` of block or deflect | a dull knock |
| `loosed`, `struck` | a flight's start and its landing | a string's snap; a small hit |
| `cast` | a spell's effect (no source yet: the stream does not tell a spell's flight from a missile's, so a spell is `loosed` and `struck` until a plan gives spells their own effect) | a rising hum, short |
| `death` | `Fx::Death` of a creature, as it starts to sink | a breath out and a settling |
| `end` | `Fx::Death` of the visitor | one low tone as the light closes, the air fading under it over 1.5 s |
| `heard` | `Fx::Heard` (below) | a blow-solid, low-passed and far, from its side |
| `drip` | the air | a single drop with a long tail |

- [decision] No cue for the page, menus or choosers in 0.0: the bible keeps people small in the sound, and interface sounds are 0.1's (`first-hour`).

- [decision] **Cues are timed by the motion plan.** `Effects::plan` already says when each effect starts on the motion clock; a cue starts with its effect (a blow's at contact, a death's when the sinking starts). A blow's cue starts as its held frame starts, with the flash, and rings through it. Nothing else starts in a held frame, and what is sounding is not cut. With motion off (`still`) the cues of a turn start together at once.
- [why] A blow's cue starts with its held frame: a blow heard after its stop reads as lag; slice 1 built it at the stop's end and slice 3 moves it.

- [decision] **Small, placed, and never doubled.** A cue's level falls with distance from the visitor (nothing past 12 tiles), it sits left or right by its column (a pan of at most 0.6, so nothing is ever in one ear only), and its pitch is moved a few percent by a hash of its tile and the turn, so two steps never sound the same and no RNG is drawn. Two of the same cue within 40 ms are one, a little louder. At most eight soundings sound at once; a ninth louder than the quietest fades that one out over 30 ms (the cap is the one thing that cuts a sound), and a ninth no louder is not played. An auto turn's footfalls keep a gait: the visitor's, and the others', start at most once in 170 ms each, so an auto run (a step every 25 ms) is heard as quick steps and not a buzz; a keyed turn's are all played.
- [why] Small, placed, never doubled, and capped: the research's warning that instant event sound turns to noise.

- [decision] **What is out of sight is heard, and said.** When a blow lands or a creature dies where the visitor cannot see it, within 12 tiles, `game` pushes `Fx::Heard { from, kind }` (`fx::at` drops it today) and, at most once a turn, logs it through `grammar` as the GDD words it: "You hear fighting to the east." Why the line: sound may never be the only carrier of a fact (the window may be muted). The eight-way bearing is from the visitor's tile. It is told, never shown: no mark on the map, and auto-explore does not stop for it (a later plan may). The 12 is a constant beside `Fx::Heard`, not content: it is not a rule creatures read (their hearing is `Sleeps.hears`).

- [decision] **The air is the phase's.** A phase names its air in `data/phases.ron` (`air: "still"`, as it names its `weather`; look and sound only, no rule reads it). The Stillness's air is a room tone (noise low-passed to a hum, at the edge of hearing, breathing slowly in level) and a `drip` at irregular gaps of 6 to 25 s from a hash of the clock, placed at a random side and far. It loops without a seam. A phase with no air is silent. The air is on its own track: it fades out over 1.5 s with the visitor's death, over 0.3 s when the window loses focus, and back in.

- [decision] **Levels.** Three tracks under the main one: air, events, heard. Stand-in levels: air −30 dB, events −12 dB at the visitor's tile, heard −22 dB and low-passed at 900 Hz. F4 mutes and unmutes everything (the window's own setting, like F2 and F3); `--mute` starts muted. A volume setting and its saving wait for an options screen.

- [decision] **No device is not an error.** If no audio device opens (a headless machine, the test harness), sound is off and the game runs. Tests and shots never open one.

- [decision] **Checked by numbers, judged by ear.** What a turn sounds like is a pure function: effects and the plan's times in, a list of soundings out (cue, start, level, pan, pitch, track), tested like `plan`. A recipe is a pure function to frames, tested for length, peak under 1.0, no offset from zero and a level in its ruled range. An offline mixer (plain addition and a one-pole low-pass, in `gui`) renders soundings to a WAV with the same levels the device gets: `scripts/hear.sh` writes a sheet of every cue with a gap between and a short fight, and `scripts/capture.sh` lays the fight's sound under the capture. The live path and the offline path share the soundings, so what the owner plays is what the window plays, short of `kira`'s own mixing.

## Slices

### 1. The soundings of a turn — done (design)

- Add `Fx::Heard { from, kind }` and the once-a-turn heard line (Decisions, What is out of
  sight); test the bearing, the 12 tiles, once a turn, and that a blow in view pushes none.
- Add `gui/src/sound.rs`: the cue names, and the pure function from a turn's planned effects
  to soundings (Decisions, Cues are timed; Small, placed, and never doubled).
- If `Effects::plan` does not expose its start times, return them from it; do not plan twice.
  Why: a cue that drifts from its motion reads as a bug in both.
- Test: a blow's sounding starts at its contact with its weight's cue; a step on water is the
  wet one; two same cues inside 40 ms are one; a ninth sounding drops the quietest; a held frame
  starts nothing; with motion off the turn's soundings start together.

Done when: the tests pass, `scripts/check.sh --changed` and `scripts/check.sh nudge` are
green, the slice is marked done and committed.

### 2. The instrument — done (design)

- Add the recipes (noise, sine, envelope, one-pole filters, a pitch bend) and
  `gui/assets/sounds.ron` with a `Synth` row for every cue and the room tone (Decisions, Every
  sound is a stand-in; the table's "Heard as").
- Add the offline mixer and `scripts/hear.sh`: `target/hear/cues.wav` (every cue, named in the
  script's output in order, a second apart) and `target/hear/fight.wav` (the soundings of a short
  scripted fight with the air under it). Write WAV by hand (a 44-byte header); no crate.
- Test each recipe: its length, peak under 1.0, mean near zero, RMS inside its row's range, and
  that the three blows rise in level and fall in pitch by weight.
- Print in the report, for each cue, its length, peak, RMS and where most of its energy lies
  (zero crossings a second), so the main session can judge the table without ears.

Done when: both files are written and their numbers reported, the tests pass,
`scripts/check.sh --changed` is green, the slice is marked done and committed.

### 3. The device — done (development)

- Add `kira` to `[workspace.dependencies]` and to `gui`; forbid `kira`, `rodio` and `cpal` in
  `game` and `front` in `scripts/check.sh`'s boundary step.
- Add the three tracks with their levels and the low-pass on the heard; play a turn's soundings
  as they come due on the frame clock.
- If no device opens, run silent (Decisions, No device is not an error); the test harness
  never opens one.
- Add F4 and `--mute` (binding in `gui/src/input.rs`, README Controls).
- Test: a turn's soundings reach the player in order with a recording stand-in for the device;
  muted, none do; the harness opens no device.

Done when: the tests pass, `scripts/check.sh --changed` is green, the slice is marked done and
committed.

### 4. The air — done (development)

- Add `air` to the phase data and its loader, `"still"` for the Stillness (hand-edit
  `fixtures/data/phases.ron`; do not run `scripts/fixtures.sh`).
- Loop the room tone on the air track and drop a `drip` at its hashed gaps; fade on the
  visitor's death and on lost focus (Decisions, The air is the phase's).
- Add the air to the offline mixer, so `fight.wav` has it.
- Test: the loop's first and last frames meet; drips fall 6 to 25 s apart and never two at
  once; a phase without air plays none; the fades reach silence in their times.

Done when: the tests pass, `scripts/check.sh --changed` and `scripts/check.sh nudge` are
green, the slice is marked done and committed.

### 5. The capture is heard — done (development)

- Make `scripts/capture.sh` render the fight's soundings through the offline mixer and lay them
  under `docs/look/capture.mp4` with `ffmpeg`.
- Verify with `ffprobe` that the file has one video and one audio stream of the same length.

Done when: the capture has sound, `scripts/check.sh --changed` is green, the slice is marked
done and committed.

### 6. The docs — done (mechanical)

- In `docs/gdd.md` (Look and sound) add a `Now:` line to **Sound**: the air, the cues, the
  heard line, stand-ins from recipes, F4.
- In `gui/CLAUDE.md` add the `sound.rs` line and the rule "tests and shots never open a
  device"; in `game/CLAUDE.md` say `Fx::Heard` and a phase's `air` are look and sound only.
- In `README.md` add F4 and `--mute` to Controls and `scripts/hear.sh` to the tools.
- In `docs/roadmap.md` mark `sound` built in 0.0's list and in Next.
- Add ADR `0034-sound-is-heard-from-fx.md` (the Decisions' first three, short) and its line in
  `docs/decisions/README.md`.
- Run `scripts/plans.sh --sync`.

Done when: `scripts/check.sh full` is green, the slice is marked done and committed.

## Out of scope

- Recorded or commissioned sound, and music.
- Interface sounds (menus, the page, choosers): `first-hour`.
- A volume setting, an options screen, saving the mute.
- Air for any phase but the Stillness; "one sound that has no source" (bible), which waits for
  the phases that break rules.
- Creatures hearing the visitor's cues, or any rule reading a sound.
- Auto-explore stopping for something heard; a mark on the map for it.
- Reverb or any effect over the whole mix.

## Connections

Exempt: a frontend plan; sound is heard from what the rules already did and no rule reads it.

It reads, without changing them: combat (`Fx::Strike` and its `Weight`, outcomes), health (a
death), movement (`Fx::Move`), phases (`air` in the phase data) and motion's timing in `gui`.
The heard line is text only.

## Relations

- part_of [[Plans]]
- builds_on [[roadmap]]
- builds_on [[gdd]]
- builds_on [[bible]]
- builds_on [[motion]]
- builds_on [[0022-effects-stream]]
- builds_on [[0031-stay-on-eframe]]
- builds_on [[0033-motion-is-drawn-from-fx]]
- relates_to [[Engine line]]
- relates_to [[Slices by tier]]
