---
permalink: roguelike/decisions/0039-a-scene-is-presentation
title: 0039-a-scene-is-presentation
type: adr
status: accepted
---

# 0039 — A scene is presentation

Date: 2026-12-05

## Context

The owner ruled (2026-12-05) that one moment stops play: the one-armed man's leaving, on a lineage's first arrival, plays as a short scene over the camp instead of log lines read while already in control ([[first-scene]]). Its beats are data (`first_arrival` in `data/camp.ron`: `Narrate`, `Say`, `Leave`), and `game` already logs every beat's text at game start. What was open is where the scene lives: as game state (a mode the save knows, turns that pass, a creature at camp), or only in what a frontend shows.

A creature at camp needs talking (edition 0.3), and anything the game holds for the scene must be saved, replayed and kept deterministic. A frontend already plays animations on its own clock from the effects stream, and any input finishes them (ADR 0022); the shared flows live once in `front` (ADR 0021).

## Decision

- [decision] **A scene changes no game state.** It plays over the camp from the loaded data: no entity, no command, no turn, nothing saved. The state after it equals the state of a game that skipped it, so a save is never mid-scene and loading lands in play.
- [why] Presentation only leaves determinism and the rendering seam (invariants 1–3) untouched, and keeps "make no entity for him" (`first-hour` slice 5).
- [decision] **`front` owns which beat is playing.** `Mode::Scene(Playing)` holds the beat index; `title::start` opens it for a new game of a lineage with no records whose camp has a scene. `SceneInput::Continue` moves to the next beat and after the last to `Mode::Play`; `SceneInput::Skip` goes to `Mode::Play` at once; every other input is ignored and nothing reaches `game`.
- [why] The flow is the same in every frontend, so it is a flow rule in `front` (ADR 0021), not a gui one.
- [decision] **The frontend owns the clock.** Typing a line out, his steps along `camp::Scene.path` and the fades are the frontend's, on its own clock (ADR 0022): any key finishes what is playing, the next moves on, Esc skips the rest; when the walk has played the frontend moves on by itself.
- [decision] **The log is capped while a scene plays.** The game logs every beat at its start; while the scene plays `Session` shows only the lines before it and the beats up to the current one (`Session::log_played`), so the log fills as he speaks and holds all of it after.
- [why] The log stays the record of what was said whatever the frontend draws, and a skipped scene leaves the same log as a played one.

## Notices

Added 2026-12-12 with the `notices` plan ([[notices]]): a **notice** (an idea forming, the first sign coming into view) stops play as a scene does, and is presentation by the same rules.

- [decision] **A notice changes no game state.** No entity, command, turn or save; the state after dismissing it equals that of a game that never queued it. Loading never opens one: the ideas a `Session` starts with (`game::ideas`, new game or load) are its baseline (`ideas_seen`).
- [decision] **`game` says only what `front` cannot know.** `game` pushes `Fx::Sign { at }` where `hint::sight` fires `FirstSign` (once per lineage, as the hint); an idea is a view `front` diffs after each turn, so `game` gets nothing for it.
- [decision] **`front` owns the queue and the mode.** `Session` queues a `Notice` when its cause happens (`take_fx` for a sign, the end of each `handle` and `auto_step` for an idea) and opens the next as `Mode::Notice` only from `Mode::Play` when the floor is calm: no hostile in view (`game::intents` empty) and the frontend's effects played out, which it says by calling `Session::calm`. Opening one stops a run. `NoticeInput::Finish` (any key) and `Dismiss` (Esc) put it away; every other input is consumed.
- [decision] **The frontend owns the clock.** Typing and placement are the frontend's (ADR 0022); a key while the words type finishes them and goes no further, as a scene's `Continue` does.
- [why] The same reasons as the scene: determinism and saves stay untouched, and the flow lives once in `front`.

## Consequences

Any later scene (another figure's arrival, an ending) is data plus this flow, at no cost to saves or determinism. What a scene cannot do is change the world: a choice in a scene, or a figure who stays and can be talked to, needs game state and a new decision. A test or tool that starts a first life and wants play must skip the scene first (`gui::testing::past_scene`).

## Relations

- part_of [[Decisions]]
- builds_on [[0021-shared-front-crate]]
- builds_on [[0022-effects-stream]]
- relates_to [[first-scene]]
- relates_to [[first-hour]]
- relates_to [[notices]]
