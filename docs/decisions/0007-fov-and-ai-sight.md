---
permalink: roguelike/decisions/0007-fov-and-ai-sight
title: 0007-fov-and-ai-sight
type: adr
status: accepted
---

# 0007 — Field of view: symmetric shadowcasting, shared with AI sight

Date: 2026-09-28

## Context
The player needs a field of view and remembered terrain, and hostiles need to stop noticing the player through walls.
## Decision
- [decision] **Algorithm.** Albert Ford's symmetric shadowcasting (`game/src/fov.rs`): four quadrants, rows scanned outward, exact rational slopes in integer math. A floor tile is visible only if its centre lies inside the lit sector; opaque tiles are visible if any part is. Between floor tiles, A sees B iff B sees A. Every non-floor tile (and off-map) is opaque.
- [why] Symmetric shadowcasting, because most FOV algorithms are asymmetric: the player can see a creature that can't see them back, or the other way round, which reads as unfair and makes "can this creature see me?" a separate question needing its own computation per actor.
- [decision] **Radius.** Circular: a tile is in range iff `dx² + dy² ≤ radius²` (the constant in `game/src/fov.rs`). The radius only gates what is revealed, not how shadows propagate, so it keeps the symmetry.
- [decision] **When.** Once per player turn: the turn entry point (`game/src/time.rs`) applies the player's action, drains its follow-ups, then applies `Command::UpdateFov`, then runs the world, then applies `Command::UpdateFov` again (amended: the world moves while others act, and a save taken then is loaded with a view rebuilt from it, so a stale one flipped tiles on reload). The AI reads the first view during the world run. A new game computes the first view. The result is the visible set on `GameState` (one flag per tile), which accumulates into the seen set. Terrain is remembered, and so is the item last seen on each tile (refreshed only while the tile is visible); creatures never are.
- [decision] **Superseded by ADR 0041 (sight is line and light).** Was: **AI sight is an assumption, not a computation.** A creature sees the player iff the creature's tile is in the player's visible set. That is valid only while FOV is symmetric, lighting is uniform, and every creature's sight radius equals the player's. All AI perception goes through one function in `game/src/ai.rs`.
- [decision] **`Unwatched` senses the player by path distance while unseen** (docs/plans/dungeon-identity.md): out of the player's view it steps toward them if they are within its `range` path steps, through walls and closed doors (`ai::unwatched_plan`, ahead of perception). Since ADR 0041 it is no exception: it reads whether the player sees it (`ai::in_view`).

## Consequences
- Two FOVs per player turn instead of one per actor. Creatures don't block sight, but a creature carrying a light moves it, and smoke and timed lights change, so the view is looked at again once the world has run.
- A held light (a torch) widens only the player's radius. It keeps the assumption on purpose: the bearer is lit, so creatures seeing them as far as they see is the intended cost. Creature-to-creature sight (`perceives`) keeps the base radius.
- Other lights (a creature's torch, a fixture) only light tiles already in view; they never widen sight (docs/plans/fixed-lights.md).
- Adding darkness, blindness, other differing sight radii or per-actor senses breaks the assumption: that function must then compute (or cache) the actor's own view. Its doc comment lists the conditions.
- **Future projectile targeting must use a line consistent with this FOV** (for example, a line that stays within the symmetric sector / Ford's "visible iff centre in sector" rule). A Bresenham line would let you see a target you can't shoot, or shoot one you can't see.
- Moving into a wall is still refused for every wall, seen or not; costs for bumping unseen walls are out of scope.

## Relations
- part_of [[Decisions]]
