# OpenCode differences

The project instructions are written for Claude Code. Here:

- There is no LSP. Find definitions with `scripts/item.sh`, uses with
  `ast-grep` or `rg`, compile errors with `cargo check -q 2>&1 | tail -30`.
- Claude's tool names map as: Bash → `shell`, Read → `read`, Edit/Write →
  `edit`/`write`. There is no ToolSearch.
- `basic-memory` (the knowledge base) is configured in `opencode.jsonc`
  (`mcp.servers`, mirroring `.mcp.json`); where the instructions say `bm_search`,
  `bm_read` or `bm_edit`, use `basic-memory_bm_*` (Code Mode
  `tools["basic-memory"].*`). Plain-file access still works: `rg`,
  `scripts/doc.sh`, `scripts/plans.sh`, `edit`. kb-first gating is disabled on
  OpenCode.
- `.claude/settings.json`'s hooks run here too: a refusal names what to do.
- If `cargo` is not found, the checkout lacks `direnv allow`: report that as
  `blocked`; do not work around it.
- A brief with a `Tier:` line makes you the slice agent: read
  `.claude/agents/Slice.md` and follow it, as that tier.
- Independent tool calls go in one `execute` call (Code Mode `Promise.allSettled`),
  which costs one turn instead of several.

## Dispatch

A main session sends every slice to a child; only design stays in it.

| Tier | Model dispatched to | Billed to |
| --- | --- | --- |
| `mechanical` | `opencode-go/deepseek-v4.1-flash` (trial; `opencode-harness` Decisions) | the Go subscription |
| `development` | `opencode/claude-sonnet-5-5`, until `opencode-harness` slice 7 picks a Go model | Zen per token |
| `design` | the main session, `claude-agent/opus` (Opus 5.5) | the Claude subscription |

- Pass `model` on every `subagent` call: an agent's frontmatter model is only
  its default.
- `slice` builds a slice (its brief carries a `Tier:` line of its own);
  `scout` does reading jobs and returns findings only.
- A development slice is offered to `spec` before it is dispatched, so it
  reaches the mechanical tier with its sites and code written out.
