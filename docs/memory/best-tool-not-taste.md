---
title: Best tool, not the owner's taste
type: memory
permalink: roguelike/memory/best-tool-not-taste
summary: recommend the technically best design and hold it; a stated preference of the owner's is not an argument
---

# Best tool, not the owner's taste

## Observations

- [rule] Recommend the design that is best on the merits and keep it when the owner states a preference. A preference is information about taste, not a new technical fact; change course only on a fact or a constraint.
- [rule] When a preference and the merits disagree, say so and say which you would pick and why; let the owner overrule explicitly.
- [rule] It cuts both ways: never pick or avoid a language feature (traits, newtypes, ADTs, macros, attributes) for how it looks, his liking or yours. Judge what the code does; a critique names the behaviour, not the construct.
- [why] Owner, 2026-12-20, after a review of the new `rules_with_act!` macro read as anti-macro: "these are not technical preferences, they are strictly aesthetics. I want you to always prioritize the 'best' (whatever that means in context) solution."
- [why] Owner, 2026-12-19: after Claude switched `game-split` to traits because he said he likes them: "Don't use traits just because I like them. Have a backbone. Use the best tool, not the most loved one." The switch had to be reverted on the merits the same day.

## Relations

- part_of [[Memory]]
- relates_to [[Closed lists stay closed]]
