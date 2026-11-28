#!/usr/bin/env bash
# PreToolUse(Bash) hook: stage exact paths, never a sweep. Blocks `git add -A`,
# `--all`, `.` and any directory. Why: a Slice agent ran `git add -A front game
# gui docs` while another agent was committing to the same tree, and a directory
# stages that agent's files too.
cmd=$(jq -r '.tool_input.command // empty' 2>/dev/null) || exit 0
[[ $cmd == *'git'*'add'* ]] || exit 0
# Heredoc bodies are data; keep only the line that opens one.
[[ $cmd == *'<<'* ]] && cmd=${cmd%%$'\n'*}
base=${CLAUDE_PROJECT_DIR:-$PWD}

# One `git add` per command segment; quotes are dropped so `"game"` is `game`.
while IFS= read -r seg; do
  [[ $seg =~ ^[[:space:]]*git[[:space:]]+(-C[[:space:]]+[^[:space:]]+[[:space:]]+)?add([[:space:]]|$) ]] || continue
  seg=${seg//[\"\']/}
  read -ra words <<<"$seg"
  past=0
  for w in "${words[@]}"; do
    [[ $w == add ]] && past=1 && continue
    ((past)) || continue
    case $w in
    --all | -A | -[a-zA-Z]*A*) bad=$w ;;
    --*) ;;
    -*) ;;
    . | ./ | .. | */) bad=$w ;;
    *) [[ -d $base/$w || -d $w ]] && bad=$w ;;
    esac
    [[ -n ${bad:-} ]] && break 2
  done
done < <(sed -E 's/(\|\||&&|;|\|)/\n/g' <<<"$cmd")

[[ -n ${bad:-} ]] || exit 0
echo "Blocked: \`git add $bad\` stages more than you changed (and another agent's files, if one shares the tree). Stage exact paths from \`git status --short\`: git add path/one path/two. Rewording this to get past the hook is the same violation." >&2
exit 2
