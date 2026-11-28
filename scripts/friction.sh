#!/usr/bin/env bash
# scripts/friction.sh — how often agents trip on the hooks, from Claude Code's
# transcripts of this project (main sessions and their subagents).
#
#   scripts/friction.sh [N]            the last N sessions (default 5): one row
#                                      each, then blocks per hook over all of them
#   scripts/friction.sh --blocks [N]   every blocked command in them, by hook
#   scripts/friction.sh --session ID   one session (an id prefix is enough)
#
# Why: a hook or tool change is judged by whether blocks went down, not by how
# the last session felt. Blocks are tool results refused by a PreToolUse hook;
# other errors (an Edit that missed, a failing command) count as errors only.
set -euo pipefail

dir="$HOME/.claude/projects/$(git rev-parse --show-toplevel | tr / -)"
[[ -d $dir ]] || { echo "friction.sh: no transcripts at $dir" >&2; exit 1; }

mode=table n=5 only=
while (($#)); do
  case $1 in
    --blocks) mode=blocks ;;
    --session) only=$2; shift ;;
    [0-9]*) n=$1 ;;
    *) sed -n '2,10s/^# \{0,1\}//p' "$0" >&2; exit 2 ;;
  esac
  shift
done

if [[ -n $only ]]; then
  sessions=$(fd -d1 -e jsonl "^$only" "$dir" | head -n1)
else
  # Newest first by modification time; fd has no sort.
  sessions=$(fd -d1 -e jsonl . "$dir" -x stat -c '%Y %n' | sort -rn | head -n "$n" | cut -d' ' -f2-)
fi
[[ -n $sessions ]] || { echo "friction.sh: no session matches" >&2; exit 1; }

# One session's files: the main transcript and its subagents'.
files_of() { echo "$1"; fd -e jsonl . "${1%.jsonl}/subagents" 2>/dev/null || true; }

if [[ $mode == blocks ]]; then
  while read -r s; do
    echo "== $(basename "$s" .jsonl | cut -c1-8)"
    files_of "$s" | while read -r f; do
      jq -rs '
        (map(select(.type == "assistant") | .message.content[]? | select(.type == "tool_use"))
          | map({key: .id, value: (.input.command // .input.file_path // (.input | tostring))}) | from_entries) as $in
        | .[] | select(.type == "user") | .message.content[]?
        | select(.type == "tool_result" and .is_error == true)
        | (.content | if type == "array" then map(.text? // "") | join(" ") else . end) as $t
        | ($t | capture("hooks/(?<h>[a-z0-9-]+)\\.sh").h) as $h
        | "\($h)\t\($in[.tool_use_id] // "?" | gsub("\n"; " ⏎ ") | .[0:220])"' "$f"
    done | sort
  done <<<"$sessions"
  exit 0
fi

printf '%-8s %-16s %-17s %6s %6s %6s %6s %6s  %s\n' session date model agents calls errors blocks /100 "top hook"
all=
while read -r s; do
  row=$(files_of "$s" | xargs jq -s '
    {
      date: (map(.timestamp // empty) | first // "?" | .[0:16]),
      model: (map(select(.type == "assistant") | .message.model // empty) | first // "?"),
      calls: [.[] | select(.type == "assistant") | .message.content[]? | select(.type == "tool_use")] | length,
      errs: [.[] | select(.type == "user") | .message.content[]?
        | select(.type == "tool_result" and .is_error == true)
        | (.content | if type == "array" then map(.text? // "") | join(" ") else . end)]
    }
    | .blocks = [.errs[] | capture("hooks/(?<h>[a-z0-9-]+)\\.sh").h]')
  agents=$(($(files_of "$s" | wc -l) - 1))
  jq -r --arg id "$(basename "$s" .jsonl | cut -c1-8)" --arg a "$agents" '
    [$id, .date, (.model | sub("^claude-"; "")), $a, .calls, (.errs | length), (.blocks | length),
     (if .calls > 0 then (.blocks | length) * 1000 / .calls | round / 10 else 0 end),
     (.blocks | group_by(.) | map({h: .[0], n: length}) | max_by(.n) // {h: "-", n: 0} | "\(.h) \(.n)")]
    | "\(.[0]|.[0:8]) \(.[1]) \(.[2]|.[0:17]) \(.[3]) \(.[4]) \(.[5]) \(.[6]) \(.[7]) \(.[8])"' <<<"$row" |
    awk '{ printf "%-8s %-16s %-17s %6s %6s %6s %6s %6s  %s %s\n", $1, $2, $3, $4, $5, $6, $7, $8, $9, $10 }'
  all+=$(jq -r '.blocks[]' <<<"$row")$'\n'
done <<<"$sessions"

echo
echo "blocks per hook:"
grep -v '^$' <<<"$all" | sort | uniq -c | sort -rn || echo "  none"
