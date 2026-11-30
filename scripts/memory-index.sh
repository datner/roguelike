#!/usr/bin/env bash
# scripts/memory-index.sh [OUT]  writes docs/memory/README.md (default) with its `## Notes`
#                                list regenerated: one `- [[title]] — summary` line per
#                                note in docs/memory/ but the README, sorted by title, from
#                                each note's frontmatter `title:` and `summary:`. The rest of
#                                the README is copied untouched; check.sh keeps it fresh, as
#                                it does MAP. CLAUDE.md imports the README into every session,
#                                so the list must not depend on someone remembering to edit it.
set -euo pipefail
cd "$(dirname "$0")/.."
export LC_ALL=C

readme=docs/memory/README.md
out=${1:-$readme}

# Prints "title<TAB>summary" from one note's frontmatter; the summary may wrap onto
# indented continuation lines (YAML folds them with a space).
fields() {
  awk '
    NR == 1 && $0 != "---" { exit }
    NR > 1 && $0 == "---" { exit }
    /^title:/ { sub(/^title: */, ""); title = $0; key = ""; next }
    /^summary:/ { sub(/^summary: */, ""); summary = $0; key = "s"; next }
    /^[^ ]/ { key = ""; next }
    key == "s" { sub(/^ +/, ""); summary = summary " " $0 }
    END {
      if (summary ~ /^".*"$/ || summary ~ /^\047.*\047$/) summary = substr(summary, 2, length(summary) - 2)
      if (title == "" || summary == "") exit 1
      printf "%s\t%s\n", title, summary
    }
  ' "$1"
}

list=$(mktemp)
trap 'rm -f "$list"' EXIT
for f in docs/memory/*.md; do
  [[ $f == "$readme" ]] && continue
  fields "$f" >>"$list" || { echo "memory-index: $f lacks a frontmatter title or summary" >&2; exit 1; }
done
sort -f -t $'\t' -k1,1 "$list" -o "$list"

# Keep everything but the list lines right under `## Notes`.
awk -v list="$list" '
  state == 1 && /^- / { next }
  state == 1 { state = 2 }
  { print }
  /^## Notes$/ && state == 0 {
    while ((getline line < list) > 0) {
      split(line, p, "\t")
      printf "- [[%s]] — %s\n", p[1], p[2]
    }
    state = 1
  }
' "$readme" >"$list.out"
mv "$list.out" "$out"
