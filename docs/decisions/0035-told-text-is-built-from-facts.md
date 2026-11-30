---
permalink: roguelike/decisions/0035-told-text-is-built-from-facts
title: 0035-told-text-is-built-from-facts
type: adr
status: accepted
---

# 0035 — Told text is built from facts, by angle and role

Date: 2026-11-17 (docs/plans/telling.md)

## Context

The death screen's account is three fixed sentences with slots, and every later told line (an epitaph, what a person says) would be the same: one shape, the same words in the same order, noticed by the third death. The account must also stay legible: it is the game telling the player why they died, so it may never state something that did not happen.

## Decision

- [decision] **Told text is built in layers, each data.** *Facts* say what happened (code gathers them: `telling::Fact`, typed, with its numbers and a weight 0–100 for how much it mattered); *angles* say what a text is about; *fragments* word one fact in one *role* (headline, cause, aside, turn, close). A speaker picks an angle the facts support, a planner lays the facts out under it, a realiser joins the fragments. No fragment states a fact that is not among the telling's facts.
- [why] Building text in layers, since wording alone varies the words and keeps the shape.
- [decision] **The ledger keeps the last minute.** `telling::Ledger`, a saved part on the player, records each exchange where its why-line is built (`combat::announce`'s callers, `deal_damage`), each step in a fight, the state the fight began in, and a wear tally across fights. It reads the values the log prints, draws no randomness and changes no rule; only `telling::facts` reads it. Its exchanges clear 20 turns after the last hostile was in view, its tally when health is full.
- [why] What makes a death worth telling (three misses at good odds, a retreat that did not get far, a fight entered half dead) is gone the moment the log line scrolls away: the simulation keeps only the last blow.
- [decision] **Facts are stored, sentences are not.** A record keeps a death's facts and the telling's seed; the text is realised again when shown (as ADR 0026 keeps records as names).
- [why] A reworded fragment improves old accounts and cannot break a save.
- [decision] **A person has a pronoun** (`Pronoun`: she, he, they), chosen with the name and kept in the record; creatures are "it". This supersedes the look plan's "no pronoun for the character".

## Consequences

- Adding a fact is one enum arm, its gathering in `telling::facts`, and fragments for the roles angles ask of it; old angles need no change.
- The ledger is one more saved part to keep in step with combat: a new way to strike or be struck records an exchange where its why-line is built, or the facts miss it.
- Readings (`Favoured`, `Worn`, `Stayed`…) are judgements with thresholds in code; moving a threshold changes which angles fit, never the simulation.

## Relations

- part_of [[Decisions]]
- relates_to [[telling]]
- builds_on [[0026-legacy]]
