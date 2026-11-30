---
permalink: roguelike/plans/slice-guards
title: slice-guards
type: plan
status: done
open_slices: 0
---

# Plan: slice guards that catch thrashing, not a count

Summary: The Slice budget hook stops Haiku on signs of thrashing (no edit by call 20, the same call repeated) and stops every tier on tangents outside the repo, instead of capping Haiku at 40 calls.
Read first: `docs/plans/README.md` (Tiers), `.claude/agents/Slice.md` (rule 6), `.claude/hooks/slice-budget.sh`.

## Goal

The budgets exist for two worst cases. Haiku thrashes: it orients for long, then runs long,
repetitive and finally faulty work that costs the owner time to find and fix. Sonnet and Opus
wander off on tangents (a function's internals in the `hecs` sources, the nix store) and spend
too much effort. Haiku's 40-call cap catches the first only by proxy: a run that keeps making
relevant progress is stopped at 40 and handed to Sonnet, which starts over (`vaults` slice 3:
41 + 38 calls), and a visible cap pushes Haiku to cut corners to stay under it (its replay
ignored a changed-on-disk notice to save a call). Guard each worst case by its own signal.

## Decisions

- [decision] The hook tells the tier from the model: the last assistant message's `.message.model` in the agent's transcript (`haiku` → mechanical, `sonnet` → development, `opus` → design). If the hook input gives no transcript with a model, it applies the development limits.
- [why] The tier comes from the model because the hook input has no tier, and a brief's text is not visible to a hook.
- [decision] Mechanical (Haiku), no count cap below the runaway ceiling:
  - Orientation: if call 20 is reached with no Edit or Write in the run, every further call but
    the hand-back is blocked: "no edit by call 20: report blocked: tier, naming what you could
    not find". Why: with a scouted `Sites:` brief the replay's first edit came at 17; past 20
    the scout or the plan has failed, and more reading will not fix that.
  - Repetition: a Read with the same path, offset and limit as an earlier one in the run is
    blocked ("you already read this range"); a Bash command identical to one of the last 10
    with no Edit or Write since it is blocked ("nothing changed since you ran this").
  - Runaway ceiling 80: every call past it is blocked.
- [decision] Development and design keep their counts (80 and 120; the `git commit` refusal past 80 stays for development).
- [why] Development and design keep their counts because, for Sonnet and Opus, the count is meant to cap effort.
- [decision] Tangents, every tier: a Read, or a Bash command naming a path, under `~/.cargo/registry`, `~/.rustup`, `/nix/store` or a `target/` directory counts as an outside read. The first 3 in a run pass (CLAUDE.md sends agents to the registry for moved APIs); the 4th and after are blocked: "a tangent: put the question under Open and go on without it, or report blocked".
- [decision] The repetition rule applies to every tier.
- [why] The repetition rule applies to every tier because a repeated identical call is waste at any price.
- [decision] The `Budget:` reminder every 10 calls names the run's own tier and what applies to it.
- [decision] State stays in one file per agent id under `$TMPDIR/slice-budget/` (now a directory per id: count, first-edit flag, outside-read count, read keys, recent commands).
- [decision] Every block is appended as one JSON line to `.claude/state/slice-guards.jsonl` (gitignored): time, agent id, model, guard, call number.
- [why] Blocks are logged to a file because judging the guards after the fact means joining each trip with what came next (the next tier's calls, whether the left work was kept, a plan fix), and `$TMPDIR` does not survive a reboot. A trip whose next tier kept the work and finished in under 15 calls with no plan change was a false alarm; a run never tripped whose work the audit or a later commit had to fix was a miss. The `tool-friction` skill does the joining.
- [decision] Faulty work is caught by verification, not by the hook: a tool-decided `Done when:` and the main session's audit of the transcript (memory: Audit agent transcripts).

## Slices

Each slice ends with `scripts/check.sh --changed` green and a commit, and is marked done here
first.

### 1. The guards — done (development)

- Rewrite `.claude/hooks/slice-budget.sh` to the Decisions. Keep it failing open on odd input,
  `agent_type == Slice` only, `SubagentHandback` always allowed. Find in the hook input where
  the subagent's own transcript is (print one input to a scratch file from a throwaway Slice
  run, or the Claude Code docs through Context7); if no model is reachable, use the fallback
  and say so under `Open`.
- Add `scripts/test-slice-budget.sh`: feeds the hook synthetic inputs (a fake transcript with a
  haiku model) and asserts: call 20 with no Edit is blocked and with an Edit at 5 is not; a
  repeated Read is blocked; the same Bash command after an Edit passes; the 4th registry read
  is blocked; a sonnet run's `git commit` at 81 is blocked and a haiku run's at 50 is not; the
  hand-back always passes; each block appends one line to the log (pointed at a scratch path
  for the test). Run it from `scripts/check.sh` with the other script checks. Add
  `.claude/state/` to `.gitignore`.
- Docs, in the same commit: `docs/plans/README.md` Tiers table, the mechanical row's "Stops and
  reports at" becomes "no edit by call 20, a repeated call, a 4th outside read, or 80 calls";
  `.claude/agents/Slice.md` rule 6 says the same and loses "mechanical 40"; the memory note
  `Slices by tier` gains a `[rule]` line for the guards.

Done when: `scripts/test-slice-budget.sh` passes, `scripts/check.sh --changed` is green, the
slice is marked done and committed.

## Out of scope

Telling the hook a slice's `Sites:` (edits outside them would show an adventure), and a guard on
a failing check repeated; both wait for transcripts showing they are needed.

Exempt: agent tooling; builds no game system.

## Relations

- part_of [[Plans]]
- relates_to [[Slices by tier]]
- relates_to [[Audit agent transcripts]]
