#!/usr/bin/env bash
# A child's worktree for fanning slices out: its own checkout, dev shell and
# seeded target, so children build in parallel without sharing one
# CARGO_TARGET_DIR (docs/plans/slice-fanning.md, slice 6).
#
#   scripts/fan.sh NAME           make a worktree for NAME on branch fan/NAME
#   scripts/fan.sh --land NAME    rebase it onto this checkout's branch, then remove it
#                                 and close the Rex window a builder ran in (label NAME-*)
#
# Worktrees live in ${FAN_DIR:-~/.tsk/worktrees/<repo>}, where tsk keeps its own,
# so a fan-out never litters the directory that holds the repo.
#
# Never point two worktrees at one CARGO_TARGET_DIR: an artifact's name
# carries no hash of its source, so each tree's build of game, front, gui and
# bench overwrites the other's and both rebuild every turn.
#
# A seeded target is a clone of this checkout's (APFS clonefile): it shares
# its blocks until either side writes, so it is instant and costs almost no
# disk at first, and grows as the child builds. It drifts from this checkout
# while both build: land the child's work and delete the worktree rather than
# keeping it around.
#
# Children run with RUSTC_WRAPPER=sccache CARGO_INCREMENTAL=0 in their own
# environment only (the dev shell has sccache): the workspace crates then hit
# one cache across worktrees while the owner's incremental builds stay as they
# were. Measured on this machine, a touched build: an empty worktree about 45 s
# for `gui`, a seeded one about 25 s, a warm sccache about 6 s.
set -euo pipefail
cd "$(dirname "$0")/.."
repo=$(basename "$PWD")
base=${FAN_DIR:-$HOME/.tsk/worktrees/$repo}
branch=$(git rev-parse --abbrev-ref HEAD)

if [[ ${1:-} == --land ]]; then
  name=${2:?usage: fan.sh --land NAME}
  wt="$base/$repo-$name"
  git -C "$wt" rebase "$branch"
  git merge --ff-only "fan/$name"
  git worktree remove "$wt"
  git branch -d "fan/$name"
  # A builder's window outlives its work unless closed; it is labelled NAME-<agent>.
  if command -v rex >/dev/null 2>&1 && [[ -n ${REX_BLOCK:-} ]]; then
    rex window ls 2>/dev/null |
      awk -v n="$name-" 'index($2, n) == 1 { print $3 }' |
      xargs -r rex window close 2>/dev/null || true
  fi
  exit 0
fi

name=${1:?usage: fan.sh NAME}
wt="$base/$repo-$name"
if [[ -d $wt ]]; then
  echo "reusing $wt"
else
  mkdir -p "$base"
  git worktree add -b "fan/$name" "$wt" HEAD
fi
direnv allow "$wt" >/dev/null 2>&1 || true
if [[ ! -e $wt/target && -d target ]]; then
  /bin/cp -c -R target "$wt/target"
fi
echo "fan out: cd $wt && export RUSTC_WRAPPER=sccache CARGO_INCREMENTAL=0"
echo "land:    scripts/fan.sh --land $name"
