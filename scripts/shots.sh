#!/usr/bin/env bash
# Renders gui screens to PNGs, so drawing can be looked at without opening
# the window, or checks them against their references. Needs a GPU; not part
# of check.sh.
#
#   scripts/shots.sh <dir> [shot...] [--crop map|side|bottom]
#       Renders into <dir> and prints the PNGs written.
#   scripts/shots.sh --check [shot...]
#       Compares with gui/tests/snapshots/; on a mismatch prints the
#       <shot>.diff.png to look at, and fails.
#   scripts/shots.sh --update [shot...]
#       Rewrites the references that changed (commit them with the change).
#
# shots: `SHOTS` in gui/src/app/shots.rs, the one list (default all);
# fx is the effects animating, 100 ms a frame, left to right; slide is a step's
# slide in five frames, the view scrolling; blow is a heavy blow (before, lean,
# contact held, recoil, after); dying is the same blow killing: contact held,
# recoil, the glyph sinking through blood, bare ground; ground is a pool at
# 0, 2 and 4 s then grass leaning as the hero steps off it (mid-step, leaned,
# upright); dust is the hero's pool of light at 0, 4 and 8 s then a step
# east, the motes turning (the other shots have no weather); embers is the
# hero's torch shedding embers at 6.0, 6.7 and 7.4 s, each frame 5 x 4 tiles
# with the hero at the bottom centre (the other shots have none); sway is the held
# torch's pool moving, half a second a frame, a cave room above a corridor
# (frames for a clip: the ignored test sway_clip); grow is a dodge
# that raises Dodge: the blow, then the word rising at 0.2, 0.6 and 1.0 s;
# opening is a trip making an opening: before, the burst, the `!` rising,
# hovering, spent, and under them the whole map at the burst (the streaks at
# its edges); mirror-7 and mirror-9 are the Caves' floors 7 and 9 whole, a
# tile to 6 px, to judge the mirrored deep. Reading an image
# costs about width × height / 750 tokens: render only what a change touches,
# cropped to the region it touched.
set -euo pipefail
usage="usage: scripts/shots.sh <dir>|--check|--update [shot...] [--crop map|side|bottom]"
case ${1:?$usage} in
--check | --update)
  mode=${1#--}
  dir=$(mktemp -d)
  ;;
-*)
  # Why: an unknown flag (`--help`) was once taken for <dir> and created.
  echo "$usage" >&2
  exit 2
  ;;
*)
  mode=render
  dir=$1
  ;;
esac
shift
shots=()
crop=all
while (($#)); do
  case $1 in
  --crop)
    crop=${2:?--crop needs map, side or bottom}
    shift 2
    ;;
  *)
    shots+=("$1")
    shift
    ;;
  esac
done
mkdir -p "$dir"
env=(GUI_SCREENSHOTS="$dir" GUI_CROP="$crop" GUI_SHOTS="$(
  IFS=,
  echo "${shots[*]}"
)")
case $mode in
check) env+=(GUI_CHECK=1 GUI_CROP=all) ;;
update) env+=(GUI_CHECK=1 GUI_CROP=all UPDATE_SNAPSHOTS=1) ;;
esac
if ! out=$(env "${env[@]}" cargo test -q -p gui screenshots -- --ignored 2>&1); then
  grep -E "^[a-z]+: '.*' Image did not match|panicked at|^no " <<<"$out" | grep -v "panicked at" >&2 ||
    echo "$out" | tail -20 >&2
  exit 1
fi
case $mode in
render) for shot in "${shots[@]:-*}"; do printf '%s\n' "$dir"/$shot.png; done ;;
*) echo "ok: ${shots[*]:-all}" ;;
esac
