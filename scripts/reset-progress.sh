#!/usr/bin/env bash
# Starts the game over as a new lineage, so the next new game is a lineage's
# first character (the one-armed man, the fixed first dive). Why: the owner
# replays the first hour; front::saves keeps progress outside the repo.
#
#   scripts/reset-progress.sh            move the lineage and every character
#                                        save into a timestamped backup
#   scripts/reset-progress.sh --restore  move the newest backup back
#
# Nothing is deleted. playtime.csv stays: `cargo balance --calibrate` reads it.
# The save dir is front::saves::default_dir (directories' ProjectDirs).
set -euo pipefail

case $(uname) in
Darwin) data="$HOME/Library/Application Support/roguelike" ;;
*) data="${XDG_DATA_HOME:-$HOME/.local/share}/roguelike" ;;
esac
saves="$data/saves"
backups="$data/backups"

case ${1:-} in
"")
  shopt -s nullglob
  files=("$saves"/*.ron)
  if ((${#files[@]} == 0)); then
    echo "nothing to reset: no .ron in $saves"
    exit 0
  fi
  to="$backups/$(date +%Y%m%d-%H%M%S)"
  mkdir -p "$to"
  mv "${files[@]}" "$to/"
  echo "moved ${#files[@]} file(s) to $to; the next new game starts a lineage"
  ;;
--restore)
  from=$(find "$backups" -mindepth 1 -maxdepth 1 -type d 2>/dev/null | sort | tail -n1)
  [[ -n $from ]] || { echo "no backup in $backups" >&2; exit 1; }
  shopt -s nullglob
  for f in "$from"/*.ron; do
    if [[ -e $saves/${f##*/} ]]; then
      echo "refusing: $saves/${f##*/} exists; run a reset first" >&2
      exit 1
    fi
  done
  mkdir -p "$saves"
  mv "$from"/*.ron "$saves/"
  rmdir "$from"
  echo "restored $from"
  ;;
*)
  echo "usage: scripts/reset-progress.sh [--restore]" >&2
  exit 2
  ;;
esac
