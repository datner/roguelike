---
title: knight-archetype
type: note
permalink: roguelike/research/knight-archetype
---

# The knight archetype

The vision the owner set on 2026-12-17: a player who wants to make their character into a knight.
"Archetype" here is the mental image a player plays toward, a colloquial word, not a class, origin
or title (the [[Glossary]] keeps `archetype` for hecs storage otherwise). The knight is the far end
of the road the [[soldier]] starts on; this note holds what the research says he is made of, and
the shape it suggests for this game. Each linked note holds the sources; this one holds what they
agree on.

## What a knight is

- [lesson] A knight is a soldier with more: the same bond of service and the same trade of war ([[soldier]], [[soldiers-for-pay]]), plus the armour that takes blows ([[armour]]), the way of fighting in it ([[fighting-in-armour]]), the horse ([[warhorses]]) and a code ([[chivalry-and-vows]]).
- [lesson] His shield is the soldier's shield, used for himself rather than for the line ([[shields]]); a defence that makes openings keeps it from being only a wall ([[defence-that-attacks]]).
- [lesson] His duty to the weak is the household guard's job with a vow on it; games make it a rule as guarding others ([[protecting-others]]).
- [lesson] He is reached by rising: from the ranks in the soldier's story, from page and squire in the knight's own ([[rising-from-the-ranks]], [[becoming-a-knight]]).
- [lesson] Fiction sets him above the soldiers and shows them beside him: the good knight rare and poor, the rest vain or robbers with a title ([[knights-in-fiction]], [[soldiers-in-fiction]]).

## The image

- [lesson] A knight is read from four things together: armour that takes blows, a way of fighting in it, a horse, and a code; gear alone makes a man-at-arms ([[armour]], [[fighting-in-armour]], [[warhorses]], [[chivalry-and-vows]]).
- [lesson] The title came from someone else (a lord's dubbing, a battlefield knighting) or from a claim no one witnessed (Dunk); in a game with no lords, the player earns it in their own eyes through kit, skill and conduct, and the game never grants it ([[becoming-a-knight]]).
- [lesson] The road runs from below: page and squire, or a sergeant knighted for deeds, or a smith's son trained into a man-at-arms (KCD); the vision is a climb, so the start should be plainly short of it ([[becoming-a-knight]], [[common-soldiers]]).
- [lesson] Grim fiction keeps the ideal and shows the practice beside it: knights who ransom and plunder, vows kept at a cost; the bible's plain voice suits a knight whose worth is what he does, not what he is called ([[knights-in-fiction]], [[chivalry-and-vows]]).
- [lesson] A defensive fighter is fun only when defence makes openings: a block that stuns, a parry that ripostes, armour that soaks a blow and leaves the striker open ([[defence-that-attacks]]).

## The arc, as proposed

- [idea] Three stages the player climbs, none of them a class: **soldier** (spear, kite shield, padded coat; holds a line, blocks, shield-blows), **man-at-arms** (mail, then plate pieces, a sword; takes blows on armour), **knight** (full harness, fighting in armour, maybe a vow).
- [idea] A **Soldier** origin starts a little along that road (what a soldier is: [[soldier]]): a spear, a round shield, a padded coat (the kite shield `⛨` is kept for the knight), Pierce, Deflection and a Shield skill, following a shield-and-spear style. Its want is plain and low, after the bible's "a soldier after plunder" ([[0025-origins]], [[bible]]).
- [idea] The spear is the soldier's weapon and the sword the knight's, as in history ([[common-soldiers]]); a spear also brings reach, which no weapon has.
- [idea] Fighting in armour is a style found in a fight book or taught, never given at the start: the knight's gate ([[fighting-in-armour]], [[0019-styles]]).
- [idea] Order of work: the defence rules the GDD promises but has not built (block, taking a blow on armour, armour's stamina cost, armour by damage type) first, since they change every fight; then the Soldier origin and its style; then fighting in armour; vows and horses later, each its own plan.

## What the docs already promise

- [lesson] The GDD names a shield bash after a deflection, "take it on armour" as an answer to a telegraph, and openings as the currency of a fight; ADR 0017 says nothing reacts yet, and the GDD does not define "take it on armour" ([[gdd]], [[0017-skills]]).
- [lesson] `Armor` already holds a value per damage type and the Buckler carries `Deflect`; the Deflection skill exists. Mail, plate and padding can be told apart as data ([[armour]]).

## Open, for the owner

- [idea] Whether the Soldier's weapon is a spear (adds spears and reach).
- [idea] Whether a fight book is the knight's gate.
- [idea] Whether vows are in scope, and in what world: the bible names "orders of the sworn" and nothing about them ([[chivalry-and-vows]]).
- [idea] Whether heavy armour costs stamina (as history suggests) or speed.

## Relations

- part_of [[Research topics]]
- relates_to [[soldier]]
- relates_to [[becoming-a-knight]]
- relates_to [[common-soldiers]]
- relates_to [[armour]]
- relates_to [[shields]]
- relates_to [[fighting-in-armour]]
- relates_to [[chivalry-and-vows]]
- relates_to [[knights-in-fiction]]
- relates_to [[protecting-others]]
- relates_to [[warhorses]]
- relates_to [[defence-that-attacks]]
- relates_to [[0025-origins]]
- relates_to [[0019-styles]]
- relates_to [[0017-skills]]
