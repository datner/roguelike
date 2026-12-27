---
permalink: roguelike/plans/prosperity
title: prosperity
type: plan
status: open
open_slices: 1
---

# Plan: prosperity

Summary: The camp's second core loop: what a dive brings home becomes coin or goes to a building site, the camp's people build, keep and lose buildings by it, and the gap wears it down without ever taking the inn.
Read first: `docs/gdd.md` (Camp; Legacy, The gap; Finds; Pacing), `docs/bible.md` (Those who stay), `docs/plans/legacy.md`, ADR 0026, `docs/briefs/lineage-first.md`, `docs/briefs/inn-services.md`, `docs/plans/camp-growth.md` (households, lots, `settle`), `data/camp/households.ron`.
Crate: game (layer 9); new code goes in `game/src/base/` beside `legacy` and `camp`.

## Goal

The camp grows because the lineage brings things home, and shrinks when it stops. A dive feeds the camp; the camp gives back options (services, trades, holds, tellers), never flat power. The player never manages it and never sees a number: they choose what to sell and what to deliver, and they read the camp from its buildings and its keeper's words.

The camp is now a 160×60 site with a stored layout, lots, buildings and households as data (`camp-growth` slices 1–4); `settle` comes with its slice 5. That plan decides where a newcomer settles and what they build; this one decides who comes and why. A newcomer is a household (camp-growth's Decisions): it stakes a lot, not a building.

## Decisions

**The economy:**

- [decision] **Worth is what the camp can do with a thing that it could not do without the dungeons.** Three uses: feed (what lives or grows only below: brews, feasts), show (trophies that prove the dungeons are real and draw visitors) and trade out (what sells far off). Surface-common things (flint, saplings, rat teeth) have no worth; a thing may have worth only to a building that uses it (bone to a carver).
- [why] Owner, 2026-12-18: "what has worth?" had no answer while worth sat in the thing; it sits in a use. It also gives depth and phase a job: deeper and stranger is worth more.
- [decision] **What is sold becomes coin at once; the goods leave.** The trader sells them on, the cook burns them. The camp keeps a purse, never a warehouse.
- [why] A stock of goods spent "a bit at a time" makes the camp a hive mind; coin spread through pockets does not.
- [decision] **Two numbers: the purse and income.** The purse is coin at camp: upkeep is paid from it and it carries over, so a big haul is worth more than a small one. Income is the average of the last few homecomings' sales, tagged by kind (ore, food, trophy, goods): newcomers judge the camp by it.
- [why] A carried-over stock alone lets one windfall build a boomtown the camp cannot keep; a fresh income alone makes a haul of 200 worth no more than 20, so the risk is never worth it. Splitting them answers both.
- [decision] **The purse is mostly the inn's till, and the keeper is the camp's lender.** She backs whatever brings her customers, carries a struggling building for a while, and gives up on it slowly. The rule needs a person who lends for a reason, not her in particular; a successor may lend tighter.
- [why] Nobody builds out of charity, the camp does not rest on the player alone, and nobody sits on coin without investing it. One person also turns the camp's state into words.
- [decision] **One purse stands for many pockets, and that concession stays.** The newcomer's savings, the keeper's till and travellers' coin are one number.
- [why] A full economy is a third game. Every rule still has a person behind it; a later session must not "fix" this into accounts.

**Buildings:**

- [decision] **A cycle is one homecoming.** It sells, delivers, pays upkeep, moves decline and may bring a newcomer. It is not a length of time.
- [why] Dives last hours to days; a cycle in days would make short gaps shorter than dives.
- [decision] **Upkeep is paid first, then growth; at most one newcomer a cycle.** A newcomer comes only if steady income covers their upkeep on top of everything standing. A building's upkeep is first charged the cycle after it opens.
- [why] Owner: "a big camp whose upkeep eats all its income stops growing even when income is high" is the core of the system: the ceiling is the camp's own, no cap needed. One a cycle and the income check stop a windfall from building what can't be kept; the windfall sits in the purse as a cushion.
- [decision] **An unpaid building declines in stages: thriving, struggling, shuttered, ruin.** Struggling costs more or serves worse and looks it; shuttered stands closed; reopening costs less than building.
- [why] A crossroads inn torn down into an alehouse and back is absurd and expensive; a visible decline warns before it punishes.
- [decision] **Lasting buildings: there is always an inn.** Not the same inn: a fallen inn is replaced by another, its keeper and name new, on the old foundations. Its stages are lean-to, alehouse and crossroads inn; the lean-to has no upkeep. Other buildings decay and go.
- [why] The dungeons are why anyone is there, so someone always runs an inn. It holds the support a struggling player relies on.
- [decision] **Base trades and service trades.** A base trade turns what dives bring home into worth (smith: ore; cook: food; curio dealer: trophies; trader: goods), and the tags of recent income decide which base trade is drawn. A service trade (carpenter, healer, priest, barber) lives off the people already there and is drawn by the camp's size.
- [why] Two hundred ironstones keep a carpenter only through the smith and the coin, as in a real town. Owner: kept, to be looked at again if it reads too game-like.
- [decision] **A newcomer's interest becomes a site.** A staked lot (camp-growth: a household's, for all its buildings) with a list of slots; the newcomer camps beside it. What is delivered to a site stays as goods, never sold, and piles up where it can be seen. Full, the building opens and its upkeep goes to coin. Two or three open sites at most.
- [why] With everything turned to coin, a need gathered over several dives (a lot of one thing, bad luck, a phase-bound find) could not progress. Requirements decide what is built and when; coin decides what stays.
- [decision] **A slot is bought or found, found-only, or bought-only.** Bought slots are ordered with the purse and arrive after a few cycles; a find fills the same slot at once and often makes a different building (an anvil is bought; a forge-stone from below replaces it, and that smith can work what comes from below). Found-only slots are rare and belong to special buildings. Bought-only slots (glass, a bell, foreign wine) sit only on upgrades and luxuries, never on a lasting building's lowest tier.
- [why] A camp built only of finds is odd, and the newcomer brings savings; bought slots keep a weak player moving, finds reward a strong one with options, and bought-only slots give coin a use beyond upkeep.
- [decision] **After it opens, a building wants only coin.** A steady supply of its material improves nothing yet.
- [why] Owner, 2026-12-18. A supply bonus stays a follow-up.

**The gap:**

- [decision] **The gap moves decline by its size, and a longer gap does at least what a shorter one does.** A short gap moves at most one stage and drains the purse a little. A medium one shutters every building with upkeep, whatever its stage, and changes the people. A long one ruins every building with upkeep, thriving or shuttered, but leaves foundations (reopening costs less than building), and there is always an inn. Site piles last by material (eternal-wood keeps, food rots); a medium gap may lose the newcomer and keep the pile for the next.
- [why] A gap counted as empty cycles makes "an age" gut everything; the gap is its own roll. Owner, 2026-12-18: the stages are cumulative (good to shuttered over a medium gap; good or shuttered to ruin over a long one), so a camp never fares better across decades than across months.
- [decision] **Prosperity tilts the gap roll toward short.** A camp people talk about gets its next visitor sooner. Weights stay in `data/legacy.ron`, shifted by income.
- [why] Owner: with retirements bounding the gaps, the only way to lose everything is to gamble big several times, or be careless. Still a heavy loss, but fair and in theme.

**What the camp gives:**

- [decision] **A poorer inn costs less.** A lean-to is free: the camp-mate is glad of company and keeps an eye on your stash, which may rot or be pilfered across a gap. An alehouse locks the stash. A crossroads inn also keeps a bank, safe across gaps for a fee, and releases a predecessor's things only on proof. The bed is free at every tier: arriving heals in full, whatever inn stands.
- [why] Owner: hardcore, not hostile. Poor play is supported and good play rewarded; the camp gives options, never flat power, and losing a tier costs choices, not strength. Owner, 2026-12-27, on the bed: pricing the heal would make a better inn worse for a struggling player, and a bonus on a paid bed would be flat power.
- [decision] **The character pays by what they sold this homecoming.** The worth sold since coming home is their credit with the keeper; a fee draws on it, and what is left lapses at the next dive. The sale's coin is already in the purse, so a fee moves no coin. The player sees no number: the keeper says whether it is enough.
- [why] Owner, 2026-12-27. A character has no coin, and charging the purse would be the inn paying itself. Credit needs no personal coin and no barter screen, and gives selling a personal reason against delivering or keeping.
- [decision] **An alehouse's lock softens the gap.** The stash rolls `survives` as if the gap were one size shorter, and the shortest gap takes nothing. It is free and comes with the tier; a crossroads inn has it too. The tier that counts is the one standing when the gap began.
- [decision] **The bank is one box of up to three things.** Each costs a fee at deposit and skips the `survives` roll. If the inn drops a tier the box stays at whatever inn stands and can still be claimed, but takes nothing new until the tier returns.
- [decision] **The proof is a tally, given at the first deposit.** On a character who died below it is always on the remains, never rolled: taking the remains takes it, burying them buries it. On one who died at camp it lies in their ruin and rolls `survives`. One who was abandoned walked off with it. A living predecessor waits for retirement.
- [why] Owner, 2026-12-27. Reaching the body is the cost of what it left, so the bank hands on no free strength; without the abandoned rule, filling the box and abandoning the character would.
- [decision] **An unclaimed box goes to the keeper after one life.** Only the next life can claim it; when that life ends without doing so, its things are gone and their worth goes into the purse.
- [why] Owner, 2026-12-27: it keeps the town alive as long as it can. It also fits the rule that only the last life's remains are placed.
- [decision] **The player reads the camp, never a number.** The keeper says on homecoming how things stand, built by `telling` from the purse's facts (no digits, coloured by her angle); buildings show their stage; a site shows its pile and its list. A site's list is exact; the keeper is exact enough to plan by and vague enough to stay a person, tuned at a playtest.
- [why] Gaps and money run behind the scenes: characters keep no calendar and no ledger, and the world stays timeless.

## Slices

Slices 1, 2, 5 and 6 need nothing more of camp-growth; 3 and 4 wait on camp-growth slice 5 (`settle`, the staked lot). Paths are as of 2026-12-25, after `game-split`, `core-lift` and `base-lift`.

### 1. Worth — done (development)

Needs: none
Task: T77
Scout: `scripts/item.sh --range Legacy Gap game/src/legacy.rs`; `cargo rq has Item`; `cargo rq find worth`
Writes: `game/src/` (a new `worth.rs` part), `data/entities/*.ron` (finds that get worth), `docs/gdd.md` (Finds), `fixtures/data/` if the format changes

- Add a `Worth` blueprint part: a value and one tag of `Ore`, `Food`, `Trophy`, `Goods`.
- Give `Worth` to the finds that pass the three uses (feed, show, trade out); leave surface-common things without it.
  Why: the content rule is the decision; a find with no use to the player or the camp is junk, and junk is fine.
- Update the GDD's Finds line on valuables ("Now: not built") to what is built.
- Test that every `Worth` value is positive and every tag is one of the four, over `testkit::data()`.

Done when: the test passes, `scripts/check.sh` is green, the slice is marked done and committed.

### 2. The purse, income and selling — done (design)

Needs: 1
Task: T78
Scout: `scripts/item.sh --range Kept game-core/src/base/state/mod.rs`; `scripts/item.sh --range Ascend game-core/src/base/verbs.rs`; `scripts/item.sh --range build_ruins LINEAGE_VERSION game/src/base/legacy.rs`; `scripts/item.sh --range Worth game-core/src/base/worth.rs`
Writes: `game/src/base/prosperity.rs` (new), `game/src/base/mod.rs`, `game-core/src/base/state/mod.rs` (`Kept`), `game/src/base/legacy.rs` (lineage file version), `front/src/` (the sell flow), `data/prosperity.ron`

Not beside `board` slices 1, 3 or 4, nor `lineage-first` slice 3: they edit `GameState` or the lineage file version too.

- Add the camp's purse and its income (the last few homecomings' sales by tag) to what the lineage keeps; bump the lineage file version.
- Add selling at the inn: things with `Worth` become coin in the purse and leave the game.
- Run a cycle on each homecoming: income updated, upkeep paid, decline moved. Built: `prosperity::cycle` in `dive::ascend` closes the homecoming's sales into income (`data/prosperity.ron` `window`: 3) and pays `upkeep`, which is 0 until slice 3 gives buildings upkeep and stages; decline moves with those stages there. Selling is a `Sell` verb on a carried thing with `Worth`, only at camp (no inn entity stands yet), key `c` in the inventory; the purse lives in `Kept.purse` and `Lineage.purse` (lineage file version 4), handed on by `saves::bury`.
- Test that a cycle is the same from the same seed and that a haul of 200 leaves a fuller purse than a haul of 20 after three cycles.

Done when: the tests pass, `scripts/check.sh` is green, the slice is marked done and committed.

### 3. Buildings as data — done (development)

Needs: 2
Task: T79

Waits on `camp-growth` slice 5 too (`settle`); dispatch after it lands.
Scout: `scripts/item.sh --range Household Camp game/src/base/camp/`; `scripts/item.sh --range settle game/src/base/camp/household.rs`; `cargo rq show camp`
Writes: `game/src/base/prosperity.rs`, `game/src/base/camp/` (the household's economic fields and their load check), `data/camp/households.ron`, `data/camp/buildings/*.ron` (only a missing inn stage's shape), `fixtures/data/camp/`

The economy rides on camp-growth's data, never on a second building list: a trade is a household in `data/camp/households.ron` (its buildings' shapes stay in `data/camp/buildings/`), and this slice adds its fields there.

- Add to each household: base or service, its income tag (base trades), build slots, upkeep, decline stages, and whether it is lasting.
- Draw a newcomer at most once a cycle: a base trade by income's tags, a service trade by the camp's size, only if income covers its upkeep; it settles through camp-growth's `settle`, and one that cannot settle waits.
- Give the inn its stages (lean-to, alehouse, crossroads inn), the lean-to with no upkeep.
- Test the ceiling: with income fixed, the camp stops growing once upkeep meets income; with income cut, buildings decline a stage a cycle and the inn never goes.

Done when: the tests pass, `scripts/check.sh` is green, the slice is marked done and committed.

### 4. Sites and delivery — done (design)

Needs: 3
Task: T80
Scout: `scripts/item.sh --range entrance_at Camp game/src/base/camp/site.rs`; `scripts/item.sh --range Settled Standing game/src/base/camp/layout.rs`; `cargo rq find stash`
Writes: `game/src/base/prosperity.rs`, `game/src/base/camp/layout.rs` (a staked lot's pile), `front/src/` (the deliver flow and the site's list), `data/camp/households.ron`

- Turn a newcomer's interest into a site with its slots; cap open sites at three. Built: `Household.slots` is a list of `Slot { what, fill: Either | Found | Bought, price, takes: (tag, worth) }`; the drawn newcomer is `settle`d and held back as a `Site` in `CampLayout.sites` (not laid, charged or worn) while fewer than `data/prosperity.ron` `sites` stand; a site counts as its household for `once` and the draw's upkeep check.
- Add delivering to a site: goods stay there, shown as a pile; bought slots are ordered from the purse and arrive after a few cycles. Built: a `Deliver` verb (inventory `g`) on a carried find with `Worth` beside a site's spot (outside its front door), into the first open slot taking its tag; the pile is a walkable `BuildingSite` furniture whose `Note` is the site's list in words ([Claude] draft). Each paid cycle the purse orders every open buyable slot it can pay for, oldest site first; it arrives `arrives` (3) homecomings later.
- Open the building when its list is full; a find in a bought-or-found slot picks the building's found variant. Built: `Household.found` names the variant (the smith's is the deep smith, same buildings, never drawn); a site opens at the end of the cycle its list is full, so an inn with an empty list opens the cycle it comes.
- Test that a slot filled over three dives opens the building, and that a bought-only slot never sits on a lasting building's lowest tier. Built: also checked at load (`check_slots`).

Done when: the tests pass, `scripts/check.sh` is green, the slice is marked done and committed.

### 5. The gap and the camp — done (development)

Needs: 3
Task: T81
Scout: `scripts/item.sh --range Gap build_ruins game/src/base/legacy.rs`; `scripts/item.sh --range cycle decay game/src/base/camp/wear.rs`
Writes: `game/src/base/legacy.rs`, `game/src/base/prosperity.rs`, `data/legacy.ron`

- Move decline by the gap's size, drain the purse, and let site piles last by material.
- Tilt the gap roll toward short by income.
- Test that no gap leaves the camp without an inn, that a long gap leaves no building with upkeep standing that a medium gap would have shuttered, and that a richer camp rolls a long gap less often over many seeds.

Done when: the tests pass, `scripts/check.sh` is green, the slice is marked done and committed.

### 6. The keeper's words — done (design)

Needs: 3
Task: T82
Scout: `scripts/item.sh --range tell say game/src/base/telling/tell.rs`; `cargo rq find stash`
Writes: `game/src/base/prosperity.rs`, `game/src/base/telling/`, `data/telling/`, `front/src/`

- Add the keeper's homecoming line, told from the purse's facts.
- Test that arriving at the lean-to heals in full and free, and that no told line about the camp holds a digit.

Done when: the tests pass, `scripts/check.sh` is green, the slice is marked done and committed.

### 7. The inn's services — open (design)

Needs: 6
Task: T168
Scout: `scripts/item.sh Purse Gap Record Stashed`; `cargo rq show Remains`; `cargo rq find crossroads`
Writes: `game/src/base/prosperity.rs`, `game/src/base/legacy.rs`, `game/src/dive.rs`, `data/legacy.ron`, `data/camp/households.ron`, `data/entities/` (the tally), `data/telling/`, `front/src/`, `docs/gdd.md`

- Keep the character's credit: worth sold since coming home, less fees, cleared at the next dive.
- Lock the stash from the alehouse up: `survives` read one gap size shorter, by the tier standing when the gap began.
- Keep the box in the lineage file (bump `LINEAGE_VERSION`): deposit at a crossroads inn for a fee, claim at any inn, up to three things, no `survives` roll. The fee is data.
- Add the tally: given at the first deposit, placed on the remains or in the ruin as the Decisions say, taken as proof for the box.
- Send an unclaimed box's worth to the purse when the life that could claim it ends.
- Tell the keeper's refusals and the box through `telling`, no digits; state the built rules in the GDD's Camp.
- Test each way a life ends (below, at camp, abandoned), a box across a drop of tier, the one-life limit, the credit lapsing, and that arriving heals in full and free at every tier.

Done when: the tests pass, `scripts/check.sh` is green, the slice is marked done and committed.

## Out of scope

- Where a household settles and how its buildings are laid out (`camp-growth`).
- Holds, remains where they fell, the woman and the one-armed man: the lineage-first plan. It reads one thing from here: the inn reaching the alehouse brings the one-armed man back as the camp's trader.
- Wants, a supply bonus for a working building, claiming heavy finds for haulers, more control over sites.

## Follow-ups

- Heavy finds claimed where they lie and fetched from a hold, for coin.
- Wants: a specific delivery unlocks a better tier, never keeps one standing.

## Connections

**Reads**
- dives: what a homecoming carries is sold or delivered in the cycle run on return *(planned: prosperity 2)*
- legacy: the gap's size moves buildings' decline and drains the purse *(planned: prosperity 5)*
- crafting: finds with `Worth` and their tags

**Read by**
- legacy: income shifts the gap roll's weights *(planned: prosperity 5)*
- settlers: income's tags and the camp's size draw newcomers and their sites *(planned: prosperity 3)*
- telling: the keeper's line is told from the purse's facts *(planned: prosperity 6)*

## Relations

- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[bible]]
- builds_on [[legacy]]
- builds_on [[0026-legacy]]
- builds_on [[Lineage first]]
- relates_to [[camp-growth]]
- relates_to [[inn-services]]
