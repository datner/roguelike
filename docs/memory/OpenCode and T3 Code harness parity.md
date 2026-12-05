---
title: OpenCode and T3 Code harness parity
type: memory
summary: OpenCode runs the Claude hooks through a plugin; only mechanical slices have an agent there
permalink: roguelike/memory/open-code-and-t3-code-harness-parity
---

# OpenCode and T3 Code harness parity

## Observations

- [rule] OpenCode runs the Claude hooks through `.opencode/plugins/harness.js`; change a rule in `.claude/`, never copy it.
- [rule] Only mechanical slices have an OpenCode agent (`slice-mechanical`); development and design stay on Claude.
- [why] OpenCode 2.x has no LSP, and its cheap models are what save Claude quota.
- [rule] One way into `docs/` per agent: OpenCode has no basic-memory server, only `rg`, `scripts/doc.sh`, `read` and `edit`.
- [why] Mixing `bm_edit` with `Edit`, and `bm_search`/`bm_read` with `Read`, gives an agent mixed readings of the same docs.
- [rule] This project works in the one checkout, never worktrees; a model trial is the only exception, as its sandbox, so a real dispatch is `delegate_task` with shared isolation.
- [apply] To trial a model on finished slices: `scripts/replay-base.sh NAME COMMIT` per slice, then `delegate_task` with `isolation: "worktree"`, the brief: `direnv allow`, `git reset --hard replay/NAME`, spawn `slice-mechanical` (delegate_task picks no agent, and without it there is no slice budget) with the scouted `Sites:`.
- [apply] `CLAUDE.md` and `.claude/skills` are read by OpenCode as they are: no `AGENTS.md`.
- [apply] OpenCode hook refusals are logged to `.claude/state/opencode-blocks.jsonl`; `scripts/friction.sh` does not read it yet.

## Relations

- relates_to [[Memory]]
