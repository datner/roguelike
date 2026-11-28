---
title: first-hour
type: note
permalink: roguelike/plans/first-hour
status: open
open_slices: 2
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

- **Order.** This is plan 8 of edition 0.1. Slices 1 to 5 need nothing unbuilt and may land
  early; slice 6 waits on the `vaults` plan and slice 7 closes the plan after it.
- **The world guides, never a window.** The one new window is help, opened by the player.
  Everything else is a log line or the status line. No pop-up, no arrow, no forced step.
- **Help is generated from the bindings.** The gui's key table is the one source; the help screen
  lists it by mode. Why: a hand-written key list goes stale the first time a key moves.
- **The status line names the keys that matter now**, three or four, by mode and by what is true
  (stairs underfoot, an item underfoot, a hostile in view, at camp). `front` names actions;
  the frontend turns each into its key's label, so `front` still binds no key (invariant 1).
- **A hint** is a log line shown once, when the thing it explains first happens. Hints are data
  (`data/hints.ron`: a key, a trigger, the text); triggers are a closed list in code. Text follows
  the bible: it says what a thing does, in the world's voice, and never names a key. Keys are the
  status line's job.
- **Once per lineage.** A character's seen hints are saved with the character and written into
  their `Record` by name; a new character starts with every hint an earlier life saw. Why: a
  player's second life is not a first hour, and a name-only list fits ADR 0026.
- **The first dive is fixed by data.** `data/camp.ron` gains `first_dive: (phase, dungeon)`. For
  a lineage's first character, until they first come home, no other phase can be waited for and no
  other dungeon entered. Deleting the field lifts it (the owner's playtests; the phase selector
  itself stays, per the GDD). A refusal is a line about the world ("The way west is drifted
  shut."), never about rules. `Descend` and `WaitForPhase` are verbs (ADR 0037), so the fix
  refuses their Attempt with a reason from `data/reasons.ron`, never a string in code or a line
  in `camp.ron`.
- **`?` opens help; the log's why moves to `/`.** `?` has been the why since legibility. Why:
  `?` is where a newcomer looks for help in every roguelike, and the first hour is for
  newcomers; a player who knows the why learns its key from help.
- **"A lineage's first character"** is a game started with no records
  (`GameState::new_in_lineage` with an empty slice). No new flag in the lineage file.
- **The man who is leaving is "the one-armed man"** in plans, code and data. Why: Wanderer is an
  origin, and the glossary allows one meaning a word. His lines stay hearsay: one true and
  useful, one wrong, one about a thing below that did not fit.
- **His lines are drafts.** The slice writes them to the bible's rules and marks them
  `// [Claude] draft` in the data; the owner rewrites them (roadmap, "Who writes the game's
  words").
- **His lines are authored, not told.** `telling` builds what a person says from recorded
  facts and never states a falsehood; a first character has no records, and one of his lines
  is wrong on purpose. So they are fixed lines in data, outside `telling`, and the only ones.
- **What he left below is two vaults**, placed only on a lineage's first dive, on the first
  stretch (above the first way-landing): the place he lost the arm, and the thing that did not
  fit. Later lives roll that stretch like any other.
- **The first sign is a thing to look at.** The vault places it and the look cursor describes
  it. Recording signs and understanding phases belong to `understandings`; this plan stores
  nothing about it.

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

### 6. What he left below — open (development)

- If the `vaults` plan is not done, stop and report `blocked: vaults`.
- Add the two vaults `vault::FIRST_DIVE` names, `data/vaults/LostArm.ron` and
  `data/vaults/FirstSign.ron`: `layout`, `things` and `site` only. The code places each once
  above the first way-landing, on the first dive only (`vaults`, Decisions).
- The first, `LostArm`, `site: Aside`: where he lost the arm. What took it is still there, above par for its
  depth, with a way round; what he dropped lies beside it; his rope (`|`, `Tile::Rope`, which
  climbs home) hangs in it, reached by the way round, so a careful first life can climb home. Build what
  took it from an existing creature's blueprint by inheritance.
- The second, `FirstSign`: the thing that did not fit, the first sign. One placed thing with a `Name` and a
  look description that states what is seen and draws no conclusion (GDD, Signs), with
  `site: OnTheWay` so every first dive passes it.
- Add the hint trigger "the first sign seen" and its line.
- Add a bench scenario for what took the arm: naive loses, going round costs nothing.
- Test over many seeds: on a first character's first dive both vaults are placed above the first
  way-landing and the stairs are reachable without entering the first; on any other dive
  neither is placed.

Done when: the tests above pass, `cargo balance` is run and `bench/report.*` committed,
`scripts/check.sh` is green, the slice is marked done and committed.

### 7. Proof — open (development)

- Add a `front::Session` test that plays a scripted first life on the fixtures: the first
  arrival lines, a refused entrance, the dive, each hint met at most once, home, both ways open.
- Add a `first-hour` shot set: camp on arrival, the help screen, a hint in the log.
- Update the README's Controls (help, the status line's keys) and Structure (`hint.rs`,
  `data/hints.ron`).
- Add to `docs/roadmap.md`'s 0.1 gate notes how to run the unaided first-life playtest: what to
  say (nothing), what to write down (each question asked aloud, the answer to "what would you do
  differently?").

Done when: the test passes, the shots are committed, README is updated, `scripts/check.sh` is
green, the slice is marked done, the plan's status is done, and it is committed.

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

- `fixtures/data/hints.ron` is `[]`, not a copy of `data/hints.ron`: with real hints, two `front` flow tests and the shots read a hint as the last log line. The next `scripts/fixtures.sh` run overwrites it. Fix before then: let those tests tolerate a hint line (as `game`'s `testkit::last_log` now does), then copy the real hints and re-run the shots.
- "First item worth banking" was read as the first pickup of an item with `Material` (`command::pick_up`); the owner has not confirmed it.
- Help opens only in play; the title menu's hint says "? help once playing". Help on the title menu itself is unbuilt.

## Follow-ups from slice 4

- The fix refuses in `command::reject_input` (`dive::fixed_entrance_refusal`) and `phase::refusal`, not in a handler on `Attempt<Descend>`/`Attempt<WaitForPhase>`: neither verb has an Attempt handler, and both already refuse there. The reasons are data (`sky_holds`, `way_shut`), as decided. Accepted.
- `way_shut` in `data/reasons.ron` says "west"; it is wrong if `first_dive.dungeon` names another entrance. It is owner text, so it stays.
- Slice 4 updated no game docs: the GDD's "The first dive" and `game/CLAUDE.md` (camp, phase) need the as-built fix (`first_dive_fixed`, `GameState::lift_first_dive` for the bench). Slice 5 writes to that GDD section and takes this.
