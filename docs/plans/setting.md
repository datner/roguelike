---
permalink: roguelike/plans/setting
title: setting
type: note
status: done
open_slices: 0
---

# Plan: setting — the bible's blocking questions settled, and one floor's words in its voice
Summary: The bible's proposals ruled on, the game named Those Who Came, and every line a player reads on one Caves floor in the Stillness passed through the voice, with a word list the owner corrects.
Read first: `docs/bible.md` (How the game's text sounds, Names), `docs/gdd.md` (Rules every system shares).

## Goal

The floor of edition 0.0 reads as one place told by one voice: plain, short, concrete, flat. A
player goes from the title to a death on a Caves floor in the Stillness and reads no line that
breaks the bible's voice, no name that breaks its naming, and the game's own name on the title.

The words go in as drafts. `docs/words.md`, the **word list**, shows each changed line before and
after, so the owner corrects words in one file and never hunts through source.

## Decisions

- [decision] **The owner's rulings (2026-11-16).** Taken up: the name _Those Who Came_; the voice as written; "says what a thing does, never what it is"; goblins as the oldest visitors; beasts; natives; the restless dead; the line; the one-armed wanderer; the bottom; and every GDD proposal (casting and shooting as a direction, unfinished). Turned down: the Castle's first wrong detail; a second is proposed, and it does not touch this floor.
- [decision] **The floor is the Caves in the Stillness, title to death.** Its creatures are the goblins and the rat; no native and no restless dead appear, so no text here rests on an unruled line. This was a restriction to limit content editing, not law: it did not stop the goblin shaman or brute, and it binds nothing new (the owner, 2026-11-28; `first-hour` slice 7b).
- [decision] **A line that passes the voice is kept as it is.**
- [why] A line that passes the voice is kept as it is: about 200 log lines exist and most are already plain; tests pin many; a change that fixes nothing is noise in the word list.
- [decision] **Folk names take "the" and a capital** (bible, The game's own voice): the Caves, the Castle, the Stillness, the Embers, the Rime, the Tempest, the Mire. Every phase and both dungeons get the capital, since it is one rule; only the Caves' and the Stillness' other words are rewritten.
- [decision] **No goblin line says what goblins believe or call the place**: both are Undecided.
- [decision] **No new mechanism.** No description field on blueprints, no terrain look text, no central text module. The pass changes strings where they stand.
- [why] No new mechanism: 0.0 is one floor; `first-hour` adds the help and hints, `look` the page's ornament.
- [decision] **Menus and labels are the plainest noun, and never a question** (bible, By kind of text): the choosers lose their "what?".
- [decision] **The death chain is sentences**, as the bible's Death row: "Killed by the goblin's blow (5). Outnumbered by 2. No rest left. The Caves, floor 3."
- [decision] **Fixtures stay frozen.** `data/` words change; `fixtures/data/` does not, as the data's format does not change. Shots change only through `front` and `gui` words.
- [decision] **Who writes.** Slices 2 and 3 carry exact words, written in this plan. Slice 4's lines are chosen by the agent under the checklist below and reviewed in the word list.

**The checklist.** A line a player reads fails, and is rewritten, if it has any of:

- [decision] An exclamation mark, a question put to the player, or "you feel".
- [decision] A word from: slain, slay, loot, boss, okay, hero, anew, behold, naught, or any coined word.
- [decision] More than one adjective on a noun, or an adverb of feeling.
- [decision] The place as the subject of a verb of feeling or wanting (hungers, watches, waits, wants).
- [decision] An explanation of what a phase, a dungeon or a creature is.
- [decision] A sentence over fifteen words where two short ones would do.
- [decision] A folk name without its capital, or a rule stated loosely where a number exists.

- [decision] What happens to the player is second person, present. Numbers stay exact.

## Slices

### 1. The rulings — done

The marks struck in `docs/bible.md` and `docs/gdd.md`, the name at the bible's head, the two open
lines listed under the bible's Undecided (a2dbe08).

### 2. Names and the data's lines — done

- Create `docs/words.md`: a title, one sentence saying what it is (this plan's Goal, second
  paragraph), and a table per slice with columns `Where`, `Before`, `After`. Add this slice's rows
  as you go.
- In `data/dungeons/Caves.ron` set `name: "the Caves"` and
  `arrival: "Stone and standing water. Goblins live here."`.
- In `data/dungeons/Castle.ron` capitalise the name the same way ("the Castle"); leave its
  arrival.
- In `data/phases.ron` capitalise each phase's `name` ("the Stillness", "the Embers", "the Rime",
  "the Tempest", "the Mire") and set the Stillness' `wait` to
  `"You wait. The air below goes still."`.
- If a phase's or dungeon's `name` is also a key that other data or code matches on, change every
  reference with it, and leave `fixtures/data/` alone.
  Why: fixtures are frozen (Decisions); a key that no longer matches is a silent no-spawn.
- If the code capitalising a name for the screen (the "The caves, floor 2 of 9 (the stillness)"
  line) now gives a wrong result, fix it there and test it.
- In `data/camp.ron` set `arrival` to
  `"You are at camp. Two ways lead down: the Caves to the east, the Castle to the west."`.
- In `data/origins.ron` set the Duelist's `summary` to
  `"Trained with the rapier, the off hand kept free. Already fences."` and the Hedge mage's to
  `"Taught themself a little fire and a little else. Three spells and a torch."`. Leave the
  Wanderer and the Pit fighter.
- Run the checklist over every `Name(..)` and `Note(..)` of the blueprints that reach this floor
  (Caves.ron's spawn tables, their drops and kit, the random finds, the origins' kits) and over
  `data/properties.ron`'s notes and `data/legacy.ron`'s gap names. Change only what fails.
- If the player's blueprint name "player" can reach a screen or a log line, do not rename it:
  name the place in the agent report under `Open:`.
- Run `cargo balance --check`; no number should move.

Done when: the words above are in `data/`, `docs/words.md` lists each change, `scripts/check.sh` is
green, the slice is marked done and committed.

### 3. The screens — done

- Add rows to `docs/words.md` under a table for this slice as you go.
- Set the title screen's title and the window title to `Those Who Came` (`front/src/menu.rs`,
  `gui/src/main.rs`).
- Replace "{name} still lives: continue them, or delete them to start anew." with
  "{name} is still alive. Continue, or delete them to start again."
- Replace "Its save cannot be recovered." with "This cannot be undone."
- Replace "Welcome back, {character}." with "{character} goes on."
- Make the death chain sentences (Decisions): each part capitalised and ended with a full stop,
  "No rest left." when the rest left is zero, the place last as "The Caves, floor 3."
- Set the death status line to "You are dead. {chain} Any key: title." and the death window's last
  line to "The camp will be ruins when the next one comes."
- Rename the choosers in `gui/src/modes.rs`: "Throw", "Cast", "Perform", "Wait for", "Make".
- Run the checklist over every other string a player reads in `front/src` (menu, title, session,
  text, overlay, targeting, crafting) and `gui/src` (panels, modes, fx). Change only what fails.
  Leave error text for broken save files, and key hints.
- Update the tests that pin a changed string.
- Run `scripts/shots.sh --check`; for each shot that fails, read the diff image, and if only the
  changed words differ, `--update` it.

Done when: the words above are on the screens, `docs/words.md` lists each change, `scripts/check.sh`
is green, `scripts/shots.sh --check` passes, the slice is marked done and committed with the
updated references.

### 4. The log — done

- List every log line `game` can produce on this floor: each `log.push` and each
  `Subject::sentence` call in `game/src`, leaving out lines only a spell school, a phase native,
  the Castle or crafting at camp can produce.
- Run the checklist over each. Change only what fails, and add a row to `docs/words.md` for each
  change. Close the table with one line giving how many lines were read and how many kept.
- Replace the shout's exclamation mark in `game/src/sleep.rs` with the plain sentence, and "The
  rune bursts!" with "The rune bursts."
- If a line names the dungeon or a phase in lower case from a literal, give it the capital.
- If a line fails only because `grammar::Subject` builds it wrongly (an article, a verb form), fix
  `grammar.rs` once and test it there.
  Why: one fix at the source, not one per call site (docs/memory, Fix the need for batch edits).
- Update the tests that pin a changed line.

Done when: no line in the list fails the checklist, `docs/words.md` has the rows and the count,
`scripts/check.sh` is green, the slice is marked done and committed.

### 5. Proof — done

- Drive a `front::Session` in a test from a new character through arrival on a Caves floor to a
  death, collect every log line and status line shown, and assert none contains "!" or "?" and
  that the place is named "the Caves" and the phase "the Stillness".
  Why: a property over real play catches the line the lists missed, and pins no wording.
- If the test finds a failing line, fix the line and add its row to `docs/words.md`.
- Update `README.md` where it names the game or quotes a changed word.
- In `docs/roadmap.md` mark the name as picked (the row "A name") and `setting` as built.
- Add to the head of `docs/words.md` how the owner corrects it: edit the `After` cell, and an agent
  applies the difference.

Done when: the test passes, `scripts/check.sh` is green, the slice is marked done and committed.

## Out of scope

- Descriptions or look text for creatures, things and terrain (a new field; a later plan).
- The other phases' and the Castle's words, beyond the capital.
- The help screen, hints and the wanderer's lines (`first-hour`).
- The title's and death screen's ceremony and ornament (`look`).
- Any text on the restless dead.
- Refreshing `fixtures/data/`.
- A central text module or a translation layer.

## Connections

Exempt: words only; builds no game system.

## Relations

- part_of [[Plans]]
- builds_on [[bible]]
- builds_on [[gdd]]
- relates_to [[roadmap]]
- relates_to [[first-hour]]
