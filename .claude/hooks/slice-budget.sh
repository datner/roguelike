#!/usr/bin/env bash
# PreToolUse(all tools) hook: guards for each Slice agent run (docs/plans/slice-guards.md).
# A subagent's hook input carries `agent_id` and `agent_type` (absent in the main
# session), so any other caller passes untouched. Every call counts, blocked ones
# included. The tier comes from the model of the last assistant message in the
# agent's own transcript (haiku mechanical, sonnet development, opus design); with
# no model to read, the development limits apply. Why: a Slice agent made 102 calls
# against a budget of 80 and committed anyway; Haiku thrashes (orients for long,
# repeats calls) and any tier wanders into the cargo registry. So: Haiku is stopped
# by signs of thrashing, every tier by repeats and tangents, and the count caps
# effort only for Sonnet and Opus.
# State: one directory per agent id under $SLICE_BUDGET_STATE (default
# $TMPDIR/slice-budget). Each block is logged as a JSON line to $SLICE_GUARDS_LOG
# (default .claude/state/slice-guards.jsonl, gitignored). Fails open on odd input.
input=$(cat) || exit 0
command -v jq >/dev/null || exit 0
read -r id type tool < <(jq -r '[.agent_id // "", .agent_type // "", .tool_name // ""] | @tsv' <<<"$input" 2>/dev/null) || exit 0
[[ $type == Slice && -n $id ]] || exit 0

root="${SLICE_BUDGET_STATE:-${TMPDIR:-/tmp}/slice-budget}"
dir="$root/${id//[^A-Za-z0-9_-]/_}"
mkdir -p "$dir" 2>/dev/null || exit 0
log="${SLICE_GUARDS_LOG:-$(cd "$(dirname "$0")/.." 2>/dev/null && pwd)/state/slice-guards.jsonl}"

# Parallel tool calls run this hook at once; unlocked, one reads `n` while
# another has truncated it and the count restarts at 1. After about a second
# of waiting, count unlocked: a stale lock must not stop the agent.
for _ in {1..50}; do
  if mkdir "$dir/lock" 2>/dev/null; then
    trap 'rmdir "$dir/lock" 2>/dev/null' EXIT
    break
  fi
  sleep 0.02
done

hash() { printf '%s' "$1" | cksum | cut -d' ' -f1; }

# A call that returned no result (OpenCode's `opencode-pty request timed out`) is
# not a repeat when the agent retries it: the OpenCode plugin sends this event
# (never Claude Code, whose failed commands, a red `cargo check` included, stay
# repeats) and the call's key leaves the memory. It is not a call, so not counted.
if [[ $(jq -r '.hook_event_name // ""' <<<"$input" 2>/dev/null) == ToolNoResult ]]; then
  if [[ $tool == Bash ]]; then
    key=$(hash "$(jq -r '.tool_input.command // empty' <<<"$input" 2>/dev/null)")
    mem="$dir/cmds"
  else
    file=$(jq -r '.tool_input.file_path // empty' <<<"$input" 2>/dev/null)
    fstat=$(stat -c '%s %Y' "$file" 2>/dev/null || stat -f '%z %m' "$file" 2>/dev/null)
    key=$(hash "$file:$(jq -r '[.tool_input.offset // "", .tool_input.limit // ""] | @tsv' <<<"$input" 2>/dev/null):$fstat")
    mem="$dir/reads"
  fi
  if grep -qxF "$key" "$mem" 2>/dev/null; then
    grep -vxF "$key" "$mem" >"$mem.new" 2>/dev/null
    mv "$mem.new" "$mem" 2>/dev/null
  fi
  exit 0
fi

n=$(cat "$dir/n" 2>/dev/null)
[[ $n =~ ^[0-9]+$ ]] || n=0
n=$((n + 1))
printf '%s\n' "$n" >"$dir/n" 2>/dev/null

# Handing the report back is always allowed.
[[ $tool == SubagentHandback ]] && exit 0

# The tier, from the agent's own transcript.
tp=$(jq -r '.agent_transcript_path // empty' <<<"$input" 2>/dev/null)
if [[ -z $tp ]]; then
  mp=$(jq -r '.transcript_path // empty' <<<"$input" 2>/dev/null)
  [[ -n $mp ]] && tp="${mp%.jsonl}/subagents/agent-$id.jsonl"
fi
model=""
if [[ -n $tp && -r $tp ]]; then
  model=$(jq -r 'select(.type == "assistant") | .message.model // empty | select(. != "<synthetic>")' "$tp" 2>/dev/null | tail -1)
fi
case $model in
*haiku*) tier=mechanical ;;
*opus*) tier=design ;;
*) tier=development ;;
esac

block() { # GUARD MESSAGE
  # The directory first: a failed `>>` prints before `2>/dev/null` applies.
  mkdir -p "$(dirname "$log")" 2>/dev/null && jq -nc --arg t "$(date -u +%FT%TZ)" --arg a "$id" --arg m "${model:-unknown}" --arg g "$1" --argjson n "$n" \
    '{time: $t, agent: $a, model: $m, guard: $g, call: $n}' >>"$log"
  echo "Blocked: $2" >&2
  exit 2
}
cmd=$(jq -r '.tool_input.command // empty' <<<"$input" 2>/dev/null)
file=$(jq -r '.tool_input.file_path // empty' <<<"$input" 2>/dev/null)

# An edit resets the repeated-command memory and ends orientation.
case $tool in
Edit | Write | MultiEdit | NotebookEdit | mcp__basic-memory__bm_write | mcp__basic-memory__bm_edit)
  : >"$dir/edited"
  : >"$dir/cmds"
  ;;
esac

# A compile or the check ends the "edited but never compiled" nudge.
[[ $tool == Bash && $cmd =~ (cargo[[:space:]]+(check|build|test|clippy)|check\.sh) ]] && : >"$dir/compiled"

# Runaway ceilings.
if ((n > 120)); then
  block ceiling "$n tool calls, past the largest budget (design 120). Stop now: commit nothing, and report Status: blocked: tier with what is done and what is not."
fi
if [[ $tier == mechanical ]] && ((n > 80)); then
  block ceiling "$n tool calls, past the runaway ceiling (80). Stop now: commit nothing, and report Status: blocked: tier with what is done, what is not and what made it hard."
fi
if [[ $tier != design ]] && ((n > 80)) && [[ $tool == Bash && $cmd =~ (^|[^[:alnum:]_-])git[[:space:]]+(-[^[:space:]]+[[:space:]]+)*commit([[:space:]]|$) ]]; then
  block commit "git commit at call $n, past the $tier budget (80). Commit nothing and report Status: blocked: tier with what is done, what is not and what made it hard."
fi

# Orientation: Haiku with no edit by call 20.
if [[ $tier == mechanical ]] && ((n >= 20)) && [[ ! -e $dir/edited ]]; then
  block orientation "no edit by call 20: report blocked: tier, naming what you could not find."
fi

# Repetition, every tier.
if [[ $tool == Read && -n $file ]]; then
  # The file's size and mtime are part of the key: a growing file (background output) may be read again.
  fstat=$(stat -c '%s %Y' "$file" 2>/dev/null || stat -f '%z %m' "$file" 2>/dev/null)
  key=$(hash "$file:$(jq -r '[.tool_input.offset // "", .tool_input.limit // ""] | @tsv' <<<"$input" 2>/dev/null):$fstat")
  if grep -qxF "$key" "$dir/reads" 2>/dev/null; then
    block repeat-read "you already read this range; use what you have."
  fi
  echo "$key" >>"$dir/reads"
elif [[ $tool == Bash && -n $cmd ]]; then
  key=$(hash "$cmd")
  if tail -10 "$dir/cmds" 2>/dev/null | grep -qxF "$key"; then
    block repeat-bash "nothing changed since you ran this; change something first or move on."
  fi
  echo "$key" >>"$dir/cmds"
fi

# Tangents, every tier: the first 3 outside reads pass (moved APIs live in the registry).
target="$file"
[[ $tool == Bash ]] && target="$cmd"
if [[ $tool == Read || $tool == Bash ]] && [[ $target =~ (\.cargo/registry|\.rustup|/nix/store|(^|[^[:alnum:]_-])target/) ]]; then
  o=$(cat "$dir/outside" 2>/dev/null)
  [[ $o =~ ^[0-9]+$ ]] || o=0
  o=$((o + 1))
  printf '%s\n' "$o" >"$dir/outside"
  if ((o > 3)); then
    block tangent "outside read number $o: a tangent. Put the question under Open and go on without it, or report blocked."
  fi
fi

if ((n % 10 == 0)); then
  case $tier in
  mechanical) lim="mechanical: no edit by call 20, a repeated call, a 4th outside read, or 80 calls stops you" ;;
  design) lim="design: 120 calls; repeated calls and a 4th outside read are blocked" ;;
  *) lim="development: 80 calls, git commit refused past 80; repeated calls and a 4th outside read are blocked" ;;
  esac
  msg="Budget: $n calls used; your tier is $lim. Blocked calls count."
  budget=80
  [[ $tier == design ]] && budget=120
  if ((n >= budget - 20)) && [[ $tier != mechanical ]]; then
    msg="$msg $((budget - n)) left. If nothing has compiled yet, run cargo check -q now. At $((budget - 4)) calls stop and report blocked: tier, counting every call after this line in your report's Calls figure."
  fi
  if [[ $tier == development ]] && ((n == 40 || n == 50)); then
    msg="$msg At call 55, if check.sh --changed is not green, stop and report blocked: tier."
  fi
  if [[ -e $dir/edited && ! -e $dir/compiled ]]; then
    msg="$msg You have edited without running cargo yet: cargo check -q 2>&1 | tail -30."
  fi
  jq -n --arg m "$msg" '{hookSpecificOutput: {hookEventName: "PreToolUse", additionalContext: $m}}'
fi
exit 0
