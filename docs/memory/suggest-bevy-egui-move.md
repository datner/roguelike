---
title: Suggest bevy_egui move
type: project
permalink: roguelike/memory/suggest-bevy-egui-move
---

# Suggest bevy_egui move

On 2026-10-21 the user chose eframe/egui for the windowed `gui` frontend, knowing they want lighting, animated tiles, damage numbers and hit effects. They asked to be told when to move to `bevy_egui` *before* it becomes impractical.

## Observations
- [rule] Before any `gui` task, check it against ADR 0020's trigger list (smooth light beyond vertex colours, post-processing, particles, wgpu paint callbacks/shaders, a hand-built scene system, frame time >~8 ms, rich audio); if it hits one, stop and suggest the move instead of building it
- [why] egui panels carry over to bevy_egui; the map renderer and effects layer don't, so the cost of moving grows with every effect built on egui.

## Relations
- part_of [[Memory]]
- watches [[0020-windowed-frontend-egui]]
- relates_to [[gui]]
