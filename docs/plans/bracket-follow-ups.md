---
permalink: roguelike/plans/bracket-follow-ups
title: bracket-follow-ups
type: note
status: done
open_slices: 0
---

# Plan: bracket follow-ups — holders, technique reasons, a loud damage-type scope

Summary: A handler knows the holder of the part it runs for, every way a technique can be refused is a reason from `data/reasons.ron` given by `Attempt<Perform>`, and reading or writing a damage type outside a content scope is an error instead of a silent fallback to the game's own seven.
Read first: ADR 0037 (Refusal and reasons, Order and ownership), `docs/events.md`, ADR 0012, ADR 0024, `game/CLAUDE.md` (event.rs, action.rs, technique.rs, spell.rs, damage_type.rs), `scripts/plans.sh modular-resolution "out of scope"` (where these came from).

## Goal

Close the three follow-ups `modular-resolution` left. A real hazard or shield needs to know which
entity holds it, so it can land in content without the test workarounds. Technique refusals should
be data, the way casts' already are, so a preview, the list and the log all word them from one
place. And no serializer should quietly depend on a table nobody set.

## Decisions

- [decision] **The holder is a `Ctx` field.** `Ctx.holder: Entity` is the entity whose part the running handler belongs to. `EventRegistry::fire` sets it before each call. The handler signature `(ctx, &C, ev)` stays as it is: changing it would touch all 51 registrations, and only a few handlers need the holder. Code that builds a `Ctx` outside `fire` sets `Entity::DANGLING`, and `fire` always overwrites it.
- [decision] **A reason's words may have slots.** A `says` can name `{with}` and `{need}`, and nothing else. `reason::check` refuses any other `{…}` at load. `{with}` is the name of the thing the action is done with (a technique or a spell, from `How.with`). `{need}` is the words for the technique's first unmet need. The caller that words the refusal fills both. `Why` stays `{ by, reason }` and carries no payload: the need is worded again from the same world the Attempt read, so it matches.
- [decision] **Casts and techniques share the readiness reasons.** `not_ready` becomes "Your {with} is not ready.", and a cast's preview fills `{with}` as well. `out_of_reach` becomes "That is out of reach." Today it only words a strike's refusal, which nobody logs.
- [decision] **The technique reasons** (name: says). Every one goes on reason.rs's `OWN` list, in `data/reasons.ron` and in `fixtures/data/reasons.ron`:
  - `unknown`: "You don't know that technique."
  - `unarmed`: "You have nothing to strike with."
  - `unmet`: "Your {with} needs {need}." The need's words keep today's forms: the wielded skills
    joined by "and", a skill and its level ("Dagger 3"), a body part's noun ("feet"), or "you to
    follow" plus the style.
  - `out_of_step`: "Your {with} only follows the step before it."
  - `no_stamina`: "Not enough stamina." This also replaces "You have no stamina for that."
  - `nowhere`: "You can't act from nowhere."
  - `at_self`: "You can't aim at yourself."
  - `not_in_line`: "Only in a straight line."
  - `unseen`: "You can't see that spot."
  - `in_the_way`: "Something is in the way."
  - `no_enemy`: "No enemy in reach." This one reason replaces three messages: "There is no enemy
    there.", "There is no enemy in line." and "No enemy in reach."
  - `no_room_behind`: "There is no room behind you." (`no_room` is already the summons'.)
- [decision] **`Perform` refuses through its own Attempt.** `Perform::unreachable` (the verb's own refusal, as `Strike`'s is) returns the first reason from readiness, then from the footprint.
  - The refused-input path in `command.rs` words `action::preview`'s refusal, as a cast's does.
  - `TechniqueView.blocked` is that refusal, worded.
  - AI and aim keep calling `ready`/`footprint`, which now return `Result<_, ReasonId>`. Aim words
    the reason where it shows one.
  - Departure (slice 3): `inspect`/`ready` return `technique::Refusal`, not a bare `ReasonId`:
    `Reason { reason, need }` keeps the unmet need's index, and `Shot(String)` carries
    `ranged::ready_fire`'s words until `ranged` has reasons (out of scope). `footprint`, `loosed`
    and `fired` return `Refusal` too. `Perform::unreachable` gives a `Reason`'s reason, and
    `not_ready` for a `Shot`. The refused input decides from `action::preview` whether it is
    refused, then words it from `ready`/`footprint` again with `Refusal::words`: the same world,
    so the same refusal, and the shot keeps its own words.
- [decision] **Damage types keep the scoped table, made loud.** The follow-up asked to move them to `resolved` components. That would mean a name twin and a `CustomSaved` arm for each of seven plain components (`Armor`, `Natural`, `Throwable`, `SpellDamage`, `Blast`, `Projectile`, `Weapon`), the repeated edit the [[Fix the need for batch edits]] note warns against. The real hazard is the silent fallback: a serializer outside a scope works for the seven and breaks only once content adds an eighth. So `damage_type::with` stops falling back, and reading or writing a damage type outside `scoped` is a serde error. Code that names an id (`DamageTypeId::BLUNT`) still needs no table.
- [decision] **`Wake` becomes a verb.** It ends `Dozing`, which is a fact in the world, so a part ("sleeps like the dead") must be able to refuse it. The other commands that change only a creature's mind (`Notice`, `Break`, `Stand`, `Rally`, `Chased`, `Steady`, `SetRoute`, `FindItems`) stay bookkeeping (ADR 0037). `Wake`'s actor is the sleeper, it acts on itself (reach `Own`), it costs nothing, and its Do is `sleep::wake`. `harmed` stays a field of the verb.
- [decision] No save format change: reasons and `Ctx` are never saved, and damage types are written as before. No `SAVE_VERSION` bump, and no numbers move, so no bench run.

## Slices

### 1. A handler's holder — done (development)

- Add `holder: Entity` to `Ctx` (event.rs) and set it in `fire` and the traced fire before each
  handler call. Set `Entity::DANGLING` where code builds a `Ctx` outside them.
  Why: see Decisions; never change the `on` handler signature.
- In testkit.rs's lava case, make `Lava` a unit marker and strike from `ctx.holder`.
- In the shield case, make the Done handler act only on a refusal whose `why.by` is
  `ctx.holder`. Keep the Attempt's `latest_exit` read: it is what makes the shield refuse once a
  volley.
- Add a test in event.rs: a part attached to a creature hears its own holder (the attached item),
  not the creature.
- Update `docs/events.md` (what a handler gets, Worked cases' lava and shield), the `event.rs`
  rule in `game/CLAUDE.md`.

Done when: the lava, shield and new holder tests pass, no test part stores its own `Entity`,
`scripts/check.sh --changed` is green, and the slice is marked done and committed.

### 2. Reason slots — done (development)

- In reason.rs, add `Reasons::words(id, with: &str, need: &str) -> String`, which fills `{with}`
  and `{need}` in `says`. Make `check` refuse a `says` naming any other `{…}`, and test both.
- Reword `not_ready` and `out_of_reach` as Decisions give in `OWN`, `data/reasons.ron` and
  `fixtures/data/reasons.ron`. Update the header comment in both files to say what the slots are.
- In spell.rs's `inspect_cast`, word the refusal with `words`, filling `{with}` with the spell's
  name. Update the spell tests that read "It is not ready.".
- Update `docs/events.md` (refusal and reasons) and the reason/spell rules in `game/CLAUDE.md`.

Done when: a reason with an unknown slot fails to load, a recharging spell's preview reads "Your
<spell> is not ready.", `scripts/check.sh --changed` is green, and the slice is marked done and
committed.

### 3. A technique's readiness as reasons — done (development)

- Add the reasons `unknown`, `unarmed`, `unmet`, `out_of_step` and `no_stamina` to `OWN` and to
  both reasons files, worded as Decisions give.
- Make `unmet` in technique.rs return the reason instead of a message, and for an unmet need the
  need's index in `requires`. Add `need_words(state, technique, index)`, which words that need in
  the forms Decisions give.
  Why: `Why` carries no payload; the need is worded again from the world.
- Make `inspect`, `ready` and `check_perform` return `ReasonId` errors. Word them through
  `Reasons::words` wherever a message is shown (the refused input, `TechniqueView.blocked`).
- Keep the readiness test messages as they are. Change only "You have no stamina for that.",
  which becomes "Not enough stamina.".

Done when: every readiness test in technique.rs passes with its message, technique.rs builds no
readiness message with `format!` or `to_string()`, `scripts/check.sh --changed` is green, and the
slice is marked done and committed.

### 4. Aiming reasons, and Perform refuses in its Attempt — done (development)

- Add the reasons `nowhere`, `at_self`, `not_in_line`, `unseen`, `in_the_way`, `no_enemy` and
  `no_room_behind` to `OWN` and to both reasons files.
- Make `footprint`, `loosed` and `fired` in technique.rs return `ReasonId` errors. Use
  `out_of_reach` for "That is out of reach.".
- Implement `Perform::unreachable`: the first reason from `ready`, then from `footprint`.
- In command.rs, replace `check_perform` in the refused-input path with `action::preview` of the
  `Perform`, worded with `{with}` and `{need}` filled. Delete `check_perform` once nothing calls it.
- Adapt `aim.rs` and `ai.rs` to the `ReasonId` errors. Aim words a reason where it shows one.
- Update the aiming tests' messages where Decisions merge them into `no_enemy`.
- Add a test: a `Perform` at a tile out of reach ends `Refused` with `out_of_reach`, and its Do
  never ran.
- Update `docs/events.md` (Perform's refusals) and the technique.rs rule in `game/CLAUDE.md`.

Done when: no technique refusal anywhere is a `String` (`rg 'Result<.*, String>'
game/src/technique.rs` finds none), the tests pass, `scripts/check.sh --changed` is green, and
the slice is marked done and committed.

### 4b. Wake as a verb — done (development)

- Make `Wake` a plain verb in verbs.rs (the `plain!` macro), as Decisions give. Move its
  `apply_unbracketed` arm out.
- Add a test: a test part refusing `Attempt<Wake>` keeps a harmed sleeper `Dozing`, and `Wake`
  ends `Refused` with that part's reason.
- Keep the sleep tests passing unchanged.
- Remove "`Wake` still runs here until…" from `docs/events.md` and the `Wake` line from ADR
  0037's bookkeeping note, and name `Wake` among the plain verbs in `game/CLAUDE.md`.

Done when: `Wake` is bracketed, the new test passes, `scripts/check.sh --changed` is green, and
the slice is marked done and committed.

### 5. A loud damage-type scope — done (development)

- In damage_type.rs, make `with` return an error when no table is scoped, so `Serialize` and
  `Deserialize` of `DamageTypeId`, `DamageTypes` and `Armor` fail with "a damage type read
  outside a content scope".
- If a test (de)serializes damage types outside a scope, wrap it in `scoped` with the table it
  means (`DamageTypeTable::default()` for the seven). If code outside the test modules does,
  scope it with the state's `blueprints.damage_types()`. Check `front/` and `bench/` with rg for
  `ron::` reads that hold damage types.
- Add a test: writing `Armor` outside a scope is an error, and inside one it round-trips.
- Rewrite the damage_type.rs module doc and the damage_type.rs rule in `game/CLAUDE.md` (no
  fallback).
- Run the whole `scripts/check.sh full`.

Done when: no fallback table is left in damage_type.rs, the new test passes, `scripts/check.sh
full` is green, the plan is marked done, and it is committed.

## Out of scope

- `Fire`/`Draw` refusals (`ranged::check_fire`, `ready_fire`) and "You don't know that spell."
  are still strings. They get the same treatment as techniques in a later plan.
- A refusal that carries a payload (`Why` with data). Slots are filled again from the world.
- Moving damage types to `resolved` components (see Decisions).
- Real hazards and shields in content. This plan only makes them possible.

## Connections

Exempt: finishes modular-resolution's rebuild of how actions resolve, and builds no game system;
no mechanism between systems changes.

## Relations

- part_of [[Plans]]
- builds_on [[0037-every-action-is-bracketed]]
- builds_on [[events]]
- builds_on [[0012-damage-types]]
- builds_on [[0024-techniques]]
- builds_on [[modular-resolution]]
- relates_to [[Fix the need for batch edits]]
