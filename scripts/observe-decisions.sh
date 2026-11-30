#!/usr/bin/env bash
# One-off (plan plan-observations): turns each plan's `## Decisions` into basic-memory observation
# lines. Every top-level bullet or paragraph becomes one unwrapped `- [decision] …` line; nested
# lists stay as they are; a table or code block is dedented to column 0 under its line, after a
# blank line, so the wrapped-observation check (check.sh, step decisions) never sees it as a wrap.
# Rewrites the files in place; prints `path:line` for each line ending in `)` (basic-memory reads
# a trailing parenthetical as a context field), for the slice to fix by hand.
# Usage: observe-decisions.sh docs/plans/NAME.md...
set -euo pipefail

for f in "$@"; do
  out=() item='' para=0 in=0 fence=0 fence_indent=0
  flush() {
    [[ -n $item ]] || return 0
    # A lead paragraph (only a bold name, or ending in `:`) introduces the lines under it; it
    # states nothing on its own, so it stays plain text.
    if ((para)) && [[ $item =~ ^\*\*[^*]+\*\*$ || $item == *: ]]; then out+=("$item")
    elif [[ $item == \[* ]]; then out+=("- $item")
    else out+=("- [decision] $item"); fi
    item='' para=0
  }
  blank_before() { [[ ${#out[@]} -eq 0 || -z ${out[-1]} ]] || out+=(''); }
  while IFS= read -r line || [[ -n $line ]]; do
    if [[ $line =~ ^##[[:space:]] ]]; then
      ((in)) && flush && blank_before
      in=0
      [[ $line == '## Decisions'* ]] && in=1
      out+=("$line")
      continue
    fi
    if ((!in)); then out+=("$line"); continue; fi
    if ((fence)); then
      out+=("${line:fence_indent}")
      [[ $line =~ ^[[:space:]]*\`\`\` ]] && fence=0
      continue
    fi
    if [[ $line =~ ^([[:space:]]*)\`\`\` ]]; then
      flush; blank_before
      fence=1 fence_indent=${#BASH_REMATCH[1]}
      out+=("${line:fence_indent}")
      continue
    fi
    if [[ -z ${line//[[:space:]]/} ]]; then flush; out+=(''); continue; fi
    if [[ $line =~ ^[[:space:]]*\| ]]; then
      if [[ -n $item ]]; then flush; out+=(''); fi
      out+=("${line#"${line%%[![:space:]]*}"}")
      continue
    fi
    if [[ $line =~ ^#{3,}[[:space:]] ]]; then flush; out+=("$line"); continue; fi
    if [[ $line =~ ^(-|[0-9]+\.)[[:space:]]+(.*)$ ]]; then
      next=${BASH_REMATCH[2]}
      flush
      item=$next
      continue
    fi
    if [[ $line =~ ^[[:space:]]+(-|[0-9]+\.)[[:space:]] ]]; then flush; out+=("$line"); continue; fi
    if [[ -n $item ]]; then
      item+=" ${line#"${line%%[![:space:]]*}"}"
    elif [[ $line =~ ^[[:space:]] ]]; then
      out+=("$line")
    else
      item=$line para=1
    fi
  done <"$f"
  flush
  printf '%s\n' "${out[@]}" >"$f"
  rg -n --with-filename '^- \[[a-z-]+\] .*\)$' "$f" | cut -d: -f1,2 || true
done
