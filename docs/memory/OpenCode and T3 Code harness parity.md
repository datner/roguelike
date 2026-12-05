---
title: OpenCode and T3 Code harness parity
type: memory
summary: OpenCode runs the Claude hooks through a plugin; only mechanical slices have an agent there
permalink: roguelike/memory/open-code-and-t3-code-harness-parity
---

# OpenCode and T3 Code harness parity

## Observations

- [rule] OpenCode runs the Claude hooks through `.opencode/plugins/harness.js`; change a rule in `.claude/`, never copy it.
- [rule] Only mechanical slices are dispatched to OpenCode; development and design stay on Claude until a trial moves them.
- [why] OpenCode 2.x has no LSP, and its cheap models are what save Claude quota.
- [rule] One way into `docs/` per agent: OpenCode has no basic-memory server, only `rg`, `scripts/doc.sh`, `read` and `edit`.
- [why] Mixing `bm_edit` with `Edit`, and `bm_search`/`bm_read` with `Read`, gives an agent mixed readings of the same docs.
- [rule] A writing child gets a worktree of its own and the main session keeps the main checkout: the owner reversed the one-checkout rule for dispatches on 2026-12-05, once cloning `target/` answered its cost. Read-only children need no worktree.
- [why] Two children editing and committing in one checkout collide, and an APFS clone of the 12G `target/` costs no disk, where a shared `CARGO_TARGET_DIR` would make every child rebuild the workspace over the others.
- [apply] To trial a model on finished slices: `scripts/replay-base.sh NAME COMMIT` per slice, then `delegate_task` with `isolation: "worktree"`, the brief: a `Tier: mechanical|development|design` line on its own (the plugin sets the slice budget from it), `direnv allow`, `git reset --hard replay/NAME`, the plan, the slice and the scouted `Sites:`.
- [apply] `CLAUDE.md` and `.claude/skills` are read by OpenCode as they are: no `AGENTS.md`.
- [apply] OpenCode hook refusals are logged to `.claude/state/opencode-blocks.jsonl`; `scripts/friction.sh` does not read it yet.
- [apply] Under a T3 full-access `delegate_task`, `opencode.jsonc`'s `deny` rules do not hold (a `git push` went through, 2026-12-05): `.claude/hooks/block-opencode-denied.sh` is what refuses there, so a new deny goes into both.
- [apply] Trial of 2026-12-05 (vaults 3, first-hour 6, fixed-lights 6 on `glm-5.3-flash`): all three committed with no budget guard fired; 54, 39 and 33 tool calls, 15, 7 and 20 minutes. The dispatch rule was left unchanged.
- [apply] Development trial of 2026-12-05 (`glm-5.3` high): `finds` 2 and 3 ended `blocked: tier` (80 calls unverified; 50 with no edit); `vaults` 5 committed in 75 of 80, judged usable with fixes from reading the diff. Development stays on Claude.
- [apply] In OpenCode a command can die with `opencode-pty request timed out`, and the repeat guard then refuses the retry: fix that before the next trial.

## Relations

- relates_to [[Memory]]
