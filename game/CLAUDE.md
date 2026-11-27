# game crate — simulation

Pure library. No terminal/graphics crates, no I/O besides loading data files, no clock, no global RNG.

## Module rules

What each module is for is in the index (`docs/MAP.md`); its API is
`scripts/map.sh --sigs <path>`. This list keeps only the rules the code
can't show at a glance.

- `input.rs`/`view.rs` — the seam: frontends pass a `PlayerAction` and reads plain views. Anything taking or returning a hecs type stays `pub(crate)`; items cross as `ItemRef` (their `SpawnSeq`).
- `map.rs` — `Tile::is_open` is the one walk/see-through check. Out-of-bounds `Grid::get` is `None`: treat it as wall. Tests use `map::tests::room` (hand-built 40×20), never the generator.
- `zone.rs` — `place_stairs_down` uses no RNG; changing the generator's draw order or a dungeon's cave tuning changes every seeded world (ADR 0009).
- `dive.rs` — a floor exists only while the player is on it; `dive::build` is the one way to make one (new game and stairs alike), its seed from `floor_seed`. Only the player, what they hold and their summons cross floors.
- `camp.rs` — camp is data (`data/camp.ron`); a new game starts there when content has one (tests built from `test_blueprints` have none, so start on a floor). Nothing hostile spawns there. Items left on its floor are `Stashed` (no `Position`) while the player is away, so a floor never sees them; `dive::enter` swaps them out and back.
- `phase.rs` — phases are data (`data/phases.ron`, first = where the world starts); saved by key, passed as an index. Whether a phase can be chosen is `refusal` only (shared with the frontends through `PhaseView.refused`); a dive keeps its phase in `Place::Floor`, so it never changes mid-dive. Read which phase holds through `phase::current`, never `state.phase` or the place directly; never decide behaviour by matching on a phase's element (ADR 0027). A phase's `weather` (`phase::weather`) is look only: the frontend draws it, no rule reads it. Its `air` (`phase::air`, a name) is look and sound only the same way: the frontend plays it.
- `origin.rs` — origins are data (`data/origins.ron`, first = the default); an origin's blueprint inherits the bare `Player`, so kit, skills and techniques belong to origins, never to `Player`. `spawn_player` is the one way a player is made; it draws no RNG (ADR 0025).
- `dungeon.rs` — dungeons are data (`data/dungeons/<Key>.ron`), checked against the blueprints at load; spawn counts belong there, never in code. A dungeon picks its layout with `Generator` (`Cave` in `zone.rs`, `Rooms` in `rooms.rs`); a new generator is a variant there.
- `legacy.rs` — a `Record` holds names only (`Made`, skill names, keys), never ids or entities, so it outlives content changes; readers skip a name that no longer exists (ADR 0026). Ruins are built once, by `build_ruins` from `GameState::new_in_lineage`, on a local `LEGACY` stream: never draw from it anywhere else.
- `entity.rs` — plain data only. `Attachments` = in use (parts fire); `Inventory` = carried, inert; equipped = attached + `EquippedOn` (ADR 0010).
- `holding.rs` — every change to `Attachments`, `Inventory` or `EquippedOn` goes through here. Save and event dispatch read them directly.
- `blueprint.rs` — inheritance: the child's field wins (per component variant; `equipment` and `spells` absent inherit, present replace, `[]` clears). Names are validated at load and resolved to runtime-only `BlueprintId`s: never serialize one, persist names. `equipment` must fit the owner's `Body` (checked at load).
- `spawn.rs`/`state.rs` — `GameState::spawn(Spawn)` is the only way to create entities (clippy bans `World::spawn`); it assigns `SpawnSeq` (and `Energy` to anything with `Speed`). Describe placement and holder on the `Spawn` rather than inserting them afterwards.
- `command.rs` — the only place the world is mutated during play. `GameState::run(command)` queues and applies one command; push several and apply once only when they must share a drain. Commands involving a `Dead` entity are skipped in one check; a new variant lists its entities in `Command::participants`.
- `event.rs` — handlers get `&World`, the map, an RNG and an output `Vec<Command>`; they never mutate the world.
- `prio.rs` — every handler priority, as a named constant (never inline). Unique per event type (`on` panics on a duplicate).
- `combat.rs` — armor resists typed (melee) damage per kind, summed over worn pieces; untyped effect damage passes (ADR 0012). Damage previews run on a cloned combat stream. A blow resolves through `combat::odds` (the `AttackOdds` event, side-effect free) then `combat::resolve` (ADR 0017); tests about what a hit does use `testkit::sure_hits`.
- `fov.rs` — refreshed once per player turn, never per actor; AI sight reuses it (ADR 0007).
- `entity.rs` `with_components!` — a new component goes on one of its lists, which say both whether blueprints can declare it and how saves keep it; `blueprint.rs` and `save.rs` build their types from it. A `resolved` or `custom` one also needs a `CustomSaved` variant and its arms in `save_custom`/`load_custom`, remapping any `Entity`/`BlueprintId` both ways.
- `save.rs` — any format change bumps `SAVE_VERSION` (ADR 0008).
- `explore.rs` — judges only from what the player knows (seen tiles, remembered items, sleepers on seen ground or `Noted`: `sleep::seen_sleepers(.., true)`, whose hearing paths keep out of). `ExploreItems` is game state and saved.
- `ammo.rs` — a nocked arrow is the launcher's own `Inventory`, a quiver's arrows are the quiver's: never add a new holder list for them. `Fire` takes the nocked arrow first, then an *equipped* quiver.
- `tiles.rs` — sprites are names in content and saves, `SpriteId`s at runtime (never saved); `Cell.sprite` is set only on tiles in view (ADR 0023). Frames turn on the frontend's clock (`Sprite::frame`).
- `light.rs` — light is data (`render_layers`: unlit cells plus a `Lit` per tile); `render_view` bakes it in, for a frontend that can only colour cells; `render_layers` returns `Layers`, the creatures apart from the ground (`flat` draws them back) and which is the player's. Only tiles in view are lit, fading with distance; no RNG, no clock.
- `fx.rs` — effects are animation-only: `GameState.fx` is never read by the simulation or saved. Push positioned ones through `fx::at`, which drops what the player can't see (ADR 0022). A creature's tile is written only by `command::relocate`, which pushes the `Move`; a melee blow's `Strike` is pushed where it resolves (`combat::blow`, `deal_damage`) with its `Weight` (ADR 0033). A blow or death out of sight within `EARSHOT` pushes `Fx::Heard` instead (the one effect for what is unseen), and `time::submit` logs at most one heard line a turn (`tell_heard`). `Fx::Heard` is look and sound only, as a phase's `air` is: no rule reads it. `Fx::Grew` (a skill's rise, pushed in `skill::gain` for the player only; none for a weightless skill) is the same. `Fx::Opened` is pushed from `effect::apply_effect` whenever an opening is made or renewed, so every way of making one shows; `light::Creature.open` (an active `OffBalance`, not a wind-up) says it is still there.
- `spell.rs` — a cast runs `ModifyCast` (caster), `CheckCast` (spell, then caster), `CastRisk`, `PayCost` (whoever claimed); resources, their rules and the stat a spell scales with belong to discipline parts (`CooldownCasting`, `ManaCasting`, `BloodCasting`, a `Scroll`), never to `cast` or the spell data; pools are `value` + `as_of` computed on read. Payloads (`SpellDamage`, `Area`, `Chain`, `Summon`, `Delay`) are read in `footprint`/`cast` only, and `footprint` is shared with `aim` and `ai::spell_at` (ADR 0014). Skill (ADR 0017) is applied in `inspect_cast` only: `skill::cast` names the skills, their level strengthens the strike and steadies the fizzle chance.
- `area.rs` — pure geometry: what a shape covers is decided here and nowhere else; `spell::footprint` is the one caller, for both the cast and `aim`, so the preview and the cast agree.
- `ranged.rs`/`aim.rs` — flight is `ranged::flight` (a line, first creature or wall wins); `aim` previews through the same functions the command uses, so keep them shared (ADR 0013). Missile damage is untyped by `AfterHit`: only melee fires it.
- `sleep.rs` — a `Dozing` creature is inert (`ai::decide`/`notice`/`route` leave it be) until `Command::Wake`; ways to wake it are `stir` (perceives an enemy within `Sleeps.hears`), `harmed` (called from the real resolution of a blow, shot, shove, damage or effect, never from odds or previews) and `alarm` (a first `Notice`). Nothing there reads `Encounter`.
- `ai.rs` — perception of the player goes through `can_see_player` (ADR 0007), of anyone else through `perceives` (both in the player's view, ADR 0015); never compute a view per actor.
- `side.rs` — who is an enemy is `side::enemies`, never a check for `Hostile`: summons take their owner's side (ADR 0015).
- `skill.rs` — skills are names in data and saves, `SkillId`s at runtime (ADR 0017). Store XP, derive levels (`skill::level`). Which skills an action uses is decided in one function per action kind (`skill::melee`); XP is only granted through `skill::train`, from the applier of an action that counted (enemy, stakes).
- `discovery.rs` — discoveries are checked only from `skill::train` (stakes), never from practice; a proficiency is a blueprint with `Proficiency`, attached to the learner (ADR 0018). `Discovered` is saved by name. Thoughts (`thought.rs`, `data/thoughts.ron`) are their own data, never fields of `DiscoveryDef` or `Style`, and checked at load (one per skill requirement, no skill name or digit, short sentences).
- `style.rs` — a known style is carried, the followed one attached (ADR 0019); styles never count toward a use's level, only train through `skill::train`. Which styles a use follows is `following` (its domains, `follows`, and `wielding` read from the hand). Principles are entries in `Style`, handled by `Style` handlers or asked with `principle`.
- `technique.rs` — techniques (ADR 0024) are attached like spells but paid in turns, `Recharging` and `Stamina`, never through disciplines. `inspect`/`ready` and `footprint` are the one check, shared by `Perform`, refused input, the list, aim and AI. A technique's blow goes through `combat::blow` like a bump; a new requirement is a `Need` variant checked in `unmet`.
- `training.rs` — lessons and practice grant XP through `skill::gain` only, never `skill::train`: no stakes, so no familiarity, styles or inspiration (ADR 0017). A studied thing's parts each teach one way (`Lesson`, `Teaches`, `Memoir` caps, `Reveals`); a new way is a new part read in `study`.
- `telling/` — told text is built from facts (ADR 0035). The `Ledger` (a saved part on the player) is written only where a why-line is built (`combat::blow`, `ranged`'s shot, `deal_damage`), by `Command::KeepLedger` once a player turn (`time::submit`) and on arrival (`dive::enter`); it draws no RNG and no rule reads it. A death's facts are gathered once, by `facts::of_death` from `die`, onto `DeathView.facts`. Telling's content (`data/telling/`: angles, fragments, connectives, causes) is `Blueprints::telling`, loaded by `words::Words::load` and checked there (content with no `data/telling/` has empty words and tells nothing). A `Record` keeps the death's `Facts` and the telling's seed, and `legacy::summary` tells them again into `LifeView.told` (a record with no facts gets the `plain` line), so the death screen and the Fallen list read one telling. `tell::tell` draws only from its own `TELLING` stream, seeded per telling, never from `Rngs`; the realiser joins fragments and writes no words of its own. A speaker tells only what its `know` passes; a ruin's `Epitaph` (a saved part, rolled in `build_ruins` on its own generator, never the `LEGACY` stream) keeps facts, teller and seed, and `lore::inspect` tells it again each look. An angle is a candidate only for its `occasion` (Death, Ruin, Arrival). A floor's traces are told by `traces::tell` from `facts::of_arrival`, which reads the world and draws nothing; it lays out facts by their place among the facts (a floor has one `Dwellers` a family), worded per family from `data/telling/traces/` (a family is the blueprint, or its nearest ancestor, with a file; `_.ron` names nothing). Owner-facing samples: `scripts/tell.sh`; the proof over the floor bot's deaths (`balance::dive_death`; angle and fact rates), `scripts/tell.sh proof` into `docs/telling/proof.md`: rerun it when angles, fragments or fact weights change.
- `lore.rs` — Beast lore grows only by first sightings (`sight`, after `fov::update`); `inspect` is the one place that decides what looking reveals.
- `balance.rs` — the bench's simulation (docs/plans/balance.md): a build starts as its origin (`spawn_player`, never a hand-made player); drives the player through `time::submit` like the keyboard, against dolls that never act; measures by reading the world and `fx`, never by counters added to the game. Nothing in play calls it.
- `testkit.rs` — test-only methods on `Spawn` (`thing("knife").item().at(3, 1).make(&mut state)`) and `last_log`. Add a shortcut when a component is used by more than one test; `.with(c)` covers the rest.

Everything a frontend needs is re-exported from `lib.rs`; keep that list current.


## Patterns

**One concern per part:** a component's data describes what it is or does, nothing else. How it reads (words, verbs, phrasing), how it is shown and other auxiliary data go in their own part (`Name`, `Verb`), never as extra fields on a mechanical component like `Technique` or `Spell`. The same holds for any data struct: give a separate concern its own entry instead of growing the struct.

**Reacting to something (a part's behaviour):** register a handler for (event, component) in the `EventRegistry` with a priority from `prio.rs`. It may rewrite the event, stop propagation, or push `Command`s into `ctx.out`. It must not mutate the world.

**Changing the world:** add a `Command` variant, handle it in `apply_commands` through a small `fn` taking `&mut GameState`. Handlers read what they need in a scoped block, drop the borrow, then write. If a handler wants to trigger follow-up effects, push more commands rather than recursing.

**hecs borrows:** a live `query` or `get` borrow blocks `get::<&mut _>` on the same component. Collect into a `Vec` (or compute a value) first, then mutate. Don't hold query results across `apply_commands`.

**Randomness:** take `&mut Pcg64` as a parameter and pass your subsystem's stream (`&mut state.rngs.combat`, `.spawn`, `.map`). Never draw from another subsystem's stream; a new subsystem gets a new id in `rng::stream` and a new `Rngs` field (ADR 0005). Never create a new RNG mid-simulation. Order of RNG calls within a stream is part of determinism — changing it changes seeded worlds for that subsystem, so mention it when you do.

**Log messages about an entity:** build them with `grammar::Subject::of(world, entity)` — `sentence("take", "3 damage")`, `possessive()`, `verb(..)` — so the player reads "You take…" and others "The goblin takes…". `Name` holds the bare noun ("goblin"); `Subject` adds "the".

**Time:** anything timed stores `start` + `duration` and derives its end; ask `Timed::is_active(now)`, never a timer. Change durations only with `Command::ModifyDuration`. Timers are idempotent checks, so a new `Timer` variant's applier must re-validate and no-op when stale (ADR 0006). A new player/AI action gets a cost in `cost.rs`.

**Collections:** `BTreeMap`/`BTreeSet` or `Vec`. If a `HashMap` is truly needed and never iterated, use `#[expect(clippy::disallowed_types, reason = "...")]` with an honest reason.

## Tests

The standard shape — build a state from a seed, queue commands, apply, assert:

```rust
let mut state = bare_state(); // state::tests: the hand-built room, player at (1, 1) only
state.run(Command::TryMove(state.player, Dir::E)); // queue + apply_commands
assert_eq!(*state.world.get::<&Position>(state.player).unwrap(), Position { x: 2, y: 1 });
```

- Every new `Command` gets tests for its success path and each blocked/failure path (including the log message).
- New generation code gets a same-seed-same-result test. Tests not about generation use `bare_state` / `map::tests::room`, never a generated zone.
- Build blueprints inline in tests unless the test is specifically about loading `data/`.
- A test never pins what the content says. Give it values of its own, or compare with the data it loaded (`testkit::data()`, the only way in): "the kit is what the blueprint lists", not "a bow, a quiver and a torch"; "max is base + per_level × level", not "28". Design claims ("rats come in packs") are the bench's. `scripts/nudge.sh` (in `check.sh`) reruns the tests with the data's numbers moved.
- `properties.rs` checks what the architecture promises (determinism, saves, previews, invariants) over generated games: a seed plus `Act`s through `take_turn`. A new player action gets an `Act`; a new rule that must hold after every turn goes in `invariants`. 64 cases a property; `PROPTEST_CASES=1000` for a deeper run. A failure prints its shrunk seed and acts, and proptest keeps it in `game/proptest-regressions/` (commit that file with the fix).
