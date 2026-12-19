#!/usr/bin/env bash
# scripts/units.sh [TSV] — the size and layer guard for the workspace's crates (ADR on game
# crates and layers, docs/plans/game-split.md). Reads scripts/units.tsv (crate, layer, max_lines,
# deps, why), one row per workspace member:
#   - Rust lines under <crate>/src (tests, blanks and comments included) must not pass max_lines;
#   - every workspace dependency of any kind (normal, build, dev) must be in the row's deps and,
#     for a crate below layer 10, in a strictly lower layer. Layer 10 holds the leaves (frontends
#     and tools): they may name `game` and the layer-10 crates their row lists, nothing else.
# One line per failure; exit 1 on any. `--test` runs the guard on scripts/fixtures/units/*.tsv,
# each of which must fail.
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ ${1:-} == --test ]]; then
  rc=0
  for f in scripts/fixtures/units/fail-*.tsv; do
    if "$0" "$f" >/dev/null 2>&1; then echo "units.sh: $f should fail but passes"; rc=1; fi
  done
  exit $rc
fi

# `--crates` prints the crate names in layer order (the lookups and the map read their list so),
# `--row CRATE` prints "layer<TAB>why" for the map's section header.
case ${1:-} in
  --crates) awk -F'\t' '!/^#/ && NF { print $2 "\t" NR "\t" $1 }' scripts/units.tsv | sort -n | cut -f3; exit ;;
  --row) awk -F'\t' -v c="${2:-}" '$1 == c { print $2 "\t" $5 }' scripts/units.tsv; exit ;;
esac

tsv=${1:-scripts/units.tsv}
declare -A layer max deps
members=()
while IFS=$'\t' read -r crate lay lines dep _why; do
  [[ -z $crate || $crate == \#* ]] && continue
  members+=("$crate")
  layer[$crate]=$lay max[$crate]=$lines
  [[ $dep == - ]] && dep=""
  deps[$crate]=",${dep},"
done <"$tsv"

fail=0
bad() { echo "$*"; fail=1; }

meta=$(cargo metadata --no-deps --format-version 1)
mapfile -t ws < <(jq -r '.packages[].name' <<<"$meta")
for c in "${ws[@]}"; do
  [[ -n ${layer[$c]:-} ]] || bad "$c: a workspace member with no row in $tsv"
done
for c in "${members[@]}"; do
  [[ " ${ws[*]} " == *" $c "* ]] || bad "$c: a row in $tsv for no workspace member"
done

for c in "${members[@]}"; do
  [[ -d $c/src ]] || continue
  n=$(find "$c/src" -name '*.rs' -print0 | xargs -0 cat | wc -l | tr -d ' ')
  ((n <= ${max[$c]})) || bad "$c: $n lines under $c/src, over its budget of ${max[$c]} (only the owner raises it)"
done

while IFS=' ' read -r c d; do
  [[ -n ${layer[$c]:-} && -n ${layer[$d]:-} ]] || continue
  [[ ${deps[$c]} == *",$d,"* ]] || bad "$c: depends on $d, which its deps do not list"
  if ((${layer[$c]} >= 10)); then
    [[ $d == game || ${layer[$d]} -ge 10 ]] || bad "$c: a layer-10 crate may name only game and listed layer-10 tools, not $d"
  else
    ((${layer[$d]} < ${layer[$c]})) || bad "$c (layer ${layer[$c]}): depends on $d (layer ${layer[$d]}), not strictly lower"
  fi
done < <(jq -r '.packages[] | .name as $n | .dependencies[] | select(.path != null) | "\($n) \(.name)"' <<<"$meta" | sort -u)

exit $fail
