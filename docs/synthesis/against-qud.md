---
title: Against Qud
type: synthesis
checked: 2026-12-22
permalink: roguelike/synthesis/against-qud
---

# Against Qud

How this game's engine departs from Caves of Qud's, and what each departure gained and gave up. My reading on 2026-12-22, never a rule; the ADRs win where it disagrees with them. Qud facts come from its modding wiki and patch notes (sources below), not its code; the points marked unconfirmed are inference.

[conclusion] The game traded Qud's openness and immediacy (open part classes, handlers that write at once) for compile-time guarantees (one writer, exhaustive closed lists, deterministic replay); the price is ceremony per verb and coupling that shows at compile and build time, which is why its crates are hard to cut where Qud has none to cut, while Qud pays in run-time ordering bugs, save breakage and a "layer cake" of event systems.

[source] "Qud-style parts react to events and change other entities" is the baseline the command queue departs from: handlers read, commands write - docs/decisions/0002-command-queue.md (Context, Decision).
[source] Mutation is a capability, `Resolve`, only appliers get it; handlers hold `&GameState` and a queue - docs/decisions/0047-part-access-and-mutation.md (Decision).
[source] Every action runs as a bracket; Do is the one place that mutates - docs/decisions/0037-every-action-is-bracketed.md, docs/events.md (The bracket).
[source] Handlers register per event type and component, with a side and a priority from `prio.rs`; reactions drain after commands - docs/events.md (Events and handlers).
[source] `Command`, the component list, `Blueprints` and `Rngs` stay closed; no registry, no `Box<dyn …>` - docs/decisions/0046-game-crates-and-layers.md (Decision), docs/memory/closed-lists-stay-closed.md.
[source] One RNG stream per subsystem, ties on `SpawnSeq`, durations as timestamps - docs/decisions/0005-rng-streams.md, docs/decisions/0006-time-model.md.
[source] Two thirds of game commits edit shared vocabulary, and the systems form cycles a crate cut must break first - docs/briefs/system-hierarchy.md.
[source] Qud: parts are open C# classes (`IPart`); string events and typed pooled MinEvents; handlers mutate inside the call and `false` stops later parts - wiki.cavesofqud.com/wiki/Modding:Events, Modding:Parts.
[source] Qud: handler order is the part list's, with priorities added late; the old ordering was a "frequent issue" fixed "hackily", and part priority also changes save order - wiki.cavesofqud.com/wiki/User:Armithaig/Spring_Molting_Moddability.
[source] Qud: time is action points run by `ActionManager` in segments (`EndSegmentEvent`); `Brain` gives goals - wiki.cavesofqud.com/wiki/Modding:Turns,_Segments,_and_Actions, Modding:Creature_AI.
[source] Qud: seeded RNG channels, but AI "takes combat actions less deterministically"; replay is not a stated goal - wiki.cavesofqud.com/wiki/Random_number_generation, Version_history/2017.
[source] Qud: hand-written component serialization; adding fields "historically" corrupted saves, hence `IScribed*`; unknown parts drop on load - wiki.cavesofqud.com/wiki/Modding:Serialization_(Saving/Loading).

## Departures

| | Qud | here | gained | gave up |
|---|---|---|---|---|
| Mutation | handlers write mid-event | handlers read, appliers write (ADR 0002, 0037, 0047) | one mutation point to log, replay, test; explicit cascades; no half-applied state seen | a handler can't read back what it did: sequential logic becomes a command pipeline with drains (`time::next_command`); the bracket, `Verb`/`Rules`, `Resolve` |
| Extension | open classes, mods add parts and events | closed lists (ADR 0046) | missing arm is a compile error; every system named in one file; exhaustive saves | adding by addition and mods; a new verb edits core, and the list rebuilds with its payloads |
| Ordering | part-list order, priority bolted on | registry by event type and component, side, `prio.rs` | ordering designed in, no save-order coupling | little |
| Determinism | seeded, varied on purpose | a rule (ADR 0005, 0006) | reproducible bugs, the balance bench, reload-stable play | a standing tax: no `HashMap`, ordered iteration (ADR 0047's 162 queries) |
| Time | action points in segments | energy, the clock jumps to the next due timer or actor | speed | per-segment events and a reality bubble (deferred, ADR 0006) |
| Saves | hand-written, tolerant of missing parts | serde over the closed component list | no serialization code | dropping a component without a migration (moot until mods or kept saves) |

## Caveat

[caveat] Qud's side rests on its wiki, patch notes and one developer post, not its code or Bucklew's IRDC 2015 talk; its turn events (`BeginTakeAction`, `CommandTakeAction`) and goal API are unconfirmed.
[caveat] "Hard to cut" is measured for this game only; Qud's build cost was never measured here.

## Relations

- synthesizes [[0002-command-queue]]
- synthesizes [[0005-rng-streams]]
- synthesizes [[0006-time-model]]
- synthesizes [[0037-every-action-is-bracketed]]
- synthesizes [[0046-game-crates-and-layers]]
- synthesizes [[0047-part-access-and-mutation]]
- synthesizes [[events]]
- synthesizes [[Closed lists stay closed]]
- relates_to [[game-split]]
