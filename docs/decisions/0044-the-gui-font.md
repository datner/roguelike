---
permalink: roguelike/decisions/0044-the-gui-font
title: 0044-the-gui-font
type: adr
status: accepted
---

# 0044 — The gui font is JuliaMono

Date: 2026-12-13

## Context

The log's gutter shows a source mark per line (`⚔ ➶ ✦ ∿ ⌁ ❝ ⁂ ⌖`). DejaVu Sans Mono lacks most of the Misc Symbols, Dingbats and Misc Technical blocks, and a missing glyph draws as an empty box. A fallback symbol font's glyphs overhang their cell.

## Decision

- [decision] **JuliaMono is the gui's only font.** The gui bundles `JuliaMono-Regular.ttf` (OFL) and its licence in `gui/assets/`; DejaVu and its licence are gone. JuliaMono has the marks on the mono grid, so a mark sits in its cell as a letter does.
- [decision] **A coverage test guards the font.** A gui unit test (`theme::font_coverage`, `ttf-parser` as a dev-dependency, already in the lock through egui) parses the bundled font and asserts every `SOURCE_MARKS` entry is in it and fits one cell. A pick the font lacks fails the check, never the screen.

## Measured

- JuliaMono's box glyphs are 1.7 em tall (DejaVu's 1.16 em) and its line (ascent to descent) is 1.175 em, so `RULE_TEXT` is `CELL.y / 1.175`: box lines still meet between rows.
- All eight source marks are in the font and each advances one cell, none overhanging.

## Consequences

Every shot reference is redrawn. `docs/look.md`'s row and box-glyph numbers are the JuliaMono ones.

## Relations

- part_of [[Decisions]]
- relates_to [[log-reading]]
