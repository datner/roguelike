---
permalink: roguelike/plans/tsk-plans
title: tsk-plans
type: plan
status: open
open_slices: 5
---

# Plan: plans on the tsk board

Summary: Every open slice of a plan is a task on the owner's tsk board, on the plan's thread, waiting on the tasks of the slices it needs; the plan names its task with a `Task:` line, a dispatch starts it, the slice agent hands it back for review through tsk, and `scripts/plans.sh --drift` says where the plan and the board disagree.
Read first: `docs/plans/README.md` (Format, A slice, Tiers), `scripts/plans.sh` (`slice_rows`, `lacks`, `ready_plan`), `tsk guide`, `tsk help add`, `tsk help edit`.

## Goal

The owner keeps their work on the tsk board, but plans live only in `docs/plans/`: the board can't show
what is being built, what waits on what, or what needs the owner. This plan maps the plan schema
onto the board so a plan's open slices can be seen, reviewed and approved there, while the plan file
stays the place an agent reads its procedure from.

## Decisions

- [decision] The plan file is the truth for a slice's content (title, steps, `Needs`, tier); the board is the truth for its working state (`open`, `started`, `blocked`, `review`, `done`). Neither copies the other's half.
- [decision] A plan is a tsk thread named by its file stem (`fights-2`); every task is in the project of the main checkout, found with `git rev-parse --path-format=absolute --git-common-dir`, never the current directory. Why: slice agents run in worktrees, whose root tsk would take for another project.
- [decision] An open slice is one task titled `<n>. <title>` (the heading without `### ` and the status). Its notes are two lines, `Plan: docs/plans/<stem>.md, slice <n> (scripts/plans.sh <stem> <n>)` and `Tier: <tier>`, written once when the task is made; sync never rewrites notes, since tsk treats them as the owner's.
- [decision] A slice names its task on a `Task: T<n>` line, right after its `Needs:` line, written by `scripts/plans.sh --board`, never by hand. A done slice keeps its `Task:` line as history.
- [decision] `Needs: 2, 5` becomes `tsk edit T<n> --after T<a> --after T<b>`, naming the tasks of the needed slices that are still open; a needed slice that is done, or has no task, is left out (tsk refuses a done task in `--after`).
- [decision] Sync never sets a status. Tasks are made `open`; the main session sets `started` when it dispatches, the slice agent sets `review` or `blocked`, and only the owner sets `done`. Why: tsk's rule is that the human status is the user's, and a `ready` task tsk auto-starts when the tasks it runs after are done.
- [decision] Only open slices go on the board; a plan with no open slice is not imported. Why: hundreds of done slices would bury the board in history.
- [decision] Slice bullets are not tsk steps, and `Done when:` is not a step either: it becomes the slice agent's review checks (`--check`). Why: tsk steps are the owner's order of work, and the glossary already calls a slice's bullet a step.
- [decision] A slice's heading `— done` and its task's `review` together are the normal state after a commit: the plan records what was built, the board waits on the owner's approval. `--drift` reports it as "awaiting approval", not as an error.
- [decision] `check.sh` never calls tsk: the board is the owner's machine state and absent in `nix flake check`. `--lint` checks only the `Task:` line's form; `--board` and `--drift` run by hand, and their `--test` runs against a scratch store.
- [decision] v1 does not dispatch through `tsk dispatch`: the `subagent` flow with its per-tier models stays, and tasks stay unassigned. Why: `tsk dispatch` makes its own worktree and prompt and launches one fixed command per profile, with no per-tier model.
- [decision] `scripts/plans.sh` passes `--state-dir "$PLANS_TSK_STATE_DIR"` to every tsk call when that variable is set, and reads plans from `${PLANS_DIR:-docs/plans}`. Why: the tests must never touch the owner's board or plans.

## Slices

### 1. The `Task:` line in the format and the lint — done (mechanical)

Needs: none
Scout: `rg -n 'read -r num st tier title needs' scripts/plans.sh`, `rg -n 'printf .%s\\t%s' scripts/plans.sh`

All in `scripts/plans.sh` and `scripts/fixtures/plans/`.

- Set `dir=${PLANS_DIR:-docs/plans}` (line 17).
- In `slice_rows`, add a sixth field, the task (`-` if none): a `task=""` local, reset with `needs=""` on each slice heading, set by a new case arm `'Task:'*)` when `num` is set and `task` is empty: `task=${line#Task:}; task=${task//[[:space:]]/}`; `flush` prints `"${task:--}"` as the sixth field. Update the comment above it.
- Change both `read -r num st tier title needs` (in `needs_lacks` and `ready_plan`) to `read -r num st tier title needs task`.
- In `needs_lacks`, before the `[[ $st == open ]]` skip, report a malformed task for any slice: if `$task != -` and not `^T[0-9]+$`: `echo "$plan: slice $num: '$task' in its Task is not 'T<number>'"`; and keep a `seen` string of `$task` values, reporting a repeat as `echo "$plan: slice $num names $task, which slice <earlier> already names"`.
- In `lint`, after the per-plan loop and before the final return, report a task named by two plans: collect `name<TAB>task` from `slice_rows` of every plan, and for each task named by more than one plan `echo "$task is named by plans: <a>, <b>"`.
- In `ready_plan`, print the task after the model when there is one: set `[[ $task != - ]] || task=""` after the read, and end the ready `printf` with `%s` fed `"${task:+ $task}"`, so a row reads `heat 4. Bench and the numbers [development -> …] T12`, and stays as now when the slice has none.
- Add fixtures: `pass-task.md` (one done slice with `Task: T3`, one open slice with `Needs: none` then `Task: T4`) and `fail-task-form.md` (an open slice with `Task: 12`). In `lint --test`, assert `fail-task-form.md` fails with `"in its Task is not 'T<number>'"`, the same way as the Needs fixtures.

Done when: `scripts/plans.sh --lint --test` and `scripts/plans.sh --lint` pass, `scripts/plans.sh --ready` prints the same lines as before this slice, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 2. `--board`: open slices onto the board — open (development)

Needs: 1

- Add `scripts/plans.sh --board [NAME]` (and its line in the usage header): for NAME, or every plan with an open slice, put each open slice without a `Task:` line on the board, write its `Task:` line, then set every open slice's `--after` and title. Decisions say the title, notes, thread, project and what `--after` names.
- If `tsk --version` fails, print `tsk not found` and exit 1 before touching anything.
- Make the tasks of one plan with one `tsk add --file -` call: build the JSON array with `jq -n`, never by string pasting (titles carry quotes and backticks); read `created[]` and `existing[]` by their `i` to get each slice's number; a `failed[]` entry prints `<plan> <n>: <code> <error>` and the run exits 1 after finishing the rest.
- Write each `Task: T<n>` line on the line after the slice's `Needs:` line, rewriting the file through a temp file as `sync` does; never touch other lines.
- Then, for each open slice with a task, run `tsk edit T<n> --title "<n>. <title>"` and either `--after` for each needed open slice with a task or `--clear-after`, in one `tsk edit` call. Both are safe to repeat.
- Print one line per task made (`<plan> <n>. <title> -> T<n>`) and nothing else, so a second run on an unchanged plan prints nothing.
- Add `scripts/plans.sh --board --test`: copy `scripts/fixtures/plans/pass-needs.md` to a `mktemp -d` plans dir, run `--board` with `PLANS_DIR` and `PLANS_TSK_STATE_DIR` set to scratch dirs, and assert: both slices got a `Task:` line; the second task's `after` (from `tsk list T<n> --json`) names the first; a second run prints nothing and changes no file. It is not added to `check.sh` (Decisions).

Done when: `scripts/plans.sh --board --test` passes, `scripts/plans.sh --lint --test` passes, `scripts/check.sh --changed` is green, the owner's board is untouched (`tsk list --all --json | jq length` the same before and after), the slice is marked done and committed.

### 3. `--drift`: where the plan and the board disagree — open (development)

Needs: 2

- Add `scripts/plans.sh --drift [NAME]` (and its usage line), read-only: for every slice with a `Task:` line, read `tsk list T<n> --json` and print one line per disagreement, prefixed `<plan> <n>. <title> (T<n>)`:
  - heading done, task `review`: `awaiting approval`;
  - heading done, task neither `review` nor `done`: `done in the plan, <status> on the board`;
  - heading open, task `done`: `done on the board, open in the plan`;
  - title differs from `<n>. <title>`: `title differs, run --board`;
  - `tsk list` exits 2 (no such task): `not on the board`.
- Also print `<plan> <n>. <title>: no task, run --board` for each open slice without a `Task:` line, in plans that have at least one `Task:` line (a plan never imported says nothing).
- Exit 0 whatever it finds; exit 1 only when `tsk` is missing.
- Extend `--board --test`: after the board run, mark the first fixture slice's heading done in the scratch copy and set its task `review` with `tsk status … review` against the scratch store; assert `--drift` prints `awaiting approval` for it and nothing for the second.

Done when: `scripts/plans.sh --board --test` passes, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 4. The lifecycle in the docs and the agents — open (mechanical)

Needs: 1
Scout: `rg -n 'Reading them|^### Tiers|Needs: none' docs/plans/README.md`, `rg -n '^5\. |^7\. Report' .claude/agents/Slice.md`, `rg -n '^## Dispatch' .opencode/instructions.md`, `rg -n 'slice\*\* —' docs/glossary.md`

- `docs/plans/README.md`, Format: in the sketch's slice heading block, add `Task: T12   (written by scripts/plans.sh --board; never by hand)` after the `Needs:` line. In "A slice", after the `Needs:` bullet, add: "- An open slice on the board names its task on a `Task: T<n>` line right after `Needs:`, written by `scripts/plans.sh --board` (the `tsk-plans` plan). `--lint` checks its form and that no two slices name one task."
- `docs/plans/README.md`, Reading them: add a paragraph: "The board. `scripts/plans.sh --board [NAME]` puts each open slice on the owner's tsk board as a task on the plan's thread, waiting (`after`) on the tasks of the slices it needs, and writes its `Task:` line; run it when a plan is written or a slice is added, and commit the `Task:` lines with the plan. `scripts/plans.sh --drift [NAME]` lists where the plan and the board disagree. The plan holds what a slice is; the board holds where it stands, and only the owner sets a task `done`."
- `docs/plans/README.md`, Tiers: add a bullet: "- Dispatching a slice that has a task: `tsk status T<n> started --no-dispatch` before sending it, and `T<n>` in the brief. Never `tsk dispatch`: the `subagent` flow chooses the tier's model (the `tsk-plans` plan, Decisions)."
- `.claude/agents/Slice.md`, step 5: after "then commit (…)", add: "If the brief names a task (`T12`), hand it back after the commit: `tsk status T12 review --done \"<commit subject> (<short hash>)\" --check \"<each clause of Done when:>\"`; on `blocked`, `tsk status T12 blocked --why \"<the one thing>\" --on \"main session\"` instead. Never set `done`, and never `tsk dispatch`."
- `.opencode/instructions.md`, Dispatch: add the same `tsk status … started --no-dispatch` bullet as in Tiers.
- `docs/glossary.md`, Building it, after **slice**: "- [term] **board task** — a slice's task on the owner's tsk board (`T12`), on its plan's thread, named by the slice's `Task:` line (the `tsk-plans` plan). Its **review checks** are tsk's `--check` items, never \"the check\", which is `check.sh`."

Done when: `scripts/check.sh --changed` is green (docs lint), the README, Slice.md, instructions and glossary carry the lines above, the slice is marked done and committed.

### 5. The open plans on the board — open (mechanical)

Needs: 2, 4

- Run `scripts/plans.sh --board` (the real board, every plan with an open slice).
- If any line fails, stop and report it under `Failed`; do not retry an `add` (the add is idempotent, but report first).
- Run `scripts/plans.sh --drift`; it must print nothing but `no task` for none.
- Run `scripts/plans.sh --sync`, then `scripts/plans.sh --lint`.
- Commit the plan files whose `Task:` lines changed (`docs(plans): open slices on the tsk board`), staging exact paths.

Done when: every open slice in `docs/plans/` has a `Task:` line, `tsk list --all --json` shows one task per open slice on its plan's thread, `scripts/plans.sh --drift` prints nothing, the whole `scripts/check.sh` is green, the slice is marked done and committed.

## Out of scope

- Dispatching through `tsk dispatch` and a tier → agent profile table (`claude`, `opencode`, `pi`): open for the owner, once v1 has been used.
- Done slices on the board, and marking a slice done from the board: the heading is set at commit.
- tsk steps for slice bullets.
- A `--board` run from a hook or from `check.sh`.

## Connections

Exempt: tooling for tracking plans on the tsk board; builds no game system.

## Relations

- part_of [[Plans]]
- relates_to [[slice-fanning]]
- relates_to [[opencode-harness]]
