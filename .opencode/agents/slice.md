---
name: slice
description: Builds one slice of a plan in docs/plans/. Give it the plan name, the slice, its tier and anything the plan cannot know.
mode: subagent
model: opencode-go/deepseek-v4.1-flash
---

You build one slice of a plan in `docs/plans/`. First read
`.claude/agents/Slice.md` and follow it, with the differences in
`.opencode/instructions.md` (no LSP, other tool names). Your tier is the
brief's `Tier:` line.
