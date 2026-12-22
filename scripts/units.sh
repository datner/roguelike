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
#   - world uses: no `.world` field read outside game/src/base/ (a method named `world`, like
#     `Palette::world`, is not counted);
#   - base paths: no `crate::<top-level module>::` path in game/src/base/ outside tests, so every
#     edge leaving base is a `use` the ratchet above sees;
#   - core API: scripts/core-api.txt is `scripts/map.sh --sigs` of the read API and `Resolve`;
#     any difference fails, so a widening is one reviewed line in the same commit.
# One line per failure; exit 1 on any. `--test` runs the guard on scripts/fixtures/units/*.tsv and
# scripts/fixtures/cut-edges/fail-*.tsv, each of which must fail (and ok.tsv, which must pass),
# and the same for scripts/fixtures/owners/, world-uses/, base-paths/ and core-api/.
set -euo pipefail
cd "$(dirname "$0")/.."

# The read API and the mutation capability whose signatures core-api.txt pins.
API_FILES=(game/src/base/state/read.rs game/src/base/resolve.rs)

# rs_files DIR: DIR's Rust files, NUL-separated and sorted.
rs_files() { fd -IH -t f -e rs -0 . "$1" | sort -z; }

# rs_lines DIR: the line count under DIR (tests, blanks and comments included).
rs_lines() { rs_files "$1" | xargs -0 cat | wc -l | tr -d ' '; }

# owners TSV SRC: every `&mut Part` outside its owner module's files and tests.
owners() {
  local tsv=$1 src=$2
  local -a files=()
  # Only files that name a `&mut` can hold a hit, so the awk reads those alone.
  mapfile -d '' -t files < <(rs_files "$src" | xargs -0 rg -l0 "&('[a-z_]+ )?mut " 2>/dev/null | sort -z)
  [[ ${#files[@]} -gt 0 ]] || return 0
  awk -v src="$src" '
    function is_test(rel) {
      return rel ~ /(^|\/)tests\.rs$/ || rel ~ /(^|\/)tests\// || rel ~ /_tests\.rs$/ ||
        rel ~ /(^|\/)(testkit|testing|properties)\.rs$/ || rel ~ /(^|\/)testing\//
    }
    FILENAME == ARGV[1] {
      if ($0 ~ /^#/ || $0 == "") next
      split($0, row, "\t")
      owner[row[1]] = row[2]
      next
    }
    FNR == 1 { pending = 0; in_tests = 0; rel = substr(FILENAME, length(src) + 2) }
    is_test(rel) { next }
    /^#\[cfg\(test\)\]/ { pending = FNR }
    pending && FNR == pending + 1 && /^(pub(\([a-z]+\))? )?mod / && !/;/ { in_tests = 1 }
    in_tests || /^[[:space:]]*\/\// { next }
    {
      line = $0
      while (match(line, /&(\x27[a-z_]+ )?mut ([a-z_]+::)*[A-Za-z_][A-Za-z0-9_]*/)) {
        call = substr(line, RSTART, RLENGTH)
        sub(/^&(\x27[a-z_]+ )?mut /, "", call)
        sub(/^.*::/, "", call)
        if (call in owner) {
          module = owner[call]
          if (rel != module ".rs" && index(rel, module "/") != 1) {
            print FILENAME ":" FNR ": writes " call ", whose one writer is the owner (owners.tsv)"
            bad = 1
          }
        }
        line = substr(line, RSTART + RLENGTH)
      }
    }
    END { exit bad ? 1 : 0 }
  ' "$tsv" "${files[@]}"
}

# base_paths SRC: `file:line path` for each `crate::<module>::` under SRC/base/ outside tests, where
# <module> is a top-level module of SRC other than base. modgraph (cargo-modules, --no-fns
# --no-types) counts only `use` lines, so a full path in a body is an edge the ratchet never sees
# (game-split 11k). Tests are `tests.rs`, `tests/`, a `#[cfg(test)]` line's `mod NAME {` to its
# closing brace, and the one line of any other `#[cfg(test)]` item (an enum variant, a `use`).
base_paths() { _base_hits "$1" 0; }

# base_test_paths SRC: base_paths' inverse filter: the same `crate::<module>::` hits, in the code
# base_paths skips (tests, testkit, testing). orphan_counts counts them per base file (game-split 13a).
base_test_paths() { _base_hits "$1" 1; }

# _base_hits SRC TEST: the hits of base_paths (TEST 0) or of base_test_paths (TEST 1).
_base_hits() {
  local src=$1 test=$2 mods
  # Inline modules in lib.rs (`pub mod command { .. }`) re-export assembly items
  # beside base ones, so they are names a base path can reach too.
  mods=$(
    {
      fd -d1 -e rs . "$src" -x basename {} .rs
      fd -d1 -t d . "$src" -x basename {}
      rg -oNr '$1' '^pub mod (\w+) \{' "$src/lib.rs"
    } | rg -vx 'base|lib' | sort -u | paste -sd'|' -
  )
  [[ $test == 1 ]] && mods="$mods|testkit|testing"
  [[ -n $mods ]] || return 0
  # Only files that spell `crate::<module>::` can hold a hit; the awk tracks test regions in them.
  local -a files=()
  mapfile -d '' -t files < <(rs_files "$src/base" | xargs -0 rg -l0 "crate::($mods)::" 2>/dev/null | sort -z)
  [[ ${#files[@]} -gt 0 ]] || return 0
  awk -v MODS="$mods" -v test="$test" '
      function scan(line,   m) {
        if (line ~ /^[ \t]*\/\//) return
        while (match(line, "(^|[^A-Za-z_:])crate::(" MODS ")::")) {
          m = substr(line, RSTART, RLENGTH); sub(/^[^c]*/, "", m)
          print FILENAME ":" FNR " " m
          line = substr(line, RSTART + RLENGTH)
        }
      }
      FNR == 1 {
        pending = 0; depth = 0; skip = 0
        whole = (FILENAME ~ /(^|\/)tests\.rs$/ || FILENAME ~ /\/tests\//)
      }
      {
        t = $0
        if (whole) { if (test) scan($0); next }
        if (skip) { depth += gsub(/\{/, "{", t) - gsub(/\}/, "}", t); if (depth <= 0) skip = 0; if (test) scan($0); next }
        if (pending && $0 ~ /^[ \t]*(pub(\([a-z]+\))?[ \t]+)?mod[ \t]+[A-Za-z_]+[ \t]*\{/) {
          pending = 0
          depth = gsub(/\{/, "{", t) - gsub(/\}/, "}", t); skip = (depth > 0)
          if (test) scan($0)
          next
        }
        if ($0 ~ /^[ \t]*#\[cfg\(test\)\][ \t]*$/) { pending = 1; next }
        if ($0 ~ /^[ \t]*\/\//) next
        if (pending && $0 ~ /^[ \t]*$/) next
        if (pending && $0 ~ /^[ \t]*#/) { if (test) scan($0); next }
        if (pending) { pending = 0; if (test) scan($0); next }
        if (!test) scan($0)
      }' "${files[@]}"
}

# world_counts SRC: `file count` of `.world` field reads outside SRC/base/, one line per file
# that has any. A `.world(` call is not counted: the ECS world is read as a field
# (`state.world.part(..)`), while `.world(` is a method that merely shares the name
# (`Palette::world`, the colour grade render draws world cells with).
world_counts() {
  local src=$1
  # One `file` line per field read (a `.world` followed by a word character or `(` is another
  # name or a method), tallied per file; base's own reads are not counted.
  { rg -N --no-ignore --hidden -g '*.rs' -o -r '' --with-filename --field-match-separator '\t' -P '\.world(?![A-Za-z0-9_(])' "$src" 2>/dev/null || true; } |
    cut -f1 | { rg -vF -e "$src/base/" -e "$src/assembly/tests/" || true; } | sort | uniq -c |
    while read -r n f; do echo "$f $n"; done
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


# orphan_counts SRC: `file count` of what the orphan rule rejects once base's types leave the crate
# (game-split 13a). Two rules, one output. (1) Orphan impls: counted only in files outside SRC/base/,
# since an impl inside base is not an orphan: an inherent `impl NAME` where NAME is a base type, or a
# trait impl `impl TRAIT for NAME` where NAME is a base type and TRAIT is a base type or defined
# nowhere under SRC (From, Default, serde's). A type the impl's own file declares is local and never
# counted, even when base declares the same name. (2) Base test paths: base_test_paths' hits, which
# sit inside base by definition, so they are counted in base files too; they are the rows the
# contract needs to see.
orphan_counts() {
  local src=$1 ast=${AST_GREP:-ast-grep} tmp
  tmp=$(mktemp -d)
  # Pass 1: every type declaration under SRC as `file kind name`, with the file's base-ness
  # decided by its path. A name counts as base only when declared under base (game/src/base before
  # the lift, game-core/src after it; the two never exist together).
  local -a roots=("$src"); [[ -d $src/../../game-core/src ]] && roots+=("$src/../../game-core/src")
  rg -N --no-ignore --hidden -g '*.rs' -o --with-filename --field-match-separator '\t' -r '$1' \
    '^(?:pub(?:\([a-z]+\))? )?(?:struct|enum|trait|type) ([A-Za-z_][A-Za-z0-9_]*)' "${roots[@]}" 2>/dev/null > "$tmp/decl" || true
  # Pass 2: ast-grep's impls under SRC as `file kind type trait line`. Inherent: `I`; trait: `T`.
  {
    "$ast" run -p 'impl $T { $$$ }' --lang rust "$src" --json=compact 2>/dev/null |
      jq -r '.[] | [.file, "I", .metaVariables.single.T.text, "", (.range.start.line + 1)] | @tsv'
    "$ast" run -p 'impl $TR for $T { $$$ }' --lang rust "$src" --json=compact 2>/dev/null |
      jq -r '.[] | [.file, "T", .metaVariables.single.T.text, .metaVariables.single.TR.text, (.range.start.line + 1)] | @tsv'
  } > "$tmp/impls"
  awk -F'\t' -v decl="$tmp/decl" -v base="$src/base/" -v gc="$src/../../game-core/src/" '
    function bare(s) { sub(/<.*$/, "", s); sub(/^.*::/, "", s); return s }
    FILENAME == decl {
      isbase = (index($1, base) == 1 || index($1, gc) == 1)
      alln[$2] = 1
      if (isbase) basen[$2] = 1
      else localn[$1 SUBSEP $2] = 1
      next
    }
    {
      file = $1
      if (index(file, base) == 1) next
      ty = bare($3); tr = bare($4)
      if (!basen[ty] || localn[file SUBSEP ty]) next
      if ($2 == "T" && !(basen[tr] || !alln[tr])) next
      count[file]++
    }
    END { for (f in count) print f, count[f] }
  ' "$tmp/decl" "$tmp/impls" > "$tmp/counts"
  # The base test paths that name a non-base module count per base file (game-split 13a, 13f).
  base_test_paths "$src" | awk -F: '{ print $1, 1 }' >> "$tmp/counts"
  awk '{ n[$1] += $2 } END { for (f in n) print f, n[f] }' "$tmp/counts" | sort
  rm -rf "$tmp"
}

# orphans TSV [ACTUAL_FILE]: `file count slice` rows against orphan_counts (or ACTUAL_FILE). A file not
# listed fails, so does a count above or below its row, and a listed file now at zero.
orphans() {
  local tsv=$1 actual=${2:-} f n rc=0
  declare -A listed now
  while read -r f n _; do
    [[ -z $f || $f == \#* ]] && continue
    listed[$f]=$n
  done <"$tsv"
  while read -r f n; do
    [[ -z $f ]] && continue
    now[$f]=$n
    if [[ -z ${listed[$f]:-} ]]; then echo "$f: $n orphan impls or base test paths, in no row of $tsv"; rc=1
    elif ((n > ${listed[$f]})); then echo "$f: $n orphans, over the ${listed[$f]} in $tsv"; rc=1
    elif ((n < ${listed[$f]})); then echo "$f: $n orphans, under the ${listed[$f]} in $tsv; lower it"; rc=1; fi
  done < <(if [[ -n $actual ]]; then cat "$actual"; else orphan_counts game/src; fi)
  for f in "${!listed[@]}"; do
    [[ -z ${now[$f]:-} ]] && { echo "$f: no orphans left; delete its line in $tsv"; rc=1; }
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
  test_tmp=$(mktemp -d)
  trap 'rm -rf "$test_tmp"' EXIT
  # The fail-*.tsv cases run this script recursively; share metadata and line counts.
  export UNITS_METADATA UNITS_LINES_FILE
  UNITS_METADATA=$(cargo metadata --no-deps --format-version 1)
  UNITS_LINES_FILE="$test_tmp/lines"
  : >"$UNITS_LINES_FILE"
  mapfile -t test_crates < <("$0" --crates)
  for c in "${test_crates[@]}"; do
    [ -d "$c/src" ] || continue
    n=$(rs_lines "$c/src")
    printf '%s %s\n' "$c" "$n" >>"$UNITS_LINES_FILE"
  done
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
  d=scripts/fixtures/orphans
  for f in $d/fail-*.tsv; do
    if orphans "$f" $d/actual.txt >/dev/null 2>&1; then echo "units.sh: $f should fail but passes"; rc=1; fi
  done
  orphans $d/ok.tsv $d/actual.txt >/dev/null 2>&1 || { echo "units.sh: $d/ok.tsv should pass but fails"; rc=1; }
  d=scripts/fixtures/base-paths
  [[ -z $(base_paths $d/fail) ]] && { echo "units.sh: $d/fail should fail but passes"; rc=1; }
  [[ -n $(base_paths $d/ok) ]] && { echo "units.sh: $d/ok should pass but fails"; rc=1; }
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
  --orphans) orphan_counts "${2:-game/src}"; exit ;;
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

declare -A cached_lines=()
if [[ -n ${UNITS_LINES_FILE:-} ]]; then
  while read -r c n; do cached_lines[$c]=$n; done <"$UNITS_LINES_FILE"
fi

meta=${UNITS_METADATA:-$(cargo metadata --no-deps --format-version 1)}
mapfile -t ws < <(jq -r '.packages[].name' <<<"$meta")
for c in "${ws[@]}"; do
  [[ -n ${layer[$c]:-} ]] || bad "$c: a workspace member with no row in $tsv"
done
for c in "${members[@]}"; do
  [[ " ${ws[*]} " == *" $c "* ]] || bad "$c: a row in $tsv for no workspace member"
done

for c in "${members[@]}"; do
  [[ -d $c/src ]] || continue
  if [[ -n ${cached_lines[$c]:-} ]]; then
    n=${cached_lines[$c]}
  else
    n=$(rs_lines "$c/src")
  fi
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
  out=$(base_paths game/src)
  if [[ -n $out ]]; then echo "base names a top-level module by full path (hoist it into a use):"; echo "$out"; fail=1; fi
  out=$(world_counts game/src)
  if [[ -n $out ]]; then echo "world is named outside base/:"; echo "$out"; fail=1; fi
  out=$(orphans scripts/orphans.tsv 2>&1) || { echo "$out"; fail=1; }
  out=$(core_api scripts/core-api.txt 2>&1) || { echo "$out"; fail=1; }
fi

exit $fail
