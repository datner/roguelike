---
title: Agent tooling is mine to decide
type: memory
permalink: roguelike/memory/agent-tooling-is-mine
summary: implement agent-facing tooling without asking
---

# Agent tooling is mine to decide

Agent-facing docs and tooling (docs/MAP.md, scripts/map.sh, CLAUDE.md files, hooks, ADR conventions, these memory notes) exist for Claude, not the user. Pick the best option and implement it; don't present options and ask "want me to?".

## Observations
- [rule] Decide and implement agent-facing tooling without asking the user to choose
- [why] The user: "What are you asking me what I want for? This is for you, I don't consume that file except for entertainment." (2026-10-16)
- [apply] Make the call, implement, commit, report what changed. Still ask about game design or user-visible behaviour.

## Relations
- part_of [[Memory]]
