#!/usr/bin/env bash
# .claude/hooks/kb-first.sh
# The knowledge base is where the agent looks first; its reading tools come
# after, once a search has said where to look. Instructions alone did not do
# it: the agent went straight to reading docs and code. So:
# - PostToolUse(bm_search|bm_context): marks the session as having searched.
# - PreToolUse(Read of docs/**.md, Bash running scripts/doc.sh): refused until
#   the session has searched once.
# Plans (`scripts/plans.sh`) and code stay open: a slice knows its files.
input=$(cat) || exit 0
# OpenCode is not gated on knowledge-base search (its own `basic-memory`
# matching differs from Claude's mcp__basic-memory__ naming), so exit.
[[ ${HARNESS:-} == opencode ]] && exit 0
command -v jq >/dev/null || exit 0

session=$(jq -r '.session_id // empty' <<<"$input")
[[ -n "$session" ]] || exit 0
marker="${TMPDIR:-/tmp}/claude-kb-searched-$session"

case "$(jq -r '.hook_event_name // empty' <<<"$input")" in
PostToolUse)
  touch "$marker"
  exit 0
  ;;
PreToolUse) ;;
*) exit 0 ;;
esac

[[ -e "$marker" ]] && exit 0

tool=$(jq -r '.tool_name // empty' <<<"$input")
gated=false
case "$tool" in
Read)
  path=$(jq -r '.tool_input.file_path // empty' <<<"$input")
  [[ "$path" == "$CLAUDE_PROJECT_DIR"/docs/*.md && "$path" != */docs/MAP.md ]] && gated=true
  ;;
Bash)
  jq -r '.tool_input.command // empty' <<<"$input" | grep -q 'scripts/doc\.sh' && gated=true
  ;;
esac
$gated || exit 0

cat >&2 <<'EOF'
Blocked: search the knowledge base first. Run mcp__basic-memory__bm_search (loaded upfront by the project's .mcp.json) with project "roguelike" for the question, first with items: ["observation"] (ADR decisions and whys, memory rules, as single facts), then a plain search for the notes; read the hits' sections (bm_read with section, or scripts/doc.sh FILE PART). This unlocks once per session.
EOF
exit 2
