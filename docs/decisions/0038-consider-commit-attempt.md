---
permalink: roguelike/decisions/0038-consider-commit-attempt
title: 0038-consider-commit-attempt
type: adr
status: accepted
---

# 0038 — Consider, Commit, Attempt: the intent is heard

Date: 2026-11-29

## Context

ADR 0037 brackets every action as Attempt, Do, Done, and only participants (the actor and what it acts on) hear it. The free blow ([[opportunity]]) is answered by neither: a foe the mover turns its back on is no participant, yet it must strike before the step, and a blow that lands well can stop the step (brawling's pin) or kill the mover. Slice 1 of the plan built it as a search (`opportunity::punishers`) called from `bracket` before the Do, with the blow's damage queued past it, so a killed mover finished its step.

The blow answers the **intent** to go: the gaze leaving the attacker, the back turning. Nor can the answer be decided by predicting the roll in the Attempt: the Attempt is also the preview, so the warning would leak the dice, and any draw between the guess and the blow would make them disagree.

The owner's model of deciding to act (the jump from a plane): **Consider** (looking at the door, weighing it), **Commit** (resolving to go, the weight starting to shift), **Attempt** (the last moment one could still back down), **Do** (past going back), **Done** (on the ground).

## Decision

- [decision] Every action runs Consider, Commit, Attempt, Do, Done (`command::bracket`).
- [decision] **Consider** is today's Attempt, renamed: the question. `Consider<V>` is fired at the actor, then at what it acts on; parts rewrite the `Ask` or refuse. It never draws and changes nothing, so a preview, the AI's planning, the bot and the warning ask it as often as they like (`action::consider`, `action::preview`). A refusal here costs nothing: the mover never resolved to act.
- [decision] **Commit** happens only in the real bracket, never in a preview. The action's cost is charged here (the turn is spent once the mover resolves; the root-actor rule of ADR 0037 holds). Then `Commit<V>` is told to the actor, what it acts on, and **`Side::Near`**: everything with a `Position` within `NEAR` tiles of where the actor stands, of what it acts on (a creature's tile, or the tile), and for a step of where it goes, that is neither, in `SpawnSeq` order. Every action is told, nested ones included (a bump's strikes, a spell's strike at each creature it catches), and around its target as well as its actor, so a guard beside its ward can answer a strike at the ward whoever looses it. Only entities holding a part with a `Near` handler for the event are gathered (the registry knows which components have one), so an action nobody near can answer costs one lookup. Each part judges for itself whether it answers (a `Opportunist` foe: its reach, awake, not off balance, perceiving the mover); no search in the bracket decides for it. Answers are reactions (`ctx.out.react`), caused as `Reaction`s of the action, so they count toward `MAX_REACTIONS`.
- [why] The owner's objections (2026-11-29): a search from the bracket makes every new bystander (an aura, a guard) a new search in the bracket, where things should handle their own events; and a reaction that runs before its action and cancels it draws the wrong picture.
- [why] Guarding, interposing and auras all need it (decided 2026-11-29): a scope of "only what provokes" would shut them out.
- [decision] **The Commit's answers resolve whole before the Attempt**, their own consequences included (a strike's `Damage`, a `Die`): `bracket` runs them on queues of their own (swapped in empty, drained, swapped back), so nothing queued earlier runs among them. This is the applier's drain nested, not a Do calling `state.run`; ADR 0037's rule for Dos stands.
- [decision] **Attempt** is the last chance, asked for real against the world the Commit left. A dead or gone participant ends the action `Interrupted` (a mover killed by a free blow never takes its step or looses its shot). If any Commit answer ran, `Consider` is asked again, so the Do's `Asked` is fresh. Then `Attempt<V>` is fired at the actor and what it acts on, real: a part may refuse there (`Held` refuses a step or shot, reason `pinned`), and, since it is never a preview, may draw from its subsystem's stream. A refusal here is `Refused`, its cost already spent.
- [decision] **Do and Done** are as in ADR 0037.
- [decision] **`opportunists` stays the one judge** of who would strike: the `Opportunist` part's Commit handler asks it of itself, and the warning, the aim line and the AI ask it of everyone. The part was `Punishes` until 2026-11-29 (owner): the hook carries no judgment, and nothing makes an answer at the Commit a punishment.
- [why] What is shown and what happens must agree.
- [decision] **A handler sees the player's view through `Ctx`** (decided 2026-11-29). Perception approximates every creature's sight by the player's (ADR 0007, 0015), so a `Near` part judging whether it perceives the mover needs that view. `Ctx` grows `visible` (the player's view, as of the last FOV update, the same one the warning and the AI read) and `player`; this is the ADR 0037 asks for to grow it. `ai::perceives`, `ai::can_see_player`, `fov::in_grass_beyond` and `opportunity::opportunists` take a narrow `Sight` (world, map, visible, player; `opportunists` also the blueprints and `now`) instead of `&GameState`, built from a state or from a `Ctx`, so the handler, the warning, the aim line and the AI share one judge. Rejected: a handler that answers on cheap checks and lets `FreeBlow`'s Consider refuse the rest (it mints refused verbs, whose Done could wake a dozer, and an action nobody answers would no longer be considered once); `&GameState` in `Near` handlers (breaks ADR 0037's handler context).
- [decision] **Exceptions are the verb's.** A verb that must go through even if its actor dies at the Commit (a self-destruct) would say so through `Verb`; none does yet.

## Consequences

- A new bystander (an aura, a guard's readied blow, overwatch) is a part with a handler on `Commit<V>` or `Done<V>` at `Side::Near`, and at most a larger `NEAR`; nothing in `bracket` changes. An aura that hurts on entering hears the step's Done at the tile it reached.
- `Attempt<V>` handlers become `Consider<V>` handlers (a rename, every part that answers today's Attempt); `Attempt<V>` is new and has only the last-chance parts.
- A price may be paid at the Commit: a discipline part that hears `Commit<Cast>` (actor side) and reacts with its payment pays it before the Attempt, so an interrupted or pinned cast has paid it. Agreed by the owner for blood casting (the cut is made to begin, and a caster it kills never casts); mana, scrolls and cooldowns stay paid in the Do. A discipline may split its price across both, which is where unorthodox ones find their costs and payoffs: the owner's example, a pyromancer's heat, is paid at the Commit while the cooldown starts only in the Do, so an interrupted cast has run hot but is not recharging. Not yet in any plan.
- An action answered at its Commit is considered twice. One that nobody answers is considered once, as today.
- A refusal at the Consider is free, at the Attempt it costs: a pinned mover loses its turn, so a pinned AI cannot try again in the same turn.
- `opportunity::punish` and its call from `bracket` go: the free blow is the `Opportunist` part's.

## Relations
- part_of [[Decisions]]
- amends [[0037-every-action-is-bracketed]]
- relates_to [[opportunity]]
