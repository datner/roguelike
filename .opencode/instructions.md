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
  which costs one turn instead of several. Only Code Mode tools go there: `shell`,
  `read`, `edit` are direct tools, so run the Scout's queries as parallel direct
  `shell` calls in one block (`tools.shell` does not exist).
- Hook limits that blocked slice agents: `sed`/`cat` on a file is a read (use
  `read` with offset/limit); `rg -A`/`-B` is at most 9 lines; no edit by call 20
  refuses reads, so make the first edit early.
- In a worktree (a brief names its path), work and commit only there, never in the
  main checkout; gitignored files (`bench/raw.json`) are absent there, and
  `scripts/skills.sh` already ignores them.
- Mark the slice heading `— done (TIER)` by hand before the commit.

## Dispatch

A main session sends every slice to a child; only design stays in it.

| Tier | Model dispatched to | Billed to |
| --- | --- | --- |
| `mechanical` | `opencode-go/deepseek-v4.1-flash` (trial; `opencode-harness` Decisions) | the Go subscription |
| `development` | `opencode/claude-sonnet-5-5` was unavailable on 2026-12-08; `spec` ran on `claude-agent/sonnet` (check `tools.opencode.models`, pass the id) | the Claude subscription |
| `design` | the main session, `claude-agent/opus` (Opus 5.5) | the Claude subscription |

- Under pi, `tsk dispatch` runs the task's assignee: `scripts/plans.sh --board` assigns
  `pi-deepseek` (mechanical, a trial), `pi-sonnet` (development) or `pi-opus` (design);
  `.pi/extensions/guards.ts` enforces the budgets and `board-watch.ts` reports hand-backs.
  A branch not on `origin` is no dispatch base: land it on `main` first.
- Pass `model` on every `subagent` call: an agent's frontmatter model is only
  its default.
- `slice` builds a slice (its brief carries a `Tier:` line of its own);
  `scout` does reading jobs and returns findings only.
- A development slice is offered to `spec` before it is dispatched, so it
  reaches the mechanical tier with its sites and code written out.
- Dispatching a slice that has a task: `tsk dispatch T<n>`; its assignee (the
  tier's pi profile, above) picks the model, and the brief goes in the task's
  notes (`tsk edit T<n> --append-notes`). The `subagent` flow is for OpenCode
  sessions only.
