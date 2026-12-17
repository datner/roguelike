---
permalink: roguelike/plans/play-fixes
title: play-fixes
type: plan
status: done
open_slices: 0
---

# Plan: play-fixes — the rough edges the owner hit in play before the 0.0 gate
Summary: A form is a chain that breaks on any other action and recharges when it ends, the three bow-dance techniques stand alone, `f f` fires, every manual step is heard, auto-explore stops at the first sight of a sleeper, picks up everything it can reach when told to, and stops spending a second pass on slivers.
Read first: `game/CLAUDE.md` (technique, explore, sleep, save), `front/CLAUDE.md`, `gui/CLAUDE.md` (sound), ADR 0024, ADR 0006, ADR 0008, `docs/plans/sound.md` (Decisions, the gait), `docs/plans/bow-dancing.md` (slice 5).

## Goal

The owner played a character to the third floor and wrote down six findings. Each is fixed here,
the cause found in the code first and pinned by a test that fails before the fix:

1. Techniques: "trip r1 1-1 step 2 of 3 with Bow dancing 3 turn recharge". A form should be a
   chain: each next step only on the actor's very next action, and the form recharges when the
   chain ends, by breaking or by finishing. A technique that is no form has no steps.
2. `f f` fires at the current target, as `f Enter` does.
3. Moving quickly by hand, footfalls go missing: the gait meant for auto-explore throttles them.
4. Auto-explore walks round sleepers without a word; it should stop and say so, once a sleeper.
5. Auto-explore told to pick items up leaves a fight's leavings, its spent ammo and its thrown things.
6. Auto-explore covers a floor twice: once over, then every small edge it skipped.

## Decisions

- [decision] **What the technique finding is (the root cause).** No save is polluted and nothing appends: the owner's save (`~/Library/Application Support/roguelike/saves/Datner.ron`, version 69) holds each technique once. The bow-dancing plan (slice 5) made push kick, trip and parting shot steps 1–3 of a `Steps` form, "the bow dance". `TechniqueView.step` is "which step, of how many steps of the group the player knows", so the trip, known from the start, became "step 2 of 2" when bow dancing invented the push kick and "2 of 3" with the parting shot: a static index that grows, not a chain's progress. "with Bow dancing" is the trip's style bonus while bow dancing is followed (`TechniqueView.styled`). Under it, forms do not work as the owner means either: a chain lasts `within: 200` ticks whatever the actor does meanwhile, so a wait between steps still continues it, and each step recharges on its own from the moment it is performed, so the opener's recharge runs while the chain is still going.

- [decision] **A form is a chain.** A form is the techniques sharing a `Combo` group, in the order of `step`. A chain is one go at a form: it opens when the actor performs the form's first step, and stays open only while each action of the actor is the form's next step.
- [decision] It ends when the actor's next action is anything else (a move, a wait, another technique, a refused-then-chosen other action: whatever reaches `time::submit` for the player or `time::act` for a creature), or when the step just performed has no next step the actor knows.
- [decision] When it ends, the form's first step (the opener) starts its recharge (its `recharge`, scaled by its style bonuses, as today) at that tick. Steps after the first start no recharge of their own.
- [decision] While a chain is open, the opener is not ready ("Your horizontal slash is not ready."), so it cannot restart the form mid-chain.
- [decision] `Performed` exists only while a chain is open; it is removed when the chain ends. Its `run` is renamed `chain` (the steps so far), since "run" is the bench's word. `Combo.within` is dropped: the window is the next action, not a span of ticks. Why not ticks: an actor's next action comes after its own action's cost, which speed and sprinting change; "the next action" is what the owner said and needs no number.
- [decision] This is not timed state (ADR 0006): a chain is a fact about the actor's last action. The recharge it starts is the usual `Recharging { start, duration }`.
- [decision] A technique with no `Combo` recharges at performing, as today.

- [decision] **The list shows a form as one row.** `ComboDisplay` and `Combo.display` are dropped: with the bow dance gone no `Steps` form is left, and the owner reads a form as one thing. A form the player knows two or more steps of is one row: the next step while a chain is open, else the opener. Its `step` is `Some((next step, steps known))`, so "step 2 of 3" now says where the chain is. Its `recharge` and `recharging` are the opener's. A form of one known step is a plain row (as today).

- [decision] **The bow dance is dropped.** Push kick, trip and parting shot lose their `combo` and stand alone. Bow dancing keeps their style bonuses (data, shown as "with Bow dancing" while followed): they are what following the style gives, built and ruled in the bow-dancing plan. Whether the note should say what the bonus is, or the bonuses go, is the owner's (Open questions).

- [decision] **Saves.** `Combo` and `Performed` change, so `SAVE_VERSION` goes up once, in slice 1. Older saves are refused, not migrated (ADR 0008); the title menu marks them outdated. Slices 5 and 6 add saved markers and bump it again. Breaking saves is fine in this project.

- [decision] **`f f`.** A new `AimInput::Fire`, bound to `f` in `gui`'s cursor map. While the cursor aims the wielded launcher (`Shot::Fire`) it does what `Confirm` does; in any other cursor (throw, cast, technique, look) it does nothing. The flow rule is `front`'s (`targeting.rs`), the key is `gui`'s.

- [decision] **The gait is for auto turns only.** `sound/player.rs`'s gait (`GAIT`, one footfall per 170 ms per walker) exists because an auto turn comes every 25 ms. A turn the player keyed plays every footfall (the visitor's and the others'), still under the cap of eight. `App` already knows which is which (`session.auto()`); it passes it to `hear_turn`. The merge of two same cues within 40 ms (`SAME`) is within one turn's soundings, so it never eats a manual step and stays.

- [decision] **A sleeper is noted on first sight.** The first time a sleeper is in the player's view (as `sleep::seen_sleepers(state, false)` sees it, after `fov::update`, beside `lore::sight` in `Command::UpdateFov`), it gets the saved marker `Noted` and the log says "The goblin is asleep." (`Subject::sentence("be", "asleep")`), one line per sleeper, in manual play too. A sleeper is noted once ever, even if it wakes and sleeps again. Auto-explore stops after a step that noted a sleeper (it counts `Noted` before and after, as it counts unfound items); pressing `x` again goes on, keeping out of its hearing as today. Travel (`travel_step`) is unchanged.

**Pick up means everything reachable.** Today auto-explore's item targets are floor items without `Found`, and its pick-up fires only when a step found a new one. But a yield seen falling (`craft::leave_yields`), a landed missile (`ranged::land`: thrown things and arrows) and a dropped item (`command::drop_item`) are marked `Found` at once, so after a fight nothing is left to target. The cause is that `Found` means "announced", not "dealt with". The fix:
- [decision] New saved marker `Left`: an item the player dropped on purpose (`drop_item` with the player as actor), including what is stashed at camp. Auto-explore never takes a `Left` item back.
- [decision] With `ExploreItems::PickUp`, the first target is every remembered floor item (in `state.remembered_items`) that is not `Left` and is reachable along the quiet paths, found or not; stepping onto a tile with such items picks them up (a turn), whether or not the step found them.
- [decision] After that pick-up turn, any item still under the player is marked `Left`, so a thing that cannot be picked up is never walked back to forever.
- [decision] `Find` and `Stop` are unchanged: they still mean unfound items.

**Explore by value, and leave slivers.** Auto-explore's frontier (known open ground next to unseen ground, `explore::is_frontier`) is chosen nearest-first today (`Paths.order`). With a sight radius of 8 in winding caves, the nearest frontier is often a pocket behind a corner while a big opening waits, and corner tiles a shadowcast never shows stay frontiers until walked to: hence the second pass. The fix:
- [decision] A frontier's **value** is how many unseen tiles a visit there would likely show: the unseen tiles within `fov::sight_radius` of it that `fov::compute` sees from it on the known map with unseen tiles taken as wall: what a visit would show of the unknown edge. (Ruled 2026-11-17 after the first try: taken as open, the rock behind every corner counts as ground to see, every frontier scores 6 to 40+, and corners cannot be told from openings; taken as wall is the only value that ranks corners low.) Frontier tiles 8-adjacent to each other are one cluster; a cluster's value is its best tile's, and its distance its nearest tile's.
- [decision] The target is the cluster with the highest value per step of travel (`value / (distance + K)`), among the nearest `N` clusters by path, so the cost stays bounded. Ties go to path order, so it stays deterministic.
- [decision] A **sliver** is a cluster whose value is under `SLIVER`. Two passes (ruled 2026-11-17): once the stairs down are known, the first explore on a floor passes slivers over, walks to the stairs and stops with "Only nooks and crannies are left; explore again to search them." (`NOOKS`). Exploring again on that floor (`GameState::explore_slivers`, saved, reset with each floor) explores everything left, slivers included, so a skipped item is the player's choice, not a loss. While the stairs are unknown, slivers are explored, since one may hide the way down. Auto-explore does not stop the moment the stairs are seen: that would skip finds. The floor bot's camp walk (`floors::enter`) presses explore again after a `NOOKS` stop.
- [decision] `K`, `N` and `SLIVER` are named constants in `explore.rs`, set by the measure (slice 7), not by guess. Start from `K = 4`, `N = 8`, `SLIVER = 12` (tuned between 8 and 12).
- [decision] Vision is not changed: the measure says whether a wider sight would matter more than targeting, and a change there is a follow-up, not this plan.

- [decision] **The measure.** An ignored test, `explore::tests::explore_cost`, plays the first floor of the dungeon the floor bot dives (as `balance/floors.rs` builds it from `testkit::data()`) for seeds 1 to 10, with every creature but the player despawned and `ExploreItems::Find`, calling `explore_step` until it stops. Per seed it prints the steps taken, the **tail** (steps after the player had seen 90% of the open tiles they end up seeing), the open tiles seen, remembered items left unfound, and whether the stairs are known; then the sums. The walk to the stairs that ends the first pass (the trailing steps headed for `Target::Stairs`) is not tail (ruled 2026-11-17). After the first pass it explores again and prints the second pass's steps, open tiles seen and unfound items. `cargo test -p game explore_cost -- --ignored --nocapture`. It asserts nothing about the numbers (content moves them), only that it ends.

## Slices

### 1. Forms are chains — done (development)

- Reproduce first, in `technique.rs` tests, with an inline three-step form whose opener has a
  recharge (the shape of the existing `form` helper): (a) step 1, a wait, then step 2 is refused
  with "only follows the step before it"; (b) after steps 1, 2 and 3 back to back, the opener's
  recharge has its full length left; (c) step 1 then a wait starts the opener's recharge at the
  wait's tick; (d) while the chain is open, the opener is refused as not ready; (e) a technique
  without a `Combo` recharges at performing; (f) a creature's chain ends the same way (one test
  through `time::act`). Run them and confirm (a) to (c) fail on today's code.
- Drop `Combo.within` and `Combo.display` (and `ComboDisplay`) from `entity.rs`, `TechniqueDef`'s
  combo def and its load and save; rename `Performed.run` to `chain`; bump `SAVE_VERSION`.
- Remove `within` and `display` from the six data files with a `combo:` (`data/entities/` and
  `fixtures/data/entities/`: HorizontalSlash, VerticalSlash, Stab, PushKick, Trip, PartingShot).
  Why both: the fixtures are frozen content, but they must still parse; `scripts/fixtures.sh` is
  for a format change, so run it if hand-editing does not match its output.
- Change `continues` to read only `Performed` (group, and `step + 1`), no ticks.
- Add `technique::end_chain(state, actor, &command)`: if the actor has `Performed` and `command`
  is not a `Perform` of the step that continues it, remove `Performed` and push `Command::Recharge`
  for the actor's known opener of that group (its scaled recharge, if above 0). Call it in
  `time::submit` after `reject_input` passes and before `state.run(command)`, and in `time::act`
  before `state.run(command)`. Why there: they are the two places an action becomes a turn.
- In `perform`: a `Combo` step after the first pushes no `Recharge`; after the blow, if the actor
  knows no next step of the group, end the chain (remove `Performed`, recharge the opener). An
  opener performed with no next step known recharges at once, like any technique.
- In `unmet`: an opener whose group has an open chain on the actor is "not ready".
- Fold a form into one row in `techniques()` and `shown` (Decisions, "The list shows a form as one
  row"): the next step or the opener; `step` is `(next, known)`; `recharge`/`recharging` are the
  opener's. Update the existing form tests (`the_next_step_of_a_form_is_boosted_only_right_after_the_one_before`
  and the `names` test) to the chain rule instead of deleting them.
- Amend ADR 0024's "Forms are steps of a group" to the chain rule (Decisions), and the techniques
  plan's slice 6 "As built" with one line pointing here.

Done when: tests (a)–(f) pass and failed before the change, the form tests are updated,
`scripts/check.sh --changed` and `scripts/check.sh nudge` are green, the slice is marked done and
committed.

### 2. The bow dance stands alone — done (development)

- Remove the `combo:` from `data/entities/PushKick.ron`, `Trip.ron` and `PartingShot.ron` and fix
  their comments ("The bow dance, step n" goes); keep their `bonuses`.
- Show what a style bonus does (Open questions, ruled): the technique view carries which of its
  numbers a known style changes and by what; `gui` colours those lines in the technique's details
  and names the style. Run `scripts/shots.sh --check` on the shot that shows the details and
  commit the `--update`d reference.
- Remove or rewrite the game tests that read the bow dance from data (`a_lone_step_of_a_form_shows_no_step`
  and the push kick one beside it, near the end of `technique.rs`'s tests): a lone technique shows
  no step.
- Leave `fixtures/data/` as it is. Why: frozen content only has to parse; front and gui tests do not
  read the bow dance.
- Amend `docs/plans/bow-dancing.md` slice 5's form line with "(dropped: play-fixes)" and ADR 0024's
  line naming the bow dance form.
- Run `cargo balance`; commit `bench/report.*`; name what moved for the bow dancer in the commit.

Done when: no data file names the group "bow dance", the bench report is committed,
`scripts/check.sh --changed` is green, the slice is marked done and committed.

### 3. `f f` fires — done (development)

- Add `AimInput::Fire` in `front/src/input.rs`.
- In `targeting.rs`, `Aiming::handle`: `Fire` with `Shot::Fire` does what `Confirm` does; with any
  other shot it does nothing. In `Looking`, it does nothing.
- In `gui/src/input.rs`, `map_cursor`: `Press::Char('f')` gives `AimInput::Fire`; extend its test.
- Test in `session.rs`: `f` then `f` at a target in view fires (a turn passes, the arrow is gone
  from the launcher, as `f Enter` does in the existing fire test); `t` then `f` does not throw.
- README "Controls": `f f` fires at the target the cursor is on.

Done when: the tests pass, README lists `f f`, `scripts/check.sh --changed` is green, the slice
is marked done and committed.

### 4. Every manual step is heard — done (development)

- Give `Player::hear_turn` (and `hear`) a `gait: bool`; apply the footfall gait only when it is
  true. In `app.rs`, pass `session.auto().is_some()` for the auto turn's call and `false` for a
  keyed turn's; the capture passes what its app had.
- Keep `a_run_is_heard_as_steps_not_a_buzz` with `gait: true`; add a test that forty keyed turns
  25 ms apart play forty visitor footfalls.
- Amend `docs/plans/sound.md`'s gait sentence: "an auto turn's footfalls keep a gait; a keyed
  turn's are all played".
- If `scripts/capture.sh`'s clip is auto turns only, it is unchanged and needs no remake; say so in
  the commit.

Done when: the tests pass, `scripts/check.sh --changed` is green, the slice is marked done and
committed.

### 5. Sleepers are noted — done (development)

- Add the saved marker `Noted` on the `with_components!` list in `entity.rs`; bump `SAVE_VERSION`.
- Add `sleep::note(state)`: for each sleeper `seen_sleepers(state, false)` returns without `Noted`,
  in its order, insert `Noted` and log "The goblin is asleep." through `Subject`. Call it in
  `Command::UpdateFov` after `lore::sight`.
- In `explore_step_past`: count `Noted` before the step; after a step that raised it, return false
  (stop), as for a found item with `Stop`.
- Tests in `sleep.rs`: a sleeper coming into view is noted once with its line; a second sight logs
  nothing; one that wakes and sleeps again is not noted again; one hidden in grass is not noted.
  In `explore.rs`: a run stops on the step that sees a sleeper, and the next run goes on round it.
- Update `front/src/session.rs`'s `explore_passes_a_sleeping_group_and_stops_once_one_wakes`: the
  run stops once per sleeper first seen; pressing `x` again passes the group as before.
- Add a "Play fixes" table to `docs/words.md` with the new line.
- Run `cargo balance` (the floor bot explores through `explore_step_past`); commit `bench/report.*`
  if it moved.

Done when: the tests pass, `scripts/check.sh --changed` is green, the slice is marked done and
committed.

### 6. Pick up everything reachable — done (development)

- Add the saved marker `Left`; bump `SAVE_VERSION`. Insert it in `command::drop_item` when the
  actor is the player.
- In `explore.rs`, with `ExploreItems::PickUp`: the item targets are every floor item at a
  remembered tile (`state.remembered_items`), not `Left`, found or not; `Find` and `Stop` keep
  today's unfound targets.
- In `explore_step_past`, with `PickUp`: after a step, if a floor item not `Left` lies under the
  player, take the `PickUp` turn; then mark `Left` any item still under the player.
- Tests: after a fight, a yield seen falling, an arrow shot and a knife thrown are all picked up by
  an explore run with `PickUp`; an item the player dropped is not; an item `PickUp` cannot take is
  walked to once; `Find` still walks past found items.
- Run `cargo balance` (the floor bot explores with `PickUp`); commit `bench/report.*`; name what
  moved.

Done when: the tests pass, the bench report is committed, `scripts/check.sh --changed` is green,
the slice is marked done and committed.

### 7. The measure — done (development)

- Add the ignored test `explore::tests::explore_cost` (Decisions, "The measure"). Build the floor
  the way `balance/floors.rs` does; despawn creatures with `command::despawn_with_holdings`.
- Run it on today's explore and write the per-seed table and the sums under a new `## Baseline`
  section of this plan.

Done when: the test runs with `--ignored` and ends on every seed, the baseline is in the plan,
`scripts/check.sh --changed` is green, the slice is marked done and committed.

### 8. Explore by value — done (design)

- Implement value, clusters, the target choice and slivers in `explore.rs` (Decisions, "Explore by
  value, and leave slivers"), with `K`, `N` and `SLIVER` as named constants and a doc comment on
  why each.
- Tune the three constants with `explore_cost`, one change at a time; write the final table beside
  the baseline, and the values tried, in the plan.
- Fix first: exploring walked into a sleeper's hearing once the sleeper left view on ground only
  ever in view, never marked seen; `sleep::seen_sleepers(.., true)` also keeps `Noted` sleepers.
- Tests (inline maps, `map::tests::room`-style): a big opening is chosen over a nearer pocket; with
  the stairs known, a lone sliver is skipped and the run ends at the stairs; with the stairs
  unknown, the sliver is explored; same state, same choice.
- Run `cargo balance` (the floor bot explores the same way); commit `bench/report.*`; name what
  moved in floor turns and keypresses.

Done when: summed over seeds 1–10, the first pass's total steps are at least 15% below the
baseline's 13292, its tail (the stairs walk left out) is below the baseline's tail with the stairs
walk left out too, the tiles and unfound items it leaves are recorded, and a second pass leaves 0
unfound items and sees all the tiles the baseline saw; the camp is still explored to every
entrance (a test); the tests pass; the bench report is committed; the whole `scripts/check.sh full` is green; the slice
is marked done and committed.

## Baseline

`explore_cost`, today's explore (nearest-first frontiers, as of slice 7), first floor of the
Caves as the bench dives it, PitFighter, every creature despawned, `ExploreItems::Find`, seeds 1
to 10. Tail is the steps after 90% of the open tiles finally seen were seen.

| Seed | Steps | Tail | Open tiles seen | Unfound items left | Stairs known |
| --- | --- | --- | --- | --- | --- |
| 1 | 1359 | 468 | 5732 | 0 | yes |
| 2 | 1369 | 444 | 5853 | 0 | yes |
| 3 | 1471 | 304 | 5941 | 0 | yes |
| 4 | 1337 | 292 | 5787 | 0 | yes |
| 5 | 1394 | 468 | 6008 | 0 | yes |
| 6 | 1373 | 557 | 5982 | 0 | yes |
| 7 | 1249 | 256 | 6238 | 0 | yes |
| 8 | 1200 | 386 | 6096 | 0 | yes |
| 9 | 1239 | 516 | 6202 | 0 | yes |
| 10 | 1301 | 493 | 5900 | 0 | yes |
| Sum | 13292 | 4184 | 59739 | 0 | 10 of 10 |

The tail is 31% of the steps. The steps include the walk to the stairs at the end.

With the walk to the stairs left out of the tail (recomputed at 3de70a0: the trailing steps with
no unfound item and no reachable frontier left), the walks are 178, 78, 160, 41, 188, 105, 48,
104, 48, 152 (sum 1102) and the tail is 3082.

**After slice 8.**

Value by value per step, unseen as wall, `K = 4`, `N = 8`, `SLIVER = 12`. First pass, then
exploring again on the same floor. Tail leaves out the walk to the stairs.

| Seed | Steps | Tail | Stairs walk | Open tiles seen | Unfound items left | Stairs known | Again: steps | Again: seen | Again: unfound |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 888 | 91 | 151 | 5178 | 0 | yes | 1156 | 5732 | 0 |
| 2 | 975 | 244 | 8 | 5814 | 0 | yes | 772 | 5853 | 0 |
| 3 | 986 | 201 | 130 | 5716 | 0 | yes | 963 | 5941 | 0 |
| 4 | 1372 | 777 | 9 | 5787 | 0 | yes | 506 | 5787 | 0 |
| 5 | 583 | 149 | 59 | 4589 | 3 | yes | 1442 | 6008 | 0 |
| 6 | 919 | 223 | 177 | 5872 | 0 | yes | 981 | 5982 | 0 |
| 7 | 990 | 138 | 54 | 6201 | 0 | yes | 802 | 6238 | 0 |
| 8 | 845 | 195 | 9 | 6072 | 0 | yes | 839 | 6096 | 0 |
| 9 | 926 | 157 | 64 | 6018 | 0 | yes | 828 | 6202 | 0 |
| 10 | 780 | 90 | 51 | 5759 | 0 | yes | 1114 | 5900 | 0 |
| Sum | 9264 | 2265 | 712 | 57006 | 3 | 10 of 10 | 9403 | 59739 | 0 |

The first pass takes 30% fewer steps (9264 against 13292), its tail is 2265 against 3082, and it
leaves 4.6% of the open tiles and 3 items (seed 5) for a second pass, which finds them all and sees
every tile the baseline saw.

Values tried (sums: first-pass steps / tail without the walk, or the old tail where marked /
tiles seen / unfound):
- Unseen as open, K 4, N 8, SLIVER 6: 16669 / old tail 10361 / 59689 / 0. K 4 S 30: 12337 / 6142
  / 59531 / 0. K 20 S 30: 13889 / 7625. K 1 S 30: 11857 / 5487. K 1 S 60: 11103 / 4862 / 59390 /
  1. Value alone (K 100000) S 30: 24666 / 15360. None cut the old tail below the baseline's 4184.
- Unseen as wall, N 8: K 4 S 6: 11168 / old tail 4557 / 59587 / 0 (one pass). Two passes: K 4
  S 8: 10657 / 3378 / 59364 / 0 (tail above the baseline's); K 4 S 10: 9549 / 2476 / 57034 / 4;
  K 4 S 12: 9264 / 2265 / 57006 / 3 (kept); K 2 S 12: 9310 / 2292 / 56441 / 6; K 8 S 12: 9036 /
  2172 / 57024 / 5. K 4 leaves the fewest items.
- N 1 broke `floors::enter` before its camp walk pressed explore again; N stays 8.

## Out of scope

- Stopping travel (`travel_step`) for a newly seen sleeper.
- A wider sight, or a different frontier rule, beyond what slice 8's numbers ask for.
- `t t` throwing and `c c` casting the way `f f` fires.
- Migrating saves (ADR 0008).
- Any change to the bow dancing style's bonuses or to the tri-sword's numbers.

## Open questions

Ruled (owner, 2026-11-17):
- Bow dancing: the three keep their bonuses, and the player sees what each bonus is: in the
  technique's details, the lines a style bonus changes are coloured (and the style named), rather
  than a longer row. Slice 2 builds it in `gui` (check it with `scripts/shots.sh`).
- A form's row walks its steps by name: `move A step 1 of 3` → `move B step 2 of 3` → `move C
  step 3 of 3`. The bug was a lone move gaining steps (`move A step 1 of 3` → `move A step 2 of
  3`), a chain that never broke on missed timing, and no real chaining; slices 1 and 2 fix all
  three. Keep the next step's own name on the row.
- The sleeper's line "The goblin is asleep." stands.

- The trip, push kick and parting shot keep their bow dancing bonuses; the row says "with Bow
  dancing". Should the note say what the bonus is (+1 to hit, recharges faster), or should the
  bonuses go?
- The sleeper's line: "The goblin is asleep." (plain, in manual play too). The owner may want it
  to say where, or only during auto-explore.
- A form's row says "step 2 of 3" while a chain is open and "step 1 of 3" otherwise. The owner may
  prefer the form's own name on the row (the tri-sword) with its next step beside it.

## Connections

Exempt: fixes to built systems and the frontends; the form change extends techniques, whose plan
lists its connections, and the rest builds no system.

## Relations

- part_of [[Plans]]
- builds_on [[0024-techniques]]
- builds_on [[0006-time-model]]
- builds_on [[0008-save-games]]
- builds_on [[sound]]
- builds_on [[bow-dancing]]
- relates_to [[techniques]]
- relates_to [[encounters]]
- relates_to [[floor-bot]]
