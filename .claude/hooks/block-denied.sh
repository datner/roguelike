#!/usr/bin/env bash
# PreToolUse(Read|Bash) hook, run by pi's guards.ts: no `git push`, no `cargo run`,
# no reading what .claude/settings.json denies. Why: pi has no deny rules of its
# own, and Claude enforces its own. A push is the main session's alone: a dispatched
# builder has RL_TASK set (its rl-* profile) and may never push.
input=$(cat) || exit 0
cmd=$(jq -r '.tool_input.command // empty' <<<"$input" 2>/dev/null) || exit 0
file=$(jq -r '.tool_input.file_path // empty' <<<"$input" 2>/dev/null)

deny() {
  echo "Blocked: $1 is not allowed here. Do without it; if the task needs it, report \`blocked\`. Rewording this to get past the hook is the same violation." >&2
  exit 2
}

rel=${file#"${CLAUDE_PROJECT_DIR:-$PWD}"/}
case $rel in
target/* | .direnv/* | .remember/logs/* | Cargo.lock | flake.lock) deny "reading $rel" ;;
esac

# Heredoc bodies are data; keep only the line that opens one.
[[ $cmd == *'<<'* ]] && cmd=${cmd%%$'\n'*}
# Anywhere in a segment, so `direnv exec . git push` and `bash -c "git push"` count.
grep -qE '(^|[^[:alnum:]_-])git([[:space:]]+(-[cC][[:space:]]+[^[:space:]]+|--[[:alnum:]=./_-]+))*[[:space:]]+push([^[:alnum:]_-]|$)' <<<"$cmd" && [[ -n ${RL_TASK:-} ]] && deny "git push (a builder never pushes)"
grep -qE '(^|[^[:alnum:]_-])cargo([[:space:]]+\+[^[:space:]]+)?[[:space:]]+(run|r)([^[:alnum:]_-]|$)' <<<"$cmd" && deny "cargo run"
exit 0
