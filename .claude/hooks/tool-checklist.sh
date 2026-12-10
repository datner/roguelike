#!/usr/bin/env bash
# SessionStart: puts the tool checklist into the session's context (on startup,
# resume, clear and compaction alike), because a line in CLAUDE.md alone did not
# keep the agent using its tools.
set -euo pipefail

read -r -d '' checklist <<'EOF' || true
Tool checklist (each task, and again after compaction):
1. Knowledge first: a question about how the game works, why, or where something is decided starts with bm_search (project "roguelike"), first with items: ["observation"]; answer from the hits' sections. Reading docs/ before a search is blocked.
2. A definition (fn, method, struct, enum, impl, const): scripts/item.sh NAME... [PATH...], never an rg followed by Read windows; Type::method for a method, --range for the Read an Edit needs.
3. Uses and callers: the LSP (ToolSearch "select:LSP" once): workspaceSymbol, findReferences, incomingCalls. Compile errors: its diagnostics after an Edit; `cargo check -q 2>&1 | tail -30` only if none came.
4. Code by shape: one `ast-grep run -l rust -p '…'` (the ast-grep skill). Text that is not a symbol: rg; files: fd; a module's API: scripts/map.sh --sigs <path>; reading: Read with offset/limit (cat/sed/head on files are blocked).
5. Changes: Edit/Write. An Edit needs a Read of the file first: read just the item's --range. Repeated multi-site edits mean the design needs fixing or a tool.
EOF

jq -n --arg context "$checklist" \
  '{hookSpecificOutput: {hookEventName: "SessionStart", additionalContext: $context}}'
