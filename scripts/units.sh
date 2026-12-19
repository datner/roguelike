#!/usr/bin/env bash
# scripts/units.sh [TSV] — the size and layer guard for the workspace's crates (ADR on game
# crates and layers, docs/plans/game-split.md). Reads scripts/units.tsv (crate, layer, max_lines,
# deps, why), one row per workspace member:
#   - Rust lines under <crate>/src (tests, blanks and comments included) must not pass max_lines;
#   - every workspace dependency of any kind (normal, build, dev) must be in the row's deps and,
#     for a crate below layer 10, in a strictly lower layer. Layer 10 holds the leaves (frontends
#     and tools): they may name `game` and the layer-10 crates their row lists, nothing else.
# It also ratchets the edges leaving each core set: scripts/cut-edges.tsv (set, from, to, count,
# why) lists them; `scripts/modgraph.sh game --leaving SET` must print no edge the file lacks, no
# count above the listed one, and no listed edge it no longer prints, so the file only shrinks.
# One line per failure; exit 1 on any. `--test` runs the guard on scripts/fixtures/units/*.tsv and
# scripts/fixtures/cut-edges/fail-*.tsv, each of which must fail (and ok.tsv, which must pass).
set -euo pipefail
cd "$(dirname "$0")/.."

# ratchet EDGES_TSV [ACTUAL_FILE]: ACTUAL_FILE (`set from to count` lines) stands in for modgraph.
ratchet() {
  local tsv=$1 actual=${2:-} set from to n why rc=0 got
  declare -A listed seen
  while IFS=$'\t' read -r set from to n why; do
    [[ -z $set || $set == \#* ]] && continue
    listed["$set $from $to"]=$n
    seen["$set"]=1
  done <"$tsv"
  for set in $(printf '%s\n' "${!seen[@]}" | sort); do
    if [[ -n $actual ]]; then got=$(awk -v s="$set" '$1 == s { print $2, $3, $4 }' "$actual")
    else got=$(scripts/modgraph.sh game --leaving "$set"); fi
    declare -A now=()
    while read -r from to n; do
      [[ -z $from ]] && continue
      now["$set $from $to"]=$n
      if [[ -z ${listed["$set $from $to"]:-} ]]; then echo "$set: edge $from -> $to ($n) leaves the set and is not in $tsv"; rc=1
      elif ((n > ${listed["$set $from $to"]})); then echo "$set: edge $from -> $to has $n uses, over the listed ${listed["$set $from $to"]}"; rc=1; fi
    done <<<"$got"
    for k in "${!listed[@]}"; do
      [[ $k == "$set "* && -z ${now[$k]:-} ]] && { echo "${k#"$set "}: listed in $tsv but gone; delete the line"; rc=1; }
    done
  done
  return $rc
}

if [[ ${1:-} == --test ]]; then
  rc=0
  for f in scripts/fixtures/units/fail-*.tsv; do
    if "$0" "$f" >/dev/null 2>&1; then echo "units.sh: $f should fail but passes"; rc=1; fi
  done
  d=scripts/fixtures/cut-edges
  for f in $d/fail-*.tsv; do
    if ratchet "$f" $d/actual.txt >/dev/null 2>&1; then echo "units.sh: $f should fail but passes"; rc=1; fi
  done
  ratchet $d/ok.tsv $d/actual.txt >/dev/null 2>&1 || { echo "units.sh: $d/ok.tsv should pass but fails"; rc=1; }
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

if [[ $tsv == scripts/units.tsv ]]; then
  out=$(ratchet scripts/cut-edges.tsv) || { echo "$out"; fail=1; }
fi

exit $fail
