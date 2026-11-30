---
permalink: roguelike/decisions/0028-weapon-shapes
title: 0028-weapon-shapes
type: adr
status: accepted
---

# 0028 — A weapon shape is a part on the weapon, read where a bump becomes a blow

Date: 2026-11-16

## Context

The bench's baseline showed the duelist's won fights were all plain bumps. What a bump does should
depend on the weapon wielded and where you stand, with no extra key (docs/plans/turn-feel.md).

## Decision

- [decision] **`Strikes` is its own part on the weapon blueprint**, beside `Weapon`, `Graze` and `OnHit` (one concern per part). `Through` strikes the creature directly behind the target (the rapier); `Arc` strikes the two tiles beside the target that the attacker also touches (the sabre). A weapon without it strikes one. `Back(tiles)` strikes no second creature: a blow that hits in full (not a graze) queues the existing shove rider on the target, after the damage so the dead are not shoved (the short bow and the crude bow). Saved as a plain component; save version 68.
- [decision] **A weapon's shape is read where a melee blow with the weapon lands** (2026-11-29, `docs/plans/opportunity.md` slice 5): `command::shaped_blow`, the one path of a bump (`command::attack`) and of a one-creature technique's blow (`Perform`'s Do), through `shaped_victims`, which finds the weapon `combat::blow_strike` picks (the first worn) and the tiles its shape covers from where the attacker stands at the blow (after a dash, so a lunge's line runs from where the thrust is made). Whoever wields the weapon gets the shape, hostiles too. A technique whose footprint is already a shape (an `Area`: heavy swing, sweep, cleave), a shot and an unarmed blow take no second shape. `technique::shaped` reads the same victims from `Footprint.stand` for `aim` (`caught`) and the forecast (`marked`). `Back`'s knock-back stays the bump's.
- [decision] **Second victims take the same blow as the target**, rolled after the target's: a bump's (`combat::blow`, no mods), or the technique's with its damage and accuracy mods; a technique's riders (`OffBalance`, a push) land on the target only, since the shape is the weapon's and the rider the technique's. The cost is extra draws from the combat stream on a shaped bump, so seeded fights change.
- [why] Second victims taking the same blow: odds, armor, grazes, skill and training then apply with no second rule to keep in step.
- [decision] **Enemies of the attacker only**, by `spell::caught` with `Hits::Enemies`: the same allegiance rule as the technique areas, in `SpawnSeq` order, never the dead. A wall or a shut door stops the blow, and only a blow at an adjacent target is shaped.
- [decision] **The tiles are two small rules beside the bump, not `area::tiles`.** `Through` is two tiles of a beam, but `Arc` is not a cone as the spells cut it, and the spell shapes stay as they are.
- [decision] **The look text** of a weapon with a shape is built in `lore::inspect`.
- [decision] **The bot** records a `shaped bump` when the weapon's shape has a second creature on its tiles before the bump (`shaped_victims`), a read with no counter in play; for `Back`, when the target ended up on another tile.

## Consequences

- Rapier and sabre wielders' seeded outcomes changed; the bench report moved with them.
- A shape is impact only (2026-11-29): `Through` adds the creature behind the target to a bump and
  never lengthens it, so every weapon's reach is 1 (`strike::weapon_reach`) and a rapier's free
  blow needs a foe adjacent. The second victims' strikes are `Reach::Shaped`, which no reach
  refuses. A weapon that reaches further is a later plan's own part.
- `Back` and openings are later slices of the same plan and read the same place.

## Relations
- part_of [[Decisions]]
- relates_to [[0024-techniques]]
- relates_to [[gdd]]
- relates_to [[turn-feel]]
