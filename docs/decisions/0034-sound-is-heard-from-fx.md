---
permalink: roguelike/decisions/0034-sound-is-heard-from-fx
title: 0034-sound-is-heard-from-fx
type: adr
status: accepted
---

# 0034 — Sound is heard from the effects stream; every sound is a stand-in from a recipe

Date: 2026-11-17

## Context

The `sound` plan gives the floor an air, a cue per kind of event and a fight out of sight. Sound needs sub-tracks with their own levels, tweens (the air fading on death and on lost focus) and a low-pass on one track.

## Decision

- [decision] Sound is the frontend's, as motion is (ADR 0033). `game` plays nothing and depends on no audio crate; `gui` hears `game::fx` on the motion plan's clock. What is out of sight is `Fx::Heard`.
- [decision] The crate is `kira` (0.12.6, `cpal` feature only), not `rodio`. `kira` plays frames built in memory. Only `gui/src/sound/device.rs` touches it.
- [why] `rodio` would do for "play a file", but it has no sub-track with its own level, no tween and no filter on a track.
- [decision] Every sound is a stand-in: a row in `gui/assets/sounds.ron` is `Synth(recipe)`, made at start-up, or `File(name)` once a recording exists. Replacing one is a change to that row, not to code. The owner rules on the stand-ins by ear, from `scripts/hear.sh`.
- [why] No recording exists, and no agent can judge one by ear, so the sounds of 0.0 are made in code and must be replaceable by a recording without a code change.
- [decision] No audio device is not an error: sound is silent, and tests and shots never open one.

## Consequences

- Numbers pin a sound's level, length and peak; whether it sounds right is judged by ear.
- `rodio` is simpler and better used. Reopen this if `kira` stops building on the pinned toolchain.
- Live output through a real device is unverified until someone runs the window with sound on.
- `File` rows parse but do not load yet; the loader comes with the first recording.

## Relations
- part_of [[Decisions]]
- builds_on [[0022-effects-stream]]
- builds_on [[0033-motion-is-drawn-from-fx]]
- relates_to [[0031-stay-on-eframe]]
- relates_to [[sound]]
