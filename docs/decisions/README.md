---
permalink: roguelike/decisions/readme
title: Decisions
type: note
---

# Architecture decisions

One short file per decision: what we chose, why, and what it costs. Agents: read the relevant ADR before changing something it covers; add a new one when you make a decision a future reader would otherwise have to reverse-engineer.

Name files `NNNN-kebab-title.md`. Never rewrite an accepted ADR — supersede it with a new one and set the old one's frontmatter to `status: superseded` and `superseded_by: "NNNN"` (the new one gets `supersedes:`), so a knowledge-base search can filter it out. Updating a code reference after a rename is fine; changing the decision is not.

Point at code by module path (`game/src/combat.rs`), component, type or `Command` — never by function, method or constant name. Those get renamed; a module path or a domain type rarely does, so the ADR stays true without upkeep.

| # | Decision | Status |
|---|----------|--------|
| [0001](0001-workspace-and-rendering-seam.md) | `game`/frontend split with a `Cell`/`InputEvent` seam | Accepted |
| [0002](0002-command-queue.md) | World mutation only through a command queue | Accepted |
| [0003](0003-determinism.md) | Seeded determinism, enforced by clippy | Superseded by 0005 |
| [0004](0004-data-driven-blueprints.md) | Content as RON blueprints composed from parts | Accepted |
| [0005](0005-rng-streams.md) | Per-subsystem RNG streams derived from the seed | Accepted |
| [0006](0006-time-model.md) | Energy scheduling, timer queue, relative durations | Accepted |
| [0007](0007-fov-and-ai-sight.md) | Symmetric shadowcasting FOV; AI sight reuses the player's view (its shared-view assumption superseded by 0041) | Accepted |
| [0008](0008-save-games.md) | Versioned RON saves with index-remapped entities; per-character save on quit | Accepted |
| [0009](0009-zones-and-camera.md) | Fixed-size zones larger than the screen, per-zone seeds, camera in `game` | Accepted |
| [0010](0010-inventory-equipment-body-parts.md) | Inventory vs equipped items; Qud-style body parts; item views for frontends | Accepted |
| [0011](0011-stats-and-weapons.md) | Creature stats meet weapon attributes in one combat rule | Accepted |
| [0012](0012-damage-types.md) | Damage kinds, per-kind armor, multi-kind blows use the weakest spot | Accepted |
| [0013](0013-ranged-attacks.md) | Aimed throws and shots: tile targets, line flight, no to-hit roll | Accepted |
| [0014](0014-spells-and-disciplines.md) | Spells say what they do; the caster's disciplines say what casting costs | Accepted |
| [0015](0015-sides-and-summons.md) | Two derived sides; summons are spawns held by a timed `Binding`; one shared view | Accepted |
| [0016](0016-terrain-elements-and-runes.md) | Timed map overlay, statuses as effects with damage handlers, runes as a discipline (not built) | Proposed |
| [0017](0017-skills.md) | Flat data-defined skills, weighted-average level, XP-only storage, use-based training that decays with repetition | Accepted |
| [0018](0018-discovery.md) | Data-defined discoveries checked after uses with stakes; proficiencies are attached blueprints; a legible journal | Accepted |
| [0019](0019-styles.md) | Styles: carried when known, attached when followed, own skill, principles by level | Accepted |
| [0020](0020-windowed-frontend-egui.md) | Windowed `gui` frontend on eframe/egui, keyboard first; its move triggers superseded by 0031 | Accepted |
| [0021](0021-shared-front-crate.md) | Frontends share flows, menu and saves through a drawing-free `front` crate | Accepted |
| [0022](0022-effects-stream.md) | `game::fx`: an animation-only stream of flights, damage, outcomes and deaths the player sees | Accepted |
| [0023](0023-sprites.md) | Sprites named in `data/tiles.ron` and `Appearance`, drawn by `gui` (F2), glyphs for memory | Accepted |
| [0024](0024-techniques.md) | Techniques: attached like spells, paid in turns, recharge and (dormant) stamina; their blows are ordinary blows | Accepted |
| [0025](0025-origins.md) | Origins: `data/origins.ron` names a blueprint inheriting the bare `Player`, its styles; `Origin(key)` saved | Accepted |
| [0026](0026-legacy.md) | Legacy: a life ends in a `Record` of names in `<saves>/legacy.ron`; spawns carry `Made(name)` | Accepted |
| [0027](0027-phases.md) | Phases: data with element, symmetric lean and opposite; `phase::current` and `phase::refusal` the seams | Accepted |
| [0028](0028-weapon-shapes.md) | Weapon shapes: `Strikes` is a part on the weapon, read in `command::attack`; second victims take ordinary blows | Accepted |
| [0029](0029-openings.md) | Openings: made by `effect::unbalance`, one opening never stacks; how one is spent and shown superseded by 0036 | Partly superseded |
| [0030](0030-intents.md) | Intents: a forecast read from `ai::decide`'s branches (`Plan`), never stored; the telegraph stays the one promise | Accepted |
| [0031](0031-stay-on-eframe.md) | `gui` stays on eframe/egui: the look is drawn with the `Painter`; two lines (whole-window post-processing, frame time) reopen the engine question | Accepted |
| [0032](0032-the-palette-is-a-grade.md) | The palette is a grade a phase carries (`data/phases.ron`), applied to world cells in `render_view`; marks laid after it; look only | Accepted |
| [0033](0033-motion-is-drawn-from-fx.md) | Motion is drawn by the frontend from `fx`: `Move`, `Strike` with a `Weight`, creatures apart from the ground in `render_layers`; `game` never waits | Accepted |
| [0034](0034-sound-is-heard-from-fx.md) | Sound is heard by the frontend from `fx` on `kira` (not `rodio`); every sound is a stand-in synthesised from a recipe in `gui/assets/sounds.ron` | Accepted |
| [0035](0035-told-text-is-built-from-facts.md) | Told text is built from facts by angle and role; the ledger keeps the fight's last minute; facts are stored, sentences are not; a person has a pronoun | Accepted |
| [0036](0036-an-opening-is-sure-and-spent-by-an-action.md) | An opening (`effect::is_open`: `OffBalance` or a wind-up) is hit for sure, every attack pays the larger of its `Spends` and `bonus_pct`, spent by the action at the hit; what an action sets off waits in `set_off`; the action id is for later | Accepted |
| [0037](0037-every-action-is-bracketed.md) | Every action anyone takes runs Attempt (a question), Do (the one mutation, no hooks), Done (with its exit); a loaded Do is split into actions; means and damage types are data, reach is code; handlers see the action, blueprints and the clock; no IoC container | Accepted |
| [0038](0038-consider-commit-attempt.md) | Every action runs Consider (today's Attempt: the free question), Commit (real only, cost charged, told to `Side::Near` too; its answers resolve whole on their own queues), Attempt (the last chance, real: interrupted if dead, `Held` refuses), Do, Done | Accepted |
| [0039](0039-a-scene-is-presentation.md) | A scene changes no game state and is never saved; `front` owns which beat plays (`Mode::Scene`, Continue/Skip), the frontend owns the clock; the log is capped at the played beats while it plays; Notices: an idea forming or the first sign (`Fx::Sign`) queues a `Mode::Notice` that opens when calm (`Session::calm`), presentation only | Accepted |
| [0040](0040-a-despawn-waits-for-the-drain.md) | A creature's despawn waits for the command queue to drain; `Dead` is the tombstone; bookkeeping skips a gone or dead actor | Accepted |
| [0041](0041-sight-is-line-and-light.md) | Sight is line and light: one line-of-sight set and one lit set a turn; each creature's `Eyes` (dark, clear, far) decide what it sees; "the player sees it" (`in_view`) and "it sees the player" (`perceives`) are two questions; supersedes 0007's shared-view assumption | Accepted |
| [0042](0042-content-loads-in-one-phase.md) | Content loads in one phase, from one source | Accepted |
| [0043](0043-one-writer-per-component-with-an-invariant.md) | A component with an invariant has one writing module (`Health`: `health.rs`; `Position`: `command/movement.rs`; `Energy`: `time.rs`), enforced by an ast-grep rule each; other modules change a part through its own methods | Accepted |
| [0044](0044-the-gui-font.md) | The gui font is JuliaMono | Accepted |
| [0045](0045-the-meter-and-the-rating.md) | The spark meter is deterministic luck; the rating is where difficulty is read | Accepted |
| [0046](0046-game-crates-and-layers.md) | `game` is split by kind into layered crates, each with a line budget | Accepted |
| [0047](0047-part-access-and-mutation.md) | Parts are read through typed reads (`part`, `entity`) and written through `Resolve` by their owner (`scripts/owners.tsv`); iteration in `SpawnSeq` order; code-built part sets are bundles; a missing capability is a block | Accepted |
| [0048](0048-floor-entry-is-a-queued-command.md) | Floor entry is a queued kernel command (`EnterFloor`) that appliers push; no `Resolve` method builds a floor, `core-api.txt` is unchanged; `ViaVerb` has no Do | Accepted |

## Template

```markdown
---
title: NNNN-kebab-title
type: adr
status: proposed | accepted | superseded
superseded_by: "NNNN"           (only when superseded)
supersedes: "NNNN"              (only when it replaces one)
---

# NNNN — Title

Date: YYYY-MM-DD

## Context
What forced a decision.

## Decision
- [decision] **Name.** What we're doing, one decision per line.
- [why] Why this over the alternative (only where Context or the line gave a reason).

## Consequences
What this makes easier, what it makes harder, what we'd revisit and when.

## Relations
- part_of [[Decisions]]
- supersedes [[NNNN-kebab-title]]      (mirrors the frontmatter)
- builds_on [[NNNN-kebab-title]]       (each ADR it says it builds on or depends on)
- relates_to [[plan or ADR]]           (each other ADR or plan it names)
```

The Decision lines are basic-memory observations: each `- [decision]` / `- [why]` line is indexed
as its own fact, so `bm_search` with `items: ["observation"]` answers from the line itself. A
`[why]` sits right under the decision it justifies and is moved out of Context, not copied. When a
later ADR replaces a decision, its line gets `@effective[START,END)` after the category (this
ADR's date, the replacing one's). Write each line as one unwrapped line (a hit shows only the first), and make a `[why]` name what
it justifies, since it is read without its note. Never end such a line with `)`: basic-memory takes a trailing
parenthetical as a separate context field. `docs/schemas/adr.md` requires a `[decision]` line in
every ADR (`type: adr`); `scripts/check.sh` (step `decisions`) validates it.

`## Relations` is for basic-memory: `bm_context` walks these links, both ways. Every target is a
note's `title` (an ADR's is its file name without `.md`); `scripts/links.sh`, run by
`scripts/check.sh`, rejects a link to a note that doesn't exist.
