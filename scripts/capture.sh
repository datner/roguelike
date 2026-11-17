#!/usr/bin/env bash
# Records the 0.0 gate's capture: a thirty-second fight on the fixture floor,
# played by keys through the headless window on a stepped clock (30 frames a
# second, every motion on, dust showing), then joined by ffmpeg with its sound:
# what the window's `Player` would have started on that clock (a collecting
# device, no audio device), mixed offline at the game's levels with the room
# tone and its drips, AAC at 96k. Needs a GPU and ffmpeg (the dev shell has
# it; a running direnv shell may not yet, so `nix develop -c scripts/capture.sh`).
# Never opens the window or an audio device.
#
#   scripts/capture.sh [out.mp4]      default docs/look/capture.mp4
#
# The fight is `capture` in gui/src/app/capture.rs: two goblins coming along
# two lines, the hero waiting then striking, exploring when none is left.
# Frames and the WAV go to a temp directory outside the repo and are deleted
# after. Prints what sounds when, then ffprobe's streams for the result.
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:-docs/look/capture.mp4}
command -v ffmpeg >/dev/null || {
  echo "no ffmpeg: run through 'nix develop -c scripts/capture.sh'" >&2
  exit 1
}
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
GUI_CAPTURE_DIR="$dir" cargo test -q -p gui --release capture::capture -- --ignored --nocapture >"$dir/log"
rg -v '^frame |^$' "$dir/log" || true
ffmpeg -loglevel error -y -framerate 30 -i "$dir/%04d.png" -i "$dir/capture.wav" \
  -c:v libx264 -pix_fmt yuv420p -crf 23 -c:a aac -b:a 96k -movflags +faststart "$out"
ffprobe -v error -show_entries stream=codec_type,codec_name,duration,nb_frames -of compact "$out"
ls -l "$out" | awk '{print $5, "bytes"}'
echo "$out"
