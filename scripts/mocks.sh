#!/usr/bin/env bash
# Renders the mock shots (docs/look.md) from the scenes in docs/look/scenes/
# to docs/look/<scene>.png. Needs a GPU; not part of check.sh.
#
#   scripts/mocks.sh [scene...]     default: every scene
#
# A scene is a text file (format: the header of gui/src/app/mocks.rs). Reading
# an image costs about width x height / 750 tokens: render only the scenes a
# change touches.
set -euo pipefail
cd "$(dirname "$0")/.."
scenes=$(IFS=,; echo "$*")
out=$PWD/docs/look
if ! log=$(GUI_MOCKS="$out" GUI_MOCK_SCENES="$scenes" cargo test -q -p gui mocks::mocks -- --ignored 2>&1); then
  echo "$log" | tail -20 >&2
  exit 1
fi
if (($#)); then
  for scene in "$@"; do printf '%s\n' "$out/$scene.png"; done
else
  ls "$out"/*.png
fi
