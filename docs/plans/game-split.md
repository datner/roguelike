---
permalink: roguelike/plans/game-split
title: game-split
type: plan
status: done
open_slices: 0
---

# Plan: game-split

Summary: `game` becomes `game-core` (vocabulary and kernel), one crate of rules per system, and a thin assembly on top, with dependencies pointing down only, the closed lists kept closed, and a checked line budget per crate so none grows back into one slow unit.

Read first: `docs/decisions/0001-workspace-and-rendering-seam.md`, `docs/decisions/0002-command-queue.md`, `docs/decisions/0037-every-action-is-bracketed.md`, `game/CLAUDE.md`, `game/Cargo.toml` (the `testing` feature), `game/src/lib.rs` (the module list, `testing`, `testkit`), `scripts/check.sh` (`--changed`'s scoping, `boundary`).

## Goal

The handoff measured a one-line change to `game` at 58 to 60 s with kache off and read it as rustc's front end over one unit of about 80k lines. Slices 1 and 3 corrected that (`## Measured`): about 85% is LLVM codegen; `lto = "off"` took 24% off a full build; and in a builder's worktree kache's adaptive incremental holds an edit to 12 to 19 s once the worktree has paid two full builds of about 85 s (one with `lto` on). What the split still buys is judged against those numbers: each worktree's two full builds, edits to a widely used type, and several worktrees rebuilding all of `game` at once.

A rough count (2026-12-19) puts about 15k lines in what would be vocabulary and kernel (`command/`, `state/`, `time`, `rng`, `map`, `event`, `save`, `content`, `blueprint`, `entity`, `cell`, `input`, `fov`, `lib`; generous, since `command/` holds handlers) and about 65k in system rules. The rules are where the time is, so they are what moves out.

After this plan, an edit to a system's rules rebuilds that system's crate and the thin assembly, and a worktree gets every other crate from kache; an edit to the vocabulary rebuilds everything, but as several smaller crates in parallel. Slices 1 to 3 measured and guarded; the cut slices are written from `## Measured`, staged inside `game` so every slice lands green, and several run at once where their files don't overlap.

## Decisions

**Shape**

- [decision] **Split by kind: vocabulary and kernel at the bottom, rules in the middle, routing at the top.** Dependencies point down only:
  - `game-core` (layer 0): the vocabulary (every component, command payload, event and blueprint family, and the closed lists naming them) and the kernel (`World`, `GameState`, bracket, queue, time, rngs, grids, the content loader, the save code). Data and the kernel's own mechanics; no system's rules.
  - system crates (layer 1: `game-camp`, `game-combat`, …): each system's rules as free functions over core's types (handlers, generation, AI, checks). They depend on `game-core` only.
  - `game` (layer 9): the assembly. The exhaustive `match`es routing each variant to its system's handler (`Command::Move(..) => bracket(state, movement::apply, ..)`), the event registrations, `with_map`. The only game crate `front`, `gui`, `bench` and `camplab` may name.
- [why] In an ECS with a command queue the vocabulary is what systems share: combat reads `Health`, `Equipment` and skills and pushes commands that health and AI handle. Giving each system its own types (a trait per closed list, impls beside the types; considered and rejected 2026-12-19) turns every such read into a sibling dependency or pushes the type back into core, and makes the kernel generic or `dyn` over the commands it queues. What is truly per-system is the rules: most of the lines and most of the edits. Plain data and free functions need no generics and read as text.
- [decision] **The closed lists stay closed, each in one file in `game-core`.** `Command`, the component list (`with_components!`, `ComponentDef`, the save macro), `Blueprints`' fields, `Rngs`' streams stay enums, macro lists and struct fields naming every system; the event registrations stay one list in the assembly. No runtime registry, no `Box<dyn …>`, no trait layer in their place.
- [why] A missing arm is a compile error, where a registry makes it a runtime `panic!` or a lost component; and one file names every system for an agent reading text ([[Closed lists stay closed]]).
- [decision] **A system's rule written as an inherent method on a core type moves to a free function in its system crate.** Constructors, accessors and the type's own invariants stay. An extension trait only where call sites read much worse as functions.
- [why] The orphan rule keeps inherent `impl`s in the type's crate; left there, rules drag core back into the old `game`. Slice 1 measures these lines; they are the bulk of each cut's work.

**Rebuild cost**

- [decision] **Plan for no early cutoff: any change to a crate recompiles every crate above it.** Cargo marks a crate dirty when a dependency's inputs change and never compares its output, so even a private function body edited in `game-core` re-runs rustc on every system crate and the assembly (cargo issue #17439, "Support for early cutoff", open as of 2026-12). kache keys on the dependency's rlib, which changes too. The payoff is crate size and parallelism, not skipped crates.
- [why] Owner's question, 2026-12-19 ("shouldn't linking let a kernel change skip dependents?"): in C a body change recompiles one file and relinks; Rust's unit is the crate and cargo has no interface-only fingerprint. If #17439 lands, a separate kernel crate starts to pay on its own; revisit then.
- [decision] **The split is also what lets kache share `game` across worktrees.** kache shares dependencies between worktrees, but `game` is the crate every slice edits, so each worktree's `game` is a fresh miss: about 220–237 MiB of artifact and one full rebuild per worktree, all competing for the same cores (kache stats, 2026-12-19: `game` fills the slowest-miss list, one at about 23 min under contention). Split, a worktree that edits one system's rules gets `game-core` and every other system crate from the cache that `main` or another worktree filled, and rebuilds only its system crate and the assembly.
- [why] Owner, 2026-12-19: worktrees fight over the cache and double `target/`, and kache only mitigates that. The measurements so far time one checkout alone; the cost builders actually pay is several `game` rebuilds at once, and only smaller crates make most of that a cache hit.
- [decision] **A vocabulary change rebuilds everything, and that is accepted.** A slice that adds a component or variant pays one full (parallel) rebuild; its test loop after that is the system's alone.
- [why] It is the price of closed lists, paid only when the vocabulary changes, and smaller than today's price, which is paid on every edit.
- [decision] **The kernel is kept to mechanism, so it changes rarely (target: 0 to 2 times a plan), and stays in `game-core` with the vocabulary: no separate kernel crate.** Revisit if cargo gains early cutoff (issue #17439).
- [why] Slice 1 measured it: the kernel (`state`, `command`, `time`, `event`, `rng`, `action`) is about 8,400 lines, touched by about one edit in six, and names `Command` variants in 56 places and `Blueprints` in 22. A kernel crate would spare only its own lines on a vocabulary change, and only after making the queue generic (`Queue<C>`); that buys little and costs a type parameter on `GameState`. Owner, 2026-12-19: a well-designed kernel changes 0 to 2 times a plan, which the API snapshot (Part access) now watches.

**Boundaries**

- [decision] **Every crate has a layer number in `scripts/units.tsv`; a workspace dependency must go to a strictly lower layer and be listed.** The check reads `cargo metadata` and covers normal, build and dev dependencies. Core 0, systems 1 (a system that needs another goes to 2, listed, with a `why`), assembly 9, frontends and tools 10.
- [why] Cargo refuses crate cycles already; what it allows is a web of siblings, which rebuilds as much as one crate did, and dev-dependency cycles (`game-core`'s tests using a system), which compile core twice and hide the coupling. A layer number makes both impossible and a sibling edge a visible, reviewed line.
- [decision] **Two systems talk through core, not to each other.** First choice: a command or event the other system handles (the assembly routes it). Second: a pure function over core types moved into `game-core`, if it is a type's invariant rather than the other system's rule. Last: a listed layer-2 dependency with its `why`.
- [why] Each step down that list adds coupling; core's budget is lower than a system's, so moving code into it is a cost the slice weighs.
- [decision] **The command seam stays closed across every new crate boundary.** A system crate never gets `&mut World` or a `pub` mutator of `GameState`: it reads through `&GameState` (or a narrower view), pushes `Command`s, and an applier mutates only through the bracket's `Resolve` capability (Cutting the giant, Part access). Every `pub(crate)` item that becomes `pub` is listed in its cut slice and is read-only or a constructor.
- [why] ADR 0002 and 0037: only commands change the world and every action runs through the bracket. A `pub` mutator would open that seam to every crate above, `front` included.
- [decision] **The first cut is `game-core`; systems are lifted off it after, fewest crossing edges first.** `camp` and `worth` are not assumed leaves: `camp` is reached from `blueprint.rs` and `dive.rs` (9 references each), `state/mod.rs` (6) and `phase.rs` (3).
- [why] A system cut before core exists would depend on all of `game`, the web this plan rules out; each crossing edge becomes a `pub` item or a command, so the fewest is the cheapest cut.

**Tests**

- [decision] **Test support becomes `game-testkit` (layer 1, dev-dependency only), and a system crate's tests load only core and that system.** It holds what `testkit` (`testkit::data()`) and `testing` (the `testing` feature's helpers) hold today, and builds a `GameState` from an explicit world over core's types; a test that plays a whole game (populate, routing) uses `game::testkit` in the assembly. A test needing two systems lives in the higher one or in the assembly.
- [why] Tests live beside their code and use both modules; a system crate whose tests can't reach them can't move its tests, and moving tests is half the win. A testkit that loaded the whole game would depend on the assembly and recreate the dev-dependency cycle.

**Guards**

- [decision] **Each crate has a line budget in `units.tsv`, checked by a `units` step in `check.sh`.** It counts Rust lines under `<crate>/src`, tests included, and fails a crate over budget, naming its three largest top-level modules. It runs in `lint` and in `--changed` whenever a crate's Rust changed.
- [why] `game` reached 80k lines one slice at a time and nothing said so until a rebuild took a minute. Lines are the proxy because a full build's codegen grows with a unit's code and a count is deterministic where a timing is not; the 0.75 s per thousand once given here assumed front-end time and is withdrawn (slice 1: codegen is about 85%, macro expansion about 0.1%).
- [decision] **The default budget is 20k lines, `game-core`'s 30k (owner, 2026-12-19: "we can always do another pass on it"); raising one is the owner's call**, asked in the slice that would cross it. A crate over budget carries its own number and a `why` naming the slice that brings it under; each cut lowers `game`'s row, so it only ratchets down.
- [why] A budget anyone may raise is no budget; asking costs one question, a split later costs a plan like this one.
- [decision] **A new game system declares its crate when its plan is written.** A game-system plan gets a `Crate:` line after `Read first:` (`Crate: game-camp (new)`, or `Crate: game-core (vocabulary only)`), and `scripts/plans.sh --lint` refuses an open plan without one.
- [why] The cheap time to draw a boundary is before the code exists; the design session is already deciding the seams.

**Tooling**

- [decision] **The tools read the crate list from `units.tsv`.** `check.sh --changed` scopes by `<crate>/src/<module>` for every crate in it; `scripts/map.sh`, `scripts/item.sh` and the `boundary` check take their crate lists from it instead of the hard-coded `game front gui bench`; a new crate joins all of them by adding one row.
- [why] Each of these hard-codes the crate list today; a crate they miss is one the check, the map and the builders' lookups don't see.
- [decision] **`docs/MAP.md` stays one line per file, grouped by crate in layer order.** Each crate's heading carries its layer and role from the tsv; `game-core`'s names the files holding the closed lists as the index of every system, and `game`'s names the files holding the routing matches.
- [why] MAP is in every session's context and grows with files, not items, so the split adds only crate headings and changes paths. Layer order reads vocabulary before the rules over it, and the closed-list files stay one lookup away.
- [decision] **`scripts/modgraph.sh` (slice 1) is kept and takes a crate name**; the ADR names it as the measurement to run before any future cut.
- [why] The next time a crate nears its budget, the measurement this plan needed is one command.

**Cutting the giant**

- [decision] **Every cut is staged inside `game` first, behind a ratcheted edge list, and lifted into its crate only once it names nothing above it.** `game-core` grows as `game/src/base/` (not `core/`: a module named `core` shadows the `core` crate in paths); `scripts/modgraph.sh game --leaving base` prints every edge from the set to the rest, and `scripts/cut-edges.tsv` lists the edges still allowed. The `units` step fails on an edge not in the file, on a count above the listed one, and on a listed edge that no longer exists, so each slice deletes the lines it closed. A slice may add lines only for the existing edges of a module it moves into the set in the same diff, each `why` naming the slice that closes it, and only to a system *type* a later slice moves into the set; an edge to a system *rule* (a function) never goes in the list: it moves to the assembly or becomes a function the assembly passes in, or the slice blocks with it. Review checks this at landing; the check does not need to. The lift itself is then a path rewrite.
- [why] The non-test graph is one strongly connected component of 64k lines, and the proposed core has 92 edges into about 40 system modules (`command` 34, `blueprint` 22, `state` 16, `save` 5, `entity` 3, `action` 3, the rest 1 each; measured 2026-12-19 with `scripts/modgraph.sh game`). Cutting that in one crate move means a slice that doesn't compile until it is finished. Staged in place, every slice lands green with the tests unchanged, and the edge list says how far there is to go. Moving a module in brings its existing edges with it; listing them counts coupling that was already there (T89's block, 2026-12-20: `command` and `state` bring about 40 that slices 8 to 11 close).
- [decision] **A system type that core names moves into core; the system's rules stay.** `Blueprints`' fields hold system types (`Crafting`, `Legacy`, `Reasons`, `Hints`, `MeansTable`, `Words`, `Thoughts`, `Explanations`, `FindDef`, `CampFile`, `Discovery`, `SkillBook`, `StyleDef`, `TechniqueDef`, `OriginDef`, `Phase`, `Tiles`, …), and `action.rs` holds `Means`, `ReasonId`, `SkillId`, `Provoked`. Each moves to `base/<system>.rs` with its constructors, accessors and load-time validation that reads only the type (`legacy::check`, `find::check`, `thought::resolve`, `craft::fits`); validation that reads another system's rules stays in the system and is called by the assembly after loading.
- [why] It is the Shape decision applied: vocabulary in core, rules above it. Load checks that read only their type are the type's invariant.
- [decision] **The command routing is the assembly's; the bracket stays generic in core and takes each verb's rules as a type.** `command/apply.rs`, `attack.rs`, `death.rs`, `movement.rs` and `screen.rs` route variants to system rules (`ai::remember`, `combat`, `spell`, `dive::place_view`, `telling::ledger::keep`, …), so they belong to the assembly. The verb trait splits in two, both in core:
  - `Verb` keeps only data: `NAME`, `actor`, `participants`, and the associated types `Ask` and `Result` that events name (`Asked<V::Ask>`, `Done<V>`). It is implemented beside each payload in core.
  - `Rules<V: Verb>` holds the rules: `on`, `how`, `cost`, `ask`, `settle`, `unreachable`, `provokes` over `Reads`, and `act(verb: V, r: &mut Resolve, action: &Action, asked: Asked<V::Ask>) -> V::Result`, with today's defaults. Each system crate implements it on a unit struct of its own per verb (`pub struct StrikeRules; impl Rules<Strike> for StrikeRules`).
  - `bracket::<V: Verb, R: Rules<V>>(state, verb, cause)` runs Consider, Commit and Attempt through `R`, builds the `Resolve` (still its only constructor) and calls `R::act`. The assembly's exhaustive `match` names each verb's rules: `Command::Strike(v, c) => bracket::<_, game_combat::StrikeRules>(state, v, c)`.
  The non-verb commands (bookkeeping) route through a plain `fn(&mut Resolve, Command)` the assembly passes to the drain. `GameState`'s constructor takes the assembly's populate and event-registration functions.
- [why] The orphan rule allows `impl Verb for Strike` only in the crate defining `Verb` or `Strike`, and both are core's vocabulary, so a single trait would keep every verb's rules in core. A rules trait implemented on a type local to the system crate is the one place the orphan rule lets the rules leave. The bracket keeps building `Resolve` (no `pub` constructor, ADR 0002, 0037), and core names no system type. Static dispatch only: no `fn` table, no `dyn`, no registry; the bracket is already compiled once per verb, and each verb has exactly one rules type, so no new copies. A missing arm is still a compile error. T89's block, 2026-12-20: a non-generic `fn(&mut Resolve, Command)` cannot name `V`, and calling the bracket from the assembly would need a `Resolve` built outside it.
- [decision] **Mutation is a capability only the bracket constructs, and only appliers get it.** Core defines `Resolve<'a>` (a `&mut GameState` wrapper with a constructor private to core) and hands it to the resolver for a command's Do. An **applier** (a Do, in its system crate) takes `&mut Resolve`; a **handler** (an event handler, a Consider or Attempt hook) keeps `&GameState` and its output queue, reads, and pushes commands, as `docs/events.md` (The shape) already says. `Resolve`'s mutators are the primitives only: `parts` (Part access), `give`, `give_all`, `exchange`, `take`, `forget`, `spawn`, `drop_entity`, `push`. No command's Do is ever a `Resolve` method (no `r.damage`): an applier that wants damage pushes `Damage`, so its Consider and Attempt still run. Random draws take `&mut Rngs` explicitly (a draw is not a world change; its order is still fixed by the caller). A world under construction (generation, populate, load) is built through core's `Building` the same way, constructed only by those paths. A `&mut GameState` site that fits none of these is a block, not a new `pub` mutator.
- [why] Rust has no friend crates: a `pub` mutator in core is open to every crate above, `front` included, which ADR 0002 and 0037 forbid. A private-constructor capability is the type system's own way to keep the seam closed, with no check script to drift. It replaces the Boundaries decision's "never `&mut World`" wording with the mechanism that makes it true.
- [decision] **`game` re-exports what `front`, `gui`, `bench` and `camplab` use**, so their paths survive every lift unchanged.
- [why] The frontends may name only `game` (layer rule); a re-export keeps each cut's diff inside the game crates.

**Part access**

- [decision] **`world` is private to `game-core`; readers go through `Reads`, writers take a query through `Resolve`.** `Reads<'a>` is a copyable view of `&'a World` that only core builds (`Reads::of`, `GameState::reads()`); read helpers take it by value (`reads: Reads<'_>`, never `&Reads`, never `&GameState` for a read), so appliers, handlers and `Sight` call the same helpers. Its methods return guards tied to `'a`, so they outlive the `Reads` value. `GameState` keeps `part`, `entity` and `select` as one-line shortcuts to `reads()`. Reads: `part::<T: Component>(&self, e) -> Option<Ref<'_, T>>` for one part, and `GameState::entity(e) -> Option<EntityView<'_>>` (over hecs's `EntityRef`) whose `get::<T: Component>() -> Option<Ref<'_, T>>` and `has::<T>()` serve a reader that asks several parts. Both are generic over `T: Component`, never over hecs's `ComponentRef`, so `get::<&mut Health>` does not compile. Several `Ref`s of different parts may be alive at once; they stay local values, never stored or returned. Writes: `Resolve::parts::<Q: hecs::Query>(&mut self, e) -> Option<Q::Item<'_>>` over `query_one_mut` (plain `&mut`, no guard, no run-time check); a rule writing more than one part names its shape once with `#[derive(hecs::Query)]` (`struct Wounded<'a> { hp: &'a mut Health, wounds: &'a mut Wounds, toughness: Option<&'a Toughness> }`). Many entities: `select::<Q: Query + QueryShared>()` returns the query guard, so a read is the hecs chain without `.world` and `select::<&mut Health>()` does not compile; a derived shape is never `QueryShared` and is for writers only. No read returns a query's items directly: from `&World` they borrow a guard local to the read. hecs's `macros` feature is on (shapes, bundles); its `serde` feature replaces `row-serialize`, which the save needed only for `Entity: Serialize`.
- [why] hecs checks borrows at run time and `World::get::<&mut T>` takes `&self`, so `&GameState` has never meant read-only: any handler can write any part today. The first design (`read::<Q: QueryShared>(&self, e) -> Option<Q::Item<'_>>`) cannot be written: from `&World` every item borrows a guard that would be a local of `read`, and `derive(Query)` never implements `QueryShared` (`docs/briefs/hecs-part-access.md`; T87's block, 2026-12-20). Typed `get` over `Ref` is what hecs supports from `&self`, and it keeps the guarantee: readers cannot write **as long as `world` is private and `Reads` is the only read path, `Ctx` and `Sight` included**, which holds from slice 12 (the contract) and the ADR states. Owner, 2026-12-19: touching parts is where the entropy comes from; about 880 one-part `get`s settle absence six ways today, and `Option` from `part`/`get` is the one way after.
- [decision] **The holding relation is core mechanism: `attach`, `detach`, `stow`, `unstow`, `put_on` and `take_off` move into `base/` and are primitives on `GameState` (`pub(crate)`), `Resolve` and `Building`; `Reads` gains `len`; tests set up through `GameState`'s primitives; `health`'s rules leave `base`.** Slice 7b. `ammo::return_nocked` stays a rule in `ammo` over those primitives. No `Reads::contains` (`entity(e).is_some()`) and no testkit wrapper for `insert_one`/`remove_one` (`GameState::give`, `take`, `forget`, `exchange` are those, checked); testkit gets wrappers when crates split (slice 14).
- [why] The holding functions keep both sides of a relation consistent (the owner's list and the item's `Held`), `GameState::spawn` needs them, and equipment, ammo, craft and cache all call them: that is mechanism, not one system's rule, and about 15 sites passed `&mut World` for it (T90). `health` sat in `base` from slice 4 but holds rules that call `skill` (Toughness), an edge from core to a system rule the plan forbids; its types stay, its rules go with piece 8a.
- [decision] **Spawning from a blueprint is core mechanism, and a preview spawns into a `Scratch`.** `Blueprints::builder`, `spawn_id` and `spawn_held` move into `base/` in slice 7b as an inherent `impl Blueprints` block (allowed anywhere in the crate), while the `Blueprints` type itself waits for 11b. `base/` gains `Scratch`: a throwaway world it owns, with `new`, `spawn(&Blueprints, id)`, `reads()` and `clear()`, for the bench's ratings and tests that preview a blueprint. No `World::new()` outside `base/` except in `base`'s own tests.
- [why] T100's block, 2026-12-20: `spawn_id`/`spawn_held` call the holding functions on a bare `&mut World`, and `rating.rs` and four `blueprint.rs` tests call them on a scratch world with no `GameState`. Turning a blueprint into entities is the one way entities are made (ADR 0008), so it belongs with the holding primitives in core, and then no caller outside `base/` holds a `&mut World`. A scratch world owns a separate `World` and cannot reach the game, so it needs no capability: making it a `Building::scratch()` would weaken `Building`'s guarantee (only load and floor change build one) for nothing. Spawning into the real state and despawning after was rejected: it spends `SpawnSeq` numbers and gives `ratings` a side effect.
- [decision] **No `Scalar`/`val` trait over newtype parts for now; absence-as-default is spelled `.map(|t| t.0).unwrap_or_default()`.** `API pressure` counts `|x| x.0` closures after reads; if the group slices leave hundreds, a design session revisits.
- [why] It would be a second list of parts beside `with_components!` for a few characters per site; the count says whether the characters add up (brief, Newtype ergonomics).
- [decision] **Every part with rules has one writer module, listed in `scripts/owners.tsv` (`part`, `module`, `why`).** Only the owner's files may name `&mut Part` (in a `parts` call or a derived shape's field); others change it through the owner's named verbs (`health::take`, `heal`, `fill`). The `units` step checks it by text; a part missing from the list has no owner restriction yet.
- [why] It is the `health-owner` rule made general: one writer means the part cannot drift from the code that keeps it. Across crates the compiler cannot say "only `game-combat` may write `Health`", so a closed list and a text check say it, as the other closed lists do. A generic `mutate::<T>` at every site, a proc-macro syntax (`target.Health`) and an extension trait on `Entity` were weighed and rejected: they scatter writes or hide the type (2026-12-19).
- [decision] **Death is queued by `Health`'s owner when health reaches 0, not by `Damage`'s Do.** `health::take` pushes `Die`; the queue stamps its cause with the running command (`Damage`), and it still lands before `Done<Damage>`, so a killing blow's on-hit effects still fizzle.
- [why] With one writer, "after the write in `health::take`" and "when health hits 0" are the same moment, with no watcher; `hecs::ChangeTracker` would clone every `Health` per call and fire after the Do, losing that order.
- [decision] **Every query that iterates goes through one helper that yields in `SpawnSeq` order** (`select`, whose `iter` reads `SpawnSeq` beside the query, collects and sorts), so no rule depends on hecs's archetype order. A loop that pushes commands per entity collects first, then acts, as invariant 2 asks. Slices 6 and 6b landed `select` as hecs's raw, unsorted `QueryBorrow` (30 call sites); slice 7 wraps it, and retires the unused `ids`.
- [why] ADR 0006 forbids hecs `Entity` order for the scheduler, and ADR 0008 keeps saves free of hecs ids and archetype layout. Archetype order is a layout detail no save keeps (empty archetypes and the id free list are not saved, ours or `hecs::serialize`'s), so a game saved and reloaded can iterate differently from one played straight through. One sorting helper makes that the default instead of each site's memory (`docs/briefs/hecs-queries.md` Q2; its Q3, "sort only where observable", is rejected for the same reason).
- [decision] **Part sets built in code are `#[derive(hecs::Bundle)]`; a state swap is one `exchange`.** The parts `GameState::spawn` adds after a blueprint (`register`, `health::start`, `rest::start`, `laid::start`, `skill::start`) become bundles their owners build, added to the `EntityBuilder` before the entity exists; testkit's creatures become named bundles. A blueprint's own parts stay an `EntityBuilder` (they are data). Replacing one part with another (`forget` then `give`) becomes `exchange`.
- [why] Each part added after spawn moves the entity to a new archetype, and each `start` decides alone what a living thing carries; a bundle names the set in one place, the same entropy argument as shapes.
- [decision] **Expand, migrate, contract.** Slice 5 adds the new API beside `state.world`, which stays `pub(crate)`; the group slices move each module to the new API while old and new calls live side by side and every slice compiles and passes; once no module outside `base/` names `world`, one slice makes it private. A ratchet keeps the migration moving one way: `scripts/world-uses/<group>.tsv` (one file per group, `file count`), and the `units` step fails on a `.world` use outside `base/` that is not listed, on a count above the listed one, and on a count below it that the file was not lowered to.
- [why] Making `world` private at the lift would break about 880 `get`s and 162 queries at once, and a sweep before it would be one review no one reads and a conflict with every open slice in `game`. Staged, nothing is ever broken, and the empty ratchet is the proof the contract slice is safe. One file per group, because a shared file would conflict on every landing of parallel slices. A transitional `pub fn world_mut()` behind the `testing` feature was rejected: cargo unifies features across a build, so it would be open in ordinary builds too.
- [decision] **hecs's `row-serialize` feature is dropped** unless something outside debugging needs it.
- [why] Owner, 2026-12-19: it was turned on for debugging; the save is ADR 0008's own format and does not use `hecs::serialize`.

- [decision] **A missing capability is a core edit or a block, never a workaround.** After `world` goes private, the only way to gain a capability is a new method on `GameState`'s read API or on `Resolve`. `scripts/core-api.txt` holds their signatures (`scripts/map.sh --sigs` of the two files); the `units` step fails when it differs, so every widening is one reviewed line in the same commit. A builder who needs one the API lacks blocks; the main session decides. Widening the API more than twice in a plan means the primitives are wrong: stop and design.
- [why] A private `world` makes a gap loud, but only if nobody routes around it, and every route around compiles: a bookkeeping `Command` that only sets a part, a `.clone()` past a borrow, a system sorting its own query, an owner exception. The snapshot catches the loud case; the pressure counts catch the quiet one.
- [decision] **`Resolve` guards the world and the kernel's bookkeeping; the rest of `GameState` an applier writes through one split borrow, `Beside`.** Slice 7c. `Resolve::beside(&mut self) -> Beside<'_>` (and `Building::beside`) returns a struct of `&mut` borrows of the fields an applier or a generator writes besides parts: `map`, `log`, `fx`, `rngs`, `memory`, `place`, `dives`, `phase`, `kept`, `vaults`, `halls`, `explore_slivers`, `last_hurt`, `game_over`, `death`. Not in it: `world` (parts go through `parts` and the primitives), `now`, `commands`, `set_off`, `turn`, `reaping`, `events`, `timers`, `player`, `blueprints`, `next_spawn_seq`, `seed`. Timers get one primitive, `Resolve::schedule(at, Timer)` (add only: ADR 0006's timestamps stay the kernel's), and the turn `Resolve::next_action_id()`. A handler writes none of it: it reads and pushes commands.
- [why] T110's block (2026-12-20): `Forfeit::act` writes the log and fx, which `Resolve` did not offer, and no piece may edit `base/`. The `Seam` table's 53 "none" sites are the same gap at scale, left to "the group slices", which cannot widen core. Designed once from every non-test writer of a non-world field (2026-12-20 sweep) so the pieces need no third widening; this is the plan's second (7b the first). A split borrow is one accessor, one closed list in core, and lets an applier hold `log` and `rngs` at once. Handing out `&mut GameState` instead would expose `now`, the queue and, until the lift, the `pub(crate)` part mutators. One accessor per field was rejected: fifteen lines of API for what one struct names.
- [decision] **The capability's primitives are one trait, `Mutate` (in `base/resolve.rs`): `reads`, `parts`, `give`, `give_all`, `exchange`, `take`, `forget`, the six holding primitives and `drop_with_holdings`, implemented by `Resolve` and `Building`, and transitionally by `GameState`, which slice 12 deletes.** An owner verb that serves both appliers and building (`health::refresh`, `heal`, `fill`) takes `&mut impl Mutate`; one that pushes commands (`health::take` queues `Die`) takes `&mut Resolve`. Static dispatch only.
- [why] T101's block (2026-12-20): `health`'s writers are called from appliers in other pieces (`ApplyEffect`, `Regenerate`, `Descend` through `rest::arrive`) and from bench setup (`balance::dress`, building). A trait over the two capabilities lets one owner verb serve both without a `Resolve` built outside the bracket. The `GameState` impl is expand, migrate, contract again: a piece converts an owner without waiting for its callers' pieces, and slice 12's deletion turns any caller still passing `GameState` into a compile error, a missed conversion. Rejected: `GameState::resolve()` (undoes slice 7's one constructor); a permanent `GameState::parts` (a write primitive core's dependents cannot reach after the lift, so the block returns at slice 13); moving `refresh`, `heal` and `fill` to slice 11 (a half-converted owner, and more load on the overflow slice).
- [decision] **An applier is called only from inside the bracket; a caller outside it pushes the command or calls the mechanism, and helpers take the narrowest borrow.** Three rules, no new capability:
  - A function that writes parts *and* tells (logs, fires a hint, plays fx) is a verb's Do and is called only from its `Rules::act` or from another applier holding `&mut Resolve`. A test that wants the verb pushes its command and drains the queue, as play does; a test that only needs the state set up calls the mechanism.
  - The part writes split out of such a Do into a mechanism over `&mut impl Mutate` that tells nothing (`equipment::wear` beside `EquipRules::act`). Building (bench kits, populate, tests' setup) calls the mechanism: a world under construction has no one to tell.
  - A helper that writes state beside the world takes the narrowest borrow (`&mut MessageLog`, `&mut Rngs`, `&mut Kept`), never `&mut Beside` or `&mut GameState`, so an applier (from `r.beside()`) and a caller not yet converted (from `GameState`'s fields) both call it. A helper that must read the blueprints before it writes splits into a read (`hint::fresh(&GameState, trigger)`) and a write (`hint::keep(log, kept, fresh)`), with the old `&mut GameState` form kept as a wrapper of the two until slice 12.
- [why] T102's block (2026-12-20): `equipment::equip` logs and fires the StyleUnmet hint, and two tests and `balance::dress` call it on a bare `GameState`. Giving `Mutate` the log (the block's option 1) would make the transitional `GameState` impl a second, unbracketed route to everything an applier does, and widen the API a third time. Leaving `equip` on `GameState` (option 2) leaves the piece's verbs unconverted. Building a `Resolve` for the callers (option 3) is `GameState::resolve()` again, already rejected. The gap was never a missing primitive: a Do was called from outside the bracket, and a helper asked for more state than it writes. The same shape is expected in 8c to 9d and in 8a's and 10a's leftover `state_mut` calls; this rule answers them without a block.
- [decision] **Every transitional escape hatch is ratcheted from the day it is added, and a done-when names the hatch gone, not the new type present.** `state_mut()` gets a ratchet like `.world`'s (`scripts/state-mut.tsv`, `file count`, checked by `units`), and slice 12 is reached only with it empty. A piece's "routes through its own `Rules` type" is met only by a `Rules::act` that works through `Resolve`'s primitives and `beside()`; one whose body is `r.state_mut()` handed to the old function is `ViaVerb` renamed. A Do moving onto its `Rules` converts its *callees* too where they are this module's; a callee owned elsewhere takes the narrowest borrow (Part access, applier callers) or `&mut impl Mutate`.
- [why] 2026-12-20: after every piece landed, 35 `state_mut()` calls remained and the assembly group raised it to 39: a `rules_with_act!` whose body calls `r.state_mut()` met "every verb routes through its own `Rules` type" literally, and no check counted the hatch. The contract slice would have met all of them at once as compile errors. Checking that the old power is gone cannot be met by a wrapper; checking that a new name is present can.
- [decision] **Despawning an entity with everything it holds is holding mechanism: `despawn_with_holdings` moves to `base/holding.rs` as the `drop_with_holdings` primitive, and the drain reaps through it instead of a `reap` function the assembly passes in.**
- [why] It walks `attached` and `carried`, which 7b made core's; left in the assembly, every system that consumes an item (`cache`, `craft`, `climb`, `training`, `dive`) would call upward once it is a crate.
- [decision] **`scripts/modgraph.sh` prints an `API pressure` section, and every cut slice records it in `## Measured` before and after:** unbracketed `Command` variants; functions with three or more `part` calls on one entity (an `entity` view is the answer); `|x| x.0` closures after a read; `.clone()` of a component type outside its owner; `sort` by `SpawnSeq` outside core; `owners.tsv` rows whose `why` is an exception; tests writing parts outside `testkit`. None is a gate.
- [why] Each is how a gap in the API shows up when nobody blocked. A count that climbs from slice to slice says which capability is missing (two-entity writes would show as clones: hecs's `query_disjoint_mut`), before it becomes habit.

**Sequencing**

- [decision] **The groups are cut into pieces of at most about 80 `.world` uses (slices 8a to 10b), which run in parallel, at most three at once, with disjoint `Writes:`; 11 follows them, then 11b; slices 4 to 7c and 12 on run alone. No cut slice runs beside a feature slice that touches `game`.** A piece edits only its own modules, its own `world-uses` file, its own rows of `owners.tsv` and its own arms of `assembly/route.rs`; a landing conflict on those two shared lists is two disjoint line changes, kept both. The main session checks `Writes:` overlap at dispatch and refreshes the list of open feature slices then.
- [why] Slices 8, 9 and 10 each blocked as too large for an 80-call development budget (T90, T91, T92, 2026-12-20). Cut by module, every piece stays disjoint and parallel; cut by purpose (types first, then conversions) would have made a chain. Three at once, because each builder pays about two full `game` builds of about 85 s on the same 10 cores (slice 3).
- [decision] **Vocabulary moves last, in dependency order, in slices 11b to 11j (cut by file after 11b ran over budget, 2026-12-21).** The pieces convert access and extract each verb's rules into its `Rules` type, so what is left on a payload is data; 11b then moves leaf types first, the verb payloads next (starting order `Damage`, `Strike`, `FreeBlow`, `Throw`/`Fire`/`Land`, `Cast`/`Pay`, `Perform`), `blueprint`, `entity`, `save` and `action` last. An item moves only when every type it names is in `base/` already.
- [why] T90 found each payload importing many system modules (`ranged` about 19). Nearly all of those are rules, which leave with the `Rules` extraction; what remains is the types the payload's fields, `Ask` and `Result` name, and moving those first means no move adds an edge from `base`. Keeping moves out of the pieces also keeps `base/` and `cut-edges.tsv` out of their `Writes:`.
- [decision] **The save format may change in any cut, with a `SAVE_VERSION` bump and no migration.**
- [why] Owner, 2026-12-19: saves are not yet a constraint. With every component in core the save code can stay where it is, so this is an allowance, not a step.

## Slices

### 1. Measure — done (development)

Needs: none

Scout: `rg -n 'packages = \[' -A10 flake.nix`, `rg -n 'add_scope|BASH_REMATCH' scripts/check.sh`, `rg -n '^\s*(pub(\([a-z]+\))? )?mod ' game/src/lib.rs`, `rg -n 'testkit::|testing::' game/src --count-matches`

Writes: `flake.nix` (dev shell packages), `scripts/modgraph.sh`, `docs/plans/game-split.md` (the report under `## Measured`), `docs/MAP.md`

The graph:

- Add `pkgs.cargo-modules` (with a `# scripts/modgraph.sh` comment like its neighbours) and `pkgs.graphviz` (for `sccmap`) to the dev shell's `packages` in `flake.nix`. The locked nixpkgs carries 0.28.0 (checked 2026-12-19), the first with MSRV 1.98, our toolchain; no flake bump.
  Why: cargo-modules resolves names through rust-analyzer, so glob imports, re-exports, `super::` paths and macro-expanded `use`s are edges a text search over `crate::` misses.
- Write `scripts/modgraph.sh CRATE` around `cargo modules dependencies -p CRATE --lib --no-externs --no-sysroot --no-fns --no-traits --no-types --no-owns --layout none`, run without and with `--cfg-test` (non-test and test edges), both with `--features testing`. It collapses every DOT node `game::<top>::…` to `<top>`, drops self-edges, counts edges per module pair, and counts each top-level module's lines and test lines (`tests.rs`, `#[cfg(test)]` modules).
  Why: cargo-modules prints DOT only, one node per item path, with no aggregation; test edges decide whether tests can move with a module, non-test edges whether the module can.
- If cargo-modules fails on `game` (load error, a macro it can't expand, minutes of runtime), fall back to counting `crate::<module>` and `use crate::{…}` paths with `rg`, and note the failure under `## Measured`.
- Print the strongly connected components of the collapsed non-test graph (`sccmap`; `--acyclic` stops at one cycle), in topological order, each with its lines, test lines, inbound edges from outside it (module and count), and whether it names `World`, `&mut GameState` or a `pub(crate)` mutator of `GameState`.
  Why: a component is the smallest unit that can be cut; the seam column shows which cuts need commands in place of direct calls.

The layers:

- Sort each top-level module's lines into vocabulary (types a closed list names, and the types those reach), kernel, system rules (naming the system) and assembly (the matches in `command/apply.rs`, the registrations in `state/mod.rs`, `content.rs`'s table list), and count the inherent `impl` lines on vocabulary types that are system rules (methods that read or decide more than the type's own fields).
  Why: vocabulary plus kernel is `game-core`'s size, which must come in well under 20k for the split to pay; the impl count is the work of moving rules off core types.
- List every kernel site (bracket, queue, time, `GameState`'s fields, the loader) that names a concrete `Command` variant, component, `Blueprints` field or `Rngs` stream; count the kernel's lines and how many of the last 200 commits touched kernel files versus vocabulary files.
  Why: these decide whether the kernel becomes its own crate (Decisions, Rebuild cost).
- For every component, command payload and event, count the systems that read or write it, and report the share used by one system only.
  Why: it is what a per-system types layout would have saved; a high share reopens that decision on numbers.
- List every module's uses of `testkit` and `testing`.

The time:

- With kache off (`KACHE_DISABLED=1`), after touching one leaf module, time `cargo test -p game --no-run --timings`, and record whether `game/examples` makes cargo build the non-test lib as a second full unit.
  Why: if the examples force a second unit, that is a cheaper win than any cut and the plan reorders.
- With kache off, run `cargo +nightly rustc -p game --lib --profile test -- -Zself-profile`, summarise it with `summarize` (from `measureme`, run through `nix run nixpkgs#measureme` or noted as missing), and record the share of time in macro expansion, name resolution, type checking, borrow checking and codegen.
  Why: a line count can't see `with_components!` expanding over about 200 components into components, saves and blueprints; if expansion is a large share, the vocabulary's real cost is higher than its lines and its budget should be lower.
- If no nightly toolchain is in the dev shell, run it through `nix shell` with a nightly from the flake's rust overlay, or record that it could not run and why; do not add nightly to the dev shell.

The report:

- Paste under a new `## Measured` section of this plan: the condensed graph (components over 1k lines, and every component with five or fewer inbound edges), `game-core`'s proposed module list and size, the kernel sites naming closed lists, the one-system share, the timing and the profile's shares, and the three cheapest system cuts named by inbound edges and lines moved.

Done when: `scripts/modgraph.sh game` runs from the repo root and prints the components; `## Measured` holds every item of the report; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 2. Guard the size and the layers — done (development)

Needs: 1

Scout: `rg -n '^STEPS=|\[lint\]=|steps\+=\(fmt clippy|^run boundary' scripts/check.sh`, `rg -n 'Writes: ' scripts/plans.sh`, `rg -n '^Summary:|^Read first:' docs/plans/README.md`, `rg -n '^## ' game/CLAUDE.md`, `rg -n 'game front gui bench' scripts`

Writes: `scripts/units.sh`, `scripts/units.tsv`, `scripts/check.sh`, `scripts/plans.sh`, `scripts/map.sh`, `scripts/item.sh`, `docs/plans/README.md` (Format, the `Crate:` line), `docs/decisions/00NN-game-crates-and-layers.md`, `docs/decisions/README.md`, `CLAUDE.md` (Layout), `game/CLAUDE.md`, `docs/MAP.md`

- Write `scripts/units.tsv` with columns `crate`, `layer`, `max_lines`, `deps`, `why`: `game` layer 9, `front`, `gui`, `bench`, `rq`, `camplab` layer 10, each at the 20k default except `game` at its current count rounded up to the next thousand, its `why` reading `over budget: cut by game-split`.
  Why: the check must pass the day it lands, and `game`'s row must not let it grow while the cuts are written.
- Write `scripts/units.sh`: for each workspace member, count Rust lines under `<crate>/src` (tests, blanks and comments included: the front end reads them) against `max_lines`; then read `cargo metadata --no-deps --format-version 1` and, for each workspace dependency of any kind (normal, build, dev), fail if it is not in `deps` or its layer is not strictly lower; fail if a layer-10 crate names a workspace crate other than `game` or a listed layer-10 tool. One line per failure; exit 1 on any.
- Add `units` to `STEPS` and `lint` in `check.sh`, and to `--changed`'s steps whenever a crate's Rust changed; add a self-test like the other steps' with fixture tsvs that must fail: a budget of 1, a dependency on an equal layer, an unlisted dependency.
- Make `scripts/map.sh` (the index and `--sigs`' default), `scripts/item.sh` and `check.sh`'s `boundary` and `--changed` scoping read their crate list from `units.tsv` in layer order; give each crate's MAP section its layer and role from the tsv; regenerate `docs/MAP.md`.
  Why: every later cut then joins the check, the map and the lookups by adding one row.
- Add the `Crate:` line to `docs/plans/README.md`'s Format and Template, and make `scripts/plans.sh --lint` refuse an open plan with a `## Connections` list (a game-system plan) and no `Crate:` line; Exempt plans are skipped.
  Why: open plans written before this slice get the line when the main session next touches them; `--lint` names them.
- Write the ADR from `## Decisions` (Shape, Rebuild cost, Boundaries, Guards): the three layers and the strict-lower rule; closed lists and vocabulary in `game-core`, rules as free functions in system crates, routing in the assembly; no runtime registry or trait layer over the lists; no early cutoff assumed; systems talk through core first; budgets raised only by the owner; `Crate:` on every system plan; `scripts/modgraph.sh` before any cut. Link it from `docs/decisions/README.md`.
- Add a line to CLAUDE.md's Layout and to `game/CLAUDE.md`'s Module rules naming `units.tsv`, the layers and the `Crate:` line.

Done when: `scripts/check.sh units` passes on main and fails on each fixture; `scripts/plans.sh --lint` names every open game-system plan lacking `Crate:`; `docs/MAP.md` is grouped by the tsv's crates; the ADR exists; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 3. Time the profile levers before any cut — done (development)

Needs: 1

Scout: `rg -n '^\[profile' -A3 Cargo.toml`, `rg -n -i 'incremental' flake.nix`, `rg -n '^\[\[example\]\]|^\[lib\]|^\[features\]' -A3 game/Cargo.toml`

Writes: `Cargo.toml` (`[profile.dev.package.game]`, only if a lever wins), `docs/plans/game-split.md` (`## Measured`, a `Levers` part)

Why this slice: `## Measured` overturns the plan's premise. The rebuild is about 85% LLVM codegen (object emit, module optimize, thin-local LTO), not the front end; type checking, borrow checking and macro expansion together are about 1.3%. And the non-test graph is one strongly connected component of 57 modules and 64k lines, so no cut is cheap. Profile levers are one-line changes and go first.

What kache does with incremental (its v2.4.0 docs, `quick-start.mdx` "Executables and incremental builds" and `worktrees.mdx`, read 2026-12-19): it strips `-C incremental` from compiles it caches, but adaptive incremental (on by default) notices a unit being edited (a workspace member or path dependency in a debug build, after one build and a miss where only its sources or dependencies changed) and gives it private incremental state, neither cached nor stored, for up to eight builds or 15 minutes, then tries the cache again. With rustc 1.98+, `cache.seed_incremental` (on by default) imports another worktree's newest finalized session for the crate. So builders already run `game` incrementally from its second build in a worktree; the first is a full build. Keys: `KACHE_ADAPTIVE_INCREMENTAL`, `KACHE_PRESERVE_INCREMENTAL` (force the incremental path, skipping the learning build), `KACHE_SEED_INCREMENTAL`.

- Measure each lever alone against the baseline, touching `prio.rs`, timing `cargo test -p game --no-run` twice (wall and CPU), the baseline included. Run the baseline and levers 1, 3 and 4 with kache off (`KACHE_DISABLED=1`):
  1. `lto = "off"` for `game` in `[profile.dev.package.game]` (or the dev profile if per-package `lto` is refused).
     Why: at opt-level 1 with several codegen units cargo runs thin-local LTO by default; LTO optimize, thin LTO and import are about 27% of the profile.
  2. Incremental, three ways, each the second build after a touch: kache off with cargo's default (check with `-v` that `-C incremental` reaches rustc for `game` under its `[profile.dev.package.game]` override); kache on as builders run it (`kache explain game` must name the adaptive path); kache on with `KACHE_PRESERVE_INCREMENTAL=1`, timing the first build after a touch too.
     Why: incremental reuses the codegen units an edit did not touch, which is where the time is. The handoff's 59 s was with kache off; whether cargo passed `-C incremental` then is the open question. If incremental already holds a rebuild well under 59 s in a builder's worktree, the cost left is each worktree's first build and the codegen per edit, and the levers and cuts are judged against that number, not 59 s.
  3. `codegen-units = 64` and `= 256` for `game`, also with incremental on.
     Why: more units let an edit dirty less (incremental reuses units, so smaller units reuse more) and spread LLVM over 10 cores; the profile ran with 17.
  4. `cargo test -p game --lib --no-run` (no example), to see whether the non-test lib unit (54 s CPU beside the test unit's 73 s) slows the wall through core contention.
     Why: 8 min 40 s CPU in 73 s wall is about 7 of 10 cores busy; a second full unit competes with the first's LLVM work.
- For any lever that shortens the wall by 20% or more, also time `cargo test -p game` (run, not build) to see what it costs the tests' runtime.
  Why: opt-level 1 was chosen so the tests run in 13 s, not 85 s (`Cargo.toml`'s comment); a faster build that slows the run is no win.
- If a lever or a pair wins on build plus run, apply it in `Cargo.toml` with a comment carrying the numbers. Record every timing under `## Measured` in a `Levers` table.

Done when: the `Levers` table holds baseline and each lever's build wall, CPU and (where taken) test run, the incremental rows naming the path `kache explain` reported; any applied change carries its numbers; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 4. The core set and its edge ratchet — done (development)

Needs: 2
Task: T86

Scout: `scripts/modgraph.sh game` (the edge lines), `rg -n '^STEPS=|units' scripts/check.sh`, `rg -n 'units' scripts/units.sh`

Writes: `scripts/modgraph.sh` (`--leaving`), `scripts/cut-edges.tsv`, `scripts/units.sh`, `scripts/check.sh` (the step's self-test), `game/src/base/mod.rs`, `game/src/lib.rs`, the moved files under `game/src/base/`, `docs/MAP.md`

- Add `--leaving MODULE` to `scripts/modgraph.sh`: with the module tree under `game/src/<MODULE>/` as the set, print one line per non-test edge from a module inside it to a top-level module outside it, as `from to count`, sorted.
- Create `game/src/base/mod.rs` and move into it the proposed core's small modules: `rng`, `cell`, `map`, `prio`, `cost`, `worth`, `side`, `rarity`, `time`, `event`, `input`, `content`, `health`, `damage_type`, `zone`. Each moves with `git mv`; `lib.rs` re-exports it under its old path (`pub use base::rng;`), so no call site changes. Their few edges out (measured: `time` to `ai`, `event` to `fov`, `input` to `view`, `zone` to `dungeon`, `health` to `skill`, `cell` to `tiles`, one each) go into the edge list, closed in slice 11.
  Why: the set starts with the modules that are nearly free, and the re-exports keep this slice a move, not a rewrite.
- Write `scripts/cut-edges.tsv` (`set from to count why`) from `--leaving base` once the move is done, every line's `why` reading `open`. Make `scripts/units.sh` run `--leaving` for each set in the file and fail on an edge not listed, a count above the listed one, or a listed edge that is gone (so the file only shrinks); add the three fixtures to the self-test.
- The proposed core's other modules (`entity`, `blueprint`, `save`, `command`, `state`, `action`) are not moved yet: their 83 edges are slices 7 to 11.

Done when: `scripts/modgraph.sh game --leaving base` prints the edges; `scripts/check.sh units` passes and fails on each fixture; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 5. Part access: read, parts, ids, owners — done (design)

Needs: 4
Task: T87

Scout: `scripts/map.sh --sigs game/src/state`, `scripts/item.sh take heal fill start game/src/health.rs`, `scripts/map.sh --sigs game/src/spawn.rs`, `rg -n 'Die' game/src/damage.rs`, `rg -n 'hecs' Cargo.toml game/Cargo.toml`, `docs/briefs/hecs-part-access.md`, hecs 0.11.1's `EntityRef`, `Ref` and `derive(Query)`/`derive(Bundle)` under `~/.cargo/registry`

Writes: `Cargo.toml` (hecs `macros` on, `row-serialize` off if nothing needs it), `game/src/state/` (`part`, `entity`, `EntityView`, `ids`), `game/src/base/resolve.rs` (`Resolve` with its primitives; slice 7 hands it to the bracket's Do), `game/src/health.rs`, `game/src/damage.rs`, `game/src/spawn.rs`, `game/src/state/mutation.rs`, `scripts/owners.tsv`, `scripts/world-uses/` (one tsv per group), `scripts/core-api.txt`, `scripts/units.sh` (the owner, `world`-use and API checks and their fixtures), `scripts/modgraph.sh` (`API pressure`), `docs/events.md` (death queued by `health`), `docs/decisions/00NN-part-access-and-mutation.md`, `docs/decisions/README.md`, `game/CLAUDE.md` (how parts are read and written)

- Turn on hecs's `macros` feature and swap `row-serialize` for `serde`. Add `GameState::part::<T>`, `GameState::entity` with `EntityView` (`get::<T: Component>`, `has`), `ids::<F>()` in `SpawnSeq` order, and `Resolve` with `parts::<Q>` and the other primitives (Part access, Cutting the giant). Add `compile_fail` doctests that `EntityView::get::<&mut Health>()` and `part::<&mut Health>` do not compile.
- Convert `health` as the template: its writers use `parts`, with a named shape where they touch more than one part; `health::take` pushes `Die` and `damage.rs` no longer does; its readers use `part` or `entity`.
- Convert `GameState::spawn`'s `start` calls into bundles their owners build, added before the entity exists; a test compares a spawned creature's part set before and after.
- Write `scripts/owners.tsv` with `Health` and every part whose module doc already says it is the one writer; add the check to `units.sh` (fail on `&mut Part` or `&'a mut Part` outside the owner's files and tests), with a failing fixture.
- Write `scripts/core-api.txt` from the read API and `resolve.rs`, and the `units` check that fails when it differs (with a fixture). Add the `API pressure` section to `scripts/modgraph.sh` and record its first numbers in `## Measured`.
- Write `scripts/world-uses/<group>.tsv` for the four groups of slices 8 to 11 (a file outside every group goes in `rest.tsv`, converted by slice 11), counting `.world` uses outside `base/` per file; add the ratchet to `units.sh` with its three failing fixtures (unlisted use, count above, count below without the file lowered).
- Write the ADR from the Cutting the giant and Part access decisions: `Resolve` for appliers only and its primitives, `Building`, typed reads (`part`, `EntityView`) and the private-`world` condition that makes them read-only, part owners, `SpawnSeq` iteration, bundles, expand-migrate-contract, a missing capability as a block. Link it from `docs/decisions/README.md` and from `docs/events.md`'s The shape.
- Add to `game/CLAUDE.md`'s Module rules: read through `part` or `entity`, write in the owner through `parts`, iterate through `ids`, code-built part sets as bundles, and a capability the API lacks is a block, never a workaround.
  Why: the group slices convert by copying this slice, several at once; the rule must be in the file every builder reads.

Done when: `health` and `spawn` use the new API; the ADR exists; `scripts/check.sh units` passes and fails on each new fixture; `Die` is pushed from `health::take` and a test shows a killing blow's on-hit effect still fizzles; the owner check passes and fails on its fixture; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 6. Read migration by ast-grep — done (mechanical)

Needs: 5
Task: T88

Sites: 444 `<x>.world.get::<&T>(e)` reads, and the common case of 202 `world.get::<&T>(e)` reads on a bare `&World` parameter (ast-grep 0.51.3 count, 2026-12-19)

Scout: `ast-grep run -l rust -p '$S.world.get::<&$T>($E)' game/src --json=stream | wc -l`, the same for `'$W.get::<&$T>($E)'`, `scripts/map.sh --sigs game/src/state` (slice 5's `part`, `entity`), `ls scripts/world-uses/`

Writes: `game/src/**/*.rs` (shared reads only), `scripts/migrate/reads.yml` (the rules, kept), `scripts/world-uses/*.tsv` (counts lowered)

- Write `scripts/migrate/reads.yml`: ast-grep rules rewriting `<x>.world.get::<&T>(e)` to `<x>.part::<T>(e)`, one rule per shape around the call, since `part` returns `Option` where hecs returns `Result`: `.ok()` drops, `.ok()?` becomes `?`, `if let Ok(p) =` and `let Ok(p) = … else` become `Some(p)`, `.is_ok()` becomes `.is_some()`; `.unwrap()`, `.map(..)` and `.map_or(..)` stay. Dry-run first; the match count must be near `Sites:`.
- Apply. A site no rule covers is fixed by hand if it is one line; otherwise left, and listed in the hand-back.
- A `fn(&World, …)` helper whose callers all hold a `GameState` takes `&GameState` and gets the same rules; one called with a bare `World` (save, load, generation) is left for its group.
- Touch no `get::<&mut T>`, no query and no write: they are the group slices'. Recount `scripts/world-uses/` with the script, never by hand.
  Why: shared reads are most of the volume and a pattern; taking them out at once leaves the groups the judgment work. The slice touches nearly every file, so it runs when no feature slice in `game` is open.

Done when: the dry run of `$S.world.get::<&$T>($E)` finds only the sites the hand-back lists with a reason; `scripts/check.sh units` passes with the lowered counts; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

Landed in two commits: `eeae52c` (the 444 reads to `state.part`) and `faa88e6` (6b, T99, partly by hand). Helpers changed to `&GameState` broke every caller holding only a `&World` (`opportunists` through `Sight`, handlers through `Ctx`, save, generation), so 6b introduced `Reads` and moved the read helpers onto it (`scripts/migrate/reads-bare.yml`). `## Measured`, Read migration, has the counts.

### 7. The bracket takes the routing; the mutation capability — done (development)

Needs: 6
Task: T89

Scout: `scripts/item.sh bracket`, `game/src/base/resolve.rs` (slice 5), `scripts/map.sh --sigs game/src/command`, `scripts/map.sh --sigs game/src/state`, `scripts/modgraph.sh game` (edges from `command`, `state`), ADR 0002 and 0037

Writes: `game/src/state/read.rs` (`Select`, `ids` removed), `game/src/base/event.rs` (`Ctx.reads`), `game/src/fov.rs` (`Sight.reads`), the handlers and perception code that build `Reads::of(ctx.world)` or `Reads::of(sight.world)`, `scripts/core-api.txt`, `docs/decisions/0047-part-access-and-mutation.md`, `game/CLAUDE.md`, `bench/report.*`, `game/src/base/` (`command/`, `state/` minus routing and populate, `resolve.rs`), `game/src/assembly/` (`route.rs` from `command/apply.rs`, `attack.rs`, `death.rs`, `movement.rs`, `screen.rs`; `populate.rs`; `events.rs`), `game/src/lib.rs`, `scripts/cut-edges.tsv`, `docs/events.md` (where the routing now lives)

- First, finish the read side. `Ctx.world` and `Sight.world` become `reads: Reads<'a>`, and `Reads::of(ctx.world)` / `Reads::of(sight.world)` become `ctx.reads` / `sight.reads`; a handler that writes through `ctx.world` (a `get::<&mut T>`) is listed and blocked, not converted. `select` returns `Select<'a, Q: Query + QueryShared>`, a wrapper over `QueryBorrow<'a, (&'static SpawnSeq, Q)>` whose `with`/`without` keep the hecs chain and whose `iter(&mut self)` collects and sorts by `SpawnSeq`. Delete `ids`. Record the API in `scripts/core-api.txt` and correct ADR 0047 and `game/CLAUDE.md`. Run `balance` once and report what moved: the 30 `select` sites now iterate in `SpawnSeq` order.
  Why: handlers must read through the same view as appliers before the groups copy the shape, and `select` must sort before the groups convert 125 queries to it.
- Add `Building<'a>` to `base/resolve.rs` beside slice 5's `Resolve` (the Cutting the giant decisions), with a constructor visible only inside `base` (and, after slice 13, `game-core`); the bracket's Do becomes `Resolve`'s only constructor. Move `Command`, the queue, the bracket, `GameState` and `state/log.rs` into `base/`. Split the verb trait (Cutting the giant): `Verb` keeps `NAME`, `actor`, `participants`, `Ask` and `Result`; add `Rules<V: Verb>` with the rule methods and `act` over `&mut Resolve`; add `pub struct ViaVerb; impl<V: Verb> Rules<V> for ViaVerb`, forwarding every method to the old ones still on `Verb` (`act` through the transitional `&mut GameState` accessor on `Resolve`). The bracket becomes `bracket::<V: Verb, R: Rules<V>>`, and every arm `bracket::<_, ViaVerb>`: a mechanical change that touches none of the ~50 verb impls. The non-verb commands route through a `fn(&mut Resolve, Command)` the assembly passes to the drain; `GameState`'s constructor takes populate and the event registrations as functions.
- Move the routing files and `state/populate.rs` into `game/src/assembly/`, and the event registrations (`state/mod.rs`'s `register` calls) into `assembly/events.rs`; `game`'s public entry points pass them in. `state/render.rs` goes to the assembly unless it names nothing above core.
- Classify every `&mut GameState` and `&mut World` parameter in `game/src` outside tests: applier (becomes `&mut Resolve`), handler or read helper (becomes `Reads`, or `&GameState` where it needs more than the world), random draw only (becomes `&mut Rngs`), generation (becomes `&mut Building`), or none of these. Put the counts per group in `## Measured` under `Seam`; the group slices convert them. If any site is none of these, block with the list: the capability's shape is a design question, not this slice's to widen.
  Why: the classification is the proof that the seam closes with these types before six slices rely on it; a site that needs a fifth would otherwise become a quiet `pub` mutator in one of them.
- `Resolve` gets a `pub(crate)` accessor to `&mut GameState` that only `ViaVerb` and the bookkeeping resolver use, and slice 12 deletes, so the group slices convert verbs one by one with the game running.
- Add the edges `command` and `state` bring into `base/` to `cut-edges.tsv` (Cutting the giant), each `why` naming the group slice (8, 9, 10 or 11) that moves its target type. An edge to a system rule is not listed: it moves to the assembly with the routing, or the assembly passes it in as a function; block with any you cannot place. Delete the edges this slice closes.

Done when: `Ctx` and `Sight` hold `Reads` and no `Reads::of(ctx.world)` remains; `select` iterates in `SpawnSeq` order (a test after a save and reload) and `ids` is gone; `--leaving base` lists no edge from `command` or `state` except lines in `cut-edges.tsv` whose `why` names slice 8, 9, 10 or 11 and whose target is a type, and none reaches a system rule; `Resolve` is built only by the bracket's Do; every verb arm in the assembly calls `bracket::<_, ViaVerb>` and the ~50 `Verb` impls are unchanged; the `Seam` counts are in `## Measured`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 7b. API gaps for the pieces — done (development)

Needs: 7
Task: T100

Scout: `scripts/map.sh --sigs game/src/holding.rs`, `scripts/map.sh --sigs game/src/ammo.rs`, `scripts/map.sh --sigs game/src/base/health.rs`, `scripts/modgraph.sh game --leaving base`, `scripts/world-uses/`, T90's block (the board)

Writes: `game/src/base/holding.rs` (from `game/src/holding.rs`), `game/src/base/spawning.rs` (`Blueprints::builder`, `spawn_id`, `spawn_held` from `game/src/blueprint.rs`), `game/src/base/scratch.rs`, `game/src/rating.rs`, `game/src/blueprint.rs` (the moved methods and its four scratch-world tests), `game/src/base/resolve.rs`, `game/src/state/read.rs`, `game/src/state/mutation.rs`, `game/src/base/health.rs` and `game/src/health.rs` (the rules leave base), `game/src/ammo.rs` (`return_nocked`), the callers of the holding functions, `scripts/owners.tsv`, `scripts/cut-edges.tsv`, `scripts/world-uses/` (one file per piece), `scripts/core-api.txt`, `docs/decisions/0047-part-access-and-mutation.md`

- Move `holding` into `base/` whole: `attach`, `detach`, `stow`, `unstow`, `put_on`, `take_off` and the reads `attached`, `carried` (Part access, holding). Expose the mutators as primitives on `GameState` (`pub(crate)`, beside `give`) and on `Resolve` and `Building`, all over the one implementation; callers stop passing `&mut World`.
- Move `Blueprints::builder`, `spawn_id` and `spawn_held` into `base/spawning.rs` (an inherent `impl Blueprints` block; the type stays in `blueprint.rs` until 11b), so their holding calls are inside `base/`. Add the edge to `blueprint` to `cut-edges.tsv`, `why` naming 11b.
- Add `base/scratch.rs` with `Scratch` (`new`, `spawn(&Blueprints, id)`, `reads()`, `clear()`; Part access). Convert `rating::ratings` and the four `blueprint.rs` tests that spawn into a scratch `World` to it.
- `ammo::return_nocked` takes `&mut GameState` over those primitives; piece 8b makes it an applier helper over `&mut Resolve`.
- Add `Reads::len()` (entity count). No `contains`: `reads.entity(e).is_some()`.
- Leave in `base/health.rs` only the `Health` and `BaseHealth` types; move its rules (`start`, `take`, `heal`, `fill`, `refresh`, `from_toughness`, `hurt`, recovery) to `game/src/health.rs`, and point the `Health` row of `owners.tsv` there. The `health` → `skill` and `health` → `verbs` edges leave `base` with them: delete their `cut-edges.tsv` lines.
- Split `scripts/world-uses/combat.tsv`, `world.tsv` and `camp.tsv` into one file per piece (slices 8a to 10b list their modules; a test file goes with its module), totals unchanged.
- Record the API in `scripts/core-api.txt` and ADR 0047.

Done when: no function outside `base/` takes `&mut World` for holding or spawning (`rg` in the hand-back); `rating.rs` and the `blueprint.rs` tests use `Scratch`, and no `World::new()` remains outside `base/` except in `base`'s own tests; `--leaving base` lists no edge to `skill` or `verbs` from `health`; the per-piece `world-uses` files sum to the old totals; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 7c. Resolve gaps: the state beside the world — done (development)

Needs: 7b
Task: T113

Scout: `game/src/base/resolve.rs`, `scripts/item.sh GameState`, `scripts/item.sh act game/src/cache.rs` (`Forfeit`), `scripts/item.sh despawn_with_holdings die game/src/assembly/death.rs`, `scripts/item.sh refresh heal fill game/src/health.rs`, `scripts/core-api.txt`

Writes: `game/src/base/resolve.rs`, `game/src/base/holding.rs`, `game/src/base/state/`, `game/src/base/command/` (the drain's `reap`), `game/src/assembly/death.rs`, `game/src/assembly/route.rs` (`Forfeit`'s arm, the drain's arguments), `game/src/lib.rs`, the callers of `despawn_with_holdings` (the path only), `game/src/health.rs` (`refresh`, `heal`, `fill` signatures only), `game/src/cache.rs` (`Forfeit` only), `scripts/world-uses/camp.tsv` (`cache`'s row lowered), `scripts/core-api.txt`, `docs/decisions/0047-part-access-and-mutation.md`, `game/CLAUDE.md`

- Add `Beside<'a>` and `Resolve::beside`, `Building::beside` (Part access, `Beside`), and `Resolve::schedule(at, Timer)` and `Resolve::next_action_id()`.
- Add the `Mutate` trait; `Resolve`'s and `Building`'s primitives become its impls (no inherent duplicates), and `GameState` implements it over its existing `pub(crate)` primitives, doc-commented as deleted by slice 12.
- `health::refresh`, `heal` and `fill` take `&mut impl Mutate`; their callers compile unchanged. `take` and `hurt` stay for 8a.
- Move `despawn_with_holdings` to `base/holding.rs` as `drop_with_holdings` on `Mutate`; the drain calls it, its `reap` parameter goes; rename the callers.
- Convert `Forfeit` to `pub struct ForfeitRules; impl Rules<Forfeit> for ForfeitRules` with no `state_mut`: `select` for the group, `beside()` for the log and fx, `drop_with_holdings`. It is the template the pieces read first; inline what it needs from `fx` and `state` rather than change their signatures (other pieces own them).
- Record the API in `scripts/core-api.txt`, ADR 0047 and `game/CLAUDE.md`.

Done when: `Resolve` and `Building` hand out `Beside` and implement `Mutate`; `despawn_with_holdings` is gone and the drain takes no `reap`; `Forfeit` routes through `ForfeitRules` with no `state_mut`; `refresh`, `heal` and `fill` take `&mut impl Mutate`; `core-api.txt` matches; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 8a. Piece: strikes — done (development)

Needs: 7c
Task: T101

Sites: 56 `.world` uses (`scripts/world-uses/strikes.tsv` after 7b) and this piece's rows of `## Measured`, `Seam`

Scout: `scripts/world-uses/strikes.tsv`, `## Measured` (`Seam`), `ForfeitRules` in `game/src/cache.rs` (slice 7c's template), slice 7's `ViaVerb` and one arm in `game/src/assembly/route.rs`, `scripts/core-api.txt`

Writes: `combat`, `damage`, `strike`, `opportunity`, `health` (its rules, after 7b) (their tests included), `scripts/world-uses/strikes.tsv`, `scripts/owners.tsv` (this piece's parts only), `game/src/assembly/route.rs` (this piece's arms only), `bench/report.*` (if the bench moved)

- Convert access in these modules, tests included: reads through `Reads` (`part`, `entity`, `select`); writes in each part's owner through `Resolve::parts`, with a `#[derive(hecs::Query)]` shape where a rule writes more than one part, and the owner's row in `owners.tsv`; each `&mut GameState` site as `## Measured`, `Seam`, classifies it (applier to `Rules::act` over `&mut Resolve`, handler or read helper to `Reads`, draw to `&mut Rngs`, generation to `&mut Building`, the rest through `Resolve::beside`, `schedule` and `next_action_id`; an owner verb that building also calls takes `&mut impl Mutate`). Tests set up through `GameState::give`, `take`, `forget`, `exchange` and the holding primitives, never `world`.
- For each verb whose rules live here: move its rule methods from its `impl Verb` into `pub struct <Verb>Rules; impl Rules<V> for <Verb>Rules` in its module, and switch its arm from `ViaVerb`. Its payload and `impl Verb` stay where they are: slice 11b moves them.
- A rule written as an inherent method on a type core will hold becomes a free function here (the Shape decision), so 11b moves the bare type. Move no type into `base/` and leave `cut-edges.tsv` alone.
- Queries to `select` (drop `.world`; collect before pushing commands). If a converted query's order feeds draws, commands or log lines, run `balance` once at the end and report what moved.
- Empty this piece's `world-uses` file. Record `API pressure` before and after in `## Measured` under `Groups`.
- A capability the API lacks is `blocked`, never worked around (Part access).

Done when: `scripts/world-uses/strikes.tsv` is empty; every verb whose rules live here routes through its own `Rules` type; nothing moved into `base/`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.
### 8b. Piece: ranged and gear — done (development)

Needs: 7c, 10b
Task: T102

Sites: 40 `.world` uses (`scripts/world-uses/ranged.tsv` after 7b) and this piece's rows of `## Measured`, `Seam`

Scout: `scripts/world-uses/ranged.tsv`, `## Measured` (`Seam`), `ForfeitRules` in `game/src/cache.rs` (slice 7c's template), slice 7's `ViaVerb` and one arm in `game/src/assembly/route.rs`, `scripts/core-api.txt`

Writes: `ranged`, `ammo`, `equipment` (their tests included), `hint.rs` (`fresh`/`keep` only), the lines of `balance.rs`, `technique/tests.rs` and `base/state/tests.rs` that call `equip`/`unequip`, `scripts/world-uses/ranged.tsv`, `scripts/owners.tsv` (this piece's parts only), `game/src/assembly/route.rs` (this piece's arms only), `bench/report.*` (if the bench moved)

- Convert access in these modules, tests included: reads through `Reads` (`part`, `entity`, `select`); writes in each part's owner through `Resolve::parts`, with a `#[derive(hecs::Query)]` shape where a rule writes more than one part, and the owner's row in `owners.tsv`; each `&mut GameState` site as `## Measured`, `Seam`, classifies it (applier to `Rules::act` over `&mut Resolve`, handler or read helper to `Reads`, draw to `&mut Rngs`, generation to `&mut Building`, the rest through `Resolve::beside`, `schedule` and `next_action_id`; an owner verb that building also calls takes `&mut impl Mutate`). Tests set up through `GameState::give`, `take`, `forget`, `exchange` and the holding primitives, never `world`.
- For each verb whose rules live here: move its rule methods from its `impl Verb` into `pub struct <Verb>Rules; impl Rules<V> for <Verb>Rules` in its module, and switch its arm from `ViaVerb`. Its payload and `impl Verb` stay where they are: slice 11b moves them.
- A rule written as an inherent method on a type core will hold becomes a free function here (the Shape decision), so 11b moves the bare type. Move no type into `base/` and leave `cut-edges.tsv` alone.
- Queries to `select` (drop `.world`; collect before pushing commands). If a converted query's order feeds draws, commands or log lines, run `balance` once at the end and report what moved.
- Empty this piece's `world-uses` file. Record `API pressure` before and after in `## Measured` under `Groups`. `ammo::return_nocked` becomes an applier helper over `&mut Resolve`. `equipment::equip` splits into `wear` (the part writes over `&mut impl Mutate`, returning what changed or the refusal) and `EquipRules::act` (the log and `warn_unmet`); likewise `unequip`. `balance::dress` calls `wear`; `technique/tests.rs` and `base/state/tests.rs` call `wear` or `take_off` for setup, or push `Equip`/`Unequip` and drain where the verb is what they test (Part access, applier callers). `hint::fire` splits into `fresh` and `keep` (only those lines of `hint.rs`; 10b owns the rest of it).
- A capability the API lacks is `blocked`, never worked around (Part access).

Done when: `scripts/world-uses/ranged.tsv` is empty; every verb whose rules live here routes through its own `Rules` type; nothing moved into `base/`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.
### 8c. Piece: effects and styles — done (development)

Needs: 7c
Task: T103

Sites: 57 `.world` uses (`scripts/world-uses/effects.tsv` after 7b) and this piece's rows of `## Measured`, `Seam`

Scout: `scripts/world-uses/effects.tsv`, `## Measured` (`Seam`), `ForfeitRules` in `game/src/cache.rs` (slice 7c's template), slice 7's `ViaVerb` and one arm in `game/src/assembly/route.rs`, `scripts/core-api.txt`

Writes: `effect`, `style` (their tests included), `scripts/world-uses/effects.tsv`, `scripts/owners.tsv` (this piece's parts only), `game/src/assembly/route.rs` (this piece's arms only), `bench/report.*` (if the bench moved)

- Convert access in these modules, tests included: reads through `Reads` (`part`, `entity`, `select`); writes in each part's owner through `Resolve::parts`, with a `#[derive(hecs::Query)]` shape where a rule writes more than one part, and the owner's row in `owners.tsv`; each `&mut GameState` site as `## Measured`, `Seam`, classifies it (applier to `Rules::act` over `&mut Resolve`, handler or read helper to `Reads`, draw to `&mut Rngs`, generation to `&mut Building`, the rest through `Resolve::beside`, `schedule` and `next_action_id`; an owner verb that building also calls takes `&mut impl Mutate`). Tests set up through `GameState::give`, `take`, `forget`, `exchange` and the holding primitives, never `world`.
- For each verb whose rules live here: move its rule methods from its `impl Verb` into `pub struct <Verb>Rules; impl Rules<V> for <Verb>Rules` in its module, and switch its arm from `ViaVerb`. Its payload and `impl Verb` stay where they are: slice 11b moves them.
- A rule written as an inherent method on a type core will hold becomes a free function here (the Shape decision), so 11b moves the bare type. Move no type into `base/` and leave `cut-edges.tsv` alone.
- Queries to `select` (drop `.world`; collect before pushing commands). If a converted query's order feeds draws, commands or log lines, run `balance` once at the end and report what moved.
- Empty this piece's `world-uses` file. Record `API pressure` before and after in `## Measured` under `Groups`.
- A capability the API lacks is `blocked`, never worked around (Part access).

Done when: `scripts/world-uses/effects.tsv` is empty; every verb whose rules live here routes through its own `Rules` type; nothing moved into `base/`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.
### 8d. Piece: spells — done (development)

Needs: 7c
Task: T104

Sites: 54 `.world` uses (`scripts/world-uses/spells.tsv` after 7b) and this piece's rows of `## Measured`, `Seam`

Scout: `scripts/world-uses/spells.tsv`, `## Measured` (`Seam`), `ForfeitRules` in `game/src/cache.rs` (slice 7c's template), slice 7's `ViaVerb` and one arm in `game/src/assembly/route.rs`, `scripts/core-api.txt`

Writes: `spell/` (their tests included), `scripts/world-uses/spells.tsv`, `scripts/owners.tsv` (this piece's parts only), `game/src/assembly/route.rs` (this piece's arms only), `bench/report.*` (if the bench moved)

- Convert access in these modules, tests included: reads through `Reads` (`part`, `entity`, `select`); writes in each part's owner through `Resolve::parts`, with a `#[derive(hecs::Query)]` shape where a rule writes more than one part, and the owner's row in `owners.tsv`; each `&mut GameState` site as `## Measured`, `Seam`, classifies it (applier to `Rules::act` over `&mut Resolve`, handler or read helper to `Reads`, draw to `&mut Rngs`, generation to `&mut Building`, the rest through `Resolve::beside`, `schedule` and `next_action_id`; an owner verb that building also calls takes `&mut impl Mutate`). Tests set up through `GameState::give`, `take`, `forget`, `exchange` and the holding primitives, never `world`.
- For each verb whose rules live here: move its rule methods from its `impl Verb` into `pub struct <Verb>Rules; impl Rules<V> for <Verb>Rules` in its module, and switch its arm from `ViaVerb`. Its payload and `impl Verb` stay where they are: slice 11b moves them.
- A rule written as an inherent method on a type core will hold becomes a free function here (the Shape decision), so 11b moves the bare type. Move no type into `base/` and leave `cut-edges.tsv` alone.
- Queries to `select` (drop `.world`; collect before pushing commands). If a converted query's order feeds draws, commands or log lines, run `balance` once at the end and report what moved.
- Empty this piece's `world-uses` file. Record `API pressure` before and after in `## Measured` under `Groups`.
- A capability the API lacks is `blocked`, never worked around (Part access).

Done when: `scripts/world-uses/spells.tsv` is empty; every verb whose rules live here routes through its own `Rules` type; nothing moved into `base/`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.
### 8e. Piece: techniques and skills — done (design)

Needs: 7c
Task: T105

Sites: 70 `.world` uses (`scripts/world-uses/techniques.tsv` after 7b) and this piece's rows of `## Measured`, `Seam`

Scout: `scripts/world-uses/techniques.tsv`, `## Measured` (`Seam`), `ForfeitRules` in `game/src/cache.rs` (slice 7c's template), slice 7's `ViaVerb` and one arm in `game/src/assembly/route.rs`, `scripts/core-api.txt`

Writes: `technique/`, `skill`, `training`, `spark` (their tests included), `scripts/world-uses/techniques.tsv`, `scripts/owners.tsv` (this piece's parts only), `game/src/assembly/route.rs` (this piece's arms only), `bench/report.*` (if the bench moved)

- Convert access in these modules, tests included: reads through `Reads` (`part`, `entity`, `select`); writes in each part's owner through `Resolve::parts`, with a `#[derive(hecs::Query)]` shape where a rule writes more than one part, and the owner's row in `owners.tsv`; each `&mut GameState` site as `## Measured`, `Seam`, classifies it (applier to `Rules::act` over `&mut Resolve`, handler or read helper to `Reads`, draw to `&mut Rngs`, generation to `&mut Building`, the rest through `Resolve::beside`, `schedule` and `next_action_id`; an owner verb that building also calls takes `&mut impl Mutate`). Tests set up through `GameState::give`, `take`, `forget`, `exchange` and the holding primitives, never `world`.
- For each verb whose rules live here: move its rule methods from its `impl Verb` into `pub struct <Verb>Rules; impl Rules<V> for <Verb>Rules` in its module, and switch its arm from `ViaVerb`. Its payload and `impl Verb` stay where they are: slice 11b moves them.
- A rule written as an inherent method on a type core will hold becomes a free function here (the Shape decision), so 11b moves the bare type. Move no type into `base/` and leave `cut-edges.tsv` alone.
- Queries to `select` (drop `.world`; collect before pushing commands). If a converted query's order feeds draws, commands or log lines, run `balance` once at the end and report what moved.
- Empty this piece's `world-uses` file. Record `API pressure` before and after in `## Measured` under `Groups`.
- A capability the API lacks is `blocked`, never worked around (Part access).

Done when: `scripts/world-uses/techniques.tsv` is empty; every verb whose rules live here routes through its own `Rules` type; nothing moved into `base/`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.
### 9a. Piece: ai — done (development)

Needs: 7b
Task: T106

Sites: 20 `.world` uses (`scripts/world-uses/ai.tsv` after 7b) and this piece's rows of `## Measured`, `Seam`

Scout: `scripts/world-uses/ai.tsv`, `## Measured` (`Seam`), `ForfeitRules` in `game/src/cache.rs` (slice 7c's template), slice 7's `ViaVerb` and one arm in `game/src/assembly/route.rs`, `scripts/core-api.txt`

Writes: `ai/` except `ai/tests.rs` (only the lines its signature changes force), `reason`, `means`, `thought` (their tests included), `scripts/world-uses/ai.tsv`, `scripts/owners.tsv` (this piece's parts only), `game/src/assembly/route.rs` (this piece's arms only), `bench/report.*` (if the bench moved)

- Convert access in these modules, tests included: reads through `Reads` (`part`, `entity`, `select`); writes in each part's owner through `Resolve::parts`, with a `#[derive(hecs::Query)]` shape where a rule writes more than one part, and the owner's row in `owners.tsv`; each `&mut GameState` site as `## Measured`, `Seam`, classifies it (applier to `Rules::act` over `&mut Resolve`, handler or read helper to `Reads`, draw to `&mut Rngs`, generation to `&mut Building`, the rest through `Resolve::beside`, `schedule` and `next_action_id`; an owner verb that building also calls takes `&mut impl Mutate`). Tests set up through `GameState::give`, `take`, `forget`, `exchange` and the holding primitives, never `world`.
- For each verb whose rules live here: move its rule methods from its `impl Verb` into `pub struct <Verb>Rules; impl Rules<V> for <Verb>Rules` in its module, and switch its arm from `ViaVerb`. Its payload and `impl Verb` stay where they are: slice 11b moves them.
- A rule written as an inherent method on a type core will hold becomes a free function here (the Shape decision), so 11b moves the bare type. Move no type into `base/` and leave `cut-edges.tsv` alone.
- Queries to `select` (drop `.world`; collect before pushing commands). If a converted query's order feeds draws, commands or log lines, run `balance` once at the end and report what moved.
- Empty this piece's `world-uses` file. Record `API pressure` before and after in `## Measured` under `Groups`.
- A capability the API lacks is `blocked`, never worked around (Part access).

Done when: `scripts/world-uses/ai.tsv` is empty; every verb whose rules live here routes through its own `Rules` type; nothing moved into `base/`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.
### 9b. Piece: ai tests — done (development)

Needs: 9a
Task: T107

Sites: 86 `.world` uses (`scripts/world-uses/ai-tests.tsv` after 7b) and this piece's rows of `## Measured`, `Seam`

Scout: `scripts/world-uses/ai-tests.tsv`, `## Measured` (`Seam`), `ForfeitRules` in `game/src/cache.rs` (slice 7c's template), slice 7's `ViaVerb` and one arm in `game/src/assembly/route.rs`, `scripts/core-api.txt`

Writes: `ai/tests.rs` (their tests included), `scripts/world-uses/ai-tests.tsv`, `scripts/owners.tsv` (this piece's parts only), `game/src/assembly/route.rs` (this piece's arms only), `bench/report.*` (if the bench moved)

- Convert access in these modules, tests included: reads through `Reads` (`part`, `entity`, `select`); writes in each part's owner through `Resolve::parts`, with a `#[derive(hecs::Query)]` shape where a rule writes more than one part, and the owner's row in `owners.tsv`; each `&mut GameState` site as `## Measured`, `Seam`, classifies it (applier to `Rules::act` over `&mut Resolve`, handler or read helper to `Reads`, draw to `&mut Rngs`, generation to `&mut Building`, the rest through `Resolve::beside`, `schedule` and `next_action_id`; an owner verb that building also calls takes `&mut impl Mutate`). Tests set up through `GameState::give`, `take`, `forget`, `exchange` and the holding primitives, never `world`.
- For each verb whose rules live here: move its rule methods from its `impl Verb` into `pub struct <Verb>Rules; impl Rules<V> for <Verb>Rules` in its module, and switch its arm from `ViaVerb`. Its payload and `impl Verb` stay where they are: slice 11b moves them.
- A rule written as an inherent method on a type core will hold becomes a free function here (the Shape decision), so 11b moves the bare type. Move no type into `base/` and leave `cut-edges.tsv` alone.
- Queries to `select` (drop `.world`; collect before pushing commands). If a converted query's order feeds draws, commands or log lines, run `balance` once at the end and report what moved.
- Empty this piece's `world-uses` file. Record `API pressure` before and after in `## Measured` under `Groups`.
- A capability the API lacks is `blocked`, never worked around (Part access).

Done when: `scripts/world-uses/ai-tests.tsv` is empty; every verb whose rules live here routes through its own `Rules` type; nothing moved into `base/`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.
### 9c. Piece: world generation — done (development)

Needs: 7c
Task: T108

Sites: 64 `.world` uses (`scripts/world-uses/generation.tsv` after 7b) and this piece's rows of `## Measured`, `Seam`

Scout: `scripts/world-uses/generation.tsv`, `## Measured` (`Seam`), `ForfeitRules` in `game/src/cache.rs` (slice 7c's template), slice 7's `ViaVerb` and one arm in `game/src/assembly/route.rs`, `scripts/core-api.txt`

Writes: `dungeon`, `dive`, `tiles`, `phase`, `spawn`, `explore`, `climb` (their tests included), `scripts/world-uses/generation.tsv`, `scripts/owners.tsv` (this piece's parts only), `game/src/assembly/route.rs` (this piece's arms only), `bench/report.*` (if the bench moved)

- Convert access in these modules, tests included: reads through `Reads` (`part`, `entity`, `select`); writes in each part's owner through `Resolve::parts`, with a `#[derive(hecs::Query)]` shape where a rule writes more than one part, and the owner's row in `owners.tsv`; each `&mut GameState` site as `## Measured`, `Seam`, classifies it (applier to `Rules::act` over `&mut Resolve`, handler or read helper to `Reads`, draw to `&mut Rngs`, generation to `&mut Building`, the rest through `Resolve::beside`, `schedule` and `next_action_id`; an owner verb that building also calls takes `&mut impl Mutate`). Tests set up through `GameState::give`, `take`, `forget`, `exchange` and the holding primitives, never `world`.
- For each verb whose rules live here: move its rule methods from its `impl Verb` into `pub struct <Verb>Rules; impl Rules<V> for <Verb>Rules` in its module, and switch its arm from `ViaVerb`. Its payload and `impl Verb` stay where they are: slice 11b moves them.
- A rule written as an inherent method on a type core will hold becomes a free function here (the Shape decision), so 11b moves the bare type. Move no type into `base/` and leave `cut-edges.tsv` alone.
- Queries to `select` (drop `.world`; collect before pushing commands). If a converted query's order feeds draws, commands or log lines, run `balance` once at the end and report what moved.
- Empty this piece's `world-uses` file. Record `API pressure` before and after in `## Measured` under `Groups`. The 9 generation sites of `Seam` are here: this piece puts `Building` to use.
- A capability the API lacks is `blocked`, never worked around (Part access).

Done when: `scripts/world-uses/generation.tsv` is empty; every verb whose rules live here routes through its own `Rules` type; nothing moved into `base/`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.
### 9d. Piece: light and rest — done (development)

Needs: 7c
Task: T109

Sites: 47 `.world` uses (`scripts/world-uses/light.tsv` after 7b) and this piece's rows of `## Measured`, `Seam`

Scout: `scripts/world-uses/light.tsv`, `## Measured` (`Seam`), `ForfeitRules` in `game/src/cache.rs` (slice 7c's template), slice 7's `ViaVerb` and one arm in `game/src/assembly/route.rs`, `scripts/core-api.txt`

Writes: `fov`, `light`, `sleep`, `rest`, `sprint`, `vault` (their tests included), `scripts/world-uses/light.tsv`, `scripts/owners.tsv` (this piece's parts only), `game/src/assembly/route.rs` (this piece's arms only), `bench/report.*` (if the bench moved)

- Convert access in these modules, tests included: reads through `Reads` (`part`, `entity`, `select`); writes in each part's owner through `Resolve::parts`, with a `#[derive(hecs::Query)]` shape where a rule writes more than one part, and the owner's row in `owners.tsv`; each `&mut GameState` site as `## Measured`, `Seam`, classifies it (applier to `Rules::act` over `&mut Resolve`, handler or read helper to `Reads`, draw to `&mut Rngs`, generation to `&mut Building`, the rest through `Resolve::beside`, `schedule` and `next_action_id`; an owner verb that building also calls takes `&mut impl Mutate`). Tests set up through `GameState::give`, `take`, `forget`, `exchange` and the holding primitives, never `world`.
- For each verb whose rules live here: move its rule methods from its `impl Verb` into `pub struct <Verb>Rules; impl Rules<V> for <Verb>Rules` in its module, and switch its arm from `ViaVerb`. Its payload and `impl Verb` stay where they are: slice 11b moves them.
- A rule written as an inherent method on a type core will hold becomes a free function here (the Shape decision), so 11b moves the bare type. Move no type into `base/` and leave `cut-edges.tsv` alone.
- Queries to `select` (drop `.world`; collect before pushing commands). If a converted query's order feeds draws, commands or log lines, run `balance` once at the end and report what moved.
- Empty this piece's `world-uses` file. Record `API pressure` before and after in `## Measured` under `Groups`.
- A capability the API lacks is `blocked`, never worked around (Part access).

Done when: `scripts/world-uses/light.tsv` is empty; every verb whose rules live here routes through its own `Rules` type; nothing moved into `base/`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.
### 10a. Piece: camp — done (development)

Needs: 7c
Task: T110

Sites: 67 `.world` uses (`scripts/world-uses/camp.tsv` after 7b) and this piece's rows of `## Measured`, `Seam`

Scout: `scripts/world-uses/camp.tsv`, `## Measured` (`Seam`), `ForfeitRules` in `game/src/cache.rs` (slice 7c's template), slice 7's `ViaVerb` and one arm in `game/src/assembly/route.rs`, `scripts/core-api.txt`

Writes: `camp/`, `craft`, `discovery`, `legacy`, `origin`, `cache`, `laid` (their tests included), `scripts/world-uses/camp.tsv`, `scripts/owners.tsv` (this piece's parts only), `game/src/assembly/route.rs` (this piece's arms only), `bench/report.*` (if the bench moved)

- Convert access in these modules, tests included: reads through `Reads` (`part`, `entity`, `select`); writes in each part's owner through `Resolve::parts`, with a `#[derive(hecs::Query)]` shape where a rule writes more than one part, and the owner's row in `owners.tsv`; each `&mut GameState` site as `## Measured`, `Seam`, classifies it (applier to `Rules::act` over `&mut Resolve`, handler or read helper to `Reads`, draw to `&mut Rngs`, generation to `&mut Building`, the rest through `Resolve::beside`, `schedule` and `next_action_id`; an owner verb that building also calls takes `&mut impl Mutate`). Tests set up through `GameState::give`, `take`, `forget`, `exchange` and the holding primitives, never `world`.
- For each verb whose rules live here: move its rule methods from its `impl Verb` into `pub struct <Verb>Rules; impl Rules<V> for <Verb>Rules` in its module, and switch its arm from `ViaVerb`. Its payload and `impl Verb` stay where they are: slice 11b moves them.
- A rule written as an inherent method on a type core will hold becomes a free function here (the Shape decision), so 11b moves the bare type. Move no type into `base/` and leave `cut-edges.tsv` alone.
- Queries to `select` (drop `.world`; collect before pushing commands). If a converted query's order feeds draws, commands or log lines, run `balance` once at the end and report what moved.
- Empty this piece's `world-uses` file. Record `API pressure` before and after in `## Measured` under `Groups`.
- A capability the API lacks is `blocked`, never worked around (Part access).

Done when: `scripts/world-uses/camp.tsv` is empty; every verb whose rules live here routes through its own `Rules` type; nothing moved into `base/`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.
### 10b. Piece: telling — done (development)

Needs: 7c
Task: T111

Sites: 62 `.world` uses (`scripts/world-uses/telling.tsv` after 7b) and this piece's rows of `## Measured`, `Seam`

Scout: `scripts/world-uses/telling.tsv`, `## Measured` (`Seam`), `ForfeitRules` in `game/src/cache.rs` (slice 7c's template), slice 7's `ViaVerb` and one arm in `game/src/assembly/route.rs`, `scripts/core-api.txt`

Writes: `telling/`, `grammar`, `verbs`, `explain`, `hint`, `find`, `lore`, `view`, `fx`, `camera`, `aim` (their tests included), `scripts/world-uses/telling.tsv`, `scripts/owners.tsv` (this piece's parts only), `game/src/assembly/route.rs` (this piece's arms only), `bench/report.*` (if the bench moved)

- Convert access in these modules, tests included: reads through `Reads` (`part`, `entity`, `select`); writes in each part's owner through `Resolve::parts`, with a `#[derive(hecs::Query)]` shape where a rule writes more than one part, and the owner's row in `owners.tsv`; each `&mut GameState` site as `## Measured`, `Seam`, classifies it (applier to `Rules::act` over `&mut Resolve`, handler or read helper to `Reads`, draw to `&mut Rngs`, generation to `&mut Building`, the rest through `Resolve::beside`, `schedule` and `next_action_id`; an owner verb that building also calls takes `&mut impl Mutate`). Tests set up through `GameState::give`, `take`, `forget`, `exchange` and the holding primitives, never `world`.
- For each verb whose rules live here: move its rule methods from its `impl Verb` into `pub struct <Verb>Rules; impl Rules<V> for <Verb>Rules` in its module, and switch its arm from `ViaVerb`. Its payload and `impl Verb` stay where they are: slice 11b moves them.
- A rule written as an inherent method on a type core will hold becomes a free function here (the Shape decision), so 11b moves the bare type. Move no type into `base/` and leave `cut-edges.tsv` alone.
- Queries to `select` (drop `.world`; collect before pushing commands). If a converted query's order feeds draws, commands or log lines, run `balance` once at the end and report what moved.
- Empty this piece's `world-uses` file. Record `API pressure` before and after in `## Measured` under `Groups`.
- A capability the API lacks is `blocked`, never worked around (Part access).

Done when: `scripts/world-uses/telling.tsv` is empty; every verb whose rules live here routes through its own `Rules` type; nothing moved into `base/`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.
### 11. Group: the rest — done (development)

Needs: 8a, 8b, 8c, 8d, 8e, 9a, 9b, 9c, 9d, 10a, 10b
Task: T93

Scout: `scripts/world-uses/rest.tsv`, `## Measured` (`Seam`, the rest row), `game/src/health.rs`

Writes: `entity`, `save`, `action`, `balance`, `testkit`, `testing`, and every file in `scripts/world-uses/rest.tsv`, `scripts/world-uses/rest.tsv`, `scripts/owners.tsv` (their parts only), `game/src/assembly/route.rs` (their arms only), `bench/report.*` (if the bench moved)

- Convert access in these files as the pieces did (slice 8a's steps): reads through `Reads`, writes in owners through `Resolve::parts`, `Seam` sites by their class, the remaining verbs' rules to their `Rules` types, queries to `select`, tests through the `GameState` primitives.
- Empty `scripts/world-uses/rest.tsv`. Record `API pressure` before and after.
- If this is over the budget, block with a split by file (the pieces show the shape).

Done when: `scripts/world-uses/` is empty in every file except `save.rs`'s non-test lines (T117's block, 2026-12-20: the save is kernel by the Shape decision and moves into `base/` in 11b, which closes them; its tests convert here); no arm in `route.rs` uses `ViaVerb`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 11d. Ratchet `state_mut` — done (mechanical)

Needs: 11
Task: T120

Scout: `scripts/units.sh` (`world_counts`, `world_uses`: the shape to copy), `git grep -c 'state_mut()' -- 'game/src/*.rs'`

Writes: `scripts/units.sh`, `scripts/state-mut.tsv`, `scripts/fixtures/state-mut/` (the check's own fixtures, as `world-uses` has)

- Add a `state_mut` ratchet to the `units` step, the same as `world_uses` (one `file count` file, `scripts/state-mut.tsv`): fail on a `state_mut()` outside `base/` in an unlisted file, on a count above the listed one, on one below it not lowered, on a listed file with none left. Seed it with today's counts.

Done when: `scripts/check.sh --changed` runs the ratchet and is green; adding a `state_mut()` to any file fails it (shown in the hand-back); the slice is marked done and committed.

### 11e. Close the escape hatches — done (development)

Needs: 11d
Task: T121

Scout: `scripts/state-mut.tsv`, `ForfeitRules` in `game/src/cache.rs` (the template), Part access (`Beside`, `Mutate`, applier callers, escape hatches)

Writes: every file in `scripts/state-mut.tsv` and the callees those Dos reach in their own modules, `scripts/state-mut.tsv`, `scripts/core-api.txt` only by a block (no widening)

- For each `Rules::act` and applier that calls `r.state_mut()`: convert its body and its own module's callees onto `Resolve`'s primitives, `beside()`, `schedule` and `next_action_id`; a callee owned by another module takes the narrowest borrow or `&mut impl Mutate` (Part access). Lower the ratchet as you go. Start with the hardest Do (`Damage`'s: it reaches health, death, fx and the log) so its rough edges come first.
- A capability the API lacks is a block, never a new hatch.
- If this is over the budget, block with a split by file after `Damage`; the ratchet keeps what landed.

Progress (continued in the main session): audited every ratchet row and its blocking
call chains. The shared chains are `ExpireEffect → technique::land → combat::blow →
strike::run → StrikeRules`, `spell::detonate/shatter → BurstRules → strike_caught`, and the
movement/relocate, opportunity, craft/salvage, ranged/laid and technique chains.

The timer-ordering blocker is closed: the drain fires due timers between commands in
`(tick, SpawnSeq, timer kind)` order, and `effect::schedule_expiry` schedules an already-ended
effect for `now` instead of pushing it to the front. Rescheduling never reorders an effect.
Scheduler steps still report one timer at a time.

All non-floor escape hatches are converted. `ApplyEffect`, `ExpireEffect`, `Perform`, `Strike`,
`Cast`, `Burst`, `Move`, `Attack`, `FreeBlow`, `Land`, `Craft` and `Salvage` now run through
`Resolve`; nested brackets cross back into the kernel through `bracket_with_resolve`, whose
whole-state access is confined to `base::command`. The ratchet is lowered from 27 to 6 uses:
`action.rs`, `assembly/route.rs`, `climb.rs`, `testkit.rs` (2) and `verbs.rs`.

The last blocker, floor entry, closed by ADR 0048 with no `Resolve` method and no change to
`scripts/core-api.txt`: `ClimbDown`, `Descend`, `Start`, `Ascend` and `Fall` push
`Command::EnterFloor(FloorEntry)`, and the drain's bookkeeping arm (`dive::apply`) builds,
installs, enters and populates the floor. `Fix`, `Study`, `Close`, `Sink`, `PickUp`, `Drop`,
`Recharge`, `SpendMana`, `AddHeat`, `Die`, `Dismiss`, `UseUp`, `Ride` and `LastOut` moved onto
`Resolve` with it (a dying entity is queued for reaping by `Command::Reap`). `ViaVerb::act` is
unreachable and `Verb::act` is deleted. The ratchet is down to the drain's bookkeeping resolver
and the testkit's two setup uses. `Resolve::state_mut` itself stays, for `bracket_with_resolve`
and that resolver, until slice 12.

The earlier attempted conversion was reverted rather than widen `scripts/core-api.txt`; the
timer queue and the conversions above are the landed replacement.

Landed guard: `game/clippy.toml` disallows `Resolve::state_mut`. Every current call has a
local `#[expect(clippy::disallowed_methods, reason = "...")]`; `rules_with_act!` accepts
attributes so macro-generated Dos carry the expectation on the generated method. The
bookkeeping resolver and testkit setup have explicit reasons, pinned by
`scripts/state-mut.tsv`. Removing the last call must remove its expectation too, or Clippy
fails on the unfulfilled `expect`.

Done when: `scripts/state-mut.tsv` lists only `testkit.rs` (setup, slice 14's) and nothing under `assembly/` but the drain's bookkeeping resolver, each with a `why`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 11b. Vocabulary into base — done (development)

Needs: 11, 11e
Task: T112

Scout: `scripts/modgraph.sh game --leaving base`, `scripts/cut-edges.tsv` (every `why`), `rg -n 'impl Verb for' game/src`

Writes: `game/src/base/<module>.rs` for each type and payload moved, the system modules they leave (re-exports), `scripts/cut-edges.tsv`

Progress (main session, 2026-12-21): `SkillId` and `Domain` moved (`base/skill.rs`, `02b26e4`). The slice was over budget (47 edges left, and `blueprint`, `entity`, `save` and `action` are 7000 lines that name many systems' types), so it is split by file: 11b keeps steps 1 and 2, 11f takes `blueprint` and `entity`, 11g `save` and `action`.

- Move the vocabulary into `base/` in dependency order (Cutting the giant, vocabulary order): an item moves only when every type it names is already in `base/`, so no move adds an edge from `base`. Check with `--leaving base` after each.
  1. Leaf types core names: `skill::Domain`, `SkillId`, `Means`, `ReasonId`, `Provoked`, `DamageCause` and the like.
  2. The verb payloads with their data-only `impl Verb`, in this starting order: `Damage`, `Strike`, `FreeBlow`, `Throw`/`Fire`/`Land`, `Cast`/`Pay`, `Perform`, then the rest; each with the types its fields, `Ask` and `Result` name.
  3. The types `Blueprints` names (each with its table), and the small modules' edges from slice 4 that are not `blueprint`, `entity`, `save` or `action`'s own.
- A load check that reads only its type moves with it; one that reads another system's rules becomes a function the assembly calls after loading.
- Each move re-exports from the module it left, so callers do not change.

Done when: `scripts/modgraph.sh game --leaving base` prints only edges that name `blueprint`, `entity`, `save` or `action` (11f and 11g close them; 11h to 11j close the rest); `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 11f. Vocabulary into base: blueprint and entity — done (development)

Needs: 11b
Task: T122

Scout: `scripts/modgraph.sh game --leaving base`, `scripts/cut-edges.tsv` (the `blueprint` and `entity` rows)

Writes: `game/src/base/blueprint.rs`, `game/src/base/entity.rs`, the modules they leave (re-exports), `scripts/cut-edges.tsv`

- Move `blueprint` and `entity` into `base/` together (they name each other), by the 11b rule: an item moves only when every type it names is in `base/` already, each move re-exports from where it left. What they name from systems (`Crafting`, `Vault`, `Legacy`, `Words`, `Thoughts`, `Hints`, `Gift`, `FindDef` and the like) moves first as data, or its load check becomes a function the assembly calls after loading.
- Block with a split by file if over the budget; the ratchet keeps what landed.

Done when: `scripts/modgraph.sh game --leaving base` names no `blueprint` or `entity` edge and `cut-edges.tsv` has no `blueprint` or `entity` row of `base`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 11g. Vocabulary into base: save and action — done (development)

Needs: 11f
Task: T123

Scout: `scripts/modgraph.sh game --leaving base`, `scripts/world-uses/` (the save's lines), `scripts/cut-edges.tsv`

Writes: `game/src/base/save.rs`, `game/src/base/action.rs`, the modules they leave (re-exports), `scripts/cut-edges.tsv`, `scripts/world-uses/`

- Move `save` and `action` into `base/` by the 11b rule. The save is kernel by the Shape decision; its `world-uses` lines leave with it.

Done when: `scripts/modgraph.sh game --leaving base` prints only edges that 11h to 11j close; `scripts/world-uses/` holds no line; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 11h. Vocabulary into base: cache, climb, verbs and the assembly's verbs — done (development)

Needs: 11g
Task: T124

Scout: `scripts/modgraph.sh game --leaving base` (the `command` rows for `cache`, `climb`, `verbs`, `assembly`; `time assembly`), `scripts/cut-edges.tsv`, `scripts/item.sh Wait Attack Move`

Writes: `game/src/base/` (one file per moved type), `cache`, `climb`, `verbs`, `game/src/assembly/` (re-exports only), `scripts/cut-edges.tsv`

- Move what `base/command` names from `cache`, `climb` and `verbs` (their payload types; the rules stay), by the 11b rule and re-exporting from where each left.
- Move `Attack`, `Move` and `Wait` out of `assembly` into `base/` (slice 7's rows): the data-only payload moves, its `Rules` stays in `assembly`. `reject_input` (`time assembly`) is a function: the owner decides where it goes, so block with options if it is not plainly the assembly's.
- Remove the closed rows from `scripts/cut-edges.tsv`.

Done when: `scripts/modgraph.sh game --leaving base` names no `cache`, `climb`, `verbs` or `assembly` edge from `command`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 11i. Vocabulary into base: what state holds — done (development)

Needs: 11h
Task: T125

Scout: `scripts/modgraph.sh game --leaving base` (the `state` rows: `camp`, `dive`, `dungeon`, `explore`, `fov`, `grammar`, `legacy`, `spawn`), `scripts/cut-edges.tsv` (the `why` of each), `game/src/base/state/`

Writes: `game/src/base/` (one file per moved type), the modules they leave (re-exports), `scripts/cut-edges.tsv`

- For each `state` row, move the type `GameState` or its parts hold (the field's type, not the system's rules) into `base/`, by the 11b rule. Also `dive::Place` (`resolve dive`) and `spawn`'s `Spawn` (`resolve spawn`).
- A type that names rules, not data, is split: the data stays named in `base/`, the rules stay. A split that needs a new capability is a block, never a hatch.
- If it is over the budget, block with a split by module (the pieces: `camp`/`grammar`/`legacy`, `dive`/`dungeon`/`explore`/`fov`, `spawn`).

Done when: `scripts/modgraph.sh game --leaving base` names no `state` edge and no `resolve dive` or `resolve spawn`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 11j. Vocabulary into base: the small leftovers — done (development)

Needs: 11i
Task: T126

Scout: `scripts/modgraph.sh game --leaving base` (what is left), `scripts/cut-edges.tsv` (the rows marked `open`)

Progress (owner and Opus, 2026-12-21): `style combat` and `style view` closed (`docs/briefs/game-split-11j-style.md`, Decided). What is in hand is one base read, `equipment::wielded`, which `combat::blow_strike` and `style::bump` share; `riposte`, `shield_blow`, `holds`, `register`, `styles` and `StyleView` moved to `game/src/style.rs` with the tests. `skill_book combat` stays open: it names `Odds`, still in `combat`.

Progress (11j done): every `base` row is closed; `scripts/modgraph.sh game --leaving base` prints nothing and `scripts/cut-edges.tsv` has no `base` line. `Cast`, `Casting`, `Way` and `CostLine` moved to `base::spell` per the corrected instruction, and `base/command/mod.rs` names `crate::base::spell::Cast` directly.

Progress (owner and Opus, 2026-12-21): the five `technique` rows closed (`docs/briefs/game-split-11j-technique.md`). `reason` and `skill` were paths only (`base::reasons`, `base::skill_book`). `ranged::position` and `spell::occupied` moved into `base::ranged` and `base::spell`, so `shove` and `ride` stay in base under `verbs`' Ride. The rules moved to `game/src/technique/` with the tests: `aim`, `inspect`/`ready`/`unmet`, `techniques`, and `Perform`'s `Verb` impl with its Do (`perform`, `wind`, `land`). The `Perform` struct stays in base for `Command::Perform`, and its impl at the top level opened no edge. `game/src/technique/mod.rs` re-exports `base::technique`, so no call site changed.

Progress (owner and Opus, 2026-12-21), Decided: the last five rows. Nothing below is left to choose; build it in this order and commit after each row.

- **How the rows are measured.** `modgraph.sh --leaving` runs cargo-modules with `--no-fns --no-types`, so every row it prints is a `use` declaration in a non-test base module that names a top-level module. Today these are exactly `base/command/mod.rs` `use crate::spell;`, `base/save.rs` `use crate::assembly::event_registry;`, `base/time.rs` `use crate::ai;` and `use crate::command::{Command, reject_input};`, and `base/verbs.rs` `use crate::command;`. A row closes when its `use` is gone and no new `use` in base names a top-level module. Moving an `impl` into base brings its imports along, which is why moving `spell::Cast` failed before. Move the data only. Write the `impl` at the top level, as `Perform` did. Rust allows an `impl Verb for X` anywhere in the crate. On top of `modgraph`, run `rg -n 'crate::(ai|assembly|command|spell)\b'` over the four base files: nothing outside their `mod tests` may remain.
- **`command spell`.** Move only `struct Cast` (actor, spell, at: no other types) from `game/src/spell/mod.rs` to `game/src/base/spell.rs`, next to `Pay`. `impl Verb for Cast`, `Casting`, `Way`, `Mastery` and `CastRules` stay in `spell/mod.rs`, which re-exports the struct the way it does `Pay` (`pub(crate) use crate::base::spell::{Cast, Pay, Price};`). In `base/command/mod.rs`, delete `use crate::spell;` and name the variant `Cast(crate::base::spell::Cast, Option<Cause>)`. Add no `use` of a top-level module to `base/spell.rs`.
- **`verbs command`.** The verb structs and their `impl Verb` stay in `base/verbs.rs`, and every Do (the `act:`) moves to the top-level `verbs` module (`pub mod verbs` in `lib.rs`, the shim over `base::verbs`). In base, each `plain!(X, XRules, "X", |v, s| { …, act: … })` becomes `plain_rules!(X, "X", |v, s| { … })` with the `act:` line removed, and the `plain!` macro is deleted. In `plain_rules!`'s `From` impl, write `crate::base::command::Command` instead of `command::Command`, then delete `use crate::command;`. In the top-level verbs module, each removed act becomes `rules_with_act!(XRules for X, |v, s, _action| { <the act, unchanged> });`, in the same order, with the imports it needs (`crate::command`, `crate::spell`, `crate::dive`). The top-level module keeps `pub use crate::base::verbs::*;`, so `crate::verbs::XRules` and `crate::verbs::X` resolve as before and no call site changes. Verbs already written with `plain_rules!` and Rules of their own are left alone.
- **`time ai` and `time assembly`.** Running the turn is the assembly's job, not vocabulary. In `lib.rs`, remove `time` from the `pub use crate::base::{…}` list and add `pub mod time;` as `game/src/time/mod.rs`. It starts with `pub use crate::base::time::*;`, as `technique` did, so `crate::time::…` and `lib.rs`'s `pub use time::{Tick, Timers, advance, take_turn}` keep working. Move these from `base/time.rs` into it: `Step`, `take_turn`, `submit`, `advance`, `step`, `next_ready`, `energy`, `act`, `next_command`, `ticks_until_next`. `Tick`, `Timer`, `TimerKind`, `TimerKey`, `Timers`, `schedule`, `spend_energy` and `advance_clock` stay in base, and so does the module doc's first paragraph. The scheduler paragraphs move with the loop. Move `base/time.rs`'s `mod tests` whole to `game/src/time/tests.rs`. Base helpers the moved code calls go from private to `pub(crate)`. Delete `use crate::ai;` and `use crate::command::{Command, reject_input};` from base, and if `Timer::command` still needs `Command`, name it `crate::base::command::Command`. `Wait` comes from `crate::base::movement::Wait`.
- **`save assembly`.** The plan's load-check rule applies here. Rename `base::save::read` to `read_raw` and delete its `state.events = event_registry();` line and the import. Leave `events` as the state's constructor sets it; if the field must be named, use the registry's empty value (`Default`), never a top-level call. The top-level `save` module (the shim over `base::save`) defines `pub fn read(text: &str, blueprints: Blueprints) -> Result<GameState, LoadError>`: it calls `read_raw`, sets `state.events = crate::assembly::event_registry()`, and returns the state. The local item shadows the glob, so `crate::save::read` callers are unchanged. Check with `rust_lsp_references` that no caller names `base::save::read`, and point base's own tests at `crate::save::read`.
- **`command spell`, corrected after the hand-back.** A move that stays out of base doesn't work for `Cast`. cargo-modules files an impl's items under the type's path, so once `Cast` is in base, `type Ask = Casting` becomes a `base::spell -> spell` edge wherever the impl is written. `Perform`'s `Ask` is `()`, which is the only reason that move closed. So what `Ask` names moves too. Move `struct Cast`, `struct Casting` and `enum Way` (with their doc comments and derives) from `spell/mod.rs` into `base/spell.rs`, and move `struct CostLine` from `view.rs` there as well. `Casting`'s other fields are already in base: `School` and `Stat` in `base::entity`, `Price` in `base::spell`. Then `spell/mod.rs` re-exports `pub(crate) use crate::base::spell::{Cast, Casting, Pay, Price, Way};` and `view.rs` re-exports `pub use crate::base::spell::CostLine;`, so `lib.rs`'s `CostLine` export and every call site are unchanged. `impl Verb for Cast`, `CastRules`, `Mastery` and the handlers stay in `spell/`. `base/spell.rs` may `use crate::base::entity::{School, Stat}`, but no top-level module. Done when `command spell` no longer prints and its line is gone from `cut-edges.tsv`.
- **If a move breaks something not covered here, don't block.** That means a base `use` naming an item that moved, a test that loses access, or a row that stays printed. Leave that one item where it was, write its row back into `cut-edges.tsv` with a `why` naming the item and the `use` that holds it, finish the other rows, and hand back with that row named in the checks. A slice that closes four of the five rows and measures the fifth is a hand-back, not a block.

Writes: `game/src/base/`, the modules the types leave (re-exports), `scripts/cut-edges.tsv`

- Close the rows marked `open`: `cell tiles`, `input view`, `time ai`, `zone dungeon`, `event fov`, `side entity`, `time entity`, plus `resolve fx` (`Fx`) and `resolve skill` / `state skill` (`SkillBook`, by the 11b rule). Each is one type or function; a pair named `open` with no `why` gets its `why` read from the code before it moves.
- A load check that reads another system's rules becomes a function the assembly calls after loading.
- Empty `scripts/cut-edges.tsv`'s `base` lines.

Done when: `scripts/modgraph.sh game --leaving base` prints nothing and `cut-edges.tsv` has no `base` line; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 12. Contract: `world` private to `base/` — done (development)

Needs: 11j
Task: T94

Progress (12, done): `world` is `pub(in crate::base)` (20618805): `time` and its tests moved to `select`/`part`/`give`/`take`/`entity`, `scripts/world-uses/` is deleted, and `units.sh` checks one rule, "no `.world` outside `base/`". `AdvanceClock` is now the drain's own arm in `base/command/bracket.rs`, beside `Reap`, because the clock (and the reaping list) are the kernel's fields (ADR 0006, 0048); the bookkeeping resolver's arm is a no-op (0e3fd2c1). Testkit's two `state_mut` uses are `r.give` and `r.beside().rngs`. Since: every bookkeeping arm works on `Resolve` (`fov`, `bottom`, `sleep`, `hint` and `lore` split into a read and a write where generation still calls them), the nested bracket holds `Resolve`'s state inside `base`, `Resolve::state_mut` and `Building::state_mut` are deleted, and `scripts/state-mut.tsv`, its ratchet and the clippy entry are gone (7054c970). `Mutate for GameState` stays as the generation/load/test path: no `Resolve` holder can reach a `GameState`, and generation paths outside `base/` cannot build a `Resolve` or `Building`. Done: `ViaVerb` and the rule methods on `Verb` are gone (43954f1b). `Rules` carries their defaults, every override moved into its `<Verb>Rules`, `rules_with_act!` no longer delegates `how`, and `Action::of_verb`/`preview` are generic over `R` with every call site naming it. The balance report moved six fletcher rows; the owner read them as noise.

Scout: `ls scripts/world-uses/`, `scripts/item.sh GameState`, `game/src/base/resolve.rs`

Writes: `game/src/base/state/` (`world` private, the transitional accessor deleted), `game/src/base/resolve.rs`, `game/src/assembly/route.rs` (every arm passes `&mut Resolve`), `scripts/units.sh` (the ratchet becomes "no `.world` outside `base/`"), `scripts/world-uses/` (deleted), `scripts/core-api.txt`

- Make `GameState.world` private to `base/`; delete slice 7's transitional `&mut GameState` accessor on `Resolve`, slice 7c's `Mutate` impl for `GameState`, `ViaVerb`, and the rule methods left on `Verb` (a verb still routed through `ViaVerb` is a missed conversion); replace the per-group ratchet with a single check that nothing outside `base/` names `.world`.
- Anything that fails to compile is a missed conversion: fix it in this slice if it is a one-line read, otherwise block with the list.

Done when: `world` is private and the build passes; `scripts/world-uses/` is gone; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 11k. Hoist base's full paths into `use` — done (mechanical)

Progress (main session, 2026-12-21, at the owner's request): done.

- About 430 shim paths were rewritten to `crate::base::…`, where the item is defined. `crate::save::saved_grid` in `serde(with)` strings is one of them. Brace imports from shims were split by definition, each through the module that re-exports it publicly (`base::camp`, `base::technique`, `base::telling`).
- The 58 real sites were hoisted with `rust_code_action`, one apply per file and module. Two of them were written by hand: `fov::FAR` in `blueprints.rs` (the assist wasn't offered in a `write!` argument) and `spark`/`vault` in `content.rs`.
- cargo-modules misses an item import (`use crate::fov::FAR;`) and a function-local `use`. So an edge is written as a module import at the top of the file (`use crate::{fov, spark, vault};`), with the item named `fov::FAR`.
- `--leaving base` prints 28 rows, and all 28 are in `cut-edges.tsv` as `open: <items>`. The guard `units.sh` gained `base_paths`, with fixtures in `scripts/fixtures/base-paths/{ok,fail}`. No macro body needed an exception, so `scripts/base-paths.tsv` was not created.
- An inline `#[cfg(test)] mod tests` (in `pub(crate)` form, or mid-file) counts as a test, and so does the single line of any other `#[cfg(test)]` item. Most of the sites the first estimate listed (`fov::update`, `explore_step`, `lore::inspect`, `light::lit_by`, `ai::path_step`, `time::take_turn`, `dive::*`) were tests.
- `cargo test -p game` passes: 1344 passed, 3 ignored.

Needs: 12

Why (T95 stopped, 2026-12-21): 11j's "`--leaving base` prints nothing" was true only of `use` lines. `scripts/modgraph.sh` runs cargo-modules with `--no-fns --no-types`, so a full path in a body (`crate::rest::start(..)`) is no edge to it. Base's non-test code holds about 524 such paths. About 360 of them name an item that lives in base through a top-level shim (`crate::entity::Position`, `crate::skill::level`): those are no real edge. About 164 name roughly 75 items defined outside base (`rest`, `laid`, `vault`, `spark`, `rating`, `light`, `sleep`, `ai`, `assembly`, `dive`, `combat`, `ranged`, `explore`, `fov`, `effect`, `view`, …). This slice only makes the edges visible. It decides nothing.

Scout: `rg -n 'crate::[a-z_]+::' game/src/base -g '!**/tests.rs' -g '!**/tests/**'` (the sites; an inline `#[cfg(test)] mod tests` block is a test too), `rust_lsp_definition` on each item (where it really lives), `scripts/modgraph.sh game --leaving base`, `scripts/units.sh` (the `ratchet` function and its fixtures in `scripts/fixtures/cut-edges/`)

Writes: `game/src/base/` (imports only), `scripts/cut-edges.tsv`, `scripts/units.sh`, `scripts/fixtures/`

- **The ratchet sees functions** (measured 2026-12-21). Hoisting `crate::rest::` in `base/state/mutation.rs` alone made `scripts/modgraph.sh game --leaving base` print `state rest 1`, so `--no-fns` still counts a `use` that reaches a function through its module.
- **Shim paths first.** A path whose module is a top-level shim over base (`crate::entity::`, `crate::skill::`, `crate::blueprint::`: the module file is `pub use crate::base::<m>::*;` plus little else, and the item is defined under `game/src/base/<m>`, checked with `rust_lsp_definition`) is rewritten in place to `crate::base::<m>::…`. Hoisting it as is would import the shim and print a false row.
- **The hoist.** Every remaining non-test `crate::<module>::…` path names an item outside base. Use `rust_code_action` with title "Replace qualified path with use", with the position on the module segment (`rest` in `crate::rest::start`; on the item name it isn't offered). One apply rewrites every `crate::<module>::` path in that file and adds `use crate::<module>;`, merged into an existing `use crate::{…}` (measured 2026-12-21 on `mutation.rs:50`: `use crate::{holding, rest};`, `rest::start(..)`, `rest::schedule(..)`). So it is one apply per file and module. Re-find sites with `rg` after each apply, because line numbers move. It also rewrites test-module sites in the same file. That is fine. Change no code and move no item.
- **Macro bodies.** A path inside a `macro_rules!` body can't be hoisted, because it resolves at the call site. If it names a base item, write it as `crate::base::…`. If it names an item outside base, leave it and list it in the check's exceptions (below).
- **The rows.** Run `scripts/modgraph.sh game --leaving base` and write every row it prints into `scripts/cut-edges.tsv` as `open`, with a `why` that names the items behind it (`rest::start, rest::schedule`). The file grows in this slice only. If `units.sh` refuses a growing file, lift that refusal for the `base` set in this commit and say so in the hand-back.
- **The check.** In `units.sh`, add "no `crate::<module>::` path in `game/src/base` outside tests, where `<module>` is any top-level module but `base`". Tests are `tests.rs`, `tests/`, and everything from a `#[cfg(test)]` line followed by `mod tests` to the end of the file. Exceptions (macro bodies only) go in `scripts/base-paths.tsv` (`file path why`), which only shrinks, like `cut-edges.tsv`. Add one fixture that must fail, following `scripts/fixtures/cut-edges/`.

Done when: the new check passes and its failing fixture fails; `scripts/modgraph.sh game --leaving base` prints exactly the `base` rows of `cut-edges.tsv`; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 11l. Close the rows 11k opened — done (development)

Needs: 11k

The tier is for the decisions; once they are written, re-tier it to development. Opus writes one decision per row from 11k's measured rows, not from a grep, before this is dispatched. A development builder then builds them in order and commits after each row. The plan's rules still hold. Vocabulary moves into base (the 11b rule). A rule stays out of base and base receives it. A load check that reads another system runs in the assembly after load.

Decided (owner and Opus, 2026-12-21):

- **Types move into base:** `vault::{Vault, Placed, Thing, Mark, FIRST_DIVE}`, `spark::{Gift, SparkTable, SparkEntry}`, `technique::RiderDef`. The modules they leave re-export them, so no call site changes.
- **`GameState::spawn`'s starts** (`base/state/mutation.rs`: `rest::start`, `rest::schedule`, `laid::start`): replaced by item 2 below (functions the assembly passes in).
- **`assembly::route`** (`base/command/bracket.rs`, `bracket_with`) is passed in, not named.
- **Load checks** `vault::check` (`base/blueprints.rs`; it stays, since `vault` moved into base) and `spark::resolve`/`resolve_table` (they stay in base too: item 5 below) were to run in the assembly after load, like `save::read` in 11j.

Progress (builder, 2026-12-21): `c021cd75`, `abe141d9`, `35961bb8` closed 14 of 28 rows (fov, ranged, view, fx, spell items moved into base; `vault` and dive's `Stamp`/`floor_seed`/`name_seed` into base; `spark` into base whole). `vault` stays: it left no edge. `spark`'s whole-module move is undone below, because it listed a rule edge (`spark→discovery`), which Cutting the giant forbids.

Decided (Opus, 2026-12-21), the last 14 rows, each checked against its callers (LSP references and three explore runs, 2026-12-21). **The rule: a base function that calls a rule outside base is a rule itself, so it leaves base, to its system's module outside base (`game/src/<system>.rs` or `<system>/`) or to the assembly. The callee never comes in, and no whole system module moves into base.** Before each move, `rust_lsp_references` on the leaving function: when every non-test caller is outside base, move it. When a caller is inside base, that caller takes the value as an argument and its own caller (outside base) computes it. If that chain reaches the kernel, block. Leave `base/` re-exports and paths for `front` unchanged (`game::` paths survive through the existing re-exports). One commit per numbered item, and drop its rows from `cut-edges.tsv` in the same commit.

0. **Make the guard see everything, and make it green.** Two gaps were found on 2026-12-21. Fix both before item 1.
   - **`scripts/units.sh` fails on `main` today.** `check.sh boundary` passes, but it doesn't run `units.sh`, so run `units.sh` itself.
     - The spark and vault commits left shim paths: `base/spark.rs:14-17,248,251` (`crate::blueprint::`, `discovery::`, `entity::`, `skill::`, `fx::`) and `base/vault.rs:10,11,54` (`crate::blueprint::`, `dungeon::`, `find::`). Rewrite each to `crate::base::<m>::`, as 11k did.
     - `spark.rs:294` (`crate::rating::`) closes in item 5.
   - **`base_paths` misses `lib.rs`'s inline modules.** `lib.rs` declares `pub mod command { .. }` and `pub mod state { .. }` inline. They re-export base items and assembly items alike (`relocate`, `fightable_at`, `dispatch`, `bracket_with`, `die`, `render_view`, …).
     - `base_paths` builds its module list from files, so it misses these two. cargo-modules counts `use crate::command::X` as an edge into the same module.
     - The known non-test base uses of an assembly item through them:
       - `fightable_at` (`base/technique/mod.rs:80`), closed by item 7.
       - `relocate` (`base/technique/shove.rs:111`), closed by item 6.
       - `bracket_with` (`base/command/bracket.rs:199`), closed by item 1.
       - `dispatch` (`base/command/bracket.rs:467`) is `#[cfg(test)]`, so it is no edge. A test helper that lives in base and is named through the inline module is slice 13's to sort, not this slice's.
     - **Fix the guard.** Add the inline modules' names to `base_paths`' module list (read the `pub mod NAME {` lines in `lib.rs`), and add one more failing fixture.
     - **Rewrite base's paths.** Change every non-test `crate::command::` and `crate::state::` path in base whose item lives in base to `crate::base::command::` or `crate::base::state::`. `rust_lsp_definition` says where each item lives.
       - There are about 15 sites, among them `spark.rs:18,244`, `find.rs:15`, `bracket.rs:14,203,227`, `origin.rs:10`, `verbs.rs:11`, `hint.rs:12,146,147`, `state/read.rs:27`, `state/mod.rs:12`, `state/mutation.rs:7`, `event.rs:16,25`, `style.rs:21,182,227` and `side.rs:8`.
       - The paths left after this must be the assembly items listed above. Each goes in `cut-edges.tsv` under its own row (`technique command 1`, …), and its item closes it.
     - Without this fix, slice 13's `crate::base::` to `crate::` rewrite would leave these paths broken in `game-core`.
1. **`command→assembly`** (`bracket_with_resolve`, `base/command/bracket.rs:194`). Its callers are all outside base: `strike.rs:384`, `opportunity.rs:344`, `spell/effect.rs:162,182`.
   - **`Routing` moves onto `GameState`.** `Routing` (`bracket.rs:17`, `Copy`, today holding `route` and `gathered`) becomes a `#[serde(skip)]` field of `GameState`, named `routing`.
   - **Set it where `events` is set.**
     - `GameState::empty` gains a `routing: Routing` parameter. Its one caller, `assembly/new.rs:194`, passes `ROUTING`.
     - `game/src/save.rs` `read` sets `state.routing = assembly::ROUTING` beside `events`.
     - `Routing` gets `Default` as an inert table (no-op functions), only so `read_raw`'s deserialize compiles. `read` overwrites it at once.
   - **`bracket_with_resolve`** becomes `let routing = r.state.routing; bracket::bracket::<V, R>(&mut *r.state, verb, cause, routing)`. The `assembly` import goes from `bracket.rs`.
   - **What stays.** `Resolve` is unchanged. `bracket::bracket` may keep its `routing` parameter or read `state.routing`: take whichever leaves fewer lines.
   - **`core-api.txt`.** If it lists the `empty` line, update it. A constructor parameter named here is not a widening.
2. **`state→health`, `state→rest`, `state→laid`** (`GameState::spawn`, `base/state/mutation.rs:47-65`). This replaces the "owner bundles" line above, which named no caller.
   - **Two new `Routing` fields**, filled in `assembly/route.rs`'s `ROUTING`:
     - `starts: fn(&mut hecs::EntityBuilder, &SkillBook, Tick) -> Option<Tick>`: an assembly function that adds `health::start`'s `Hardy` and `rest::start`'s budget to the builder itself, then returns `laid::start`'s end. `Hardy` stays in `health.rs`, because base never names it.
     - `started: fn(&mut GameState, Entity)`: `rest::schedule`.
   - **In `spawn`**, call `(self.routing.starts)(&mut builder, book, self.now)` where the three starts stand, and `(self.routing.started)(self, entity)` where `rest::schedule` stands, in the same order. `skill_book::start` stays in base.
   - **Why the inert table never runs.** Every state is built through `with_map` (tests' `bare_state*` included) or `save::read`, so `spawn` never sees the no-op table. A test that does run on it fails loudly (no regeneration); the fix is to build that state through `with_map`.
3. **`discovery→view`**. `proficiencies` and `ProficiencyView` have no non-test caller.
   - They move from `base/discovery.rs` to `game/src/discovery.rs`. That file is a shim today: keep its `pub use crate::base::discovery::*;` and add them below it.
   - `lib.rs:141`'s re-export keeps resolving.
   - Their tests (`base/discovery.rs:509-518`) go with them. `base/hint.rs:402` is test code and keeps its path.
4. **`hint→ai`, `hint→combat`**. `hint::sight` (`base/hint.rs:159`) has one caller, `assembly/route.rs:289`.
   - It moves to `game/src/hint.rs`. That file is a shim today: keep the glob re-export and add `sight` below it.
   - `pending`, `fire_in`, `vault::sign_seen` and `technique::telegraphed` are `pub(crate)` already.
   - Trim base `hint.rs`'s `use crate::{ai, combat, vault}` to what stays.
5. **`spark→discovery`, `skill_book→rating`**. This revises the earlier load-check line for spark.
   - **`resolve` and `resolve_table` stay in base.** They call only base's discovery: the row came from the `crate::discovery` shim path, which item 0 rewrites. They are called from `Blueprints::with_sparks` inside `from_content`. `Blueprints::load` has no assembly hook (bench, front and testkit call it), so moving them would reroute every loader.
   - **`bring`, `meets`, `holds` and `strongest` move to a new `game/src/spark.rs`.** `bring`'s one caller is `assembly/route.rs:273`, and `strongest` is what calls `rating`.
     - `lib.rs:77`'s `use base::spark;` becomes `pub(crate) mod spark;`. The new file starts with `pub(crate) use crate::base::spark::*;`.
     - `Gift`'s fields and `Given` become `pub(crate)`, because `bring` reads them.
     - The tests that call `strongest` or `holds` (`base/spark.rs:350-421`) move with them.
   - **`skill_book::charge_resolve` stays in base.** It is reached through `train_resolve`, which has six callers, three of them in base.
     - `Routing` gains `odds: fn(&GameState, Entity) -> u32`. That function is today's `odds`, which does the `rating::rating`/`rating::faced` arithmetic; it moves to `game/src/spark.rs`.
     - `charge_resolve` calls `(r.state().routing.odds)(r.state(), learner)`. The test-only `charge` (`skill_book.rs:709`) and its tests do the same.
     - The six callers keep their signatures.
6. **`technique→effect`, `technique→sleep`**, and `technique→command` through `relocate`.
   - **`ride` and `shove` move to a new `game/src/technique/shove.rs`.** `ride`'s one caller is `verbs.rs:64`, and only `ride` calls `shove`. `game/src/technique/` has no `shove` module yet.
   - **Edits in `base/technique/mod.rs`:**
     - Drop the `ride` re-export at line 46.
     - Add `pub(crate) use perform::stagger_resolve;`, because `perform` is private.
     - The test helper `shove_now` (lines 44-45) moves with `shove`.
   - **Check** that `verbs::Sink` and `verbs::Fall` are reachable (`pub(crate)`) from outside base.
   - **What stays in base:** `Ends`, `Landing` and `shove_landing`, because `ai/mod.rs:749` calls `shove_landing`.
7. **`technique→explore`**, and `technique→command` through `fightable_at`.
   - `step_warning` is `pub` and has no caller in base. `front/src/session/play.rs:23` uses it through `lib.rs:179`.
   - It moves to `game/src/technique/mod.rs` or `view.rs`. `lib.rs:179`'s `pub use technique::{.., step_warning, ..}` keeps resolving.
   - Its tests (`base/technique/tests.rs:188-213`) move to the top-level technique tests.
8. **`telling→rest`**. `rest::budget` reads only `Regeneration` and `RestBudget` (`base/entity.rs:1060,1076`), which is a read of the type, not rest's rule.
   - It moves to a new `base/rest.rs`, added in `base/mod.rs`.
   - `game/src/rest.rs` adds `pub use crate::base::rest::budget;`. So `game::rest::budget` (`front/src/text.rs:225`), `assembly/death.rs:54` and `rest.rs`'s own tests are untouched.
   - `base/telling/ledger.rs:19,248` imports `crate::base::rest` instead.
9. **`telling→combat`** (`base/telling/facts.rs:585`, in `of_death` at `facts.rs:538`). `of_death`'s one non-test caller is `assembly/death.rs:64`.
   - `of_death` gains an `outnumbered: u32` parameter, and `death.rs:64` passes `crate::combat::outnumbered(state, state.player)`.
   - It must be the player's count, not `DeathView.outnumbered` (`death.rs:52`, computed for the dying entity), so the fact keeps its meaning.
   - Drop `use crate::combat` from `facts.rs:11`. The test-side caller at `facts.rs:1131` passes its own count.

**Meeting something not named here.** If an item meets a caller or a path not named above, don't stop at the first one. Apply the rule: the value comes in from a caller outside base, or through a `Routing` field. Block only when neither works.

The list that was open before these decisions (kept for the record): each was read before its decision. These are 11k's measured rows (`scripts/cut-edges.tsv`, `base` lines) that the decisions above leave open: `fov::FAR` (`blueprints`), `ranged::distance` (`camp`), `vault::{mark, shortest}` (`camp`), `view::facts` (`discovery`), `ai::intents`, `combat::outnumbered` and `vault::sign_seen` (`hint`), `view::DeathView` (`resolve`, `state`), `fx::at` and `rating::{rating, faced}` (`skill_book`), `health::start` (`state`, with the spawn bundles), `effect::{apply_effect_resolve, braces, unbalance_resolve}`, `explore::known_hazards` and `sleep::harmed` (`technique`), `combat::outnumbered`, `rest::budget` and `spell::pool` (`telling`). Imports must stay module imports at the top of the file (11k: cargo-modules misses an item import and a local `use`).

Tier after these decisions: development.

Done when: `scripts/units.sh` passes, its `base_paths` reading `lib.rs`'s inline modules (item 0); `scripts/modgraph.sh game --leaving base` prints nothing; `cut-edges.tsv` has no `base` line; `cargo test -p game` passes with the same count; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 13a. Count the orphan impls — done (mechanical)

Needs: 11l

T95's second attempt (2026-12-22) lifted `base` and hit about 30 orphan-rule errors in `game`. The edge ratchet never counted these: inside one crate an `impl` on another module's type is no edge, so `cut-edges.tsv` was empty while the lift was still blocked. Its WIP is the branch `wip/t95-lift` (`3cd9f7e8`, from `a2e708c5`; the stash rebuilt as a commit with its untracked `game-core/Cargo.toml` and `froms.rs` included). It holds a `game-core/` that builds alone, with `froms.rs` and `GameState::{run, run_timer, run_step_command}` in it. Slices 13b to 13g read it as a reference. Nobody rebases it.

Scout: `rg -n '^(base_paths|world_counts|world_uses|orphan_counts|orphans)\(\)' scripts/units.sh` (the shell functions this copies; `item.sh` reads only Rust), `sgconfig.yml` (ast-grep's project config, from slice 6)

Writes: `scripts/units.sh`, `scripts/orphans.tsv` (new: `file count slice`, space-separated like `world-uses`), `scripts/fixtures/orphans/` (`actual.txt`, `ok.tsv`, `fail-*.tsv`), `docs/plans/game-split.md` (this slice's Progress)

This writes a ratchet like the ones beside it. The matcher is given exactly here, and the branch's compiler errors are the answer key. Mismatches that a rule below doesn't settle are a block (trip one tier up). The builder never solves them.

- **`orphan_counts SRC`**, beside `world_counts`, prints `file count` for each file outside `SRC/base/` that has any of these:
  - **Base names:** the identifiers on `pub(crate)`/`pub` `struct`, `enum`, `trait` and `type` lines under `SRC/base/`.
  - **Local names:** the same lines in the impl's own file outside base. A local name is never counted, even when base has the same name.
  - **Count an inherent impl:** a line matching `^impl(<…>)? NAME(<…>)? \{` where `NAME` is a base name and not a local name.
  - **Count a trait impl:** a line matching `^impl(<…>)? TRAIT(<…>)? for NAME(<…>)? \{` where `NAME` is a base name, not a local name, and `TRAIT` is a base name or is not defined anywhere under `SRC` (`From`, `Default`, serde's).
  - Use ast-grep (`sg run -p 'impl $T { $$$ }'` and `'impl $TR for $T { $$$ }'`, `--json`) or the awk above, whichever matches the branch.
- **`base_test_paths SRC`** is `base_paths` with the test filter inverted. It prints only the `crate::<module>::` hits that `base_paths` skips: `tests.rs`, `tests/`, `#[cfg(test)]` modules and items. Add `testkit` and `testing` to its module list. Its rows count per file into the same `orphan_counts` output.
- **`orphans DIR_OR_TSV [ACTUAL_FILE]`** is `world_uses` with the words changed. A file not listed fails, and so does a count above or below its row, or a listed file now at zero.
- Fixtures follow `scripts/fixtures/world-uses/`: one passing case, plus one failing case each for unlisted, over and under. Add them to `--test`.
- (Since 13a: test rows are `13f+13g` and testkit's `impl Spawn` is 13g's; `orphans.tsv`'s slice column is left as 13a wrote it.)
- **Fill `scripts/orphans.tsv`** from `orphan_counts game/src`. The `slice` column: `impl Verb` and their `XRules`-only files take 13b or 13c (13b if no body names a module outside base); `From … for Command` takes 13d; `impl GameState` takes 13e; test rows take 13f; `Strike`, `Dice` and `ExploreItems` take 13c. Constructors and methods that read only base take 13d: `ItemRef` (`view.rs`), `DurationChange` (`effect.rs`) and `Spawn` (`spawn.rs`). `testkit.rs` takes `13d+13f`: 13d closes its `Eat` and `Resist` impls, and 13f closes its `impl Spawn`. A file that needs two slices gets `+`. Answered 2026-12-22: `ItemView` and `opportunity.rs`'s `Blow` are local types, so a row for them is a false positive. The local-name rule must exclude them.
- **Check against the branch:** `git worktree add /tmp/t95 wip/t95-lift`, then `cargo check -p game --message-format short 2>&1 | rg 'E0116|E0117|E0118|E0119|E0210|E0433|E0425'` there, then `git worktree remove /tmp/t95`. Every orphan error's file must have a non-test row in `orphans.tsv`. Every non-test row's file must have an error.
  - A row with no error: drop its name from base names only if it is defined outside base too and the file imports the outside one.
  - Any other mismatch: block with the list.

Done when: `scripts/orphans.tsv` lists every orphan impl and every base test path to a non-base module, and agrees with `wip/t95-lift`'s errors (the counts are in Progress); `scripts/units.sh --test` passes with the new fixtures, and `scripts/check.sh units` passes; `scripts/check.sh --changed` is green; committed.

Progress (builder, 2026-12-22): `scripts/orphans.tsv` written from `scripts/units.sh --orphans game/src`: 19 non-base files (39 orphan rows) and 40 base files (628 base test paths), each row with its slice. `orphan_counts` is ast-grep for the impls and `rg`/`fd` for the module list; base test paths stay awk, since ast-grep misses macro arguments (113 of 620). `orphans` ratchet, `--test` fixtures `scripts/fixtures/orphans/` (ok, unlisted, over, under, gone), and the `units` check are in. Branch check: the 21 orphan errors on `wip/t95-lift` (9 E0116, 12 E0117) fall in the same 15 files as the non-base rows; the four extra files (`route.rs`, `opportunity.rs`, `view.rs`, `testkit.rs`) are counted by the rule and have no branch error. Checked by the main session: the branch had already moved the impls of the first three (`run*` into core, `From<FreeBlow>` into `froms.rs`, `impl ItemRef`), and `testkit.rs` is `cfg(test)`, which `cargo check` doesn't compile. All four rows are real. `BlowMods` (`combat.rs:224`, `impl BlowMods`) is counted but names no slice in the plan's 13a list. It takes 13c with `Dice`; confirmed, and 13c now names it. Local types `ItemView` and `opportunity.rs`'s `Blow` are not counted.

### 13b. `Verb` keeps only data — done (development)

Needs: 13a

This finishes the Verb/Rules decision (Cutting the giant). `Rules<V>` already holds `on`, `cost` and `ask`, and the routing names each `XRules`. But `Verb` (`base/action.rs:93`) still requires `on`, `cost` and `ask` too. Every `XRules` forwards to `verb.on(state)`, and the macro in `base/turn.rs:230-280` calls `Verb::on/cost/ask` by path. So an `impl Verb` can't move into base while its bodies call rules.

Scout: `scripts/item.sh Verb Rules base/action.rs`, `scripts/item.sh --range rules_with_act base/turn.rs`, `ForfeitRules` in `game/src/cache.rs` (the template)

Writes: `game/src/base/action.rs`, `game/src/base/turn.rs`, `game/src/base/verbs.rs`, `game/src/base/craft.rs`, `game/src/base/opportunity.rs`, `game/src/base/spell.rs`, `game/src/cache.rs`, `game/src/base/cache.rs`, `game/src/climb.rs`, `game/src/base/climb.rs`, `scripts/orphans.tsv`

- `Verb` keeps `on`, `cost` and `ask` in this slice (amended 2026-12-22): removing them forces every `impl Verb` with a rule-calling body (`Strike`, `Move`, `Damage`, …) to move now, and those files are 13c's. 13c removes them once its bodies are in their `XRules`.
- Change the macro's `Verb::on(verb, state)` (and `cost`, `ask`) to method syntax, `verb.on(state)`, so 13c's inherent methods resolve without touching the macro again.
- Move `impl Verb for X`, bodies included, into base beside the payload for the verbs whose bodies are base-only: the `base/verbs.rs` macro list, `ExpireEffect`, `FreeBlow`, `Pay`, the two craft verbs, and outside base `Forfeit` and `ClimbDown`. Their `XRules` stay where they are. Touch no other verb's impl.
- An `Ask` or `Result` type defined outside base moves into base: it is a system type core names.
- Lower `orphans.tsv` by the rows this closes.

Done when: `impl Verb for Forfeit` and `for ClimbDown` live in base; test counts are unchanged; `scripts/check.sh units` passes with `orphans.tsv` lowered; `scripts/check.sh --changed` is green; committed.

### 13c. Verbs with rules in their Consider — done (development)

Needs: 13b

Scout: `scripts/orphans.tsv`, 13b's commit (the pattern), `rust_lsp_document_symbols` on `game/src/strike.rs`

Writes: `game/src/strike.rs`, `game/src/base/strike.rs`, `game/src/assembly/attack.rs`, `game/src/base/attack.rs`, `game/src/technique/perform.rs`, `game/src/ranged.rs`, `game/src/base/ranged.rs`, `game/src/spell/mod.rs`, `game/src/spell/effect.rs`, `game/src/base/spell.rs`, `game/src/assembly/movement.rs`, `game/src/base/movement.rs`, `game/src/damage.rs`, `game/src/base/damage.rs`, `game/src/combat.rs`, `game/src/base/combat.rs`, `game/src/explore.rs`, `game/src/base/explore.rs`, `game/src/base/action.rs`, `game/src/base/verbs.rs`, `game/src/base/craft.rs`, `game/src/base/opportunity.rs`, `game/src/base/cache.rs`, `game/src/base/climb.rs`, `scripts/orphans.tsv`

- Remove `on`, `cost` and `ask` from `Verb` (moved here from 13b). It keeps `NAME`, `Ask`, `Result`, `actor` and `participants`. 13b's base-only verbs turn their trait bodies into inherent methods in base (`impl Forfeit { pub(crate) fn on(&self, state: &GameState) -> On … }`).
- For each of `Strike`, `Attack`, `Perform`, `Land`, `Throw`, `Fire`, `Burst`, `Cast`, `Move`, `Wait` and `Damage`: move `impl Verb` (data only) into base beside the payload.
  - A base-only `on`, `cost` or `ask` body becomes an inherent method in base, as above.
  - A body that calls a rule moves into the verb's `XRules` method in its system file. Examples: `Strike::ask` calls `combat::base_odds`, `Move::cost` calls `ai::opens_a_door`, `phase::grown` and `sprint::can_step`, and `Damage::ask` calls `phase::leaned`.
- The inherent `impl Strike` (`strike.rs:27`, `:275`), `impl Dice` (`combat.rs:169`), `impl BlowMods` (`combat.rs:224`; `bump` reads `equipped`, so check whether that is base's) and `impl ExploreItems` (`explore.rs:16`) follow the Shape decision. A constructor or accessor that reads only base moves into base (`Strike::of`, `flown`, `means_in` if so). A method that calls a rule becomes a free function in its module, and its callers change from `strike.land(r, ..)` to `strike::land(strike, r, ..)`. `land` and `deal` are rules. Rewrite the callers with rust-analyzer's SSR (the `rust-analyzer-ssr` skill): first write the free function, then put the rule `// $s.land($r, $a, $b, $c) ==>> crate::strike::land($s, $r, $a, $b, $c)` as a comment in `strike.rs` and apply `Apply SSR in workspace` with `rust_code_action` on it. The rule matches only `Strike::land`, by type, and reaches macro arguments. Delete the comment and let the compiler catch anything left.
- One commit per file group (strike, ranged, spell, movement, damage, the rest), each lowering `orphans.tsv`. If this goes over the budget, block after a commit with the groups left. The ratchet keeps what landed.

Done when: `Verb` has no `on`, `cost` or `ask`; no `impl Verb`, `impl Strike`, `impl Dice`, `impl BlowMods` or `impl ExploreItems` is left outside base; test counts are unchanged; `scripts/check.sh units` passes with `orphans.tsv` lowered; `scripts/check.sh --changed` is green; committed.

### 13d. Conversions, test verbs and plain moves into base — done (development)

Needs: 13c

Scout: `scripts/orphans.tsv`, `wip/t95-lift:game-core/src/froms.rs`, `Command::Eat` in `game/src/base/command/mod.rs:144`

Writes: `game/src/base/command/froms.rs` (new), `game/src/base/command/mod.rs`, the files holding `impl From<_> for Command` outside base, `game/src/base/testkit_verbs.rs` (new, under the same `cfg` as `Command::Eat`), `game/src/testkit.rs`, `game/src/view.rs`, `game/src/base/view.rs`, `game/src/effect.rs`, `game/src/base/effect.rs`, `game/src/spawn.rs`, `game/src/base/spawn.rs`, `scripts/orphans.tsv`

- **Plain moves:** move these into base beside their types, unchanged:
  - `impl ItemRef { of, find }` from `view.rs`, which reads only `SpawnSeq` through `Reads`;
  - `impl DurationChange { apply }` from `effect.rs`, with the arithmetic helper it calls (`scale`);
  - `impl Spawn { of, blueprint, id, blank, with, at, attached_to, carried_by }` from `spawn.rs`.
  The modules they leave keep their re-exports. A helper that reads a module outside base is a block.
- Every `impl From<X> for Command` outside base moves to `base/command/froms.rs`. They are one-line constructors. Take the branch's file as the starting point.
- `Command` names `crate::testkit::Eat` and `Resist`, so the closed list points into the test support. Their payloads and `impl Verb` move into a base file under the same `cfg` as their variants. `EatRules` and `ResistRules` stay in `testkit.rs`: `ResistRules` reads `effect::BASIS_POINTS`.

Done when: no `impl From<_> for Command` is left outside base and `Command` names no type outside base; test counts are unchanged; `scripts/check.sh units` passes with `orphans.tsv` lowered; `scripts/check.sh --changed` is green; committed.

### 13e. Starting a game is the assembly's functions — done (development)

Superseded by `core-free` (2026-12-22); not built as written.

Needs: 13d
Task: T134

This applies the Shape decision to `GameState`'s constructors. The Cutting-the-giant decision already says the constructor "takes the assembly's populate and event-registration functions".

Scout: `rust_lsp_document_symbols` on `game/src/assembly/new.rs`, `game/src/assembly/populate.rs` and `game/src/assembly/route.rs`; `scripts/item.sh Building game/src/base/resolve.rs`; `rust_lsp_references` on `GameState::new` (about 66 sites: game 38, gui 9, front 3, bench 1, and the other `new_*` and `bare*`)

Writes: `game/src/assembly/new.rs`, `game/src/assembly/populate.rs`, `game/src/assembly/route.rs`, `game/src/base/state/`, `game/src/base/resolve.rs` only through the block rule, `game/src/lib.rs`, every caller of the constructors (`front`, `gui`, `bench`, game tests), `scripts/core-api.txt`, `scripts/orphans.tsv`

- `with_map`'s mechanism (an empty state plus `Routing` plus the event registry) becomes a core constructor that takes the assembly's `event_registry` result and `ROUTING` as arguments, beside `GameState::empty`. It also takes the assembly's populate as a `fn(&mut Building)`, builds the `Building` itself and calls populate with it (Cutting-the-giant). No `building()` accessor, no closure form: `Building::new` stays private to `base`.
- The named starts (`new`, `new_as`, `new_in_lineage`, `new_of`, `lineage_and_camp`, `bare`, `bare_as`, `bare_in`, `with_map`, `to_bottom`) become free functions in a new `game::start` module. They pick the camp, the lineage and the origin, which are rules. Callers write `game::start::new(seed, blueprints)`. Delete the dead `lineage_and_camp`, `bare_as` and `bare_in` if they have no callers.
  Why: a re-export can't keep the `GameState::new` path, and an extension trait would hide which crate starts a game.
  How: an LSP rename can't do this. Rename changes an identifier, and here the qualifier changes (`GameState::new` to `start::new`). Write each `start::` function first. Then do one SSR rule per name, `// GameState::new($a, $b) ==>> crate::start::new($a, $b)`, written as a comment in a `game` file whose scope sees both. Apply it with `rust_code_action` (`Apply SSR in workspace`, the `rust-analyzer-ssr` skill). SSR qualifies the replacement path at each site, `front`, `gui` and `bench` included, and matches the constructor by meaning, so `Self::new` inside the impl counts too. Delete the comments, then `cargo check`. No site needs hand edits.
- `populate.rs`'s methods (`populate`, `stock_quivers*`, `place_*`, `scatter_*`, `settle`, …) become free functions over `&mut Building` (Part access: a world under construction is built only through `Building`). A primitive that `Building` lacks is a block. Never add a `pub` mutator on `GameState`.
- `run`, `run_timer` and `run_step_command` move into `base/state/` and route through `state.routing`. The branch shows they need nothing else.
- `core-api.txt`: the constructor lines change. List them in the commit message; no widening otherwise.

Done when: no `impl GameState` is left outside base; `front`, `gui` and `bench` build on `game::start`; test counts are unchanged; `scripts/check.sh units` passes with `orphans.tsv` lowered; `scripts/check.sh --changed` is green; committed.

Progress (development agent with the owner, 2026-12-22, outside tsk): **partly done, blocked on one design question; nothing below needs rechecking.**

- **Done, `6fd979c7`:** `run`, `run_timer` and `run_step_command` moved from `assembly/route.rs` into `base/state/mutation.rs` and route through `state.routing` (bullet 4). `route.rs`'s row is gone from `orphans.tsv`. `route::apply_commands` is now `#[cfg(test)]` (only `command::apply_commands` re-export for tests uses it). No `core-api.txt` change: the three stay `pub(crate)`. `scripts/check.sh lint` is green and the 28 `state::` tests pass; the `--changed` run and the full `game` test count were not taken.
- **Not started:** bullets 1 to 3 (core constructor, `game::start`, SSR of callers, `populate.rs` as free functions). `new.rs` and `populate.rs` keep their `orphans.tsv` rows.
- **Block (for the main session; a design question, not a pick between options):** `populate` as free functions over `&mut Building` needs capabilities `Building` lacks. `Building` offers only `beside` and `Mutate` (`base/resolve.rs:226-238`). It has no `spawn` (only `Resolve` has it), `player`, `blueprints` or `seed`, and `Beside` leaves those three out on purpose. `populate` uses all four (`self.spawn(..)`, `self.player`, `self.blueprints`, `self.seed`). It also calls `fov::update(state)` and `find::found(state, ..)`, which take `&mut GameState` and are outside this slice's `Writes:`. Adding the accessors is the plan's **third** widening (7b and 7c were the first two; Part access says more than two means stop and design). Until it is answered: add no accessor, write no wrapper in `fov` or `find`, and do not fall back to `&mut GameState` free functions.
- **Findings, so the next session does not redo them:**
  - `Building::new` is `pub(in crate::base)`, has no caller and sits under `#[expect(dead_code)]`. The core constructor builds it and passes it to populate (the bullet 1 edit above); remove the `expect` when it gains its caller.
  - `GameState::empty` is at `base/state/mod.rs:264`. `with_map` (`assembly/new.rs:174`) is `empty(.., event_registry(), ROUTING)`, then `log.push("Seed")`, `spawn_player`, give `Ledger`, `stock_quivers`, `fov::update`. `event_registry()` (`new.rs:213`) has `#[cfg(test)] testkit::register`.
  - Per the LSP, `bare`, `bare_as`, `bare_in` and `to_bottom` have no callers outside `new.rs`, and `bare_as` and `bare_in` are called only from `new.rs`. So the plan's delete-if-dead covers `bare_as`; `bare_in` is live through `lineage_and_camp` and becomes `start::bare_in`. `lineage_and_camp` is called by `new_in_lineage` and `new_of`, so it is live too.
  - `with_map` has outside callers: `balance.rs:492`, `base/origin.rs:366`, `base/state/tests.rs:386,400`. `populate` is called from `new.rs:76`, `base/state/tests.rs:500,585,993,1015`, `cache.rs:186` and `dive.rs:862,895`; `stock_quivers` is called from `with_map`.
  - `orphans.tsv` rows still open for this slice: `assembly/new.rs 1 13e` and `assembly/populate.rs 1 13e`.

### 13f. Base test paths by script — done (mechanical)

Superseded by `core-free` (2026-12-22); not built as written.

Needs: 13a
Task: T135

13a's test rows are 628 `crate::<module>::` paths in base test code. 170 name `testkit`, `testing` or `assembly`, and those are 13g's. The other ~460 go through modules outside base that only re-export base (`crate::entity::`, `time`, `blueprint`, `verbs`, …). Most of those resolve into base and are a path rewrite, as 11k did for base's non-test code. A script does it, and the compiler decides which ones.

Why a text rewrite and not a structural tool:
- ast-grep can't match inside macro arguments (13a found it missed 113 of 620), and it can't tell where a path resolves.
- rust-analyzer's SSR matches by meaning. To it, `crate::entity::X` and `crate::base::entity::X` are the same item, so it can't target the spelling. It also needs one rule per item and can't edit braced `use` lines (about 80 of these).
- The spelling is the whole change here, so text plus the compiler is the right pair.

Scout: `scripts/units.sh --orphans game/src`, `rg -n '^_base_hits\(\)|^base_test_paths\(\)' scripts/units.sh`

Writes: `scripts/hoist-test-paths.sh` (new, one-off: committed with its run and deleted in the slice's last commit), the base files in `orphans.tsv`'s test rows, `scripts/orphans.tsv`, `docs/plans/game-split.md` (Progress)

- **`scripts/hoist-test-paths.sh rewrite`:**
  - Takes `base_test_paths game/src` (`file:line crate::<m>::`).
  - Skips `m` in `testkit`, `testing` and `assembly`, and any `m` with neither `game/src/base/<m>.rs` nor `game/src/base/<m>/`.
  - On each remaining line, replaces `crate::<m>::` with `crate::base::<m>::`, and only in that hit's text.
  - Writes each change (`file:line m`) to `target/hoist.txt`.
  - Leaves non-test lines alone: run `base_paths` before and after, and it must print the same.
- **Settle with the compiler.** Run `cargo check -p game --tests --message-format short 2>&1 | rg '^game/src/base/.*error\[E0(412|425|432|433|603)\]'`.
  - **`hoist-test-paths.sh revert`** reads those `file:line` errors. For each one on a line in `target/hoist.txt`, it puts that line's `crate::base::<m>::` back to `crate::<m>::`.
  - Repeat the check and revert until the check is clean, at most three rounds. Still failing after that is a block, with the errors.
- The paths left are the ones that resolve outside base. Record per module how many remain in Progress, for 13g.
- Lower `orphans.tsv` from `units.sh --orphans`. Run `cargo_test -p game` and check the count is unchanged. Delete the script in a last commit.

Done when: no base test path to a module whose item lives in base is left (a check run after one more `rewrite` is clean, with nothing to revert); the paths left are counted per module in Progress; test counts are unchanged; `scripts/check.sh units` passes with `orphans.tsv` lowered; `scripts/check.sh --changed` is green; committed.

### 13g. Base tests stop naming the game — done (development)

Superseded by `core-free` (2026-12-22); not built as written.

Needs: 13e, 13f
Task: T136

What 13f leaves: about 40 base files, about 164 `testkit::` uses, the paths 13f counted as resolving outside base, and a few `assembly` and system paths (`assembly::route::ROUTING`, `assembly::movement::MoveRules`, `ai::path_step`, `technique::techniques`).

Scout: `scripts/orphans.tsv` (test rows), `scripts/map.sh --sigs game/src/testkit.rs`, `scripts/map.sh --sigs game/src/testing.rs`

Writes: the base test modules in `orphans.tsv`, `game/src/base/fixture.rs` (new, `#[cfg(test)]`), `game/src/assembly/tests/` (new files, one per base module whose tests move), `scripts/orphans.tsv`, `scripts/units.tsv` only by lowering

- A base test that plays a game (populate, routing, a `MoveRules` or a system rule) moves out of `base/` to `game/src/assembly/tests/<module>.rs`, unchanged apart from its paths. This is most of `command/tests.rs`, `state/tests.rs` and `turn/tests.rs`, and the content tests in `vault`, `origin`, `discovery`, `hint` and `explain`.
- `testkit.rs`'s `impl Spawn` (`make`, `weapon`, `hostile`, …, about 145 chained call sites) becomes `pub(crate) trait Kit` in `testkit.rs` with `impl Kit for Spawn`. It is an extension trait on purpose, the case the Shape decision allows: a chain like `.weapon(..).hostile()` reads much worse as nested functions. Call sites gain only `use crate::testkit::Kit`. Its bodies use `Spawn`'s `pub(crate)` builder methods. A body that touches a private field is a block. Lower `testkit.rs`'s row to zero.
- A base test that needs only data and a bare state uses `base/fixture.rs`. It holds only what those tests call: `testkit::data()`'s loader and a `GameState` from an explicit world over base's primitives. Slice 14 grows this into `game-testkit`, so keep it small and don't copy `Spawn`.
- Commit per group of files, each lowering `orphans.tsv`. If this goes over the budget, block after a commit with the files left. Afterwards, record the lines left in `base/` (tests included) in Progress, for 13's budget.

Done when: `orphans.tsv` is empty (delete the file and its check, or leave the check on an empty list, whichever leaves fewer lines); test counts sum to the old count; base's line count is in Progress; `scripts/check.sh --changed` is green; committed.

### 13. Lift `game-core` — done (development)

Superseded by `core-free` (2026-12-22); not built as written.

Needs: 13g
Task: T95

Blocked (2026-12-21): the first attempt found base not self-contained (11k's Why) and `game-core` at about 42k lines against the 30k cap, about 18k of it tests. Its WIP was dropped. Redo it from 11l's base. It stays a path rewrite.

Blocked again (2026-12-22): orphan impls the ratchet couldn't see. Slices 13a to 13g close them. Redo from main, with `wip/t95-lift` as a reference for the visibility rewrite (`pub(crate)` to `pub` where `game` names an item) and the manifests. Don't cherry-pick its moves: 13d and 13e redo them in base first. 13g moves the populated-game tests, so the test-move bullet below shrinks to checking that none are left. After the test move, measure `game-core` against the 30k cap again and ask the owner before setting its budget.

Scout: `scripts/units.sh`, `rg -n '^\[workspace|^members' -A12 Cargo.toml`, `rg -n 'testing' game/Cargo.toml`

Writes: `game-core/` (`Cargo.toml`, `src/` from `game/src/base/`), `Cargo.toml` (members, `[profile.dev.package.game-core] opt-level = 1`), `game/Cargo.toml`, `game/src/lib.rs`, `scripts/units.tsv`, `game/CLAUDE.md`, `docs/MAP.md`, `flake.nix` only if the crate list is named there

- Nothing outside `base/` names `world` (slice 12), so this is a path rewrite: `git mv game/src/base game-core/src`; rewrite `crate::base::` to `game_core::` in `game` and `crate::base::` to `crate::` in `game-core`; `game` depends on `game-core` and keeps its re-exports. `game-core`'s tests that need a populated game (most of `command/tests.rs`, `state/tests.rs`) move to `game/src/assembly/` tests; the rest stay with a small in-crate fixture.
- `units.tsv`: `game-core` layer 0, its budget its line count rounded up to the next thousand, capped at 30k (over 30k: block and ask the owner); lower `game`'s row by the lines moved.
- Time a one-line edit in a system module and in `game-core`, kache off, `cargo test -p game --no-run`, two runs each; add them to `## Measured` under `Cuts`.

Done when: `game-core` builds and tests alone (`cargo test -p game-core`); `cargo test -p game` passes with the counts summing to the old one; `scripts/check.sh units` passes with the new rows; the timings are in `## Measured`; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 14. `game-testkit` — done (development)

Superseded by `core-free` (2026-12-22); not built as written.

Needs: 13
Task: T96

Scout: `scripts/map.sh --sigs game/src/testkit.rs`, `scripts/map.sh --sigs game/src/testing.rs`, `rg -c 'testkit::|testing::' game/src`

Writes: `game-testkit/` (from `testkit.rs` and `testing.rs`), `Cargo.toml`, `game/Cargo.toml`, `scripts/units.tsv`, `docs/MAP.md`, `CLAUDE.md` and `game/CLAUDE.md` (where `testkit::data()` is named)

- Move what `testkit` and `testing` offer over core types into `game-testkit` (layer 1, depends on `game-core` only): data loading, a `GameState` built from an explicit world, and its creatures as named `#[derive(hecs::Bundle)]` sets (Part access) in place of chained `.with(..)`. What needs populate or routing (a whole game played) stays in `game` as `game::testkit`, used by the assembly's tests.
- The `testing` feature stays on `game` only for what `front` and `bench` use from it.

Done when: `game-testkit` builds with only `game-core` below it; every test count is unchanged; `scripts/check.sh units` passes; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 15. The first system crates — done (development)

Superseded by `core-free` (2026-12-22); not built as written.

Needs: 14
Task: T97

Scout: `scripts/modgraph.sh game` (components after slice 13), `scripts/units.tsv`

Writes: `game-<system>/` for each lifted system, `Cargo.toml`, `game/Cargo.toml`, `game/src/lib.rs` (re-exports), `scripts/units.tsv`, `docs/MAP.md`

- Re-run `scripts/modgraph.sh game` and record under `## Measured`, `After core`, the components and each top-level module's edges to modules other than `game-core`.
- Lift each module that now names only `game-core` (expected: `vault`, `aim`, `light`, `sprint`, `lore`, `rest`, `sleep`, if the record agrees) into a system crate at layer 1. Group modules of one system into one crate (`game-rest` takes `rest` and `sleep` if they share types); a crate under 1,000 lines joins its nearest neighbour's crate rather than standing alone.
  Why: each crate costs a manifest, a tsv row and a cargo unit; tiny ones add overhead without a rebuild saving.
- Their tests use `game-testkit`; a test that needs the routing moves to the assembly.

Done when: the `After core` record is in `## Measured`; every lifted crate builds and tests alone with only `game-core` and `game-testkit` below it; test counts sum to the old one; `scripts/check.sh units` passes; `scripts/check.sh --changed` is green; the slice is marked done and committed.

### 16. The giant's systems — done (design)

Superseded by `core-free` (2026-12-22); not built as written.

Needs: 15
Task: T98

Scout: `## Measured` (`After core`), `scripts/modgraph.sh game --leaving <system>` per candidate

Writes: `docs/plans/game-split.md` (slices 17 on, one system crate each)

- From the `After core` record, group the remaining modules into system crates of 5k to 20k lines, each naming only `game-core` and, where listed with a `why`, one layer-2 neighbour. The starting proposal: `game-combat` (combat, damage, strike, opportunity, ranged, ammo, equipment, effect), `game-magic` (spell, technique, style, skill), `game-ai` (ai, reason, means, thought), `game-world` (dungeon, dive, tiles, phase, spawn, explore, climb), `game-camp` (camp, holding, craft, discovery, legacy, origin), `game-telling` (telling, grammar, verbs, explain, hint, find).
- For each crate, count its edges to the others; order the lifts by fewest edges, and give each edge its resolution under the Boundaries decision (command or event, core function, listed layer-2 dependency). Write one slice per crate in this plan's format, each staged under `game/src/<crate>/` behind its own `cut-edges.tsv` set, as slices 4 to 13 did for core.
  Why: the grouping can only be checked against the graph as it is after core leaves; written now, it would be a guess over a component that no longer exists.

Done when: slices 17 on are written, each with its edge list and resolutions, and `game`'s row in `units.tsv` reaches its 20k budget after the last; `scripts/plans.sh --lint` passes; committed.

## Measured

Measured 2026-12-19 on `main` at slice 1's base with `scripts/modgraph.sh game` (cargo-modules 0.28.0, 7 s). Lines are Rust lines under `game/src`; "test" is `tests.rs`, `*_tests.rs`, `tests/` and inline `#[cfg(test)]` modules.

**The graph**

At module granularity the non-test graph is **one strongly connected component of 57 top-level modules, 64,320 lines (23,697 test)**, with 170 inbound edges from the rest and 157 `World` / 248 `&mut GameState` mentions. Everything the closed lists reach (`entity`, `blueprint`, `save`'s neighbours, `command`, `state`, `combat`, `spell`, `technique`, `ai`, `camp`, `telling`, `content`, …) is inside it. No top-level system leaves it by moving its module: a cut has to break edges inside the component. The cut slices are written from that.

The components over 1k lines, and every one with five or fewer inbound edges (dependencies first; `map` 303, `rng` 116, `cost` 53, `prio` 94 and `worth` 37 lines are leaves below the giant):

| Component | Lines | Test | Inbound (from) | `World` / `&mut GameState` |
|---|---|---|---|---|
| giant (57 modules) | 64,320 | 23,697 | 170 | 157 / 248 |
| `vault` | 1,054 | 531 | 1 (root) | 0 / 0 |
| `save` | 1,820 | 994 | 1 (root) | 5 / 2 |
| `light` | 1,521 | 727 | 1 (root) | 0 / 2 |
| `aim` | 849 | 299 | 1 (root) | 0 / 0 |
| `sleep` | 562 | 320 | 1 (root) | 0 / 6 |
| `rest` | 442 | 236 | 2 (balance, root) | 0 / 9 |
| `lore` | 454 | 133 | 1 (root) | 1 / 2 |
| `sprint` | 232 | 130 | 1 (root) | 0 / 2 |
| `balance` | 3,140 | 1,057 | 0 | 0 / 18 |
| `figure`, `health`, `laid`, `training`, `spark`, `fix`, `properties`, `resolve`, `bottom`, `rating` | 101–708 each | | 0 | 0–7 `&mut GameState` |
| `testkit` 1,430, `testing` 654 | | 908 | 0 | 1 / 20, 0 / 22 |

The full edge lists (non-test, and test-only extras) are the script's output. Test edges add mostly `testkit` (from over 40 modules) and `spawn`, `command`, `input`, `time`: tests tie a module to little beyond its non-test edges, but every test needs `testkit` below it.

**game-core's size**

Proposed modules, vocabulary plus kernel: `entity` 1,878, `blueprint` 2,578, `save` 1,820, `command` 3,017, `state` 2,929, `action` 1,186, `event` 563, `content` 591, `time` 616, `rng` 116, `cell` 18, `damage_type` 570, `input` 185, `map` 303, `zone` 798, `health` 300, `side` 58, `rarity` 301, `worth` 37, `prio` 94, `cost` 53: **about 18k lines**, just under the 20k line, with the system rules still sitting on those types. The inherent `impl` lines that are system rules were not counted: a text count cannot tell them from accessors, so the group slices (8 to 11) count them as they move each type. `zone` and some of these sit inside the giant, so reaching 18k means breaking edges, not moving files.

**Kernel sites naming closed lists**

`Command::` variants named: `command/mod.rs` 50, `time.rs` 4, `state/mod.rs` 1, `event.rs` 1, `action.rs` 0, `rng.rs` 0. `Blueprints` named: `state/mod.rs` 16, `event.rs` 3, `action.rs` 3. `entity::with_components!` (173 names) is consumed by `save.rs` (`saved_components!`) and `blueprint.rs` (`component_defs!`). The kernel (`state`, `command`, `time`, `event`, `rng`, `action`) is about 8,400 lines. Of the last 200 commits, 52 file-touches hit kernel files and 53 hit vocabulary files (`entity`, `blueprint`, `save`, `cell`, `damage_type`), of 342 under `game/src`: together under a third of all touches, so a core crate rebuilds on about one edit in three, and the kernel on its own on about one in six.

**One-system share**

Of 173 components, 33 (19%) are named by one top-level module only (not counting `entity`, `save`, `blueprint`, `content`, `balance`, tests), 32 by two, 20 by three, 87 by four or more, 1 by none. A per-system types layout would have saved about a fifth of the vocabulary; most components are shared. Counted by capitalised-name match, so it overstates sharing; 19% is a floor. Command payloads and events were not counted separately.

**testkit and testing**

`testkit::`/`testing::` appear in about 90 files; the heaviest: `craft.rs` 27, `technique/tests.rs` 26, `light.rs` 16, `ai/tests.rs` 16, `legacy.rs` 13, `command/tests.rs` 13, `ranged.rs` 12, `combat/odds_tests.rs` 12, `dive.rs` 11, `vault.rs` 10, `effect.rs` 10, `spell/tests.rs` 9, `dungeon.rs` 9, `camp/site.rs` 9. Every system's tests need them, so they are a crate below the systems (slice 14), not part of `game-core`.

**Time**

kache off, one leaf touched (`prio.rs`), `cargo test -p game --no-run --timings`: **81 s and 73 s** wall (two runs; 8 min 40 s CPU). Units: `game` lib (test) 73.0 s and `game` lib (non-test) 54.3 s, both starting at 0.1 s, then the `tell` example 3.6 s after the lib. So `game/examples` does make cargo build the non-test lib as a second full unit, but in parallel with the test unit: it costs CPU, not wall clock, so removing the example would not shorten the wall. The plan's order stands.

**Profile**

`cargo rustc -p game --lib --profile test --features testing -- -Zself-profile` with `RUSTC_BOOTSTRAP=1` on the stable 1.98 toolchain (no nightly in the dev shell, and none added), 74 s, summarised with `nix shell nixpkgs#measureme -c summarize summarize`. Shares of total time: codegen about 85% (LLVM object emit 26.8%, module optimize 19.5%, LTO optimize 16.8%, thin LTO 7.3%, passes 4.0%, import 3.5%, `codegen_module*` 8%); type checking (`typeck_root`) 0.63%; borrow checking (`mir_borrowck`) 0.50%; macro expansion (`expand_crate`) 0.11%; name resolution (`late_resolve_crate`) 0.04%; the profiler's own `self_profile_alloc_query_strings` 7.1%. Macro expansion is not the cost: `with_components!` costs about 0.1%, so the vocabulary's budget stays its line count. The time is LLVM over 17 codegen units, so a cut shortens a rebuild only by moving code out of the units an edit touches.

**The three cheapest cuts**

By inbound edges, then lines moved (all sit above the giant, so each leaves `game` without touching it):

1. `vault`: 1 inbound (root), 1,054 lines, no seam.
2. `aim`: 1 inbound (root), 849 lines (299 test), no seam.
3. `light`: 1 inbound (root), 1,521 lines (727 test), 2 `&mut GameState` mentions.

Next: `sprint` 232, `lore` 454, `rest` 442, `sleep` 562, `save` 1,820 (names `World`). With `balance` (3,140, no inbound) they are about 9.5k of the 64k lines, and the 20k budget needs the giant cut: slice 16 is the design pass over `combat`, `spell`, `technique`, `ai`, `camp`, `telling` before any system crate.

**Method**

cargo-modules read the whole crate without error. `--layout none` prints nothing, so the script asks for `--layout dot` and does not run graphviz. The components are computed in the script (Tarjan); `scripts/modgraph.sh game --dot` prints the collapsed DOT for `sccmap` as a cross-check.

**Levers**

Measured 2026-12-19, 10 cores, rustc 1.98.1, `cargo build -p game --tests --examples` (the `--no-run` build set) after a one-line touch of `prio.rs`, two runs each unless one is listed. "Edit" means a real content change, since kache returns a cache hit for a bare `touch`.

| Lever | Wall | CPU (user) | Test run |
|---|---|---|---|
| Baseline, kache off (cargo's default incremental; `-v` shows `-C incremental` reaching rustc for `game`) | 75, 76 s (a first run 120 s) | 7 m 48 s | 9 to 10 s wall, 36 s CPU |
| `CARGO_INCREMENTAL=0`, kache off | 76, 76 s | 7 m 42 s | |
| 1. `lto = "off"` (cargo refuses it in a package profile, so on `[profile.dev]`), kache off | **56, 58 s** (-24%) | 5 m 36 s | 9.5 s wall, 41 s CPU (no slower) |
| 3. `codegen-units = 64` for `game`, kache off | 83, 84 s | 8 m 10 s to 8 m 26 s | |
| 3. `codegen-units = 256`, kache off | 82, 83 s | 8 m 52 s to 9 m | |
| 4. `--tests` only (no example), kache off | 61, 61 s | 4 m 28 s | |
| 2a. Incremental, kache off, plain cargo, second build after an edit | 83, 87 s | 8 m 40 s | |
| 2b. kache on (adaptive; `kache explain game`: "edit rebuild: rustc rebuilt a crate still being edited incrementally (adaptive active)"), first edit | 85 s | 8 m 50 s | |
| 2b. kache on, second and third edit after it | 12, 12 s | 14 s | |
| 2b. kache on, an edit that changes a value (`ARMOR`), fourth | 19 s | 51 s | |
| 2c. kache on, `KACHE_PRESERVE_INCREMENTAL=1`, first edit | 88 s | 8 m 48 s | |
| 2c. same, second edit | 7 s | 7 s | |
| `cargo test -p game` run (default profile) | | | 1336 passed |

Findings:

- **Incremental does not help plain cargo here.** `-C incremental` reaches rustc, yet a one-line edit costs the full 75 to 87 s, the same as with it off: `prio` is a leaf that the whole crate depends on, so every codegen unit is dirty. The handoff's 59 s was the `--tests` build (61 s) without the example, not a kache-off incremental gain.
- **kache's adaptive incremental is what makes builders fast.** After the first build and the first edit (both full, about 85 s), edits cost 12 to 19 s; with `KACHE_PRESERVE_INCREMENTAL=1` the learning build is skipped for the first edit's incremental state, and later edits take 7 s. The rebuild cost to judge cuts against is therefore each worktree's first two builds (about 85 s each) and about 12 to 19 s per edit after, not 59 s. Edits that touch a widely used type will dirty more units than a leaf.
- **Update 2026-12-28: `KACHE_PRESERVE_INCREMENTAL=1` is now set in `flake.nix`.** `cargo test -p game --no-run` in a fresh worktree with a warm cache, then a first edit in `game`, then one in `game-core`: adaptive 28, 27, 41 s (96 s); preserve 46, 5, 6 s (56 s). Adaptive also pays the full rebuild for each feature set of a crate, and again when it drops its state (8 builds, or 15 minutes idle).
- **`lto = "off"` wins**: -24% wall, -28% CPU, tests run no slower. Applied in `Cargo.toml` on `[profile.dev]`. It does not change incremental timing (kache strips it for cached units either way; not re-measured under kache).
- **`codegen-units` 64 and 256 lose** (+10% wall, more CPU): more units add LLVM overhead without helping because every unit is dirty.
- **The example costs CPU, not much wall**: `--tests` alone is 61 s against 75 s, so dropping it saves about 14 s of wall under contention, more than the earlier two-run reading suggested.

**API pressure.** The first reading, `scripts/modgraph.sh game --pressure` at slice 5's end (2026-12-20). The counts are text approximations; read them as a trend from slice to slice, not as exact numbers.

| Count | Slice 5 |
|---|---|
| unbracketed `Command` arms in `command/apply.rs` | 15 |
| functions with 3+ `part` calls on one entity | 0 |
| `\|x\| x.0` closures after a read | 20 |
| clones of an owned part outside its owner | 0 |
| sorts by `SpawnSeq` outside core | 0 |
| `owners.tsv` rows whose why is an exception | 0 |
| test lines writing parts outside testkit (`get::<&mut ..>`) | 86 |

After 9a (ai, T106), same script: unbracketed arms 14, functions with 3+ `part` calls 32, `|x| x.0` closures 23, clones 0, sorts 0, exception rows 0, test lines writing parts 86 (`ai/tests.rs` is 9b's). `ai` has no verb of its own (its commands are bookkeeping), so no `Rules` type; `chased` is the one applier on `Resolve::parts` (owner row `Fleeing`, `ai/morale`); `remember`, `break_off`, `stand`, `rally`, `steady` stay on `&mut GameState` (they push commands, log and call `sleep::alarm`) until slice 12.

After 10b (telling, T111): the 62 `.world` uses were reads and test setup, all on `Reads` (`part`, `entity`, `select`) and `give`, `give_all`, `forget`, `drop_entity`; `Ledger` is written through `parts` in `telling/ledger` (owner row added). The 27 plain verbs still in `verbs.rs` route through their own `<Verb>Rules` (`plain!` with a rules name builds it with `rules_with_act!`; the Do still runs on `state_mut()` because the helpers it calls belong to other pieces). API pressure after 10b, rebased on 8e (same script): unbracketed arms 55 (a counting artefact: the script counts multi-line `bracket_with` arms), functions with 3+ `part` calls 32, `|x| x.0` closures 22, clones 0, sorts 0, exception rows 0, test lines writing parts 30. `cargo test -p game` 1340 passed (unchanged). `balance` was not run: lore, aim, ledger and fx tests now iterate through `select` (`SpawnSeq` order) and nobody checked whether any of that order feeds draws or log lines.

After 10a (camp, T115), same script: unbracketed arms 17, functions with 3+ `part` calls 32, `|x| x.0` closures 22, clones 0, sorts 0, exception rows 0, test lines writing parts 80. The 67 `.world` uses were reads and test setup, all on `Reads` (`part`, `entity`, `select`) and `give`; `Craft` and `Salvage` route through `CraftRules` and `SalvageRules`. Their `act` still calls the free `craft`/`salvage` on `r.state_mut()`: both spawn, train skills, fire hints and log through helpers of other pieces (`skill::grow`, `hint::fire`, `holding`, `Spawn`) that take `&mut GameState` until slice 12, so no rule here could write through `Resolve::parts` yet; no owner row added. `Forfeit`, `laid`, `legacy`, `origin`, `discovery` have no other verb. Counts: `cargo test -p game` 1340 passed (unchanged).

After 9d (light and rest, T109), same script: unbracketed arms 24 (a text artefact: multi-line `bracket_with` arms are missed by the count's pattern), functions with 3+ `part` calls 32, `|x| x.0` closures 22, clones 0, sorts 0, exception rows 0, test lines writing parts 67 (before: 15, 32, 22, 0, 0, 0, 78). The 47 `.world` uses were reads and test setup, on `Reads` (`part`, `entity`, `select`), `parts` and `give`. `SprintRules`, `DouseRules`, `WakeRules` and `RegenerateRules` sit in `sprint`, `light`, `sleep` and `rest` (`rules_with_act!`, the verb's Consider and charge stay its own); their verbs use `plain_rules!`. `light::douse` takes `&mut Resolve` (writes `Doused` through `give`/`forget`, the log through `beside`); no owner row, as `Doused` is a marker. `toggle`, `wake` and `regenerate` still run on `state_mut()`: they push commands and call `ai::in_view`, `hint::fire` and `health::heal`, which take `&mut GameState` until slice 12. `fov::update` stays on `&mut GameState` (it writes `memory`). `vault` and `aim` have no verb.

After 11e (sleep, T121, first slice): `wake` runs on `Resolve` (`take`, `beside().log`, `push`); `harmed` is a read returning the `Wake` command, which callers queue through `Resolve::push` or their existing queue borrow. `sleep.rs` leaves `scripts/state-mut.tsv`; the other rows are unchanged. `cargo test -p game` 1340 passed, 3 ignored (unchanged). Slice 11e stays open: the remaining rows have not converted.

After 11e (sprint and rest, second slice): `sprint::toggle` and `pay_step` run on `Resolve` (`give`, `forget`, `beside().log`); `MoveRules` pays through `r` before borrowing the state for `try_move`, which remains on slice 11e's list. `rest::regenerate` runs on `Resolve` (`heal`, `give`, `beside` hints, `schedule`); spawn keeps its state-side scheduler, sharing `next_tick` with the applier. `skill::gain_on` is the narrow `Mutate` entry point for Recovery growth, and the regeneration tests drive the command queue. `sprint.rs` and `rest.rs` leave `scripts/state-mut.tsv`; the other rows are unchanged. `cargo test -p game` 1340 passed, 3 ignored (unchanged); `scripts/check.sh --changed` passed. Slice 11e stays open: the remaining rows have not converted.

After 11e (style, third slice): `FollowStyleRules` and `style::follow` run through `Resolve`/`Mutate` (`parts`, `detach`, `stow`, `unstow`, `attach`, `beside().log`). The owner applier fires unseen style hints through `hint::fresh` and `hint::keep`; setup callers share `follow` without firing hints. `style.rs` leaves `scripts/state-mut.tsv`; the other rows are unchanged. `cargo test -p game` 1340 passed, 3 ignored (unchanged). Slice 11e stays open: the remaining rows have not converted.

After 11e (bleed tick, fourth slice): `BleedTickRules` and `bleed_tick` run on `Resolve` (`parts`, `push`, `schedule`); the shared effect setup still schedules through its state-side timer. `effect.rs` drops from four ratchet rows to three. `cargo test -p game` 1340 passed, 3 ignored (unchanged). Slice 11e stays open: the remaining rows have not converted; expiry still reaches `technique::land` and `spell::detonate`, which take `&mut GameState`.

After 8a (strikes, T114), same script: unbracketed arms 15, functions with 3+ `part` calls 32, `|x| x.0` closures 22, clones 0, sorts 0, exception rows 0, test lines writing parts 78 (before: 18, 32, 22, 0, 0, 0, 78 on `main` at 9a). `StrikeRules`, `DamageRules` and `FreeBlowRules` route their arms; `health::take` and `hurt` take `&mut Resolve` (`take` pushes `Die` through it, `hurt` writes `Wounds` through a derived shape). Their Do's still call `state_mut()` for `fx`, `sleep`, `effect`, `skill`, `telling` and `strike::run`'s nested bracket, which other pieces (8c, 8e, 10b) or slice 12 convert; `Damage` writes `last_hurt` and the log through `beside`. The two `ViaVerb` helpers `strike::run` and callers elsewhere use the new `bracket_with::<V, R>`.

After 8d (spells, T104), same script: unbracketed arms 22 (the script's count, before 8d: 22), functions with 3+ `part` calls 32, `|x| x.0` closures 22, clones 0, sorts 0, exception rows 0, test lines writing parts 71. `CastRules`, `PayRules` and `BurstRules` route their arms (`Burst` through `bracket_with` where `detonate` and `shatter` run it); the spell module's 54 `.world` uses are gone (reads through `reads()`/`part`/`entity`/`select`, tests through `give`, `give_all`, `forget`). Their Do's keep `state_mut()` for the `spell` rng clone, `fx`, `log`, `map`, `skill::train`, `lore`, `effect` and the nested `strike::run`, which pieces 8c, 8e and 10b or slice 12 convert; no owner row was needed (no part is written by a rule here that has no owner).

After 8c (effects and styles, T103), same script: unbracketed arms 25 (the script counts a `bracket_with` arm as unbracketed; the real figure is the `ViaVerb` arms left), functions with 3+ `part` calls 32, `|x| x.0` closures 22, clones 0, sorts 0, exception rows 0, test lines writing parts 65 (before: 78 at 8a). The 51 `.world` uses were reads and test setup (`Reads`, `part`/`entity`/`select`, `give`/`forget`); the one write, `modify_duration`, goes through `Mutate::parts::<&mut Timed>`, with no owner row (its rule also schedules and logs through helpers that take `&mut GameState` until slice 12, as in 10a). `ApplyEffect`, `BleedTick`, `ExpireEffect`, `ModifyDuration` and `FollowStyle` route through `ApplyEffectRules`, `BleedTickRules`, `ExpireEffectRules`, `ModifyDurationRules` (in `effect`) and `FollowStyleRules` (in `style`), built by the new `rules_with_act!` in `action.rs`; their Do's call the free functions on `r.state_mut()`.

After 8e (techniques and skills, T105), same script: unbracketed arms 21, functions with 3+ `part` calls 32, `|x| x.0` closures 22, clones 0, sorts 0, exception rows 0, test lines writing parts 65 (before, on `main` after 8a and 10a: 20, 32, 22, 0, 0, 0, 72). The unbracketed count rises by one because the script counts arm lines without the word `bracket`, and `Perform`'s arm is now a block like `Strike`'s; it is bracketed. `Perform` routes through `PerformRules`. Its Do (`perform`, `wind`) runs over `&mut Resolve` (`give`, `push`, `spawn`, `beside().log`). It still calls `state_mut()` for `relocate`, `combat::blow`, `shaped_blow`, `ranged::launch`, `close_chain` and `effect::schedule_expiry`, which take `&mut GameState` until their pieces or slice 12 convert them. `how`, `unreachable` and `provokes` stay on `impl Verb`, and `PerformRules` hands them back to it as `StrikeRules` does, because `action::preview` and `ai` still read them through `ViaVerb` and the verb. `Study` and `Ride` have their rules in `verbs.rs` (`plain!`), outside this piece's Writes, so they keep `ViaVerb` until 11b. `land` and `spark::strongest` use `select` (spawn order); `strongest` now passes over creatures without a `SpawnSeq` instead of ranking them last. No owner row is added: every write here is a whole-part `give` or `forget`. The bench was started once and stopped before it finished, so this slice records no bench result. `cargo test -p game` 1340 passed, 3 ignored (unchanged).

After 9c (world generation, T108), same script: unbracketed arms 21, functions with 3+ `part` calls 32, `|x| x.0` closures 22, clones 0, sorts 0, exception rows 0, test lines writing parts 67 (before: arms 15 on `main` at 8a's base, test lines 78; the arms count is the script's text match and moved with the `bracket_with` form of `ClimbDown`'s arm). Only `ClimbDown` is a verb here (`ClimbDownRules`); `dive`, `dungeon`, `explore`, `phase`, `tiles` and `spawn` have none. The 64 `.world` uses were queries (to `select`), `satisfies`/`get`/`contains` in tests (to `entity`/`part`) and test setup (to `give`, `parts`). `ClimbDownRules::act` writes through `Resolve` (`unstow`, `drop_with_holdings`, the log through `beside`) and calls `dive::descend` on `state_mut()`: floor building (`dive::go`, `enter`, `stash`, `bring_home`, `dungeon::build`) takes `&mut GameState` and writes parts across many owners, so no `Building` was put to use and no owner row added; they wait for slice 12. `phase::Palette::world` is a method name, not the field.

`.world` uses outside `base/` at the start (`scripts/world-uses/`): combat 710 in 31 files, world 340 in 18, camp 310 in 18, rest 480 in 25.

**Read migration**

`.world` uses outside `base/` by group (`scripts/world-uses/`), at slice 5 (ratchet written), after slice 6 (`eeae52c`) and after 6b (`faa88e6`):

| Group | Slice 5 | Slice 6 | 6b |
|---|---|---|---|
| combat | 710 | 593 | 301 |
| world | 340 | 284 | 223 |
| camp | 310 | 216 | 129 |
| rest | 480 | 416 | 301 |
| total | 1,840 | 1,509 | 954 |

After 6b: `GameState::reads()` has 530 call sites; `select` 30 (20 through `GameState`, 10 through `Reads`), unsorted; `ids` none. What is left is writes, queries, `&mut GameState` sites and tests: the group slices' work.

**Seam**

Slice 7 (2026-12-20), every `&mut GameState` / `&mut World` parameter in non-test `game/src` outside `balance`, 217 sites, classified by reading the bodies (a file whose functions all write parts was counted in bulk, so applier counts may run slightly high and none slightly low). Applier: becomes `&mut Resolve`. Handler or read helper: `Reads`. Rng: `&mut Rngs`. Generation: `&mut Building`. None: writes only the log, fx, timers, memory, the turn or the scheduler, no part.

| Group | Applier | Rng | Generation | Handler | None | Total |
|---|---|---|---|---|---|---|
| combat | 73 | 1 | 0 | 0 | 5 | 79 |
| world | 18 | 0 | 9 | 0 | 10 | 37 |
| camp | 31 | 0 | 1 | 0 | 9 | 41 |
| rest | 29 | 1 | 1 | 0 | 29 | 60 |
| all | 151 | 2 | 11 | 0 | 53 | 217 |

None of the 53 needs a fifth capability, but they are not appliers either: they are the log, `fx`, the timers, `memory`, the phase clock, and the turn loop (`time`, `rest`, `explore`, the bracket itself). The group slices decide whether each takes `&mut GameState` as it is (state that is not the world) or a narrower `&mut Log`/`&mut Timers` borrow; neither is a `pub` mutator of a part. No site is a block. The scheduler sites keep `&mut GameState` because they run `bracket` and the drain, which only core builds a `Resolve` for. T110's block showed the pieces cannot make that choice (they may not edit `base/`); slice 7c settles it with `Beside`, `schedule` and `next_action_id` (Part access).

The 22 `dive`/`legacy`/`blueprint` floor and ruin builders are the generation sites; `dive::to_bottom` may be a handler.

**Edges**

Slice 7 moved `Command`, the queue, the bracket, `GameState` and `state/log.rs` into `base/` and the routing, `populate`, the constructors and the render into `assembly/`. `--leaving base` lists 26 edges from `command` and `state` to types that slices 8 to 11 move, each in `cut-edges.tsv` with its slice. Those from `command` to `assembly` (`Attack`, `Move`, `Wait`, 2) and from `time` to `assembly` (`Wait`, `reject_input`) close when those verbs' payloads move to `base`.

## Out of scope

- Splitting `front` or `gui`.
- Changing any behaviour or content: every cut is proven by the existing tests passing with the same counts.
- Moving tests into `game/tests/` without a cut: they would need the same `pub` surface and compile as their own units against all of `game`.
- Adding a nightly toolchain to the dev shell: slice 1 uses one once, outside it.

## Connections

Exempt: a build-structure plan; no game system's behaviour or mechanism changes.

## Relations

- part_of [[Plans]]
- builds_on [[0001-workspace-and-rendering-seam]]
- builds_on [[0002-command-queue]]
- builds_on [[0037-every-action-is-bracketed]]
- relates_to [[Closed lists stay closed]]
