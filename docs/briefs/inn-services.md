---
title: inn-services
type: brief
permalink: roguelike/briefs/inn-services
updated: 2026-12-27
commit: "53403744"
---

# inn-services

What a session needs to finish or follow slice 6 of [[prosperity]], the keeper's words (T82), and to start its slice 7, the stash, the bank and the proof (T168). The keeper's line is written and its tests pass, but on 2026-12-27 it was uncommitted on `tsk/t82-6-services-by-tier-and-the`; positions are of that tree, on top of the commit above. Lines marked "Scout" were reported by an agent and not read by the author.

## Where slice 6 stands

- [find] The owner split the slice: 6 is only the keeper's homecoming line and its tests; stash lock, bank, fees and proof are slice 7. The bed is free at every tier and the heal in `rest.rs` stays as it is.
- [find] This branch's copy of the plan is older than the split. The owner asked that slice 6 only be marked done under its heading as it stands, docs/plans/prosperity.md:149; the main session settles the heading when it lands.
- [find] Passing on 2026-12-27: the workspace compiles, `prosperity::` 20 tests, `telling::` 52 tests in `game`.
- [open] Not yet run or done: `project_check` (changed), the README check for user-visible behaviour, marking the slice, the commit, ticking steps 7 and 8, the hand-back.
- [open] `front` and `gui` tests load `fixtures/data`, which has none of the new telling files. Whether they need a refresh was not seen; the check will tell.

## The keeper's line

- [find] `ascend` pushes the line as `LineKind::Speech` after the camp's cycle, so she speaks of the camp as it now stands. game/src/dive.rs:898
- [find] `keeper::line` builds it, quoted and ending "the innkeeper says."; `None` with no inn or no words. game/src/base/telling/keeper.rs:28
- [find] `keeper::tell` rolls her temper from the world seed alone, so she is one person for the whole world, and uses `now` only to vary the telling. She has no tics, because a temper's tics are worded for the dead. game/src/base/telling/keeper.rs:12
- [find] `standing` turns the purse into facts: empty at 0, low under one bill, enough under `full` bills, else full. The bill is the larger of the camp's upkeep and the inn's best tier, so a fallen camp's purse does not read as full. game/src/base/prosperity.rs:440
- [find] `Sold` reads the newest entry of `purse.income`, so it means "sold on the last visit", and the fragments say so. Struggling and Shuttered name the first such household and leave the inn out. game/src/base/prosperity.rs:440
- [find] `full: 3` is the one new tuning number, in data/prosperity.ron
- [find] Four `Homecoming` angles: well-kept, short, neighbours, and holding as the fallback. Every one wants a purse fact, so each telling says how the money is. data/telling/angles.ron:371
- [find] Tempers lean the angle by percent: blunt, bitter and practical to "short", the other two to "neighbours". data/telling/tempers.ron:10
- [find] Eight new facts, one per purse band rather than one fact with a level, so a fragment cannot word the wrong band. game-core/src/base/telling/record.rs:305:5
- [find] A new `Key` also needs `Key::ALL` and its count, a `fragments/KEY.ron`, the test helper `fact` in `tell.rs`, and a row in `SLOTS` if a fragment has a slot for it. game/src/base/telling/words.rs:489
- [find] The no-digit test runs every purse band with every mix of the other facts, 60 seeds each, and fails if a homecoming angle is never told. game/src/base/prosperity.rs:1028:8
- [find] The lean-to test: health 1 to full, purse unchanged, one keeper's line without a digit. game/src/base/prosperity.rs:1081:8
- [open] All the new words are `[Claude]`, not passed by the owner. The plan leaves how exact she is to a playtest.
- [open] The line is said at every homecoming. Nobody has judged in play whether that repeats too much.

## For slice 7

- [find] Characters have no coin: `sell` puts a find's worth straight into the camp's purse. game/src/base/prosperity.rs:687
- [find] Arriving at camp heals in full and refills the rest budget, free; there is no sleep action. game/src/rest.rs:168:15
- [find] The stash is only items lying on the camp floor (`Stashed`), with no deposit, lock or store; `stash` swaps their `Position` for it when a dive starts. game/src/dive.rs:717, the part at game-core/src/base/entity.rs:1444
- [find] What a gap leaves of the stash is rolled item by item against the gap's `survives` percent, a field, not a function. game/src/base/legacy.rs:657
- [find] A life ends only as `Died` or `Abandoned`, so the plan's "held by a living predecessor" cannot happen yet.
- [find] Scout: no token or proof item exists in the data; `data/entities/Strongbox.ron` and `Bed.ron` are plain furniture.
- [find] Inn tiers and upkeep: lean-to 0, alehouse 4, crossroads inn 10. data/camp/households.ron:14
- [rejected] A priced bed, by barter or by a personal coin: the owner took the split and kept the bed free.
- [open] When this session blocked, the plan did not say how a fee is paid, what a bank holds if the inn falls a tier, whether the proof rolls against `survives`, or what happens when the last life died at camp. Read T168 and the plan on `main` first; they may settle these.

## Gotchas

- [gotcha] The slice's `Writes:` in the tsk brief omits `base/`; the code is under `game/src/base/`, and the facts are in `game-core`, outside the listed writes.
- [gotcha] Parallel tool calls can reach the lookup guard before an edit in the same batch is counted, so it refused reads with "no edit by call 30" although edits had landed. The owner called that a timing fault, not a reason to block.
- [gotcha] An edit call with one `oldText` that does not match applies none of its edits; look at the file before sending the batch again.

## Relations

- relates_to [[prosperity]]
