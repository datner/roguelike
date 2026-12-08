---
title: OpenCode and T3 Code harness parity
type: memory
summary: OpenCode runs the Claude hooks through a plugin; every tier dispatches there to its provider's copy of its model, and basic-memory is the one way into docs on both harnesses
permalink: roguelike/memory/open-code-and-t3-code-harness-parity
---

# OpenCode and T3 Code harness parity

## Observations

- [rule] OpenCode runs the Claude hooks through `.opencode/plugins/harness.js`; change a rule in `.claude/`, never copy it.
- [rule] Every tier dispatches to the provider's copy of its model: `mechanical` to `opencode-go/deepseek-v4.1-flash` (owner's trial from 2026-12-08; Haiku before, and again if the trial fails), `development` to `opencode/claude-sonnet-5-5` until slice 7 finds a Go model, `design` stays on the main session.
- [why] `opencode-go/*` is a subscription and `opencode/*` is per-token, so Go carries every dispatch it has the model for and Zen pays only where it does not.
- [rule] basic-memory is the one way into `docs/` on both harnesses: `bm_search`, `bm_read`, `bm_context` and `bm_edit` through Code Mode, with `rg` and `scripts/doc.sh` for plain text only.
- [why] The server is configured in `opencode.jsonc`, so the mixed-readings risk now argues for the knowledge base, not against it.
- [rule] A writing child gets a worktree of its own and the main session keeps the main checkout: the owner reversed the one-checkout rule for dispatches on 2026-12-05, once cloning `target/` answered its cost. Read-only children need no worktree.
- [why] Two children editing and committing in one checkout collide, and an APFS clone of the 12G `target/` costs no disk, where a shared `CARGO_TARGET_DIR` would make every child rebuild the workspace over the others.
- [apply] Dispatch by tier: `mechanical` → `opencode-go/deepseek-v4.1-flash` (Go, trial); `scout` stays on `opencode-go/claude-haiku-5-5`; `development` → `opencode/claude-sonnet-5-5` (Zen) until slice 7; `design` → the main session, `claude-agent/claude-opus-5` (Claude subscription). Children never run design.
- [apply] To trial a model on finished slices: `scripts/replay-base.sh NAME COMMIT` per slice, then `delegate_task` with `isolation: "worktree"`, the brief: a `Tier: mechanical|development|design` line on its own (the plugin sets the slice budget from it), `direnv allow`, `git reset --hard replay/NAME`, the plan, the slice and its `Scout:` queries.
- [apply] `CLAUDE.md` and `.claude/skills` are read by OpenCode as they are: no `AGENTS.md`.
- [apply] OpenCode hook refusals are logged to `.claude/state/opencode-blocks.jsonl`; `scripts/friction.sh` reads it and `opencode session export` for OpenCode sessions.
- [apply] Under a T3 full-access `delegate_task`, `opencode.jsonc`'s `deny` rules do not hold (a `git push` went through, 2026-12-05): `.claude/hooks/block-opencode-denied.sh` is what refuses there, so a new deny goes into both.
- [apply] Trial of 2026-12-05 (vaults 3, first-hour 6, fixed-lights 6 on `glm-5.3-flash`): all three committed with no budget guard fired; 54, 39 and 33 tool calls, 15, 7 and 20 minutes. The dispatch rule was left unchanged.
- [apply] Trial of 2026-12-06 (finds 2, finds 3, vaults 5 on `opencode-go/claude-haiku-5-5`): finds 2 carried after one fix round (~57 calls to commit, 3 fixes: aim preview through `spell::cover`, a lore-line test, a Thrown-training test); finds 3 hit the 80-call ceiling with its work uncommitted (`blocked: tier`), so the candidate did not carry all three. The trial stopped there and moved to `glm-5.4`.
- [apply] Trial of 2026-12-06 (`finds` 2 on `opencode-go/glm-5.4`): `blocked: tier` at 76 calls, its six new tests not compiling (helpers private to another test module); no commit.
- [apply] Trial of 2026-12-06 (`finds` 2 on `opencode-go/gpt-6-luna`): `blocked: tier` at 80 calls, core behaviour committed but the planned test coverage incomplete. No Go model carried the tier, so `development` stays `opencode/claude-sonnet-5-5`.
- [apply] Development trial of 2026-12-05 (`glm-5.3` high): `finds` 2 and 3 ended `blocked: tier` (80 calls unverified; 50 with no edit); `vaults` 5 committed in 75 of 80, judged usable with fixes from reading the diff. Development stays on Claude.
- [apply] In OpenCode a command can die with `opencode-pty request timed out`, and the repeat guard used to refuse the retry; the plugin now tells `slice-budget.sh` (`ToolNoResult`) when a call returned no result, so the retry passes (a repeat of a call that completed, red ones included, is still refused).
- [apply] First dispatch from an OpenCode main session, 2026-12-05: `finds` 9 on `opencode/claude-sonnet-5-5` committed in 60 tool calls (it reported 53, and 5 hook blocks where there were 3), about $0.60; the budget hook saw the tier, and the dev shell and `cargo` worked. It never called `bm_search`, though its report said it was reachable: check a child's claims against `opencode session export`.
- [apply] The plugin runs hooks from the main checkout, also for a child in a worktree: a brief gives every `workdir` and path as absolute paths under the worktree.
- [apply] A worktree lacks the gitignored `bench/raw.json`, which `check.sh docs` (skills step) needs: copy it in when making one.

## Relations

- relates_to [[Memory]]
- relates_to [[opencode-harness]]
