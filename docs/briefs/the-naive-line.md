---
title: The naive line
type: note
permalink: roguelike/briefs/the-naive-line
---

# The naive line

A design brief, not a plan and not a rule: everything here is a proposal of mine (Claude, 2026-12-17)
for a design session to weigh and, if the owner takes it up, turn into slices of a plan. The GDD,
bible and ADRs win over it. It was written after a full read of `docs/`; the companion brief is
[[Lineage first]].

## The question

How should the "naive player" line be specified and measured so that the first floors are neither a
formality nor a wall, and so that savvy play is never strictly worse than naive play?

Two failure modes are on the table:

- **Too naive to live.** Today the naive bot bumps the nearest enemy until one falls. It reaches
  floor 3 in 0-25% of runs, and the target says 60-90%.
- **Too easy to be a game.** A bumper that reaches floor 3 nine times in ten means floors 1-3 ask
  nothing, and every option the player learns afterwards is decoration.

Both are failures of the same thing: the naive line's *shape*, not its survival rate.

## What exists

- The bench's tiers: `naive` (the policy, resting, crafting), `careful` (naive plus `Chokepoint`) and
  `competent` (careful plus equip, close, flee and ammo tactics), in `docs/plans/bot-bracket.md`.
  Rows are tagged by tier and never compared across tiers.
- Targets in `bench/targets.ron`, reported as ranges: fight length, keypresses a floor, floors to a
  style level, survival.
- The GDD's tests for content: a creature "asks a question the others do not: the naive build loses
  to it at par, an answer build wins" (`docs/gdd.md`, What earns a place).
- Dominance between builds (`fair-bench`): a build worse everywhere at the same cost is flagged.
- The owner's rule: a strictly better option is a defect ("Any option: It is not strictly better
  than its neighbour").

## Proposals

### A1. The survival target is a ladder, not one number

Aim for a shape: naive clears floor 1 almost always (~90%), reaches floor 3 about a third to a half
of the time, and almost never floor 4. The careful and competent twins should be at 60-90% on floor
3. The gap between the tiers is the design; either number alone is not.

Numbers are drafts for the owner. The point is that "floor 3 reached" is not "won": floor 3 is where
the naive line should stop working, visibly, not where the run should feel complete.

### A2. Measure the answer gap per encounter

For each group a floor can place, run the naive policy and the best known policy and compare:

- **naive must lose where the answer wins** (death, or materially more HP lost), the GDD's creature
  test applied to every group, not only to new creatures;
- **the answer must not cost more than naive** in (HP lost, keypresses). A chokepoint may take more
  turns; it must save HP for them. If an answer is slower and no safer, it is not an answer.

A group where naive wins as cheaply as anything else is a "no-brainer" and should be flagged, as a
dominated build is. This is the guard against the bumper being optimal, and it needs no new
simulation: both policies already exist as tiers.

### A3. An "obvious" tier between naive and careful

The pure bumper is a floor, not a first player. A first-timer bumps, trips when the button is there,
shoots when something is far, rests when low and backs off when nearly dead - and does nothing
clever with position.

Add `obvious`: the naive policy plus the origin's own technique, rest, and a retreat at low health.
No chokepoint, no equip, no flee-to-heal, no ammo management. Then four tiers measure a ladder of
learning: `naive` (the floor), `obvious` (the first hour), `careful` (position), `competent` (the
player estimate). Each series tagged; never mixed in one row.

Why: without it, "is the game fun yet" is judged by a bot nobody plays like.

### A4. The rest budget is the deferred price

Naive play should win early and run dry later: HP lost is the cost that arrives on later floors.
Make that the shape to target - naive's rest budget near zero by floor 3 while careful still has
some - rather than HP lost on one floor. It is already legible ("Rest 18" on the status line) and
already the rule that stops healing being free.

### B1. The encounter ladder: one lesson a floor

Boring bumping is mostly a content problem: a fight with one foe in an open room has no decision.
Order the groups so the naive answer is right once, then wrong:

| Floor | Group | Naive answer | Lesson |
| --- | --- | --- | --- |
| 1 | one sleeper | bump (an opening) | the odds line, the ambush |
| 2 | a pair behind a door | bump | outnumbered; the door is a chokepoint |
| 3 | an archer across a drop | bump | range; cover; the shove |
| 4 | a brute winding up | bump | the telegraph; step, break or take it |

Each group comes from `docs/plans/encounters.md` as built (spots: open, grass, door, edge, den).
One lesson a floor, each visible before the player commits (intents and telegraphs already show it),
and each passing A2. This is tuning content, not code.

## What is not proposed

- Tuning the bumper to 60-90% survival. A game that asks nothing of the first three floors asks
  nothing later either.
- Removing the naive tier: the floor is what says how much of the game bumping gets you.
- Making the bench the judge of fun. It measures regressions; the owner's weekly play is the only
  instrument for "do I want another dive".

## What a plan must produce

For each proposal taken up: a slice with its tier, its `Scout:` queries where it touches code, the
tests that decide it, a `Done when:` a tool can check, and `## Connections` in the plan's terms. A1
and B1 are mostly data and bench readings; A3 touches the bench's policy code; A2 adds a report
table and a flag.

## Open questions for the owner

- The ladder's numbers (A1) and whether "floor 3" is still the right checkpoint.
- Whether a "no-brainer" group flag should fail the check or only print (as dominance does).
- Whether the obvious tier should include the origin's kit as it starts or only its technique.
- Whether retreat-at-low-health belongs in the first-hour model at all, or only in careful.

## Sources

- `docs/gdd.md` (Fights; Pacing; What earns a place; "Any option")
- `docs/plans/bot-bracket.md`, `floor-bot.md`, `fair-bench.md`, `longer-floors.md`, `encounters.md`, `turn-feel.md`, `hostiles.md`
- `docs/decisions/0030-intents.md`, `0036-an-opening-is-sure-and-spent-by-an-action.md`
- `docs/research.md` (Design lessons; Lineage precedents)
- `docs/roadmap.md` (The three bars; Where it stands)

## Relations

- part_of [[Plans]]
- relates_to [[gdd]]
- relates_to [[roadmap]]
- relates_to [[balance]]
- relates_to [[floor-bot]]
- relates_to [[bot-bracket]]
- relates_to [[fair-bench]]
- relates_to [[longer-floors]]
- relates_to [[encounters]]
- relates_to [[On the game as it stands]]
- relates_to [[Lineage first]]
