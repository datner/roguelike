---
title: Research topics
type: note
permalink: roguelike/research/readme
---

# Research topics

Reference research on one subject per note: what history, fiction and other games say, gathered so
a design talk starts from it instead of searching again. [[research]] (the audit and the release
facts) is older and stays where it is. Nothing here is a rule of the game: a rule is in the
[[gdd]], the [[bible]], a plan or an ADR, and wins over anything here.

## How a note is written

Each note opens with one paragraph on what it holds, then sections of observation lines, one
claim each, so `bm_search` returns the line itself. Categories:

- `[history]` — what happened or was done in the real past.
- `[fiction]` — how a book, film or game's story treats the subject (a trope, a character).
- `[mechanic]` — how another game makes it a rule, with its numbers where they teach something.
- `[lesson]` — what the sources agree on, as a design principle; drawn by Claude, not the owner's.
- `[idea]` — a proposal for this game, Claude's, unapproved: build nothing costly on it.

A line ends with its source URL. *(unconfirmed)* marks a claim from a fan wiki, a search snippet or
a secondary site: re-read it before anything depends on it. *(source not kept)* marks a claim the
2026-12-17 search returned without its URL, or one recalled rather than searched: treat it as
unconfirmed and find its source before building on it. Search one category with
`categories: ["mechanic"]` and `path: "research"`.

## Notes

- [[soldier]] — what a soldier is across history, fiction and games, for the Soldier origin; links the soldier notes below (2026-12-17).
- [[soldiers-in-history]] — hoplite, legionary, housecarl and Varangian, ashigaru, janissary and mamluk.
- [[soldiers-for-pay]] — indentures, wages, the thirds of plunder and ransom, free companies.
- [[soldier-life]] — carrying and marching, foraging, disease, discharge and veterans.
- [[rising-from-the-ranks]] — soldiers who rose: centurions, Hideyoshi, mamluk sultans, Sharpe, Griffith, troop trees.
- [[soldiers-in-fiction]] — Tolkien, Malazan, Discworld's Watch, the Band of the Red Hand, Berserk, Sharpe.
- [[soldiers-in-games]] — soldier starts and progressions: D&D's background, Qud's Warden, Battle Brothers, Mount & Blade.
- [[knight-archetype]] — what a knight is, the far end of the soldier's road the player plays toward; links the knight notes below (2026-12-17).
- [[becoming-a-knight]] — how a knight was made in history and in fiction: page, squire, dubbing, the field, the hedge knight, career ladders.
- [[common-soldiers]] — the soldier below the knight: levies, sergeants, spear and shield, pikes, mercenaries, and how grim fantasy draws them.
- [[armour]] — mail, plate and padding: what they stop, what beats them, what they cost the wearer, and how games cost armour.
- [[shields]] — shields in history (buckler, kite, heater, shield wall) and as rules in games.
- [[fighting-in-armour]] — what the fight books teach for armoured fighting: half-sword, the murder-stroke, gaps, wrestling.
- [[chivalry-and-vows]] — the knightly code as written and as practised, and vows that bind.
- [[knights-in-fiction]] — the knight in low fantasy, high fantasy and romance: recurring types and the gap between ideal and practice.
- [[protecting-others]] — how games make guarding someone else a rule.
- [[warhorses]] — the knight's horses and when knights fought on foot.
- [[defence-that-attacks]] — how games keep a defensive fighter from turtling: defence that makes openings.
- [[building-generation]] — how games and papers lay out buildings, interiors and settlements on a grid: Watabou, RimWorld, Cogmind, Qud, constrained growth, desire paths (2026-12-18).
- [[spatial-state-in-games]] — how NetHack, DCSS, Brogue, Dwarf Fortress, Cataclysm and Cogmind store terrain, what stands on a tile and a left level; Qud as analogue only (2026-12-25).
- [[spatial-index-sync]] — keeping a tile index in step: Cataclysm's `creature_tracker`, NetHack's rebuild on load, Factorio's load order, drift reports, Bevy and flecs hooks, determinism.
- [[derived-tile-caches]] — per-tile caches and flags: Cataclysm's dirty bits and generations, Cogmind's FOV id, Brogue's saved flag subset, RogueBasin's flag field.

## Relations

- relates_to [[research]]
- relates_to [[gdd]]
- relates_to [[bible]]
