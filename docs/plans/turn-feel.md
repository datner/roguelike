---
permalink: roguelike/plans/turn-feel
title: turn-feel
type: note
status: done
open_slices: 0
---

# Plan: turn-feel — a fight has more than one right action, and the bench can tell
Summary: The bench counts the kinds of action a build uses in the fights it wins; a bump does what its weapon's shape says; and off balance is an opening that some actions make and others spend.
Read first: `docs/gdd.md` (Fights), `docs/roadmap.md` (The turn), `game/CLAUDE.md` (Patterns), ADR 0011, ADR 0024.

## Goal

The bench's winning line is to walk and bump, though thirteen techniques exist. Three changes, in
the roadmap's order, each moving a number the first one makes visible:

1. The bench reports, per build, how many kinds of action its won fights used and what share of
   their turns the commonest kind took. Target: three kinds or more, none over 60%.
2. What a bump does depends on the weapon wielded and where you stand, with no extra key.
3. A creature that is off balance is an **opening**. More actions make one; some techniques and
   the knife spend one, hitting much harder and ending it.

Done, a player on a Caves floor has a reason each turn to pick among stepping, bumping, making an
opening and spending it, and the bench report shows whether each origin's line does.

## Decisions

- [decision] **An action kind** is what the bot chose on a turn of a fight: `bump` (an attack on an adjacent foe), `shaped bump` (a bump whose weapon shape struck a second creature or knocked one back), each technique and each spell by its name, `shot`, `step back` (a move that is not toward a foe), `approach` (a move toward one) and `wait`. Why by name: Trip and Lunge are different decisions. The cost: a build that cycles three spells passes on names alone; the owner's weekly play is the instrument for that.
- [decision] **The target is judged over acting turns**: the turns of won fights that are not `approach` or `wait`. The share left out is reported beside the numbers.
- [why] The target is judged over acting turns: walking to the foe is not a choice among actions, and counting it let walk-and-bump pass as two kinds under 60% each.
- [decision] **A won fight** is one that ended with no enemy in view, the build alive, and at least one foe dead in it. A fight a foe fled or the bot gave up on is not won.
- [decision] **The target is judged per build over a dive, pooled**: over all acting turns of its won fights, at least three kinds each hold 5% or more, and no kind holds over 60%. Per-fight means are shown beside it. Why pooled: most fights last five turns, too few for three kinds each.
- [decision] **"At par" is the four origins' builds, naive and careful, on the Caves dive.** The bench has no par number; these are the builds the 0.0 gate names ("every origin on this floor").
- [decision] **The tally lives in the bench's floor bot**, at the point it chooses an `Act`, never in a counter in play (`game/CLAUDE.md`: the bench reads the world and fx).
- [decision] **A weapon shape is a part on the weapon blueprint**, `Strikes`, with three variants, read where a bump becomes a blow. Whoever wields the weapon gets it, hostiles too.
  - `Through`: the blow also strikes the creature directly behind the target. The rapier.
    Why not the roadmap's lunge across a gap: the Lunge technique is that, and Fencing invents it.
  - `Arc`: the blow also strikes the creatures on the two tiles that touch both the attacker and
    the target. The sabre. Cleave stays the full circle.
  - `Back(tiles)`: a blow that hits (not a graze) shoves the target, through the existing shove
    rider. The short bow and the crude bow, which bump as clubs: the archer's bump makes the
    distance its shot needs.
  - No spear, axe or mace is added: the roadmap says the weapons that exist. Fists and the
    knives get no shape; the knives spend openings instead (below).
- [decision] **Second victims take an ordinary blow each** (`combat::blow`), enemies of the attacker only, rolled after the target's, and riders are queued after the damage so the dead are not shoved. This draws more from the combat stream on such bumps: seeded fights change, which is expected.
- [decision] **Openings made.** Besides Trip, Headbutt, Lunge at Fencing 5 and waking by harm, which exist:
  - a blow that is deflected leaves its attacker off balance;
  - a creature that steps onto rubble is off balance;
  - a creature shoved into a wall, a closed door or another creature is off balance. A shove
    across open floor makes none. Why: otherwise Shove is Trip with a push and a shorter recharge.
- [decision] **Openings spent.** A part `Spends(damage_pct)` on a technique or a weapon: its blow into an off-balance target deals that much more, and a hit ends the target's off balance. One opening buys one heavy blow. First numbers, for the bench to move: Lunge, Vertical slash and Heavy swing +100%; Knife and Rusty knife +100% on a plain bump.
- [decision] **The bonus is shown before it is taken**: the odds' reasons name the opening and its percent, and a weapon's or technique's look text states its shape or what it spends.
- [decision] **Hostiles spend too.** A hostile with a spending technique ready uses it first when its enemy is open. The goblins' rusty knives spend the opening their shove into a wall made.
- [decision] **The bot learns two things**: `Act::Spend(name)` performs a technique only into an opening, and a spender in a policy is held for one. It does not seek shapes by positioning; a shaped bump is counted when it happens.
- [decision] **No new key and no new screen.** Out of this plan: a bump preview on the map (`intents` and `look` own what the board shows).
- [decision] **Words** follow the bible's voice. Look text, exactly: "Strikes the one behind as well.", "Strikes those beside the target as well.", "A hit knocks back {n}.", "Into an opening: +{n}%." Off balance keeps its on-screen name, "reeling".

## Slices

### 1. The measure — done

Baseline, Caves dive, over acting turns (kinds per won fight, kinds pooled, most used and share; approach and wait left out): pit fighter 2.6, 3, bump 54% (57%); duelist 1.0, 1, bump 100% (51%); hedge mage 2.2, 4, ArcaneLance 37% (29%); wanderer 1.1, 2, bump 85% (52%); careful: pit fighter 2.7, 4, bump 49% (54%); duelist 1.0, 1, bump 99% (50%); wanderer 1.1, 3, bump 75% (49%). In brackets, the share of won-fight turns that were approach or wait. Seven variety misses: both duelists and the naive wanderer miss both the pooled kinds and the share; the careful wanderer misses the share only. The numbers sit in their own table per dive, not per floor row.

- In `game/src/balance/floors.rs`, make the bot's choice of `Act` visible to its fight loop, and
  record per fight the kind of each turn (Decisions, An action kind) and whether a foe died in it.
- If a bump's kind needs telling apart (attack or step), decide it from adjacency when the
  command is issued. Leave `shaped bump` unrecorded until slice 2 gives it a meaning.
- Add to the dive's run record what the report needs: per won fight, the count of each kind.
- In `bench/src/floors.rs`, add three columns to each dive's table: `kinds` (mean distinct kinds
  per won fight), `kinds pooled` (kinds holding 5% or more of the turns of all won fights) and
  `most used` (the commonest kind and its share). Add them to the JSON.
- In `bench/src/targets.rs` and `bench/targets.ron`, add a `variety` target: the builds and dive
  it covers (Decisions, "At par"), a least count of pooled kinds (3) and a largest share (0.6).
  Report its misses under `### Off target` like the others.
- Test the classification and the pooled arithmetic on a hand-built fight record; test that a
  fight with no death is not won.
- Run `cargo balance` and commit the bench report with the change. This report is the baseline:
  copy each origin build's three numbers on the Caves dive into this slice's heading line when
  marking it done.

Done when: the bench report shows the three columns and the variety misses, the tests pass,
`scripts/check.sh` is green, the slice is marked done with the baseline and committed.

### 2. Weapon shapes: through and arc — done (ADR 0028)

- Add the part `Strikes` with `Through` and `Arc` (Decisions) as its own component; list it where
  components are listed and saved, and bump `SAVE_VERSION`.
- Where a bump becomes a blow (`command.rs`, the `Attack` applier), read the wielded weapon's
  `Strikes`, find the second victims, and blow each after the target (Decisions, Second victims).
- If the geometry of `Arc` or `Through` can come from `area::tiles`, use it; if it cannot without
  bending a spell shape, write the two small tile rules beside the bump.
  Why: `Through` is two tiles of a beam, but `Arc` is not a cone as the spells cut it.
- Add `Strikes(Through)` to `data/entities/Rapier.ron` and `Strikes(Arc)` to
  `data/entities/Sabre.ron`.
- Add the look text for a weapon with a shape (Decisions, Words) where `lore.rs` builds an
  item's lines.
- In the bot, record `shaped bump` when a bump's shape struck a second creature.
- Test each shape: who is struck, that allies and the attacker's own summons are not, that a
  wall behind the target stops `Through`, that a weapon without the part strikes one, and that a
  hostile wielding the weapon gets the shape.
- If `front` or `gui` tests fail to load because fixtures lack nothing new, leave
  `fixtures/data/` alone; refresh it with `scripts/fixtures.sh` only if loading breaks.
- Write the ADR for weapon shapes (the part, where it is read, why second victims are ordinary
  blows) and add it to `docs/decisions/README.md`.
- Run `cargo balance` and commit the bench report; name what moved in the commit body.

Done when: the tests pass, the bench report is committed, `scripts/check.sh` is green, the slice is
marked done (naming the ADR) and committed.

### 3. Weapon shapes: back — done

- Add `Back(tiles)` to `Strikes`; bump `SAVE_VERSION` if the saved form changes.
- On a bump that hits with such a weapon, queue the shove rider on the target after the damage,
  as a technique's rider is queued.
- Add `Strikes(Back(1))` to `data/entities/ShortBow.ron` and `data/entities/CrudeBow.ron`.
- Add its look text. Record `shaped bump` in the bot when the target was moved.
- Test: a hit moves the target one tile, a graze and a miss do not, a dead target is not shoved,
  a target with a wall behind stays, a target shoved into a chasm falls as a shoved one does today.
- Run `cargo balance` and commit the bench report; name what moved for the wanderer and the
  goblin archer.

Done when: the tests pass, the bench report is committed, `scripts/check.sh` is green, the slice is
marked done and committed.

### 4. Openings made — done

- When a blow is deflected, apply the `OffBalance` effect to its attacker, through
  `Command::ApplyEffect`, from a handler on the deflection with its own constant in `prio.rs`.
- When a creature's step ends on rubble, apply `OffBalance` to it.
- When a shove stops short because of a wall, a closed door or a creature, apply `OffBalance` to
  the shoved creature. If a shove already logs being stopped, keep its line.
- If the three share the applying code, write it once.
- Test each source and its absence: a deflection but not a dodge; rubble but not floor; a shove
  stopped but not one that ran its length; and that each lasts what `OffBalance.ron` says, read
  from the loaded data.
- Update `docs/gdd.md` (Fights, Openings): its `Now:` line names what makes an opening today.
- Run `cargo balance` and commit the bench report.

Done when: the tests pass, the bench report is committed, `scripts/check.sh` is green, the slice is
marked done and committed.

### 5. Openings spent — done (ADR 0029)

- Add the part `Spends(damage_pct)` as its own component, valid on a technique and on a weapon;
  list and save it; bump `SAVE_VERSION`.
- Where a blow's modifiers are built, add the percent when the blow's source carries `Spends`
  and the target is off balance. For a weapon it applies to a plain bump only.
- When such a blow hits, end the target's off balance through the effect's own expiry command.
  A graze or a miss leaves it.
- Add the opening and its percent to the odds' reasons, and the look text to a spender (Decisions).
- In `ai.rs`, when the enemy is open and a known spending technique is ready and reaches, choose
  it before the others.
- Add `Spends(100)` to `Lunge.ron`, `VerticalSlash.ron`, `HeavySwing.ron`, `Knife.ron` and
  `RustyKnife.ron`.
- Add `Act::Spend(name)` to the bot (Decisions, The bot learns), and hold a build's spenders for
  an opening.
- Test: the bonus applies only into an opening; a hit ends it and a graze does not; a knife's
  technique blow gets no weapon bonus; the reasons name it; a hostile prefers its spender.
- Write the ADR for openings (what makes one, what spends one, why spending ends it).
- Run `cargo balance` and commit the bench report.

Done when: the tests pass, the bench report is committed, `scripts/check.sh` is green, the slice is
marked done (naming the ADR) and committed.

### 6. The origins' lines — done

- Give each origin build in `bench/builds/` (pitfighter, duelist, hedgemage, wanderer, and their
  careful variants) a policy that uses what it starts with: a maker, then a spender or its
  weapon's shape, then the bump. Change no origin's kit or techniques.
- Run `cargo balance` and read the variety columns for the Caves dive.
- If an origin build misses the target, move numbers in `data/` first (a spender's percent, a
  recharge, off balance's length) and rerun, at most three rounds.
- If an origin still misses after three rounds, stop tuning and write under this slice what it
  lacks (for example: the hedge mage has no maker), for the owner.
  Why: a fourth round is design, and casting and shooting as fights of their own are a later plan.
- If any build's survival or pacing target newly misses, restore it before going on.
- Update `docs/gdd.md` (Fights): the `Now:` lines of "The bump is a choice", "Openings are the
  currency" and "Measured" say what is built and the numbers reached.
- Update `README.md` where it describes fighting.

Done when: the bench report with the final numbers is committed, each origin's variety numbers
before (slice 1) and after are written under this slice, `scripts/check.sh` is green, the slice is
marked done and committed.

Built. Policies: pit fighter (and careful) Headbutt, Trip, Bump; duelist (and careful) Trip, Bump;
wanderer (and careful) Trip, Fire, Bump; hedge mage unchanged (Firebolt, ArcaneLance, MagicMissile,
Bump). No policy needed `Spend`: the duelist's rapier and the wanderer's bow have no spender, and
the pit fighter has none either. One number moved: Trip's recharge 600 to 400 (one round). A second
round, off balance's duration 300 to 400, made the wanderer's fights longer and was reverted.

Caves dive, kinds per won fight, kinds pooled, most used (slice 1 then now):
- pit fighter: 2.6, 3, bump 54% then 2.6, 3, bump 47%.
- duelist: 1.0, 1, bump 100% then 2.1, 3, bump 56%.
- hedge mage: 2.2, 4, ArcaneLance 37% then 2.2, 4, ArcaneLance 38% (unchanged).
- wanderer: 1.1, 2, bump 85% then 2.4, 4, bump 36%.
- pit fighter (careful): 2.7, 4, bump 49% then 2.6, 4, bump 41%.
- duelist (careful): 1.0, 1, bump 99% then 2.1, 3, bump 56%.
- wanderer (careful): 1.1, 3, bump 75% then 2.3, 5, bump 33%.

All seven pass the target on the Caves dive. What they lack, for the owner: the duelist's line is
only Trip then bump until Fencing 3 teaches Lunge, so its variety rests on the rapier's shaped
bump; the hedge mage and the wanderer pass on spell names and a trip, with no spender (casting
and shooting stay a later plan's). The duelist still misses survival (floor 3 reached by 1 run in
20, before this plan 1 in 10) and, newly, fight length 8.1.

## Out of scope

- New weapons (spear, axe, mace) and the lunge across a gap as a bump.
- Style principles keyed on openings, and openings made by spells or shots (a later plan; the
  GDD's casting and shooting line is unfinished).
- Showing a hostile's next action (`intents`), and any map preview of a bump's shape.
- Stamina costs, which stay dormant.
- A par number in the bench.

## Connections

**Reads**
- techniques: the `Shove` rider moves the target of a `Strikes(Back)` bump, and a stopped shove applies `OffBalance`.
- combat: a deflected blow's outcome applies `OffBalance` to its attacker; `Strikes` adds victims where a bump becomes `combat::blow`.
- encounters: a step ending on a rubble tile applies `OffBalance`.

**Read by**
- techniques: `Spends` on a technique multiplies its blow into an `OffBalance` target and ends the effect.
- combat: `Spends` on a wielded weapon does the same for a plain bump, read where the blow's modifiers are built.
- ai: `ai.rs` chooses a ready spending technique first when its enemy is `OffBalance`.

## Relations

- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[roadmap]]
- builds_on [[0011-stats-and-weapons]]
- builds_on [[0024-techniques]]
- relates_to [[fair-bench]]
- relates_to [[floor-bot]]
- relates_to [[techniques]]
- relates_to [[fights]]
