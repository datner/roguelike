---
permalink: roguelike/plans/pi-harness
title: pi-harness
type: plan
status: done
open_slices: 0
---

# Plan: pi builds slices

Summary: A slice dispatched through `tsk dispatch` to a pi profile runs under the guards the Claude hooks gave it: `.pi/extensions/guards.ts` refuses the incident rules and counts calls by tier, and `plans.sh --board` assigns each new task the pi profile of its tier.
Read first: `.pi/extensions/guards.ts`, `.claude/hooks/slice-budget.sh`, `.pi/skills/slice/SKILL.md`, `docs/plans/slice-guards.md` (Decisions), `docs/plans/tsk-plans.md` (Decisions).

## Goal

The owner is moving the flow from Claude and OpenCode subagents to tsk and Rex, with pi as the builder. `guards.ts` already ports the rules that came from incidents. What a dispatched pi builder still lacks is the call budget: `slice-budget.sh` keys on a subagent's `agent_id`, which a separate pi session never has. This plan ports the guard into `guards.ts` and makes dispatch pick the profile.

## Decisions

- [decision] **The tier comes from the task.** `guards.ts` finds the first `T<n>` in the session's first user message, runs `tsk list T<n> --json`, and reads the `Tier:` line of the task's notes. A session with no task, or no `Tier:` line, is not counted.
- [why] A dispatched prompt is only "T12: read tsk list T12 --json", and the model name says nothing about the tier now that `pi-deepseek` builds mechanical slices.
- [decision] **The limits are the ones in `slice-guards`.** Mechanical: blocked from call 20 with no edit or write yet, and past 80 calls. Development: past 80 calls. Design: past 120 calls. Every call counts, blocked ones included; `tsk` calls always pass so the builder can hand back.
- [why] One set of numbers for every harness, so a trial on pi measures the model and not the guard.
- [decision] **A block says what to do.** Past a limit the reason reads "report blocked: tier with what is done and what is not", and a tsk call passes so that `tsk status T<n> blocked` can run.
- [why] A guard that only refuses leaves the builder looping on refused calls.
- [decision] **The profile table.** `mechanical` is `pi-deepseek`, `development` is `pi-sonnet`, `design` is `pi-opus`. It lives in `scripts/plans.sh` and applies only to a task `--board` creates.
- [why] The owner is gauging `pi-deepseek` for mechanical slices; a task someone assigned by hand is the owner's and is never rewritten.
- [decision] **This reverses one tsk-plans decision.** Tasks are no longer left unassigned; the assignee is not a status, so `Sync never sets a status` still holds.
- [why] `tsk dispatch` refuses a task with no assignee, and a profile per tier now exists in `~/.tsk/config.toml`.

## Slices

Each slice ends with `scripts/check.sh --changed` green and a commit, and is marked done here first.

### 1. The call budget in `guards.ts` — done (mechanical)

Needs: none
Task: T6
Scout: `rg -n 'export default function guardsExtension|pi.on\("tool_call"|pi.on\("tool_result"|^const BASH_HOOKS' .pi/extensions/guards.ts`

All edits are in `.pi/extensions/guards.ts`. Check types with `tsc --noEmit -p .pi` (the dev shell has it) and the file's diagnostics. No new dependency.

- Add `import { execFile } from "node:child_process"` beside the existing `spawn` import (merge them into one import line), and these constants above `runHook`:

  ```ts
  const LIMITS = { mechanical: 80, development: 80, design: 120 } as const;
  type Tier = keyof typeof LIMITS;
  /** Mechanical builders thrash by orienting; no edit by this call means stop. */
  const ORIENTATION_CALLS = 20;
  ```

- Add a function `tierOf(ctx, root): Promise<Tier | undefined>` above `guardsExtension`: take the first entry of `ctx.sessionManager.getEntries()` whose `type` is `"message"` and whose `message.role` is `"user"`, stringify its `message.content` with `JSON.stringify`, match `/\bT(\d+)\b/`, and when there is a match run `tsk list T<n> --json` with `execFile` (cwd `root`, timeout 10 000 ms, resolve `undefined` on any error), parse the JSON, and match `/^Tier: (mechanical|development|design)\s*$/m` on `[0].notes`. Return the captured tier or `undefined`.
- Inside `guardsExtension`, before the first `pi.on`, declare `let tier: Tier | undefined; let resolved = false; let calls = 0; let edited = false;`. Reset all four in a `pi.on("session_start", …)` handler.
- At the top of the `tool_call` handler, before the hook checks: if `!resolved`, set `resolved = true` and `tier = await tierOf(ctx, root)`. Then, if `tier` is set:
  - a bash call whose command starts with `tsk ` (after trimming) returns nothing, the hand-back always passes;
  - otherwise `calls += 1`; if `calls > LIMITS[tier]` return `{ block: true, reason: "<calls> tool calls, past the <tier> budget (<limit>). Stop now: commit nothing, run tsk status T<n> blocked --why <what made it hard> --on \"main session\", and report blocked: tier with what is done and what is not." }` with the number and task filled in; if `tier === "mechanical" && calls >= ORIENTATION_CALLS && !edited` return a block with the reason `no edit by call 20: report blocked: tier, naming what you could not find.`
- In the existing `tool_result` handler, before its `isError` return, set `edited = true` when `event.toolName` is `"edit"` or `"write"`.
- Repeated-call and tangent guards are not ported: the first trial says whether they are needed.

Done when: `tsc --noEmit -p .pi` is clean, the file's diagnostics are empty, `scripts/check.sh --changed` is green, the slice is marked done and committed.

### 2. `--board` assigns the tier's profile — done (mechanical)

Needs: none
Task: T7
Scout: `rg -n '^pointer_notes|--arg thread "\$name" --arg project|thread: \$thread, project: \$project' scripts/plans.sh`, `rg -n 'tasks stay unassigned' docs/plans/tsk-plans.md`

- In `scripts/plans.sh`, above `pointer_notes`, add:

  ```bash
  # The pi profile of each tier (docs/plans/pi-harness.md): only a task `--board` creates gets one.
  profile_of() {
    case $1 in
    mechanical) echo pi-deepseek ;;
    development) echo pi-sonnet ;;
    design) echo pi-opus ;;
    esac
  }
  ```

- In `board_plan`'s loop that builds `objs`, add `--arg assignee "$(profile_of "$tier")"` and put `assignee: $assignee` in the object after `project: $project`.
- In `board_test`, after the `--board` run, assert `tsk_ list "$t1" --json | jq -r '.[0].assignee'` equals the profile of the fixture's first open slice tier (read it from the fixture, the first slice of `pass-needs.md`), failing with `--board should assign the tier's profile to $t1`.
- In `docs/plans/tsk-plans.md`, in the decision starting `v1 does not dispatch`, append the sentence `Superseded by pi-harness: --board assigns the tier's pi profile.` to its `[why]` line.

Done when: `scripts/plans.sh --board --test` and `scripts/plans.sh --lint` pass, `scripts/check.sh --changed` is green, the slice is marked done and committed.

## Out of scope

- Repeated-call and tangent guards, the slice-budget call-count nudges, and retiring `harness.js` and the opencode files.
- Documenting pi in `docs/plans/README.md` Tiers: after the trial.

## Connections

Exempt: agent tooling; builds no game system.

## Relations

- part_of [[Plans]]
- relates_to [[tsk-plans]]
- relates_to [[slice-guards]]
