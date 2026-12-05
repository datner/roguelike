---
title: first-hour
permalink: roguelike/plans/first-hour
type: plan
status: done
open_slices: 0
---

# Plan: first-hour (a first life that needs no wiki)

Summary: A help screen, the keys that matter now in the status line, hints that are log lines shown once, and a lineage's first dive fixed to the Stillness and the Caves, opened by the one-armed man and holding what he left below.

Read first: `docs/gdd.md` (The first dive; Interface; Signs and understanding), `docs/bible.md`
(How story reaches the player; How the game's text sounds), `docs/plans/legibility.md`,
`docs/plans/legacy.md`, ADR 0026 (the lineage file), `front/CLAUDE.md`, `gui/CLAUDE.md` and
`game/CLAUDE.md` (`camp.rs`, `phase.rs`, `legacy.rs`, `dive.rs`, `verbs.rs`, `action.rs`), ADR 0037
and `docs/events.md` (a refusal is a reason), `docs/plans/telling.md` (Decisions: speakers).

## Goal

The roadmap's 0.1 gate: five people who have not seen the game play a first life unaided, and
four of them afterwards name a choice of their own, not a confusion. And the GDD's: the game's
two hooks (the place is not what it seems; what you dig up is someone's history) are plain on a
lineage's first dive.

Today nothing on screen says which keys exist, a first character may wait for any phase and
enter either dungeon before knowing what a phase is, and the first dive holds nothing authored.

## Decisions

- [decision] **Order.** This is plan 8 of edition 0.1. Slices 1 to 5 need nothing unbuilt and may land early; slice 6 waits on the `vaults` plan and slice 7 closes the plan after it.
- [decision] **The world guides, never a window.** The one new window is help, opened by the player. Everything else is a log line or the status line. No pop-up, no arrow, no forced step. Amended 2026-12-05 (the owner): the one-armed man's leaving is one scene (`first-scene`).
- [decision] **Help is generated from the bindings.** The gui's key table is the one source; the help screen lists it by mode.
- [why] Help is generated from the bindings because a hand-written key list goes stale the first time a key moves.
- [decision] **The status line names the keys that matter now**, three or four, by mode and by what is true (stairs underfoot, an item underfoot, a hostile in view, at camp). `front` names actions; the frontend turns each into its key's label, so `front` still binds no key (invariant 1).
- [decision] **A hint** is a log line shown once, when the thing it explains first happens. Hints are data (`data/hints.ron`: a key, a trigger, the text); triggers are a closed list in code. Text follows the bible: it says what a thing does, in the world's voice, and never names a key. Keys are the status line's job.
- [decision] **Once per lineage.** A character's seen hints are saved with the character and written into their `Record` by name; a new character starts with every hint an earlier life saw.
- [why] Hints are seen once per lineage because a player's second life is not a first hour, and a name-only list fits ADR 0026.
- [decision] **The first dive is fixed by data.** `data/camp.ron` gains `first_dive: (phase, dungeon)`. For a lineage's first character, until they first come home, no other phase can be waited for and no other dungeon entered. Deleting the field lifts it (the owner's playtests; the phase selector itself stays, per the GDD). A refusal is a line about the world ("The way west is drifted shut."), never about rules. `Descend` and `WaitForPhase` are verbs (ADR 0037), so the fix refuses their Attempt with a reason from `data/reasons.ron`, never a string in code or a line in `camp.ron`.
- [decision] **`?` opens help; the log's why moves to `/`.** `?` has been the why since legibility.
- [why] `?` opens help because `?` is where a newcomer looks for help in every roguelike, and the first hour is for newcomers; a player who knows the why learns its key from help.
- [decision] **"A lineage's first character"** is a game started with no records (`GameState::new_in_lineage` with an empty slice). No new flag in the lineage file.
- [decision] **The man who is leaving is "the one-armed man"** in plans, code and data.
- [why] The one-armed man is the name because Wanderer is an origin, and the glossary allows one meaning a word. His lines stay hearsay: one true and useful, one wrong, one about a thing below that did not fit.
- [decision] **His lines are drafts.** The slice writes them to the bible's rules and marks them `// [Claude] draft` in the data; the owner rewrites them (roadmap, "Who writes the game's words").
- [decision] **His lines are authored, not told.** `telling` builds what a person says from recorded facts and never states a falsehood; a first character has no records, and one of his lines is wrong on purpose. So they are fixed lines in data, outside `telling`, and the only ones.
- [decision] **What he left below is two vaults**, placed only on a lineage's first dive, on the first stretch (above the first way-landing): the place he lost the arm, and the thing that did not fit. Later lives roll that stretch like any other.
- [decision] **The first sign is a thing to look at.** The vault places it and the look cursor describes it. Recording signs and understanding phases belong to `understandings`; this plan stores nothing about it.

## Slices

Each slice ends with `scripts/check.sh` green and a commit, and is marked done here first.

### 1. The help screen — done (development)

- If the gui's key bindings are match arms, turn them into one table first: mode, key, action,
  a few words on what it does. Keep behaviour identical; the existing key tests must pass
  unchanged.
- Add `Mode::Help` to `front::Session`: opened by a new input from `Keys::Game`, closed by
  cancel, scrolled by the list keys. It holds no text; the frontend passes rows.
- Draw it in `gui` from the table, grouped by mode, in the boxed style of the overlay.
- Bind `?` to it, move `InputEvent::Why` to `/` (Decisions), and name help on the title menu's
  hint line. Update the README's Controls and any test or shot that presses `?` for the why.
- Add a shot of the help screen (`scripts/shots.sh`, usage in its header) and commit its
  reference.
- Test: every action a mode accepts appears in the help rows for that mode.
  Why: this is the check that keeps help from going stale.

Done when: `?` opens help listing every bound key by mode, the test above passes, the shot is
committed, `scripts/check.sh` is green, the slice is marked done and committed.

### 2. Keys in the status line — done (development)

- Add `Session::prompts() -> Vec<Prompt>`, at most four, most useful first. A `Prompt` is an
  action and a short verb ("descend", "pick up", "look", "help"), chosen from the mode and from
  views `game` already gives: what is underfoot, whether a hostile is in view, whether the
  place is camp.
- If a needed fact has no view yet, add it to `game`'s views; never read the world from `front`.
- Draw the prompts in `gui` at the right of the status line as `key verb`, dim, dropping from
  the end when the line is too narrow.
- Always keep `help` among them in `Mode::Play`.
- Test in `front`: on stairs the first prompt is descend; over an item it is pick up; at camp
  beside an entrance it is enter; in aim mode they are the cursor's.
- Update the status-line shots.

Done when: the tests above pass, the shots are updated, `scripts/check.sh` is green, the slice is
marked done and committed.

### 3. Hints — done (development)

As built: `hint::fire` is called from `dive::descend`/`ascend` (way-landing, home), `rest::regenerate`, `craft::craft`, `command::pick_up` (a `Material`, the plan's "item worth banking"), `style::follow`, `discovery::inspire` (a discovery; a proficiency when the thing made is one), `effect::unbalance` (an opening on anyone but the player) and the `UpdateFov` applier (`hint::sight`: hostile, telegraphed ground, outnumbered; `sleep::note`: sleeper), each check run only while its hint is unseen. `LineKind::Hint` is drawn quiet (`Seg::Quiet`). `Record.hints` is `serde(default)`, so `LINEAGE_VERSION` stays 2; `SAVE_VERSION` is 89. `fixtures/data/hints.ron` is empty on purpose (a hint is a log line; flow tests and shots read the last line), and `testkit::last_log` reads past hint lines. The seen-once property is in `invariants`.

- Add `game/src/hint.rs`: `Trigger` (a closed enum), `Hint { key, trigger, text }` read from
  `data/hints.ron` and checked at load (unique keys, known triggers), and
  `hint::fire(state, Trigger)`, which logs the text once and records the key.
- Keep the seen keys on `GameState` in a `BTreeSet<String>`, saved; bump `SAVE_VERSION`.
- Add `hints: Vec<String>` to `legacy::Record`, filled by `legacy::record`; start a new
  character with the union over the records. Follow ADR 0026 for whether `LINEAGE_VERSION`
  moves; an old lineage file must still load.
- Fire from where each thing is already decided, never from a new scan each turn. First list:
  the first hostile seen, the first sleeper seen, the first telegraphed tile, first outnumbered,
  rest budget first spent, first way-landing reached, first discovery, first proficiency, a
  style first followed, first opening made (`effect::unbalance`, ADR 0029), first item worth
  banking, first arrival home, first use of the workbench.
- Call `hint::fire` only from a verb's Do or a command's applier, never from an event handler
  (handlers never mutate) or a view.
- Write each text as one sentence in the bible's voice that says what the thing does. No key
  names, no "you can".
- Give the log line a kind the frontend can tint, so a hint reads apart from an event.
- Add `fixtures/data/hints.ron` (`scripts/fixtures.sh`).
- Test with hints of the test's own: one fires once, not twice; not at all for a character whose
  lineage saw it; survives save and load. Add the property "no hint key is logged twice in a
  life" to `properties.rs`.

Done when: each trigger in the first list has a hint in `data/hints.ron` and a test that it
fires from play, the tests above pass, `scripts/check.sh` is green, the slice is marked done and
committed.

### 4. The first dive is fixed — done (development)

- Add optional `first_dive: (phase: "<key>", dungeon: "<Key>")` to `data/camp.ron`, checked at
  load against the phases and the camp's entrances. Set it to the Stillness and the Caves.
- Add a saved fact to `GameState`: this character has come home from a dive. Set it where a dive
  ends at camp; bump `SAVE_VERSION` (share slice 3's bump if they land together).
- While the lineage has no records and that fact is false, refuse `Attempt<WaitForPhase>` for
  every phase but the fixed one and `Attempt<Descend>` at every other entrance, each with a new
  reason in `data/reasons.ron` worded about the world (and in the fixtures' reasons). Make
  `phase::refusal` word the same reason, so the chooser and the verb agree.
- Leave `PhaseView.refused` as the one thing frontends read; the phase chooser needs no change.
- If the bench or a property test starts through this path and is refused, give those callers a
  `GameState` method that lifts the fix. Never add a data flag the game reads for them.
- Run `cargo balance`; the report must not move. If it moves, the bench was caught by the fix:
  repair that, do not commit the moved report.
- Test: a first character is refused the Castle and any other phase, with the reason's words; after
  one dive home, both are open; a second character of the lineage is never refused; content
  without `first_dive` refuses nothing.

Done when: the tests above pass, `bench/report.*` is unchanged, `scripts/check.sh` is green, the
slice is marked done and committed.

### 5. The one-armed man — done (design)

- Add `first_arrival: [..]` to `data/camp.ron`: three or four lines, logged in place of
  `arrival` when the lineage has no records. `arrival` is unchanged for every later character.
- Write the lines to the GDD's "The first dive" and the bible's "How the game's text sounds":
  hearsay from a man leaving. One line true and useful (what the rope below is for), one wrong
  (about what took his arm), one about the thing that did not fit. Mark them
  `// [Claude] draft`.
- Make no entity for him. He is gone when the player can act.
  Why: a creature at camp needs talking, which is edition 0.3.
- Add `first_arrival` to `fixtures/data/camp.ron` with lines of the fixture's own.
- Add the glossary entries: **hint**, **the one-armed man**.
- Test: a first character's log opens with the data's `first_arrival` lines in order; a second
  character's opens with `arrival` and none of them.

Done when: the tests above pass, the glossary has both entries, `scripts/check.sh` is green, the
slice is marked done and committed.

Slices 6–10 were re-tiered on 2026-11-28 (`497056f`) from the old 6 (What he left below) and 7
(Proof); sites were found by query then. If a named line has moved, find it by the code quoted
beside it.

### 6. The first sign's hint — done (mechanical)

- If the `vaults` plan is not done, stop and report `blocked: vaults`.
- `hint.rs`: add the last `Trigger` variant, `/// The first sign (the `FirstSign` vault's thing) in
  view.` `FirstSign,`; in its tests' `ALL` (`hint.rs:185`) make the array `[Trigger; 14]` and add
  `Trigger::FirstSign`.
- `vault.rs`: add

  ```rust
  /// Whether a thing of the first dive's `FirstSign` vault is in the player's view.
  pub(crate) fn sign_in_view(state: &GameState) -> bool
  ```

  true when some `Placed` in `state.vaults` with `key == FIRST_DIVE[1]` has a thing whose tile is
  `Some(&true)` in `state.visible`.
- `hint::sight` (`hint.rs:128`): add after the `Outnumbered` check
  `if pending(state, Trigger::FirstSign) && crate::vault::sign_in_view(state) { fire(state,
  Trigger::FirstSign); }`.
- Test in `hint.rs` `mod tests`, `the_first_sign_coming_into_view_fires_once`: `bare_state()`,
  `teach(&mut state, &[Trigger::FirstSign])`, `look`; `shown == 0`; set `state.vaults` to one
  `Placed { key: FIRST_DIVE[1].into(), footprint: vec![(3, 1)], things: vec![((3, 1), Thing {
  blueprint: "Bone".into(), asleep: false })] }`; `look` twice; `shown == 1`.

Done when: `cargo test -p game hint` passes, `scripts/check.sh --changed` is green, the slice is
marked done and committed.

### 7. What he left below — done (design)

- If slice 6 is not done, stop and report.
- Add the two vaults `vault::FIRST_DIVE` names, `data/vaults/LostArm.ron` and
  `data/vaults/FirstSign.ron`: `layout`, `things` and `site` only, every line of words and every
  number marked `// [Claude] draft`. The code places each once above the first way-landing, on
  the first dive only (`vaults`, Decisions).
- `LostArm`, `site: Aside`: where he lost the arm. What took it is still there, above par for its
  depth, with a way round; what he dropped lies beside it; his rope (`|`, `Tile::Rope`, which
  climbs home) hangs in it, reached by the way round, so a careful first life can climb home.
  Build what took it in `data/entities/` from an existing creature's blueprint by inheritance.
  Why design: "above par", "a way round" and what he dropped turn on feel.
- `FirstSign`, `site: OnTheWay`: the thing that did not fit, the first sign. One placed thing
  with a `Name` and a look description that states what is seen and draws no conclusion (GDD,
  Signs; bible, How the game's text sounds).
- Add its hint to `data/hints.ron`: trigger `FirstSign`, a line in the world's voice that names no
  key (bible), marked `// [Claude] draft`.
- Check both load: `cargo test -p game the_shipped` (the shipped-content load tests).

Done when: `cargo test -p game the_shipped` passes, `scripts/check.sh --changed` is green, the slice
is marked done and committed.

As built (all `[Claude]` drafts, the owner's to rewrite):
- **What took the arm** was first built as a big rat (`BigRat`), his line wrong about the kind.
  The owner turned that down; slice 7b replaces it with a goblin brute and reworks `LostArm`.
- **`LostArm`** (now 13×13, slice 7b): straight up through the den passes what took the arm
  asleep with his `Sabre` beside it (what he dropped: the greedy choice); a corridor round the
  right keeps out of its hearing and reaches the rope from above.
- **`FirstSign`** is a diamond of floor (9×7) round a `BlueFlame`: "A flame on bare stone, with
  nothing under it to burn. It is blue. It leans, though no air moves." It matches his torch
  burning blue; it is a thing with a `Note`, read by the look cursor (`lore::inspect`). Its size
  is for fit: a 7×5 one missed an on-the-way site on 2 of 50 first dives.
- The `sign` hint (slice 6's draft named the look cursor) now reads "What does not fit the place
  is worth a closer look."
- Tests: `vault::tests::his_vaults_fit_every_first_dive` (both shipped vaults on exactly one floor
  above the landing for seeds 0..50) and `camp::tests::the_first_sign_is_met_on_the_first_dive_with_its_hint`
  (a real first dive meets the sign, and seeing it logs the shipped hint). A first dive whose floor
  has no fitting site still drops a vault (`vaults`, Decisions); none did in 50 seeds.

### 8. He was here — done (development)

- If slice 7 is not done, stop and report.
- Test in `camp.rs` `mod tests`, `the_first_dive_holds_what_he_left`: for seeds 0..50,
  `at_entrance(shipped(), &fixed.dungeon, &[])` (`fixed` as
  `a_first_character_is_held_to_the_first_dive_until_they_come_home` reads it), descending with
  `take_turn(.., PlayerAction::Descend)` from each floor's stairs down until the first way-landing;
  each `FIRST_DIVE` key is in `state.vaults` on exactly one of those floors, and on the
  `LostArm` floor the stairs down are reached from the arrival without stepping on its footprint.
  The same with a record in `records` (a later character): neither key is ever in `state.vaults`.
- Add a bench scenario for what took the arm, as the bench's existing creature scenarios do (the
  header of `bench/src/main.rs`): naive loses, going round costs nothing.
- Run `cargo balance`; commit `bench/report.*`; list in the report what moved.

Done when: `the_first_dive_holds_what_he_left` passes, the new scenario is in `bench/report.*`
and committed, `scripts/check.sh --changed` is green, the slice is marked done and committed.

As built: the scenario was "One big rat, adjacent" (`BigRatDoll`); slice 7b replaced it with the
cave ape's, and cut the test's sweep (below).

### 7b. A goblin took the arm — done (design)

The owner's ruling (2026-11-28): a big rat is wrong. His line is "A goblin took the arm. A big
one, with a cleaver." He genuinely believed a goblin took it: a player must be able to work out,
from what the vault shows, why he believed it, and also see that what is there is something else.
Nobody mistakes a giant rat for a goblin. Relabelling a goblin brute is no answer either (a first
attempt this slice, turned down). `setting`'s "only goblins and the rat" was a restriction to
limit content editing, not law (it did not stop the shaman or the brute), so a new creature may
be added (amended there).

- Replace `BigRat` in `data/vaults/LostArm.ron` with a new creature that is neither goblin nor rat,
  and leave clues to why he took it for a goblin; re-check the way round against its hearing and
  speed. Delete `data/entities/BigRat.ron` and `BigRatDoll.ron`.
- Replace the bench's big rat scenario with the new creature's doll, as the other creature
  scenarios do; run `cargo balance`, commit `bench/report.*`.
- Fix every test and doc that names the big rat; write the ruling here, in the GDD (The first
  dive) and in `setting`'s Decisions.
- Leave the sign as it is: `BlueFlame`, its `Note` (and its "leans") and the hint "What does not
  fit the place is worth a closer look." The owner revisits them once the secret behind the
  Stillness is decided conclusively, with whether the hint obeys the bible's "noticed and not
  remarked on".

Done when: no `BigRat`/"big rat" is left outside `docs/MAP.md` and history notes, the shipped
vault tests pass over fifty seeds, the new creature's scenario is in `bench/report.*`, and
`scripts/check.sh --changed` is green.

As built (`[Claude]` drafts, the owner's to rewrite):
- **What took the arm is a cave ape** (`CaveApe`, `Y`, a beast: it wandered in and holds its den,
  bible, Those below): 16 health, blows 2–5, a goblin's hearing (4), the ordinary speed. Above par:
  nothing on the first stretch has that much health or hits that hard.
- **The clue chain.** His words: a goblin, a big one, a cleaver, "I nearly had him". What the
  vault shows: (1) its look's note, "Risen, it stands as tall as a goblin. One forearm ends in a
  single claw, long, flat and straight-edged." (a goblin's height; the cleaver); (2) a
  `GoblinBone` on its den floor: it eats goblins, so it is found where goblins are, in caves where
  the arrival line has just said "Goblins live here." Why he believed it: alone, by a torch, in a
  goblin cave, a thing of a goblin's height came up off the floor and swung a blade. Why the player
  sees otherwise: its name, glyph and note say beast, and goblins are named goblins. The look says
  only what is seen (bible, How the game's text sounds); the player joins the two.
- **Recognition** (this is the thing that took the arm): it sleeps where his rope hangs, his
  `Sabre` lies beside it, and its claw is the cleaver of his words. **Subversion, not betrayal**:
  the player comes expecting a goblin because he said so and finds "that's not a goblin!"; in
  hindsight his account is fair, since what he saw (a goblin's height, a blade, a goblin cave) is
  all there in its look and its den. The game never lied: his line is his, in quotes.
- **Considered and not built**: rats wearing a goblin brute's corpse from inside (the strongest
  punch, but it needs a part that spills creatures when struck, which does not exist); a goblin
  brute relabelled (no subversion); something clouding his memory (touches the Stillness' secret,
  which the owner has not decided).
- **A creature's look reads its `Note`** (`lore::inspect`, first, before any lore line): what is
  seen needs no beast lore. Before, only things' notes were read.
- **`LostArm` is 13×13**: one more neck row under the den, so the bottom corridor and the top
  corridor are both five tiles (Chebyshev, as `sleep::stir` counts) from the sleeper, out of its
  four. Running along them (sprinting doubles the reach) is heard.
- **Bench**: "One cave ape, adjacent" (`CaveApeDoll`, in a doll's pool). It measures a fair
  fight's cost per turn; going round is not measured.
- **Tests**: `testkit::sweep` runs 8 seeds in the default step and 50 under the nudge (it sets
  `ROGUELIKE_TEST_DATA`); `his_vaults_fit_every_first_dive` and `the_first_dive_holds_what_he_left`
  (both the first-life and the records case) use it. `testkit::first_dive` is the one way the
  tests read the shipped camp's fixed dive.

### 9. Proof — done (development)

As built: `fixtures/data/hints.ron` is a copy of `data/hints.ron`; `front`'s test `last_log` reads past a
hint line (two tests failed; `gui` tests and shots did not move). `a_first_life_needs_no_wiki`
(`front/src/session.rs`) fixes the first dive on the fixtures' camp in the test (`Camp.first_dive`
set, `with_camp`) because the fixtures' camp fixes nothing, so the `castle` and `phases` shots and
other flows stay free. The fixtures' first floor is no landing and holds no rope, so the test makes
the arrival tile `StairsUp` to climb home. Shots: `first-arrival` is the plain new game's window
(a lineage's first character, its camp lines in the log); `hint` is `craft_scene` after one
make, the bench's hint last.


- If slice 8 is not done, stop and report.
- Take the follow-up from slices 1–3 first: copy `data/hints.ron` over `fixtures/data/hints.ron`
  (that file only, not `scripts/fixtures.sh`); run `cargo test -p front 2>&1 | tail -30` and
  `cargo test -p gui 2>&1 | tail -30`; each test that now fails on a hint as the last log line
  learns to tolerate one, as `game`'s `testkit::last_log` does; `scripts/shots.sh --check`, then
  `--update` the references a hint moved. Strike that follow-up from this plan.
- Add a `front::Session` test, `a_first_life_needs_no_wiki`, on the fixtures, from
  `GameState::new_in_lineage(seed, blueprints, None, &[])`: the first arrival lines are logged;
  `Descend` at the other entrance is refused; the fixed entrance's dive starts; each hint key is
  logged at most once over the dive; `Ascend` brings the player home; then no phase is refused
  and both entrances open.
- Add two shots to `gui/src/app/shots.rs` (`SHOTS` and `scene`): `first-arrival` (camp as a
  lineage's first character sees it on arrival) and `hint` (a hint as the log's last line); the
  help screen is the existing `help` shot. `scripts/shots.sh --update first-arrival hint`, and
  commit the references.

Done when: `a_first_life_needs_no_wiki` passes, `scripts/shots.sh --check` is clean with the new
references committed, `scripts/check.sh --changed` is green, the slice is marked done and
committed.

### 10. Docs, and the gate's playtest — done (mechanical)

- If slice 9 is not done, stop and report.
- `README.md`, Structure: after the Camp bullet (it ends "still there when you come back.", line
  33) add:

  ```markdown
    - Hints (`data/hints.ron`, `game/src/hint.rs`): a log line shown once a lineage, the first
      time the thing it explains happens; the status line names the three or four keys that
      matter now. A lineage's first character is held to one dive (`first_dive` in
      `data/camp.ron`) until they come home, and finds what the one-armed man left below.
  ```

- `docs/roadmap.md`, 0.1's **Gate**: after the bullet "Five people who have not seen the game play
  a first life unaided. …" (line 244) add, indented under it:

  ```markdown
    How to run it: a fresh lineage, the window, and the player alone with it. Say nothing, answer
    nothing. Write down each question asked aloud and where it was asked, and at the end the
    answer to "what would you do differently next time?" word for word.
  ```

Done when: `scripts/check.sh` (whole) is green, the slice is marked done and committed.

## Out of scope

- A tutorial level, pop-ups, highlighted tiles, forced steps.
- Recording signs, the journal's sign list, understanding a phase (`understandings`).
- The one-armed man as a creature, or anyone to talk to at camp (`talking`, `settlers`).
- Phase turning; removing the phase selector (`phase-turning`).
- Key rebinding and an options screen (`options`); help reads whatever the table holds.
- Camp's places as data (`camp-places`). "The camp is his" is carried by his words alone.
- The final words. The drafts are the owner's to rewrite.

## Connections

Exempt: extends dives and legibility, and builds no system of its own. Its mechanisms: a hint
fires from the systems' own decision points (`hint::fire`); the fixed first dive is read by
`phase::refusal` and the camp's entrances; seen hints ride the lineage's `Record`.

## Relations
- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[bible]]
- builds_on [[legibility]]
- builds_on [[legacy]]
- builds_on [[dives]]
- builds_on [[0026-legacy]]
- relates_to [[roadmap]]
- relates_to [[depth]]

## Follow-ups from slices 1–3

- "First item worth banking" was read as the first pickup of an item with `Material` (`command::pick_up`); the owner has not confirmed it.
- Help opens only in play; the title menu's hint says "? help once playing". Help on the title menu itself is unbuilt.

## Follow-ups from slices 7, 8 and 7b

- `vault.rs` `walkable` counts a closed `Tile::Door` as walkable.
- First-dive placement has no fallback when no site fits a `FIRST_DIVE` vault; none missed in 50
  seeds.
- The bench's "One cave ape, adjacent" measures a fair fight only; going round is unmeasured.

## Follow-ups from slice 4

- The fix refuses in `command::reject_input` (`dive::fixed_entrance_refusal`) and `phase::refusal`, not in a handler on `Attempt<Descend>`/`Attempt<WaitForPhase>`: neither verb has an Attempt handler, and both already refuse there. The reasons are data (`sky_holds`, `way_shut`), as decided. Accepted.
- `way_shut` in `data/reasons.ron` says "west"; it is wrong if `first_dive.dungeon` names another entrance. It is owner text, so it stays.
- Slice 4 updated no game docs: the GDD's "The first dive" and `game/CLAUDE.md` (camp, phase) need the as-built fix (`first_dive_fixed`, `GameState::lift_first_dive` for the bench). Slice 5 writes to that GDD section and takes this.
