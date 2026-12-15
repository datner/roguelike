---
title: heat
permalink: roguelike/plans/heat
type: plan
status: done
open_slices: 0
---

# Plan: heat

Summary: A fourth discipline banks Heat on its caster; heat fades with time, and crossing its limit vents it as a fire backlash.

Read first: `CLAUDE.md`, `game/CLAUDE.md`, `docs/decisions/0014-spells-and-disciplines.md`, `docs/decisions/0006-time-model.md`, `docs/plans/spells.md` (slice 5 and `Left for later`), `game/src/spell.rs`, `game/src/entity.rs`.

## Goal

Heat is the risk discipline the GDD names: "a discipline is a risk (mana runs out, heat builds toward a backlash, reagents are cargo, HP is HP)". Unlike mana or health it is not spent but banked: a caster with `HeatCasting` can always cast, and the danger is what casting leaves behind. Done when the player casting Firebolt builds heat they can see, and crossing the line burns them.

## Decisions

- [decision] **Heat is a pool that only falls.** `Heat { value, as_of, decay_ticks, limit }` sits on the caster; its `current` is `value` less one point per `decay_ticks` elapsed, never below zero, computed on read (ADR 0006).
- [why] The same timestamp trick as mana, in the other direction, so no timer runs per tick and a save holds no clock; it is not `Pool`, which regens upward toward a maximum, while heat has a limit it is meant to cross.
- [decision] **The discipline banks heat per power.** `HeatCasting { school, heat_per_power, stat }` claims its school in `CheckCast` as `ManaCasting` does, sets `Way::Heat`, `Price::Heat(price)` and a `CostLine` of "heat", and refuses nothing.
- [why] A risk discipline that refuses at the limit is a mana pool under another name; the GDD's heat is one that builds toward a backlash.
- [decision] **Crossing the limit vents all of it.** `add_heat` banks the decayed value, adds the price, and when the total is above `limit` sets heat to 0 and pushes a fire `Damage` on the caster equal to the banked total, then an `OffBalance` effect.
- [why] The burn scales with the debt, and a near miss and a reckless overcast differ; venting to 0 ends the debt instead of compounding it.
- [decision] **The backlash is made of existing things.** A typed fire `Damage` and the `OffBalance` part, pushed by the command that banks the heat.
- [why] No new effect part to save, draw or test: the overload reads through the same parts as a burning floor and a shove.
- [decision] **No discipline skill and no mastery discount.** `Way::Heat` trains no skill, as a cooldown trains none, so `Mastery` keeps its two fields.
- [why] A discipline skill is content (a name, explanations, thoughts); heat's balance comes from its price, decay and limit.
- [decision] **The player pays in heat for Pyromancy.** `Player.ron` swaps `CooldownCasting(Pyromancy, ...)` for `HeatCasting(Pyromancy, heat_per_power: 4, stat: Willpower)` and gains `Heat(value: 0, as_of: 0, decay_ticks: 100, limit: 12)`; the cooldown discipline stays in code and in its tests.
- [why] The player should meet heat in play, not only in a test's hand; origins inherit `Player`, so one line reaches every build.
- [decision] **Heat shows where mana shows.** `CharacterSheet` gains `heat: Option<(u32, u32)>` (current and limit) and `heat_decay_ticks`, drawn after the MP row; a cast that would overload adds a second `CostLine` ("overload", the banked total) so the list and aim text warn before the cast.
- [why] A risk the player cannot see is not one they can play.

## Slices

### 1. Heat, the discipline and its backlash — done (development)

Needs: none

- Add `Heat` to `entity.rs` (`value`, `as_of`, `decay_ticks`, `limit`), with `current(now)` and `add(amount, now) -> (Heat, Option<u32>)` (the vented total), and register it in `with_components!`'s saved list.
- Add `HeatCasting { school, heat_per_power, stat }` beside the other casting parts and register it in the blueprint list.
- Add `Price::Heat(u32)` and `Way::Heat`; register the handler beside `ManaCasting` at a new `prio::HEAT`, mirroring its claim, stat and `CostLine`.
- Add the plain verb `AddHeat { caster, amount }` in `verbs.rs` and its applier `spell::add_heat`: bank the decayed value, add, vent on a crossing by pushing the fire `Damage` and `ApplyEffect(OffBalance)`.
- Push `AddHeat` from `Pay`'s Do for `Price::Heat`; return `None` from `discipline_skill` for `Way::Heat`; word the new resource in the frontend's cost text.
- Bump `SAVE_VERSION`.
- Tests: decay on read; adding banks the decayed value; a cast under the limit pays and reads back; a crossing vents to 0, deals its total as fire damage and leaves the caster off balance; a save round trip of `Heat` and `HeatCasting`.

Done when: `cargo test -p game heat` passes, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 2. The player pays in heat — done (mechanical)

Needs: 1

- In `data/entities/Player.ron`, replace line 32 `CooldownCasting(school: Pyromancy, ticks_per_power: 300, stat: Willpower),` with `HeatCasting(school: Pyromancy, heat_per_power: 4, stat: Willpower),`.
- In the same file, after the `Mana(...)` block that ends at line 45, add a `Heat(value: 0, as_of: 0, decay_ticks: 100, limit: 12),` with a comment naming this plan.
- Check `data/origins.ron` and `data/entities/*.ron` for another `Pyromancy` casting on a `Player` descendant; if one names it, stop and report it.
- In `docs/decisions/0014-spells-and-disciplines.md`, add a paragraph for `HeatCasting` and drop heat from its "Not yet" list; in `docs/plans/spells.md`, drop heat from `Left for later`.
- Fix whatever the data load or the tests report, nothing else.

Done when: `cargo test -p game` passes, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 3. Heat on the sheet and in the preview — done (design)

Needs: 1, 2

- `CharacterSheet` (`view.rs`): add `heat`, `heat_limit` and `heat_decay_ticks`, set from the player's `Heat` beside `mana` at `character_sheet`.
- `front/src/text.rs`: draw a "Heat 8/12" row after the MP row, with the decay stated as mana states its regen.
- In the heat handler, when the cast would cross the limit, push the second `CostLine` ("overload", the banked total) so the spell list and the aim text show it; word it in the same place as the heat line.
- Tests: a `game` test for the overload line in the preview; the `front` sheet test for the row; a gui test only if the sheet's window test already reads these rows.

Done when: the named tests pass, `scripts/check.sh` is green, the slice is marked done and committed.

### 4. Bench and the numbers — done (development)

Needs: 1, 2, 3
Scout: `rg -n 'heat_per_power|decay_ticks' data game/src`; `rg -n 'limit' data/entities/Player.ron`
Task: T2
Writes: `data/entities/Player.ron` (the heat numbers; any other `data/` file the Scout finds them in), `bench/report.md`, `bench/report.json`, `docs/plans/heat.md` (`## As built`)

- Run `cargo balance`; set `heat_per_power`, `decay_ticks` and `limit` from what it shows (starting values 4, 100, 12); commit `bench/report.*` and mention the moved numbers in the commit.
- If a build is now dominated by heat or dominates with it, record it under `## As built` instead of changing another system.

Done when: the bench ran, its report is committed, and `scripts/check.sh` (whole) is green.

## As built

- Slice 4: `cargo balance` ran with heat in place and nothing moved against the committed `bench/report.*` (already regenerated after heat landed), so `heat_per_power: 4`, `decay_ticks: 100` and `limit: 12` stay as the starting values. The bench casts through the real `spell::Cast` path and spawns from `Player.ron`, so its casters do bank heat; it has no heat metric of its own.
- Dominance: `hedge mage @10` and `hedge mage (never lances) @10` are still dominated by `pyromancer @10` (7.53 against 6.53 in the report). Heat does not change it; recorded here, no other system changed. A heat-aware bench metric (vents per dive) is left for a later plan.

## Out of scope

- Heat growth from stats, heat resistance, cooling items or a heat-casting hostile.
- A discipline skill for heat.
- Heat on scrolls, techniques or anything that is not a caster's discipline.

## Connections

**Reads**
- spells: `HeatCasting` answers `Consider<Cast>`, reading the cast's `school`, `power` and `Mastery` as `ManaCasting` does.
- health: the backlash is a fire `Damage` and an `OffBalance` on the caster, through the commands `damage.rs` and `effect.rs` own.

**Read by**
- spells: `Pay` pushes `AddHeat` for `Price::Heat`, and the sheet reads the pool's `current` and `limit`.
- ai: `spell::ready_cast` prices a hostile's cast through the same discipline, so a heat caster plans with it.

## Relations
- part_of [[Plans]]
- builds_on [[0014-spells-and-disciplines]]
- builds_on [[0006-time-model]]
- relates_to [[spells]]
- relates_to [[gdd]]
