#!/usr/bin/env bash
# scripts/item.sh — print one Rust item (fn, method, struct, enum, variant,
# trait, impl, mod, const, static, type, macro) by name, with its doc comment
# and attributes, numbered like Read.
#
#   scripts/item.sh NAME... [PATH...]       print each (PATH: files or dirs;
#                                           default: every crate of scripts/units.tsv)
#   scripts/item.sh Type::method [PATH...]  a method of one type's impls
#   scripts/item.sh --range NAME [PATH...]  only `path offset=N limit=M`, for
#                                           the Read that an Edit needs first
#
# NAME is a bare name or Type::method, never a module path (`rarity::tests::x`
# exits 2; a path with more than one `::` or a lowercase module as owner such
# as `craft::craft` is not an item name: pass `craft`). A name not found exits 1. Run it alone in its Bash call: piping it into head/rg is blocked.
#
# Why: agents read a function by guessing a Read window (limit 150 "to be
# safe"), paying for the lines around it, or by three LSP calls. This is one
# call and exactly the item. An impl, trait or mod longer than BIG lines is
# shown as its outline (each inner item with its lines) instead of whole.
set -euo pipefail
cd "$(dirname "$0")/.."

BIG=60
range=0
[[ ${1:-} == --range ]] && { range=1; shift; }
# Agents look up several names at once (`rg "fn a|struct B|C"`); this is the
# same sweep in one call. An argument that exists on disk is a path, any
# other a name.
names=() paths=()
for a in "$@"; do
  if [[ -e $a ]]; then paths+=("$a"); else names+=("$a"); fi
done
for n in "${names[@]}"; do
  [[ $n =~ ^([A-Za-z_][A-Za-z0-9_]*::)?[A-Za-z_][A-Za-z0-9_]*$ ]] ||
    { sed -n '2,15s/^# \{0,1\}//p' "$0" >&2; exit 2; }
done
((${#names[@]})) || { sed -n '2,15s/^# \{0,1\}//p' "$0" >&2; exit 2; }
if ((${#names[@]} > 1)); then
  status=0 flag=()
  ((range)) && flag=(--range)
  for n in "${names[@]}"; do
    "$0" "${flag[@]}" "$n" "${paths[@]}" || status=1
  done
  exit $status
fi
name=${names[0]}
set -- "${paths[@]}"
(($#)) || set -- $(scripts/units.sh --crates)

kinds='[function_item, function_signature_item, struct_item, enum_item, enum_variant, trait_item, mod_item, const_item, static_item, type_item, macro_definition, union_item]'
if [[ $name == *::* ]]; then
  owner=${name%%::*} name=${name##*::}
  rule="rule:
  kind: function_item
  has: { field: name, regex: '^${name}\$' }
  inside: { kind: impl_item, stopBy: end, has: { field: type, regex: '^${owner}(<.*)?\$' } }"
else
  rule="rule:
  any:
    - all:
        - any: [$(sed -E 's/[][]//g; s/([a-z_]+)/{ kind: \1 }/g' <<<"$kinds")]
        - has: { field: name, regex: '^${name}\$' }
    - all:
        - kind: impl_item
        - has: { field: type, regex: '^${name}(<.*)?\$' }"
fi

# A session's shell keeps the environment it started with, so a tool the flake
# gained since is missing until restart; direnv's current one has it.
sg=(ast-grep)
command -v ast-grep >/dev/null || sg=(env DIRENV_LOG_FORMAT= direnv exec "$(git rev-parse --show-toplevel)" ast-grep)

scan() { # RULE PATH... → one JSON object per match
  "${sg[@]}" scan --inline-rules "id: x
language: rust
$1" --json=stream "${@:2}"
}

# path<TAB>kind<TAB>start<TAB>end (1-based), in file order.
hits=$(scan "$rule" "$@" | jq -r '[.file, (.text | capture("^(?:(?:pub(?:\\([a-z]+\\))?|async|const|unsafe|extern \"C\"|default) )*(?<k>[a-z_!]+)").k // "item"), .range.start.line + 1, .range.end.line + 1] | @tsv' | sort -t$'\t' -k1,1 -k3,3n)
[[ -n $hits ]] || { echo "item.sh: no item named $name in $* (exit 1 means a name is missing; items found for other names are printed above; PATH is optional, the default searches every crate of scripts/units.tsv; a module path is not a name)" >&2; exit 1; }

while IFS=$'\t' read -r file kind start end; do
  # Take in the doc comment and attributes above the item.
  while ((start > 1)); do
    prev=$(sed -n "$((start - 1))p" "$file")
    [[ $prev =~ ^[[:space:]]*(///|#\[|#!\[) ]] || break
    ((start--))
  done
  in=$(scan "rule: { kind: impl_item }" "$file" |
    jq -r --argjson s "$start" --argjson e "$end" \
      'select(.range.start.line + 1 < $s and .range.end.line + 1 >= $e) | .text | split("{")[0] | gsub("\\s+$"; "")' | tail -n1)
  if ((range)); then
    # The Read hook refuses a limit over 150: split a long item into windows.
    for ((from = start; from <= end; from += 150)); do
      len=$((end - from + 1))
      ((len > 150)) && len=150
      echo "$file offset=$from limit=$len${in:+  ($in)}"
    done
    continue
  fi
  echo "== $file:$start-$end${in:+ ($in)}"
  if ((end - start + 1 > BIG)) && [[ $kind =~ ^(impl|trait|mod)$ ]]; then
    # Outline: the head up to its brace, then each inner item and its lines.
    awk -v s="$start" 'NR >= s { printf "%6d\t%s\n", NR, $0; if (/\{/) exit }' "$file"
    scan "rule: { any: [{ kind: function_item }, { kind: const_item }, { kind: type_item }, { kind: function_signature_item }] }" "$file" |
      jq -r --argjson s "$start" --argjson e "$end" \
        'select(.range.start.line + 1 > $s and .range.end.line + 1 < $e) | "  \(.range.start.line + 1)-\(.range.end.line + 1)\t\(.text | split("\n")[0] | sub("\\s*\\{\\s*$"; ""))"'
    echo "  (outline: $((end - start + 1)) lines; scripts/item.sh ${owner:-$name}::NAME for one)"
  else
    awk -v s="$start" -v e="$end" 'NR >= s && NR <= e { printf "%6d\t%s\n", NR, $0 }' "$file"
  fi
done <<<"$hits"
