#!/usr/bin/env bash
# Writes the stand-ins to hear (docs/plans/sound.md, Checked by numbers,
# judged by ear): every sound is synthesised from its row in
# gui/assets/sounds.ron and mixed offline at the levels the window plays.
# Opens no audio device and never the window.
#
#   scripts/hear.sh [dir]      default target/hear
#
# Writes <dir>/cues.wav (every cue in Cue::ALL's order, a second or more
# apart, then the Stillness's room tone alone) and <dir>/fight.wav (a short
# fight on the fixture floor, its soundings through sound::soundings, the room
# tone under it). Prints each sound's numbers, each cue's start in the sheet
# and each sounding of the fight. The test is `hear` in gui/src/app/hear.rs.
# Not tracked: never commit the WAVs.
set -euo pipefail
cd "$(dirname "$0")/.."
dir=${1:-target/hear}
mkdir -p "$dir"
dir=$(cd "$dir" && pwd)
GUI_HEAR_DIR="$dir" cargo test -q -p gui --release app::hear::hear -- --ignored --nocapture --exact 2>&1 |
  grep -v -e '^running ' -e '^test result' -e '^$' -e '^test app::hear'
echo "$dir/cues.wav"
echo "$dir/fight.wav"
