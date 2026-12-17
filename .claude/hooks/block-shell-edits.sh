#!/usr/bin/env bash
# PreToolUse(Bash) hook: files change through Edit/Write, never the shell.
# Blocks in-place editors (`sed -i`, `perl -i`), script interpreters (python,
# ruby, perl) and redirects or `tee` into project files. Scratch paths
# (/tmp, /private/tmp, /dev) pass. Why: a slice agent rewrote gui/src/input.rs
# with `sed -i '85,181d'` after this kind of edit was refused elsewhere; the
# rule was written down and ignored, so it is enforced here.
cmd=$(jq -r '.tool_input.command // empty' 2>/dev/null) || exit 0
# Heredoc bodies are data; keep only the line that opens one.
[[ $cmd == *'<<'* ]] && cmd=${cmd%%$'\n'*}
# Quoted strings are data (`rg 'sed -i'`, a commit message); `Q` keeps the word.
cmd=$(printf '%s' "$cmd" | sed -E "s/'[^']*'/Q/g; s/\"([^\"\\\\]|\\\\.)*\"/Q/g")

why=
if [[ $cmd =~ (^|[^[:alnum:]_.-])sed[[:space:]]([^|;&]*[[:space:]])?(-[a-zA-Z]*i|--in-place) ]]; then
  why="sed -i"
# A path prefix (`/usr/bin/python3`) is the same interpreter. Relaxed for the
# glyph study (owner, 2026-12-16): an isolated script in scratch space
# (`python3 -I /tmp/x.py`) renders font samples and touches no project file.
elif [[ $cmd =~ (^|[^[:alnum:]_.-])python3?(\.[0-9]+)?[[:space:]]+-I[[:space:]]+(/private)?/tmp/[^[:space:]]+\.py([[:space:]]|$) ]]; then
  :
elif [[ $cmd =~ (^|[^[:alnum:]_.-])(python3?(\.[0-9]+)?|ruby|perl)([[:space:]]|$) ]]; then
  why="${BASH_REMATCH[2]}"
elif [[ $cmd =~ (\>\>?|tee([[:space:]]+-a)?)[[:space:]]*([^[:space:]|;&\<\>]+) ]]; then
  target=${BASH_REMATCH[3]}
  case $target in
  /tmp/* | /private/tmp/* | /dev/* | \&*) ;;
  *.rs | *.ron | *.md | *.toml | *.sh | *.nix | *.json | *.wgsl | *.rhai) why="a redirect into $target" ;;
  esac
fi
[[ -z $why ]] && exit 0
echo "Blocked: $why edits files through the shell. Change files only with Edit (Read its --range first) or Write (a new file, or a whole rewrite). Rewording the command so this hook misses it is the same violation; if Edit truly can't do it, stop and put it under Open in your report." >&2
exit 2
