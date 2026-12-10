---
permalink: roguelike/plans/slice-fanning
title: slice-fanning
type: plan
status: open
open_slices: 2
---

# Plan: more of a plan is written out, so more of it is dispatchable at once

Summary: A development slice that is only short of named sites and written-out code is turned into a mechanical one by a child before it is dispatched, every open slice says what it needs instead of being read in order, and `scripts/plans.sh --ready` names the slices that can be built right now.
Read first: `docs/plans/README.md` (Tiers, A slice), `docs/plans/opencode-harness.md` (Decisions), `docs/memory/Slices by tier.md`.

## Goal

Dispatching only mechanical slices to a cheap model saves almost nothing, because almost nothing
is mechanical. Counted over the 168 tagged slices in `docs/plans/` on 2026-12-05:

| Tier | Slices | Share |
| --- | --- | --- |
| `development` | 123 | 73% |
| `design` | 28 | 17% |
| `mechanical` | 17 | 10% |

The tier table already says what makes a slice mechanical — named sites, written-out code, named
tests, a `Done when:` a tool decides — and `docs/plans/README.md` already tells an author to make
as many slices mechanical as can be. The reason it does not happen is that the author is the main
session on Opus, so writing a slice out in full spends the very quota the dispatch is meant to
save. Two open slices show what that leaves:

- `bracket-follow-ups` 1 named its sites, its type change, its two test cases and its doc updates.
  It stayed `development` for one unenumerated site list, "set `Entity::DANGLING` where code builds
  a `Ctx` outside them", which is one `ast-grep` query, and one condition left unwritten.
- `finds` 9 asks for a property that fills "any gap it finds", then `cargo balance` and a word on
  what moved. Nothing can name those gaps in advance; it is development however it is written.

So the lever is not splitting a slice's tail off — the tier note already forbids a tail alone — but
paying someone other than Opus to write the body out. The second lever is that a plan's slices are
read in order because the roadmap says "in order", not because each one truly waits on the last: no
plan records which slice needs which, so nothing can fan out even where the files do not overlap.

The honest limit: fanning out costs the main session more, not less, because every child returns a
report and a diff to review and a transcript to audit. The saving comes from dispatching fewer,
fuller, cheaper briefs — not from running many children at once.

## Decisions

- [decision] **A development slice short only of sites and written-out code is specified out by a child, not by the main session.** A `spec` child runs the queries, enumerates the sites, writes the signatures, bodies by case and test names into the slice, and retags it `mechanical` with a `Sites:` line.
- [why] The author's effort is the only thing between most development slices and the mechanical tier, and that effort is queries and transcription, which is the cheapest kind of work to delegate.
- [decision] **The spec child proposes; the main session reviews the markdown diff before anything is dispatched.** It edits only the slice it was given, and never code.
- [why] A plan is the state of the project and the owner's artifact, so a child rewriting one has to be as reviewable as a code diff, and a wrong `Sites:` list would send Haiku confidently at the wrong files.
- [decision] **An open slice says what it needs: `Needs: 2, 5` or `Needs: none`, on its own line under the heading.** `scripts/plans.sh --lint` requires it of open slices and leaves done ones as history.
- [why] Order is recorded today only in the roadmap's prose, as a conservative default, so a dispatcher cannot tell a real dependency from a guess, and anything that could fan out does not.
- [decision] **`scripts/plans.sh --ready [NAME]` is what a dispatcher reads.** It prints each open slice whose `Needs:` are all done, with its tier and the model that tier dispatches to.
- [why] A dispatching session should spend one call on what to send next, not a read of the plan and a judgement about its order.
- [decision] **A design slice that exists only because wording, feel or a number is undecided is not a slice.** It is an open question for the owner, answered in the design conversation and written into `## Decisions`, leaving a development or mechanical slice behind.
- [why] Those 28 design slices are mostly the owner's taste, which Opus cannot settle alone anyway, and deferring taste into a slice spends the dearest model on a question it has to ask back.
- [decision] **One dispatch may carry several mechanical slices of the same plan when their sites do not overlap.** The brief lists them in order and the child commits each separately.
- [why] A child re-reads `CLAUDE.md`, the plan and its sites on every dispatch, so three small slices in one brief cost far less than three briefs, and no parallelism is needed to get it.
- [decision] **A writing child gets a worktree of its own, and the owner reversed the one-checkout rule for dispatches to allow it on 2026-12-05.** The main session keeps the main checkout; read-only children need no worktree.
- [why] Two children editing and committing in one checkout would collide, and the cost that argued against a worktree each is answered by cloning `target/` instead of copying or sharing it.
- [decision] **A worktree's `target/` is a clone of the main checkout's, never a shared `CARGO_TARGET_DIR`.** `/bin/cp -c -R`, or `cp --reflink=always -R` with the dev shell's coreutils.
- [why] An artifact's name carries no hash of its source, so two trees pointed at one directory overwrite each other's workspace crates and both rebuild every turn, while an APFS clone costs no disk and carries the crates.io tree that is identical across trees.

## Slices

### 1. A slice says what it needs — done (development)

Needs: none

- Add the `Needs:` line to the slice format in `docs/plans/README.md` (A slice): under the heading,
  before the bullets, either `Needs: none` or a comma-separated list of slice numbers of the same
  plan. Say that done slices keep their old form.
- Teach `scripts/plans.sh --lint` to reject an open slice with no `Needs:` line, and one naming a
  slice number the plan does not have. Keep the existing rejections for a missing tier and a
  missing `Done when:`.
- Add `scripts/plans.sh --ready [NAME]`: for each open slice whose `Needs:` are all `done`, print
  the plan, the slice number and title, its tier and the model the tier dispatches to, taken from
  the table in `docs/plans/opencode-harness.md`. With no `NAME`, every open plan.
- Make `--ready` say when a plan's every open slice is blocked, and on what.
- Tests: `plans.sh --lint` on a fixture plan missing `Needs:` fails; on one naming slice `99`
  fails; `--ready` on a plan whose slice 2 needs slice 1 lists only slice 1.

Done when: the named lint cases fail and `--ready` prints the expected slices, `scripts/check.sh
--changed` is green, and the slice is marked done and committed.

### 2. Every open slice gets its Needs — done (mechanical)

Needs: 1

Done: the `Needs:` lines were already in place when this slice ran; `--lint` was quiet and `--sync` changed nothing.

- For each of the 10 open slices in `docs/plans/`, add the `Needs:` line. The dependency is the one
  `docs/roadmap.md`'s `Next` section already records in prose for that plan; where it says "in
  order", each slice needs the one before it, and where it says "any time", `Needs: none`.
- The slices, from `scripts/plans.sh`: `finds` 9, `first-scene` 1, 2 and 3, `opencode-harness` 1 to
  7, `slice-fanning` 1 to 7. Take this plan's and `opencode-harness`'s from the `Needs:` lines they
  already carry.
- Run `scripts/plans.sh --lint` and `--sync` and commit what they rewrite.

Done when: `scripts/plans.sh --lint` is quiet, `scripts/plans.sh --ready` prints at least one slice
per open plan or says what blocks it, and the slice is marked done and committed.

### 3. The spec child — done (mechanical)

Needs: none

- Add `.opencode/agents/spec.md`: `name: spec`, `description: Turns one development slice of a plan
  into a mechanical one. Give it the plan name and the slice number.`, `mode: subagent`,
  `model: opencode/claude-sonnet-5-5`.
  Why: it runs the queries and writes code, which is the development tier's own work, so it gets
  that tier's model until `opencode-harness` slice 7 finds a cheaper one that holds.
- Its body, as steps: read the slice with `scripts/plans.sh NAME N` and the plan's `## Decisions`;
  replace every unenumerated site list with the sites, found by `ast-grep` or `scripts/item.sh` and
  named as `path:symbol`; write out each new type, signature and variant, and each body as its
  behaviour case by case; name each test by what it sets up and asserts; end with a `Done when:` a
  tool decides; add a `Sites:` line; retag the heading `(mechanical)`.
- Its limits, one per line: edit only that slice's lines in that plan file; change no code, no data
  and no other doc; make no commit; if a step needs a decision the plan has not made, leave the
  slice as it is, say which step and why, and report `blocked`.
- Add it to `.opencode/instructions.md`'s `## Dispatch` section with the one-line rule that a
  development slice is offered to `spec` before it is dispatched.

Done when: the agent file exists with the frontmatter and limits above, `.opencode/instructions.md`
names it, and the slice is marked done and committed.

### 4. One slice specified out, measured — open (design)

Needs: 3
Task: T3

Runs in the main session: it is a dispatch and a judgement.

- Send `bracket-follow-ups` 1 to `spec`. It is the measured case: sites and tests named already,
  held at development by one `Ctx`-construction site list and one unwritten condition.
  Why: a slice whose gap is already known is what tells whether the pass closes that kind of gap.
- Review the markdown diff. Reject it if a `Sites:` entry does not exist, if a written-out body
  decides something `## Decisions` does not, or if the `Done when:` still needs a reader's
  judgement.
- If it passes, dispatch the slice as mechanical to its tier's model and compare the child's
  tool-call count against the development-tier runs recorded in `docs/memory/OpenCode and T3 Code
  harness parity.md`.
- Then try the pass on three more open development slices of different plans, and count how many it
  converts. Record the count in this plan as an `## As built` line.
- If it converts fewer than half, say so there and keep `spec` for slices whose gap is a site list
  only.

Done when: the pass has run on four development slices, the count and the dispatch's call count are
recorded in this plan, and the slice is marked done and committed.

### 5. The tiering rules say decide, don't defer — done (mechanical)

Needs: none

- In `docs/plans/README.md`'s Tiers, after the "Write slices so that as many as can be are
  `mechanical`" paragraph, add the two rules from this plan's Decisions: a design slice that exists
  only because wording, feel or a number is undecided is an open question for the owner, answered
  in `## Decisions`; and one dispatch may carry several mechanical slices of the same plan whose
  sites do not overlap.
- Add the spec-out pass to the same place, in one sentence pointing at `.opencode/agents/spec.md`.
- In `docs/memory/Slices by tier.md`, add a `[rule]` line for the spec-out pass and a `[why]` line
  saying the author's effort, not the slice's nature, is what keeps most slices at development.
- Add `- relates_to [[slice-fanning]]` to that note and run `scripts/links.sh`.

Done when: `scripts/check.sh docs` is green, `bm_search` with `categories: ["rule"]` for the
spec-out pass returns the new line, and the slice is marked done and committed.

### 6. Fanning writing children — done (design)

Needs: 2

Runs in the main session.

- Never point two worktrees at one `CARGO_TARGET_DIR`.
  Why: an artifact's name carries no hash of its source, so each tree's build of `game`, `front`,
  `gui` and `bench` overwrites the other's and both rebuild on every turn; what is worth sharing is
  the crates.io tree, which is identical across trees, not the workspace's own crates.
- Seed each worktree's own `target/` — cargo's default, `$PWD/target` — by cloning the main
  checkout's: `/bin/cp -c -R target "$wt/target"`, or `cp --reflink=always -R` with the dev shell's
  coreutils. Measured on this machine: 300M cloned in 4ms and cost no disk, against 12G for the
  real directory and 75G free, so a plain copy per child is not affordable and a clone is free.
- Expect the clone to carry the dependency tree and not the workspace: `git worktree add` writes
  fresh mtimes, and cargo's fingerprints are mtime-based, so egui and wgpu are reused while the
  four workspace crates rebuild once per worktree.
- Measure the three: `scripts/check.sh --changed` in a seeded worktree, in an empty one, and in the
  main checkout. If the workspace rebuild dominates, set `RUSTC_WRAPPER=sccache` and
  `CARGO_INCREMENTAL=0` in the worktree's environment alone, so children compiling the same
  baseline hit one cache and the owner's incremental builds are untouched; add `sccache` to the
  dev shell if so.
- If the measurement holds up, add `scripts/fan.sh NAME`: a worktree per child from
  `tools.opencode.worktree_create`, `direnv allow` in it, the seeded `target/`, and a line saying
  how to land it by rebase.
- Delete a child's worktree when its work lands, and say in `fan.sh` that a stale clone drifts from
  the main checkout as both build.
- Land children one at a time by rebase onto `main`, never a merge commit, and run the whole
  `scripts/check.sh` after the last.
- Record in this plan what fan-out paid, and what the review load was in main-session turns.

Done when: either the measurement and the fan-out are recorded here with the owner's chosen limit,
or the slice is closed with the measurement and the reason not to, and it is marked done and
committed.

### 7. The mix, counted again — open (mechanical)

Needs: 4, 5
Task: T4

- Re-run the count from this plan's Goal over `docs/plans/`:
  `rg --no-filename -o '— (open|done) \((mechanical|development|design)\)' -r '$1 $2' docs/plans/*.md | sort | uniq -c | sort -rn`.
- Add an `## As built` line to this plan with the new table beside the 123/28/17 of 2026-12-05, and
  the number of slices the spec-out pass retagged.
- If the mechanical share has not moved, say so in the same line and name which plans' slices
  resisted.

Done when: this plan holds both tables, and the slice is marked done and committed.

## As built

- **4** (in progress, 0 of 2 converted): the spec pass ran on `heat` 4 and `bot-bracket` 7 and both
  came back blocked with no diff. `heat` 4's gap is a missing decision (what criterion changes heat's
  numbers), not a site list, so it is not the kind `spec` closes. `bot-bracket` 7 needs the owner's
  recorded runs (none on this machine) and a tuning search only `cargo balance` against them settles;
  its page/report half could be its own slice once the runs exist. No other development slice is
  open, so the four-slice count waits. `spec` stays for slices whose gap is a site list only. The
  measured case this slice named, `bracket-follow-ups` 1, was already done.
- **6** (2026-12-05): measured in a fan worktree with `cargo test -p <crate> --no-run` after
  touching `game/src/lib.rs`. `game`: 31.9 s with an empty target, 26.8 s seeded, 5.7 s in the main
  checkout. `gui`: 44.2 s empty, 24.7 s seeded. `gui` with `RUSTC_WRAPPER=sccache
  CARGO_INCREMENTAL=0`: 23.7 s cold, 6.1 s warm. So seeding is worth about 20 s a build and
  sccache is what removes the workspace rebuild: `sccache` is in the dev shell, `scripts/fan.sh
  NAME` clones the target and prints the two exports, and `--land NAME` rebases and removes the
  worktree. A script cannot call `tools.opencode.worktree_create`, so fan.sh uses `git worktree`
  directly, beside the repo. The target was 44G, not the 12G this plan guessed; the clone shares
  blocks so a child costs what it writes. Limit: 4 concurrent children, what this session ran
  without trouble, and the owner may lower it. Review load: up to four children at once returned
  one short report each, and the main session spent its turns on briefs, audits and commits.

## Out of scope

- Rewriting done slices: they are history and keep their old form.
- A `Needs:` that crosses plans: the roadmap already orders plans against each other.
- Letting the spec child touch code, data or any doc but the one slice it was given.
- Changing what the tiers mean, or which model each dispatches to, which is
  `docs/plans/opencode-harness.md`'s question.

## Connections

Exempt: tooling for writing and dispatching plans; builds no game system.

## Relations

- part_of [[Plans]]
- relates_to [[opencode-harness]]
- relates_to [[Slices by tier]]
- relates_to [[agent-tooling]]
