#!/usr/bin/env bash
# .claude/hooks/rq-for-data.sh
# PostToolUse(Bash): an rg, grep, fd, find or ls over data/ or fixtures/data/
# is a content lookup that `rq` answers in one call with the path:line an edit
# needs (docs/plans/rq.md). A note, never a refusal: `rq find` does not cover
# every text search yet, and the note is what changes the habit.
input=$(cat) || exit 0
command -v jq >/dev/null || exit 0

cmd=$(jq -r '.tool_input.command // empty' <<<"$input")
# A command that starts with rg/grep/fd/find/ls (or has one after a separator)
# and names a data path. `cargo rq ...` itself never matches the first word.
grep -qE '(^|[;&|][[:space:]]*)(rg|grep|egrep|fgrep|fd|find|ls)[[:space:]]' <<<"$cmd" || exit 0
grep -qE '(^|[[:space:]"'"'"'=])(\./)?(fixtures/)?data(/|[[:space:]"'"'"']|$)' <<<"$cmd" || exit 0

fx=
grep -q 'fixtures/data' <<<"$cmd" && fx='--fixtures '
if grep -qE '(^|[;&|][[:space:]]*)(fd|ls|find)[[:space:]]' <<<"$cmd"; then
  hint="cargo rq ${fx}names [GROUP] lists the groups or a group's keys; cargo rq ${fx}show NAME... prints entries by fuzzy name."
else
  hint="cargo rq ${fx}find TEXT (strings and comments, with path:line), cargo rq ${fx}refs NAME (who uses an id, data and Rust), cargo rq ${fx}has PART (entities with a part), cargo rq ${fx}show NAME."
fi
jq -n --arg c "Note (rq-for-data): that looked through the content files by hand. $hint An empty result names what is near. In codemode: tools.rq({command, args})." \
  '{hookSpecificOutput: {hookEventName: "PostToolUse", additionalContext: $c}}'
