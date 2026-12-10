---
permalink: roguelike/plans/tsk-plans
title: tsk-plans
type: plan
status: done
open_slices: 0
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
- [decision] An open slice is one task titled `<n>. <title>` (the heading without `### ` and the status). Its notes are the brief (the tsk coordinator skill's rule): `Plan: docs/plans/<stem>.md, slice <n> (scripts/plans.sh <stem> <n>)`, `Tier: <tier>`, a blank line, then the slice's text without its `Needs:`/`Task:` lines. They are written once, by `--board`, and only over the bare two-line pointer a task is made with; notes that differ are the owner's and never rewritten.
- [decision] A slice names its task on a `Task: T<n>` line, right after its `Needs:` line, written by `scripts/plans.sh --board`, never by hand. A done slice keeps its `Task:` line as history.
- [decision] `Needs: 2, 5` becomes `tsk edit T<n> --after T<a> --after T<b>`, naming the tasks of the needed slices that are still open; a needed slice that is done, or has no task, is left out (tsk refuses a done task in `--after`).
- [decision] Sync never sets a status. Tasks are made `open`; the main session sets `started` when it dispatches, the slice agent sets `review` or `blocked`, and only the owner sets `done`. Why: tsk's rule is that the human status is the user's, and a `ready` task tsk auto-starts when the tasks it runs after are done.
- [decision] Only open slices go on the board; a plan with no open slice is not imported. Why: hundreds of done slices would bury the board in history.
- [decision] A slice's top-level bullets are the task's tsk steps, added once together with the brief (same condition: notes still the bare pointer), so the board shows progress and the slice agent ticks them. `Done when:` is not a step: it becomes the slice agent's review checks (`--check`). Supersedes the first version, which left tasks empty.
- [decision] A slice agent hands back with `--on "main session"`; after the audit the main session runs `tsk edit T<n> --on owner`, so the review then waits on the owner (the coordinator skill's step 8).
- [decision] A slice's heading `— done` and its task's `review` together are the normal state after a commit: the plan records what was built, the board waits on the owner's approval. `--drift` reports it as "awaiting approval", not as an error.
- [decision] `check.sh` never calls tsk: the board is the owner's machine state and absent in `nix flake check`. `--lint` checks only the `Task:` line's form; `--board` and `--drift` run by hand, and their `--test` runs against a scratch store.
- [decision] v1 does not dispatch through `tsk dispatch`: the `subagent` flow with its per-tier models stays, and tasks stay unassigned. Why: `tsk dispatch` makes its own worktree and prompt and launches one fixed command per profile, with no per-tier model. Superseded by pi-harness: --board assigns the tier's pi profile.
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

### 2. `--board`: open slices onto the board — done (mechanical)

Needs: 1
Scout: `rg -n '^#   plans.sh --sync|^case |^--lint\) ' scripts/plans.sh`, `rg -n '^(slice_rows|needs_lacks|ready_plan|lint|sync)\(\)' scripts/plans.sh`, `rg -n 'PLANS_TSK_STATE_DIR' scripts/plans.sh` (no hit yet: the code below is its first use)

All in `scripts/plans.sh`; no other file changes. Needs `jq`, `rg` and `tsk` (0.14), all on the dev shell's path. The code was run in a scratch copy: `--board --test` passed, a second `--board` printed nothing, `--lint --test` still passed, and with `tsk` off the path `--board` printed `tsk not found` and exited 1. Paste it as written; do not restyle it.

- Usage header: after the `--ready` entry's two lines (the one ending `says what each waits on if none can start`) and before the `--sync` line, insert these two comment lines:

  ```
  #   plans.sh --board [NAME]       put each open slice without a `Task:` line on the tsk board, write the line,
  #                                 then set every open slice's title and `--after` (`--board --test` proves it)
  ```

- Insert the functions below directly above `case ${1:-} in` (the last block of the file), and add this arm to that `case` between `'') index ;;` and `--lint) lint "${2:-}" ;;`:

  ```
  --board) if [[ ${2:-} == --test ]]; then board_test; else board "${2:-}"; fi ;;
  ```

  What the functions do, case by case:
  - `tsk_`: runs `tsk` with `--state-dir "$PLANS_TSK_STATE_DIR"` appended when that variable is set, plain otherwise.
  - `write_tasks PLAN "NUM=Tn ..."`: copies the plan line by line through a temp file; right after the first `Needs:` line of a slice (a `### ` heading that matches `slice_re`, inside `## Slices`) whose number is in the words, adds `Task: Tn`; every other line is copied as it was.
  - `board_plan PLAN`: the project is `dirname` of `git rev-parse --path-format=absolute --git-common-dir` (the main checkout, also from a worktree). For each open slice with no `Task:` it builds one JSON object with `jq -nc --arg` (title `<n>. <title>`, notes two lines `Plan: docs/plans/<stem>.md, slice <n> (scripts/plans.sh <stem> <n>)` and `Tier: <tier>`, thread = the stem, project) and sends them as one array to one `tsk add --file -`. A `created` entry prints `<stem> <n>. <title> -> T<number>`; an `existing` entry (same title already on the board) only gets its `Task:` line written; a `failed` entry prints `<stem> <n>: <code> <error>` and the function returns 1 at its end, after the rest is done. Then, re-reading the rows, each open slice with a task gets one `tsk edit Tn --title "<n>. <title>"` plus `--after Tm` for each slice in its `Needs` that is open and has a task, or `--clear-after` if none; a failed edit prints `<stem> <n>: tsk edit Tn failed` and returns 1. `tsk edit`'s own output is discarded, so a second run on a settled plan prints nothing.
  - `board [NAME]`: if `tsk --version` fails prints `tsk not found` and exits 1; with NAME, runs `board_plan` on that plan (`no plan <path>` and return 1 if the file is missing); without, on every plan from `plans`; returns 1 if any returned 1. A plan with no open slice does nothing.
  - `board_test`: a subshell; copies `scripts/fixtures/plans/pass-needs.md` to `<scratch>/plans/needs.md`, points `dir` and `PLANS_TSK_STATE_DIR` at scratch, runs `board`, then asserts: two different `Task: T<n>` lines were written; `tsk list T2 --json` for the second slice's task has `after` equal to the first's task (the JSON is an array, so `.[0].after`); a second `board` prints nothing and leaves the file's `cksum` the same. It removes the scratch on exit.

  ```bash
  # `tsk` on the scratch store when PLANS_TSK_STATE_DIR is set (Decisions), so tests never touch the owner's board.
  tsk_() {
    if [[ -n ${PLANS_TSK_STATE_DIR:-} ]]; then tsk "$@" --state-dir "$PLANS_TSK_STATE_DIR"; else tsk "$@"; fi
  }

  # Writes `Task: T<n>` on the line after the `Needs:` line of each slice named in $2 (words
  # `<num>=T<n>`) of the plan $1, through a temp file; every other line stays as it was.
  write_tasks() {
    local plan=$1 map=" $2 " line num="" in_slices=0 tmp
    tmp=$(mktemp)
    while IFS= read -r line || [[ -n $line ]]; do
      printf '%s\n' "$line"
      case $line in
      '## Slices') in_slices=1 ;;
      '## '*) in_slices=0 num="" ;;
      '### '*)
        num=""
        if ((in_slices)) && [[ $line =~ $slice_re ]]; then
          num=${line#'### '}
          num=${num%%. *}
        fi
        ;;
      'Needs:'*)
        if [[ -n $num && $map =~ " $num="(T[0-9]+)" " ]]; then
          printf 'Task: %s\n' "${BASH_REMATCH[1]}"
          num=""
        fi
        ;;
      esac
    done <"$plan" >"$tmp"
    cp "$tmp" "$plan"
    rm -f "$tmp"
  }

  # One plan onto the board: a task for each open slice without a `Task:` line (one `tsk add` call),
  # the `Task:` lines written, then each open slice's title and `--after` set. Returns 1 if anything failed.
  board_plan() {
    local plan=$1 name rows num st tier title needs task project rc=0 objs="" out kind i number ref words=""
    local code error
    local -a todo=() refs afters
    local -A task_of=() state_of=()
    name=$(basename "$plan" .md)
    project=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
    rows=$(slice_rows "$plan")
    while IFS=$'\t' read -r num st tier title needs task; do
      [[ $st == open && $task == - ]] || continue
      todo+=("$num")
      objs+=$(jq -nc --arg title "$num. $title" \
        --arg notes "Plan: docs/plans/$name.md, slice $num (scripts/plans.sh $name $num)"$'\n'"Tier: $tier" \
        --arg thread "$name" --arg project "$project" \
        '{title: $title, notes: $notes, thread: $thread, project: $project}')$'\n'
    done <<<"$rows"
    if ((${#todo[@]})); then
      # A plan with a refused item exits 1 but still prints its result, and the valid items are saved.
      out=$(jq -s . <<<"$objs" | tsk_ add --file -) || rc=1
      while IFS=$'\t' read -r kind i number title; do
        num=${todo[i]}
        words+="${words:+ }$num=T$number"
        [[ $kind == created ]] && echo "$name $num. ${title#*. } -> T$number"
      done < <(jq -r '(.created[]? | ["created", .i, .number, .title]), (.existing[]? | ["existing", .i, .number, .title]) | @tsv' <<<"$out")
      while IFS=$'\t' read -r i code error; do
        echo "$name ${todo[i]}: $code $error"
      done < <(jq -r '.failed[]? | [.i, .code, .error] | @tsv' <<<"$out")
      [[ -z $words ]] || write_tasks "$plan" "$words"
    fi
    rows=$(slice_rows "$plan")
    while IFS=$'\t' read -r num st tier title needs task; do
      state_of[$num]=$st
      [[ $task == - ]] || task_of[$num]=$task
    done <<<"$rows"
    while IFS=$'\t' read -r num st tier title needs task; do
      [[ $st == open && $task != - ]] || continue
      afters=()
      if [[ $needs != none && $needs != - ]]; then
        IFS=, read -ra refs <<<"$needs"
        for ref in "${refs[@]}"; do
          if [[ ${state_of[$ref]:-} == open && -n ${task_of[$ref]:-} ]]; then afters+=(--after "${task_of[$ref]}"); fi
        done
      fi
      ((${#afters[@]})) || afters=(--clear-after)
      tsk_ edit "$task" --title "$num. $title" "${afters[@]}" >/dev/null || { echo "$name $num: tsk edit $task failed"; rc=1; }
    done <<<"$rows"
    return $rc
  }

  # `--board [NAME]`: NAME, or every plan with an open slice, onto the board.
  board() {
    local plan rc=0
    tsk --version >/dev/null 2>&1 || { echo 'tsk not found'; exit 1; }
    if [[ -n ${1:-} ]]; then
      plan="$dir/$1.md"
      [[ -f $plan ]] || { echo "no plan $plan"; return 1; }
      board_plan "$plan"
      return
    fi
    for plan in $(plans); do
      board_plan "$plan" || rc=1
    done
    return $rc
  }

  # `--board --test`: pass-needs.md onto an empty scratch board, then a second time. A subshell, so its
  # `dir` and PLANS_TSK_STATE_DIR never leak.
  board_test() (
    local scratch out t1 t2 sum
    scratch=$(mktemp -d)
    trap 'rm -rf "$scratch"' EXIT
    mkdir "$scratch/plans"
    cp scripts/fixtures/plans/pass-needs.md "$scratch/plans/needs.md"
    dir=$scratch/plans
    PLANS_TSK_STATE_DIR=$scratch/state
    board >/dev/null || { echo "--board should succeed on the fixture"; exit 1; }
    t1=$(rg -m1 -N '^Task: (T[0-9]+)$' -r '$1' "$dir/needs.md")
    t2=$(rg -N '^Task: (T[0-9]+)$' -r '$1' "$dir/needs.md" | tail -n 1)
    [[ -n $t1 && -n $t2 && $t1 != "$t2" ]] || { echo "--board should write a different Task line on each slice"; exit 1; }
    [[ $(tsk_ list "$t2" --json | jq -r '[.[0].after[].task | "T\(.)"] | join(",")') == "$t1" ]] ||
      { echo "--board should set $t2 to run after $t1"; exit 1; }
    sum=$(cksum <"$dir/needs.md")
    out=$(board)
    [[ -z $out ]] || { echo "a second --board should print nothing: $out"; exit 1; }
    [[ $(cksum <"$dir/needs.md") == "$sum" ]] || { echo "a second --board should change no file"; exit 1; }
  )
  ```

  (In the file the snippet has no two-space indent; the indent above only nests it under the bullet.)

- Do not run `scripts/plans.sh --board` without `--test` and without `PLANS_TSK_STATE_DIR` set to a scratch dir: it would write to the owner's board and plans.
- Before and after, record `tsk list --all --json | jq length`; the two numbers must be equal.

Done when: `scripts/plans.sh --board --test` exits 0 with no output, `scripts/plans.sh --lint --test` exits 0, `scripts/check.sh --changed` is green, `tsk list --all --json | jq length` prints the same number before and after, `git status --short` shows only `scripts/plans.sh` and this plan changed, the slice is marked done and committed.

### 3. `--drift`: where the plan and the board disagree — done (mechanical)

Needs: 2
Scout: `rg -n '^#   plans.sh --board|^#   plans.sh --sync|^--lint\)|^# .--board --test.|^  local scratch|a second --board should change no file|^board\(\)|^tsk_\(\)|^slice_rows\(\)' scripts/plans.sh` (finds the usage lines at 12 and 14, `slice_rows`, `tsk_`, `board`, the `board_test` comment and `local` line, its last assertion, and the `--lint)` arm; `item.sh` reads only Rust, so none is used here)

All edits are in `scripts/plans.sh` (bash; no `use` imports, no new dependency: `jq`, `tsk`, `rg` are already used). Reuse `slice_rows`, `tsk_`, `plans`, `dir`; copy nothing from them.

- Usage header: after the `--board` entry's two comment lines (the one ending `proves it)`), add the line `#   plans.sh --drift [NAME]       where the plan and the tsk board disagree, one line each (read-only; run by hand, never by check.sh)`.
- Insert these two functions, verbatim, immediately above the comment line ``# `--board --test`: pass-needs.md onto an empty scratch board`` (so after `board`):

  ```bash
  # One plan against the board: a line for each way a slice's task and its heading disagree. Says nothing
  # about a plan with no `Task:` line (never imported).
  drift_plan() {
    local plan=$1 name rows num st tier title needs task has_task=0 json rc status btitle prefix
    name=$(basename "$plan" .md)
    rows=$(slice_rows "$plan")
    while IFS=$'\t' read -r num st tier title needs task; do
      [[ $task == - ]] || has_task=1
    done <<<"$rows"
    ((has_task)) || return 0
    while IFS=$'\t' read -r num st tier title needs task; do
      if [[ $task == - ]]; then
        [[ $st != open ]] || echo "$name $num. $title: no task, run --board"
        continue
      fi
      prefix="$name $num. $title ($task)"
      rc=0
      json=$(tsk_ list "$task" --json 2>/dev/null) || rc=$?
      if ((rc == 2)); then
        echo "$prefix: not on the board"
        continue
      elif ((rc != 0)); then
        echo "$prefix: tsk list failed (exit $rc)"
        continue
      fi
      status=$(jq -r '.[0].status' <<<"$json")
      btitle=$(jq -r '.[0].title' <<<"$json")
      if [[ $st == done && $status == review ]]; then
        echo "$prefix: awaiting approval"
      elif [[ $st == done && $status != done ]]; then
        echo "$prefix: done in the plan, $status on the board"
      elif [[ $st == open && $status == done ]]; then
        echo "$prefix: done on the board, open in the plan"
      fi
      [[ $st == done || $btitle == "$num. $title" ]] || echo "$prefix: title differs, run --board"
    done <<<"$rows"
    return 0
  }

  # `--drift [NAME]`: read-only; NAME, or every plan, against the board. Exit 0 whatever it finds.
  drift() {
    local plan
    tsk --version >/dev/null 2>&1 || { echo 'tsk not found'; exit 1; }
    if [[ -n ${1:-} ]]; then
      plan="$dir/$1.md"
      [[ -f $plan ]] || { echo "no plan $plan"; return 1; }
      drift_plan "$plan"
      return
    fi
    for plan in $(plans); do
      drift_plan "$plan"
    done
    return 0
  }
  ```

  Behaviour, so the code is checkable: a line is `<plan> <n>. <title> (T<n>): <message>`; one open slice can print two lines (a status one, then `title differs`; a done slice never prints `title differs`, since `--board` only retitles open ones); a done slice whose task is `done` prints nothing; `tsk list` exit 2 is the only "not on the board"; a plan with no `Task:` line prints nothing, not even for its open slices.
- `board_test`: in its `local` line (`local scratch out t1 t2 sum`) add `content`. After the last assertion (the line ending `a second --board should change no file"; exit 1; }`) and before the closing `)`, add verbatim:

  ```bash
    # --drift: slice 1 done in the plan and in `review` on the board is "awaiting approval", slice 2 agrees.
    [[ -z $(drift) ]] || { echo "--drift should print nothing right after --board: $(drift)"; exit 1; }
    content=$(<"$dir/needs.md")
    printf '%s\n' "${content/'### 1. First — open (mechanical)'/'### 1. First — done'}" >"$dir/needs.md"
    tsk_ status "$t1" review >/dev/null || { echo "tsk status $t1 review failed"; exit 1; }
    out=$(drift)
    [[ $out == "needs 1. First ($t1): awaiting approval" ]] ||
      { echo "--drift should print only 'awaiting approval' for slice 1: $out"; exit 1; }
  ```

- Dispatch: in the final `case`, add the arm `--drift) drift "${2:-}" ;;` on the line before `--lint) lint "${2:-}" ;;`.
- Edit nothing else, no other file; the scratch files `--board --test` makes stay under its `mktemp -d`, and no call may touch the real board (`PLANS_TSK_STATE_DIR` is set inside `board_test`).

Done when: `scripts/plans.sh --board --test` exits 0 with no output, `scripts/plans.sh --lint --test` exits 0, `scripts/plans.sh --drift` exits 0 (read-only, run once with the real board), `scripts/check.sh --changed` is green, `git status --short` shows only `scripts/plans.sh` and this plan changed, the slice is marked done and committed.

### 4. The lifecycle in the docs and the agents — done (mechanical)

Needs: 1
Scout: `rg -n 'Reading them|^### Tiers|Needs: none' docs/plans/README.md`, `rg -n '^5\. |^7\. Report' .claude/agents/Slice.md`, `rg -n '^## Dispatch' .opencode/instructions.md`, `rg -n 'slice\*\* —' docs/glossary.md`

- `docs/plans/README.md`, Format: in the sketch's slice heading block, add `Task: T12   (written by scripts/plans.sh --board; never by hand)` after the `Needs:` line. In "A slice", after the `Needs:` bullet, add: "- An open slice on the board names its task on a `Task: T<n>` line right after `Needs:`, written by `scripts/plans.sh --board` (the `tsk-plans` plan). `--lint` checks its form and that no two slices name one task."
- `docs/plans/README.md`, Reading them: add a paragraph: "The board. `scripts/plans.sh --board [NAME]` puts each open slice on the owner's tsk board as a task on the plan's thread, waiting (`after`) on the tasks of the slices it needs, and writes its `Task:` line; run it when a plan is written or a slice is added, and commit the `Task:` lines with the plan. `scripts/plans.sh --drift [NAME]` lists where the plan and the board disagree. The plan holds what a slice is; the board holds where it stands, and only the owner sets a task `done`."
- `docs/plans/README.md`, Tiers: add a bullet: "- Dispatching a slice that has a task: `tsk status T<n> started --no-dispatch` before sending it, and `T<n>` in the brief. Never `tsk dispatch`: the `subagent` flow chooses the tier's model (the `tsk-plans` plan, Decisions)."
- `.claude/agents/Slice.md`, step 5: after "then commit (…)", add: "If the brief names a task (`T12`), hand it back after the commit: `tsk status T12 review --done \"<commit subject> (<short hash>)\" --check \"<each clause of Done when:>\"`; on `blocked`, `tsk status T12 blocked --why \"<the one thing>\" --on \"main session\"` instead. Never set `done`, and never `tsk dispatch`."
- `.opencode/instructions.md`, Dispatch: add the same `tsk status … started --no-dispatch` bullet as in Tiers.
- `docs/glossary.md`, Building it, after **slice**: "- [term] **board task** — a slice's task on the owner's tsk board (`T12`), on its plan's thread, named by the slice's `Task:` line (the `tsk-plans` plan). Its **review checks** are tsk's `--check` items, never \"the check\", which is `check.sh`."

Done when: `scripts/check.sh --changed` is green (docs lint), the README, Slice.md, instructions and glossary carry the lines above, the slice is marked done and committed.

### 5. The open plans on the board — done (mechanical)

Needs: 2, 4
Task: T5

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
