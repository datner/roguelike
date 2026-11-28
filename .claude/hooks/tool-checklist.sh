#!/usr/bin/env bash
# SessionStart: puts the tool checklist into the session's context (on
# startup, resume, clear and compaction alike), because a line in CLAUDE.md
# and a memory were both not enough to keep the agent using its tools.
set -euo pipefail

read -r -d '' checklist <<'EOF' || true
Tool checklist (each task, and again after compaction):
1. Knowledge first: a question about how the game works, why, or where something is decided starts with bm_search (project "roguelike"; basic-memory's tools are loaded). Answer from the hits' sections (bm_read with section). Code only checks or fills a gap; fix the doc where it is wrong. Reading docs/ before a search is blocked.
2. Reading one item (fn, method, struct, enum, impl): scripts/item.sh NAME [PATH] prints exactly it, doc comment included; Type::method for a method; --range gives the offset/limit for the Read an Edit needs. Don't guess a Read window around it.
3. Symbols: the LSP (ToolSearch "select:LSP" once): workspaceSymbol by name, then goToDefinition / findReferences / incomingCalls. An rg for a definition is blocked. Its first query waits for indexing.
4. Compile errors: the LSP's diagnostics arrive after an Edit or Write; read the latest. `cargo check -q 2>&1 | tail -30` only if none came and the next step needs a clean build.
5. Code by its shape (calls with given args, match arms, impls of a trait, X inside Y, a sweep "where do we do Z"): one `ast-grep run -l rust -p '…'` (the ast-grep skill) before an Explore agent. Text that is not a symbol: rg (several in one call); files: fd; a module's API: scripts/map.sh --sigs <path>; reading: Read with offset/limit (cat/sed/head on files are blocked).
6. Changes: Edit/Write (rustfmt runs). An Edit needs a Read of the file first, any part of it: read just the item's --range. Repeated multi-site edits mean the design needs fixing or a tool.
EOF

jq -n --arg context "$checklist" \
  '{hookSpecificOutput: {hookEventName: "SessionStart", additionalContext: $context}}'
