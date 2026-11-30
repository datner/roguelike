---
permalink: roguelike/plans/ranged
title: ranged
type: plan
status: done
open_slices: 0
---

# Plan: ranged — a ranged fight where the best action changes with the ground and the draw

Summary: A ranged shot is snap, plain or aimed by how long the shooter held its draw, an aimed hit makes an opening, a boulder covers whoever stands behind it, and goblin archers draw before they loose and take cover, so each turn of a ranged fight asks whether to loose now, hold, or move.
Read first: `docs/gdd.md` (Pillars, What earns a place, Fights, Terrain), ADR 0013, ADR 0024, ADR 0029, ADR 0030, `docs/plans/fights.md` (slices 9 and 12), `docs/plans/intents.md`, `game/CLAUDE.md` (ranged.rs/aim.rs, ai.rs, dive.rs).

## Goal

The owner, after live play: "ranged fights are dull. It's just a dps check." The GDD agrees in its
own words: "Casting and shooting are fights of their own. (Taken up by the owner as a direction;
unfinished.) … The decision an archer makes is ground: range that matters, cover, and the step that
keeps distance. Spells and shots make openings like shoves do", and the interconnection table lists
for Fights: "casting and shooting have no decisions of their own".

This plan does the shooting half. Done, a ranged exchange on a Caves floor has three things that
change which action is best from turn to turn, each seen before acting:

1. **The draw.** Holding a turn aims the next ranged shot; stepping spoils it. Loosing now, holding
   for an aimed shot and moving are each right in some situations.
2. **Cover.** A boulder between a creature and the shooter, on the tile beside the creature, makes
   ranged shots at it less sure. Where you stand matters on every step.
3. **Archers that read the ground.** The goblin archer draws before it looses (its intent says so)
   and takes cover, so the player's answer depends on what it is doing now.

Why it is dull today is under `## Diagnosis`. The design in `## Decisions` is the owner's, ruled
2026-11-17 on `## Questions for the owner` (with `## Proposed GDD text`, after `## Connections`).

## Decisions

- [decision] The owner ruled on every question (under them); what he took up carries no `[Claude]`. Directions weighed and left out are at the end of this section.

- [decision] **A ranged shot has three grades, by the draw.**
  - **snap**: loosed within `SETTLE` of the shooter's last shot with a step between (as now): −20%.
  - **plain**: anything else (as now): no change.
  - **aimed**: loosed while the shooter's draw holds: `AIMED_BP` (+2000, +20%) to hit and
    `AIMED_PCT` (+50%) damage, and a full hit (not a graze) makes the target an opening
    (`effect::unbalance`). Named in the odds' reasons as "aimed".
  Why one scale: the snap rule already says how settled a draw is; aimed is its other end, so the
  rule reads as one sentence and the existing reason line ("drawn on the move") has its opposite.
- [decision] **Drawing is an action.** `Command::Draw(actor)`, `cost::DRAW` (a standard turn), refused without a ready launcher and arrow (the same `ranged::ready_fire` refusals). It stores `Drawn { at: Tick }` on the shooter. The draw holds while `Drawn.at` is later than the shooter's `Strode.at` and `Loosed.at`: the next ranged shot spends it, a step loses it, anything else (a trip, a bump, a wait) keeps it. Why timestamps and no duration: it is the `Strode`/`Loosed` pattern already used for snap shots (ADR 0006: read from timestamps, no countdown); nothing expires on its own, so no timer exists.
- [decision] **Being hit does not spoil a draw.**
- [why] Being hit does not spoil a draw: if it did, a shooter loosing plain every turn would keep an archer from ever aiming, and the best action would again never change.
- [decision] **Expected damage is even on purpose.** Two plain shots against one draw and one aimed shot: at 75% to hit, 1.5 against 1.43 blows' damage plus an opening; at 50% (far past steady), 1.0 against 1.05. Which is better is decided by the situation (how far the foe is, how many, whether an opening will be spent, whether you are in cover), not by the numbers. The bench moves them.
- [decision] **The player draws with the wait key.** A `PlayerAction::Wait` becomes `Command::Draw` when the player wields a launcher with an arrow ready, a hostile is in view, and the player is not already drawn; otherwise it is a plain wait. The status line shows "Drawn" while the draw holds. No new key.
- [why] The player draws with the wait key: holding still to aim is what waiting with a bow means, and pillar 3 asks for the fewest keys.
- [decision] **An aimed hit is an opening.** It is the GDD's "a pinned cloak": shots make openings like shoves do, and the existing spenders (`Lunge`, `VerticalSlash`, `HeavySwing`, the knives) spend it. The opening's +20% to hit applies to the shooter's next ranged shot too. On screen it stays "reeling".
- [decision] **Cover is a terrain: the boulder.** `Tile::Boulder`: not walked, seen across, missiles and areas cross it (`is_clear` and `is_transparent`, not `is_open`, not `is_way`, not `is_drop`). It does one thing: **a missile whose line crosses a boulder on the tile next to its target loses `COVER_BP`** (2500, 25%), named "cover" in the odds' reasons. A boulder next to the shooter costs it nothing (you loose over your own cover). Missiles are fired or thrown shots (a strike with a `steady` range, as the phase's falloff is judged) **and missile spells** (owner, 2026-11-17). It gives existing techniques a target: a shove or push kick into a boulder stops, so the shoved is off balance (the existing rule for anything not open).
- [decision] **A missile spell is a bolt; the rest ignore cover.** The code already tells them apart: in `spell::footprint` a spell flies its line when it has no `Area` and a `strike` (a bolt: firebolt, magic missile, blood bolt, chain lightning's first leg; the arcane lance is a beam, so not), or an `Area` of `Shape::Burst` (it flies, then bursts). Owner: cover blocks "a bolt that flies its line"; an area, a touch and a summons ignore it. So a **missile spell is one with a `strike` and no `Area`** (`spell:: is_missile(&Ready)`); a `Burst` is an area, so a fireball ignores cover, as do cone, beam, nova, summons and runes. A spell rolls no to-hit (a bolt hits the first creature on its line), so cover cannot take hit chance off it: a covered bolt is **stopped by the boulder** with chance `COVER_BP` (the same 25%), one roll on the spell stream (`state.rngs.spell`, after the fizzle roll, only when covered), and the log and the aim preview say "cover". A chain checks its first leg only (the line from the caster to its first victim). Why a stop chance: it reads as "blocks", keeps the 25% one number for arrows and bolts, and has a precedent in the fizzle chance (basis points, spell stream, shown before casting).
- [decision] **The line cover reads is the flight's line.** `ranged::line(attacker, defender)`, its second-to-last tile.
- [why] The line cover reads is the flight's line: `flight` follows the same Bresenham line to the target's tile, so the preview, the odds and the arrow agree (ADR 0013).
- [decision] **Boulders are dug like grass** (grass is a `glade` since terrain-look slice 1; boulders are unchanged). `Dungeon.boulders` (a count of single tiles), placed by `dive::build` after the grass, on the map stream, on floor tiles next to at least one other floor tile on each side of a line (so it stands in the open, not in a wall's nook), never on the arrival or the stairs and never cutting the stairs off (the region re-check chasms use). A dungeon without them draws nothing new. Caves: 8 to start.
- [decision] **The goblin archer draws before it looses.** A part `Draws` (a marker, its own concern): a hostile with it, about to perform a `Loose` technique that `technique_at` accepts, draws first (`Plan::Draw`, `Command::Draw`) unless its draw already holds. So its rhythm is draw, loose, draw, loose, and an archer that stepped (kited, was pressed, took cover) must draw again.
- [decision] **A hostile's draw is a forecast, not a telegraph.** Its intent reads "draws on {target}", and its map tint marks the line its shot would fly now, as a shot's forecast does today (ADR 0030). At its next turn it looses at its enemy wherever it is then (re-aimed). The answers: step behind a boulder (cover), break its sight (it searches, and its step loses the draw), press it (a skirmisher at your elbow steps away and loses the draw), loose first, or take it. Why not a telegraph with fixed tiles: a sidestep would waste every drawn shot, and archers would ask nothing; the brute's swing stays the one promised blow.
- [decision] **The goblin archer takes cover.** A part `TakesCover`: a hostile with it that is not pressed, not in cover from its nearest enemy, and has a passable tile one step away that is in cover from that enemy (same rule as the odds: a boulder on the line's tile next to it), not adjacent to any enemy, and from which `technique_at` would still accept its shot, steps there (`Plan::Step` with a new gait, intent "taking cover"). Ties in `Dir::ALL` order. It runs after the shaken/pressed branches (flight and rally, then a skirmisher's `Gait::Back`) and before its spell, technique and drawing branches. Why one step only: no search, no rng, readable; the player flanks by moving so the boulder is off the line.
- [decision] **The bot draws by policy, not by judgement.** A bench act `Act::Draw` draws when the nearest foe is at least `far` tiles off and not adjacent to the build, and a new action kind, `draw`, is counted as acting. The bot does not seek cover (owner play judges that; the bench's floor bot stays naive, `fights` Out of scope).
- [decision] **Words**, in the bible's voice (owner corrects them in `docs/words.md`): reasons "aimed" and "cover"; intent "draws on {target}", "taking cover"; log "You draw." / "The goblin archer draws." (built with `grammar::Subject`); status line "Drawn"; the boulder's name "boulder". Look text of a short bow and the crude bow unchanged.
- [decision] **Saves.** `Drawn`, `Draws`, `TakesCover` and the new tile bump `SAVE_VERSION`.
- [decision] **Determinism.** The draw, cover on a shot and taking cover read the world only. The one new rng draw is a covered missile spell's stop roll, on the spell stream, only when covered, so no seeded cast changes unless a boulder covers it. Boulders draw on the map stream after the grass, so seeded Caves floors change (expected, mentioned in the slice's commit).

Directions weighed and left out:
- [decision] **Ammunition and its recovery as the choice.** Arrows already run out (the bench's builds spend all 12 in a sustained run) and land where they stop, but scarcity is a budget between fights, not a choice between turns, and the GDD's crafting line is "options, never upkeep".
- [decision] **More ranged techniques with recharge.** `PartingShot` exists (bow dancing). A button on a recharge adds a kind for the bench's count without making the situation choose it.
- [decision] **Line of fire blocked by fellows.** Built: `ranged::flight` stops at the first creature, and `ai::technique_at` already refuses a shot through a fellow. With the draw, a fellow stepping into the line makes the archer hold its draw, which is shown.
- [decision] **Kiting and closing in.** The snap rule and `Skirmish` cover them, and how hostiles move away belongs to the `hostiles` plan, written beside this one.
- [decision] **Cover from wall corners** (a diagonal last step squeezing past a wall). Geometric and free of new terrain, but not readable before acting, which the GDD's Fights opening asks for.
- [decision] **Rubble as cover.** It already does one thing (a step onto it costs two).

## Slices

### 1. The rulings — done (mechanical)

- Under each question in `## Questions for the owner`, write the owner's ruling as the main
  session gives it.
- If a ruling departs from a recommendation, rewrite the matching bullet in `## Decisions` and
  the steps of the slices that name it, then stop and report `blocked: tier` if a slice's steps
  can no longer be written without a design choice.
  Why: a changed ruling (a fixed-line telegraph, a new key) changes slices 2 to 7.
- Apply `## Proposed GDD text` to `docs/gdd.md` as ruled, keeping `[Claude]` only on lines the
  owner did not take up.
- Remove the `[Claude]` marks from `## Decisions` lines the owner took up.

Done when: every question has a ruling under it, Decisions and the GDD say the same thing,
`scripts/check.sh --changed` is green, the slice is marked done and committed.

### 2. The draw and aimed shots — done (development)

- Add `Drawn { at: Tick }` (saved, not a blueprint part) beside `Loosed` and `Strode` in
  `entity.rs`; bump `SAVE_VERSION`.
- Add `Command::Draw(actor)` with `cost::DRAW` (standard), refused through `ranged::ready_fire`'s
  refusals; its applier inserts `Drawn { at: now }` and logs "{Subject} draw." through
  `grammar::Subject`.
- Add `ranged::drawn(state, actor) -> bool`: `Drawn.at` later than `Strode.at` and `Loosed.at`
  (absent counts as earlier).
- In `ranged::ready_fire_from`, set `strike.aimed` (a new `Strike` field, false everywhere else)
  when `drawn` holds and the shooter does not step to `stand` first; a snap shot is never aimed.
  Why at `ready_fire_from`: the command, `aim`, techniques that loose and AI share it (ADR 0013).
- In `combat::odds_explained`, add `AIMED_BP` (2000) for an aimed strike with the reason
  "aimed"; add `AIMED_PCT` (50) to an aimed strike's damage where a missile's damage is rolled.
- In `ranged::launch`, on a `Hit` outcome of an aimed fired missile, queue `effect::unbalance`
  on the target after the damage (a dead target is skipped by the queue).
- Add `Aim::aimed` (as `Aim::point_blank`) so a frontend can name it.
- Add an `Act::Draw` to `properties.rs` and to the acts it generates.
- Test: a draw then a loose is aimed (odds up by the step, the reason named, damage up); a step
  between loses it; a trip between keeps it; a second loose after an aimed one is plain; drawing
  without arrows is refused with the message; an aimed full hit leaves the target reeling and a
  graze does not; the preview's odds equal the loose's.

Done when: the tests above pass, `scripts/check.sh --changed` is green, the slice is marked done
and committed.

### 3. The player draws — done (development)

- Where `PlayerAction::Wait` becomes `Command::Wait` (find it with the LSP), queue `Command::Draw`
  instead when the player wields a launcher, `ranged::ready_fire` succeeds, a hostile is in view
  (`ai::sighted` non-empty) and `ranged::drawn` is false (Decisions, "The player draws with the
  wait key").
- Add "Drawn" to the status line while `ranged::drawn` holds for the player (load the `add-ui`
  skill; a plain view field from `view.rs`).
- Add the new lines to `docs/words.md`; update README Controls ("wait" with a bow and a foe in
  view draws).
- Test through a `front::Session` on `fixtures/data/`: wait with a bow and a hostile in view
  draws and shows "Drawn"; with none in view it waits; a step clears it.
- Run `scripts/shots.sh --check` for the status line; `--update` the references it changes.

Done when: the tests above pass, the shots check is green, `scripts/check.sh --changed` is green,
the slice is marked done and committed.

### 4. Archers draw — done (development)

- Add the part `Draws` (a marker on the blueprint list in `with_components!`); bump `SAVE_VERSION`
  if slice 2's bump has shipped.
- In `ai::branches`, in the `TechniqueAi` branch (`technique_at` returned a technique with `Loose`
  on it), if the actor has `Draws` and `ranged::drawn` is false, return `Plan::Draw { at, foe }`
  instead of `Plan::Perform`. Add the variant to `Plan`; `decide` maps it to `Command::Draw(actor)`
  and `ai::intent` to `IntentKind::Drawing` (beside the `Plan::Perform` arm).
- Add `IntentKind::Drawing`: target the foe, tiles the forecast shot's line (as a shot's are
  built today); `front/src/text.rs` words it "draws on {target}".
- Add `Draws` to `data/entities/GoblinArcher.ron`.
- Test: a goblin archer in range draws, then looses aimed; one that steps away (pressed) must
  draw again; its intent while undrawn is "draws on you" with the line marked; the intent-truth
  property still holds (`Drawing` matches `Command::Draw`).

Done when: the tests above pass, `scripts/check.sh --changed` is green, the slice is marked done
and committed.

### 5. Boulders and cover — done (development)

- Add `Tile::Boulder`: `is_clear` and `is_transparent` true, `is_open`, `is_way` and `is_drop`
  false; glyph and colour in `state.rs`'s tile table beside rubble's (`'0'`, a grey; slice 6 gives
  its look); bump `SAVE_VERSION` if the map's saved form changes.
- Add `ranged::in_cover(state, from, at) -> bool`: the second-to-last tile of `line(from, at)` is a
  boulder.
- In `combat::odds_explained`, for a strike with a `steady` range, subtract `COVER_BP` (2500) when
  `in_cover(attacker, defender)`, with the reason "cover".
- Add `spell::is_missile(&Ready) -> bool`: `strike.is_some() && area.is_none()` (the bolt arm of
  `footprint`'s `flies`; a `Burst` is an area and so is not one). In `spell::cast`, after the
  fizzle roll and before damage, if `is_missile` and the first of `footprint.caught` stands in
  cover from the caster (`ranged::in_cover(from, its tile)`), roll `state.rngs.spell` against
  `COVER_BP`: on a stop, log "{spell} strikes the boulder." (built with `grammar::Subject`), deal
  no damage, and still pay and recharge as a cast. A chain checks its first leg only; a `Burst`,
  cone, beam, nova, summons and a rune ignore cover.
  Why on the spell stream and after the fizzle roll: it is a casting chance, like the fizzle, and
  casters who meet no boulder draw nothing new.
- In `inspect_cast` (or the aim text beside the fizzle chance), when the aimed tile is a
  missile spell's first victim in cover, add "cover: 25% stopped" to what the aim preview says;
  keep `footprint` the one answer for the cast and `aim`. Load `add-spell` and `add-ui` for this.
- Add `Dungeon.boulders` (default 0) and dig them in `dive::build` after the grass, on the map
  stream, by the rules in Decisions ("Boulders are dug like grass"); set Caves to 8.
- If the Look box describes terrain, add the boulder's line: "Covers whoever stands behind it from
  missiles across it."
- Test (on `map::tests::room` with tiles set by hand): a missile across a boulder beside its
  target loses the step and names "cover"; one beside the shooter does not; a melee blow does not;
  arrows fly over a boulder; a bolt spell (a hand-built one: `strike`, no `Area`) cast across a
  boulder beside its target is stopped on a roll under `COVER_BP` and not on one over it (set
  the spell stream with a seed or a sure-roll helper), is not stopped with the boulder beside
  the caster, and says "cover" in the aim preview; a burst, a beam and a summons across the same
  boulder are never stopped; nothing walks onto one; a shove into one stops and leaves the shoved
  reeling; a dungeon without boulders generates the same floor as before; the stairs stay
  reachable.

Done when: the tests above pass, `scripts/check.sh --changed` is green, the slice is marked done
and committed.

### 6. Boulders drawn — done (design)

- Read `docs/look.md` and draw the boulder in its rules for terrain in the Stillness palette:
  a sprite in `data/tiles.ron` if the atlas has a fitting cell, else the glyph from slice 5.
- If `docs/look.md` has no rule for a tile that blocks walking but not sight, draw it as rubble is
  drawn, a step heavier, and list it under this slice for the owner.
- Render only the shots this touches, cropped; run `scripts/shots.sh --check` and `--update` the
  references that change.

Done when: the shots check is green, `scripts/check.sh --changed` is green, the slice is marked
done and committed.

For the owner: `docs/look.md` has no rule for a tile that blocks walking but not sight, and the
atlas no fitting cell, so the boulder is `●` in rubble's warm grey a step brighter (175, 155,
125), beside rubble's `,` in the new `boulders` shot (`gui/tests/snapshots/boulders.png`).

### 7. Archers take cover — done (development)

- Add the part `TakesCover` (a marker); bump `SAVE_VERSION` if not already bumped by an
  unreleased slice.
- In `ai::branches` (the list `ai::plan` wraps; it is where `Plan::Step` is built), inside the
  `nearest_enemy` block, after the `Skirmish` `Gait::Back` return and before the `SpellAi` branch
  (the flee and rally branch above it is a different branch: leave it): for an actor with
  `TakesCover`, not in cover from its nearest enemy (`ranged::in_cover(enemy, me)`),
  take the first `Dir::ALL` step to a passable tile that is in cover from that enemy, not adjacent
  to any enemy, and from which `technique_at` would accept its shot; return `Plan::Step(Gait::Cover,
  dir)`.
  Why the shot check: cover the archer cannot shoot from is a hiding place, and hiding is the
  `hostiles` plan's.
- Add `Gait::Cover` and `IntentKind::TakingCover`: `ai::intent`'s gait match (beside `Gait::Back`
  to `BackingOff`) maps it; `front/src/text.rs` words it "taking cover". `plan`'s door check
  (`Plan::Open`) already wraps any `Plan::Step`, so no change there.
- Add `TakesCover` to `data/entities/GoblinArcher.ron`.
- Leave every other branch of `ai::branches` in its order. Why: the `hostiles` plan changes fleeing,
  shoving and doors in the same function; touch only the new branch.
- Test: an archer in the open with a boulder-covered tile beside it steps there, then draws; with
  none it draws where it stands; already in cover it stays; it never steps next to an enemy; the
  intent reads "taking cover"; the intent-truth property holds.

Done when: the tests above pass, `scripts/check.sh --changed` is green, the slice is marked done
and committed.

### 8. The bench reads it — done (development)

- Add `Act::Draw { far: i32 }` to the bench's policies: draw when the nearest foe is at least
  `far` tiles off, not adjacent, and the build is not drawn; count it as the action kind `draw`,
  an acting kind.
- Give `bench/builds/` wanderer (and careful), archer, archer (10), fletcher and bow dancer
  `Draw { far: 4 }` before `Fire` in their policies.
- Run `cargo balance`; read, for those builds and the pit fighter and duelist, the variety
  columns, survival and floor-1 HP lost on each dive, and the goblin archer's kills.
- If a build's survival or pacing target newly misses, move numbers in `data/` or the constants
  (`AIMED_BP`, `AIMED_PCT`, `COVER_BP`, Caves' `boulders`, the archer's arrows) and rerun, at most
  three rounds; if it still misses, write what is missing under this slice for the owner.
- Write under this slice, before and after: those builds' variety numbers, survival, and archer
  kills per build.

Done when: the bench report with the final numbers is committed, the before and after numbers are
written under this slice, `scripts/check.sh --changed` is green, the slice is marked done and
committed.

Result (no tuning round: no target newly missed; four stopped missing). Before is the report at
db08b60 (the bot never drew), after is the report with `Draw { far: 4 }`. Caves dive, 20 seeds a
build; variety is acting kinds per won fight, then the share of the commonest kind (shot).
- wanderer: kinds 1.74 → 2.24, shot 63% → 43%, died 19 → 18, reached floor 2 18 → 17, floor-1 HP lost
  1.1 → 2.2, deaths to a goblin archer 7 → 7.
- fletcher: kinds 1.41 → 2.08, shot 69% → 45%, died 17 → 15 (stuck 3 → 5), reached floor 2 18 → 17,
  floor-1 HP lost 1.15 → 2.2, deaths to a goblin archer 7 → 6.
- wanderer (careful): kinds 1.77 → 2.24, shot 61% → 43%, deaths to a goblin archer 7 → 5.
- pit fighter and duelist: unchanged (they never draw). The archer, archer (10) and bow dancer
  are scenario builds only (no dive), so the draw shows only in their burst rows, unchanged.
- Castle: wanderer reached floor 2 14 → 11, floor-1 HP lost 8.6 → 13.6, goblin archer deaths 10 → 13;
  fletcher floor 2 18 → 15. Watch it: a drawing bot gets shot more there.
- Off target: the share-of-shot misses (wanderer, wanderer (careful), Caves) and the Castle
  floors-to-Bow misses (fletcher, wanderer (careful)) stopped missing. Keypresses per floor still
  miss for the shooters, as before.

### 9. Docs and proof — done (mechanical)

- Add an amendment to ADR 0013, "the draw and cover": the three grades, `Drawn`, `COVER_BP`, the
  line cover reads.
- Update `docs/gdd.md`: the shooting bullet's and the Boulder row's `Now:` say what is built and
  the numbers slice 8 reached; Fights' "Thin or missing" drops shooting.
- Update README's Structure and Controls where they describe shooting.
- Run the whole `scripts/check.sh`, and `scripts/check.sh nudge`.

Done when: the whole `scripts/check.sh` and its `nudge` step are green, the slice is marked done
and committed.

## Out of scope

- Casting as a fight of its own (disciplines as the choice, areas and summons under cover): its
  own plan. Only a bolt's stop chance behind a boulder is here (owner ruling 6).
- How hostiles flee, shove and use doors (`hostiles`), and kiting changes.
- A floor bot that seeks cover or reads intents.
- New launchers (longbow, crossbow), new arrows, new ranged techniques.
- A hit spoiling a draw, and a draw as a telegraph, unless the owner rules for them.
- Any map mark of cover beyond the odds' reasons and the Look box.

## Connections

**Reads**
- dives: `Tile::Boulder` is dug by `dive::build` from `Dungeon.boulders`, and `combat::odds` reads
  it on the line *(planned: slice 5)*.
- techniques: a hostile's ranged shot is its `Loose` technique (`Snipe`), and `technique::inspect`
  takes the aimed strike from `ranged::ready_fire_from` *(planned: slices 2, 4)*.

**Read by**
- combat: `strike.aimed` and cover change `combat::odds`; an aimed hit queues
  `effect::unbalance` from `ranged::launch` *(planned: slices 2, 5)*.
- techniques: `Spends` on a technique or knife spends the opening an aimed hit makes
  *(planned: slice 2)*.
- ai: `Draws` and `TakesCover` are read in `ai::branches` (the list `ai::plan` wraps), and
  `ai::intent` forecasts the draw *(planned: slices 4, 7)*.
- spells: a covered bolt (`spell::is_missile`) is stopped by `COVER_BP` in `spell::cast`, from the
  spell stream *(planned: slice 5)*.

## Diagnosis

In a ranged exchange today the choices each turn are: loose (`Fire`, or the goblin's `Snipe`),
step, wait, and, only when adjacent, trip or bump. The odds of a ranged shot read accuracy against
dodge, then four modifiers (`combat::odds_explained`): range past the launcher's `steady` (−5% a
tile), a snap shot (−20%, a step since the last shot), point blank (−16%) and the phase's falloff.
Outnumbered counts only adjacent foes. Why the best action never changes:

- **Every modifier punishes moving; nothing rewards holding.** A step costs the snap penalty and a
  turn of damage, and buys nothing a ranged shot reads except distance. Once in range, "stand and
  loose" is never worse than any alternative.
- **The ground between does not exist.** A tile is in sight (full odds) or not (no shot). Walls and
  doors are all or nothing, tall grass hides whoever is in it entirely; nothing is partial. Two
  positions in sight of a foe differ only by distance, and distance is settled by the steady ranges
  (short bow 4, crude bow 2) before the fight starts.
- **The foe's action never changes either.** The goblin archer `Snipe`s every turn (no recharge);
  its intent always reads "shoots you". Reading it offers one answer, leaving its sight, which only
  sends it to its quarry: you meet the same exchange a few tiles on.
- **Nothing sets up a better next turn.** Ranged shots make no openings and spend none; the
  wanderer's one technique is the melee `Trip`. So every turn is the same turn: expected damage
  per turn against HP, which is what a dps check is.

The bench does not show this, because its measure counts kinds, not choices. The wanderer passes
the variety target on every dive (3–5 kinds; most used: bump 36% in the Caves, a ranged shot 31% in
the Embers), but its kinds are fixed by distance: at range it looses, adjacent it trips and bumps.
The fletcher, `[Fire, Bump]`, bumps 56–63% of acting turns; the archer builds play no floors.
Against the archer doll at five tiles the wanderer sustains 0.95 damage a turn and takes 2.00: the
numbers are the whole fight.

## Questions for the owner

Each had its recommendation; the owner's rulings (2026-11-17) are under them.

1. A hostile's draw: a forecast that re-aims at release (recommended), or a telegraph with its
   line fixed so a sidestep wastes it?
   **Ruling:** a forecast that re-aims at release, as recommended.
2. The player draws with the wait key when a hostile is in view and the bow is ready (recommended),
   or with a new key?
   **Ruling:** the wait key, as recommended.
3. Cover: a new terrain, the boulder, that does only that (recommended); rubble that also gives
   cover; or the wall-corner rule with no new terrain? And its name ("boulder" is a placeholder).
   **Ruling:** the boulder, as recommended; the name "boulder" stands for now.
4. Does being hit spoil a draw? Recommended no (a hit that spoils lets plain shots lock an archer
   out).
   **Ruling:** no, as recommended.
5. Does an aimed full hit make an opening? Recommended yes (the GDD's "a pinned cloak").
   **Ruling:** yes, as recommended.
6. Does cover apply to spells? Recommended no: missiles only, and casting gets its own plan.
   **Ruling:** departs from the recommendation. Cover blocks a spell that is a missile (a bolt
   that flies its line); a spell that is not a missile (an area, a touch, a summons) ignores it.
   Decisions ("A missile spell is a bolt") says how the code tells them apart and what cover does
   to one; slice 5 builds it.

## Proposed GDD text

Applied to `docs/gdd.md` in slice 1, as ruled; the lines the owner took up carry no `[Claude]`.
The cover sentence below is the ruling's wording (missile spells included).

Fights, replacing the "Casting and shooting are fights of their own" bullet's shooting half:

> - **Shooting is ground and the draw.** A ranged shot is snap (drawn on the move), plain,
>   or aimed (the shooter drew and held a turn): surer, harder, and a full hit makes an opening.
>   A boulder next to a creature, between it and the shooter, covers it from arrows and from
>   bolts (a spell that flies its line); an area, a touch or a summons ignores it. Archers draw
>   before they loose and take cover; the answer is a step: behind a boulder, out of sight, at
>   its elbow. **Now:** planned (`ranged`).

Terrain, a row:

> | Boulder | Covers whoever stands behind it from missiles across it, arrows and bolts |

How the systems feed each other, Fights' "Thin or missing": "casting has no decisions of its
own" (shooting is this plan's).

## Relations

- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[0013-ranged-attacks]]
- builds_on [[0024-techniques]]
- builds_on [[0029-openings]]
- builds_on [[0030-intents]]
- builds_on [[fights]]
- builds_on [[intents]]
- relates_to [[bow-dancing]]
- relates_to [[turn-feel]]
- relates_to [[fair-bench]]
