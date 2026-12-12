---
title: notices
permalink: roguelike/plans/notices
type: plan
status: open
open_slices: 3
---

# Plan: notices (an idea forming and the first sign, shown in a box)

Summary: When an idea forms or the first sign comes into view, a framed box like the one-armed man's speech opens over the map once the floor is calm, the idea's thought over the visitor and the sign's look over its tile, and a key puts it away; the log and the Styles tab keep everything as today.

Read first: `docs/plans/first-scene.md` (Decisions; slice 3), ADR 0039 (a scene is presentation),
ADR 0022 (the effects stream), ADR 0018 (discovery), `docs/plans/growth-felt.md` (Decisions: the
thoughts), `docs/gdd.md` (Signs and understanding; Discovery; The first dive), `docs/bible.md`
(How story reaches the player: Found, not delivered), `docs/look.md` (rules 5 and 10),
`front/CLAUDE.md`, `gui/CLAUDE.md`.

## Goal

The owner (2026-12-12): "Ideas and signs are often missed, they should be more visible. Maybe
similar to how the dialog was created for the one-armed man?"

Today an idea that forms says nothing at all: it appears under Ideas in the Styles tab, and
the player finds it only by opening the tab. The first sign (the blue flame) gets one quiet hint
line ("What does not fit the place is worth a closer look.") in a log that is busy with the
floor, and nothing points at the flame. After this plan, the first time an idea forms, or the
first sign comes into view, a **notice** opens: a framed box drawn as the scene's boxes are, its
words typed out, pointing at what it is about. An idea's box stands over the visitor and holds
its thought in their own words; the sign's stands over the flame and holds what the Look box
would say of it. A key puts it away and play goes on. Nothing in the game's state changes.

## Decisions

- [decision] **Owner's ruling needed: a notice stops play.** **[Claude]** It opens a mode that takes the next key and passes none to the game, as the scene does. This amends "found, not delivered" a second time (bible; GDD Discovery's "never a window"; `growth-felt`'s "none of them a window" stays for a skill's rise). Why: a box that does not stop play is drawn over a map the player is moving on, and the first key that ends it would also be a step; the finding is that the quiet marks are missed, so a quieter mark does not answer it. The alternative, if the owner refuses: the same box without a mode, left on the map until the player's next turn ends, every key reaching the game. No slice is dispatched until this line loses its **[Claude]**.
- [decision] **A notice waits for calm.** One is queued when its cause happens and opens only when no hostile is in view (`game::intents` is empty) and no effects are still playing; queued notices open one after another, a key apiece. Why: ideas form during uses with stakes, mid-fight, where a box over the map would cost the player a blow; read after the fight, it is found when it can be thought about (the same reasoning as `growth-felt`'s "risen" row).
- [decision] **What makes a notice, and only these:**
  - *An idea forms:* a name in `game::ideas` that was not there after the last turn, whether a discovery's or a style's near-invention. A thought that moves on to the next missing requirement is not a new idea and opens nothing.
  - *The first sign comes into view:* where `hint::sight` fires `Trigger::FirstSign`, so once per lineage, as the hint.
- [decision] **A notice is presentation** (ADR 0039 extended, not a new ADR's worth of new idea): no entity, command, turn or save; the state after dismissing equals the state of a game that never showed it. Loading never opens one: the ideas a session starts with are its baseline.
- [decision] **Who knows what.** `game` pushes `Fx::Sign { at }` (the sign's tile) beside the hint, because only `game` knows a sign was seen; an idea is a view `front` can diff, so `game` gets nothing for it. `front` owns the queue, the ideas baseline and `Mode::Notice`; `gui` owns typing, fades and placement, on its clock (ADR 0022).
- [decision] **What a box says.** Words go into `docs/words.md` under a `notices` table and stay `[Claude]` until the owner reads them.
  - *Idea:* a title row `An idea: {name}` (the name as the Styles tab shows it), then the thought in quotes (`growth-felt`: the frontend quotes it). With no thought (one read of, or an invention without one), the Styles tab's row text instead ("Poise 2 + 1 more"). Drawn as a `Say` over the visitor, tail pointing at them: the words are theirs.
  - *Sign:* the thing's name as its title, then its `Note`, exactly as the Look box words them (the same function builds both, so they never drift). Drawn over the sign's tile with a tail, kept on screen. The hint line stays in the log, unchanged.
- [decision] **Keys.** A key while the words type finishes them; the next dismisses, Esc dismisses at once. Every key is consumed. Auto-explore and travel stop when a notice opens, as they stop for a sleeper.
- [decision] **The Styles tab marks a new idea** as it marks a risen skill: drawn bright with a quiet "  new" until the tab has been shown once. Why: a notice dismissed in haste is found again where ideas live.
- [decision] **A notice** is a glossary term (written with this plan).

## Slices

Each slice ends with `scripts/check.sh --changed` green and a commit, and is marked done here first.

### 1. The notice's flow — open (design)

Needs: none

If the first Decision still carries its **[Claude]**, stop and report: the owner has not ruled.

- `game`: add `Fx::Sign { at: (i32, i32) }` (doc: the first sign came into view at `at`; look
  only). Make `vault::sign_in_view` return the seen thing's tile (`Option<(i32, i32)>`, renamed
  `sign_seen`), and push the effect in `hint::sight` where `FirstSign` fires, through the same
  path other effects take (`fx::at` or its sibling for a tile). Every `match` on `Fx` that does
  not have a `_` arm gains one (`rust_lsp_references` on `Fx`).
- `front`: a `notice` module (`front/src/session/notice.rs`): `pub enum Notice { Idea(IdeaView),
  Sign { at, title, note } }`, `Session` fields `notices: VecDeque<Notice>` and
  `ideas_seen: BTreeSet<String>` (seeded from `game::ideas` wherever the `Session` is built,
  new game or load). After each turn (where `take_fx` hands effects on, or where a turn ends in
  `handle`, whichever sees every turn) queue each new idea; turn `Fx::Sign` into a `Notice::Sign`
  with the Look box's title and note for that tile (find the function the Look box calls).
- `Mode::Notice(Notice)` and front's `NoticeInput { Finish, Dismiss }` beside `SceneInput`;
  `Session` opens the next notice from `Play` when calm (no intents, no pending effects; find
  how the gui tells front its effects are done, or add `Session::calm()` the gui calls when its
  fx queue is empty). Stop `auto_step` runs when one opens. Prompts: `Prompt` variants for
  dismiss.
- The `grown`-style `new_ideas` set for the Styles tab (decision above), cleared as `grown` is.
- Match arms this breaks, to fix: every `match` on `Mode` in `front` and `gui`
  (`rust_lsp_references` on `Mode::Scene` lists them), `gui/src/input.rs`'s mode mapping
  (`map_scene` is the model: any key → `Dismiss`, Esc → `Dismiss`).
- Extend ADR 0039 with a "Notices" section (the decisions above that touch architecture) and
  note it in `docs/decisions/README.md`'s line for 0039.
- Amend the bible's "Found, not delivered", GDD Discovery and Signs and understanding with the
  owner's ruling, citing this plan.
- Tests, driving a `Session` on `fixtures/data/`: a skill gain that brings an idea to half its
  requirements queues one `Notice::Idea`, opened on the next calm turn and not while a hostile
  is in view; a key dismisses it and the save bytes equal a session that never queued it; a
  loaded save with ideas queues none; a thought moving to the next requirement queues none;
  the first sign in view queues one `Notice::Sign` with the Look box's words, once per lineage;
  auto-explore stops when one opens; the Styles tab marks the new idea once.

Done when: the tests above pass, the ADR and docs are amended, `scripts/check.sh --changed` is
green, the slice is marked done and committed.

### 2. Drawing a notice — open (development)

Needs: 1

- Read `docs/look.md` first; it is law here.
- Move `typed_box`, `sized` and the `Say` placement-with-tail out of `gui/src/scene.rs` into a
  shared `gui/src/speech.rs` (`fn said(ui, map, layout, over: (i32, i32) screen tile, rows,
  typed)`), and make the scene call it; the scene's shots must not move (`--check`).
- Draw `Mode::Notice` in `gui/src/modes.rs`: a `Notice::Idea` over the player's tile, a
  `Notice::Sign` over its tile, both with the title row drawn bright (`theme`'s bright, as a
  box's name) and the body plain, typed at `scene::LETTER`; a key while typing finishes, the next
  sends `Dismiss`. Motion off: no typing. A click dismisses, as in the scene.
- Tell front it is calm when the fx queue has drained (slice 1's `Session::calm`, or however
  slice 1 settled it).
- Help lists the notice's keys; README Controls gains it.
- Shots (`scripts/shots.sh`): an idea's notice and the sign's, cropped to the box and its tile.
  `--check`, then commit the `--update`d references.

Done when: the shots are committed and look right to a Haiku look, `scripts/check.sh` (whole:
last slice) is green, the plan is marked done and committed.

### 3. Words — open (mechanical)

Needs: 1
Scout: `rg -n '^## ' docs/words.md`; `cargo rq show BlueFlame`; `rg -n 'Footwork' data/thoughts.ron`

- Add `## notices: boxes` to `docs/words.md`: the title row for an idea, a filled-in idea box
  (Footwork with its Dodge thought), the sign's box (the blue flame's name and `Note`), and the
  prompt words, each marked `[Claude]`.

Done when: `scripts/check.sh --changed` (docs) is green, the slice is marked done and committed.

## Out of scope

- Signs beyond the first: recording signs, the journal's signs, understanding (`understandings`).
  When signs exist as a system, each one seen should open a notice through `Fx::Sign`.
- A notice for a skill's rise, an inspiration (a discovery made), a style's lesson, a hint: they
  keep `growth-felt`'s marks.
- Sound for a notice (`sound`: a cue can be added later to `gui/assets/sounds.ron`).
- A `term` frontend's notice.
- Rewriting thoughts or the flame's note: the drafts are the owner's to correct.

## Connections

Exempt: extends `growth-felt` and `first-hour` (how an idea and the first sign are shown);
builds no system. Its mechanisms: `discovery::ideas` diffed by `front`'s notice queue;
`Fx::Sign`, pushed in `hint::sight`.

## Relations

- part_of [[Plans]]
- builds_on [[first-scene]]
- builds_on [[0039-a-scene-is-presentation]]
- builds_on [[0022-effects-stream]]
- builds_on [[0018-discovery]]
- builds_on [[growth-felt]]
- builds_on [[gdd]]
- builds_on [[bible]]
- builds_on [[look]]
- relates_to [[first-hour]]
- relates_to [[glossary]]
