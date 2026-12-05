---
title: first-scene
permalink: roguelike/plans/first-scene
type: plan
status: done
open_slices: 0
---

# Plan: first-scene (the one-armed man leaves, on screen)

Summary: A lineage's first arrival plays as a short scene over the camp: the one-armed man stands by the fire, his lines appear one at a time as narration and speech, and he walks off into the dark before play begins; the log keeps every line.

Read first: `docs/gdd.md` (The first dive), `docs/bible.md` (How story reaches the player; How the
game's text sounds), `docs/plans/first-hour.md` (Decisions; slice 5), `docs/look.md` (slice 3),
ADR 0021 (the shared front crate), ADR 0022 (the effects stream: each frontend plays on its own
clock, any input finishes what is playing), `front/CLAUDE.md`, `gui/CLAUDE.md`, `game/src/camp.rs`.

## Goal

The owner (2026-12-05): "The first hour, with the one-armed man, shows up as some logs and that's
it. It should be a bit of a cutscene." Today his five lines are logged at game start and the
player reads them, if at all, in the log strip while already in control. After this plan a first
life opens on the camp with him in it: each line is shown on its own, narration as a caption and
his words over his head, a key moves it on, and he walks off into the dark at the camp's edge.
Then the game starts exactly as it does today, with the same state and the same log.

## Decisions

- [decision] **The owner's ruling amends "found, not delivered".** One scene stops play: the one-armed man's leaving, on a lineage's first arrival. The bible's "no scene the player watches", the GDD's "they are log lines; walking on ends them" and `first-hour`'s "the world guides, never a window" carry the exception (amended 2026-12-05). Later visitors' arrivals stay log lines.
- [why] It is one scene because its job is the GDD's: make both hooks plain on the first dive. A newcomer skims a log strip they do not yet know to read; a figure who speaks and leaves is noticed.
- [decision] **A scene is presentation.** It plays over the camp from data and changes no game state: no entity, no command, no turn, nothing saved. The state after it equals the state of a game that skipped it, which is today's start. A save is never mid-scene; loading lands in play.
- [why] Presentation only keeps determinism and the seam (invariants 1–3) untouched, and keeps "make no entity for him" (`first-hour` slice 5): a creature at camp needs talking, which is edition 0.3.
- [decision] **The scene is beats in data.** `first_arrival` in `data/camp.ron` becomes `(figure, stands, leaves_to, beats)`. A beat is `Narrate(text)` (a caption), `Say(text)` (his words, shown over him) or `Leave(text)` (a caption while he walks out; exactly one, last). The text is the lines as today, the last split at "He goes…" into its `Say` and its `Leave`.
- [decision] **His walk is computed at load**: `camp` finds the shortest path from `stands` to `leaves_to` over camp's walkable tiles with movement's step rule, a fixed neighbour order breaking ties, and refuses a camp whose path does not exist. Data names two tiles, not a route.
- [decision] **The log is unchanged.** Every beat's text is logged in order at game start, as now. During the scene a frontend shows only the lines already played, so the log fills as he speaks and holds all of them after.
- [decision] **`front` owns which beat is playing; `gui` owns the clock.** `Mode::Scene` holds the beat index. Typing a line out, his steps and the fades are the gui's, on its clock (ADR 0022). Any key finishes what is playing, the next moves on, Esc skips the rest; when the walk has played the gui moves on by itself.
- [decision] **The player is already at `@`**; the scene opens with the camp fading in, not with an arrival walk. He stands one step from `@`; he leaves by the camp's far edge, out of the light. **[Claude]** `stands: (17, 5)`, `leaves_to: (8, 1)` in today's layout.
- [decision] **A scene** and **a beat** are glossary terms (slice 1).

## Slices

Each slice ends with `scripts/check.sh` green and a commit, and is marked done here first.

### 1. Beats as data — done (development)

- In `game/src/camp.rs`, replace `first_arrival: Vec<String>` with a `Scene { figure, stands,
  leaves_to, beats: Vec<Beat> }` read from RON and a loaded form holding the computed `path:
  Vec<(i32, i32)>`. `figure` is a glyph and colour written as a blueprint writes its look (find
  how `data/entities/*.ron` do it); `@` in a colour that is not the player's.
- Validate at load, each failure a load error naming `camp.ron`: at least one beat; exactly one
  `Leave`, and it is last; `stands` and `leaves_to` in bounds and walkable; a path exists. The
  path: BFS from `stands` with the step rule the player's moves use, neighbours in a fixed order.
- Keep the logging: `GameState::new_in_lineage` with no records logs every beat's text in order,
  where it logs `first_arrival` now. Expose the loaded scene for `front` (a `Camp` accessor).
- Rewrite `data/camp.ron`'s `first_arrival` to the new shape: the first two lines `Narrate`, the
  next two `Say`, the last split into `Say("\"One room was cold, and my torch burned blue in it.
  Make of that what you like.\"")` and `Leave("He goes without waiting for a reply, and does not
  look back.")`. Keep the `// [Claude] draft` mark. `stands: (17, 5)`, `leaves_to: (8, 1)`
  (check both are floor in the layout).
- `fixtures/data/camp.ron`: the same shape with the fixture's own lines; run `scripts/fixtures.sh`
  if the format change needs it.
- Glossary: **scene** (an authored sequence of beats played over the map by a frontend; changes
  no state; one exists, the one-armed man's leaving) and **beat** (one step of a scene: `Narrate`,
  `Say`, `Leave`). GDD, The first dive, As built: his lines are the scene's beats.
- Tests: the shipped camp loads with a path ending at `leaves_to`; a camp with no `Leave`, a
  `Leave` not last, a wall at `stands`, and an unreachable `leaves_to` each fail to load; the
  first character's log still opens with every beat's text in order and a second character's
  with `arrival`.

Done when: the tests above pass, the glossary has both terms, `scripts/check.sh --changed` is
green, the slice is marked done and committed.

### 2. The scene's flow — done (design)

If slice 1 is not done, stop and report.

- Add `Mode::Scene(Playing)` in `front/src/session.rs`, `Playing` holding the beat index (its own
  small module if it grows past that). Find where `front::title::start` builds the `Session`;
  start in `Mode::Scene` exactly when the game is a lineage's first character (records empty)
  and the camp has a scene. Loading a save always starts in `Play`.
- Inputs (front's input type, as the other modes take theirs): `Continue` moves to the next beat,
  and after `Leave` to `Mode::Play`; `Skip` goes to `Mode::Play` at once. Every other input is
  ignored in the scene. Nothing in either reaches the game.
- `Session` tells a frontend what to draw: the current beat, and how many of the log's first
  lines are played (the beats up to and including the current one). The log text a frontend
  draws (`front::text` or wherever the log rows are built) stops at that count while in the
  scene.
- Status prompts in the scene: continue and skip (`Session::prompts`, new `Prompt` variants).
- ADR 0039, "A scene is presentation": the Decisions above that touch architecture (front owns
  the beat, the gui the clock, no state changes, never saved, the log capped while playing);
  relate it to ADR 0021 and 0022. Add it to `docs/decisions/README.md`.
- Tests, driving a `Session` on `fixtures/data/`: a first life starts in the scene and a second
  in `Play`; `Continue` once per beat ends in `Play`; `Skip` from the first beat ends in `Play`;
  the game state after either equals the state of a session started without the scene (compare
  the save bytes); the played-lines count follows the beats; a loaded save starts in `Play`.

Done when: the tests above pass, the ADR is written and indexed, `scripts/check.sh --changed` is
green, the slice is marked done and committed.

### 3. Drawing the scene — done (development)

If slice 2 is not done, stop and report.

- Read `docs/look.md` first; it is law for what follows.
- The keys are built (slice 2: `input::map_scene`, any key → `Continue`, Esc → `Skip`, named by
  `key_of`). Left: a click is `Continue` (`modes.rs`), and Help lists the scene's keys with the
  other modes. Window tests and shots skip the scene in `testing::harness` (`past_scene`); a test
  of the drawn scene builds its harness without that skip.
- Draw it in `gui/src/modes.rs` (or a new `gui/src/scene.rs` if it passes ~150 lines):
  - The camp fades in from black over about a second as the scene opens.
  - The figure at `stands`, drawn as the map draws a creature, lit by the camp's light.
  - `Narrate` and `Leave`: a framed caption across the bottom of the map, above the log.
  - `Say`: a framed box above him, pointing at his tile, kept on screen at the map's edges.
  - Each line types out at a terminal pace. A key while typing finishes the line; the next key
    sends `Continue`.
  - `Leave`: its caption types while he steps along the path at a walking pace, fading over its
    last few tiles; when he is gone the gui sends `Continue` itself. A key finishes the walk.
  - The log strip shows only the played lines.
  - Timings are gui constants, named and doc-commented.
- Shots (`scripts/shots.sh`): the scene on a `Narrate`, on a `Say`, and mid-walk, cropped to the
  camp. `--check`, then commit the `--update`d references.
- README: Controls gains the scene (any key on, Esc skip).

Done when: the shots are committed and look right to a Haiku look (memory: images are looked at
by Haiku only), `scripts/check.sh` (whole: last slice) is green, the plan is marked done and
committed.

As built:

- A key on `Leave` shows its whole caption with him gone; the window moves on after `LINGER`
  (1.5 s) or at the next key. Motion off: no fade, typing or walk.
- A held key's repeats are dropped for the whole scene.
- Slice 2 tripped its development budget on what the plan did not name (the `gui` match arms, 13
  tests that start a new hero): the rule is now in `docs/plans/README.md` (Tiers). Slice 3 built
  all of this at 76 of 80 calls and the main session committed it.

## Out of scope

- The one-armed man as an entity, talking to him, any choice in the scene (`talking`, `settlers`).
- Scenes for later visitors' arrivals, or any other scene.
- Sound for the scene (`sound`), camera moves, the player walking in.
- A fire drawn at camp (`camp-places`); he stands where the words say the fire is.
- Rewriting his lines: the drafts are the owner's.
- A `term` frontend's scene; a terminal frontend shows the log as today.

## Connections

Exempt: extends `first-hour` (how its lines are shown); builds no system. Its mechanism: `Camp`'s
scene, read by `front`'s `Mode::Scene`.

## Relations

- part_of [[Plans]]
- extends [[first-hour]]
- relates_to [[gdd]]
- relates_to [[bible]]
- relates_to [[look]]
- relates_to [[glossary]]
