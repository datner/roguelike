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
# Part access (docs/plans/game-split.md) adds four more over game/src:
#   - owners: scripts/owners.tsv (part, module, why) names each part's one writer; `&mut Part`
#     (or `&'a mut Part`) outside the module's files and outside tests fails;
#   - world uses: scripts/world-uses/<group>.tsv (file, count) ratchet `.world` uses outside
#     game/src/base/ down: an unlisted file with uses, a count above the listed one and a count
#     below it (the file was not lowered; a file with none left is deleted) each fail;
#   - state_mut: scripts/state-mut.tsv (file, count) ratchets `state_mut()` uses outside
#     game/src/base/ the same way, so the escape hatch only shrinks;
#   - core API: scripts/core-api.txt is `scripts/map.sh --sigs` of the read API and `Resolve`;
#     any difference fails, so a widening is one reviewed line in the same commit.
# One line per failure; exit 1 on any. `--test` runs the guard on scripts/fixtures/units/*.tsv and
# scripts/fixtures/cut-edges/fail-*.tsv, each of which must fail (and ok.tsv, which must pass),
# and the same for scripts/fixtures/owners/, world-uses/, state-mut/ and core-api/.
set -euo pipefail
cd "$(dirname "$0")/.."

# The read API and the mutation capability whose signatures core-api.txt pins.
API_FILES=(game/src/base/state/read.rs game/src/base/resolve.rs)

# test_lines SRC: `file:line` for every line of SRC's Rust that is test code: a test-only file
# (tests.rs, *_tests.rs, tests/, testkit.rs, testing.rs, properties.rs) or a line from a
# top-level `#[cfg(test)]` module to the end of its file (tests sit last, as rustfmt keeps them).
is_test_file() {
  case "$1" in
    */tests.rs | */tests/* | *_tests.rs | */testkit.rs | */testing.rs | */testing/* | */properties.rs) return 0 ;;
  esac
  return 1
}

# owners TSV SRC: every `&mut Part` outside its owner module's files and tests.
owners() {
  local tsv=$1 src=$2 part module _why rc=0 f rel
  while IFS=$'\t' read -r part module _why; do
    [[ -z $part || $part == \#* ]] && continue
    while IFS= read -r f; do
      rel=${f#"$src"/}
      [[ $rel == "$module.rs" || $rel == "$module"/* ]] && continue
      is_test_file "$f" && continue
      awk -v part="$part" -v f="$f" '
        /^#\[cfg\(test\)\]/ { pending = NR }
        pending && NR == pending + 1 && /^(pub(\([a-z]+\))? )?mod / && !/;/ { exit }
        /^[[:space:]]*\/\// { next }
        $0 ~ "&(\x27[a-z_]+ )?mut ([a-z_]+::)*" part "([^A-Za-z0-9_]|$)" {
          print f ":" NR ": writes " part ", whose one writer is the owner (owners.tsv)"; bad = 1
        }
        END { exit bad }' "$f" || rc=1
    done < <(find "$src" -name '*.rs' | sort)
  done <"$tsv"
  return $rc
}

# world_counts SRC: `file count` of `.world` uses outside SRC/base/, one line per file that has any.
world_counts() {
  local src=$1
  find "$src" -name '*.rs' -not -path "$src/base/*" | sort | while read -r f; do
    n=$(grep -o '\.world\b' "$f" | wc -l | tr -d ' ')
    ((n > 0)) && echo "$f $n"
  done
  return 0
}

# world_uses DIR [ACTUAL_FILE]: DIR/*.tsv (`file count`) against world_counts (or ACTUAL_FILE).
world_uses() {
  local dir=$1 actual=${2:-} f n rc=0 t
  declare -A listed where now
  for t in "$dir"/*.tsv; do
    while read -r f n; do
      [[ -z $f || $f == \#* ]] && continue
      listed[$f]=$n where[$f]=$t
    done <"$t"
  done
  while read -r f n; do
    [[ -z $f ]] && continue
    now[$f]=$n
    if [[ -z ${listed[$f]:-} ]]; then echo "$f: $n .world uses, in no file of $dir"; rc=1
    elif ((n > ${listed[$f]})); then echo "$f: $n .world uses, over the ${listed[$f]} in ${where[$f]}"; rc=1
    elif ((n < ${listed[$f]})); then echo "$f: $n .world uses, under the ${listed[$f]} in ${where[$f]}; lower it"; rc=1; fi
  done < <(if [[ -n $actual ]]; then cat "$actual"; else world_counts game/src; fi)
  for f in "${!listed[@]}"; do
    [[ -z ${now[$f]:-} ]] && { echo "$f: no .world uses left; delete its line in ${where[$f]}"; rc=1; }
  done
  return $rc
}

# state_mut_counts SRC: `file count` of `state_mut()` uses outside SRC/base/, one line per file.
state_mut_counts() {
  local src=$1
  find "$src" -name '*.rs' -not -path "$src/base/*" | sort | while read -r f; do
    n=$(grep -oF 'state_mut()' "$f" | wc -l | tr -d ' ')
    ((n > 0)) && echo "$f $n"
  done
  return 0
}

# state_mut_uses EXPECTED [ACTUAL_FILE]: one TSV (or DIR/*.tsv) against state_mut_counts (or ACTUAL_FILE).
state_mut_uses() {
  local expected=$1 actual=${2:-} f n rc=0 t
  declare -A listed where now
  for t in "$expected"/*.tsv; do
    [[ -e $t ]] || continue
    while read -r f n; do
      [[ -z $f || $f == \#* ]] && continue
      listed[$f]=$n where[$f]=$t
    done <"$t"
  done
  if [[ -f $expected ]]; then
    while read -r f n; do
      [[ -z $f || $f == \#* ]] && continue
      listed[$f]=$n where[$f]=$expected
    done <"$expected"
  fi
  while read -r f n; do
    [[ -z $f ]] && continue
    now[$f]=$n
    if [[ -z ${listed[$f]:-} ]]; then echo "$f: $n state_mut() uses, in no file of $expected"; rc=1
    elif ((n > ${listed[$f]})); then echo "$f: $n state_mut() uses, over the ${listed[$f]} in ${where[$f]}"; rc=1
    elif ((n < ${listed[$f]})); then echo "$f: $n state_mut() uses, under the ${listed[$f]} in ${where[$f]}; lower it"; rc=1; fi
  done < <(if [[ -n $actual ]]; then cat "$actual"; else state_mut_counts game/src; fi)
  for f in "${!listed[@]}"; do
    [[ -z ${now[$f]:-} ]] && { echo "$f: no state_mut() uses left; delete its line in ${where[$f]}"; rc=1; }
  done
  return $rc
}

# core_api EXPECTED [ACTUAL_FILE]: the API snapshot against map.sh's signatures (or ACTUAL_FILE).
core_api() {
  local expected=$1 actual=${2:-}
  if diff -u "$expected" <(if [[ -n $actual ]]; then cat "$actual"; else scripts/map.sh --sigs "${API_FILES[@]}"; fi) >&2; then
    return 0
  fi
  echo "core API differs from $expected: a widening is reviewed; update the file in the same commit"
  return 1
}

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
  d=scripts/fixtures/owners
  for f in $d/fail-*.tsv; do
    if owners "$f" $d/src >/dev/null 2>&1; then echo "units.sh: $f should fail but passes"; rc=1; fi
  done
  owners $d/ok.tsv $d/src >/dev/null 2>&1 || { echo "units.sh: $d/ok.tsv should pass but fails"; rc=1; }
  d=scripts/fixtures/world-uses
  for f in $d/fail-*/; do
    if world_uses "${f%/}" $d/actual.txt >/dev/null 2>&1; then echo "units.sh: $f should fail but passes"; rc=1; fi
  done
  world_uses $d/ok $d/actual.txt >/dev/null 2>&1 || { echo "units.sh: $d/ok should pass but fails"; rc=1; }
  d=scripts/fixtures/state-mut
  for f in $d/fail-*/; do
    if state_mut_uses "${f%/}" $d/actual.txt >/dev/null 2>&1; then echo "units.sh: $f should fail but passes"; rc=1; fi
  done
  state_mut_uses $d/ok $d/actual.txt >/dev/null 2>&1 || { echo "units.sh: $d/ok should pass but fails"; rc=1; }
  d=scripts/fixtures/core-api
  for f in $d/fail-*.txt; do
    if core_api "$f" $d/actual.txt >/dev/null 2>&1; then echo "units.sh: $f should fail but passes"; rc=1; fi
  done
  core_api $d/actual.txt $d/actual.txt >/dev/null 2>&1 || { echo "units.sh: $d/actual.txt should pass but fails"; rc=1; }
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
  out=$(owners scripts/owners.tsv game/src) || { echo "$out"; fail=1; }
  out=$(world_uses scripts/world-uses) || { echo "$out"; fail=1; }
  out=$(state_mut_uses scripts/state-mut.tsv) || { echo "$out"; fail=1; }
  out=$(core_api scripts/core-api.txt 2>&1) || { echo "$out"; fail=1; }
fi

exit $fail
