---
title: Engine line
type: memory
permalink: roguelike/memory/engine-line
summary: gui stays on eframe (ADR 0031); stop and ask only at its two lines
---

# Engine line

## Observations

- [rule] `gui` stays on eframe: light, motion, particles and audio are built with the `Painter` and an audio crate, never an engine move (ADR 0031).
- [rule] Stop and ask only when a wanted look needs post-processing over the whole window, or frame time on a full map view in release passes ~8 ms and cannot come down. A wgpu paint callback for the map is proposed and agreed first.
- [why] An engine's cost (second ECS, panel port, new shots harness, compile times) far exceeds the few parts the game needs from one; the owner, 2026-11-16: "the bevy buy-in … is just too much for what we want from it."

## Relations

- part_of [[Memory]]
- relates_to [[0031-stay-on-eframe]]
