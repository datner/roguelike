# OpenCode differences

The project instructions are written for Claude Code. Here:

- There is no LSP. Find definitions with `scripts/item.sh`, uses with
  `ast-grep` or `rg`, compile errors with `cargo check -q 2>&1 | tail -30`.
- Claude's tool names map as: Bash → `shell`, Read → `read`, Edit/Write →
  `edit`/`write`, `mcp__basic-memory__bm_*` → `basic-memory_bm_*`. There is no
  ToolSearch.
- `.claude/settings.json`'s hooks run here too: a refusal names what to do.
