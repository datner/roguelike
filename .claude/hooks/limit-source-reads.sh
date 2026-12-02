#!/usr/bin/env bash
# .claude/hooks/limit-source-reads.sh
# PreToolUse(Read): block whole-file reads of large Rust files; cap window size.
input=$(cat) || exit 0
command -v jq >/dev/null || exit 0

path=$(jq -r '.tool_input.file_path // empty' <<<"$input")
limit=$(jq -r '.tool_input.limit // empty' <<<"$input")
[[ -n "$path" && -f "$path" && "$path" == *.rs ]] || exit 0

max=150
lines=$(wc -l <"$path" | tr -d ' ')

if [[ -n "$limit" && "$limit" -gt "$max" ]]; then
  echo "Blocked: limit $limit is over $max lines a Read. Take the window from scripts/item.sh --range NAME $path (offset and limit for one item), or Read at most $max lines from an rg -n line." >&2
  exit 2
fi
if [[ -z "$limit" && "$lines" -gt "$max" ]]; then
  echo "Blocked: $path is $lines lines. To read one item: scripts/item.sh NAME $path prints exactly it (Type::method for a method); before an Edit, scripts/item.sh --range NAME $path gives the offset and limit to Read. Otherwise find the place with LSP documentSymbol, rg -n or scripts/map.sh --sigs $path and Read with limit <= $max." >&2
  exit 2
fi
exit 0
