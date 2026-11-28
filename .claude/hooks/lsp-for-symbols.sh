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
# Only an rg/grep that reads files or paths is a lookup. One fed by a pipe
# (`git status | rg -v png`) filters text, and `grep` gets the same rules as rg
# (swapping rg for grep got past this hook). Split the command into pipeline
# segments, drop those that follow a `|`, and keep the rg/grep ones.
# Separators inside quotes (`rg "fn (a|b)"`) belong to the pattern: walk the
# command and split only outside them.
segs=
q=
for ((i = 0; i < ${#cmd}; i++)); do
  c=${cmd:i:1}
  if [[ -n $q ]]; then
    [[ $c == "$q" ]] && q=
  elif [[ $c == '"' || $c == "'" ]]; then
    q=$c
  elif [[ $c == '|' ]]; then
    [[ ${cmd:i+1:1} == '|' ]] && ((i++)) && c=$'\n' || c=$'\n|'
  elif [[ $c == ';' || $c == $'\n' ]]; then
    c=$'\n'
  elif [[ $c == '&' && ${cmd:i+1:1} == '&' ]]; then
    ((i++))
    c=$'\n'
  fi
  segs+=$c
done
scan=$(sed -E 's/^[[:space:]]+//' <<<"$segs" | grep -E '^(rg|grep|egrep|fgrep)([[:space:]]|$)')
[[ -n $scan ]] || exit 0

key=$(jq -r '[.session_id, .agent_id] | map(select(. != null)) | join("-")' <<<"$input")
seen="${TMPDIR:-/tmp}/lsp-for-symbols-${key:-none}"

# rg's own flags are not patterns: `--type rust` read as the keyword `type` made
# `rust` a blocked "symbol" for the rest of the session.
pattern_text=$(sed -E \
  -e 's/--(type-add|type-not|type|glob|iglob)([= ]+)[^ ]+//g' \
  -e 's/(^|[[:space:]])-[tTg][[:space:]]*[^ ]+//g' <<<"$scan")

kw='\b(fn|struct|enum|trait|impl|type|mod|const|static|macro_rules!)\s+'
# `fn name` and `fn (a|b|c)` alike: every name after a keyword.
names=$(grep -oE "${kw}(\(?[A-Za-z_][A-Za-z0-9_|]*)" <<<"$pattern_text" |
  sed -E "s/^[a-z_!]+[[:space:]]+\(?//" | tr '|' '\n' | grep -E '^[A-Za-z_]' | sort -u)
# Agents dropped the keyword for the shape: `Depth \{`, `Skill \(` find a
# type's or variant's definition and uses just the same.
names=$(
  {
    [[ -n $names ]] && printf '%s\n' "$names"
    grep -oE '\b[A-Z][A-Za-z0-9_]*[[:space:]]*\\?[{(]' <<<"$pattern_text" | grep -oE '^[A-Za-z0-9_]+'
  } | sort -u
)
# A keyword with no name (`^fn |^    fn `) lists a file's symbols: documentSymbol.
if [[ -z $names ]] && grep -qE "${kw}(\||\"|'|\)|\$)" <<<"$pattern_text"; then
  echo 'Blocked: that rg lists symbols by keyword. Use LSP documentSymbol on the file (ToolSearch "select:LSP" once), or scripts/map.sh --sigs <path>.' >&2
  exit 2
fi

# A search of prose or data (README.md, docs/, data/) is not a retry, even for
# a word once blocked as a symbol: `rg 'saves' README.md` was refused because
# `fn saves` had been. Only an rg that may read Rust is checked against $seen.
code='\.rs\b|(^|[/[:space:]])src\b|(-t|--type)[= ]*rust'
prose='\.(md|ron|toml|json|sh|txt|csv|nix|ya?ml)\b|(^|[[:space:]])(docs|data|fixtures)(/|[[:space:]]|$)'
reads_code=1
if grep -qE "$prose" <<<"$scan" && ! grep -qE "$code" <<<"$scan"; then
  reads_code=
fi

if [[ -z $names && -s $seen && -n $reads_code ]]; then
  # A retry without the keyword: any word of the command that was blocked before.
  names=$(grep -oE '[A-Za-z_][A-Za-z0-9_]{2,}' <<<"$pattern_text" | sort -u | grep -xFf "$seen")
  again=1
fi
[[ -n $names ]] || exit 0
printf '%s\n' "$names" >>"$seen"

first=$(head -n1 <<<"$names")
list=$(paste -sd, - <<<"$names" | sed 's/,/, /g')
# One .rs file named in the command: documentSymbol lists all its symbols in one call.
files=$(grep -oE '[A-Za-z0-9_./-]+\.rs\b' <<<"$cmd" | sort -u)
{
  if [[ -n ${again:-} ]]; then
    echo "Blocked: \`$list\` was refused earlier as a symbol lookup; this rg looks it up again."
  else
    echo "Blocked: that rg looks up Rust symbols ($list)."
  fi
  echo "To read it: scripts/item.sh $first (Type::method for a method; --range for the Read an Edit needs). One call, exactly the item."
  echo "To find it or its uses, do this instead, now (don't skip the lookup and guess):"
  echo '1. ToolSearch query "select:LSP" (once per session; skip if LSP is already loaded).'
  if [[ $(wc -l <<<"$files") -eq 1 && -n $files ]]; then
    echo "2. LSP operation documentSymbol on $files: every symbol in it with its line, in one call."
  else
    echo "2. LSP operation workspaceSymbol, query \"$first\" (one per name): its file and line."
  fi
  echo "3. Read the file at those lines with offset/limit, or LSP findReferences / incomingCalls from one."
  echo "rg stays for text that is not a symbol (log lines, data names, doc phrases)."
} >&2
exit 2
