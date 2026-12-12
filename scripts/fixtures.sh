#!/usr/bin/env bash
# `fixtures/data/` is the content `front` and `gui` tests and the shots run on: a copy of `data/`
# taken when the data's format last changed, so balance and new content never move a flow test or a
# screenshot (docs/plans/content-free-tests.md). Refresh it only when the copy no longer loads (a
# renamed or required field), then run `scripts/shots.sh --check` and update what moved, in one commit
# with the format change.
# Usage: fixtures.sh            Copies all of data/ over fixtures/data/.
#        fixtures.sh FILE...    Copies only these files (paths under data/, with or without the
#                               `data/` prefix), for a format change that touches a few files.
# Why the FILE form: a whole refresh also pulls in every balance and content change since the last
# one (~40 files once) and breaks front tests; agents copied single files by hand instead.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ $# -eq 0 ]; then
  rm -rf fixtures/data
  mkdir -p fixtures
  cp -R data fixtures/data
  echo "fixtures/data refreshed from data/: run scripts/shots.sh --check and the front and gui tests"
  exit 0
fi

for arg in "$@"; do
  rel="${arg#data/}"
  if [ ! -f "data/$rel" ]; then
    echo "fixtures.sh: no file data/$rel" >&2
    exit 1
  fi
done
for arg in "$@"; do
  rel="${arg#data/}"
  mkdir -p "fixtures/data/$(dirname "$rel")"
  cp "data/$rel" "fixtures/data/$rel"
  echo "copied data/$rel"
done
echo "run scripts/shots.sh --check and the front and gui tests"
