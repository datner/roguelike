#!/usr/bin/env bash
# The knowledge base's links (docs/ is the basic-memory project `roguelike`): every `[[target]]`
# outside code names a note that exists — its frontmatter `title` (any case) or its path under
# docs/ without `.md` — and every line under `## Relations` is `- <relation> [[target]]`.
# A link to nothing makes basic-memory invent an empty note, so a wrong target is an error.
# Usage: links.sh [file.md...]   (default: every docs/**/*.md but the generated MAP.md)
# Quiet on success; names each file, line and bad link on failure.
set -euo pipefail
cd "$(dirname "$0")/.."

# Lowercased titles and paths, one per line, wrapped in newlines for a whole-line match.
known=$'\n'
while IFS= read -r doc; do
  path=${doc#docs/}
  known+="${path%.md}"$'\n'
  title=$(rg -m1 -o '^title: (.*)$' -r '$1' "$doc" || true)
  [[ -n $title ]] && known+="${title,,}"$'\n'
done < <(fd -e md . docs)
known=${known,,}

if (($#)); then files=("$@"); else mapfile -t files < <(fd -e md . docs -E MAP.md); fi

out=""
for doc in "${files[@]}"; do
  n=0 fenced=0 relations=0
  while IFS= read -r line; do
    n=$((n + 1))
    if [[ $line == '```'* ]]; then
      fenced=$((1 - fenced))
      continue
    fi
    ((fenced)) && continue
    if [[ $line == '## '* ]]; then
      [[ $line == '## Relations' ]] && relations=1 || relations=0
    fi
    if ((relations)) && [[ -n $line && $line != '## Relations' ]] &&
      ! [[ $line =~ ^-\ [a-z_]+\ \[\[[^]]+\]\]$ ]]; then
      out+="$doc:$n: not '- <relation> [[target]]': $line"$'\n'
    fi
    # Inline code shows link syntax without making a link.
    # In bash, and only on a line with a link: a `sed` per line was 38 s of forks.
    [[ $line == *'[['* ]] || continue
    code_free=$line
    while [[ $code_free =~ \`[^\`]*\` ]]; do code_free=${code_free/"${BASH_REMATCH[0]}"/}; done
    while [[ $code_free =~ \[\[([^]]+)\]\] ]]; do
      target=${BASH_REMATCH[1]}
      code_free=${code_free/"[[$target]]"/}
      [[ $known == *$'\n'"${target,,}"$'\n'* ]] || out+="$doc:$n: [[$target]] names no note"$'\n'
    done
  done <"$doc"
done

if [[ -n $out ]]; then
  printf '%s' "$out"
  exit 1
fi
