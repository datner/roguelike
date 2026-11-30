---
permalink: roguelike/decisions/0003-determinism
title: 0003-determinism
type: adr
status: superseded
superseded_by: "0005"
---

# 0003 — Seeded determinism, enforced by clippy

Date: 2026-09-27

## Context
The simulation needs randomness, and the rule for it needs deciding.

## Decision
- [decision] @effective[2026-09-27,2026-09-28) All simulation randomness comes from `GameState.rng` (`rand_pcg::Pcg64`, seeded from `--seed` or `random_seed()`).
- [why] Seeding the randomness: worlds and bugs should be reproducible from a seed.
- [decision] @effective[2026-09-27,2026-09-28) `game/clippy.toml` disallows `rand::rng`, `rand::random`, clock reads, and `HashMap`/`HashSet` (random iteration order) inside `game`. `random_seed()` is the single, annotated exception.

## Consequences
- Same seed + same input sequence ⇒ same state; tests can assert exact positions.
- Changing the *order* of RNG calls changes every seeded world. That's allowed, but call it out in the commit.
- If we add save/replay, logging the input sequence alongside the seed is enough to reproduce a session.

## Relations
- part_of [[Decisions]]
