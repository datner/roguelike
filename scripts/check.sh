#!/usr/bin/env bash
# The single "is it done?" gate for humans and agents.
# Quiet on success (one line per step); on failure prints only the failing
# step's output, capped, so agent context isn't flooded.
#
# Usage: scripts/check.sh [STEP|GROUP]...   (none: every step but nudge)
#        scripts/check.sh --changed [REF]   only what the changed files can break: the files
#          differing from REF (default HEAD) plus untracked ones pick the steps and the crates.
#          the least that can catch the change: fmt and clippy on each crate whose .rs changed, and
#          the tests of only the modules touched (<crate>/src/<module>.rs or <module>/...). A change
#          to lib, main, testkit or testing runs no test (clippy catches a break); data/ and
#          fixtures/ run test-data only; .md or docs/ -> the doc steps; scripts/ -> also boundary and
#          rules; the manifests, .cargo/ or the toolchain -> everything. Never nudge. A moved number
#          is the bench's and the gate's to catch (`full`), not this. A plan's last slice runs the
#          whole, and the main session at a gate runs `full`.
#   groups: docs (the doc checks, no cargo), lint (docs + fmt, boundary, test-data, clippy),
#           tests (test), full (every step, nudge included)
#   nudge reruns game's tests on moved numbers and is the slowest step by far, so it runs only
#   when named (`nudge` or `full`): after adding or changing game tests that read content, and
#   at a gate. Each step prints the seconds it took.
#   steps:  fmt map memory-index plan-status decisions boundary units cycles core connections plans links skills hooks
#           rules clippy test-data test nudge kb-eval
#   kb-eval runs scripts/kb-eval.sh, the search question set; like nudge it runs only when named
#   (`kb-eval` or `full`), since it measures the docs, not the code.
#   A quick step that fails (GATE) skips cycles, core, clippy, test and nudge, and a clippy failure skips test
#   and nudge: the fix would compile it all again, and other sessions wait on the lock meanwhile.
#   clippy, test and nudge wait for the machine-wide heavy lock (see heavy_lock); the
#   other steps never wait, so a docs run is not queued behind another session's compile.
set -euo pipefail
label="check${*:+ $*}"
cd "$(dirname "$0")/.."

MAX_LINES=${CHECK_MAX_LINES:-120}

STEPS=(fmt map memory-index plan-status decisions boundary units cycles core connections plans links glossary skills hooks rules clippy test-data test nudge kb-eval)
# The workspace's crates in layer order: scripts/units.tsv is the one list (units.sh --crates).
CRATES=$(scripts/units.sh --crates | tr '\n' '|')
CRATES=${CRATES%|}
declare -A STEP_GROUPS=(
  [docs]="map memory-index plan-status decisions connections plans links glossary skills hooks"
  [lint]="fmt map memory-index plan-status decisions boundary units cycles core connections plans links glossary skills hooks rules clippy test-data"
  [tests]="test"
  [full]="${STEPS[*]}"
)
declare -A selected=()
# The crates clippy and the tests cover; empty means the workspace.
PKGS=()
# --changed: the crates touched, and per crate the modules touched (see the header).
declare -A scope=()
changed_mode=0
add_scope() { # crate module
  [[ " ${scope[$1]:-} " == *" $2 "* ]] || scope[$1]="${scope[$1]:-} $2"
}
scope_note=""
if [[ ${1:-} == --changed ]]; then
  changed=$({ git diff --name-only "${2:-HEAD}"; git ls-files --others --exclude-standard; } | sort -u)
  set --
  hit() { grep -qE "$1" <<<"$changed"; }
  if [[ -z $changed ]]; then
    echo "nothing changed"
    echo "PASS"
    exit 0
  elif hit '^(\.cargo/|Cargo\.(toml|lock)|rust-toolchain\.toml|flake\.(nix|lock))'; then
    : # The build itself changed: every step, the whole workspace.
  else
    changed_mode=1
    # The least that can catch the change: clippy (all targets) on each crate whose Rust changed,
    # and the tests of only the modules touched. lib, main, testkit and testing are skipped as
    # test scopes: a break they cause shows as a compile error in clippy. data/ and fixtures/ run
    # no tests (test-data only); a number that moved is the bench's and the gate's to catch.
    while IFS= read -r f; do
      [[ -n $f ]] || continue
      crate=${f%%/*}
      scope[$crate]=${scope[$crate]:-}
      mod=""
      [[ $f =~ ^[a-z0-9_-]+/src/([a-z0-9_]+)(\.rs|/) ]] && mod=${BASH_REMATCH[1]}
      if [[ -n $mod && ! $mod =~ ^(lib|main|testkit|testing)$ ]]; then
        add_scope "$crate" "$mod"
      fi
    done < <(grep -E "^($CRATES)/.*\.rs\$" <<<"$changed" || true)
    steps=()
    if ((${#scope[@]} > 0)); then
      steps+=(fmt clippy test rules test-data units)
      hit "^($CRATES)/" && steps+=(map)
      hit '^game(-core)?/src/' && steps+=(cycles core)
      for crate in "${!scope[@]}"; do PKGS+=("$crate"); done
      mapfile -t PKGS < <(printf '%s\n' "${PKGS[@]}" | sort -u)
      for crate in "${PKGS[@]}"; do
        scope_note+=" $crate:${scope[$crate]# }"
      done
    fi
    hit '^(docs|scripts|\.pi|\.claude)/|^CLAUDE\.md$|\.md$' && steps+=(docs rules)
    hit '^scripts/' && steps+=(boundary units cycles core)
    ((${#steps[@]} > 0)) || steps=(fmt)
    set -- "${steps[@]}"
  fi
  echo "checking: ${*:-everything}${scope_note:+ (tests${scope_note})}"
fi
pkg_flags=(--workspace)
if ((${#PKGS[@]} > 0)); then
  pkg_flags=()
  for pkg in "${PKGS[@]}"; do pkg_flags+=(-p "$pkg"); done
fi
if (($# == 0)); then
  for step in "${STEPS[@]}"; do selected[$step]=1; done
  unset "selected[nudge]" "selected[kb-eval]"
fi
for arg in "$@"; do
  if [[ -n ${STEP_GROUPS[$arg]:-} ]]; then
    for step in ${STEP_GROUPS[$arg]}; do selected[$step]=1; done
  elif [[ " ${STEPS[*]} " == *" $arg "* ]]; then
    selected[$arg]=1
  else
    echo "unknown step or group '$arg'; groups: ${!STEP_GROUPS[*]}; steps: ${STEPS[*]}" >&2
    exit 2
  fi
done
want() { [[ -n ${selected[$1]:-} ]]; }

# Steps run concurrently: each only reads the tree (the generated files are rewritten before any
# starts) and cargo serialises its own builds on the target dir's lock. `run` starts one in the
# background, its output in a file; `report` waits for all and prints them in the order started.
work=$(mktemp -d)
# The lock .pi/extensions/lib/heavy-lock.ts takes for cargo_test and balance: same directory, same
# owner.json, so they queue on each other. Taken here rather than around the whole script so that
# only the steps which load every core wait for it.
LOCK=$HOME/.cache/roguelike/heavy.lock
# First come, first served: a waiting run leaves a ticket named MICROSECONDS-PID-N here, and only the
# oldest whose process lives may take the lock. heavy-lock.ts writes and reads the same names.
QUEUE=$HOME/.cache/roguelike/heavy.queue
locked=0
ticket=""
heavy_first() {
  local t pid
  for t in "$QUEUE"/*; do # The glob sorts by name, so by time.
    [[ $t != "$ticket" ]] || return 0
    pid=${t##*/}
    pid=${pid#*-}
    ! kill -0 "${pid%%-*}" 2>/dev/null || return 1
    rm -f "$t"
  done
}
heavy_unlock() {
  [[ -z $ticket ]] || rm -f "$ticket"
  ((locked)) || return 0
  rm -rf "$LOCK"
  locked=0
}
heavy_lock() {
  local began=$SECONDS ownerless=0 pid holder
  mkdir -p "$QUEUE"
  ticket=$QUEUE/${EPOCHREALTIME//[.,]/}-$$-0
  : >"$ticket"
  until heavy_first && mkdir "$LOCK" 2>/dev/null; do
    pid=$(sed -nE 's/.*"pid":([0-9]+).*/\1/p' "$LOCK/owner.json" 2>/dev/null || true)
    holder=$(sed -nE 's/.*"label":"([^"]*)".*/\1/p' "$LOCK/owner.json" 2>/dev/null || true)
    # No owner file: the holder is between mkdir and write, or died there.
    if [[ -z $pid && -d $LOCK ]]; then ownerless=$((ownerless + 1)); else ownerless=0; fi
    if ((ownerless > 5)) || { [[ -n $pid ]] && ! kill -0 "$pid" 2>/dev/null; }; then
      rm -rf "$LOCK"
      continue
    fi
    progress "lock waiting $((SECONDS - began))s for ${holder:-heavy run}"
    sleep 2
  done
  locked=1
  rm -f "$ticket"
  ticket=""
  printf '{"pid":%d,"label":"%s","since":%d000}' "$$" "$label" "$(date +%s)" >"$LOCK/owner.json"
  progress "lock taken"
}
trap 'kill $(jobs -p) 2>/dev/null || true; heavy_unlock; rm -rf "$work"' EXIT
# Live progress: `.. name start|done Ns|<phase>` lines on fd 3 (stderr of the script), which
# project_check shows while the run goes and strips from its result. Steps print their results
# only at the end, so without these a 3-minute run shows nothing until it is over.
exec 3>&2
progress() { echo ".. $*" >&3; }
started=()
declare -A pids=()
run() {
  local name=$1
  shift
  want "$name" || return 0
  started+=("$name")
  progress "$name start"
  (
    began=$SECONDS
    if "$@" >"$work/$name.out" 2>&1; then rc=0; else rc=1; fi
    echo "$rc $((SECONDS - began))" >"$work/$name.rc"
    progress "$name done $((SECONDS - began))s$([[ $rc == 0 ]] || echo ' FAILED')"
  ) &
  pids[$name]=$!
}
report() {
  wait
  local name rc secs
  for name in "${started[@]}"; do
    read -r rc secs <"$work/$name.rc"
    if ((rc == 0)); then
      echo "ok   $name (${secs}s)$([[ -f $work/$name.split ]] && echo " [$(<"$work/$name.split")]")"
      # the eval's score is its result: show it so nobody reruns the script for the number
      if [[ $name == kb-eval ]]; then grep '^kb-eval: ' "$work/$name.out" || true; fi
    else
      echo "FAIL $name (${secs}s)"
      head -n "$MAX_LINES" "$work/$name.out"
      failed=1
      failed_steps+=("$name")
    fi
  done
}
# Every quick step runs, so one run shows all their problems; the compiling ones wait for them.
GATE=(fmt units rules test-data boundary)
step_failed() { [[ -f $work/$1.rc && $(<"$work/$1.rc") == 1\ * ]]; }
# Drops the named steps from this run, if they were wanted, and says why.
skip_steps() { # reason step...
  local why=$1 step dropped=""
  shift
  for step in "$@"; do
    want "$step" || continue
    unset "selected[$step]"
    dropped+=" $step"
  done
  [[ -z $dropped ]] || echo "note not run:$dropped (fix $why first)"
}
failed=0
failed_steps=()

# ADR 0001: game (and front, ADR 0020) must not depend on terminal/graphics crates.
boundary() {
  local forbidden='^(crossterm|ratatui|termion|termwiz|console|bracket-lib|bracket-terminal|macroquad|bevy|wgpu|winit|sdl2|minifb|pixels|egui|eframe|epaint|egui-wgpu|egui_glow|glow|kira|rodio|cpal) '
  local bad crate
  # front is shared by every frontend (ADR 0020), so it draws nothing either.
  for crate in $(scripts/units.sh --crates); do
    # Layer 10's frontends other than front may draw (gui is the eframe one, bench and the tools
    # have no graphics); only the layers below it and front are held to ADR 0001 and 0020.
    [[ $crate == front || $(scripts/units.sh --row "$crate" | cut -f1) -lt 10 ]] || continue
    bad=$(cargo tree -p "$crate" -e no-dev --prefix none --format '{p}' | grep -E "$forbidden" | sort -u || true)
    if [[ -n "$bad" ]]; then
      echo "$crate depends on terminal/graphics crates:"
      echo "$bad"
      return 1
    fi
  done
  local names
  for crate in front gui; do
    # The ECS is game's internals (ADR 0008); frontends go through game functions.
    if cargo tree -p "$crate" -e normal --depth 1 --prefix none --format '{p}' | grep -qE '^hecs ' ||
      grep -rqw hecs "$crate/src"; then
      echo "$crate refers to hecs; expose what it needs through game instead"
      return 1
    fi
    # Frontends send intent (`PlayerAction`) only; game resolves actors and commands (ADR 0001).
    names=$(grep -rnwE 'Command|Entity' "$crate/src" || true)
    if [[ -n "$names" ]]; then
      echo "$crate names game's Command or Entity; send a PlayerAction instead:"
      echo "$names"
      return 1
    fi
  done
}

# docs/MAP.md is what sessions orient from, so a stale one misleads. It is
# generated, so a stale one is rewritten (commit it with the change), not failed.
rewritten=0
map() {
  local tmp
  tmp=$(mktemp)
  trap 'rm -f "$tmp"' RETURN
  scripts/map.sh "$tmp"
  if ! cmp -s "$tmp" docs/MAP.md; then
    cp "$tmp" docs/MAP.md
    rewritten=$((rewritten + 1))
    echo "note docs/MAP.md was stale: rewritten, commit it with the change"
  fi
}

# The README list under `## Notes` is generated from the notes' summaries (CLAUDE.md imports it
# into every session), so a stale one is rewritten like the map.
memory_index() {
  local tmp
  tmp=$(mktemp)
  trap 'rm -f "$tmp"' RETURN
  scripts/memory-index.sh "$tmp"
  if ! cmp -s "$tmp" docs/memory/README.md; then
    cp "$tmp" docs/memory/README.md
    rewritten=$((rewritten + 1))
    echo "note docs/memory/README.md list was stale: rewritten, commit it with the change"
  fi
}

# A plan's frontmatter status mirrors its slice headings (scripts/plans.sh --sync); generated, so
# rewritten like the map.
plan_status() {
  local plan
  for plan in $(scripts/plans.sh --sync); do
    rewritten=$((rewritten + 1))
    echo "note $plan status was stale: rewritten, commit it with the change"
  done
}

# docs/decisions/README.md: an ADR's status and supersession live in its frontmatter, which
# knowledge-base searches filter on, so a typo or a one-sided supersession hides a decision.
# docs/schemas/*.md: the schemas' strict rules, mirrored here in one gawk pass because each `bm`
# call costs seconds of Python startup. The mirror can drift from basic-memory's own reading, so
# `bm schema validate` still runs once the shared stamp is BM_EVERY_DAYS old (or CHECK_BM=1).
decisions() {
  local out
  out=$(fd -e md . docs -E MAP.md -X gawk '
    # Either quote: bm_edit set_metadata writes '"'"'0005'"'"'.
    function val(s) { sub(/^[^:]*: */, "", s); gsub(/^["'"'"']|["'"'"']$/, "", s); return s }
    FNR == 1 { fm = ($0 == "---"); fence = 0; next }
    fm && /^---$/ { fm = 0; next }
    fm && /^(type|status|open_slices|supersedes|superseded_by|updated|commit):/ {
      k = $0; sub(/:.*/, "", k); f[FILENAME, k] = val($0); next
    }
    fm { next }
    /^ *(```|~~~)/ { fence = !fence; next }
    # basic-memory reads an observation from any list item, at any depth, outside code.
    !fence && /^ *([-*+]|[0-9]+\.) +\[decision\] +[^ ]/ { dec[FILENAME] = 1 }
    !fence && /^ *([-*+]|[0-9]+\.) +\[find\] +[^ ]/ { found[FILENAME] = 1 }
    ENDFILE { files[++n] = FILENAME }
    END {
      for (i = 1; i <= n; i++) {
        x = files[i]; t = f[x, "type"]
        if (t == "adr") {
          num = x; sub(/^.*\//, "", num); num = substr(num, 1, 4); adr[num] = x
        }
      }
      for (i = 1; i <= n; i++) {
        x = files[i]; t = f[x, "type"]
        if (t == "adr") {
          num = x; sub(/^.*\//, "", num); num = substr(num, 1, 4)
          st = f[x, "status"]; by = f[x, "superseded_by"]; sup = f[x, "supersedes"]
          if (st == "proposed" || st == "accepted") {
            if (by != "") print x ": superseded_by but status " st
          } else if (st == "superseded") {
            if (by == "") print x ": superseded without superseded_by"
            else if (f[adr[by], "supersedes"] != num) print x ": superseded_by " by ", which does not say supersedes"
          } else print x ": status '"'"'" st "'"'"' is not proposed, accepted or superseded"
          if (sup != "" && f[adr[sup], "superseded_by"] != num) print x ": supersedes " sup ", which does not say superseded_by"
          if (!dec[x]) print x ": no '"'"'- [decision]'"'"' line (docs/schemas/adr.md)"
        } else if (t == "plan") {
          st = f[x, "status"]
          if (st != "open" && st != "done") print x ": status '"'"'" st "'"'"' is not open or done (docs/schemas/plan.md)"
          if (f[x, "open_slices"] !~ /^[0-9]+$/) print x ": open_slices is not an integer (docs/schemas/plan.md)"
        } else if (t == "brief") {
          if (!found[x]) print x ": no [find] line (docs/schemas/brief.md)"
          if (f[x, "updated"] !~ /^[0-9]+-[0-9]+-[0-9]+$/) print x ": updated is not a date (docs/schemas/brief.md)"
          if (f[x, "commit"] == "") print x ": no commit (docs/schemas/brief.md)"
        }
      }
    }')
  [[ -z $out ]] || { printf '%s\n' "$out"; return 1; }
  # A search hit shows only an observation's first line, so a `- [category] …` line must not wrap.
  local wrapped
  wrapped=$(rg -n -U --pcre2 '^- \[[a-z-]+\][^\n]*\n {2,}(?!- |\d+\. )\S' docs --glob '!MAP.md')
  if [[ -n $wrapped ]]; then
    echo "a '- [category]' observation wraps; join it into one line (docs/decisions/README.md):"
    printf '%s\n' "$wrapped"
    return 1
  fi
  # The stamp sits in the shared git dir so every worktree counts the same days. bm indexes the
  # project's path (the main checkout's docs/), which is what lands anyway.
  local stamp report
  stamp="$(git rev-parse --path-format=absolute --git-common-dir)/check-bm-validated"
  if [[ ${CHECK_BM:-} == 1 || -z $(find "$stamp" -mmin -$((${BM_EVERY_DAYS:-3} * 1440)) 2>/dev/null) ]]; then
    bm reindex -p roguelike --search >/dev/null 2>&1
    report=$(bm schema validate --project roguelike --strict 2>&1) || true
    if ! rg -q ' 0 errors$' <<<"$report"; then
      echo "bm schema validate fails where the gawk mirror passed: fix the note, and the mirror in this step:"
      rg '│ *(fail|error)|Summary|rror' <<<"$report" || printf '%s\n' "$report"
      return 1
    fi
    touch "$stamp"
  fi
}

# File names only; `cargo fmt` fixes them, so the diff is noise.
# The generated files first, in this shell: they count `rewritten`, and the doc steps read them.
! want map || map # Prints only when it rewrote the map.
! want memory-index || memory_index # Prints only when it rewrote the list.
! want plan-status || plan_status # Prints only when it rewrote a plan.
run fmt      cargo fmt --all --check -- -l
run decisions decisions
run boundary boundary
# scripts/units.tsv: each crate's line budget and the layers it may depend on (ADR on game crates).
run units    bash -c 'scripts/units.sh --test && scripts/units.sh'
# docs/plans/README.md: every game-system plan says what it reads and what reads it.
run connections bash -c 'scripts/connections.sh --test && scripts/connections.sh'
# docs/plans/README.md (Format): plans stay readable a part at a time.
run plans    bash -c 'scripts/plans.sh --lint --test && scripts/plans.sh --lint'
# docs/ is a basic-memory project: a link to a missing note would create an empty one.
run links    scripts/links.sh
# docs/glossary.md: one word per concept in what agents read.
run glossary scripts/glossary.sh
# Skills are followed blindly, so a renamed file or function must not leave one pointing at nothing.
run skills   scripts/skills.sh
# The shell guards fail open, so a broken pattern would pass everything unnoticed.
run hooks    scripts/test-hooks.sh
# Tests reach the shipped data only through `testkit::data()`, which the nudge can redirect
# (docs/plans/content-free-tests.md); front and gui tests use fixtures/data.
test_data() {
  local stray
  stray=$(rg -n '\.\./data\b' game/src front/src gui/src -g '!game/src/testkit.rs' -g '!gui/src/main.rs' || true)
  if [[ -n $stray ]]; then
    echo "load test content through testkit::data() (game) or fixtures/data (front, gui):"
    echo "$stray"
    return 1
  fi
}
# sgconfig.yml: the invariants clippy can't express, as ast-grep rules, each checked by its own cases.
run rules    bash -c 'ast-grep test --skip-snapshot-tests >/dev/null && ast-grep scan --report-style short'
run test-data test_data
gate_failed=""
for step in "${GATE[@]}"; do
  [[ -n ${pids[$step]:-} ]] || continue
  wait "${pids[$step]}"
  ! step_failed "$step" || gate_failed+="${gate_failed:+, }$step"
done
[[ -z $gate_failed ]] || skip_steps "$gate_failed" cycles core clippy test nudge
# Any cycle among systems fails (docs/plans/untangle.md): the layers hold. After the gate, since a
# source change makes them index the code again (25-30 s); beside the lock, as they compile nothing.
run cycles   scripts/systems.py --cycles 0
run core     scripts/systems.py --core-max 0
# From here to heavy_unlock one run at a time on this machine; the steps above are already going.
if want clippy || want test || want nudge; then heavy_lock; fi
run clippy   cargo clippy "${pkg_flags[@]}" --all-targets --quiet -- -D warnings
# Scoped: only the touched modules of the touched crates. Plain runs and gates take the whole
# workspace. Always one cargo call over one set of crates with `testing` on: a crate tested by
# itself resolves other features than it does beside its dependents, and cargo then compiles it and
# everything above it a second time. cargo-test.ts passes the same features, to share the build.
# --no-fail-fast: a second failing crate must show in this run, not after the next full one.
# The time is split so a slow step says where it went: `build` compiles the test binaries (cargo
# test --no-run), `run` is only the tests executing. `report` prints both beside the total.
run_tests() {
  local began=$SECONDS built crate m features="" rc=0 host
  local -a flags=("${pkg_flags[@]}") filters=()
  for crate in "${PKGS[@]}"; do
    ! grep -q '^testing = ' "$crate/Cargo.toml" || features+="${features:+,}$crate/testing"
    for m in ${scope[$crate]:-}; do filters+=("$m::"); done
  done
  [[ -z $features ]] || flags+=(--features "$features")
  progress "test compiling"
  cargo test "${flags[@]}" --no-run --quiet || return 1
  built=$SECONDS
  progress "test running (compiled in $((built - began))s)"
  # Each test's time, for the `slow` lines below: a test over a second usually tests the wrong
  # thing (a whole life lived to read one number), and nothing else shows it.
  host=$(rustc -vV | sed -n 's/^host: //p' | tr 'a-z-' 'A-Z_')
  export TEST_TIMES=$PWD/target/test-times
  rm -rf "$TEST_TIMES"
  mkdir -p "$TEST_TIMES"
  export "CARGO_TARGET_${host}_RUNNER=$PWD/scripts/test-times.sh"
  if ((! changed_mode)); then
    cargo test "${flags[@]}" --no-fail-fast --quiet || rc=1
  elif ((${#filters[@]} > 0)); then
    cargo test "${flags[@]}" --no-fail-fast --quiet -- "${filters[@]}" || rc=1
  fi
  echo "build $((built - began))s, run $((SECONDS - built))s" >"$work/test.split"
  # A line is `ok some::test <1.234s>`.
  cat "$TEST_TIMES"/* 2>/dev/null | tr -d '<>' |
    awk '$NF + 0 >= 1 { print "slow " $2 " (" $NF + 0 "s)" }' | sort -t'(' -k2 -rn | head -10 >"$work/test.slow" || true
  return "$rc"
}
# Clippy and the tests both compile the workspace: side by side they fight over the cores and the
# target lock, so the tests start once clippy is done (its subshell always exits 0).
[[ -z ${pids[clippy]:-} ]] || wait "${pids[clippy]}"
! step_failed clippy || skip_steps clippy test nudge
run test     run_tests
# Game tests may not pin the shipped numbers: they run again on a copy with the numbers moved.
run nudge    scripts/nudge.sh
for step in clippy test nudge; do
  [[ -z ${pids[$step]:-} ]] || wait "${pids[$step]}"
done
heavy_unlock
# docs/plans/kb-upkeep.md: the search question set, a floor on how many the docs still answer.
run kb-eval  scripts/kb-eval.sh
report
# These never fail the step: a loaded machine makes any test slow now and then.
[[ ! -s $work/test.slow ]] || cat "$work/test.slow"
# The explicit last line: an empty or cut-off output (a backgrounded run) is never a pass.
if ((failed)); then
  echo "FAIL: ${failed_steps[*]}"
elif ((rewritten)); then
  echo "PASS (rewrote $rewritten generated file(s); commit them)"
else
  echo "PASS"
fi
exit "$failed"
