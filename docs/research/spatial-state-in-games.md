---
title: spatial-state-in-games
type: note
permalink: roguelike/research/spatial-state-in-games
---

# Spatial state in games

How roguelikes and grid games store terrain, what stands on a tile and where a thing is, and how
they keep a level when the player leaves it. Read before designing the map, `Stands` or `Here`.
Gathered 2026-12-25 from source files and docs where a URL is given. Caves of Qud is an analogue,
not a technical guide (the owner's steer): its internals could not be sourced and nothing here
rests on them. Keeping the index in step is [[spatial-index-sync]]; what is cached per tile is
[[derived-tile-caches]]. The design that used these is the brief [[space-api]].

## Terrain and what stands on it

- [mechanic] RogueBasin splits a level into terrain, objects, items and creatures (its word is `monsters`): terrain is a 2D array of ints indexing a kind table, since every square has exactly one and it never needs a stored position; the rest are sparse and live in per-level lists, each element holding its own position — https://chizaruu.github.io/roguebasin/data_structures_for_the_map
- [mechanic] RogueBasin finds what is on a square by scanning the list and filtering on position, and says that "might seem slow, but you won't have to do it often"; for "what is near this creature" it scans the object list and filters by distance, then does line of sight on the few survivors, rather than scanning the map area — https://chizaruu.github.io/roguebasin/data_structures_for_the_map
- [mechanic] GoRogue argues the same split by cost: terrain in a 2D array is O(1) lookup; entities in a 2D array waste memory and make iteration O(width × height); a flat entity list makes "is anything here" O(n), which moves, attacks and pickups ask constantly; its answer is `SpatialMap` / `MultiSpatialMap` (its API page did not render, so only the Background was read) — https://github.com/Chris3606/GoRogue/wiki/Spatial-Maps
- [mechanic] NetHack 3.7 keeps a dense `levl[x][y]` of `struct rm` (`glyph`, `typ`, `seenv`, `flags`, `lit`, `waslit`, `roomno`, ...) beside `level.monsters[x][y]`, a grid of one `monst *` per tile, and `level.objects[x][y]`; each object carries its own `ox, oy` — https://raw.githubusercontent.com/NetHack/NetHack/NetHack-3.7/include/rm.h
- [mechanic] NetHack's `place_monster(mon, x, y)` sets `mon->mx, mon->my` and `svl.level.monsters[x][y] = mon`, a plain assignment — the creature and the grid are written in one function (steed.c, via grep.app; the body past that was not read) — https://github.com/NetHack/NetHack
- [mechanic] NetHack's `struct monst` has an `mstate` (`MON_FLOOR`, `MON_OFFMAP`, `MON_MIGRATING`, `MON_LIMBO`, ...) and `mon_offmap(mon)` is `mstate != MON_FLOOR`: "not on this map" is an explicit state, not an absent position — https://raw.githubusercontent.com/NetHack/NetHack/NetHack-3.7/include/monst.h
- [mechanic] DCSS keeps entities in arrays (`env.mons`, `env.item`) and puts indices in the grids: `env.mgrid` is `unsigned short` and `env.igrid` is `int`; terrain is `env.grid` — https://raw.githubusercontent.com/crawl/crawl/master/crawl-ref/source/env.h
- [mechanic] DCSS swaps two creatures by swapping their `mgrid` entries, then calls `set_position()` on each so the creature's own stored position follows the grid — https://grep.app/api/search?q=env.mgrid%28&filter[repo][0]=crawl/crawl
- [mechanic] DCSS's `max_mon_index` bounds the `monster_iterator` and is "completely safe if it's an overestimate": an iteration bound that may be loose, never too tight — https://raw.githubusercontent.com/crawl/crawl/master/crawl-ref/source/env.h
- [mechanic] Brogue's `pcell` holds `enum tileType layers[NUMBER_TERRAIN_LAYERS]` and a `flags` word; its comment says "permanent cell; have to remember this stuff to save levels" (the rest of the struct was not read) — https://github.com/tmewett/BrogueCE/blob/master/src/brogue/Rogue.h
- [mechanic] Dwarf Fortress stores tile detail per 16 × 16 × 1 block (`block.occupancy[x%16][y%16].item`), and units and items use local tile coordinates — https://docs.dfhack.org/en/stable/docs/api/Maps.html
- [mechanic] DFHack's `getUnitsInBox(x1, y1, z1, x2, y2, z2, filter)` answers an area question as a box query returning a list — https://github.com/DFHack/scripts/blob/master/gui/teleport.lua
- [mechanic] bevy_ecs_tilemap makes each tile an entity with a `TilePos` and a `TilemapId`, so the tile-to-entity index is the component data itself; the cost is one entity and several components per tile, which is why it chunks — https://github.com/StarArawn/bevy_ecs_tilemap

## The cheap "is anything here" before the real lookup

- [mechanic] Brogue's `monsterAtLoc(pos)` tests the cell's flags first and returns nothing unless `HAS_MONSTER` or `HAS_PLAYER` is set; the same test guards `dormantMonsterAtLoc` with `HAS_DORMANT_MONSTER` (the body after the test was not read; in `src/brogue/Monsters.c`) — https://github.com/tmewett/BrogueCE
- [mechanic] RogueBasin's flag field per square holds `HAS_OBJECT`, `HAS_MONSTER`, `HAS_ITEM`, `BLOCKS_LIGHT`, `BLOCKS_MOVEMENT`, plus `IS_VISIBLE` and `IS_MAPPED`, updated when something is added, removed or changes state; FOV and pathfinding read only the flags, not the lists — https://chizaruu.github.io/roguebasin/data_structures_for_the_map
- [mechanic] RogueBasin warns that the flags must be updated on both the square moved from and the square moved to — https://chizaruu.github.io/roguebasin/data_structures_for_the_map
- [mechanic] DFHack's `fix/item-occupancy` states the invariants it restores: a tile has items in its block's item list exactly when it has `occupancy.item`, and the block's item lists are sorted — https://docs.dfhack.org/en/0.47.05-r3/docs/_auto/fix.html

## Saving and replacing a level

- [mechanic] Brogue keeps a left level as `levels[depth].mapStorage[x][y]`, a grid of `pcell`, with a `visited` flag (the other `levelData` fields and the swap-in function were not read) — https://github.com/tmewett/BrogueCE/blob/master/src/brogue/Rogue.h
- [mechanic] Brogue names which cell flags survive a level change: `PERMANENT_TILE_FLAGS = DISCOVERED | MAGIC_MAPPED | ITEM_DETECTED | HAS_ITEM | HAS_DORMANT_MONSTER | HAS_MONSTER | HAS_STAIRS | SEARCHED_FROM_HERE | PRESSURE_PLATE_DEPRESSED ...` (the line was cut off); `VISIBLE` is not among the ones read — https://github.com/tmewett/BrogueCE/blob/master/src/brogue/Rogue.h
- [mechanic] NetHack does not save its object grid: `find_lev_obj()` says "Recalculate `svl.level.objects[x][y]`, since this info was not saved", zeroes the grid, then walks the saved `fobj` chain calling `place_object(otmp, otmp->ox, otmp->oy)` — https://raw.githubusercontent.com/NetHack/NetHack/NetHack-3.7/src/restore.c
- [mechanic] NetHack's `restmon` clears `mtmp->nmon` ("next `monster` pointer is invalid") and `restmonchn` rebuilds `mtmp->data = &mons[mtmp->mnum]`: ids are saved, pointers rebuilt — https://raw.githubusercontent.com/NetHack/NetHack/NetHack-3.7/src/restore.c
- [mechanic] Cataclysm: DDA's active map is a window of pointers to submaps in a keyed store; `map::shift()` permutes the pointers when the player crosses a boundary, and the new edge is loaded from the store or generated — https://scarf005.github.io/Cataclysm-BN/dev/code/points_coordinates.html
- [mechanic] Cataclysm: DDA gives each scale its own coordinate type (`tripoint_abs_ms`, `tripoint_bub_ms`, `tripoint_abs_sm`) so a saved absolute position cannot be mistaken for a bubble-relative one — https://scarf005.github.io/Cataclysm-BN/dev/code/points_coordinates.html
- [mechanic] Cogmind forbids going back to an earlier floor, so it keeps none (a design statement; no implementation was given) — https://www.gridsagegames.com/blog/2022/11/on-backtracking-in-roguelikes
- [mechanic] Red Blob Games' "Grid edges": put walls and doors on tile edges instead of tiles, keep one of tiles or edges primary and compute the other with a function; Dwarf Fortress uses tile-based walls but edge-based floors — https://www.redblobgames.com/grids/edges/

## Caves of Qud

- [mechanic] A Qud zone is an 80 × 25 grid of cells; a `Cell` has `X`, `Y`, `Objects` and `ParentZone`; objects typically occupy one cell — https://wiki.cavesofqud.com/wiki/Modding:Intro_-_Zones_and_Worlds
- [mechanic] `Cell.GetObjectsInCell()` is used as an enumerable of `GameObject`, and there is `Cell.HasObjectWithPart(name)`; `Zone.GetCells()` iterates the cells — https://wiki.cavesofqud.com/wiki/Modding:Mutations
- [mechanic] Qud's events reach an object's parts and cascade into what it holds (`CascadeLevel`: inventory, equipped body parts) — https://wiki.cavesofqud.com/wiki/Modding:Events
- [lesson] Qud's source is not public (the wiki says to decompile `Assembly-CSharp.dll`), so how it finds objects by part or radius and how it freezes a zone is unsourced; do not cite it for either — https://wiki.cavesofqud.com/wiki/Modding:Intro_-_Zones_and_Worlds

## Lessons

- [lesson] Every game keeps terrain dense and per tile, and entities sparse with their own position or an index into an entity array; none stores an entity inside the terrain array.
- [lesson] The grid of entities is derived where a game says: NetHack does not save it and rebuilds it from each object's own `ox, oy`; the entity's position is the truth.
- [lesson] A per-tile flag word that answers "is something here" is the common fast path (Brogue, RogueBasin, DF's occupancy), and a game that has it names the subset that is saved (Brogue's `PERMANENT_TILE_FLAGS`).
- [lesson] A thing that is on no tile (carried, travelling, dead) is an explicit state in NetHack (`mstate`), not a missing value that readers must guess at.
- [lesson] Answers to an area question come from a box or radius query over the entities, not from walking the tiles (RogueBasin, DFHack `getUnitsInBox`).

## Not read

- [lesson] Unread: Brogue's `pcell` body past `layers` and `levelData` past `visited`; DCSS's `monster_at` body, item chaining (`item_def.link`) and `save_level`; NetHack's `getlev`, `m_at` and whether creatures sit in a chain as well as a grid; DF's `block_index` and `Units.getUnitsInBox` signatures; Qud's lookups and zone lifecycle; the Roguelike Celebration talks by Bucklew, Nystrom and Ge.

## Relations

- relates_to [[spatial-index-sync]]
- relates_to [[derived-tile-caches]]
- relates_to [[space-api]]
- relates_to [[building-generation]]
