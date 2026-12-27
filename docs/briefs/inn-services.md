---
title: inn-services
type: brief
permalink: roguelike/briefs/inn-services
updated: 2026-12-27
commit: "ce07bb6b"
---

# inn-services

What a session needs to follow slices 6 and 7 of [[prosperity]]: the keeper's words (T82), and the stash lock, the box and the tally (T168). Both are built. Positions under "Slice 7 as built" are of its commit, the older ones of 43654f8f. Lines marked "Scout" were reported by an agent and not read by the author.

## Settled at the end of slice 7

- [find] `SAVE_VERSION` stays: the new `Kept` and `Fallen` fields are `#[serde(default)]`, as the purse and the remains were when they came in without a bump.
- [find] `fixtures/data` was not refreshed: the `front` and `gui` tests pass without the new content.

## Slice 7 as built

- [find] `Kept.credit` grows by each sale's worth and is zeroed where `dive.rs` stashes the camp for a new dive. A fee lowers the credit only; no coin moves.
- [find] `depositable` and `claimable` hold every rule and return `No`, either a plain log line or a keeper's fact. The screen, the view and the appliers all ask them. game/src/base/prosperity.rs:787:15
- [find] `offers_box` decides if the inventory shows the action: it does when she would refuse in words, so the player hears why. game/src/base/prosperity.rs:811:15
- [find] `locks` and `strongbox` (fee 6, holds 3, first guesses) sit on the inn's tiers. The tier in force counts its fall: a struggling crossroads inn acts as an alehouse, a shuttered one locks nothing. data/camp/households.ron
- [find] A lower inn takes nothing new and still hands a box over for its tally.
- [find] A lock reads the next shorter gap's `survives`; at the shortest gap it keeps everything. `Record.locked` stores it when the life ends. game/src/base/legacy.rs:305:4
- [find] `legacy::end` now writes the purse, with the worth of an unclaimed `left_box` added, and passes `own_box` on as the next `left_box`. `bury` in front/src/saves.rs no longer sets the purse. `LINEAGE_VERSION` is 7.
- [find] Tally placement: died below, always on the remains (`Fallen.tally`); died at camp, in the ruin after the gap's roll; abandoned, nowhere. The heir finds an `OldTally`, never a `Tally`, so the two boxes cannot be confused.
- [find] `box_waits` adds a second line of hers at each homecoming while the last life's box is unclaimed. game/src/base/prosperity.rs:851:15
- [open] Nobody has judged in play whether that second line repeats too much.
- [find] `keeper::of_box` words one box fact through the `Box` occasion. game/src/base/telling/keeper.rs:51:15
- [find] `next_life` in the tests ends a life in a chosen way and starts the heir through the lineage file's text. game/src/base/prosperity.rs:1088:8

## Lookups worth keeping

- [find] A new item action touches, in `game-core`: `PlayerAction` (input.rs), `Command` and its cause match (command/mod.rs), `plain_rules!` with the cost (verbs.rs), all under game-core/src/base
- [find] The same action in `game`: `resolve.rs` (to a command), `assembly/route.rs` (two matches), `assembly/screen.rs` (the refusal, which costs no time), `verbs.rs` (`rules_with_act!`), `view.rs` (the `ItemView` flag)
- [find] The same action in the frontends: `OverlayInput` in front/src/input.rs, `item_actions` in front/src/pack.rs, two matches in front/src/overlay.rs, the key in gui/src/input.rs
- [find] The lineage reaches a new game only through `start::new_of`, which runs `after_gap`, seeds `Kept` and calls `build_ruins`. A new lineage field is read there. game/src/start.rs:52:8
- [find] Scout: `legacy::end` has one production caller, `bury` in front/src/saves.rs
- [find] No innkeeper entity exists, she is only a voice; the inn is found as the `lasting` household, and selling or the box works anywhere at camp. game/src/base/prosperity.rs
- [find] `Standing.kind` names the building raised and keeps its name when the inn falls; only `stage` drops. A service must read both.
- [gotcha] `project_check` in mode changed diffs against HEAD, so after a commit pass `ref: origin/main` or it checks nothing.
- [gotcha] `game`'s line budget was hit by this slice (70,559 of 70,000) and the owner raised it to 80,000.

## Where slice 6 stands

- [find] The owner split the slice: 6 is only the keeper's homecoming line and its tests; stash lock, bank, fees and proof are slice 7. The bed is free at every tier and the heal in `rest.rs` stays as it is.
- [find] Passing on 2026-12-27: the workspace compiles, `prosperity::` 20 tests, `telling::` 52 tests in `game`.
- [gotcha] The glebe cannot be raised from seeds 25822, 34009 and 10684, "no depth for a hall before the rear rooms". It is older than the slice and is T169's; the any-seed test is ignored until then. game/src/base/camp/check.rs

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
- The keeper's words are passed by the owner. The plan leaves how exact she is to a playtest.
- [open] The line is said at every homecoming. Nobody has judged in play whether that repeats too much.

## What slice 7 started from

- [find] Characters have no coin: `sell` puts a find's worth straight into the camp's purse. game/src/base/prosperity.rs:687
- [find] Arriving at camp heals in full and refills the rest budget, free; there is no sleep action. game/src/rest.rs:168:15
- [find] The stash is only items lying on the camp floor (`Stashed`), with no deposit, lock or store; `stash` swaps their `Position` for it when a dive starts. game/src/dive.rs:717, the part at game-core/src/base/entity.rs:1444
- [find] What a gap leaves of the stash is rolled item by item against the gap's `survives` percent, a field, not a function. game/src/base/legacy.rs:657
- [find] A life ends only as `Died` or `Abandoned`, so the plan's "held by a living predecessor" cannot happen yet.
- [find] Scout: `data/entities/Strongbox.ron` and `Bed.ron` are plain furniture; the box itself is no entity.
- [find] Inn tiers and upkeep: lean-to 0, alehouse 4, crossroads inn 10. data/camp/households.ron:14
- [rejected] A priced bed, by barter or by a personal coin: the owner took the split and kept the bed free.
- [find] How a fee is paid, what becomes of the box and how the proof works were open when this session blocked; the plan's Decisions and slice 7 now settle them.

## Gotchas

- [gotcha] The guards refuse `rg` with a symbol name in it, even inside a longer pattern; `rust_lsp_workspace_symbols` gives positions.
- [gotcha] The slice's `Writes:` in the tsk brief omits `base/`; the code is under `game/src/base/`, and the facts are in `game-core`, outside the listed writes.
- [gotcha] Parallel tool calls can reach the lookup guard before an edit in the same batch is counted, so it refused reads with "no edit by call 30" although edits had landed. The owner called that a timing fault, not a reason to block.
- [gotcha] An edit call with one `oldText` that does not match applies none of its edits; look at the file before sending the batch again.

## Relations

- relates_to [[prosperity]]
