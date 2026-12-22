---
permalink: roguelike/briefs/hexagonal-arch-proposal-1
title: hexagonal-arch-proposal
type: note
---

Below is a structured, self-contained Architecture Proposal formatted
specifically so you can paste it straight into your AI agent's context for
review, critique, and implementation planning.

Architecture Proposal: Hexagonal + Hierarchical Closed-Enum Design (Rust 1.98 /
hecs)

1. Context & Problem Statement

We are building a systemic roguelike (Caves of Qud-inspired) in Rust 1.98 using
hecs, a Part-based entity composition model, and a deferred Command Queue. We
want to solve three competing constraints simultaneously:

1. Strict Hexagonal Boundaries: Core simulation logic must remain completely
   isolated from I/O, rendering, and persistence, and sibling simulation systems
   (e.g., temp, liquids, combat) must not directly import each other.
2. AI-Friendly Closed Enums: Avoid dyn Any, stringly-typed event buses, or
   overly generic abstractions. All commands and events must be closed,
   exhaustive Rust enums so the compiler and AI tooling get full type inference
   and exhaustive match guarantees.
3. Incremental Compilation Hygiene: Avoid a single monolithic GameCommand /
   GameEvent enum that forces a full-workspace recompile whenever a new command
   or event variant is added.

4. Proposed Workspace & Layer Architecture

We organize the Cargo workspace into four strict dependency tiers: Show Code
Download diagram SVG

Dependency Rules (Enforced by Cargo + CI)

• Rule 1 (Zero Upward Dependencies): Lower tiers never depend on higher tiers
(core knows nothing about msgs-_, contracts, sim-_, or adapters). • Rule 2 (No
Horizontal sim-* Imports): Feature crates (sim-temp, sim-liquids, sim-combat)
are strictly forbidden from importing each other. All cross-system communication
happens via hecs components or commands/events in msgs-* / contracts. • Rule 3
(Scoped msgs-* Subscriptions): A sim-* crate should only depend on the specific
msgs-* domain crate(s) it actually reads or reacts to, preventing unrelated
command changes from triggering recompiles across the whole simulation.

3. Hierarchical Closed-Enum Pattern

Instead of a flat global enum, commands and events use nested closed enums: rust
// --- In `msgs-physics` (Tier 1: Pure POD data, zero logic) --- #[derive(Debug,
Clone, Copy, PartialEq, Eq)] pub enum PhysicsCmd { SetTemp { target:
core::EntityId, value: i32 }, DeltaTemp { target: core::EntityId, delta: i32 },
SpawnLiquid { coord: core::Coord, kind: LiquidKind, volume: u32 }, }

#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum PhysicsEvent { TempChanged
{ target: core::EntityId, old: i32, new: i32 }, PhaseTransition { coord:
core::Coord, from: Phase, to: Phase }, }

// --- In `contracts` (Tier 2: Thin top-level router) --- #[derive(Debug, Clone,
Copy, PartialEq, Eq)] pub enum GameCommand { Physics(msgs_physics::PhysicsCmd),
Actors(msgs_actors::ActorsCmd), World(msgs_world::WorldCmd), Emit(GameEvent), }

#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum GameEvent {
Physics(msgs_physics::PhysicsEvent), Actors(msgs_actors::ActorsEvent),
World(msgs_world::WorldEvent), } Use code with caution.

State vs. Impulse Guideline

• Persistent State -> hecs Components (defined in msgs-*): Ongoing conditions
like ThermalState { temp: i32 } or Wet { volume: u32 } live on entities in
hecs::World. Systems query these directly during their turn tick without needing
event subscriptions. • Transient Impulses -> GameCommand / GameEvent: Discrete
triggers like TempChanged or SparkIgnited are pushed onto
CommandQueue<GameCommand> and dispatched to Part handlers during queue
resolution.

4. CI Architectural Hygiene Guardrails

5. Compile-time Crate Isolation (Cargo.toml): Physical crate boundaries prevent
   sim-* crates from importing adapter-* or sibling sim-* crates.
6. Dependency Auditing (cargo-deny): deny.toml explicitly bans I/O, rendering,
   and async runtime crates (crossterm, winit, tokio, etc.) inside core, msgs-_,
   contracts, and sim-_.
7. Internal Module Graph Check (cargo-modules / cargo-arc): CI script asserts
   zero cyclic dependencies and zero forbidden internal module edges.

8. Questions for Deliberation

Please evaluate this proposal against our current codebase and deliberate on:

1. Domain Pillar Split: Are msgs-physics, msgs-actors, and msgs-world the right
   Tier-1 boundaries for our planned mechanics, or should we split/merge any
   pillars?
2. Part Trait Signature: How should Part::on_event accept GameEvent vs.
   domain-specific sub-events (e.g., PhysicsEvent) so Parts don't require
   boilerplate match arms for unrelated domains?
3. Command Queue Drain & Borrow Safety: What is the cleanest execution order for
   draining CommandQueue<GameCommand> against hecs::World when a Part reaction
   emits follow-up commands (cascading reactions like Fire -> Steam -> Rust)?
4. Migration Path: What incremental steps should we take to refactor our
   existing code into this structure without breaking current functionality? If
   you'd like, share your current Cargo.toml layout or Part trait definition,
   and I can generate a tailored migration checklist or concrete Part::on_event
   trait design to pair with this proposal.

## Verdict (2026-12-22)

Rejected as a design. Its outer ring is already built, its inner ring contradicts ADR 0046, ADR 0047 and `docs/events.md`, and it does not meet its own third goal. One idea is kept: a CI gate on module cycles, as `scripts/systems.py`'s cycle count ratcheted to 0 (`docs/briefs/system-hierarchy.md`).

- **Hexagonal boundaries:** already in force. `game` holds no I/O or drawing (ADR 0001, checked by `check.sh`), `front` and `gui` are the adapters, and `units.tsv` makes Cargo enforce the layers. `cargo-deny` would re-check what `check.sh` checks.
- **Nested enums don't cut rebuilds.** `contracts::GameCommand` names every `msgs-*` crate, and every `sim-*` crate pushes a `GameCommand`, so a new `PhysicsCmd` variant rebuilds `contracts` and every system above it. Cargo has no early cutoff (ADR 0046). The flat `Command` costs the same.
- **`msgs-*` is the vocabulary crate split in three.** Vocabulary is what design changes (two thirds of commits), and it has cycles of its own (body and fight), so `msgs-actors` and `msgs-world` would name each other. physics, actors and world are not this game's domains; space, body, words and fight are.
- **No sibling imports at all is too strict.** Fight is built on body. Banning every sibling edge moves everything shared down into `msgs-*` and rebuilds the fat core game-split already found. The rule that holds is strictly downward layers.
- **`Part::on_event(GameEvent)` is a trait registry over a new closed event list**, which closed-lists-stay-closed rules out. `docs/events.md` already answers questions 2 and 3: handlers register per event type and component with side and priority, so nothing matches unrelated domains, and Commit drains commands before reactions.
- **State vs. impulse** (components vs. commands and events) is already the rule.

## Relations

- relates_to [[game-split]]
