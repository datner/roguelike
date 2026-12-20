#!/usr/bin/env bash
# scripts/modgraph.sh CRATE — the crate's top-level module graph, collapsed.
#
# cargo-modules resolves names through rust-analyzer, so glob imports, re-exports,
# `super::` paths and macro-expanded `use`s are edges a text search over `crate::`
# misses. It prints DOT only, one node per item path, so this collapses every node
# `CRATE::<top>::…` to `<top>`, drops self-edges, counts edges per module pair, and
# prints the strongly connected components (dependencies first), each with its
# lines, test lines, inbound edges from outside it and its seam (`World`,
# `&mut GameState`) uses. Run once without and once with `--cfg-test`, so test
# edges (can the tests move with a module) and non-test edges (can the module
# move) stay apart.
#
# Output: `# edges (non-test)`, `# edges (test only)` as `N from -> to`, then
# `# components` as `lines test inbound seam | members | inbound list`.
# Needs cargo-modules (flake dev shell). `sccmap` (graphviz) cross-checks it:
# `scripts/modgraph.sh CRATE --dot` prints the collapsed non-test DOT.
# `--pressure` prints only the `# API pressure` section (text counts, no cargo-modules), which
# every cut slice records in docs/plans/game-split.md's `## Measured`; the full run ends with it.
# `--leaving` caches its output under ${XDG_CACHE_HOME:-$HOME/.cache}/roguelike/modgraph; the key
# includes the crate sources, manifests, toolchain and this script, so only a real input change
# pays for cargo-modules again.
set -euo pipefail

crate="${1:?usage: scripts/modgraph.sh CRATE [--dot | --leaving MODULE | --pressure]}"
mode="${2:-}"
set_mod="${3:-}"
src="$crate/src"
[ -d "$src" ] || { echo "no $src" >&2; exit 2; }
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

dot() { # $1 = extra flags
  # `--layout none` prints nothing; `dot` only names the layout, it is not run.
  # shellcheck disable=SC2086
  cargo modules dependencies -p "$crate" --lib --features testing \
    --no-externs --no-sysroot --no-fns --no-traits --no-types --no-owns \
    --layout dot $1
}

# "A" -> "B" lines, collapsed to `from to` module pairs (root is `<root>`).
pairs() {
  grep -- '->' | awk -v c="$crate" '
    function top(n,   a) {
      gsub(/"/, "", n)
      if (n == c) return "<root>"
      sub("^" c "::", "", n)
      split(n, a, "::")
      return a[1]
    }
    { f = top($1); t = top($3); if (f != t) print f, t }'
}

# API pressure (docs/plans/game-split.md, Part access): text counts of the quiet routes around a
# missing capability. None is a gate; each cut slice records them in `## Measured`. Text
# approximations over non-test code unless named: a count that climbs is the signal, not its unit.
pressure() {
  local files tests
  files=$(find "$src" -name '*.rs' | sort | grep -Ev '(/tests\.rs|/tests/|_tests\.rs|/testkit\.rs|/testing\.rs|/properties\.rs)$')
  tests=$(find "$src" -name '*.rs' | sort | grep -E '(/tests\.rs|/tests/|_tests\.rs|/properties\.rs)$' || true)
  # Non-test lines: each file up to a top-level `#[cfg(test)] mod` (tests sit last).
  nontest() { for f in $files; do awk '/^#\[cfg\(test\)\]/ { p = NR } p && NR == p + 1 && /^(pub(\([a-z]+\))? )?mod / && !/;/ { exit } { print FILENAME ":" $0 }' "$f"; done; }
  testlines() {
    for f in $files; do awk '/^#\[cfg\(test\)\]/ { p = NR } p && NR == p + 1 && /^(pub(\([a-z]+\))? )?mod / && !/;/ { t = 1 } t { print FILENAME ":" $0 }' "$f"; done
    for f in $tests; do sed "s|^|$f:|" "$f"; done
  }
  local apply="$src/assembly/route.rs"
  echo "# API pressure"
  printf 'unbracketed Command arms (assembly/route.rs lines `Command::X(..) =>` without bracket): %s\n' \
    "$( [ -f "$apply" ] && { grep -E '^\s*(\| )?Command::[A-Za-z]+.*=>' "$apply" | grep -vc 'bracket' || true; } || echo 0)"
  printf 'functions with 3+ part calls on one entity: %s\n' "$(nontest | awk -F: '
    /^[^:]*:[[:space:]]*(pub(\([a-z]+\))? )?fn / { for (k in n) delete n[k] }
    { line = $0; while (match(line, /\.part::<[^>]*>\([a-z_.]+\)/)) { call = substr(line, RSTART, RLENGTH); sub(/.*\(/, "", call); if (++n[call] == 3) hits++; line = substr(line, RSTART + RLENGTH) } }
    END { print hits + 0 }')"
  printf '|x| x.0 closures after a read: %s\n' "$(nontest | grep -E '(\.part::<|\.get::<)' | grep -cE '\|([a-z_]+)\| \1\.0\b' || true)"
  local owners=scripts/owners.tsv clones=0 part module n
  if [ -f "$owners" ]; then
    while IFS=$'\t' read -r part module _; do
      case "$part" in '' | '#'*) continue ;; esac
      n=$(nontest | grep -v "^$src/$module\(\.rs\|/\)" | grep -E "(part|get)::<&?$part>" | grep -c '\.clone()' || true)
      clones=$((clones + n))
    done <"$owners"
  fi
  printf 'clones of an owned part outside its owner: %s\n' "$clones"
  printf 'sorts by SpawnSeq outside core: %s\n' "$(nontest | grep -v "^$src/base/" | grep -v "^$src/base/state/read.rs:" | grep -E 'sort' | grep -c 'SpawnSeq' || true)"
  printf 'owners.tsv rows whose why is an exception: %s\n' "$( [ -f "$owners" ] && { grep -v '^#' "$owners" | cut -f3 | grep -ci '^exception' || true; } || echo 0)"
  printf 'test lines writing parts outside testkit (get::<&mut ..>): %s\n' "$(testlines | grep -c 'get::<&mut ' || true)"
}

if [ "$mode" = "--pressure" ]; then
  pressure
  exit 0
fi

if [ "$mode" = "--leaving" ]; then
  # `--leaving MODULE`: the module tree under src/MODULE/ is the set; one line per non-test
  # edge from a module inside it to a top-level module outside it, `from to count`, sorted.
  # `from` is the module inside the set (its path below MODULE, first segment), so
  # `time ai 1` is base::time using crate::ai. Edges from MODULE's own root print as `mod`.
  [ -n "$set_mod" ] || { echo "usage: --leaving MODULE" >&2; exit 2; }
  cache_dir="${XDG_CACHE_HOME:-$HOME/.cache}/roguelike/modgraph"
  mkdir -p "$cache_dir"
  key=$(
    {
      cargo modules --version
      rustc -vV
      printf 'RUSTFLAGS=%s\nCARGO_ENCODED_RUSTFLAGS=%s\nCARGO_BUILD_TARGET=%s\n' "${RUSTFLAGS:-}" "${CARGO_ENCODED_RUSTFLAGS:-}" "${CARGO_BUILD_TARGET:-}"
      find "$src" -name '*.rs' -print0 | sort -z | xargs -0 shasum -a 256
      for f in "$0" "$crate/Cargo.toml" Cargo.toml Cargo.lock rust-toolchain rust-toolchain.toml .cargo/config .cargo/config.toml; do
        if [ -f "$f" ]; then shasum -a 256 "$f"; fi
      done
    } | shasum -a 256 | cut -d' ' -f1
  )
  cache="$cache_dir/$crate-$set_mod-$key"
  if [ -s "$cache" ]; then
    cat "$cache"
    exit 0
  fi
  cache_tmp=$(mktemp "$cache_dir/.$crate-$set_mod.XXXXXX")
  trap 'rm -rf "$tmp"; [ -z "${cache_tmp:-}" ] || rm -f "$cache_tmp"' EXIT
  dot "" | grep -- '->' | awk -v c="$crate" -v s="$set_mod" '
    function path(n,   a) { gsub(/"/, "", n); sub("^" c "::", "", n); return n }
    {
      f = path($1); t = path($3); split(f, fa, "::"); split(t, ta, "::")
      if (f == c || fa[1] != s || ta[1] == s || t == c) next
      print (fa[2] == "" ? "mod" : fa[2]), ta[1]
    }' | sort | uniq -c | awk '{print $2, $3, $1}' | sort >"$cache_tmp"
  mv "$cache_tmp" "$cache"
  cat "$cache"
  exit 0
fi

dot "" | pairs | sort | uniq -c | awk '{print $2, $3, $1}' | sort >"$tmp/nt"
dot "--cfg-test" | pairs | sort | uniq -c | awk '{print $2, $3, $1}' | sort >"$tmp/all"

if [ "$mode" = "--dot" ]; then
  echo "digraph {"
  awk '{printf "  \"%s\" -> \"%s\";\n", $1, $2}' "$tmp/nt"
  echo "}"
  exit 0
fi

echo "# edges (non-test): from to count"
awk '{print $3, $1, "->", $2}' "$tmp/nt" | sort -k2,2 -k4,4
echo
echo "# edges (test only, absent from non-test): from to count"
awk 'NR==FNR {k[$1 " " $2]=1; next} !(($1 " " $2) in k) {print $3, $1, "->", $2}' "$tmp/nt" "$tmp/all" | sort -k2,2 -k4,4
echo

# Lines per top-level module: total, and test lines (tests.rs / tests/ / *_tests.rs
# files, plus an inline `#[cfg(test)] mod` counted to the end of its file).
find "$src" -name '*.rs' | sort | while read -r f; do
  rel=${f#"$src"/}
  top=${rel%%/*}
  top=${top%.rs}
  [ "$rel" = "lib.rs" ] && top="<root>"
  istest=0
  case "$rel" in */tests.rs | */tests/* | tests.rs | *_tests.rs) istest=1 ;; esac
  awk -v top="$top" -v istest="$istest" '
    { n++ }
    /^#\[cfg\(test\)\]/ && !t { pending = NR }
    pending && /^(pub )?mod / && NR == pending + 1 && !/;/ { t = NR }
    END { tl = istest ? n : (t ? n - t + 2 : 0); print top, n, tl }' "$f"
done | awk '{l[$1]+=$2; t[$1]+=$3} END {for (m in l) print m, l[m], t[m]}' >"$tmp/lines"

# Seam: occurrences of `World` and `&mut GameState` in a module's non-test files.
find "$src" -name '*.rs' | sort | while read -r f; do
  rel=${f#"$src"/}
  top=${rel%%/*}
  top=${top%.rs}
  case "$rel" in */tests.rs | */tests/* | tests.rs | *_tests.rs) continue ;; esac
  echo "$top $(grep -c '\bWorld\b' "$f" || true) $(grep -c '&mut GameState' "$f" || true)"
done | awk '{w[$1]+=$2; g[$1]+=$3} END {for (m in w) print m, w[m], g[m]}' >"$tmp/seam"

# Tarjan over the non-test graph; components print dependencies first.
awk -v linesf="$tmp/lines" -v seamf="$tmp/seam" '
  function strong(v,   w, i, n, comp) {
    idx[v] = low[v] = ++counter; stack[++sp] = v; on[v] = 1
    for (i = 1; i <= deg[v]; i++) {
      w = adj[v, i]
      if (!(w in idx)) { strong(w); if (low[w] < low[v]) low[v] = low[w] }
      else if (on[w] && idx[w] < low[v]) low[v] = idx[w]
    }
    if (low[v] == idx[v]) {
      nc++; n = 0
      do { w = stack[sp--]; on[w] = 0; compof[w] = nc; members[nc] = members[nc] " " w; n++ } while (w != v)
      size[nc] = n
    }
  }
  BEGIN {
    while ((getline l < linesf) > 0) { split(l, a, " "); L[a[1]] = a[2]; T[a[1]] = a[3] }
    while ((getline l < seamf) > 0) { split(l, a, " "); W[a[1]] = a[2]; G[a[1]] = a[3] }
  }
  { f = $1; t = $2; c = $3
    nodes[f] = nodes[t] = 1
    adj[f, ++deg[f]] = t
    edge[f, t] = c }
  END {
    for (m in L) nodes[m] = 1
    n = 0; for (m in nodes) order[++n] = m
    # deterministic order
    for (i = 1; i <= n; i++) for (j = i + 1; j <= n; j++) if (order[j] < order[i]) { x = order[i]; order[i] = order[j]; order[j] = x }
    for (i = 1; i <= n; i++) if (!(order[i] in idx)) strong(order[i])
    print "# components (dependencies first): lines test inbound-edges world mut-state | members | inbound from (count)"
    for (c = 1; c <= nc; c++) {
      ll = tl = wl = gl = 0
      split(members[c], mm, " ")
      for (k in mm) { m = mm[k]; ll += L[m]; tl += T[m]; wl += W[m]; gl += G[m] }
      inb = 0; list = ""
      for (f in nodes) if (compof[f] != c)
        for (k in mm) { m = mm[k]; if ((f, m) in edge) { inb += edge[f, m]; list = list " " f ">" m "(" edge[f, m] ")" } }
      printf "%d %d %d %d %d |%s |%s\n", ll, tl, inb, wl, gl, members[c], list
    }
  }' "$tmp/nt"
echo
pressure
