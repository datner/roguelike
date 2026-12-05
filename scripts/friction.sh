#!/usr/bin/env bash
# scripts/friction.sh — how often agents trip on the hooks, from Claude Code's
# transcripts of this project and OpenCode's sessions (main sessions and their
# subagents).
#
#   scripts/friction.sh [N]            the last N sessions of each harness (default
#                                      5): one row each, then blocks per hook over
#                                      all of them; sym: definition rgs (blocked
#                                      or noted; OpenCode counts blocked only),
#                                      chain: mean search calls right after one
#   scripts/friction.sh --blocks [N]   every blocked command in them, by hook
#   scripts/friction.sh --session ID   one session (an id prefix is enough);
#                                      Claude's first, else OpenCode's (ses_…)
#
# Why: a hook or tool change is judged by whether blocks went down, not by how
# the last session felt. Blocks are tool results refused by a PreToolUse hook;
# other errors (an Edit that missed, a failing command) count as errors only.
# OpenCode's refusals come from .claude/state/opencode-blocks.jsonl (main
# checkout), matched to the export's tool errors; its sessions come from
# `opencode session export`, read-only.
set -euo pipefail

# Both sources are found from the main checkout, whichever checkout this runs
# in: a worktree has its own transcript slug, but OpenCode's plugin writes the
# refusal log in the main checkout and `opencode session list` is per project.
main=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
dir="$HOME/.claude/projects/$(tr / - <<<"$main")"
blocks_file="$main/.claude/state/opencode-blocks.jsonl"

mode=table n=5 only=
while (($#)); do
  case $1 in
    --blocks) mode=blocks ;;
    --session) only=$2; shift ;;
    [0-9]*) n=$1 ;;
    *) sed -n '2,12s/^# \{0,1\}//p' "$0" >&2; exit 2 ;;
  esac
  shift
done

# OpenCode: `opencode session export` is mapped onto Claude's transcript shape
# (assistant tool_use, user tool_result with is_error) in a temp tree laid out
# like a Claude project dir, so the filters below read both alike. A tool error
# the plugin logged as a refusal (same session and message) gets the refusing
# hook's `hooks/NAME.sh` appended, as Claude's own result text carries it.
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
blocks_json=$({ jq -s '.' "$blocks_file" 2>/dev/null; } || echo '[]')
[[ -n $blocks_json ]] || blocks_json='[]'

# The refusing hook of a log line: the plugin writes `hook`; lines from before
# it did are told by their message, each of which one hook script owns.
hook_of='
  def hook_of: .hook // (.message | if test("is a read of it|go alone in a Bash|context of") then "block-bash-file-reads"
    elif test("knowledge base first") then "kb-first"
    elif test("nothing changed since|Budget") then "slice-budget"
    elif test("regenerated docs/MAP") then "block-unstaged-generated"
    elif test("through the shell") then "block-shell-edits"
    elif test("lines a Read") then "limit-source-reads"
    elif test("is not allowed here") then "block-opencode-denied"
    elif test("stages more than") then "block-git-add-dirs"
    else "unknown" end);'

oc_norm=$hook_of'
  def tool: {shell: "Bash", read: "Read", edit: "Edit", write: "Write", grep: "Grep", glob: "Glob", patch: "Edit", subagent: "Task"};
  def sec: (. / 1000 | floor | todate);
  .info.id as $sid
  | .messages[] | select(.type == "assistant")
  | ([.content[]? | select(.type == "tool")] ) as $tools
  | {type: "assistant", timestamp: (.time.created | sec),
     message: {model: .model.id, content: [$tools[] | {type: "tool_use", id, name: (tool[.name] // .name),
       input: (.state.input // {} | if .path then . + {file_path: .path} else . end)}]}},
    ($tools[] | select(.state.status == "error") | .state.error.message as $m
      | ($blocks | map(select(.session == $sid and .message == $m)) | first) as $b
      | {type: "user", message: {content: [{type: "tool_result", tool_use_id: .id, is_error: true,
          content: ($m + (if $b then " [hooks/\($b | hook_of).sh]" else "" end))}]}})'

# One session and its subagents (found through the main one's `subagent` calls)
# into $2 and ${2%.jsonl}/subagents/, the layout files_of reads.
oc_load() {
  local id=$1 out=$2 sub=${2%.jsonl}/subagents cur raw child dest seen=" "
  local queue=("$id")
  mkdir -p "$sub"
  while ((${#queue[@]})); do
    cur=${queue[0]}
    queue=("${queue[@]:1}")
    [[ $seen == *" $cur "* ]] && continue
    seen+="$cur "
    raw=$(opencode session export "$cur" 2>/dev/null) || continue
    dest=$sub/$cur.jsonl
    [[ $cur == "$id" ]] && dest=$out
    jq -c --argjson blocks "$blocks_json" "$oc_norm" <<<"$raw" >"$dest" 2>/dev/null || continue
    while read -r child; do
      [[ -n $child ]] && queue+=("$child")
    done < <(jq -r '.. | objects | select(.name? == "subagent") | .state.metadata.sessionID? // empty' <<<"$raw")
  done
  [[ -s $out ]]
}

have_oc=
command -v opencode >/dev/null && have_oc=1

# "mtime<space>path" per session, newest first after the sort.
claude_sessions() {
  [[ -d $dir ]] || return 0
  if [[ -n $only ]]; then
    fd -d1 -e jsonl "^$only" "$dir" | head -n1 | sed 's/^/0 /'
  else
    # fd has no sort.
    fd -d1 -e jsonl . "$dir" -x stat -c '%Y %n' | sort -rn | head -n "$n"
  fi
}
oc_sessions() {
  [[ -n $have_oc ]] || return 0
  local list id upd
  list=$(opencode session list --format json -n 1000 2>/dev/null) || return 0
  if [[ -n $only ]]; then
    # A prefix of a top-level session, or a full id (a subagent's, say).
    id=$(jq -r --arg p "$only" 'map(select(.id | startswith($p)) | .id) | first // empty' <<<"$list")
    # A subagent is not in the list; the refusal log knows the ones that were refused.
    [[ -n $id ]] || id=$(jq -r --arg p "$only" 'map(select(.session | startswith($p)) | .session) | first // empty' <<<"$blocks_json")
    [[ -n $id ]] || { [[ $only == ses_* ]] && id=$only; }
    [[ -n $id ]] && oc_load "$id" "$tmp/$id.jsonl" && echo "0 $tmp/$id.jsonl"
    return 0
  fi
  jq -r --argjson n "$n" '.[:$n][] | "\(.id) \(.updated / 1000 | floor)"' <<<"$list" | while read -r id upd; do
    oc_load "$id" "$tmp/$id.jsonl" && echo "$upd $tmp/$id.jsonl"
  done
}

claude=$(claude_sessions)
if [[ -n $only && -n $claude ]]; then
  sessions=$(cut -d' ' -f2- <<<"$claude")
else
  sessions=$({ echo "$claude"; oc_sessions; } | grep . | sort -rn | cut -d' ' -f2-) || true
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
# The log covers every OpenCode session, the table only the ones listed above.
jq -r "$hook_of"'"opencode-blocks.jsonl: \(length) refusals logged in all, \(map(hook_of) | group_by(.) | map("\(.[0]) \(length)") | join(", "))"' <<<"$blocks_json"
