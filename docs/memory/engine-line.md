---
title: Engine line
type: memory
permalink: roguelike/memory/engine-line
summary: gui stays on eframe (ADR 0031); stop and ask only at its two lines
---

# Engine line

On 2026-10-21 the user chose eframe/egui for `gui` and asked to be told when to move to `bevy_egui` before it became impractical. On 2026-11-16, with the `look` plan pricing that move, they decided against it: "I still feel uncomfortable with the bevy buy-in, it's just too much for what we want from it." `gui` stays on eframe; the look is drawn with egui's `Painter` (ADR 0031).

## Observations
- [rule] Do not propose an engine move (Bevy, macroquad) for light, motion, particles or audio; build them with the `Painter` and an audio crate beside eframe
- [rule] Stop and ask only at ADR 0031's two lines: a wanted look that needs post-processing over the whole window, or frame time over ~8 ms on a full map view in release that cannot be brought down
- [rule] A wgpu paint callback for the map is allowed but proposed and agreed first
- [why] The cost of an engine (second ECS, panel port, new shots harness, compile times) is far larger than the few small parts the game needs from one.

## Relations
- part_of [[Memory]]
- watches [[0031-stay-on-eframe]]
- relates_to [[0020-windowed-frontend-egui]]
- relates_to [[gui]]
