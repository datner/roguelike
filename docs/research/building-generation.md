---
title: building-generation
type: note
permalink: roguelike/research/building-generation
---

# Building generation

How other games and papers generate buildings, their interiors and whole settlements on a grid, gathered for the camp's growth ([[camp-growth]], its spec [[camp-generation]]). Read before changing how the camp lays out lots, buildings or furniture. Gathered 2026-12-18 by three web agents; the camplab proof of concept tried the ideas marked as tested.

## Games

- [mechanic] Cogmind stamps hand-drawn multi-layer layouts (vaults, in our words): "seeded" ones (entrances, set pieces) go down before generation and the map digs to them; "embedded" ones are fitted into rooms after rooms and doors exist, rotated to fit, and may demand a room with exactly one door on a known side. https://www.gridsagegames.com/blog/2015/05/map-composition (the in-depth post is in the same blog, January 2017)
- [mechanic] Caves of Qud builds a zone with an ordered list of `ZoneBuilder`s, coarse geometry first and detail last, and ends with one shared pass, `EnsureAllVoidsConnected`, that paths every disconnected pocket together. https://wiki.cavesofqud.com/wiki/User:Kernelmethod/Sandbox:ZoneBuilders *(unconfirmed)*
- [mechanic] Dwarf Fortress furnishes a room type with a fixed kit (a bedroom: bed, cabinet, chest) and keeps food in shared stores; its site layout code is not published. http://www.bay12games.com/dwarves/dev_2012.html *(unconfirmed)*
- [mechanic] RimWorld's BaseGen expands string symbols over rectangles: a resolver is picked by weight among those whose `CanResolve` passes, a room splits while it is big enough, and a leaf resolves to a filler (storage, barracks) that places its things; one bad resolver is logged and skipped. https://github.com/Dyyrlysh/RimworldDecompile/blob/main/RimWorld.BaseGen/SymbolResolver_BasePart_Indoors.cs
- [mechanic] Foundation grows roads from the trails people walk: busy trails widen, unused ones fade. The algorithm is not published. https://www.polymorph.games/foundation *(unconfirmed)*

## Watabou

- [mechanic] The Medieval Fantasy City Generator cuts a block into lots by recursive bisection: each cut crosses the longest edge at a point up to ±40% off the middle and at an angle up to ±30°, both scaled by a chaos setting; the stop size is re-rolled per cut, some lots stay empty, and each cut leaves a gap that is the alley. https://raw.githubusercontent.com/watabou/TownGeneratorOS/master/Source/com/watabou/towngenerator/wards/Ward.hx
- [mechanic] Its streets are A* paths from the gates to the centre over the edges of relaxed Voronoi wards, smoothed; blocks are what lies between, shrunk by half the street's width, so buildings stand back from the street and share frontage. https://raw.githubusercontent.com/watabou/TownGeneratorOS/master/Source/com/watabou/towngenerator/building/Model.hx
- [mechanic] Building size and chaos are per-district settings, interpolated across borders under "Continuous", and buildings thin out toward the town's edge with a probability that falls with distance. https://watabou.itch.io/medieval-fantasy-city-generator/devlog/34104/053-neighbourhoods-alleys-and-buildings
- [mechanic] Dwellings plans rooms first, then assigns the room types the house needs to them by size, shape and window needs, failing a house where a type cannot fit. https://watabou.itch.io/dwellings/comments?after=14 *(unconfirmed)*
- [lesson] Watabou's towns look grown though nothing grows: the irregularity is in the cutting (off-centre, re-rolled stop sizes, empty lots) and in buildings that fill their lots. On a grid the angled cuts are lost, so terrain and lot shapes must carry the irregularity. Tested in camplab: axis cuts with water and rock biting into lots read well; buildings dropped inside a lot read as arbitrary.

## Papers

- [mechanic] Constrained growth (Lopes et al. 2010) seeds each room as a cell in the footprint and grows it cell by cell under adjacency and area rules; it guarantees every room is reached, makes L-shaped rooms, and treats existing walls as fixed cells. https://publications.tno.nl/publication/104066/Yar9HQ/lopes-2010-constrained.pdf
- [mechanic] Squarified treemaps (Marson & Musse 2010) give rooms their requested areas with near-square shapes, then carve a corridor by A*; on a footprint of a few dozen tiles the areas round badly. http://pdfs.semanticscholar.org/f8a8/e6db2220882e679b3bd1dea354dc311b10b4.pdf
- [mechanic] Split grammars (CGA shape, Müller et al. 2006) rewrite labelled shapes by axis splits and repeats; good for "add a wing", with no notion of reachability. http://peterwonka.net/Publications/pdfs/2006.SG.Mueller.ProceduralModelingOfBuildings.final.pdf
- [mechanic] Wave function collapse is a greedy constraint solver that guarantees only local patterns: nothing makes a room reachable or a door lead anywhere. https://adamsmith.as/papers/wfc_is_constraint_solving_in_the_wild.pdf
- [mechanic] Furniture layout by cost optimisation (Merrell et al. 2011; Yu et al. 2011) scores clearance, door access and wall alignment over continuous placements; on a tile grid only the scoring idea carries over. http://graphics.berkeley.edu/papers/Merrell-IFL-2011-08/Merrell-IFL-2011-08.pdf
- [mechanic] Emilien et al. (2012) grow villages from interest maps (terrain, water, per-type attraction and repulsion) recomputed after each building, connect each new building to the roads at once with a reuse bias, and drive growth by a list of events. https://perso.liris.cnrs.fr/egalin/Articles/2012-villages.pdf
- [mechanic] Desire paths form only with destinations and an existing road to start from; simulators keep a wear field per cell, raised along each walk and decaying, with path cost falling as wear rises. https://journals.sagepub.com/doi/full/10.1177/23998083231184884

## Lessons for the camp

- [lesson] A layout fault is found by a check, not prevented by a cleverer generator: every camplab bug was a missing rule stated as a check (reach, shut-in land, keep-clear, the core against a real wall).
- [lesson] Placement order beats placement cleverness: most constrained first (the core, wall pieces, free pieces, outside clutter).
- [lesson] Lots given to households, with the trade on the frontage, the house behind and a back that stretches to fill the lot, make plots read as used; tested in camplab and kept.
- [lesson] Lanes are worn by the people at their end, never drawn to nowhere; the cut's alley is reserved access until a door uses it.
- [idea] Divide-and-assign rooms for a new building, constrained growth for an extension around walls that stand.

## Relations

- relates_to [[research]]
- relates_to [[camp-growth]]
