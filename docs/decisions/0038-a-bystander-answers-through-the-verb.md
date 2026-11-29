---
permalink: roguelike/decisions/0038-a-bystander-answers-through-the-verb
title: 0038-a-bystander-answers-through-the-verb
type: note
status: accepted
---

# 0038 — A bystander answers through the verb

Date: 2026-11-29

## Context

ADR 0037 lets an action be answered by its participants only: the actor and what it acts on hear
its `Attempt<V>` and `Done<V>`. The free blow ([[opportunity]]) is answered by neither: a foe the
mover steps away from or shoots past is no participant, yet it must strike before the Do, while
the mover is still in its reach. Slice 1 of the plan built that seam (`docs/events.md`, The
bracket, step 4); this records it as the second way an action is answered, so the next bystander
(a guard's readied blow, overwatch) uses it rather than a third.

## Decision

- **The verb says what it provokes; the world finds who answers.** `Verb::provokes(state, ask)`
  reads the settled `Ask` and names a `Provoked` (a step that walks, a shot, throw or bolt that
  will be loosed). `command::bracket` calls the answering module (`opportunity::punish`) after the
  Attempt and before the cost and the Do. A bystander is found by a query over the world
  (`opportunity::punishers`), never by firing an event at it: no handler hears an action it is not
  a participant of.
- **Its answer is an action of its own, nested and caused as a `Reaction`.** It runs through its
  own bracket at once, so it counts toward `MAX_REACTIONS`, can be refused, and costs the
  bystander nothing. What its Do pushes (a strike's `Damage`) is queued like any Do's, so it lands
  after the provoking action's Do.
- **The answer may end the provoking action, through what the seam returns.** `punish` returns
  a refusal (`Why`, by the bystander, a reason from `data/reasons.ron`) when an answer refuses it
  (brawling's `pinned`); `bracket` then charges the cost (the mover tried and spent its time) and
  ends the action `Refused` without its Do. Nothing else the bystander does reaches into the
  provoking action.
- **What a style makes of the answer is read by the seam**, from the answer's own `Action`
  (`style::principle` with a `Does`), since the answer is the seam's and no `Style` handler can
  tell it from another strike. A principle of the mover's (a shot that provokes nothing) is
  asked in the one function both `bracket` and the previews call, so the warning and the act agree.
- **Previews read the same query.** `punishers` is what the warning, the aim line and the intent
  word read; a preview never reaches the answering step.
- **A lethal answer does not stop the mover.** Its `Damage` is queued past the Do, so a mover
  killed by a free blow finishes its step or looses its shot, then dies. Kept: draining the
  answer's consequences before the Do would mean a Do-time `state.run`, which ADR 0037 forbids,
  and it reads as dying on the way out.

## Consequences

- A new bystander answer is a `Provoked` kind (or a new answering module called from the same
  place in `bracket`) plus a query; no new event and no new handler side.
- A new provoking verb implements `Verb::provokes` and must be added to `aim` (the preview).
- Movement that is no verb (`relocate` from a shove) never provokes; a chosen move outside
  `Move` or `Perform` would escape this, so there is none.
- A pinned action is the one `Refused` exit that charges a cost.

## Relations
- part_of [[Decisions]]
- extends [[0037-every-action-is-bracketed]]
- relates_to [[opportunity]]
