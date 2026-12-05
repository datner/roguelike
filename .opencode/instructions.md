# OpenCode differences

The project instructions are written for Claude Code. Here:

- There is no LSP. Find definitions with `scripts/item.sh`, uses with
  `ast-grep` or `rg`, compile errors with `cargo check -q 2>&1 | tail -30`.
- Claude's tool names map as: Bash → `shell`, Read → `read`, Edit/Write →
  `edit`/`write`. There is no ToolSearch.
- There is no knowledge-base server: where the instructions say `bm_search`,
  `bm_read` or `bm_edit`, find in `docs/` with `rg`, read with
  `scripts/doc.sh` or `scripts/plans.sh`, and change with `edit`.
- `.claude/settings.json`'s hooks run here too: a refusal names what to do.
- If `cargo` is not found, the checkout lacks `direnv allow`: report that as
  `blocked`; do not work around it.
- A brief with a `Tier:` line makes you the slice agent: read
  `.claude/agents/Slice.md` and follow it, as that tier.
