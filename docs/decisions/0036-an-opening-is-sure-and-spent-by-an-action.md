---
permalink: roguelike/decisions/0036-an-opening-is-sure-and-spent-by-an-action
title: 0036-an-opening-is-sure-and-spent-by-an-action
type: adr
status: accepted
---

# 0036 — An opening is sure, paid into by any attack, and spent by an action

Date: 2026-11-27

Supersedes the parts of [[0029-openings]] on what spends an opening, why a spent one ends and how it is shown; what makes one and why one never stacks stand.

## Context

A trip read as a wasted turn: an opening only made the next hit likelier, and only a knife or a technique with `Spends` got more from it (docs/plans/openings.md). The plan makes an opening a sure thing that every attack pays into.

## Decision

- [decision] **Open** is `effect::is_open(world, who, now)`: an active `OffBalance` effect, or a wind-up under way (`technique::winding_up`). Everything that asks whether a creature is open asks this.
- [decision] **Sure.** An attack at an open creature always hits fully: `combat::odds_explained` sets `hit_bp` to `CERTAIN` after every part has had its say, so the rest of the odds (asked only after a miss) never come into it. It is not an `AttackOdds` handler. Its reason reads "an opening: sure, +N%" and carries the points it added, so the reasons still add up to the chance.
- [why] Not an `AttackOdds` handler: a handler sees no clock, so it could not ask `is_open`, and a wind-up has no `OffBalance` to hang one on.
- [decision] **Every attack pays.** A blow, a shot, and a spell's damage at each creature it catches (a cast and a rune's burst) that hits an open creature deals more: the larger of the attack's own `Spends` and the opening's `OffBalance(bonus_pct)` (a wind-up's is what content's `OffBalance` gives). `effect::bonus` decides it, pure, so the odds, the aim and the attack agree; `effect::pay` is the one call an attack makes at the hit, and it spends.
- [decision] **An opening is spent by an action, read at the hit.** The first time an action hits a creature it reads whether that creature is open and spends it there, before any rider.
- [why] Spending before any rider, so a rider that reopens it lands on a creature no longer open.
- [decision] A wind-up is open but never spent by this: it goes on (or is staggered by its own rule). Each creature an area or a chain catches is read on its own.
- [decision] **No action has an identity yet.** Commands are a flat queue. The first echo, or the first action that hits one creature twice, needs an action id: minted when an actor's action is submitted, carried on every command it pushes and every event it fires; a handler that pushes commands either inherits it (an echo: the same action, which takes the branch its action took) or mints one (a riposte, a trap, a delay: set off); the answers held as (action id, creature) → open on `GameState`, never saved, cleared when the queue drains.
- [why] Today every action hits a creature at most once (a `Chain` never returns to one it hit; `Strikes` reach other creatures) and nothing echoes, so reading at the hit is deciding once per action.
- [decision] **What an action sets off is not the action.** A riposte goes to `GameState.set_off` (`command::set_off`), which `apply_commands` takes from only once `commands` has drained, so it resolves after the action's last entry and finds what the action left. A rune's burst and a wind-up land on the clock, after the action anyway.
- [decision] **The preview names what pays.** `Aim.opening` is `Opening::Open { pays, pct }` or `Opening::Shut` for the one creature an attack would strike, from `effect::bonus`; the aim line reads "into an opening: <parts>, +N%" or "no opening".
- [decision] Save version 85 (`OffBalance.hit_bp` became `bonus_pct`).

## Consequences

- A graze into an opening no longer exists: an opening is always hit fully.
- Shots and spells now spend openings; plain bumps pay `bonus_pct` without a knife.
- `prio::OFF_BALANCE` and the `AttackOdds` handler on `OffBalance` are gone.

## Relations
- part_of [[Decisions]]
- supersedes [[0029-openings]]
- relates_to [[openings]]
