#!/usr/bin/env bash
# PreToolUse(Bash) hook: a `git commit` may not leave a regeneration behind. check.sh rewrites
# docs/MAP.md and plans' `status`/`open_slices` frontmatter; agents staged only their own paths,
# so those rewrites sat unstaged and showed up later as the owner's changes (7fe5133, be684a9).
cmd=$(jq -r '.tool_input.command // empty' 2>/dev/null) || exit 0
[[ ${cmd%%$'\n'*} =~ (^|[[:space:]\;\&\|])git[[:space:]]+(-C[[:space:]]+[^[:space:]]+[[:space:]]+)?commit([[:space:]]|$) ]] || exit 0
cd "${CLAUDE_PROJECT_DIR:-$PWD}" || exit 0

stale=()
git diff --quiet -- docs/MAP.md || stale+=(docs/MAP.md)
# A plan whose unstaged change is only generated frontmatter lines.
while IFS= read -r plan; do
  lines=$(git diff -U0 -- "$plan" | rg '^[+-]' | rg -v '^(\+\+\+|---) ')
  [[ -n $lines && -z $(rg -v '^[+-](status|open_slices):' <<<"$lines") ]] && stale+=("$plan")
done < <(git diff --name-only -- 'docs/plans/*.md')

# The hook runs before the call, so a path the same call stages (`git add … && git commit`) is fine.
left=()
for p in "${stale[@]}"; do [[ $cmd == *"$p"* ]] || left+=("$p"); done
stale=("${left[@]}")
((${#stale[@]})) || exit 0
echo "Blocked: check.sh regenerated ${stale[*]} and it is unstaged; this commit would leave it behind as a stray change. Stage it with your change: git add ${stale[*]}" >&2
exit 2
