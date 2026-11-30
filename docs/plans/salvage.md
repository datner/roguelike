---
permalink: roguelike/plans/salvage
title: salvage
type: plan
status: done
open_slices: 0
---

# Plan: salvage — taking a thing apart, from the inventory, every time
Summary: Any carried item with a `Salvage` part can be taken apart from the inventory (`x`): it is used up, the materials its blueprint `returns` go into the pack every time, and its recipe is learned the first time, through a `Command::Salvage` of its own instead of riding on study.
Read first: `docs/plans/crafting.md` (Decisions: "Taking apart"; slice 6), `docs/gdd.md` (Crafting, What earns a place), `game/CLAUDE.md` (`training.rs`, `command.rs`, `view.rs`), `front/CLAUDE.md`, ADR 0002, ADR 0004, ADR 0017, the `add-command` and `add-ui` skills.

## Goal

The owner, in play: "Disassembly doesn't exist. You can't 'take apart' anything, even if it has the
`Salvage` tag on it." The rules exist: the crafting plan's slice 6 made taking apart part of study
(`training::study` calls `craft::salvage` on an item with a `Salvage` part). Nobody can reach them:

- `ItemView.lesson` is true only for `Lesson` or `Teaches`, so the inventory never offers `r` on a
  rusty knife or a crude bow, `OverlayInput::Study` is filtered out, and the hint says "Enter equip".
  Only `game` tests take a thing apart.
- Even reached, study is once per kind: a second crude bow says "nothing more to learn" and stays whole.
- Nothing tells the player an item can be taken apart, or what it would give.

The GDD's Crafting section has taking a thing apart as one of the places recipes come from, and its
materials are what every recipe consumes, so the parts already have a reader: the `Sapling` from a
crude bow is the shaft of an `Arrow`, a field recipe the wanderer knows from the start. This plan makes
the existing `Salvage` part do what its blueprint says, from the keyboard, as many times as the player
has things to take apart, and shows it. It builds no new crafting.

## Decisions

- [decision] **Taking apart is its own action, not study.** `PlayerAction::Salvage(ItemRef)` becomes `Command::Salvage { actor, item }`, applied by `craft::salvage`. `Salvage` leaves `training::study`'s list: study is a lesson, once per kind, and leaves the thing whole; taking apart uses up this one thing and works on every copy. This reverses crafting slice 6's "through study rather than a new action"; `game/CLAUDE.md`'s rule (a new way to *learn* from a studied thing is a part `study` reads) still holds, because taking apart is no longer a way to learn. An item with both a lesson and a `Salvage` part is studied and taken apart separately.
- [decision] **What it gives.** Every time: the item is gone (with anything it holds, as today) and each blueprint in `Salvage.returns` is spawned carried by the actor. The first time per recipe: `craft::learn` teaches `Salvage.recipe` (it already skips a known recipe). No XP, no skill check, no RNG.
- [why] Salvage gives the same every time: an XP or a roll would make taking apart every copy a slow, safe, rewarding loop (GDD, What earns a place, "Any option"); what it gives is materials, which a recipe then turns into an option, and materials already train Scavenging and the crafting skills where they are used.
- [decision] **One check**, `craft::salvageable(state, actor, item) -> Result<(), &'static str>`, shared by the applier's guard and `reject_input` (so a refusal logs its reason and costs no time, like a craft):
  - not carried by the actor (in the pack, not equipped): "You do not carry that." (the existing line
    in `time::submit`, which already finds the item among `view::carried`);
  - no `Salvage` part: "You cannot take that apart.";
  - `returns` is empty and the actor already knows `recipe`: "There is nothing worth keeping in it."
    Why: taking it apart would only destroy it; the rusty knife is the case today.
- [decision] **Anywhere, any time.** No workbench and no hostile check.
- [why] Salvage needs no workbench or hostile check: the GDD keeps trivial crafts for the dive, and taking apart is the most trivial one; its cost in turns is what makes it a choice in a fight.
- [decision] **Cost**: `cost::SALVAGE = 3 * STANDARD`.
- [why] Salvage's cost is shorter than study's five (nothing is read), long enough that nobody does it next to a goblin.
- [decision] **The log**: "You take the crude bow apart." (today's line), then, if it returned anything, one line naming every return with its article: "You keep a sapling." (several: "You keep a sapling and a flint."; build it with `grammar::Subject` for the actor, joining the returns with ", " and a last " and "), then today's "You learn to make …" line on the first time.
- [decision] **The view**: `ItemView` gets `salvage: bool` (the item has a `Salvage` part), its own field beside `lesson` (one concern per part: `lesson` stays "a lesson or a technique to study"). `facts` gains one line for a `Salvage` part: `take apart: sapling, how to make shortbow` (each return's `Name`, then the recipe as `craft::learn` words it, lowercased), or `take apart: how to make knife` with no returns. The GDD's "every find shows what it does" covers it.
- [decision] **The key is `x` in the inventory** (unbound there; `x` on the map is explore, a different mode). `OverlayInput::Salvage`, offered on a row whose `ItemView.salvage` is true; the game refuses the rest. The context menu (`Overlay::actions`) and the hint line list the same choices:
  - a salvageable thing that is not a lesson: `Equip`, `Take apart`, `Drop`; hint
    `Enter equip  x take apart  d drop  Tab equipment  Esc close`;
  - a lesson that is also salvageable: `Study`, `Take apart`, `Drop`; hint
    `r study  x take apart  d drop  Tab equipment  Esc close`;
  - ammo keeps its own arm first (no ammo has a `Salvage` part).
- [decision] **Content stays as it is**: the crude bow returns a sapling and teaches `ShortBow`, the rusty knife teaches `Knife` and returns nothing. More `Salvage` content is a taste call (Open questions).
- [decision] **No save change**: `Salvage`, `Recipes` and carried items are saved already, and the command keeps no state. No `SAVE_VERSION` bump.

## Slices

### 1. The take-apart command — done (development)

- Use the `add-command` skill. Add `PlayerAction::Salvage(ItemRef)` (input.rs, "Take a carried item
  apart"), `Command::Salvage { actor, item }` with both in `Command::participants`, its arm in
  `apply_commands` calling `craft::salvage`, and `cost::SALVAGE` (Decisions, Cost).
- In `time::submit`, find the item among `view::carried` as `PlayerAction::Study` does ("You do not
  carry that." otherwise) and submit `Command::Salvage`.
- Add `craft::salvageable` (Decisions, One check) and call it from `reject_input` (beside the
  `Command::Craft` arm) and at the top of `craft::salvage`, which returns without effect when it refuses.
- Change `craft::salvage` to log the returns line (Decisions, The log) after spawning them; keep its
  "take apart" line, `holding::unstow`, `despawn_with_holdings` and `learn`.
- Remove `Salvage` from `training::study` (the `salvage` flag, its place in the "nothing to learn"
  condition and the call at the end) and fix the doc comment on `entity::Salvage` ("Studying it does it").
- Add `salvage: bool` to `ItemView` (set in `ItemView::of`) and the `take apart: …` line to `view::facts`
  (Decisions, The view).
- Add `Act::Salvage(usize)` to `properties.rs` (a carried thing by index, salvageable or not, so
  refusals are exercised), mapped to `PlayerAction::Salvage`.
- Move the craft.rs test that takes a thing apart through `PlayerAction::Study` to
  `PlayerAction::Salvage`. Tests, with blueprints of the test's own or `testkit::data()`'s compared to
  what they list: a salvage item is gone, its returns are carried and its recipe known; a second copy
  of the same kind is taken apart too and returns again; refused with its line and no time spent: an
  item without `Salvage`, an equipped one, one with no returns whose recipe is known; study on an item
  with only `Salvage` finds nothing to learn and leaves it whole; `ItemView.salvage` and the fact line.

Done when: the tests above pass, `scripts/check.sh --changed` is green, then `scripts/check.sh nudge`
(the slice adds tests that read content), the slice is marked done here and committed.

### 2. Taking apart from the keyboard — done (development)

- Use the `add-ui` skill. Add `OverlayInput::Salvage`; in `Overlay::handle_inventory` it acts with
  `PlayerAction::Salvage` on the selected row when its `salvage` is true, and does nothing otherwise.
- Bind `x` to it in `gui/src/input.rs`'s overlay keys.
- Give `Overlay::actions` and the inventory hint in `Overlay::view` the arms in Decisions, The key.
- In `front/src/session.rs` tests, drive a `Session`: give a crude bow with `game::testing::give`, open
  the inventory (`i`), select it, send `OverlayInput::Salvage`; assert the bow is gone, a sapling is in
  `inventory_view`, and the turn was spent; then a rusty knife twice (the second is refused with its
  line and no turn spent). Assert the hint and `actions` for a salvageable row.
- Add `x` to README's Controls, Inventory line: "`x` takes a thing apart, if it can be: the materials
  it is made of, and the first time, how to make it."
- Run `scripts/shots.sh --check`. If the inventory shot moved only by its hint line, `--update` it and
  commit the reference with the slice.

Done when: the session tests pass, `scripts/check.sh --changed` is green, `scripts/shots.sh --check`
passes, the slice is marked done here and committed.

### 3. The docs — done (mechanical)

- In `docs/plans/crafting.md` Decisions, replace the "Taking apart is a lesson" bullet with: "**Taking
  apart** is its own action (`docs/plans/salvage.md`): `Command::Salvage` on a carried item with a
  `Salvage { recipe, returns }` part uses it up, returns its materials every time and teaches its
  recipe the first time." Leave slice 6's text as history.
- In `docs/plans/crafting.md` Connections, Reads: delete the `training:` line.
- In `docs/gdd.md`, Crafting, the `**Now:**` line: add "taking things apart" after "the workbench".
- Add a section `## Salvage: taking apart` at the end of `docs/words.md`, with rows `| Where | Before | After |` for each line slices 1 and 2 added, each
  `Before` cell `(new)`: the returns line, the three refusals, the fact line, the two hints, the
  `Take apart` menu label, and the README line.

Done when: the edits above are in, the whole `scripts/check.sh` is green, the slice is marked done
here and committed.

## Out of scope

- Writing taken apart for vellum (a `Salvage` with no recipe): `docs/plans/self-explaining.md`, slice 6.
- New `Salvage` content, a metal or scrap material, and taking apart crafted products.
- A skill check, XP or Scavenging raising what taking apart returns.
- Creatures dropping their equipment on death (Open questions).
- Repair, wear, tinkering and any recipe beyond today's.
- The bench: no build takes things apart, and no number moves.

## Connections

Exempt: extends crafting, and builds no system of its own. Its mechanisms are in
`docs/plans/crafting.md`'s Connections: what taking apart returns are materials, read by recipes
(`craft::ready`), and the recipe it teaches is a `Recipes` entry like discovery's `Grant::Recipe`. It
stops reading training (slice 3 removes that line).

## Open questions

Ruled (owner, 2026-11-17): the refusal stays, but its line gives the reason in the voice (taking
it apart would only turn rubbish into smaller rubbish; the owner's example, not to be used
verbatim). Slice 1 words it through the bible and the word list. Whether a creature's kit drops
is a later drops question, not this plan's.

- **The rusty knife returns nothing**, so after the first one it is refused ("nothing worth keeping").
  Recommendation: keep it; its blueprint says so on purpose, and the game has no metal material. If
  the owner wants knives worth taking apart, a scrap or iron material is a content change of its own.
- **Only two things can be taken apart** (crude bow, rusty knife), and both reach the player only as
  random finds (`blueprints.items()`): `command::die` despawns a creature's equipment with it, so the
  goblin's knife and the archer's bow vanish when they die. Recommendation: decide separately whether
  a creature's kit drops (a dives or finds question that changes the whole loot economy); with it,
  taking apart becomes common, and the "nothing worth keeping" refusal keeps it from being a chore.
- **More `Salvage` content**: leather armor into rat hide and the `Jerkin` recipe is the obvious next
  row. Recommendation: not here; a content pass once the owner has played with these two. Taking a
  crafted product apart (its inputs back) should stay off: it would make crafting free to undo.

## Relations

- part_of [[Plans]]
- builds_on [[crafting]]
- builds_on [[gdd]]
- builds_on [[0002-command-queue]]
- builds_on [[0004-data-driven-blueprints]]
- builds_on [[0017-skills]]
