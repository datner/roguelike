---
title: Guard rewrites on evidence
type: memory
permalink: roguelike/memory/guard-rewrites-on-evidence
summary: a guard rewrites a call instead of refusing only where the result keeps its
  shape, and only after friction numbers show it helps
---

# Guard rewrites on evidence

## Observations

- [rule] A guard may rewrite a call (mutate `event.input` in pi's `tool_call`) instead of refusing it only when the rewritten call returns the same kind of result the agent asked for (the rg context cap: `-A15` becomes `-A9`). The result always says what was changed. A rewrite that changes the result's shape (symbol rg becoming item.sh) stays a refusal until friction numbers taken before and after the first rewrite show no retries or confusion around rewritten calls.
- [why] The owner got opposite answers in two sessions: first "don't redirect, it confuses the agent", later "rewrite form refusals, they cost ~260 turns over 76 sessions". Both had a point. A silent or shape-changing redirect breaks the agent's next step, and a refusal whose fix the guard already knows wastes a turn and, inside codemode, the whole script. On 2026-12-15 the owner agreed to settle it with measurements, not opinion.
- [apply] As built 2026-12-15: `.pi/extensions/guards.ts` clamps rg context (the only rewrite) and logs each as a `guards` session entry; `scripts/friction.sh --pi` counts them. The recheck is due 2026-12-29 in `.pi/rechecks.json` and on the board.
- [apply] Before changing how a guard enforces, take `scripts/friction.sh` numbers (blocks/100, chain) and leave a dated recheck. Never contradict this note without new numbers. If they disagree with it, update the note.

## Relations

- part_of [[Memory]]