---
permalink: roguelike/decisions/0029-openings
title: 0029-openings
type: adr
status: accepted
---

# 0029 — An opening is made by acting and spent by one heavy blow

Date: 2026-11-16

Partly superseded by [[0036-an-opening-is-sure-and-spent-by-an-action]]: what spends an opening,
why a spent one ends and how it is shown.

## Context

Off balance only added to the odds of a hit, so nothing rewarded setting one up.
## Decision

- [decision] **What makes an opening**: `effect::unbalance`, the one function that queues the `OffBalance` effect. Its sources are the riders on Trip, Headbutt and Lunge at Fencing 5, waking by harm, a deflected blow (its striker), a step onto rubble, and a shove stopped short by a wall, a shut door or a creature. A shove across open floor makes none.
- [why] The turn-feel plan makes openings a loop: make one, spend it (docs/plans/turn-feel.md).
- [decision] @effective[2026-11-16,2026-11-27) **What spends one**: `Spends(damage_pct)`, its own part on a technique or a weapon. Its blow into an opening that hits deals that percent more. A weapon's applies to a plain bump only (`BlowMods::bump`), never to a technique's blow; a technique carries its own into `BlowMods.spends`. The target is read when the blow is made (`combat::blow`), so a wound-up technique decides when it lands.
- [decision] @effective[2026-11-16,2026-11-27) **When a spent opening ends**: A hit ends it through `ModifyDuration` (scale what is left to nothing), at once and before any rider, so a rider that reopens it in the same blow does reopen it. A graze or a miss leaves it, and gets no bonus.
- [why] One opening buys one heavy blow; otherwise a knife would stab at +100% for the whole reeling. The bonus is for a hit alone, so grazes cannot farm it.
- [decision] **One at a time**: Applying `OffBalance` to a creature that already has it renews the one it has (`ModifyDuration`, `AddTicks`) instead of spawning a second, so the odds bonus counts once, and spending ends every one found (`effect::openings`). It is decided in `apply_effect`, so riders (which apply directly) and `unbalance` (which queues) share it.
- [why] A creature is open or it is not, so the odds bonus counts once.
- [decision] @effective[2026-11-16,2026-11-27) **An opening is shown before it is taken**: the odds' reasons name it with its percent ("an opening, +100% damage", no hit-chance points), and the technique aim and list say "Into an opening: +n%.". A weapon's look text says it too.
- [decision] **Hostiles spend too**: `ai::technique_at` takes a known spender first when its enemy is open. The bot has `Act::Spend(name)`, which performs only into an opening and otherwise yields.
- [decision] Saved as a plain component; save version 69.

## Consequences

- Goblins' rusty knives and the brute hit harder into openings; the bench report moved.
- Spells and shots make and spend no openings yet.

## Addendum (2026-12-06): partly superseded

- [decision] **0036 revisits how an opening is spent and how sure it makes a hit.** Its record is the one that holds there; the rest of this one stands.
- [why] The index row has said "Partly superseded" while this record said nothing of it.

## Relations
- part_of [[Decisions]]
- relates_to [[0024-techniques]]
- relates_to [[0028-weapon-shapes]]
- relates_to [[turn-feel]]
