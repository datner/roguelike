---
title: darkness
permalink: roguelike/plans/darkness
type: plan
status: open
open_slices: 2
---

# Plan: darkness

Summary: Sight is light and line: a creature sees what is lit and in line, or what is near in the dark by its own eyes; the dark is very dark, a light is a trade (you see and are seen), a creature glimpses a light from beyond where it can tell who carries it and reacts by its kind, and a held light can be doused and lit.

Read first: `docs/gdd.md` (Terrain: Darkness; Look and feel: "Light grants vision", "Light is the actor"), `docs/look.md` (rules 4 and 6), ADR 0007 (FOV and AI sight), ADR 0015 (sides: creature-to-creature sight), `docs/plans/fixed-lights.md` (Decisions: sources and `lit_tiles`), `docs/plans/dungeon-identity.md` (`Unwatched`), `game/src/fov.rs`, `game/src/ai/sight.rs`, `game/src/light.rs`.

## Goal

The GDD's last unbuilt fight piece: "A light is a trade: you see, and you are seen", and "Light grants vision. Light sources are seen; creatures can see your light, to an artificially limited degree that enriches play and never draws a swarm to the player; with no torch you spot a torch-bearer one-sidedly while you stand in the dark."

Today sight is a radius: the player sees 8 tiles (11 with a torch) whether lit or not, and a creature sees the player exactly when the player sees it (ADR 0007). After this plan:

- What anyone sees is what is in line and either lit or near. Each creature's eyes say how far it sees in the dark, from 1–2 tiles (a visitor) to 8 or more (a beast that lives there) (the owner, 2026-12-13). Any light in line is seen from far off: a sconce down the hall, a scout's torch.
- The dark is very dark (the owner, 2026-12-13): with the torch out, the visitor sees the tile beside them and whatever is lit.
- Carrying a light shows you. A creature makes you out as far as it can tell who carries a light; farther off it **glimpses** only a light, and what it does then is its kind's: come to look, keep away, or pay no heed. Context changes it: goblins whose kin carry lights on the floor take a far light for a scout's, and react only once they can tell it is not one (the owner, 2026-12-13).
- The held light can be doused and lit again, a turn each (the owner, 2026-12-13).

## Decisions

- [decision] **Sight is line and light.** One symmetric line-of-sight set is computed per player turn from the player, out to `fov::FAR` (20, `[Claude] draft`), smoke and walls blocking as today: `Memory.los`. One lit set is computed with it: every tile any light source reaches (`light::sources` and `light::lit_tiles`, the `fixed-lights` split, unchanged), `Memory.lit`. Both are saved with `Memory`; `SAVE_VERSION` is bumped.
- [why] One line set from the player answers "is there a line" both ways (Ford's FOV is symmetric), so the per-turn cost stays one FOV plus the lights, never one per actor. A creature farther than `FAR` from the player sees nothing of them; no creature's eyes reach past `FAR` (checked at load).
- [decision] **Eyes** (blueprint part, `Eyes { dark: i32, clear: i32, far: i32 }`), on `Creature.ron` so every creature has them; a blueprint overrides. `dark`: how far it sees an unlit tile. `clear`: how far it makes out a lit creature (tells who it is). `far`: how far it sees a light at all (`clear ≤ far ≤ FAR`). Distances are Euclidean as the FOV's radius (`dx² + dy² ≤ r²`). Numbers, all `[Claude] draft`: `Creature` dark 4, clear 11, far 16; `Player` dark 1 (the owner: very dark), far 20; `Goblin` dark 6; `Rat` and `CaveApe` (beasts) dark 8; dolls inherit. `clear` 11 keeps today's range at which a torch-bearer is noticed (the torch's radius), so the bench moves by the dark alone.
- [decision] **What the player sees** (`Memory.visible`, its meaning unchanged: "the player sees this tile now"): a tile in `los` that is within the player's `dark`, or lit and within `far`. The held light no longer widens a radius (`fov::sight_radius` goes): it lights tiles, and lit tiles are seen. Everything that reads `visible` (intents, explore, lore, the first sign, remembered items, drawing) keeps reading it.
- [decision] **What a creature sees of another** (`ai::sight`, the one place): `actor` at `me` perceives `other` at `at` iff `at` is in line of `me`, and `at` is within the actor's `dark`, or `at` is lit and within its `clear`. In line: for the player, `me` is in `los`; for two creatures, both are in `los` and the straight line between them is transparent (ADR 0015's approximation, its `shown` read from `los` instead of `visible`: creatures out of the player's line never fight each other). Tall grass hides as today.
- [why] `can_see_player` stops reading `visible`: a goblin in the dark sees a player who cannot see it, and a player in the dark sees a torch-bearing scout who cannot see them. That is the trade the GDD names, and it is ADR 0007's assumption ("lighting is uniform") broken on purpose. ADR 0041 records it.
- [decision] **`Unwatched` keeps reading "in the player's view"** (`visible`): a mourner in the dark is unwatched and closes. That is its rule working, not an exception.
- [decision] **A glimpse** is a light a creature sees but cannot make out: a lit tile in line, within its `far`, holding a creature (or a held light's bearer) that it does not perceive. Only an awake hostile that has no quarry glimpses. Its kind's `Glimpse` part (blueprint) says what it does: `Approach` (goes to look: walks to the lit tile by the quarry walk, as a lure does, with no alarm, no shout and no wake), `Avoid` (steps away from it while it is in sight), or `Ignore` (nothing; the default when a creature has no `Glimpse`). `Glimpse { react, kin_lights: bool }`: with `kin_lights`, while any creature of its side on the floor holds a lit light, the glimpse is ignored. Once the creature makes the bearer out (within `clear`), it perceives them as any enemy, and the kin rule no longer applies.
- [why] Nothing wakes by light and nothing shouts at a light, so a torch draws the awake and curious, one by one, never the floor: "never draws a swarm". At most `GLIMPSE_AT_ONCE` (2, `[Claude] draft`) creatures go to a glimpse at a time, the nearest by path (ties on `SpawnSeq`); the rest keep to what they were doing. Goblins (`Approach`, `kin_lights: true`) are the owner's war-camp case: a light walking far off is their scout's until it is close enough to be seen not to be.
- [decision] **Douse and light.** `InputEvent::Light` (key `L`, "douse or light your light") toggles the held light: a `Doused` marker on the light item (saved component). A doused light lights nothing (`fov::held_light` and `light::sources` skip it) and is drawn as itself unlit. A turn each (`Speed`'s one action, `[Claude] draft`). Unequipping, dropping or throwing a doused light keeps it doused; picking up a lit one from the floor keeps it lit. Creatures never douse (a follow-up).
- [decision] **The dark is drawn black; the near dark is dim.** A tile in `visible` but not lit (seen by dark sight) is drawn as remembered ground is (the palette's `remember`), creatures and items on it drawn in their colour at the remembered dim. A lit tile is drawn as today. Rule 4 of `docs/look.md` holds: no ambient fill, the far dark stays black. Today's "beyond the pool looks remembered" rule becomes this rule.
- [decision] **Glossary words** (written with this plan): **line** (in line: the line-of-sight set, `Memory.los`), **lit** (`Memory.lit`), **eyes** (`Eyes`), **dark sight** (`Eyes.dark`), **glimpse**.
- [decision] **No phase leans the light yet.** `phases` may later lean how much of the Castle is lit (`dungeon-identity`'s note); here the Castle's halls go dark by data alone (slice 5).

## Slices

Each slice ends with `scripts/check.sh --changed` green and a commit, and is marked done here first.

### 1. Line and light — done (design)

Needs: none

- As built: `Eyes::default()` is 8/11/16 (sight as before darkness) for hand-built test worlds; every data creature has its own. `ai::in_view` (the player sees it) is split from `can_see_player` (now test-only); log lines and `Unwatched` read `in_view`. The bench arena is lit everywhere (`GameState.lit_everywhere`, not saved) so duels measure the fight. `testkit::see_everything` also fills `los` and `lit`; `see_nothing`/`hide` clear the line. Camp is lit everywhere (above ground, by the fire): a torchless origin could not find the Castle's stairs in a dark camp.
- The Duelist's off hand stays empty, so in the dark its bot barely played (`cargo balance`: keypresses a floor 32 → 5). The owner (2026-12-13): for now a talisman of light on the neck (`TalismanOfLight`: a `Neck` body part, last on `Humanoid`; a `Steady` light, white, radius 8, [Claude] draft), a belt-hung light later. With it: keypresses a floor 43, runs reaching floor 3 25%. `Steady` is a light part: no flicker, sway or embers, and the player's keeps its own colour, not the phase's.
- `game/src/entity.rs`: `Eyes { dark, clear, far }` (doc: Decisions), registered as every blueprint part is; `Creature.ron` gets `Eyes(dark: 4, clear: 11, far: 16)`, `Player.ron`, `Goblin.ron`, `Rat.ron`, `CaveApe.ron` their overrides, each `// [Claude] draft`. A load check refuses `clear > far` or `far > fov::FAR`.
- `game/src/state/mod.rs`: `Memory` gains `los: Grid<bool>` and `lit: Grid<bool>` (saved as `visible` is); `Memory::unseen` fills them false; bump `SAVE_VERSION`.
- `game/src/fov.rs`: `pub const FAR: i32 = 20`; `update` computes `los` (`scan` with `FAR` and the smoke cover), `lit` (every source's `lit_tiles`), then `visible` (Decisions). `sight_radius` goes; its readers read `visible` or `Eyes`. `Sight` gains `los` and `lit`.
- `game/src/ai/sight.rs`: `can_see_player` and `perceives` by Decisions, reading the actor's `Eyes` (a creature without one, as in a test world: `Eyes::default()` = the `Creature` numbers). Rewrite their doc comments.
- ADR 0041 "Sight is line and light" (supersedes ADR 0007's "AI sight is an assumption" decision; 0007 keeps the algorithm and marks that line superseded); `docs/decisions/README.md` row.
- `docs/gdd.md`: the Darkness row and "Light grants vision" get a **Now:** for what this slice built.
- Tests (`game`, `testkit::data()`, no pinned numbers: read `Eyes` from the blueprint): a goblin in the dark within its `dark` sees an unlit player who does not see it; a player in the dark sees a torch-bearing goblin beyond the player's `dark` that does not see them; a lit player is seen by a creature within its `clear` and not beyond it; a creature outside `los` never sees the player; a doorway shut between them blocks all of it; two creatures in `los`, both unlit and within each other's `dark`, perceive each other; the player with no light sees only their `dark` plus lit tiles; a save round-trips `los` and `lit`. Existing sight tests that pinned "in view ⇔ seen" are rewritten to the new rule.

Done when: the tests above pass, the ADR and GDD are written, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 2. Glimpses — done (development)

Needs: 1
Task: T41

- `Glimpse { react: Reaction, kin_lights: bool }`, `enum Reaction { Approach, Avoid, Ignore }` (blueprint part). `Goblin.ron`: `Glimpse(react: Approach, kin_lights: true)`; `Rat.ron`: `Avoid`; `CaveApe.ron`: `Ignore`. All `[Claude] draft`.
- In `ai`: an awake hostile with no quarry that glimpses (Decisions) and is among the `GLIMPSE_AT_ONCE` nearest gets a `Plan` toward or away from the light; `Approach` reuses the quarry walk to the glimpsed tile without `alarm`. Its intent text says so ("goes to look at a light" / "keeps from the light", `[Claude]`).
- Tests: a goblin beyond `clear` and within `far` of a lit player walks toward them and wakes no sleeper; with a lit goblin scout of its side on the floor it does not; within `clear` it perceives the player as an enemy whatever its kin carry; a rat keeps away; at most `GLIMPSE_AT_ONCE` go.

Done when: the tests pass, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 3. Douse and light — done (design)

Needs: 1
Task: T42

- `Doused` marker, a `verbs::Douse` action toggling it on the held light, `PlayerAction`/`InputEvent::Light`, key `L` in `gui/src/input.rs`'s `GAME` binds, a log line (`[Claude]`: "You douse the torch." / "You light the torch."). `held_light` and `light::sources` skip a doused light. A slice that adds an `InputEvent` crosses crates: fix every `match` on it (`rust_lsp_references`).
- README Controls; help screen text comes from the binds.
- Tests: douse then the player's `visible` holds only their `dark` plus other lights; light again restores it; each costs one action; a doused torch dropped lights nothing.

Done when: the tests pass, README is updated, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 4. Drawing the dark — open (development)

Needs: 1
Task: T43

- `light::render_layers`: a tile in `visible` and not `lit` drawn by the palette's `remember`, its creature and item too (Decisions); the held-light "beyond the pool" rule replaced by it. `docs/look.md` gets the rule.
- `scripts/shots.sh --check`; `--update` the shots that move and a new `dark` shot (the player doused beside a lit goblin scout down a corridor).

Done when: `scripts/shots.sh --check` passes with the updated references committed, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 5. Dark halls and the numbers — open (development)

Needs: 2, 3, 4
Task: T44

- The Castle's `fixtures` thinned so some halls are dark (`[Claude] draft` counts); the Caves keep their fires.
- The floor bot keeps its light lit (no change, a check); `cargo balance`; commit `bench/report.*`; report which numbers moved and whether any `Eyes`/`Glimpse` draft needs the owner.
- `docs/gdd.md` **Now:** lines final; `docs/roadmap.md` marks `darkness` built.

Done when: `cargo balance` ran and its report is committed, `scripts/check.sh --changed` is green, the plan is marked done and committed.

## Out of scope

- A light seen without its bearer by the *player* (a far torch shown as a light, not a goblin): the player sees what is lit as today. A follow-up if the owner wants it symmetric.
- Creatures dousing or lighting lights; lighting a fixture.
- Phases leaning light (`phases`); blindness; per-creature senses beyond sight (smell, hearing: `sleep`'s hearing is unchanged).
- Light fuel or a torch burning out.

## Connections

**Reads**
- ai: `ai::sight::can_see_player` and `perceives` read `Eyes`, `Memory.los` and `Memory.lit`; glimpses plan through `ai::plan`.
- encounters: fixtures placed by `Dungeon.fixtures` are the world's lights, read by `light::sources`.
- phases: `LightReach` grows the held light's radius in `light::sources`, so the lit set and so the player's view.
- combat: smoke (`laid::obscured`) blocks the line as it blocks the view.

**Read by**
- ai: every perception (`notice`, `sleep::stir`, `opportunity`, `movement`'s caught-in-the-doorway) goes through the new sight.
- combat: a free blow and a doorway opening read `perceives`, so the dark decides who gets them.
- vaults: `Unwatched` reads `visible`, so a mourner closes through the dark.
- lore: Beast lore is taught on sight (`visible`), so a creature in the dark is not sighted.

## Relations

- part_of [[Plans]]
- builds_on [[gdd]]
- builds_on [[look]]
- builds_on [[0007-fov-and-ai-sight]]
- builds_on [[0015-sides-and-summons]]
- builds_on [[fixed-lights]]
- builds_on [[dungeon-identity]]
- relates_to [[phases]]
- relates_to [[glossary]]
