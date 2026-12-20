---
permalink: roguelike/decisions/0047-part-access-and-mutation
title: 0047-part-access-and-mutation
type: adr
status: accepted
---

# 0047 — Parts are read through typed reads and written through `Resolve`, by their owner

Date: 2026-12-20

## Context

hecs checks borrows at run time, and `World::get::<&mut T>` takes `&self`, so `&GameState` has never meant read-only: any handler can write any part. About 880 one-part `get`s each handle absence their own way, and 162 queries iterate in hecs's archetype order, which a save does not keep. Splitting `game` into crates (ADR 0046, plan `game-split`) needs a seam that the type system closes, because Rust has no friend crates: a `pub` mutator in core would be open to every crate above it. This ADR records the plan's Cutting the giant and Part access decisions; slice 5 built the API and converted `health` and `GameState::spawn` as the template.

## Decision

- [decision] **Mutation is a capability, `Resolve`, and only appliers get it.** An applier (a command's Do) takes `&mut Resolve`. A handler (an event handler, a Consider or Attempt hook) keeps `&GameState` and its output queue, reads, and pushes commands. `Resolve` has only these primitives: `parts`, `give`, `give_all`, `exchange`, `take`, `forget`, `spawn`, `drop_entity` and `push`. No command's Do is a `Resolve` method: an applier that wants damage pushes `Damage`, so its Consider and Attempt still run. Random draws take `&mut Rngs` explicitly. A world under construction (generation, populate, load) is built through core's `Building`, which only those paths construct. The bracket's Do is `Resolve`'s only constructor once slice 7 lands; until then an owner builds one over its `&mut GameState`.
- [why] A capability whose constructor is private to core is the type system's own way to keep ADR 0002 and 0037's seam closed across crates, with no check script that could drift.
- [decision] **Readers ask one entity for typed parts.** `GameState::part::<T: Component>(e) -> Option<Ref<'_, T>>` reads one part. `GameState::entity(e) -> Option<EntityView<'_>>` serves a reader that asks one entity several questions; its `get::<T>()` and `has::<T>()` are typed the same way. Both are generic over `T: Component`, never over hecs's `ComponentRef`, so `get::<&mut Health>` does not compile (`compile_fail` doctests in `game/src/state/read.rs`). A `Ref` is a borrow guard: it stays a local value, never stored or returned. There is no generic read over a query type and no `QueryShared` bound: from `&World` every query item borrows a guard that would be a local of the read, and `derive(Query)` never implements `QueryShared` (`docs/briefs/hecs-part-access.md`).
- [why] Typed `get` over `Ref` is what hecs supports from `&self`. It makes "handlers read and never write" a compile error **as long as `world` is private and `part` and `entity` are the only `&GameState` paths**. That holds from the contract slice (game-split slice 12) on; until then `state.world` is the open path the ratchet below retires.
- [decision] **Writers take a query through `Resolve::parts::<Q: Query>(e)`.** It runs over `query_one_mut`, so it returns plain `&mut` with no guard and no run-time check. A rule writing more than one part names its shape once with `#[derive(hecs::Query)]` (`health::Hurt`); one part is `parts::<&mut Health>(e)`.
- [why] A named shape says which parts a rule touches and which it may lack (`Option`), in one place.
- [decision] **Every part with rules has one writer module, listed in `scripts/owners.tsv` (`part`, `module`, `why`).** Only the owner's files and tests may name `&mut Part`; others change it through the owner's named verbs (`health::take`, `heal`, `fill`). The `units` step checks it by text. A part missing from the list has no owner restriction yet. This generalises ADR 0043.
- [why] Across crates the compiler cannot say "only `game-combat` may write `Health`"; a closed list and a text check say it, as the other closed lists do.
- [decision] **Death is queued by `Health`'s owner.** `health::take` pushes `Die` when health reaches 0, and `Damage`'s Do no longer does. The queue stamps its cause with the running `Damage`, and it still lands before `Done<Damage>`, so a killing blow's on-hit effects fizzle.
- [why] With one writer, "after the write" and "when health hits 0" are the same moment, with no watcher.
- [decision] **Reads go through `Reads<'a>`, a copyable view of `&'a World` that only core builds** (`Reads::of`, `GameState::reads()`). Read helpers take `reads: Reads<'_>` by value, so appliers, handlers (`Ctx`) and perception (`Sight`) call the same helpers; `GameState::part`, `entity` and `select` are shortcuts to `reads()`. Added by game-split 6b (`faa88e6`) after helpers taking `&GameState` broke every caller that held only a `&World`.
- [decision] **Iteration goes through `select::<Q: Query + QueryShared>()`, in `SpawnSeq` order;** a loop that pushes commands collects first. `select` returns `Select`, a wrapper over hecs's `QueryBorrow` of `(&SpawnSeq, Q)` whose `with`/`without` keep the hecs chain and whose `iter` collects and sorts by `SpawnSeq` (game-split slice 7, which removed `ids`). `Ctx` and `Sight` hold `reads: Reads<'a>`, not a `&World`.
- [decision] **The verb trait splits: `Verb` keeps the data, `Rules<V>` the rules; the bracket is `bracket::<V, R: Rules<V>>` and builds the `Resolve`.** `Rules` holds `on`, `how`, `cost`, `ask`, `settle`, `unreachable`, `provokes` over `&GameState` (`Reads` once converted) and `act` over `&mut Resolve`. `ViaVerb` forwards to the methods still on `Verb`, `act` through `Resolve::state_mut`; every routing arm is `bracket_via` (`bracket::<_, ViaVerb>`) until its group slice writes a `<Verb>Rules`. Bookkeeping commands run through `fn(&mut Resolve, Command)`. `Resolve::new` is visible only inside `base` (game-split 7).
- [why] The orphan rule keeps a verb's rules in core while they are `Verb` methods; a trait on a unit type local to the system crate is where they can leave, and the bracket stays the one constructor (T89, 2026-12-20).
- [why] ADR 0006 and 0008 keep turn order and saves free of hecs ids and archetype layout. A game saved and reloaded can otherwise iterate differently from one played straight through.
- [decision] **Holding is part of the API (game-split 7b).** `holding` lives in `base/`; its mutators `attach`, `detach`, `stow`, `unstow`, `put_on` and `take_off` are private functions over a `World`, exposed only as `pub(crate)` primitives on `GameState` (beside `give`) and, delegating to them, on `Resolve` and `Building`. The reads `attached` and `carried` take `Reads`. `Reads::len` counts entities (no `contains`: `reads.entity(e).is_some()`). `Blueprints::builder`, `spawn_id` and `spawn_held` are an inherent impl in `base/spawning.rs`, and `base::scratch::Scratch` (`new`, `spawn(&Blueprints, id)`, `reads`, `clear`) is the one throwaway `World` for previews (`rating::ratings`, the blueprint tests), so no code outside `base` passes a `&mut World` for holding or spawning. `ammo::return_nocked` takes `&mut GameState` over the primitives; piece 8b makes it an applier helper over `&mut Resolve`.
- [why] Callers keep their borrows and have one implementation to change; the type system, not a check, keeps the bare `World` inside `base`.
- [decision] **`base/health.rs` holds only `Health` and `BaseHealth`; the health rules (`start`, `take`, `heal`, `fill`, `refresh`, `from_toughness`, `hurt`, recovery) are `game/src/health.rs`,** the `Health` row of `owners.tsv`. Their edges to `skill` and `verbs` leave `base` with them.
- [decision] **Part sets built in code are bundles.** What `GameState::spawn` adds to a blueprint's parts goes into the `EntityBuilder` before the entity exists, so it lands in its final archetype at once: registration (`SpawnSeq`, `Energy`) and each owner's start bundle (`health::start`'s `Hardy`, `rest::start`'s budget, `laid::start`'s `Lasts`, `skill::start`'s `Spark`). Only what needs the entity's id comes after it exists: its held things and its timers. Replacing one part with another is one `exchange`.
- [why] Each part added after spawning moves the entity to a new archetype, and each `start` decided alone what a living thing carries.
- [decision] **Expand, migrate, contract.** The new API lives beside `state.world`, which stays `pub(crate)` until no module outside `base/` names it. `scripts/world-uses/<group>.tsv` (one file per group of slices 8 to 11) ratchets the uses down. The `units` step fails on an unlisted use, on a count above the listed one, and on a count below it that the file was not lowered to.
- [why] Nothing is ever broken in between, and an empty ratchet proves the contract slice is safe.
- [decision] **A missing capability is a core edit or a block, never a workaround.** `scripts/core-api.txt` holds the read API's and `Resolve`'s signatures, and the `units` step fails when it differs, so every widening is one reviewed line. A builder who needs a capability the API lacks blocks. A bookkeeping command that only sets a part, a `.clone()` past a borrow, a system sorting its own query and an owner exception are all workarounds. `scripts/modgraph.sh --pressure` counts the quiet ones; widening the API more than twice in a plan means the primitives are wrong.
- [why] A private `world` makes a gap loud only if nobody routes around it, and every route around it compiles.

## Consequences

- hecs's `macros` feature is on (shapes, bundles); its `serde` feature replaces `row-serialize`, which the save needed only for `Entity: Serialize`.
- `Resolve` is `pub(crate)` while `Spawn` and `Command` are; the lift to `game-core` (slice 13) makes it `pub` with its constructor still private to core.

## Relations

- relates_to [[game-split]]
- relates_to [[0046-game-crates-and-layers]]
- relates_to [[0043-one-writer-per-component-with-an-invariant]]
- relates_to [[0037-every-action-is-bracketed]]
- relates_to [[0006-time-model]]
- relates_to [[0008-save-games]]
