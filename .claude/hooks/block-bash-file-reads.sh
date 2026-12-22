#!/usr/bin/env bash
# PreToolUse(Bash) hook: steer file reading to Read/Bash. Blocks a
# pipeline that *starts* with a reader given a file operand; filters fed by a
# pipe, heredocs, `cat > f` and `sed -i` pass. Fails open on anything odd:
# a false block confuses the agent, a false allow costs nothing.
cmd=$(jq -r '.tool_input.command // empty' 2>/dev/null) || exit 0
set -f # words are data, never globs

# Heredoc bodies aren't commands; keep only the line that opens one.
[[ $cmd == *'<<'* ]] && cmd=${cmd%%$'\n'*}
cmd=${cmd//$'\\\n'/ }
# Quoted strings become one opaque word, so `rg "a|cat b"` doesn't split.
# A double-quoted word with an expansion ("$f") is a runtime path: DYN, not Q.
cmd=$(printf '%s' "$cmd" | sed -E "s/\"[^\"]*[\$\`][^\"]*\"/DYN/g; s/'[^']*'/Q/g; s/\"([^\"\\\\]|\\\\.)*\"/Q/g; s/[0-9]*>&[0-9-]*/ /g")
for op in '||' '&&' ';' '&' '(' ')' $'\n'; do cmd=${cmd//"$op"/$'\n;\n'}; done
cmd=${cmd//'|'/$'\n|\n'}

reads_file() {
  while [[ $1 == [A-Za-z_]*=* || $1 == do || $1 == then || $1 == else ]]; do shift; done
  local name=${1##*/} min n=0 a
  local root=${CLAUDE_PROJECT_DIR:-$PWD}
  # rg with a long context (`-A40`, `-C 60`) is reading the file around a hit.
  if [[ $name == rg ]]; then
    local w next=0
    for w in "$@"; do
      if ((next)) || [[ $w =~ ^-[ABC]?[0-9]+$ || $w =~ ^--(after|before)?-?context=?[0-9]*$ ]]; then
        if [[ ${w//[^0-9]/} =~ ^[0-9]+$ ]] && ((${w//[^0-9]/} >= 10)); then
          why="rg context of $w is over the cap of 9 lines: rerun with -A9, or rg -n and then one Read at offset N-5, limit 20 from the hit line."
          return 0
        fi
        next=0
      fi
      [[ $w == -[ABC] || $w == --context || $w == --after-context || $w == --before-context ]] && next=1
    done
    return 1
  fi
  case $name in
  cat | head | tail | less | more | nl) min=1 ;;
  sed | awk) min=2 ;; # program + file
  *) return 1 ;;
  esac
  shift
  while (($#)); do
    a=$1
    shift
    case $a in
    '<<'*) [[ $a == '<<' || $a == '<<<' ]] && shift ;;
    '<'*) return 0 ;;
    '>' | '>>' | [0-9]'>' | [0-9]'>>') shift ;;
    '>'* | [0-9]'>'*) ;;
    -i* | --in-place*) [[ $name == sed ]] && return 1 ;;
    -e | -f) [[ $name == sed || $name == awk ]] && shift && min=1 ;;
    -n | -c) [[ $name == head || $name == tail ]] && shift ;;
    -v | -F) [[ $name == awk ]] && shift ;;
    -?*) ;;
    /dev/* | /tmp/* | /private/tmp/*) ;; # scratch output, not a project file
    # The guard caps loitering in the repo's code and docs, not tool choice.
    # Outside the repo (a log under /var/folders, a session file, /nix/store)
    # is not loitering. A runtime path ("$f", a loop variable) is bounded when
    # head/tail/sed/awk limit it themselves; cat/less/more/nl are unbounded, so
    # they still count. A glob inside the repo is a dump of many files: it counts.
    '~'*) ;;
    /*) [[ $a == "$root"/* ]] && ((n++)) ;;
    *'$'* | DYN) [[ $name == cat || $name == less || $name == more || $name == nl ]] && ((n++)) ;;
    *) ((n++)) ;;
    esac
  done
  ((n >= min)) || return 1
  why="$name on a file is a read of it. Read the file in the same turn (offset/limit for a range; at most 150 lines of a .rs) and resend the call without that segment."
}

# item.sh and map.sh chain only with each other: a hook names the first violation only, so a
# chained rg/sed/head/cat hides one more blocked call.
chain_nav=0 chain_other=0
while IFS= read -r seg; do
  # shellcheck disable=SC2086
  set -- $seg
  while [[ ${1:-} == [A-Za-z_]*=* ]]; do shift; done
  case ${1##*/} in
  item.sh | map.sh) chain_nav=1 ;;
  rg | sed | head | cat) chain_other=1 ;;
  esac
done <<<"$cmd"
if ((chain_nav && chain_other)); then
  echo "Blocked: scripts/item.sh and scripts/map.sh go alone in a Bash call (or with each other), never with rg, sed, head or cat. Nothing ran. Resend as two calls in this turn: the item.sh/map.sh call, and the rg call. item.sh takes several names and paths at once, so a name lookup needs no rg." >&2
  exit 2
fi

piped=0
while IFS= read -r seg; do
  case $seg in
  '|') piped=1 ;;
  ';') piped=0 ;;
  # Unquoted on purpose: split into words (set -f keeps them from globbing).
  # shellcheck disable=SC2086
  *) if ((! piped)) && reads_file $seg; then
    echo "Blocked: $why Nothing in the call ran; resend its other commands as they were. Piping command output into head/tail is fine." >&2
    exit 2
  fi ;;
  esac
done <<<"$cmd"
exit 0
