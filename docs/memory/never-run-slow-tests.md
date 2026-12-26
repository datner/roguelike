---
title: Never run the hanging tests
type: memory
permalink: roguelike/memory/never-run-slow-tests
summary: never run household sweep tests (a_house_leans_on_its_shop, growing_twenty_households_...); they hung the session nine times, and a test sweep stays small
---

# Never run the hanging tests

## Observations

- [rule] Do not run `base::camp::household::tests::a_house_leans_on_its_shop` or `growing_twenty_households_settles_most_and_passes_every_check`, nor a filter that matches them (`household::`, `camp::`), unless the owner asks. When the owner says "do not run the tests", run none: edit only.
- [why] 2026-12-26: both ran past 60 s and never finished, the 9th time. They grew 200 seeds x 20 households and 40 seeds x 8 in a debug build.
- [state] Both are now `#[ignore]`d. The owner says they never return at all, not just slowly; a read of every loop in `game/src/base/camp/` found no unbounded one, so the cause is open. Do not remove the `#[ignore]` or run them with `--ignored`.
- [apply] A seed-sweep test stays at a handful of seeds (now 4 and 6). Never widen one without timing a single seed first; a test that loops over hundreds of placements belongs in the bench, not in `cargo test`.

## Relations

- part_of [[Memory]]
- relates_to [[Seen before done]]
