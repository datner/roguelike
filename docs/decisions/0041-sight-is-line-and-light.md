---
permalink: roguelike/decisions/0041-sight-is-line-and-light
title: 0041-sight-is-line-and-light
type: adr
status: accepted
---

# 0041 — Sight is line and light

Date: 2026-12-13

## Context
ADR 0007 made AI sight an assumption: a creature sees the player iff its tile is in the player's view, sound only while lighting is uniform and every sight radius equals the player's. The GDD's "Light grants vision" and "A light is a trade: you see, and you are seen" break both on purpose: a player in the dark spots a torch-bearer one-sidedly, and creatures see in the dark by their kind (the owner, 2026-12-13: from 1–2 tiles to 8 or more). `docs/plans/darkness.md` builds it.

## Decision
- [decision] **One line, one lit set, per player turn.** `fov::update` computes the player's line of sight out to `fov::FAR` (`Memory.los`, Ford's symmetric FOV, smoke blocking) and every tile a light reaches (`Memory.lit`, `light::lit_tiles` of every source). Both are saved with `Memory`.
- [why] Ford's FOV is symmetric, so "the player is in line of it" equals "it is in line of the player": one scan serves every creature, and the per-turn cost stays one FOV plus the lights, never one per actor.
- [decision] **Seeing is in line, and near or lit.** Each creature has `Eyes { dark, clear, far }` (blueprint part). The player sees (`visible`) a tile in line within their `dark`, or lit within their `far`. A creature perceives another in line (for the player, its own tile in `los`; for two creatures, both in `los` and the straight line between them open, ADR 0015) within its `dark`, or lit within its `clear`. One function decides it: `ai::sight::perceives`.
- [decision] **"The player sees it" and "it sees the player" are two questions.** `ai::in_view` (the player sees its tile) words log lines and drives the mourner's `Unwatched`; `ai::perceives` (and `can_see_player` in tests) is perception.
- [decision] **No creature sees past `FAR`.** `Eyes` with `clear > far` or anything past `FAR` fails the load.
- [decision] **The bench's arena is lit everywhere** (`GameState.lit_everywhere`, never saved): a duel measures the fight; the floor bot plays the dark.

## Consequences
- Supersedes ADR 0007's "AI sight is an assumption" decision and its consequence that a held light widens only the player's radius: a held light now lights tiles, and lit tiles are seen. ADR 0007's algorithm, its timing and its projectile-line rule stand.
- `Unwatched` (`dungeon-identity`) is no longer an exception to perception; it reads `in_view` as its rule says.
- A creature without `Eyes` (a hand-built test world) gets `Eyes::default()`, 8 tiles lit or not, so those tests keep their meaning; every creature in `data/` has its own.
- Glimpses (a light seen beyond `clear`), dousing and drawing the dark build on these sets (`docs/plans/darkness.md` slices 2–4).

## Relations
- part_of [[Decisions]]
- supersedes [[0007-fov-and-ai-sight]]
- relates_to [[0015-sides-and-summons]]
- builds_on [[darkness]]
