#!/usr/bin/env bash
# A child's worktree for fanning slices out: its own checkout, dev shell and
# seeded target, so children build in parallel without sharing one
# CARGO_TARGET_DIR (docs/plans/slice-fanning.md, slice 6).
#
#   scripts/fan.sh NAME           make ../<repo>-NAME on branch fan/NAME
#   scripts/fan.sh --land NAME    rebase it onto this checkout's branch, then remove it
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
base=$(dirname "$PWD")
branch=$(git rev-parse --abbrev-ref HEAD)

if [[ ${1:-} == --land ]]; then
  name=${2:?usage: fan.sh --land NAME}
  wt="$base/$repo-$name"
  git -C "$wt" rebase "$branch"
  git merge --ff-only "fan/$name"
  git worktree remove "$wt"
  git branch -d "fan/$name"
  exit 0
fi

name=${1:?usage: fan.sh NAME}
wt="$base/$repo-$name"
if [[ -d $wt ]]; then
  echo "reusing $wt"
else
  git worktree add -b "fan/$name" "$wt" HEAD
fi
direnv allow "$wt" >/dev/null 2>&1 || true
if [[ ! -e $wt/target && -d target ]]; then
  /bin/cp -c -R target "$wt/target"
fi
echo "fan out: cd $wt && export RUSTC_WRAPPER=sccache CARGO_INCREMENTAL=0"
echo "land:    scripts/fan.sh --land $name"
