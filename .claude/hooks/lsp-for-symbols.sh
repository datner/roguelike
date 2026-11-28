#!/usr/bin/env bash
# .claude/hooks/lsp-for-symbols.sh
# PreToolUse(Bash): an rg for a Rust definition (`fn name`, `struct Name`…) is
# a symbol lookup, which is the LSP's job. The checklist said so and the agent
# still reached for rg every time, so the lookup is refused with the LSP call.
input=$(cat) || exit 0
command -v jq >/dev/null || exit 0

cmd=$(jq -r '.tool_input.command // empty' <<<"$input")
grep -qE '(^|[;&|]\s*)rg\b' <<<"$cmd" || exit 0
grep -qE '\b(fn|struct|enum|trait|impl|type|mod|const|static|macro_rules!)\s+[A-Za-z_]' <<<"$cmd" || exit 0

cat >&2 <<'EOF'
Blocked: that rg looks up a Rust symbol. Use the LSP (ToolSearch "select:LSP" if not loaded): workspaceSymbol with the name finds its definition; goToDefinition, findReferences and incomingCalls go from there; documentSymbol lists a file's. rg is for text that is not a symbol (log lines, data names, doc phrases).
EOF
exit 2
