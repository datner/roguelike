---
permalink: roguelike/synthesis/candidates-draft-1
title: candidates-draft
type: note
---

---
title: synthesis candidates draft
type: note
permalink: roguelike/synthesis/candidates-draft
---

# Synthesis candidates (game-level, not doc hygiene). Best first.

Draft from the 2026-12-17 corpus pass, not yet a synthesis note (`docs/schemas/synthesis.md`). Candidate 1 was confirmed by `design` (the charge multiplier is clamped 0.25x to 4x). Candidate 3 is dropped: attunement softens hardships by design (GDD, Phases). Candidates 2, 4, 5 and 6 are unchecked against code. Two quotes drifted from their lines (`first-hour.md:221`, `strata.md:64`); re-cite before writing a note.

## 1. Danger compounds: the weaker you are, the faster you grow

[conclusion] The lower a character's health, the faster it sparks: its rating falls with its health while what it faces does not, the faced ratio scales the spark meter's charge, and every harm also tempers skills through the same training path - so a nearly dead character in a fight grows fastest.

[source] docs/decisions/0045-the-meter-and-the-rating.md:21 | **The rating is the one place difficulty is read.**
[source] docs/plans/sparks.md:27 | **What a character faces is every awake hostile in its view, summed**, against its own rating from the same function with its current health.
[source] docs/plans/sparks.md:44 | Taking hits on purpose is allowed; it costs HP, a limited and fatal resource.
[source] docs/gdd.md:295 | **Tempering**: every harm credits what answers it.

What would make it wrong: if the faced ratio's clamp (2500-40000) or the rating's health term did not reach the charge, or if tempering stopped going through `skill::train` (which charges the meter). It is read from the formula and the rulings, not measured: the bench has no sparks-per-HP number.

## 2. An opening before a retreat is worth two turns

[conclusion] Making an opening before leaving a foe's reach both makes the next hit sure and takes away that foe's free blow, so a trip, shove or kick before stepping away is never a wasted turn; no doc states the double payoff, it follows from two rules.

[source] docs/plans/opportunity.md:35 | make the foe an opening first (trip, push kick, shove: an off-balance creature gets no free blow)
[source] docs/glossary.md:101 | an off-balance foe gets none
[source] docs/gdd.md:115 | **Openings are the currency.** A creature that is off balance is open.

What would make it wrong: if the free blow ignored openness (it does not: `opportunists` excludes an off-balance foe) or if the retreat itself spent the opening (a step makes no opening and spends none).

## 3. Attunement breaks "never simply better"

[conclusion] The element lean is symmetric for everyone, but attunement softens only a phase's hardships, so an attuned character keeps the full lean on their own damage while paying less of the rule's cost: the phase becomes strictly better for them, which the GDD's "never simply better" denies.

[source] docs/gdd.md:212 | It cuts both ways and is never simply better.
[source] docs/plans/phases.md:118 | `LightReach` is a boon and is left whole.
[source] docs/decisions/0027-phases.md:22 | **The lean is symmetric.**

What would make it wrong: if hardships included the lean (ADR 0027 says the lean is untouched by attunement), or if attunement also raised a phase's cost in some other way.

## 4. The cache's choice is blind after it is made

[conclusion] The GDD calls a cache "the dive's visible 'which character am I' choice", but the pack has no row for a forfeited group and the forfeit line names nothing, so the two things given up are invisible exactly when the player wants to check what they cost.

[source] docs/gdd.md:172 | **A cache**: a room offering one of three. The dive's visible "which character am I" choice.
[source] docs/plans/finds.md:58 | **Taking one forfeits the rest**

What would make it wrong: if the forfeit line named the lost finds, or if the pack kept a forfeited row to look at.

## 5. The one-armed man is never answered

[conclusion] His lines are hearsay, "one is true and useful, one is wrong", and nothing in the game ever marks which was wrong: the first sign's notice does not name it, and no later record or telling confirms him, so a player can finish the first dive believing the wrong line - coherent with "nothing is explained", but it makes his teaching unfalsifiable by design.

[source] docs/gdd.md:197 | The lines are hearsay like any other: one is true and useful, one is wrong, and one is about a thing below that did not fit.
[source] docs/gdd.md:201 | **The thing that did not fit is the first sign**
[source] docs/plans/first-hour.md:221 | The `sign` hint (slice 6's draft named the look cursor) now reads "What does not fit the place is worth a closer look."

What would make it wrong: if a later system named the true version (no plan does), or if what the vault shows made the truth unmistakable (the ape's claw and the goblin bone are meant to).

## 6. The mirror is readable to the player, not to the explorer

[conclusion] The deep Caves are mirrored so that a player who reads it can guess the half they have not seen, but auto-explore values unseen tiles with no knowledge of symmetry, so it explores both halves fully: the readable rule pays only when the player leaves the run.

[source] docs/gdd.md:179 | from floor 7 the floor is mirrored, its right half answering its left, nearly on floor 7 and exactly at the bottom
[source] docs/plans/strata.md:64 | a player who sees that one side answers the other can use it, to guess where the unexplored half's ways and stairs lie
[source] docs/plans/play-fixes.md:58 | A frontier's **value** is how many unseen tiles a visit there would likely show

What would make it wrong: if explore's value already discounted the mirrored half (it takes unseen tiles as wall and knows no symmetry).

## Relations
- relates_to [[synthesis]]