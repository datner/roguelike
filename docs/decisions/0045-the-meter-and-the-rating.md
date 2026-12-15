---
permalink: roguelike/decisions/0045-the-meter-and-the-rating
title: 0045-the-meter-and-the-rating
type: adr
status: accepted
---

# 0045 — The spark meter is deterministic luck; the rating is where difficulty is read

Date: 2026-12-15

(The `sparks` plan called this ADR 0041; that number was taken by the time it was written.)

## Context

Practice (`p`) is gone. Early growth needs something that teaches on the spot when a character does something with stakes, and the owner ruled that nobody should be far luckier or unluckier than another, and that difficulty is computed from a creature's data, imperfect allowed.

## Decision

- [decision] **A meter, not a roll.** One `Spark` part per character holds `charge`, `threshold` and `by_domain`. Uses through `skill::train` add xp scaled by the odds of the moment; at `charge ≥ threshold` a spark fires, the leftover carries over, and the next threshold is drawn from 80–120% of `SPARK_THRESHOLD` on its own `rng::stream::SPARK`. Nobody waits more than 1.2 meters, and one use never sparks twice. Dota 2's pseudo-random distribution is the precedent.
- [decision] **The rating is the one place difficulty is read.** `rating = isqrt(offence × defence)` from a blueprint and current health, never written (`rating.rs`). What a character faces is the sum of the awake hostiles' ratings in view, against its own rating; the ratio in basis points, clamped to 2500–40000, scales the charge. Changing what makes a creature dangerous means changing this formula and nothing else.
- [decision] **`SPARK_THRESHOLD` is set by the bench**, not by feel: `bench/targets.ron` asks a fresh naive build's first spark to land on floor 1–2 of the Caves in at least 15 of 20 runs.

## Measured

- At `SPARK_THRESHOLD = 60` the report's `floors to first spark` is 1–2 for every naive build in the Caves (hedge mage 18 of 20, the others 20 of 20 on their floor).

## Consequences

The rating's imperfections show in the bench's rating table beside the health each creature cost; ranks that disagree are the formula's to-do list. Techniques, spells and ranged attacks add nothing to a rating yet.

## Relations

- part_of [[Decisions]]
- relates_to [[sparks]]
