---
title: derived-tile-caches
type: note
permalink: roguelike/research/derived-tile-caches
---

# Derived per-tile caches

What roguelikes cache per tile (blocks movement, blocks light, visible, lit), who updates it, how
it is invalidated, and what is saved. Read before changing `Memory`, `Sight` or what a save keeps.
Gathered 2026-12-25. Storage is in [[spatial-state-in-games]]; index drift is
[[spatial-index-sync]]. The design that used these is the brief [[space-api]].

## Cataclysm: DDA's level cache

- [mechanic] `level_cache` holds dense per-tile arrays for `transparency_cache`, `sight_cache`, `floor_cache`, `outside_cache`, `seen_cache`, `visibility_cache` and the light maps, all `mdarray<..., MAPSIZE_X, MAPSIZE_Y>` — https://raw.githubusercontent.com/CleverRaven/Cataclysm-DDA/master/src/level_cache.h
- [mechanic] The trivially copyable part of the cache is separated from the dirty state: a `level_cache_default_zero_members` base with a `static_assert(is_trivially_copyable)`, and a derived `level_cache` that adds the dirty bits and revisions — https://raw.githubusercontent.com/CleverRaven/Cataclysm-DDA/master/src/level_cache.h
- [mechanic] Dirty state is a per-tile `bitset` (`transparency_cache_dirty`, `vision_transparency_dirty`), whole-level booleans (`floor_cache_dirty`, `seen_cache_dirty`, `outside_cache_dirty`, `lightmap_dirty`), and counters (`sight_revision`, `geometry_revision`, `field_revision`, `lightmap_generation`, `visibility_generation`) from one process-wide `next_cache_generation()` — https://raw.githubusercontent.com/CleverRaven/Cataclysm-DDA/master/src/level_cache.h
- [mechanic] `map::invalidate_map_cache(z)` sets `floor_cache_dirty`, `seen_cache_dirty`, `outside_cache_dirty` and `lightmap_dirty`, then marks transparency dirty — https://raw.githubusercontent.com/CleverRaven/Cataclysm-DDA/master/src/map_cache.cpp
- [mechanic] `map::update_visibility_cache(z)` compares a `visibility_inputs` struct (`pos`, `fov_generation`, `lightmap_generation`, `sight_revision`, `field_revision`, `vision_threshold`, ...) with the last one and recomputes only if it differs: a cache is keyed by its inputs, and nobody patches it — https://raw.githubusercontent.com/CleverRaven/Cataclysm-DDA/master/src/map_cache.cpp
- [mechanic] Level caches come from a free pool (`alloc_cache()` reuses an entry and calls `clear()`), and an out-of-range level answers with a shared `nullcache` — https://raw.githubusercontent.com/CleverRaven/Cataclysm-DDA/master/src/map_cache.cpp
- [mechanic] A `map_memory_cache_dec` / `map_memory_cache_ter` bitset pair holds what the player remembers, apart from `seen_cache` and `visibility_cache`, which are recomputed — https://raw.githubusercontent.com/CleverRaven/Cataclysm-DDA/master/src/level_cache.h

## Cogmind

- [mechanic] Each unit's FOV map is never cleared: a per-map integer FOV ID is incremented on each recalculation and visible cells are stamped with it, so "visible" is "equals the current ID"; the same trick is used for its Dijkstra and A* — https://www.gridsagegames.com/blog/2013/11/fog-war
- [mechanic] A composite FOV map holds how many faction members see each cell; on a member's move its old FOV is subtracted and the new one added — https://www.gridsagegames.com/blog/2013/11/fog-war
- [mechanic] Transparency changes go into a list of changed cells, and after the event only units that can see one of those cells recalculate their FOV — https://www.gridsagegames.com/blog/2013/11/fog-war
- [mechanic] Cogmind's hundreds of AIs use a non-FOV visual detection method (direct line of sight), so only the player's FOV and its drones' are calculated — https://www.gridsagegames.com/blog/2016/04/fov-aesthetics
- [mechanic] FOV-affecting changes are queued during an action and checked once at its end (a "delayed update") or recalculated every frame while the list is non-empty ("instant") — https://www.gridsagegames.com/blog/2016/04/fov-aesthetics

## Flags per tile

- [mechanic] RogueBasin's second per-tile array holds `HAS_OBJECT`, `HAS_MONSTER`, `HAS_ITEM`, `BLOCKS_LIGHT`, `BLOCKS_MOVEMENT`, `IS_VISIBLE` and `IS_MAPPED`; FOV and pathfinding read only it; it must be updated on both squares of a move and when a door opens or a wall is tunnelled — https://chizaruu.github.io/roguebasin/data_structures_for_the_map
- [mechanic] RogueBasin says FOV is already slow, so it should not do object lookups — https://chizaruu.github.io/roguebasin/data_structures_for_the_map
- [mechanic] Brogue's `pmap[x][y].flags` carries `HAS_MONSTER`, `HAS_PLAYER`, `HAS_ITEM`, `DISCOVERED`, `MAGIC_MAPPED`, `ITEM_DETECTED`, `IS_IN_SHADOW` and `VISIBLE` as bit masks, and `PERMANENT_TILE_FLAGS` names the ones that persist across a level change — https://github.com/tmewett/BrogueCE/blob/master/src/brogue/Rogue.h
- [mechanic] Brogue's `cellHasTerrainFlag(loc, flagMask)` asks the terrain layers for a flag, with `brogueAssert(isPosInMap(loc))` — https://github.com/tmewett/BrogueCE/blob/master/src/brogue/Rogue.h *(signature only; the body was not read)*
- [mechanic] The Rust Roguelike Tutorial's per-tile `blocked` is a pair of bools (blocked by the map, blocked by an entity), both derived in the pass that indexes entities — https://bfnightly.bracketproductions.com/rustbook/chapter_57a.html
- [mechanic] NetHack's `struct rm` packs a 5-bit `flags` overloaded by terrain (`doormask`, `altarmask`, `wall_info`, ...) and a `seenv` seen vector, and its header warns that a new field "will significantly affect the size of temporary files and save files" — https://raw.githubusercontent.com/NetHack/NetHack/NetHack-3.7/include/rm.h

## Lessons

- [lesson] A derived grid is rebuilt from its inputs, and a game that does it carries a dirty bit or a generation with it (Cataclysm's `visibility_inputs`, Cogmind's FOV ID); none patches it by hand.
- [lesson] What the player remembers is kept apart from what they see now: Cataclysm's `map_memory_cache_*` against `seen_cache`, Brogue's `DISCOVERED` against `VISIBLE`, RogueBasin's `IS_MAPPED` against `IS_VISIBLE`.
- [lesson] The saved subset is named once (Brogue's `PERMANENT_TILE_FLAGS`), so a new flag is not saved by default.
- [lesson] A generation counter makes a stale cell cost nothing to clear: Cogmind never clears an FOV map and stamps instead.
- [lesson] Changes are batched and applied once at the end of an action (Cogmind's delayed update), which fits a command queue that resolves an action and then reads.
- [lesson] A cheap flag read beside the entity lookup is what keeps FOV and pathfinding off the entity lists.

## Not read

- [lesson] Unread: Cataclysm's `pathfinding_cache` and its invalidation; `build_map_cache` and `set_transparency_cache_dirty` bodies; who in Cataclysm marks transparency dirty on an item or creature move; any named bug from a stale cache (none was sourced).

## Relations

- relates_to [[spatial-state-in-games]]
- relates_to [[spatial-index-sync]]
- relates_to [[space-api]]
