#!/usr/bin/env bash
# .claude/hooks/lsp-for-symbols.sh
# PreToolUse(Bash): an rg for a Rust definition (`fn name`, `struct Name`…) is
# a symbol lookup, which is the LSP's job. The checklist said so and the agent
# still reached for rg every time, so the lookup is refused with the LSP call.
# Agents then retried the same rg without the keyword (`rg "fn x" -A40` →
# `rg "x"`), so a blocked name stays blocked for the rest of the session.
input=$(cat) || exit 0
command -v jq >/dev/null || exit 0

cmd=$(jq -r '.tool_input.command // empty' <<<"$input")
grep -qE '(^|[;&|]\s*)rg\b' <<<"$cmd" || exit 0

key=$(jq -r '[.session_id, .agent_id] | map(select(. != null)) | join("-")' <<<"$input")
seen="${TMPDIR:-/tmp}/lsp-for-symbols-${key:-none}"

kw='\b(fn|struct|enum|trait|impl|type|mod|const|static|macro_rules!)\s+[A-Za-z_][A-Za-z0-9_]*'
names=$(grep -oE "$kw" <<<"$cmd" | awk '{print $NF}' | sort -u)

if [[ -z $names && -s $seen ]]; then
  # A retry without the keyword: any word of the command that was blocked before.
  names=$(grep -oE '[A-Za-z_][A-Za-z0-9_]{2,}' <<<"$cmd" | sort -u | grep -xFf "$seen")
  again=1
fi
[[ -n $names ]] || exit 0
printf '%s\n' "$names" >>"$seen"

first=$(head -n1 <<<"$names")
{
  if [[ -n ${again:-} ]]; then
    echo "Blocked: \`$first\` is the symbol lookup refused earlier, without its keyword. Dropping the keyword doesn't make it text."
  else
    echo "Blocked: that rg looks up a Rust symbol (\`$first\`)."
  fi
  cat <<EOF
Do this instead, now:
1. ToolSearch query "select:LSP" (once per session; skip if LSP is already loaded).
2. LSP operation workspaceSymbol, query "$first": its file and line.
3. Read that file at that line with offset/limit, or LSP findReferences / incomingCalls from it.
rg stays for text that is not a symbol (log lines, data names, doc phrases).
EOF
} >&2
exit 2
