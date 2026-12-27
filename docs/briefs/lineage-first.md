---
title: Lineage first
type: note
permalink: roguelike/briefs/lineage-first
---

# Lineage first

A design brief, not a plan and not a rule: everything here is a proposal of mine (Claude, 2026-12-17)
for a design session to weigh and, if the owner takes it up, turn into slices. The GDD, bible and
ADRs win over it. The companion brief is [[The naive line]].

## The question

The premise is a lineage rhythm: meet your own past, wrongly, again and again. How is that rhythm
made to arrive in hours instead of at 0.4, without breaking the rule that a lineage gains knowledge
and options, never flat power?

## What is true now

- The bet is unbuilt ("none of it is built yet: what exists is the tactical base under it",
  `docs/roadmap.md`, The bet).
- A full life is 6-10 hours, 8-15 dives; the first ending is targeted within three lives
  (`docs/gdd.md`, Pacing).
- A dive may start at any way-landing reached - the GDD states the rule - but "every dive starts at
  floor 1" is what is built (`docs/gdd.md`, Dives).
- What a life leaves is read at camp: ruins, memoirs, journals. Nothing of a predecessor is met in
  the dungeon.
- The 0.4 edition holds judgement, tellers, settlers, creeds, remains, heirs, understandings.

## Proposals

### C1. Build the way-landing start (a gap, not a suggestion)

The GDD already has the rule; the code has floor 1 every time. It is the cheapest change with the
largest effect on the premise: a character can dive where it last got to, so a bottom is reachable
in one session, the phase wheel matters, and death costs a stretch rather than everything.

What it needs: a saved set of landings reached per character (or per lineage) and a camp choice
before a dive; the GDD says the phase turns on coming home, so the cost of using it is already
designed. Open: whether reached landings are the character's or the lineage's.

### D1. Remains where they fell, with a stake

The GDD already says "the last life's remains are placed where it ended" and that a life leaves at
most a handful of remains chosen by renown. Today the remains are at camp only. Put one in the dive:

- one remains per record, at the floor where it ended (a floor is rerolled each dive, so it is a
  depth, not a tile: stamp it in a vault or place it on arrival if the depth matches - an open
  design question);
- a choice with a stake: take what is left (the gear, at some risk), bury it (a small boon, a
  reputation), or leave it;
- the words from `telling` (a name, a life, maybe the wrong version of it).

It needs no settlers, judgement or factions, and it turns "the place remembers" into something met
underground. It is the single change I would fight for first after C1.

### E1. One camp person, with a wrong tale

The smallest version of tellers and settlers: one figure at camp with a reason, a belief and a tale
about a past life that is wrong. Cheapest form, no talking system needed: a camp *place* (the GDD's
"the teller is a place") that tells on homecoming - a storyteller's stump, an inn's rumour mill -
speaking through `telling` from the record as it looked to them. Talking can come later; this only
needs a place, a belief and a line.

### F1. A shorter life

The one I would argue hardest. 6-10 hours a life and an ending three lives in means the lineage
pattern is felt over weeks. Options, in rising boldness:

- keep the life but make the first ending reachable in one or two dives (depends on C1);
- shorten a life to 2-4 dives and move the Pacing table with it (a design change, committed with
  its reason);
- a "quick lineage" mode with short lives, beside the full one, measured with the rest.

What it costs: renown, mentor ageing, the gap and the legacy numbers were sized to the long life.
What it buys: death becomes the rhythm instead of a setback, and a second life can meet the first
inside an evening - which is the premise.

## Keeping the docs honest (beside both)

The audit found drift: counts stale against `data/`, `term` alive in ADRs after its deletion, the
`Ctx` described three ways, an ADR index missing entries, the GDD's "[Claude] lines are all
relisted" promise broken. Two habits would stop it: a generated "current state" page per system
(so the Now lines are written once), and a rule that a change updates the one line it invalidates
in the same commit. The brief is not a plan; it is the reason a docs slice is worth writing.

## Explicitly rejected

- **Immortality.** It deletes the line, the only structure the game has. Death can get cheaper
  (shorter lives, more inheritance), never go.
- **A Balatro-style pivot.** It throws away the map, the combat, the bench and the setting for a
  loop that does not carry what is distinctive. What is worth stealing is legibility: a build you
  can see as combining pieces.
- A fourth dungeon, more phases, an engine move, more frontend polish: all wait on the dive.

## Wildcards worth entertaining

- A light **camp layer** (trade, opinion, people arriving and leaving): the bible's "Those who
  wait" supports it, but it is a second game; after the first is fun.
- **Release the alpha to three friends** as soon as the 0.1 gate is close; their confusion is data
  no agent gives.
- **`lineage-bot`**: five lives in a row, reporting whether the third life meets something the
  first caused. The only automated judge of the actual bet.
- **Kill the phase chooser sooner**: waiting for a phase is the anti-pillar; the turning wheel is the
  design.

## What a plan must produce

For each proposal: a slice with its tier, `Scout:` queries where it touches code, tests, a
`Done when:` a tool decides, and `## Connections`. C1 and D1 touch dives and legacy; F1 touches the
GDD's Pacing table (owner's call); E1 touches telling and camp.

## Settled with the owner (2026-12-17/18)

The design session's answers. The lineage-first plan (`docs/plans/lineage-first.md`, 2026-12-18) took them over: its Decisions win over this list.

- Landings are the character's.
- Remains may hold gear: reaching where a predecessor fell is the cost, so it breaks no rule.
- **Holds.** A consumable is spent *on* a landing, so that character may start any later dive there. One verb, one noun per dungeon (a rope in the caves; a postern key in a castle), so each dungeon keeps its character and the player learns one thing. Scarce, not rare; the inn sells them (`prosperity`). **A hold dies with its character** (owner, 2026-12-18): the next character cannot start there, because reaching a predecessor's body is the cost of what it left, and a fresh character rarely reaches that depth anyway. `[Claude]` The hold can stay in the dungeon as a sign: a frayed rope at the landing tells the next character how deep someone got. It shows where, but is no start.
- **F1 waits** for lineage-bot's numbers: shortening the life moves the Pacing table and the legacy numbers, and early lives are already short.
- **The prosperity loop** comes first, behind a camp-growth plan: `docs/plans/prosperity.md`.
- **The one-armed man and his friend** went down together; the friend died in the cave ape's den; the man lost his arm and ran, ashamed of leaving his friend. In the den: the friend's remains and locket, and the man's severed hand with its ring. The man's draft lines, the sabre beside the ape and "a goblin took it" are `[Claude]` drafts and may be rewritten.
- **The woman** is his wife or kin, come looking for *him*. She arrives after the first character's first homecoming, or at the next life's start if that character never came home. She stays because the dungeons pay and keeps the lean-to that becomes the camp's first inn.
- **He comes back when the lean-to becomes an alehouse**, drawn by its fame on the roads, as the camp's trader. He tells her a lie about his friend's death, or nothing.
- **Exposing him** (the locket, the hand, or "I saw him leave", which only the first character can say) throws him out: the camp loses its trader. She stays a few months, then runs away without a word: she leaves at the first homecoming after a medium-or-longer gap, or after a few homecomings, whichever comes first (cycles, not dates; the player never sees a count). **Her inn then stands empty** for a few homecomings or until a gap, and a stranger takes it up: a random keeper, not someone from the story (owner, 2026-12-18). `[Claude]` While it is empty, the inn sells nothing (no holds), lends nothing, and the purse is held untouched; there is still always an inn.
- Every evidence and tale is optional: unengaged, the story still moves with the gap.

## Found while building slice 4 (2026-12-28)

- She is `Kept.keeper: Option<u64>` (`game-core/src/base/state/mod.rs`), carried by `Lineage.keeper` (`game/src/base/legacy.rs`, `end`). `None` is an inn nobody keeps: it is silent and refuses the box. Slice 5's empty inn can be that same `None`, and a stranger another seed; `keeper::arrive` would then need a reason not to bring her back.
- `keeper::arrive` sets it (called by `dive::ascend` and `start::new_of`), `keeper::place` stands her in `prosperity::inn_corner` from `populate`, `keeper::greet` and `of_fallen` are what a new life hears.
- A next life may find no inn (nobody ever came home, so no cycle raised it): `prosperity::raise_inn`, from `legacy::after_gap`.
- `dive::ascend` lays the camp floor after `prosperity::cycle`. Before this slice it laid it first, so what a homecoming raised had furniture and no walls until the next visit.
- Talking by bumping does not exist; her note shows through look. Asking the one-armed man (slice 5) needs a verb.
- `fixtures/data` has no inn (no `prosperity.ron`, older `households.ron`), so no committed shot can show her until a full `scripts/fixtures.sh`; copying single telling files fails to load. Her homecoming was seen in a temporary shot on live `data/`: play `first_floor`, set the player's tile to `StairsUp`, `Ascend`.

## The lineage bot (slice 6, built)

- `game/src/balance/life.rs` (`life`) plays one life; `bench/src/lineage.rs` chains five through `legacy::end` and `camp::layout`. Counters are `Kept.met_remains`/`met_signs`, set in `remains::lay`. Slice 5 adds the man's count there the same way.
- On the shipped data (2026-12-28) later lives reach the remains ~70% of the time, but signs and held starts read 0%: a competent origin build dies around floor 2-3 and a hold lies on floor 5 of the Caves (`data/dungeons/Caves.ron`, IronPiton). The path is driven only by the `sabre (competent)` test in `life.rs`.
- The bot comes home at the first landing, then one landing deeper each dive, and gives a life up after 8 dives.

## Open questions for the owner

- Whether this plan jumps the roadmap queue: answered for camp-growth (it goes first, 2026-12-18); lineage-first follows prosperity.

## Sources

- `docs/gdd.md` (Pillars; The core loop; Dives; Legacy; Camp; Pacing; The first dive)
- `docs/bible.md` (Themes; How story reaches the player; Those who stay)
- `docs/plans/legacy.md`, `dives.md`, `depth.md`, `longer-floors.md`, `telling.md`, `first-hour.md`
- `docs/roadmap.md` (The bet; Editions; Next)
- `docs/decisions/0026-legacy.md`, `0035-told-text-is-built-from-facts.md`

## Relations

- part_of [[Plans]]
- relates_to [[gdd]]
- relates_to [[bible]]
- relates_to [[roadmap]]
- relates_to [[legacy]]
- relates_to [[dives]]
- relates_to [[telling]]
- relates_to [[On the game as it stands]]
- relates_to [[The naive line]]
