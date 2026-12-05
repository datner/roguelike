#!/usr/bin/env bash
# .claude/hooks/lsp-for-symbols.sh
# PostToolUse(Bash): an rg for a Rust definition (`fn name`, `struct Name`…)
# was rarely the last call: its few lines started an exploratory phase (rg,
# Read a window, rg again) that the LSP, scripts/item.sh and ast-grep each end
# in one call. Content searches are rg's and are left alone.
# Under OpenCode (HARNESS=opencode) the LSP is not a tool the agent loads, so
# the notes drop the LSP steps: the line about `map.sh --sigs` loses "or LSP
# documentSymbol", and uses and callers come from ast-grep or rg.
# It used to block the rg. Blocks cost a turn each and agents retried around
# them, so now the rg runs and its result carries a note at the moment the
# agent picks its next step, with the call that replaces the exploration.
# Whether the note works is measured by scripts/friction.sh (the
# tool-friction skill); if exploration still follows, it goes back to a block.
input=$(cat) || exit 0
command -v jq >/dev/null || exit 0

cmd=$(jq -r '.tool_input.command // empty' <<<"$input")
# Only an rg/grep that reads files or paths is a lookup. One fed by a pipe
# (`git status | rg -v png`) filters text, and `grep` gets the same rules as rg.
# Split the command into pipeline segments, drop those that follow a `|`, and
# keep the rg/grep ones. Separators inside quotes (`rg "fn (a|b)"`) belong to
# the pattern: walk the command and split only outside them.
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

# rg's own flags are not patterns: `--type rust` read as the keyword `type`
# made `rust` a "symbol". A path (`Tile::Boulder`) searches uses, which rg
# finds as well as findReferences does, so paths are not names here.
pattern_text=$(sed -E \
  -e 's/--(type-add|type-not|type|glob|iglob)([= ]+)[^ ]+//g' \
  -e 's/(^|[[:space:]])-[tTg][[:space:]]*[^ ]+//g' \
  -e 's/[A-Za-z_][A-Za-z0-9_]*(::[A-Za-z_][A-Za-z0-9_]*)+//g' <<<"$scan")

kw='\b(fn|struct|enum|trait|impl|type|mod|const|static|macro_rules!)\s+'
# `fn name` and `fn (a|b|c)` alike: every name after a keyword. `|` belongs to
# a name list only inside parentheses: `enum Tile|fn populate` is two lookups.
names=$(grep -oE "${kw}(\([A-Za-z_][A-Za-z0-9_|]*|[A-Za-z_][A-Za-z0-9_]*)" <<<"$pattern_text" |
  sed -E "s/^[a-z_!]+[[:space:]]+\(?//" | tr '|' '\n' | grep -E '^[A-Za-z_]' |
  grep -vxE 'fn|struct|enum|trait|impl|type|mod|const|static|pub' | sort -u)
# The keyword dropped for the shape: `Depth \{`, `Skill \(` find a type's or
# variant's definition all the same.
names=$(
  {
    [[ -n $names ]] && printf '%s\n' "$names"
    grep -oE '\b[A-Z][A-Za-z0-9_]*[[:space:]]*\\?[{(]' <<<"$pattern_text" | grep -oE '^[A-Za-z0-9_]+'
  } | sort -u
)

note() {
  jq -n --arg c "$1" '{hookSpecificOutput: {hookEventName: "PostToolUse", additionalContext: $c}}'
  exit 0
}

# A keyword with no name (`^fn |^    fn `) lists a file's symbols.
if [[ -z $names ]] && grep -qE "${kw}(\||\"|'|\)|\$)" <<<"$pattern_text"; then
  lsp=', or LSP documentSymbol'
  [[ ${HARNESS:-} == opencode ]] && lsp=
  note "Note (lsp-for-symbols): that rg listed symbols by keyword. A module's whole API with lines is one call: scripts/map.sh --sigs <path> (batches in a Bash call)$lsp."
fi
[[ -n $names ]] || exit 0

# The replacement, ready to paste: a command to copy is followed where a
# procedure to re-plan is not. The rg's paths carry over.
rgpaths=$(cd "${CLAUDE_PROJECT_DIR:-.}" 2>/dev/null &&
  for w in $(tr -d "\"'" <<<"$scan"); do [[ $w != -* && -e $w ]] && printf ' %s' "$w"; done)
list=$(paste -sd, - <<<"$names" | sed 's/,/, /g')
first=$(head -n1 <<<"$names")
if [[ ${HARNESS:-} == opencode ]]; then
  uses='Uses and callers come from ast-grep or rg; rg stays for content.'
else
  uses="Uses and callers: the LSP tool is deferred, load it once with ToolSearch \"select:LSP\", then workspaceSymbol \"$first\", then findReferences / incomingCalls. Code by shape: ast-grep. rg stays for content."
fi
note "Note (lsp-for-symbols): that rg looked up definitions ($list). Before exploring from its lines (another rg, a Read window), take the call that ends it:
  scripts/item.sh $(paste -sd' ' - <<<"$names")$rgpaths
prints each whole item with its doc comment (Type::method for a method; --range for the Read an Edit needs) and batches with other commands. $uses"
