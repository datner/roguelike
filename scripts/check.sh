#!/usr/bin/env bash
# The single "is it done?" gate for humans and agents.
# Quiet on success (one line per step); on failure prints only the failing
# step's output, capped, so agent context isn't flooded.
#
# Usage: scripts/check.sh [STEP|GROUP]...   (none: every step but nudge)
#        scripts/check.sh --changed [REF]   only what the changed files can break: the files
#          differing from REF (default HEAD) plus untracked ones pick the steps and the crates.
#          game/ or the manifests -> everything, but game's tests only for the modules touched
#          (game/src/<module>.rs or game/src/<module>/...); lib.rs, testkit.rs, testing.rs, anything
#          else under game/, the manifests, .cargo/ or data/ -> all of game's tests;
#          data/ -> game and bench; scripts/ alone -> docs, rules
#          and boundary; front/ or fixtures/ -> front
#          and gui; gui/ -> gui; bench/ -> bench; docs only -> the docs group. Never nudge. A slice runs
#          this; a plan's last slice runs the whole, and the main session at a gate runs `full`.
#   groups: docs (the doc checks, no cargo), lint (docs + fmt, boundary, test-data, clippy),
#           tests (test), full (every step, nudge included)
#   nudge reruns game's tests on moved numbers and is the slowest step by far, so it runs only
#   when named (`nudge` or `full`): after adding or changing game tests that read content, and
#   at a gate. Each step prints the seconds it took.
#   steps:  fmt map memory-index plan-status decisions boundary connections plans links skills slice-budget rules
#           clippy test-data test nudge kb-eval
#   kb-eval runs scripts/kb-eval.sh, the search question set; like nudge it runs only when named
#   (`kb-eval` or `full`), since it measures the docs, not the code.
set -euo pipefail
cd "$(dirname "$0")/.."

MAX_LINES=${CHECK_MAX_LINES:-120}

STEPS=(fmt map memory-index plan-status decisions boundary connections plans links glossary skills slice-budget rules clippy test-data test nudge kb-eval)
declare -A STEP_GROUPS=(
  [docs]="map memory-index plan-status decisions connections plans links glossary skills"
  [lint]="fmt map memory-index plan-status decisions boundary connections plans links glossary skills slice-budget rules clippy test-data"
  [tests]="test"
  [full]="${STEPS[*]}"
)
declare -A selected=()
# The crates clippy and the tests cover; empty means the workspace.
PKGS=()
# Set when only game's module files changed: the test step then runs just those modules' tests.
scoped=0
test_mods=()
if [[ ${1:-} == --changed ]]; then
  changed=$({ git diff --name-only "${2:-HEAD}"; git ls-files --others --exclude-standard; } | sort -u)
  set --
  hit() { grep -qE "$1" <<<"$changed"; }
  if [[ -z $changed ]]; then
    echo "nothing changed"
    echo "PASS"
    exit 0
  elif hit '^(game|\.cargo)/|^(Cargo\.(toml|lock)|rust-toolchain\.toml|flake\.(nix|lock))$'; then
    : # Everything depends on these: every step, the whole workspace.
  elif hit '^data/'; then
    # Only game's tests and the bench read `data/`; front and gui load the frozen `fixtures/data/`.
    PKGS+=(game bench)
    set -- docs fmt boundary rules clippy test-data test
    hit '^(front|fixtures|gui)/' && PKGS+=(front gui)
    mapfile -t PKGS < <(printf '%s\n' "${PKGS[@]}" | sort -u)
  elif hit '^scripts/' && ! hit '^(front|fixtures|gui|bench)/'; then
    set -- docs rules boundary # Scripts hold no Rust: the doc and rule checks cover them.
  else
    hit '^(front|fixtures)/' && PKGS+=(front gui)
    hit '^gui/' && PKGS+=(gui)
    hit '^bench/' && PKGS+=(bench)
    set -- docs
    if ((${#PKGS[@]} > 0)); then
      set -- docs fmt boundary rules clippy test-data test
      mapfile -t PKGS < <(printf '%s\n' "${PKGS[@]}" | sort -u)
    fi
  fi
  # Scope game's tests to the touched modules only when every game change is a module file.
  # lib, testkit and testing are shared by every module, so they keep the whole suite.
  game_files=$(grep -E '^game/' <<<"$changed" || true)
  if [[ -n $game_files ]] &&
    ! grep -qvE '^game/src/[a-z0-9_]+(\.rs|/)' <<<"$game_files" &&
    ! grep -qE '^game/src/(lib|testkit|testing)\.rs$' <<<"$game_files" &&
    ! hit '^(\.cargo/|Cargo\.(toml|lock)|rust-toolchain\.toml|flake\.(nix|lock)|data/)'; then
    scoped=1
    mapfile -t test_mods < <(sed -E 's#^game/src/([a-z0-9_]+)(\.rs|/).*#\1#' <<<"$game_files" | sort -u)
  fi
  scope_note=""
  ((scoped)) && scope_note=" (game tests: ${test_mods[*]})"
  echo "checking: ${*:-everything}${PKGS[*]:+ (${PKGS[*]})}${scope_note}"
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

run() {
  local name=$1
  shift
  want "$name" || return 0
  local out began=$SECONDS
  if out=$("$@" 2>&1); then
    echo "ok   $name ($((SECONDS - began))s)"
    # the eval's score is its result: show it so nobody reruns the script for the number
    if [[ $name == kb-eval ]]; then grep '^kb-eval: ' <<<"$out" || true; fi
  else
    echo "FAIL $name ($((SECONDS - began))s)"
    echo "$out" | head -n "$MAX_LINES"
    failed=1
    failed_steps+=("$name")
  fi
}
# Every step runs, so one run shows every problem.
failed=0
failed_steps=()

# ADR 0001: game (and front, ADR 0020) must not depend on terminal/graphics crates.
boundary() {
  local forbidden='^(crossterm|ratatui|termion|termwiz|console|bracket-lib|bracket-terminal|macroquad|bevy|wgpu|winit|sdl2|minifb|pixels|egui|eframe|epaint|egui-wgpu|egui_glow|glow|kira|rodio|cpal) '
  local bad crate
  # front is shared by every frontend (ADR 0020), so it draws nothing either.
  for crate in game front; do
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
decisions() {
  local adr status by sup out=""
  # Either quote: bm_edit's set_metadata writes '0005'.
  field() { rg -m1 -N "^$1: [\"']?([^\"']*)[\"']?\$" -r '$1' "$2" || true; }
  adr_file() { fd -1 "^$1-" docs/decisions; }
  for adr in docs/decisions/0*.md; do
    status=$(field status "$adr") by=$(field superseded_by "$adr") sup=$(field supersedes "$adr")
    case $status in
    proposed | accepted) [[ -z $by ]] || out+="$adr: superseded_by but status $status"$'\n' ;;
    superseded)
      if [[ -z $by ]]; then
        out+="$adr: superseded without superseded_by"$'\n'
      elif [[ $(field supersedes "$(adr_file "$by")") != "$(basename "$adr" | cut -c1-4)" ]]; then
        out+="$adr: superseded_by $by, which does not say supersedes"$'\n'
      fi
      ;;
    *) out+="$adr: status '$status' is not proposed, accepted or superseded"$'\n' ;;
    esac
    if [[ -n $sup && $(field superseded_by "$(adr_file "$sup")") != "$(basename "$adr" | cut -c1-4)" ]]; then
      out+="$adr: supersedes $sup, which does not say superseded_by"$'\n'
    fi
  done
  [[ -z $out ]] || { printf '%s' "$out"; return 1; }
  # docs/schemas/adr.md: every ADR states its decisions as `- [decision]` lines, which searches
  # return one fact at a time. The index is refreshed first so the check sees the files as they are.
  local report
  bm reindex -p roguelike --search >/dev/null 2>&1
  report=$(bm schema validate adr --project roguelike --strict 2>&1) || true
  if ! rg -q ' 0 errors$' <<<"$report"; then
    echo "an ADR has no '- [decision]' line (docs/schemas/adr.md, docs/decisions/README.md):"
    rg '│ *fail|Summary|rror' <<<"$report" || printf '%s\n' "$report"
    return 1
  fi
  # docs/schemas/plan.md (strict) and memory.md (warn: two notes lack a `[rule]`, so only errors fail).
  report=$(bm schema validate plan --project roguelike --strict 2>&1) || true
  if ! rg -q ' 0 errors$' <<<"$report"; then
    echo "a plan fails docs/schemas/plan.md (status, open_slices, decision/why lines):"
    rg '│ *(fail|error)|Summary|rror' <<<"$report" || printf '%s\n' "$report"
    return 1
  fi
  report=$(bm schema validate memory --project roguelike 2>&1) || true
  if ! rg -q ' 0 errors$' <<<"$report"; then
    echo "a memory note fails docs/schemas/memory.md:"
    rg '│ *(fail|error)|Summary|rror' <<<"$report" || printf '%s\n' "$report"
    return 1
  fi
  # A search hit shows only an observation's first line, so a `- [category] …` line must not wrap.
  local wrapped
  wrapped=$(rg -n -U --pcre2 '^- \[[a-z-]+\][^\n]*\n {2,}(?!- |\d+\. )\S' docs --glob '!MAP.md')
  if [[ -n $wrapped ]]; then
    echo "a '- [category]' observation wraps; join it into one line (docs/decisions/README.md):"
    printf '%s\n' "$wrapped"
    return 1
  fi
}

# File names only; `cargo fmt` fixes them, so the diff is noise.
run fmt      cargo fmt --all --check -- -l
! want map || map # Prints only when it rewrote the map.
! want memory-index || memory_index # Prints only when it rewrote the list.
! want plan-status || plan_status # Prints only when it rewrote a plan.
run decisions decisions
run boundary boundary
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
# .claude/hooks/slice-budget.sh: the Slice agent's guards, against synthetic hook inputs.
run slice-budget scripts/test-slice-budget.sh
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
run clippy   cargo clippy "${pkg_flags[@]}" --all-targets --quiet -- -D warnings
run test-data test_data
# Scoped: the other crates' tests as usual, then each touched game module (`cargo test` takes one
# name filter per run). Plain runs and gates take the whole workspace.
run_tests() {
  if ((scoped)); then
    cargo test --workspace --exclude game --quiet || return 1
    local m
    for m in "${test_mods[@]}"; do cargo test -p game "$m::" --quiet || return 1; done
  else
    cargo test "${pkg_flags[@]}" --quiet
  fi
}
run test     run_tests
# Game tests may not pin the shipped numbers: they run again on a copy with the numbers moved.
run nudge    scripts/nudge.sh
# docs/plans/kb-upkeep.md: the search question set, a floor on how many the docs still answer.
run kb-eval  scripts/kb-eval.sh
# The explicit last line: an empty or cut-off output (a backgrounded run) is never a pass.
if ((failed)); then
  echo "FAIL: ${failed_steps[*]}"
elif ((rewritten)); then
  echo "PASS (rewrote $rewritten generated file(s); commit them)"
else
  echo "PASS"
fi
exit "$failed"
