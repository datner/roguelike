#!/usr/bin/env bash
# Measures the knowledge base's search: scripts/kb-eval.tsv holds one question per
# line (`question<TAB>expected path<TAB>mode`, mode `observation` or `note`), and
# the first line `# floor: N` is the fewest hits that still passes.
#   scripts/kb-eval.sh   reindexes once, runs each question through `bm tool search`
#                        (top five), counts a hit when the expected path is among
#                        them, prints `miss: <question> (got: <top 3>)` per miss and
#                        `kb-eval: H/N`; exit 1 when H is below the floor.
# Tuning: KB_MIN_SIM=0.3 sets the search's minimum similarity, KB_PAGE_SIZE=3 the
# number of results counted (default 5).
# Run by `scripts/check.sh kb-eval` (and `full`), never by default: it measures the
# docs, which a code slice does not change.
set -euo pipefail
cd "$(dirname "$0")/.."

tsv=scripts/kb-eval.tsv
floor=$(sed -n 's/^# floor: *\([0-9]*\).*/\1/p' "$tsv" | head -1)
floor=${floor:-0}

bm reindex -p roguelike --search >/dev/null

hits=0
total=0
while IFS=$'\t' read -r question expected mode; do
  [[ -z $question || $question == \#* ]] && continue
  total=$((total + 1))
  paths=$(bm tool search "$question" --project roguelike --json --compact \
    --page-size "${KB_PAGE_SIZE:-5}" ${KB_MIN_SIM:+--min-similarity "$KB_MIN_SIM"} \
    --items "$mode" | jq -r '.results[].file_path')
  if grep -qxF "$expected" <<<"$paths"; then
    hits=$((hits + 1))
  else
    echo "miss: $question (got: $(head -3 <<<"$paths" | paste -sd, -))"
  fi
done <"$tsv"

echo "kb-eval: $hits/$total"
((hits >= floor)) || { echo "kb-eval: below the floor of $floor" >&2; exit 1; }
