---
permalink: roguelike/plans/intents
title: intents
type: plan
status: done
open_slices: 0
---

# Plan: intents — every hostile in sight shows what it will do next
Summary: Each hostile in view has an intent, the game's forecast of its next action, shown as words in the side panel and the Look box and as marked tiles on the map for shots, spells and techniques.
Read first: `docs/gdd.md` (Fights: Telegraphs, Intents), `game/CLAUDE.md` (ai.rs, lore.rs, view), `gui/CLAUDE.md`, ADR 0013, ADR 0014, ADR 0015.

## Goal

Today a player learns what a hostile does by being hit by it. Only the brute's wind-up is shown.
Done, every hostile in view states its next action before the player commits a turn: the archer's
line of fire is on the map, the shaman's bolt has its tile, a goblin about to shove says so, and
one that has not noticed the player says that too. The player reads the floor and chooses, which
is what the openings and weapon shapes of `turn-feel` need to be worth anything.

## Decisions

- [decision] **An intent is a forecast, not a promise.** It is what the hostile would do if it acted now, with the world as it stands: the answer of `ai::decide`, read early. The player's move may change it, and that is the point of showing it. Why not a promise (the action chosen a turn early and held): it would give every hostile action a wind-up, change every seeded fight and weaken archers and shamans by rule; that is a redesign of fights, and the brute's telegraph stays the one promised blow. An archer that draws for a turn before loosing is a later plan's call, the owner's.
- [decision] **Computed, never stored.** `ai::intent(&GameState, Entity)` beside `decide`, sharing its branches so the two cannot drift. No component, no save change, no rng draw (a spell's placement reads a clone of its stream, as `decide` does today).
- [decision] **Shown for hostiles the player sees**, nearest first, ties by `SpawnSeq`. Nothing out of view has an intent on screen; `sound` reports what is out of sight. Summons and allies show none.
- [decision] **The kinds**, each with the words a player reads (the bible's voice: plain, flat, no exclamation mark). `{target}` is "you" or the creature's name with its article.
  - asleep: "asleep"
  - has not perceived any enemy and remembers none: "has not seen you"
  - walking a round: "on its round"
  - heading for where it last saw an enemy: "searching"
  - closing in: "closing"
  - backing off because shaken: "fleeing"; backing off to keep range: "backing off"
  - a bump on an adjacent enemy: "strikes {target}"
  - a technique: "{technique's verb phrase} {target}", built from the technique's name:
    "shoves {target}", "shoots {target}" for a loosed one; if no phrase exists for a
    technique, "{Name}: {target}"
  - a spell: "casts {spell} at {target}"
  - winding up: "winding up {technique}"
  - otherwise: "waiting"
- [decision] **Three places show it.**
  1. A side-panel box, "In sight": one row per hostile in view, name then intent, at most six
     rows, then "and {n} more". Empty when no hostile is in view (the box is not drawn).
  2. The Look box: one line, "Next: {intent}.", from `lore::inspect`, which stays the one place
     deciding what looking reveals. No lore level gates it.
  3. The map: the tiles a forecast shot, spell or technique would strike get a background tint,
     dimmer than the telegraph's and a different hue, so a promised blow still stands out. A
     shot marks its line of flight. A plain bump and a move mark nothing.
- [decision] **The tint is a cell style from `game`'s render**, like the telegraph's, so every frontend gets it and `gui` adds no rule.
- [decision] **No warning before stepping into a tinted tile.** The warning stays for telegraphed tiles: a forecast moves with the player, a telegraph does not.
- [decision] **The bot does not read intents.** The bench's builds play as before; whether reading intents wins fights is the owner's play to judge in this edition.
- [decision] **Truth is tested as a property**: for a lone hostile and a player who waits, the intent's kind and target match the command the hostile then issues; and computing intents leaves the state and every rng stream unchanged.

## Slices

### 1. The intent — done (ADR 0030)

- Add `ai::intent(state, actor)` returning a plain view type (`Intent`: a kind, the target's
  name or "you", the technique's or spell's name where there is one, and the tiles it would
  strike). No hecs type, `Command` or `Entity` crosses the seam.
- Share the branch order with `ai::decide`: restructure so both read one function that picks the
  branch, and `decide` turns it into a `Command`. If sharing fights the borrow checker, stop and
  report rather than copying the branches.
- For the tiles, use what the action itself uses: `technique::footprint`, `spell::footprint`,
  and the flight of a loosed shot.
- Add `intents(state)`: the intents of the hostiles the player sees, ordered as Decisions say,
  each with the creature's name and position. Re-export from `lib.rs`.
- Test each kind on an inline scene: asleep, unseen player, a roamer, a searcher, closing,
  fleeing, backing off, a bump, a shove, a loosed shot with its line, a spell with its tiles,
  a wind-up.
- Add the two properties (Decisions, Truth) to `properties.rs` over generated play.
- Add the glossary entry's code name if it differs from this plan's.
- Write the ADR: intents are forecasts computed from `decide`'s branches, never stored; the
  telegraph is the one promise.

Done when: the tests and properties pass, `scripts/check.sh` is green, the slice is marked done
(naming the ADR) and committed.

### 2. On the map — done

- In `game`'s render (where the telegraph background is set), tint the tiles of each visible
  hostile's intent that the player sees, with a new named colour. A telegraphed tile keeps the
  telegraph's colour.
- If a tile is both lit by a light source and tinted, follow what the telegraph does there.
- Test: an archer with a clear line tints the line and not the tiles past its target; a goblin
  about to bump tints nothing; a telegraphed tile is not overdrawn; a hostile out of view tints
  nothing.
- Add a shot of a floor with an archer's line and a shaman's tile to `gui`'s shots, cropped to
  the map; run `scripts/shots.sh --check`, read the diff image of any other shot that fails, and
  `--update` only where the tint is the one difference.
- If the fixtures hold no archer or shaman blueprint the shot can use, build the scene from what
  they hold; do not refresh `fixtures/data/`.

Done when: the tests pass, `scripts/shots.sh --check` passes with the new reference committed,
`scripts/check.sh` is green, the slice is marked done and committed.

### 3. In words — done

- In `lore::inspect`, add the intent to a hostile's inspection; in `front/src/text.rs`, build
  the Look box line "Next: {intent}." and each kind's words (Decisions, The kinds).
- For a technique's verb phrase, use what the log already says when the technique is performed,
  if `grammar` can give it; if it cannot, use the fallback form and list the techniques that
  got it under `Open:` in the agent report.
- In `front`, build the "In sight" rows from `game::intents`; in `gui/src/panels.rs`, draw the
  box under "Looking at" in the panel's existing style.
- Test in `front`: a session with a hostile in view has its row; none in view, no box; seven in
  view give six rows and "and 1 more"; the Look line is present for a hostile and absent for an
  item.
- Add the rows' and the line's words to `docs/words.md` under a table for this plan.
- Add a shot of the side panel with the box; run `scripts/shots.sh --check` and update the
  references the box moves.
- Update `docs/gdd.md` (Fights, Intents): the `Now:` line. Update `README.md` where it lists
  what the screen shows. In `docs/roadmap.md` mark `intents` built and move Next on.
- Run `scripts/plans.sh --sync`.

Done when: the tests pass, `scripts/shots.sh --check` passes, `scripts/check.sh` is green, the
slice is marked done and committed.

## Out of scope

- Promised actions: a draw before a shot, a wind-up on any technique but the brute's.
- Intents for creatures out of view, for summons and for allies.
- A preview of the player's own bump and its weapon shape (`look` owns what the page shows).
- The bot reading intents, and any bench measure of them.
- Marks on a hostile's own glyph, arrows, icons and animation (`look`, `motion`).
- New hostiles or new hostile actions.

## Connections

Exempt: extends ai; shows what `ai::decide` would choose and changes no rule. Its mechanisms: the intent reads the
branch `ai::decide` takes, its tiles come from `technique::footprint` and `spell::footprint`, `lore::inspect`
carries it to the Look box, and the render tints its tiles beside the telegraph's.

## Relations

- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[roadmap]]
- builds_on [[0013-ranged-attacks]]
- relates_to [[fights]]
- relates_to [[fights-2]]
- relates_to [[legibility]]
- relates_to [[turn-feel]]
