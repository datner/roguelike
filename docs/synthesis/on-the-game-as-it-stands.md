---
title: On the game as it stands
type: synthesis
checked: 2026-12-17
permalink: roguelike/synthesis/on-the-game-as-it-stands
---

# On the game as it stands

What I make of this game after reading all of docs/ (23k lines) and checking a few counts
against data/ and code, on 2026-12-17. It is my reading, never a rule; the sources win where it
disagrees with them.

[conclusion] The premise is the project's strongest asset, the dive under it is not yet fun, the lineage that makes it unique arrives too late to carry a first hour, and the documentation is quietly drifting from the code and data it describes.

[source] The bench's own summary: early lives too lethal, nobody reaches a bottom, floors short, melee dominant - docs/roadmap.md ("Where it stands"), from docs/research.md ("Audit: what the bench says").
[source] "a minute of play has little in it" - docs/roadmap.md ("Where it stands").
[source] The lineage hook is unbuilt: "none of it is built yet: what exists is the tactical base under it" - docs/roadmap.md ("The bet").
[source] A full life is 6-10 hours, 8-15 dives, and the first ending is targeted within three lives - docs/gdd.md (Pacing).
[source] Unexplored 2 is the project's own warning: a praised legacy over a dive reviewers did not enjoy - docs/research.md ("Lineage precedents").
[source] The setting is coherent and adult, and its voice is disciplined - docs/bible.md (Themes, Tone, The place, How the game's text sounds).
[source] The docs have drifted in small ways: skills stated as 44 where data/ has 45, vaults as 0 where data/ has 12, `term` still live in ADRs after its deletion, the ADR index missing 0042, 0044 and 0045 - a full read of docs/ on 2026-12-17.

## The idea

The best thing here. A roguelike whose history is made by your own play and then handed to the
next life wrongly: a shrine where you fell, a revenant with your old techniques, a village that
thinks your predecessor was wicked. Caves of Qud generates a past; this one makes it and then
misremembers it. The bible's indifference ("the dungeon doesn't care"), the refusal to explain,
the one wrong detail - that is a real aesthetic, not a skin, and it is worth the years the
roadmap gives it.

## The game under it

Still mediocre, by the docs' own numbers: naive builds reach floor 3 in 0-25% of runs against
60-90%, floors run 6-110 keypresses against 150-300, no build reaches a bottom, melee dominates,
and casting and shooting are an admitted unfinished direction. A lineage game whose dive is dull
is a beautiful frame round nothing. The hook has to survive contact with a first hour; a first
hour that kills you on floor 2 with a bump teaches the wrong thing.

## The pacing

The first ending is targeted three lives in, and a life is 6-10 hours. The hook must land far
sooner than the payoff, and today the only thing carrying it that early is the one-armed man's
scene, whose lines are still Claude drafts. The rhythm the premise wants - meet your own past,
often, wrongly - is a rhythm of hours, not of weeks of play.

## The docs

They are the project's greatest asset and a growing liability. Plans supersede themselves inside
one file (strata, fixed-lights, pack, look), ADRs keep describing things that were deleted, count
lines go stale, and the GDD promises every `[Claude]` proposal is relisted where it says "None".
Every stale line misleads the next agent as surely as a wrong test. The knowledge base needs the
same discipline as the code: either generated "current state" pages, or a rule that a change
updates the one line it invalidates.

## What I would do, if it were mine

These are mine, not rules, and not decided by the owner:

1. Add no system until a naive player survives three Caves floors and wants a fourth. The bench
   already measures survival and variety; the target is the GDD's own. Tune content, not code.
2. Pull one lineage encounter into the dive itself soon after: the predecessor's remains where
   they died, with a stake (take the gear, bury it, leave it), and one camp person who
   misremembers the life. It needs no settlers, judgement or factions, and it makes the bet
   playable within two lives instead of at 0.4.
3. Make a life short. Two to four dives, a first ending in one or two, so the lineage pattern is
   felt in an evening. The 6-10 hour life is the premise's enemy, not its friend.
4. Treat the owner's weekly twenty minutes as the binding gate, and write down the dull moment
   and the good one.
5. Let the docs stop growing: no plan for an unbuilt system until the dive earns it; one
   current-state page per system.

Rejected on the way: immortality (it deletes the lineage), a Balatro-style pivot (it throws away
the map, the combat and the identity for a loop that does not carry what is distinctive here), a
fourth dungeon, more phases.

## Caveat

I have not played it. This is a reading of the design and the project, not of the experience.

## Relations

- synthesizes [[gdd]]
- synthesizes [[roadmap]]
- synthesizes [[bible]]
- synthesizes [[research]]
- relates_to [[Plans]]
