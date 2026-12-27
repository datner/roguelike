#!/usr/bin/env bash
# scripts/friction.sh — how often agents trip on the hooks, from Claude Code's
# transcripts of this project.
#
#   scripts/friction.sh [N]            the last N sessions (default 5): one row
#                                      each, then blocks per hook; sym: definition
#                                      rgs (blocked or noted), chain: mean search
#                                      calls right after one
#   scripts/friction.sh --blocks [N]   every blocked command in them, by hook
#   scripts/friction.sh --session ID   one session (an id prefix is enough)
#   scripts/friction.sh --pi [DAYS]    pi's transcripts of the last DAYS (default
#                                      14), worktrees and calls inside codemode
#                                      included: blocks per kind, scripts lost to
#                                      a nested block, and the guards' rewrites
#                                      and notes per rule
#
# Why: a hook or tool change is judged by whether blocks went down, not by how
# the last session felt. Blocks are tool results refused by a PreToolUse hook;
# other errors (an Edit that missed, a failing command) count as errors only.
set -euo pipefail

# Found from the main checkout, whichever checkout this runs in: a worktree has
# its own transcript slug.
main=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
dir="$HOME/.claude/projects/$(tr / - <<<"$main")"

mode=table n=5 only=
while (($#)); do
  case $1 in
    --blocks) mode=blocks ;;
    --pi) mode=pi; [[ ${2:-} =~ ^[0-9]+$ ]] && { n=$2; shift; } || n=14 ;;
    --session) only=$2; shift ;;
    [0-9]*) n=$1 ;;
    *) sed -n '2,10s/^# \{0,1\}//p' "$0" >&2; exit 2 ;;
  esac
  shift
done

# pi keeps its own transcripts, one directory per checkout (worktrees too), and
# its guards (.pi/extensions/guards.ts) refuse without naming a hook file, so
# blocks are told apart by their message. A call inside a codemode script is no
# transcript entry: it is in the script result's nestedCalls.
if [[ $mode == pi ]]; then
  name=$(basename "$main")
  # A session file is named by its start time; mtimes move when pi touches old ones.
  since=$(date -u -d "$n days ago" +%Y-%m-%dT%H 2>/dev/null || date -u -v-"${n}"d +%Y-%m-%dT%H)
  files=$(fd -e jsonl . "$HOME/.pi/agent/sessions" | grep -F -- "$name" |
    awk -v s="$since" '{ f = $0; sub(/.*\//, "", f); if (substr(f, 1, 13) >= s) print }' || true)
  [[ -n $files ]] || { echo "friction.sh: no pi session in the last $n days" >&2; exit 1; }
  xargs jq -s -r '
    def kind: if test("symbol lookup by rg") then "symbol-rg"
      elif test("rg context") then "rg-context"
      elif test("item.sh and scripts/map.sh go alone") then "item.sh-alone"
      elif test("on a file is a read of it") then "file-read"
      elif test("edits files through the shell|a redirect into") then "shell-edit"
      elif test("stages more than you changed") then "git-add"
      elif test("calls since the owner|subagent budget") then "main-budget"
      elif test("no edit to a project file by call|tool calls, past") then "builder-budget"
      elif test("^Blocked") then "other-block" else empty end;
    def text: if type == "array" then map(.text? // "") | join(" ") else (. // "") end;
    [.[] | select(.type == "message") | .message] as $m
    | ([$m[] | select(.role == "assistant") | .content[]? | select(.type == "toolCall")] | length) as $direct
    | [$m[] | select(.role == "toolResult") | .nestedCalls.calls[]?] as $nested
    | [$m[] | select(.role == "toolResult" and .isError) | .content | text | kind] as $db
    | [$nested[] | select(.status == "error") | .error // "" | kind] as $nb
    | [$m[] | select(.role == "toolResult" and .toolName == "codemode" and .isError)
        | select(.content | text | test("Blocked|calls since|no edit to a project"))] as $lost
    | [.[] | select(.type == "custom" and .customType == "guards" and .data.kind == "rewrite") | .data] as $rw
    | [.[] | select(.type == "custom" and .customType == "guards" and .data.kind == "note") | .data.rule] as $notes
    | ($direct + ($nested | length)) as $calls
    | "calls: \($calls) (\($nested | length) inside codemode)",
      "blocks: \(($db + $nb) | length) (\($nb | length) inside codemode), \(if $calls > 0 then (($db + $nb) | length) * 1000 / $calls | round / 10 else 0 end) per 100 calls",
      "scripts lost to a nested block: \($lost | length)",
      "rewrites: \($rw | length) (\([$rw[] | select(.nested)] | length) inside codemode)",
      "notes: \($notes | length)",
      ($notes | group_by(.) | map({r: .[0], n: length}) | sort_by(-.n) | .[] | "  \(.n) \(.r)"),
      "", "blocks per kind:",
      (($db + $nb) | group_by(.) | map("  \(length) \(.[0])") | sort_by(-(split(" ")[2] | tonumber? // 0)) | .[])
  ' <<<"$files" | { echo "pi sessions, last $n days: $(wc -l <<<"$files" | tr -d ' ')"; cat; }
  exit 0
fi

[[ -d $dir ]] || { echo "friction.sh: no session matches" >&2; exit 1; }
if [[ -n $only ]]; then
  sessions=$(fd -d1 -e jsonl "^$only" "$dir" | head -n1)
else
  # fd has no sort.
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

printf '%-8s %-16s %-17s %6s %6s %6s %6s %6s %5s %6s  %s\n' session date model agents calls errors blocks /100 sym chain "top hook"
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
  # A definition lookup by rg, blocked (before) or noted (since the hook became
  # a note), and the run of search calls (rg, Read) right after it: the
  # exploration lsp-for-symbols exists to end.
  sym=$(files_of "$s" | xargs jq -s '
    [.[] | select(.type == "assistant") | .message.content[]? | select(.type == "tool_use")
      | {id, k: (if .name == "Read" then "s"
          elif .name == "Bash" and ((.input.command // "") | test("(^|[;&|(]\\s*)(rg|grep)\\s"))
            and ((.input.command // "") | test("item\\.sh|map\\.sh") | not) then "s"
          else "o" end)}] as $uses
    | ([.[] | select(.type == "user") | .message.content[]?
        | select(.type == "tool_result" and .is_error == true and ((.content | tostring) | test("lsp-for-symbols")))
        | .tool_use_id]
      + [.[] | select(.type == "attachment" and .attachment.type == "hook_additional_context")
        | select(.attachment.content | tostring | test("Note \\(lsp-for-symbols\\)")) | .attachment.toolUseID])
    | map(. as $id | ($uses | map(.id) | index($id)) as $i | select($i != null)
        | ($uses[$i + 1:] | map(.k) | index("o") // length))
    | {n: length, chain: (if length > 0 then (add / length * 10 | round / 10) else "-" end)}')
  row=$(jq -s '.[0] + {sym: .[1]}' <(echo "$row") <(echo "$sym"))
  agents=$(($(files_of "$s" | wc -l) - 1))
  jq -r --arg id "$(basename "$s" .jsonl | cut -c1-8)" --arg a "$agents" '
    [$id, .date, (.model | sub("^claude-"; "")), $a, .calls, (.errs | length), (.blocks | length),
     (if .calls > 0 then (.blocks | length) * 1000 / .calls | round / 10 else 0 end),
     .sym.n, .sym.chain,
     (.blocks | group_by(.) | map({h: .[0], n: length}) | max_by(.n) // {h: "-", n: 0} | "\(.h) \(.n)")]
    | map(tostring) | join(" ")' <<<"$row" |
    awk '{ printf "%-8s %-16s %-17s %6s %6s %6s %6s %6s %5s %6s  %s %s\n", substr($1, 1, 8), $2, substr($3, 1, 17), $4, $5, $6, $7, $8, $9, $10, $11, $12 }'
  all+=$(jq -r '.blocks[]' <<<"$row")$'\n'
done <<<"$sessions"

echo
echo "blocks per hook:"
grep -v '^$' <<<"$all" | sort | uniq -c | sort -rn || echo "  none"
