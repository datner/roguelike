---
title: hecs part access
type: note
permalink: roguelike/briefs/hecs-part-access
---

# hecs part access

For the planner of [[game-split]]. The Part access decision (plan lines 97-98, 242, 248) rests on two claims about hecs 0.11.1 that do not hold. This brief gives the background, what is wrong, and a corrected shape. Nothing here was compiled: it is from reading `hecs-0.11.1` and `hecs-macros-0.11.2` under `~/.cargo/registry`, and from Bevy's docs for the comparison.

## Background

- hecs checks borrows at run time. `World::get::<&mut T>`, `query::<&mut T>` and `view::<&mut T>` all take `&self`, so `&GameState` has never meant read-only today (`game/src/base/health.rs` reads and writes through one call, `state.world.get::<&mut Health>(e)`).
- `QueryShared` is a marker trait on queries that yield no `&mut`. It is implemented for `&T`, `Entity`, `Option`, `Or`, `With`, `Without`, `Satisfies`, and tuples whose members all have it. It gates `View::get(&self, e)` (and `ViewBorrow`, `PreparedView`).
- With `&World` an item always borrows from a guard (`Ref`, `ViewBorrow`, `QueryOne`). Bare `&T`/`&mut T` come back only from `&mut World`: `query_one_mut`, `view_mut`.
- The run-time design pays off where access is data-dependent and there is no scheduler (a loop iterating chasers, looking up each target's other parts, hurting it). Invariant 2 (mutation through the command queue, never while iterating) forbids that pattern here, so the repo gets little from it and pays for it in the awkward `&World` read path.
- Bevy proves disjointness in the system signature at startup (`Without`, `ParamSet`, collect then apply). That buys parallelism and no late panics; neither matters to a serial, ordered, deterministic loop.

## What the plan gets wrong

1. **`GameState::read::<Q>(&self, e) -> Option<Q::Item<'_>>` cannot be written.** The guard would be a local of `read`, and the item cannot outlive it. A closure form `read(e, |item| ..)` is possible but needless (see below).
2. **A `#[derive(hecs::Query)]` struct is never `QueryShared`.** The derive emits `Fetch` and `Query` only. The plan's `Wounded` has `&mut` fields, so it could never go through `read`. Plan line 242 already says "confirm; if not, block": it is not.
3. **`EntityView::query::<Q: QueryShared>`**: the bound is correct and needed, because hecs's own `EntityRef::query` has no bound and would take `&mut` on the read side.

## Corrected shape

Readers never name a query. They ask one entity for typed parts:

```rust
impl GameState {
    pub fn entity(&self, e: Entity) -> Option<EntityView<'_>>;        // wraps EntityRef
}
impl EntityView<'_> {
    pub fn get<T: Component>(&self) -> Option<Ref<'_, T>>;           // calls inner.get::<&T>() itself
    pub fn has<T: Component>(&self) -> bool;
}

pub fn is_wounded(state: &GameState, e: Entity) -> bool {
    let Some(guy) = state.entity(e) else { return false };
    let Some(h) = guy.get::<Health>() else { return false };
    let t = guy.get::<Toughness>().map(|t| t.0).unwrap_or_default();
    h.current < h.max - t
}
```

- `get` is generic over `T: Component`, **not** over hecs's `ComponentRef`. Otherwise `get::<&mut Health>()` compiles and the read side can write. The plan's `get::<&T>` wording should change.
- Several `Ref`s of different parts may be alive at once; `Ref<T>` cannot become `&mut`. Guards stay local, as the plan already says.
- Writers use `Resolve::parts::<Q: Query>(&mut self, e)` over `query_one_mut`: bare `&mut`, no guard, no run-time check. `derive(Query)` structs like `Wounded` belong here only.
- Drop `GameState::read::<Q>`. If a generic `Q` read is kept anywhere, it must be `Q: Query + QueryShared`, and then only tuples and `Option`s of `&T` qualify (or a hand-written `unsafe impl QueryShared`, which I would avoid in `game`).
- The compile-time "readers cannot write" guarantee holds only while `world` is private and `entity`/`part` are the only `&GameState` paths. State that condition in the ADR.

## Newtype ergonomics

Parts are mostly newtypes (`Toughness(1)` in RON, which reads well; do not change them to named fields). Rust has no `_.0`, so the call sites repeat `|t| t.0`. Options, in order of cost:

1. `.map(|t| t.0).unwrap_or_default()`: no new code; says "absent means zero".
2. `Deref` on the newtype: shorter but `**t` is cryptic and hides the type. Not recommended.
3. A `Scalar` trait: `trait Scalar: Component { type V: Copy + Default; fn value(&self) -> Self::V }` with one macro line per part, and `EntityView::val::<T: Scalar>() -> T::V`. Then `guy.val::<Toughness>()`. It also states "missing means default" once, where the plan counts six spellings across ~880 `get`s. Worth it only if many parts are plain scalars; it is a trait over parts, not a system registry, but it is the planner's call against [[Closed lists stay closed]].

## Changes for the plan

- Line 97: replace `read::<Q>` with `entity(e) -> EntityView` and typed `get::<T>`; keep `Resolve::parts::<Q>` and `derive(Query)` for writers.
- Line 98: state the private-`world` condition.
- Line 242: replace "confirm a derived shape implements `QueryShared`" with a `compile_fail` test: `EntityView::get::<&mut Health>` and a `&mut` read do not compile.
- Line 248: the ADR lists `EntityView` and typed `get`, not `QueryShared` reads.
- Decide whether to add `Scalar`/`val`.

## Not verified

- Nothing compiled, including `Ref<'_, T>` lifetimes on `EntityView::get` and the `compile_fail` test.
- Whether `unsafe` is lint-forbidden in `game` (matters only for hand-written `QueryShared`).
- Whether `derive_more` is already a workspace dependency.

## Relations

- relates_to [[game-split]]
- relates_to [[hecs queries]]
- relates_to [[Closed lists stay closed]]