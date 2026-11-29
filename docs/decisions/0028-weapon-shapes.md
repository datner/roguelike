---
permalink: roguelike/decisions/0028-weapon-shapes
title: 0028-weapon-shapes
type: note
status: accepted
---

# 0028 — A weapon shape is a part on the weapon, read where a bump becomes a blow

Date: 2026-11-16

## Context

The bench's baseline showed the duelist's won fights were all plain bumps. What a bump does should
depend on the weapon wielded and where you stand, with no extra key (docs/plans/turn-feel.md).

## Decision

- **`Strikes` is its own part on the weapon blueprint**, beside `Weapon`, `Graze` and `OnHit` (one
  concern per part). `Through` strikes the creature directly behind the target (the rapier); `Arc`
  strikes the two tiles beside the target that the attacker also touches (the sabre). A weapon
  without it strikes one. `Back(tiles)` strikes no second creature: a blow that hits in full (not a
  graze) queues the existing shove rider on the target, after the damage so the dead are not shoved
  (the short bow and the crude bow). Saved as a plain component; save version 68.
- **It is read in one place**: the `Attack` applier (`command::attack`), through `shaped_victims`,
  which finds the weapon `combat::blow_strike` picks (the first worn) and the tiles its shape
  covers. Whoever wields the weapon gets the shape, hostiles too, because every bump is an `Attack`.
- **Second victims take an ordinary blow each** (`combat::blow`, no mods), rolled after the target's.
  Why: odds, armor, grazes, skill and training then apply with no second rule to keep in step. The
  cost is extra draws from the combat stream on a shaped bump, so seeded fights change.
- **Enemies of the attacker only**, by `spell::caught` with `Hits::Enemies`: the same allegiance
  rule as the technique areas, in `SpawnSeq` order, never the dead. A wall or a shut door stops the
  blow, and only a bump (an adjacent target) is shaped.
- **The tiles are two small rules beside the bump, not `area::tiles`.** `Through` is two tiles of a
  beam, but `Arc` is not a cone as the spells cut it, and the spell shapes stay as they are.
- **The look text** of a weapon with a shape is built in `lore::inspect`.
- **The bot** records a `shaped bump` when the weapon's shape has a second creature on its tiles
  before the bump (`shaped_victims`), a read with no counter in play; for `Back`, when the target
  ended up on another tile.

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
