---
title: spatial-index-sync
type: note
permalink: roguelike/research/spatial-index-sync
---

# Keeping a tile index in step

How games and engines keep a tile-to-entity index in step with where entities are, what drift they
report, and how they keep it deterministic across a save. Read before changing `Stands`, `Position`
or who may write them. Gathered 2026-12-25. Storage is in [[spatial-state-in-games]]; derived
per-tile data is [[derived-tile-caches]]. The design that used these is the brief [[space-api]].

## An ordered truth and an index rebuilt from it

- [mechanic] Cataclysm: DDA's `creature_tracker` keeps `monsters_list`, a spawn-ordered vector, as authority and `monsters_by_location`, an `unordered_map` keyed by absolute position, as the index; the index is annotated `NOLINT(cata-serialize)` so it is never saved — https://raw.githubusercontent.com/CleverRaven/Cataclysm-DDA/master/src/creature_tracker.h
- [mechanic] Its API is `find(pos)`, `add(critter)`, `update_pos(critter, old, new)` (erase the old key, insert the new), `remove(critter)`, `creature_at<T>(pos)`, `for_each_reachable(origin, fn)` and `rebuild_cache()`, which clears the map and refills it from the vector — https://raw.githubusercontent.com/CleverRaven/Cataclysm-DDA/master/src/creature_tracker.cpp
- [mechanic] Cataclysm's `temporary_id(creature)` is an index into the vector, documented to remain valid through a save and load — https://raw.githubusercontent.com/CleverRaven/Cataclysm-DDA/master/src/creature_tracker.h
- [mechanic] Cataclysm's `kill_marked_for_death()` copies `monsters_list` before iterating so splitters can add creatures, and `add()` refuses to reorder (its comment: "that would change the `monster` order and could segfault") — https://raw.githubusercontent.com/CleverRaven/Cataclysm-DDA/master/src/creature_tracker.cpp
- [mechanic] NetHack's `find_lev_obj()` rebuilds `level.objects[x][y]` from the saved chain and each object's own `ox, oy` — https://raw.githubusercontent.com/NetHack/NetHack/NetHack-3.7/src/restore.c
- [mechanic] Factorio saves entities in the reverse of their list order so load restores the order, saves pointers as ids restored after load, stages deletions until everything is loaded, and re-inserts entities whose bounding box no longer fits the saved chunks — it rebuilds the index and does not trust it — https://gist.github.com/Rseding91/a309cf0a30782a2e96ef081c39326f42
- [mechanic] Factorio states the requirement and tests it: saving, exiting and loading "shouldn't change any observable behavior", needed for multiplayer join and replays — https://www.factorio.com/blog/post/fff-270

## Drift

- [mechanic] Cataclysm's `remove_from_location_map` falls back to a linear scan of the hash map when a critter is not at its recorded key: a hand-kept index disagreed with its entity often enough to need a fallback — https://raw.githubusercontent.com/CleverRaven/Cataclysm-DDA/master/src/creature_tracker.cpp *(read from a header and source fragment; not run)*
- [mechanic] The Rust Roguelike Tutorial rebuilt its spatial index every frame (`clear`, `populate_blocked_from_map`, then `index_entity` per entity), and its AI patched `blocked` by hand between rebuilds — "it simply unsets `blocked`; if for some reason the tile were still blocked, the result would be incorrect" — https://bfnightly.bracketproductions.com/rustbook/chapter_57a.html
- [mechanic] The tutorial's fix made `blocked` two derived bools set by the same pass that indexes, so no caller toggles it: "Automatic is good: there are fewer opportunities to shoot one's foot!" — https://bfnightly.bracketproductions.com/rustbook/chapter_57a.html
- [mechanic] The tutorial hides the index behind module functions and exposes a tile's contents only through a closure (`for_each_tile_content(idx, f)`), because returning a lock "leaks too much implementation detail from an API" — https://bfnightly.bracketproductions.com/rustbook/chapter_57a.html
- [mechanic] DCSS re-syncs a creature's stored position with `set_position()` immediately after swapping two grid entries — https://grep.app/api/search?q=env.mgrid%28&filter[repo][0]=crawl/crawl

## Hooks and observers

- [mechanic] Bevy's component hooks (`on_add`, `on_insert`, `on_discard`, `on_remove`) list "maintaining indexes, like a spatial index" as their use, allow one hook per component kind, and the example's header says to prefer change detection or events where possible — https://github.com/bevyengine/bevy/blob/main/examples/ecs/component_hooks.rs
- [mechanic] Bevy's `observers.rs` keeps a `SpatialIndex` resource (`HashMap<(i32, i32), EntityHashSet>`) with an observer on add and on remove; the cell is computed from the position at add and at remove, so an in-place change to the position moves the entity without telling the observers (the example's author's reading, not a doc claim) — https://github.com/bevyengine/bevy/blob/main/examples/ecs/observers.rs
- [mechanic] flecs: `OnSet` is not invoked when a system directly modifies a component (the app must call `modified`), and an `OnAdd` observer inside a `set` may see an uninitialised value — https://github.com/SanderMertens/flecs/blob/master/docs/ObserversManual.md
- [mechanic] flecs advises that "if you can solve something with a system, it should probably be solved with a system", that a basic event queue outperforms observers for simple uses, and that command batching changes when events fire — https://github.com/SanderMertens/flecs/blob/master/docs/ObserversManual.md
- [mechanic] flecs defers add, remove and set during iteration and flushes at sync points, which is the same shape as a command queue — https://www.flecs.dev/flecs/group__commands.html

## Determinism

- [mechanic] Cataclysm's issue 79653 records unordered sets saved straight to the file: the saves differ between identical states and diffs are meaningless — "Stuff ending up in 'random' order is a price you pay for using maps" — https://github.com/CleverRaven/Cataclysm-DDA/issues/79653
- [mechanic] Egregoria (lockstep, Rust, on hecs) lists as rules that iteration order be stable wherever used, ids be stable if stored elsewhere, and any hidden state that affects the game be saved; it prefers `BTreeMap` / `BTreeSet`, `IndexMap` and `SlotMap` — https://github.com/Uriopass/Egregoria/issues/90
- [mechanic] Egregoria later dropped hecs for plain entity lists to get a better grip on determinism and serialisation, and forked slotmap to save its freelist, because a recycled-id slotmap that does not save it hands out different ids after a load — https://github.com/Uriopass/Egregoria/issues/90
- [mechanic] A Rust `HashMap` seeds `RandomState` from the OS per map, so iteration order differs per process; the remedies are `BTreeMap`, a `Vec`, a fixed-seed hasher, or sorting before observing — https://www.tepy.dev/hft/week/23 *(secondary site)*

## Lessons

- [lesson] One ordered container is the truth and the iteration order; every hashed index is derived from it and rebuilt on load (Cataclysm, NetHack, Factorio agree).
- [lesson] A hashed index is safe for lookup and unsafe for anything that reaches a file or an RNG; this repo's ADR 0005 already allows it where private and never iterated (`Stands`).
- [lesson] A hand-kept index drifts (Cataclysm's fallback scan, the tutorial's `blocked`); the two cures that held up are one writer that updates both sides in one function, and deriving the flag in the pass that indexes.
- [lesson] A hook or observer is only as good as its trigger: flecs `OnSet` misses direct writes and Bevy's observer misses in-place changes; neither fits a command queue as well as one named writer.
- [lesson] An index is wrong only if a second path writes the position; keeping the position behind one owner (as ADR 0043 does) is the same cure the tutorial reached.
- [lesson] Distinct coordinate types per scale keep a saved absolute position from being read as a local one (Cataclysm).

## Not read

- [lesson] Unread: Cataclysm's `creature_tracker::deserialize`; any primary report of a spatial index drifting in Bevy, flecs or EnTT; EnTT's signals; whether hecs guarantees an iteration order (not confirmed — this repo sorts by `SpawnSeq` and does not rely on one).

## Relations

- relates_to [[spatial-state-in-games]]
- relates_to [[derived-tile-caches]]
- relates_to [[space-api]]
