#!/usr/bin/env bash
# docs/glossary.md: the `Not:` words of its entries stay out of the prose agents read (docs, the
# CLAUDE.md files, agents and skills), so a plan's word is the word the code uses. Text in backticks
# is exempt: a cited type or quote is not prose. The glossary is the only list; this reads it.
# Usage: glossary.sh   Quiet on success; names each file, line and banned word on failure.
set -euo pipefail
cd "$(dirname "$0")/.."

glossary=docs/glossary.md
# "- **creature** — … Not: monster, mob, npc." → "monster|mob|npc", over every entry.
banned=$(rg -o '^- (?:\[term\] )?\*\*.*Not: ([^.]+)\.' -r '$1' "$glossary" | tr ',' '\n' | tr -d ' ' | paste -sd '|' -)
[[ -n $banned ]] || { echo "$glossary: no 'Not:' words found; is the entry format intact?"; exit 1; }

# A match is outside backticks when an even number of them follows it on the line.
pattern="(?i)\\b($banned)(e?s)?\\b(?=(?:[^\`]*\`[^\`]*\`)*[^\`]*$)"
mapfile -t files < <(
  fd -e md . docs -E MAP.md -E glossary.md
  fd -g CLAUDE.md -d 2 .
  fd -e md . .claude/agents .claude/skills
)

if out=$(rg -n --pcre2 -o "$pattern" "${files[@]}"); then
  printf '%s\n' "$out" | sed -E 's/:([^:]*)$/: "\1" is banned by docs\/glossary.md/'
  exit 1
fi
