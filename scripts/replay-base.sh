#!/usr/bin/env bash
# replay-base.sh NAME COMMIT: make branch replay/NAME, the tree before COMMIT
# with today's harness, to build a finished slice again. Touches no checkout.
set -euo pipefail
(($# == 2)) || { echo "usage: replay-base.sh NAME COMMIT" >&2; exit 2; }
cd "$(git rev-parse --show-toplevel)"
harness=(.claude .opencode opencode.jsonc .mcp.json .gitignore)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export GIT_INDEX_FILE="$tmp/index"
git read-tree "$2^"
git rm -r -q -f --cached --ignore-unmatch "${harness[@]}"
git ls-tree -r HEAD -- "${harness[@]}" | git update-index --index-info
commit=$(git commit-tree "$(git write-tree)" -p "$2^" -m "replay base $1")
git branch -f "replay/$1" "$commit"
echo "replay/$1 $commit"
