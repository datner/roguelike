---
title: Human side channels
type: memory
permalink: roguelike/memory/human-side-channels
summary: one-off questions use an isolated read-only background agent, and its answer must surface without entering the main model context
---

# Human side channels

## Observations

- [preference] A one-off or unrelated question belongs in `/ask`, not in the working session's conversation.
- [rule] `/ask` runs with a minimal system prompt, no session or project context, no extensions or MCP, thinking off, and only read-only tools; it uses `opencode-go/deepseek-v4.1-flash`.
- [rule] A completed `/ask` answer opens a scrollable modal that waits for dismissal. A transcript entry or notification alone is not enough: active streaming output swallows it.
- [apply] Keep the answer in the transcript as a custom entry for later reference, but custom entries must stay out of the parent model context. Queue answers when several finish together.

## Relations

- part_of [[Memory]]
- relates_to [[Actionable status panels]]
- relates_to [[Seen before done]]
