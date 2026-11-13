---
title: GUI terminal look
type: feedback
permalink: roguelike/memory/gui-terminal-look
---

# GUI terminal look

The gui should feel like a terminal: one monospace font on a cell grid, black background, ratatui-style titled boxes, reverse-video selection, `term`'s layout. It does not have to look exactly like a terminal: smooth lighting, sprites and juicy effects are welcome on top.

## Observations
- [rule] Terminal-looking chrome; smooth light, sprites and effects welcome
- [why] The user (2026-10-22): "I wish the UI looked like it was still terminal", then: "terminal-looking is not the same as looking exactly like the terminal".
- [apply] New gui drawing goes through `gui/src/theme.rs` for chrome; the terminal look is no reason to trim planned visual features.

## Relations
- part_of [[Memory]]
- relates_to [[Keyboard-first controls]]
- relates_to [[Suggest bevy_egui move]]
- relates_to [[gui]]
