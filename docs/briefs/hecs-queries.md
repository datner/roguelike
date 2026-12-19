---
title: hecs queries
type: note
permalink: roguelike/briefs/hecs-queries
---

# hecs queries

A design brief, not a plan and not a rule: everything here is a proposal of mine (Claude, 2026-12-19)
for a design session to weigh and, if the owner takes it up, turn into slices. The ADRs and
invariants win over it. **Nothing below was compiled or run**; the engine names (`Command::Damage`,
`SpawnSeq`, `BpId`, `Game`) are guesses, and the hecs facts were read from the 0.11.1 source and docs.

## The question

How do `World::query` and `World::view` differ, what are the hecs types for, and how does a system
ask "the hurt goblins", "everything within 1 of the fireball", "every humanoid" in one readable line
without per-query helpers that nobody can maintain?

## What is true now (hecs 0.11.1)

- `query` returns a `QueryBorrow` and iterates every match, in arbitrary order. `view` returns a
  `ViewBorrow` and gives random access by `Entity` over one query. `query_mut` and `view_mut` take
  `&mut World`, skip the runtime borrow flags and cannot panic.
- Two live queries may alias a component only if no entity matches both; `with`/`without` make that
  provable. Otherwise the second `iter()` panics.
- `Batch` is a chunk of one query (`iter_batched`, for parallel iteration). `ColumnBatch` is a
  pre-built block of components for spawning. They share a name and nothing else.
- `Archetype` is the set of entities with exactly the same component types. Adding or removing a
  component *type* moves the entity; changing a component's *value* does not.
- `Entity` is a Copy handle with a generation: a stale one gives `Err`, never another entity's data.
- `spawn_batch` needs `I::Item: Bundle + 'static`, so an `EntityBuilder` result (it borrows the
  builder) cannot go through it. A data-driven blueprint spawns one entity at a time.
- `derive(Query)` needs the `macros` feature; the struct itself is the query item.
- The data files use `inherits`, not `extends`. Components merge by type down the chain and a
  child's component replaces the parent's whole (the Archer's `Skills` loses the goblin's `Dagger`).
  At runtime an entity is a flat component set: nothing says it descends from `Goblin`.

## Proposals

### Q1. Tags for kinds, one flag for a state

A marker authored in RON inherits down the chain, so `Goblin` in `Goblin.ron` is on the archer and
the shaman too: "is a goblin" is a tag filter, free after spawn. Tag each level worth querying
(`Humanoid`, `Goblin`, `Archer`). `Hurt` is runtime-only and costs an archetype move on each of its
two transitions, so add it only for a condition several systems ask about (hurt, asleep, fleeing),
and keep it equal to the data in one function. A one-off threshold stays a plain `.filter`.

### Q2. One query shape: `w.ids::<Filter>()`

The `collect`/`sort`/`map`/`collect` chatter lives in one place. A call site is `w.ids::<(&Hurt,
&Goblin)>()` and gets entities in spawn order. Most callers need nothing more: mutation goes through
commands that name an `Entity` (invariant 2), and borrowed items cannot outlive the guard anyway.
`derive(Query)` structs are for the few systems that read several fields.

### Q3. Sort only where order is observable

hecs yields arbitrary order, but the same history gives the same layout, so a replay is stable
without a sort. I could not tell from ADR 0006 whether invariant 5 asks for more; check it before
sorting every helper. Sort where order feeds rng draws or the order of deaths, as the example does.

### Q4. Blueprint chain as data, for the questions a tag cannot answer

A `BlueprintChain` (leaf first, `Arc`-shared per blueprint) lets `w.ids_of(goblin)` and
`w.is_a(e, humanoid)` work without authoring a tag per level. It is history, not state: a polymorph
leaves it stale, a tag does not. It is a runtime filter, with no archetype pruning, so use it for
tooling and rare questions. I called it a chain and not a lineage because the glossary's `lineage`
is the game's generations.

### Q5. A sorted side index when a query gets hot

A `BTreeMap<SpawnSeq, Entity>` is ordered by construction: no collect and no sort, and you can
push commands while iterating it. Its handler updates it, and death removes the entry. It replaces
the `Hurt` flag for that query, not both. The cost is keeping it in sync by hand.

### Q6. Spawning: reuse a builder, do not batch

A blueprint's component set is data, so `spawn_batch` does not fit and `ColumnBatch` needs a typed
column per component. A pack is small and a spawn into an existing archetype is an append. Reuse one
`EntityBuilder` for a pack, and never `spawn` then `insert_one` per component (each insert moves
the entity). Batch only for thousands of identical entities, and measure first.

## The example

```rust
//! Sketch, not compiled. Names in the game's own code will differ.
use hecs::{Entity, EntityBuilder, Query, Without, World};
use std::sync::Arc;

// ---- parts (each one is an entry in the closed component list) --------------------------
struct Humanoid;                  // static tags: authored in RON, inherited down `inherits`
struct Goblin;
struct Archer;
struct Dead;
struct Hurt;                      // dynamic flag: runtime-only, kept by `sync_hurt`
struct Health { current: i32, max: i32 }
#[derive(Clone, Copy)] struct Pos(i32, i32);
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)] struct SpawnSeq(u64);
#[derive(Clone, Copy, PartialEq, Eq)] struct BpId(u32);
/// Blueprint ancestry fixed at spawn, leaf first: [GoblinArcher, Goblin, Humanoid, Creature].
/// A value, not a type, so it never splits an archetype.
struct BlueprintChain(Arc<[BpId]>);
impl BlueprintChain { fn has(&self, id: BpId) -> bool { self.0.contains(&id) } }

enum Command { Damage { target: Entity, amount: i32 } }

// ---- the one place that sorts ------------------------------------------------------------
fn in_spawn_order(mut v: Vec<(SpawnSeq, Entity)>) -> std::vec::IntoIter<Entity> {
    v.sort_unstable_by_key(|&(s, _)| s);
    v.into_iter().map(|(_, e)| e).collect::<Vec<_>>().into_iter()
}

// ---- query sugar: owned result, so the QueryBorrow is gone before the caller's loop ----------
pub trait WorldExt {
    /// Entities matching the filter `F`, in spawn order.
    fn ids<F: Query>(&self) -> std::vec::IntoIter<Entity>;
    /// Entities built from a blueprint that descends from `ancestor`.
    fn ids_of(&self, ancestor: BpId) -> std::vec::IntoIter<Entity>;
    fn is_a(&self, e: Entity, ancestor: BpId) -> bool;
    /// Things with health within Chebyshev distance `r` of `centre` (the fireball's area).
    fn near(&self, centre: Pos, r: i32) -> std::vec::IntoIter<Entity>;
}

impl WorldExt for World {
    fn ids<F: Query>(&self) -> std::vec::IntoIter<Entity> {
        in_spawn_order(self.query::<(&SpawnSeq, Entity)>().with::<F>()
            .iter().map(|(s, e)| (*s, e)).collect())
    }
    fn ids_of(&self, a: BpId) -> std::vec::IntoIter<Entity> {
        in_spawn_order(self.query::<(&SpawnSeq, &BlueprintChain, Entity)>().iter()
            .filter(|(_, c, _)| c.has(a)).map(|(s, _, e)| (*s, e)).collect())
    }
    fn is_a(&self, e: Entity, a: BpId) -> bool {
        self.get::<&BlueprintChain>(e).is_ok_and(|c| c.has(a))
    }
    fn near(&self, c: Pos, r: i32) -> std::vec::IntoIter<Entity> {
        in_spawn_order(self.query::<(&SpawnSeq, &Pos, Entity)>().with::<&Health>().iter()
            .filter(|(_, p, _)| (p.0 - c.0).abs().max((p.1 - c.1).abs()) <= r)
            .map(|(s, _, e)| (*s, e)).collect())
    }
}

// ---- reading: one line each --------------------------------------------------------------
fn systems(w: &World, centre: Pos, goblin: BpId, cmds: &mut Vec<Command>) {
    let hurt: Vec<Entity> = w.ids::<(&Hurt, &Goblin)>().collect();   // the hurt goblins
    let humanoids = w.ids::<&Humanoid>();                            // goblins and anything else humanoid
    let archers = w.ids::<(&Goblin, &Archer)>();
    let plain = w.ids::<Without<&Goblin, &Archer>>();                // goblins that are not archers
    let descended = w.ids_of(goblin);                                // same as the tag, from the chain
    let _ = (humanoids, archers, plain, descended);                  // silence unused in the sketch

    // hurt one goblin: a command, never a write (invariant 2)
    if let Some(&t) = hurt.first() {
        cmds.push(Command::Damage { target: t, amount: 3 });
    }
    // fireball: everything with health within 1, the centre included, in spawn order
    cmds.extend(w.near(centre, 1).map(|t| Command::Damage { target: t, amount: 4 }));
}

// ---- writing: the only code that touches Health, so `Hurt` cannot drift ----------------------
fn apply(w: &mut World, cmd: Command) {
    match cmd {
        Command::Damage { target, amount } => {
            let Ok(mut h) = w.get::<&mut Health>(target) else { return }; // stale handle: ignore
            h.current = (h.current - amount).max(0);
            let hurt = h.current < h.max;
            drop(h);
            sync_hurt(w, target, hurt);   // a heal command calls this too
        }
    }
}

fn sync_hurt(w: &mut World, e: Entity, hurt: bool) {
    match (hurt, w.satisfies::<&Hurt>(e)) {
        (true, false) => { let _ = w.insert_one(e, Hurt); }
        (false, true) => { let _ = w.remove_one::<Hurt>(e); }
        _ => {}
    }
}

// ---- spawning: one builder reused for the pack; position and rolls from the game's rng ------
fn spawn_pack(g: &mut Game, bp: BpId, around: Pos, n: usize) -> Vec<Entity> {
    let mut b = EntityBuilder::new();
    (0..n).map(|_| {
        let at = g.free_tile_near(around);          // draws from g.rngs, never rand::rng()
        g.blueprints.fill(bp, &mut b);              // resolved components + BlueprintChain
        b.add(at);
        b.add(SpawnSeq(g.next_seq()));
        g.world.spawn(b.build())                    // equipment is spawned and equipped after
    }).collect()
}
```

## Not verified

- No line of the example was compiled. Least certain: `ids` with a generic `F` under `with::<F>()`,
  reusing an `EntityBuilder` after `spawn` (I believe hecs clears it, but did not check), and
  whether `SpawnSeq` is `Copy + Ord`.
- Whether the engine already records a blueprint id on spawned entities.
- Whether archetype pruning by `Hurt` beats a linear `Health` scan at this game's population. No
  measurement; a 10k-goblin microbenchmark would settle it.
- What ADR 0006 asks of queries that feed commands (Q3).

## Open

- Which levels get an authored tag (`Humanoid`, `Goblin`, `Archer`), and who owns the list.
- `Hurt` flag, sorted index, or neither, once a per-turn query shows up in a profile.
- Whether `BlueprintChain` is worth carrying on every entity, or tags alone are enough.

## Relations

- relates_to [[Closed lists stay closed]]