#!/usr/bin/env bash
# PreToolUse(all tools) hook: counts the tool calls of each Slice agent run,
# blocked calls included, and enforces Slice.md rule 6. A subagent's hook input
# carries `agent_id` and `agent_type` (absent in the main session), so any
# other caller passes untouched. Why: a Slice agent made 102 calls against a
# budget of 80, committed anyway and never said so; the rule was written down
# and ignored, so it is counted here. The tier is not in the input, so the
# reminder names all three budgets. State lives outside the repo, one file per
# agent id. Fails open on odd input.
input=$(cat) || exit 0
command -v jq >/dev/null || exit 0
read -r id type tool < <(jq -r '[.agent_id // "", .agent_type // "", .tool_name // ""] | @tsv' <<<"$input" 2>/dev/null) || exit 0
[[ $type == Slice && -n $id ]] || exit 0

dir="${TMPDIR:-/tmp}/slice-budget"
mkdir -p "$dir" 2>/dev/null || exit 0
f="$dir/${id//[^A-Za-z0-9_-]/_}"
n=$(cat "$f" 2>/dev/null)
[[ $n =~ ^[0-9]+$ ]] || n=0
n=$((n + 1))
printf '%s\n' "$n" >"$f" 2>/dev/null

# Handing the report back is always allowed.
[[ $tool == SubagentHandback ]] && exit 0

if ((n > 120)); then
  echo "Blocked: $n tool calls, past the largest budget (design 120). Stop now: commit nothing, and report Status: blocked: tier with what is done and what is not." >&2
  exit 2
fi
if ((n > 80)); then
  cmd=$(jq -r '.tool_input.command // empty' <<<"$input" 2>/dev/null)
  if [[ $tool == Bash && $cmd =~ (^|[^[:alnum:]_-])git[[:space:]]+(-[^[:space:]]+[[:space:]]+)*commit([[:space:]]|$) ]]; then
    echo "Blocked: git commit at call $n, past the development budget (80). Unless your slice is design-tier (budget 120), commit nothing and report Status: blocked: tier with what is done, what is not and what made it hard." >&2
    exit 2
  fi
fi
if ((n % 10 == 0)); then
  msg="Budget: $n calls used; development is 80, mechanical 40, design 120. Blocked calls count."
  jq -n --arg m "$msg" '{hookSpecificOutput: {hookEventName: "PreToolUse", additionalContext: $m}}'
fi
exit 0
