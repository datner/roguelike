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
- [apply] `CLAUDE.md` and `.claude/skills` are read by OpenCode as they are: no `AGENTS.md`.
- [apply] OpenCode hook refusals are logged to `.claude/state/opencode-blocks.jsonl`; `scripts/friction.sh` does not read it yet.

## Relations

- relates_to [[Memory]]
