---
title: Never run the hanging tests
type: memory
permalink: roguelike/memory/never-run-slow-tests
summary: no test takes a second; rewrite a slow one to its essence, never ignore it; a household sweep once hung nine sessions, so sweeps stay small and are not run by filter unasked
---

# Never run the hanging tests

## Observations

- [rule] Do not run `base::camp::household::tests::a_house_leans_on_its_shop` or `growing_households_passes_every_check` (once `growing_twenty_households_...`), nor a filter that matches them (`household::`, `camp::`), unless the owner asks. When the owner says "do not run the tests", run none: edit only.
- [why] 2026-12-26: both ran past 60 s and never finished, the 9th time. They grew 200 seeds x 20 households and 40 seeds x 8 in a debug build.
- [state] 2026-12-28: the hang was `grow` lapping `cycle()` forever once every once-only household had settled; it takes one lap now. Neither is ignored any more: both run in the `test` step, in under a second each.
- [rule] No test takes a second (owner, 2026-12-28). A slow one is rewritten to its essence (one hand-made room, not a generated dive; `testkit::with_small_floors`), never `#[ignore]`d or only tuned. The `test` step prints each one over 1 s as `slow NAME`.
- [apply] A seed-sweep test stays at a handful of seeds (`testkit::seeds(few, all)`: all of them only under the nudge). Never widen one without timing a single seed first; a test that loops over hundreds of placements belongs in the bench, not in `cargo test`.

## Relations

- part_of [[Memory]]
- relates_to [[Seen before done]]
