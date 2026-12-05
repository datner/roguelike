#!/usr/bin/env bash
# PostToolUse hook: format a .rs file right after Claude edits it, so style
# never costs a review round or a failed check. Silent and never blocking.
file=$(jq -r '.tool_input.file_path // empty' 2>/dev/null) || exit 0
[[ $file == *.rs && -f $file ]] || exit 0
# Hooks get claude's own environment, which has no dev shell under a GUI
# frontend (T3 Code): go through direnv.
direnv exec "$CLAUDE_PROJECT_DIR" rustfmt --edition 2024 "$file" >/dev/null 2>&1 || true
exit 0
