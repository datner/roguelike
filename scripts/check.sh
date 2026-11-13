#!/usr/bin/env bash
# The single "is it done?" gate for humans and agents.
# Quiet on success (one line per step); on failure prints only the failing
# step's output, capped, so agent context isn't flooded.
#
# Usage: scripts/check.sh [STEP|GROUP]...   (none: every step)
#   groups: docs (the doc checks, no cargo), lint (docs + fmt, boundary, test-data, clippy),
#           tests (test, nudge)
#   steps:  fmt map plan-status decisions boundary connections plans links skills clippy
#           test-data test nudge
set -euo pipefail
cd "$(dirname "$0")/.."

MAX_LINES=${CHECK_MAX_LINES:-120}

STEPS=(fmt map plan-status decisions boundary connections plans links glossary skills clippy test-data test nudge)
declare -A STEP_GROUPS=(
  [docs]="map plan-status decisions connections plans links glossary skills"
  [lint]="fmt map plan-status decisions boundary connections plans links glossary skills clippy test-data"
  [tests]="test nudge"
)
declare -A selected=()
if (($# == 0)); then
  for step in "${STEPS[@]}"; do selected[$step]=1; done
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
  local out
  if out=$("$@" 2>&1); then
    echo "ok   $name"
  else
    echo "FAIL $name"
    echo "$out" | head -n "$MAX_LINES"
    failed=1
  fi
}
# Every step runs, so one run shows every problem.
failed=0

# ADR 0001: game (and front, ADR 0020) must not depend on terminal/graphics crates.
boundary() {
  local forbidden='^(crossterm|ratatui|termion|termwiz|console|bracket-lib|bracket-terminal|macroquad|bevy|wgpu|winit|sdl2|minifb|pixels|egui|eframe|epaint|egui-wgpu|egui_glow|glow) '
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
map() {
  local tmp
  tmp=$(mktemp)
  trap 'rm -f "$tmp"' RETURN
  scripts/map.sh "$tmp"
  if ! cmp -s "$tmp" docs/MAP.md; then
    cp "$tmp" docs/MAP.md
    echo "note docs/MAP.md was stale: rewritten, commit it with the change"
  fi
}

# A plan's frontmatter status mirrors its slice headings (scripts/plans.sh --sync); generated, so
# rewritten like the map.
plan_status() {
  local plan
  for plan in $(scripts/plans.sh --sync); do
    echo "note $plan status was stale: rewritten, commit it with the change"
  done
}

# docs/decisions/README.md: an ADR's status and supersession live in its frontmatter, which
# knowledge-base searches filter on, so a typo or a one-sided supersession hides a decision.
decisions() {
  local adr status by sup out=""
  field() { rg -m1 -N "^$1: \"?([^\"]*)\"?\$" -r '$1' "$2" || true; }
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
}

# File names only; `cargo fmt` fixes them, so the diff is noise.
run fmt      cargo fmt --all --check -- -l
! want map || map # Prints only when it rewrote the map.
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
run clippy   cargo clippy --workspace --all-targets --quiet -- -D warnings
run test-data test_data
run test     cargo test --workspace --quiet
# Game tests may not pin the shipped numbers: they run again on a copy with the numbers moved.
run nudge    scripts/nudge.sh
exit "$failed"
