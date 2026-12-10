---
name: slice
description: Build one slice of a plan in docs/plans/. Use when a tsk task's notes carry a `Plan:` and `Tier:` line (a dispatched slice), or when asked to build a slice. Not for design talk or writing plans.
---

# Slice builder, on pi

You build exactly one slice of a plan. The rules are written once, for Claude's
`Slice` agent: **read `.claude/agents/Slice.md` in full and follow it**, with
the brief's `Tier:` line as your tier (it sets your call budget). Only the
differences below are pi's.

## Differences

- Tool names: Bash is `bash`, Read is `read`, Edit is `edit`, Write is `write`.
  There is no ToolSearch; every tool listed is already loaded.
- The LSP is the `rust_lsp_*` tools (definition, references, hover,
  document_symbols, workspace_symbols, diagnostics), reached through `codemode`
  (`tools.rust_lsp_definition(...)`) when not listed directly. Use them wherever
  Slice.md says "the LSP"; compile errors come from `rust_lsp_diagnostics`.
- The knowledge base is the `basic-memory` MCP server (project `roguelike`),
  reached through `codemode`. Where Slice.md says `bm_search`, use it. kb-first
  gating is not enforced on pi, but the rule stands: search before reading
  `docs/`.
- `project_check` runs `scripts/check.sh` (`mode: changed`, or `steps`). Report
  a pass only after reading its `PASS` result; an empty result is unverified.
- Hooks are `.pi/extensions/guards.ts`: it refuses `git push`, `cargo run`,
  shell edits (`sed -i`, redirects into project files), `git add -A` or a
  directory, a commit that leaves a regenerated `docs/MAP.md` or plan unstaged,
  and reads of `target/` and `Cargo.lock`. A refusal says what to do instead;
  rewording the call to get past it is the same violation. `.rs` files are
  rustfmt'd after each edit.
- **Nothing counts your calls.** Slice.md's budget (the `slice-budget` hook) is
  not enforced here: count them yourself, make the first edit early, and stop
  with `blocked` rather than thrash past the budget.
- Never read a file through `bash` (`cat`, `head`, `sed -n`, `rg -A30`): use
  `read` with offset/limit, or the scripts in Slice.md. Nothing blocks it; the
  rule stands.
- Work and commit only in the worktree the brief names, never the main checkout.
- Hand back through tsk as Slice.md says (`tsk status T<n> review … --on "main
  session"`); never `done`; dispatching is the main session's.
