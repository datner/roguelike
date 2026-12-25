# game crate — simulation

Pure library. No terminal/graphics crates, no I/O besides loading data files, no clock, no global RNG.

## Module rules

What a module is for is in `docs/MAP.md`; its API is `scripts/map.sh --sigs <path>`. Only rules the code can't show are kept here.

- `game` sits on `game-core` (`game-core/CLAUDE.md`): the kernel files are under `game-core/src/base/` and re-exported at their old `base::` paths. `GameState`'s fields are private to core: read through accessors, queue with `state.queue`; tests use the `testing` accessors (`world()`, `commands_mut()`, `*_mut`).
- Crates and layers: `scripts/units.tsv` gives `game` layer 9 and a line budget that only goes down (`game-split`, ADR 0046). New rules go where the plan's `Crate:` line says; a dependency must point to a strictly lower layer, and `scripts/check.sh units` fails otherwise.

- Parts (ADR 0047, `game-split` Part access): read through `state.part::<T>(e)` or `state.entity(e)` (an `EntityView` for several questions); a read helper takes `reads: Reads<'_>` by value (`state.reads()`), never `&GameState` or `&World`, so handlers can call it too; `state.world` is private to core. Write in the part's owner module (`scripts/owners.tsv`) through `Resolve::parts` (a `#[derive(hecs::Query)]` shape when a rule touches more than one part); others call the owner's verbs. Iterate through `state.select::<Q>()` / `reads.select::<Q>()`, never a query on `world` (`Select::iter` yields in `SpawnSeq` order; `Ctx` and `Sight` carry `reads`, not a world). Part sets built in code are bundles added before the entity exists (`GameState::spawn`, `health::start`). A capability the read API or `Resolve` lacks is a block, never a workaround (no bookkeeping command that only sets a part, no clone past a borrow, no sort of your own); `scripts/core-api.txt` pins their signatures. `health` is the template. An applier's non-part writes (`log`, `fx`, `rngs`, `map`, `memory`, `place`, …) go through `r.beside()`, one split borrow; the primitives are the `Mutate` trait (`Resolve`, `Building`, and `GameState` until slice 12), so an owner verb used by both takes `&mut impl Mutate`. Despawn with everything held through `drop_with_holdings`. `cache::ForfeitRules` is the template for a `Rules` impl.

- `input.rs`/`view.rs` — the seam: frontends pass a `PlayerAction` and read plain views. Anything taking or returning a hecs type stays `pub(crate)`; items cross as `ItemRef` (their `SpawnSeq`). Everything a frontend needs is re-exported from `lib.rs`; keep that list current.
- `map.rs` — `Tile::is_open` is the one walk/see-through check. Out-of-bounds `Grid::get` is `None`: treat it as wall. Tests use `map::tests::room`, never the generator.
- `zone.rs` — changing the generator's draw order or a dungeon's cave tuning changes every seeded world (ADR 0009); `place_stairs_down` uses no RNG.
- `dive.rs` — `dive::build` is the one way to make a floor (new game and stairs alike), its seed from `floor_seed`. Only the player, what they hold and their summons cross floors.
- `camp/` — the site is data (`data/camp.ron`, `site.rs`); what has grown on it is the stored `CampLayout` (`layout.rs`), kept in the lineage file and laid over the site by `dive::camp_floor`; camp growth draws only from `camp::seed`, one `CAMP` stream per operation (docs/specs/camp-generation.md). A building is generated as a `shell::Shell` (a local grid: walls, rock reused as wall, door by preference, yard and open side), divided into its rooms by `rooms::divide`, filled by `furnish` (core, wall, free, outside pieces, each in its room kind; reach by articulation points; undo restores) and judged by `check` before it is kept as a `Standing`. The inn settles on the held ground (`Camp.inn`, no lot) and grows in place into its next tier's building through `camp::rise` (`rooms::grow`: standing walls kept). The scene and first-dive fix are `scene.rs`. Camp is data; nothing hostile spawns there; items left on its floor are `Stashed` while the player is away. While `GameState.kept.first_dive_fixed` holds, `camp::fix` gives the `first_dive` phase that `phase::refusal` and `dive::fixed_entrance_refusal` refuse against (reasons from `data/reasons.ron`). A scene is presentation: no rule reads it, nothing of it is saved.
- `phase.rs` — phases are data (`data/phases.ron`, first = start), saved by key. Whether one can be chosen is `phase::refusal` only. Read the current phase through `phase::current`; never decide behaviour by matching a phase's element (ADR 0027). A phase's `weather` and `air` are look and sound only.
- `origin.rs` — kit, skills and techniques belong to origins (`data/origins.ron`), never to `Player`. `spawn_player` is the one way a player is made and draws no RNG (ADR 0025).
- `dungeon.rs` — dungeons are data (`data/dungeons/<Key>.ron`); spawn counts belong there, never in code. A new generator is a `Generator` variant. Fixtures are placed by `populate` after the items, so everything placed before them stays put.
- `vault.rs` — vaults are data (`data/vaults/<Key>.ron`); `FIRST_DIVE`'s two are never rolled. `dive::build` stamps them last on the map stream, so a floor with none is as it was. `populate` spawns a vault's things before any encounter, and `place` keeps encounters off its footprint. A `Thing` is exactly one of `blueprint` or `find`.
- `cache.rs`, `laid.rs`, `climb.rs` — the finds' mechanics (docs/plans/finds.md): read that plan before changing them.
- `surface.rs` — still look of floor, wall and chasm: from a hash of position and salt, never an RNG.
- `rarity.rs`/`find.rs` — every rarity roll goes through `rarity::roll` on the caller's stream. The find table is `data/finds.ron`; an item it does not list is never scattered. No find may restore health.
- `craft.rs` — `craft::make` is the one way a recipe's product comes to be. A material's properties are read from its blueprint, never its entity. `data/fits.txt` is checked by `the_fit_table_is_current`; rewrite it with `UPDATE_FITS=1` and read its diff.
- `legacy.rs` — a `Record` holds names only, never ids or entities, so it outlives content changes (ADR 0026). Ruins are built once by `build_ruins` on the local `LEGACY` stream: never draw from it elsewhere. The last life's remains are rolled there too (last, so the ruins stay as they were) into `Kept.remains`; `remains.rs` lays them, and a held landing's sign, when a floor is entered (`dive::go`).
- `hint.rs` — call `hint::fire` only from a verb's Do or a command's applier, never a handler or view. A new trigger is a `Trigger` variant, a hint in the data, and a call where the thing is decided.
- `entity.rs` — plain data only. `Attachments` = in use (parts fire); `Inventory` = carried, inert; equipped = attached + `EquippedOn` (ADR 0010). A new component goes on one of the `with_components!` lists, which say whether blueprints can declare it and how saves keep it; a `resolved` or `custom` one also needs a `CustomSaved` variant and its `save_custom`/`load_custom` arms.
- `holding.rs` — every change to `Attachments`, `Inventory` or `EquippedOn` goes through here.
- `blueprint.rs` — the child's field wins per component variant (`equipment` and `spells`: absent inherits, present replaces, `[]` clears). `BlueprintId` is runtime-only: persist names.
- `spawn.rs`/`state.rs` — `GameState::spawn(Spawn)` is the only way to create entities (clippy bans `World::spawn`); describe placement and holder on the `Spawn`.
- `command/` — the only place the world is mutated during play. `GameState::run(command)` queues and applies one command. A verb's command runs through `bracket` (ADR 0037) and costs energy only when its actor is its root's; a Do that must see a sub-action end brackets it itself (`strike::run`) and never calls `state.run`. Only bookkeeping (commands with no actor, and changes to a creature's mind) runs unbracketed in `apply_unbracketed`; a new command that changes the world is a verb. A creature's despawn is deferred to the end of the drain (ADR 0040): `Dead` is a tombstone until then.
- `action.rs` — what the bracket is made of, never mutating (ADR 0038). Consider is the free question and never draws; its pushes are thrown away. `consider` and `preview` are one code path, so a preview and the Do get the same `Asked`; a Do reads parts' decisions only from its `Asked`. Only reactions count toward `MAX_REACTIONS`. A refusal's reason is a name from `data/reasons.ron`, never a string in code; `says` holds `{with}` and `{need}` only.
- `event.rs` — handlers get `&World` and an `Out` and never mutate. A draw names its own subsystem's stream, never another's. A handler registers with the `Side` it hears (`Actor`, `On`, `Both`, `Near`); never test inside a handler which side it is on. An event carries no number a handler can compute from `ctx`.
- `prio.rs` — every handler priority is a named constant, unique per event type.
- `damage.rs`/`strike.rs`/`combat.rs`/`means.rs`/`damage_type.rs` — the combat chain (ADR 0012, 0017, 0037; docs/events.md): the odds are `Strike`'s Consider, shared by preview and Do; armor resists typed damage only; means and damage types are data with the first entries fixed by code (`Melee`, `Missile`, `Spell`; the first seven damage types), a new one goes after them. A damage type's id finds its name only through the `scoped` table: never serialize or keep one outside it. Tests about what a hit does use `testkit::sure_hits`; a test that strikes someone stands them within reach.
- `opportunity.rs` — a verb that provokes says so in `Verb::provokes`; never move a creature by choice outside `Move` or `Perform`, or it escapes the free blow. A new provoking verb must be added to `aim` too (docs/plans/opportunity.md).
- `fov.rs` — refreshed once per player turn, never per actor (ADR 0007). `ai/` perceives through `can_see_player` / `perceives`, never a view per actor; who is an enemy is `side::enemies`, never a check for `Hostile` (ADR 0015).
- `save.rs` — any format change bumps `SAVE_VERSION` (ADR 0008).
- `explore.rs` — judges only from what the player knows.
- `ammo.rs` — a nocked arrow is the launcher's own `Inventory`, a quiver's are the quiver's: no new holder list.
- `tiles.rs`/`light.rs`/`fx.rs` — look only. Sprites are names in content, `SpriteId`s at runtime (ADR 0023); light has no RNG and no clock; `GameState.fx` is never read by the simulation or saved, and positioned effects go through `fx::at` (ADR 0022). A creature's tile is written only by `command::relocate`.
- `spell/` — `Cast` is a verb; a discipline's resources and rules belong to its parts, never to `cast` or the spell data. `footprint` is shared with `aim` and `ai::spell_at` (ADR 0014); skill (ADR 0017) is applied in `inspect_cast` only.
- `area.rs` — what a shape covers is decided here and nowhere else.
- `ranged.rs`/`aim.rs` — `aim` previews through the same functions the command uses (ADR 0013). Never roll or pay in `ranged.rs`: that is `Strike`'s.
- `sleep.rs` — a `Dozing` creature is inert until `Wake`; `harmed` is called only from the real resolution of a blow, never from odds or previews.
- `skill.rs`/`discovery.rs`/`training.rs`/`style.rs`/`technique/` — skills are names in data and saves, `SkillId`s at runtime; store XP, derive levels; XP is granted only through `skill::train` (stakes) or `skill::gain` (lessons, no stakes) (ADR 0017–0019, 0024). A new technique requirement is a `Need` variant checked in `unmet`; a refusal is a `Refusal` with a reason from the data, never a string.
- `spark.rs` — what a fired spark brings (`Command::Spark` → `spark::bring`): spark entries from the strongest creature faced, the learner's attachments, then `data/sparks.ron`; granted through `discovery::bestow`, so a spark and a discovery give a thing the same way (docs/plans/sparks.md).
- `explain.rs`/`thought.rs` — explanations and thoughts are their own data; the text states nothing the view derives. `explain::words_keep_their_rules` checks it.
- `telling/` — told text is built from facts (ADR 0035): the `Ledger` is written only where a why-line is built; `tell::tell` draws only from its own `TELLING` stream. Rerun `scripts/tell.sh proof` when angles, fragments or fact weights change.
- `lore.rs` — Beast lore grows only by first sightings; `inspect` is the one place that decides what looking reveals.
- `balance.rs` — the bench's simulation (docs/plans/balance.md): a build starts as its origin; it measures by reading the world and `fx`, never by counters added to the game. Nothing in play calls it.
- `testkit.rs` — test-only `Spawn` shortcuts: add one when a component is used by more than one test. It holds ADR 0037's proof of containment (`docs/events.md`, Worked cases): copy one when a new kind of part needs a model.

## Patterns

- **One concern per part.** A component's data describes what it is or does; how it reads or shows goes in its own part or entry (the same file is fine), never extra fields on a mechanical struct.
- **Reacting.** Register a handler for (event, component) with a `prio.rs` priority and a side; answer `Consider<V>` (`ev.ask`, `ev.refuse(reason)`) or `Done<V>` (`ctx.out.push` a consequence, `react` a reaction).
- **Changing the world.** A new action is a verb (`add-command` skill), its Do the one mutation. Read in a scoped block, drop the borrow, then write; push more commands rather than recursing.
- **hecs borrows.** A live `query` or `get` blocks `get::<&mut _>` on the same component: collect first, then mutate; never hold results across `apply_commands`.
- **Randomness.** Take `&mut Pcg64` and pass your subsystem's stream. A new subsystem gets an id in `rng::stream` and an `Rngs` field (ADR 0005). Never create an RNG mid-simulation. The order of draws within a stream is part of determinism: changing it changes seeded worlds, so say so.
- **Log messages about an entity** go through `grammar::Subject::of(world, entity)`.
- **Time.** Anything timed stores `start` + `duration`; ask `Timed::is_active(now)`. Change durations only with `Command::ModifyDuration`. A `Timer` applier re-validates and no-ops when stale (ADR 0006). A verb's `cost` names a constant in `cost.rs`.
- **Collections:** `BTreeMap`/`BTreeSet` or `Vec`; a never-iterated `HashMap` needs `#[expect(clippy::disallowed_types, reason = "...")]`.

## Tests

```rust
let mut state = bare_state(); // the hand-built room, player at (1, 1)
state.run(Move { actor: state.player, dir: Dir::E }.into());
assert_eq!(*state.world.get::<&Position>(state.player).unwrap(), Position { x: 2, y: 1 });
```

- Every new `Command` gets tests for its success path and each failure path, log message included.
- New generation code gets a same-seed-same-result test; other tests use `bare_state` and `map::tests::room`.
- Build blueprints inline unless the test is about loading `data/`.
- A test never pins what the content says: give it values of its own or compare with the data it loaded (`testkit::data()`). Design claims are the bench's. `scripts/nudge.sh` reruns the tests with the data's numbers moved.
- `properties.rs` checks what the architecture promises (determinism, saves, previews, invariants) over generated games. A new player action gets an `Act`; a rule that must hold after every turn goes in `invariants`. `PROPTEST_CASES=1000` for a deeper run; commit `game/proptest-regressions/` with the fix.
