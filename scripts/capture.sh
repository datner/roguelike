#!/usr/bin/env bash
# Records the 0.0 gate's capture: a thirty-second fight on the fixture floor,
# played by keys through the headless window on a stepped clock (30 frames a
# second, every motion on, dust showing), then joined by ffmpeg. Needs a GPU
# and ffmpeg (the dev shell has it; a running direnv shell may not yet, so
# `nix develop -c scripts/capture.sh`). Never opens the window.
#
#   scripts/capture.sh [out.mp4]      default docs/look/capture.mp4
#
# The fight is `capture` in gui/src/app/capture.rs: two goblins coming along
# two lines, the hero waiting then striking, exploring when none is left.
# Frames go to a temp directory outside the repo and are deleted after.
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:-docs/look/capture.mp4}
command -v ffmpeg >/dev/null || {
  echo "no ffmpeg: run through 'nix develop -c scripts/capture.sh'" >&2
  exit 1
}
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
GUI_CAPTURE_DIR="$dir" cargo test -q -p gui --release capture::capture -- --ignored >/dev/null
ffmpeg -loglevel error -y -framerate 30 -i "$dir/%04d.png" \
  -c:v libx264 -pix_fmt yuv420p -crf 23 -movflags +faststart "$out"
echo "$out"
