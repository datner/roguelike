#!/usr/bin/env bash
# The probe (docs/plans/core-lift.md, slice 1): rebuilds the game-core cut in a scratch worktree
# and counts what the compiler says, by group. It never touches the checkout it runs from.
#
#   scripts/probe.sh core                    run it at HEAD, print each run and the groups
#   scripts/probe.sh core --keep             leave the worktree at target/probe/
#   scripts/probe.sh core --list GROUP [RUN] print a group's lines from the last run
#                                            (RUN: core-lib core-tests game-lib game-tests deps)
#
# Groups: path (E0432 E0433 E0425), private (E0603 E0624), seam (a protected field of
# GameState, Resolve, Building or Beside), orphan (E0116 E0117 E0119 E0210), method (E0599),
# other. The worktree is at HEAD: uncommitted changes in the checkout are not probed.
set -euo pipefail

root=$(git rev-parse --show-toplevel)
cd "$root"
probe="$root/target/probe"
out="$root/target/probe-out"
# One target dir for every probe, outside the worktree, so a removed worktree keeps its cache.
export CARGO_TARGET_DIR="$root/target/probe-target"
runs=(core-lib core-tests game-lib game-tests deps)
groups=(path private seam orphan method other)

usage() {
  sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//'
  exit 2
}

[ "${1:-}" = core ] || usage
shift

keep=0
list=""
listrun=""
while [ $# -gt 0 ]; do
  case "$1" in
    --keep) keep=1 ;;
    --list)
      list="${2:-}"
      [ -n "$list" ] || usage
      shift
      if [ $# -gt 1 ] && [[ "${2}" != --* ]]; then
        listrun="$2"
        shift
      fi
      ;;
    *) usage ;;
  esac
  shift
done

if [ -n "$list" ]; then
  [ -d "$out" ] || {
    echo "probe: no earlier run; run scripts/probe.sh core first" >&2
    exit 1
  }
  for run in "${runs[@]}"; do
    [ -z "$listrun" ] || [ "$listrun" = "$run" ] || continue
    [ -f "$out/$run.tsv" ] || continue
    awk -F'\t' -v g="$list" -v r="$run" '$1 == g { print r ": " $2 }' "$out/$run.tsv"
  done
  exit 0
fi

# ---- the scratch worktree, reset to HEAD ----------------------------------------------------

head=$(git rev-parse HEAD)
git worktree prune
if [ -e "$probe/.git" ]; then
  git -C "$probe" checkout -q -f --detach "$head"
  git -C "$probe" clean -fdxq
else
  rm -rf "$probe"
  git worktree add -q --detach "$probe" "$head"
fi
cleanup() {
  [ "$keep" = 1 ] || git worktree remove --force "$probe" 2>/dev/null || true
}
trap cleanup EXIT
rm -rf "$out"
mkdir -p "$out"

# ---- the cut --------------------------------------------------------------------------------

cd "$probe"
mapfile -t core < <(grep -v '^#' scripts/core.txt | grep -v '^$' | grep -v '^base/mod.rs$')

# A child `tests.rs` can't live in another crate than its parent module.
moves=()
for f in "${core[@]}"; do
  moves+=("$f")
  case "$f" in
    */mod.rs) child="${f%mod.rs}tests.rs" ;;
    *) child="${f%.rs}/tests.rs" ;;
  esac
  [ ! -f "game/src/$child" ] || moves+=("$child")
done
for f in "${moves[@]}"; do
  mkdir -p "game-core/src/$(dirname "$f")"
  git mv "game/src/$f" "game-core/src/$f"
done

# Core's modules by parent: top-level names, and the children of the split directories.
declare -A kids=()
tops=()
for f in "${core[@]}"; do
  rest="${f#base/}"
  top="${rest%%/*}"
  if [ "$top" = "$rest" ]; then
    tops+=("${top%.rs}")
  else
    tops+=("$top")
    child="${rest#*/}"
    [ "$child" = mod.rs ] || kids[$top]+="${child%.rs} "
  fi
done
mapfile -t tops < <(printf '%s\n' "${tops[@]}" | sort -u)

{
  echo "//! The kernel, the closed lists and the core vocabulary (docs/plans/core-lift.md)."
  echo
  for t in "${tops[@]}"; do
    if [ "$t" = testkit_verbs ]; then
      echo '#[cfg(any(test, feature = "testing"))]'
    fi
    echo "pub mod $t;"
  done
} >game-core/src/base/mod.rs

# A split directory has no mod.rs among the core files: core's holds only its core children.
for t in "${!kids[@]}"; do
  [ -f "game-core/src/base/$t/mod.rs" ] && continue
  for k in ${kids[$t]}; do echo "pub mod $k;"; done | sort -u >"game-core/src/base/$t/mod.rs"
done

cat >game-core/src/lib.rs <<'EOF'
//! The kernel, the closed lists and the core vocabulary (docs/plans/core-lift.md).

pub mod base;
pub use base::*;
pub use base::blueprints::Blueprints;
pub use base::cell::Rgb;
pub use base::entity::FlightLook;
pub use base::input::Dir;
EOF

mkdir -p game-core
cp game/clippy.toml game-core/clippy.toml
cat >game-core/Cargo.toml <<'EOF'
[package]
name = "game-core"
edition.workspace = true

[dependencies]
hecs.workspace = true
serde.workspace = true
ron.workspace = true
rand.workspace = true
rand_pcg.workspace = true

[dev-dependencies]
proptest.workspace = true

[features]
# Core's test fixtures for `game`'s tests; never on in play.
testing = []
EOF

# game keeps its non-core modules and re-exports each core one at its old path.
reexport() { # FILE PREFIX NAMES...
  local file="$1" prefix="$2" names
  shift 2
  names=$(IFS='|'; echo "$*")
  CORE_NAMES="$names" PREFIX="$prefix" perl -i -pe '
    s/^(\s*)(?:pub(?:\([^)]*\))? )?mod ($ENV{CORE_NAMES});/$1pub use game_core::base::$ENV{PREFIX}$2;/' "$file"
}
reexport game/src/base/mod.rs "" "${tops[@]}"
for t in "${!kids[@]}"; do
  [ -f "game/src/base/$t/mod.rs" ] || continue
  reexport "game/src/base/$t/mod.rs" "$t::" ${kids[$t]}
done

# Workspace and game manifests.
perl -0pi -e 's/members = \["game", /members = ["game", "game-core", /;
  s/(\[profile\.dev\.package\.game\]\nopt-level = 1\n)/$1\n[profile.dev.package.game-core]\nopt-level = 1\n/' Cargo.toml
perl -0pi -e 's/(\[dependencies\]\n)/$1game-core = { path = "..\/game-core" }\n/;
  s/(\[dev-dependencies\]\n)/$1game-core = { path = "..\/game-core", features = ["testing"] }\n/;
  s/testing = \[\]/testing = ["game-core\/testing"]/' game/Cargo.toml

# ---- visibility and the testing rule --------------------------------------------------------

# Every pub(crate), pub(super) and pub(in ..) becomes pub, except the fields of the four types
# that guard the live state (ADR 0002, 0037, 0047).
mapfile -t files < <(find game-core/src -name '*.rs')
for f in "${files[@]}"; do
  perl -i -ne '
    BEGIN { $prot = 0 }
    if ($prot) { print; $prot = 0 if /^\}/; next }
    s/\bpub\((?:crate|super|self|in [\w:]+)\)/pub/g;
    print;
    $prot = 1 if /\bstruct (?:GameState|Resolve|Building|Beside)\b[^;]*\{\s*$/;
  ' "$f"
  # A feature, not `cfg(test)`, gates what other crates' tests use; `mod tests` stays test-only.
  perl -0pi -e 's/#\[cfg\(test\)\](?!\s*(?:pub\s+)?mod\s+tests\b)/#[cfg(any(test, feature = "testing"))]/g' "$f"
done

# The two macros other crates expand.
for pair in with_components:game-core/src/base/entity.rs rules_with_act:game-core/src/base/turn.rs; do
  name="${pair%%:*}"
  file="${pair#*:}"
  perl -0pi -e "s/^(\\s*)macro_rules! $name\\b/\$1#[macro_export]\n\$1macro_rules! $name/m" "$file"
  # `#[macro_export]` puts it at the crate root, `game_core::$name`; a `pub use` beside the
  # definition would name it twice (E0252).
done

# ---- the runs -------------------------------------------------------------------------------

# Classifies `--message-format short` errors: GROUP<TAB>line. KEEP is the path prefix whose
# errors count (a dependent's run repeats its dependency's).
classify() {
  KEEP="$1" perl -ne '
    next unless /^(\S+?):\d+:\d+: error/ || /^error(\[|:)/;
    next if /could not compile|aborting due to/;
    chomp;
    next if /^(\S+?):\d+:\d+: error/ && index($1, $ENV{KEEP}) != 0;
    my $g = "other";
    if (/error\[(E\d+)\]/) {
      my $c = $1;
      $g = "path" if $c =~ /^E04(32|33)$|^E0425$/;
      $g = "private" if $c =~ /^E0(603|624)$/;
      $g = "orphan" if $c =~ /^E0(116|117|119|210)$/;
      $g = "method" if $c eq "E0599";
      $g = "seam" if $c =~ /^E0(616|451)$/;
    }
    $g = "seam" if /field.*\b(GameState|Resolve|Building|Beside)\b/ && /private/;
    print "$g\t$_\n";
  '
}

# core-lib etc: NAME KEEP cargo-args...
run() {
  local name="$1" keep="$2"
  shift 2
  cargo check --message-format short "$@" >"$out/$name.raw" 2>&1 || true
  classify "$keep" <"$out/$name.raw" >"$out/$name.tsv"
  # Cargo stops at a failed dependency: the dependent was never compiled.
  if grep -q 'could not compile `game-core`' "$out/$name.raw" && [ "$keep" = game/ ]; then
    : >"$out/$name.unreached"
  fi
}

run core-lib game-core/ -p game-core --lib
run core-tests game-core/ -p game-core --tests
run game-lib game/ -p game --lib
run game-tests game/ -p game --tests
if [ -f "$out/game-lib.unreached" ] || [ -s "$out/game-lib.tsv" ]; then
  : >"$out/deps.tsv"
  : >"$out/deps.skipped"
else
  run deps "" -p front -p gui -p bench -p camplab
fi

# ---- the report -----------------------------------------------------------------------------

echo "probe: core at ${head:0:8}"
echo
for run in "${runs[@]}"; do
  if [ -f "$out/$run.unreached" ]; then
    echo "$run: not reached (game-core did not compile)"
  elif [ -f "$out/$run.skipped" ]; then
    echo "$run: skipped (game-lib is not clean)"
  else
    echo "$run: $(wc -l <"$out/$run.tsv" | tr -d ' ') errors"
  fi
done
echo
printf '%-9s' group
printf '%12s' "${runs[@]}"
echo
for g in "${groups[@]}"; do
  printf '%-9s' "$g"
  for run in "${runs[@]}"; do
    if [ -f "$out/$run.unreached" ] || [ -f "$out/$run.skipped" ]; then
      printf '%12s' -
    else
      printf '%12s' "$(awk -F'\t' -v g="$g" '$1 == g' "$out/$run.tsv" | wc -l | tr -d ' ')"
    fi
  done
  echo
done
echo
echo "method (E0599) by method and type:"
cat "$out"/*.tsv | awk -F'\t' '$1 == "method" { print $2 }' |
  perl -ne 'if (/named `([^`]+)` found for (?:\w+ )?`([^`<]+)/) { print "$1 on $2\n" } else { print "(unnamed)\n" }' |
  sort | uniq -c | sort -rn | head -15
echo
echo "probe: scripts/probe.sh core --list GROUP [RUN] prints a group's lines"
[ "$keep" = 0 ] || echo "probe: worktree kept at target/probe/"
