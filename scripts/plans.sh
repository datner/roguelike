#!/usr/bin/env bash
# Reads build plans (docs/plans/, format in its README) a piece at a time, so a session never reads
# a whole plan to learn what it is, where it stands, or what one slice asks.
# Usage:
#   plans.sh                      every plan: status and summary; open slices listed under it
#   plans.sh NAME                 one plan's header lines, then its outline (scripts/doc.sh)
#   plans.sh NAME PART...         just those parts: a slice by its number ("3", "1b"), a section by
#                                 words of its heading ("goal", "out of scope")
#   plans.sh --lint [--test]      check every plan follows the format (fixtures with --test)
#   plans.sh --sync               set each plan's frontmatter `type: plan`, `status` and `open_slices` from its slices
# NAME is a file stem (`fights-2`).
set -euo pipefail
cd "$(dirname "$0")/.."

dir=docs/plans
done_re=' — done( \(.*\))?$'
slice_re='^### [0-9][0-9a-z +]*\. .* — (done|open)( \(.*\))?$'
# An open slice names the model tier that builds it (docs/plans/README.md, Tiers).
tier_re=' — open \((mechanical|development|design)\)$'

plans() {
  local plan
  for plan in "$dir"/*.md; do
    [[ $plan == "$dir/README.md" ]] || echo "$plan"
  done
}

# The plan without its frontmatter (docs/ is a basic-memory project, which gives each note one).
body() {
  local line n=0 in_front=0
  while IFS= read -r line || [[ -n $line ]]; do
    n=$((n + 1))
    if ((n == 1)) && [[ $line == --- ]]; then
      in_front=1
    elif ((in_front)); then
      [[ $line != --- ]] || in_front=0
    else
      printf '%s\n' "$line"
    fi
  done <"$1"
}

# The plan with `status` and `open_slices` in its frontmatter set from its slice headings, so a
# knowledge-base search can filter on them; the headings stay the truth and this only mirrors them.
with_status() {
  local plan=$1 line n=0 in_front=0 open status
  open=$(slices "$plan" | rg -v -c -- "$done_re" || true)
  open=${open:-0}
  status=$( ((open)) && echo open || echo done)
  if [[ $(head -n 1 "$plan") != --- ]]; then
    printf -- '---\ntitle: %s\n---\n\n' "$(basename "$plan" .md)"
  fi | cat - "$plan" | while IFS= read -r line || [[ -n $line ]]; do
    n=$((n + 1))
    if ((n == 1)) && [[ $line == --- ]]; then
      in_front=1
    elif ((in_front)) && [[ $line == --- ]]; then
      printf 'type: plan\nstatus: %s\nopen_slices: %d\n' "$status" "$open"
      in_front=0
    elif ((in_front)) && [[ $line == status:* || $line == open_slices:* || $line == type:* ]]; then
      continue
    fi
    printf '%s\n' "$line"
  done
}

# Rewrites the plans whose frontmatter status is stale; prints each one it rewrote.
sync() {
  local plan tmp
  tmp=$(mktemp)
  trap 'rm -f "$tmp"' RETURN
  for plan in $(plans); do
    with_status "$plan" >"$tmp"
    cmp -s "$tmp" "$plan" || { cp "$tmp" "$plan" && echo "$plan"; }
  done
}

# Slice headings, without the `### `.
slices() {
  rg -N '^### ' -r '' "$1" || true
}

index() {
  local plan name summary total open status
  for plan in $(plans); do
    name=$(basename "$plan" .md)
    summary=$(rg -m1 -N '^Summary: (.*)$' -r '$1' "$plan" || echo '?')
    total=$(slices "$plan" | wc -l | tr -d ' ')
    open=$(slices "$plan" | rg -v -- "$done_re" || true)
    if [[ -z $open ]]; then
      status=done
    else
      status="$((total - $(echo "$open" | wc -l)))/$total"
    fi
    printf '%-16s %-6s %s\n' "$name" "$status" "$summary"
    [[ -z $open ]] || echo "$open" | sed 's/^/    /'
  done
}

outline() {
  # The header (Summary, Read first) whole, since the outline cuts a section's opening short.
  body "$1" | rg -N -m1 -B100 '^## ' | rg -v '^(## |$)' || true
  scripts/doc.sh "$1" | tail -n +2
}

# Prints what one plan breaks of the format, nothing if it follows it.
lacks() {
  local plan=$1 line in_slices=0 in_decisions=0 fence=0 n=0 undone=""
  [[ $(body "$plan" | rg -m1 -v '^$' || true) == '# Plan: '* ]] ||
    echo "$plan: first line (after the frontmatter) is not '# Plan: <title>'"
  rg -q '^Summary: \S' "$plan" || echo "$plan: no 'Summary: <one sentence>' line"
  rg -q '^## Goal$' "$plan" || echo "$plan: no '## Goal' section"
  rg -q '^## Slices$' "$plan" || echo "$plan: no '## Slices' section"
  # An open slice is a handoff, so it says when it is finished; done slices are history and exempt.
  unfinished() { [[ -z $undone ]] || echo "$plan: '$undone' has no 'Done when:' line"; undone=""; }
  while IFS= read -r line; do
    case $line in
    '## Decisions') in_decisions=1 ;;
    '```'*) fence=$((!fence)) ;;
    '- '* | [0-9]*'. '*)
      ((in_decisions && !fence)) && [[ ! $line =~ ^-\ \[[a-z-]+\]\ [^[:space:]] ]] &&
        echo "$plan: a decision is not one '- [decision] …' line: '${line:0:60}'"
      ;;
    '## Slices') in_slices=1 in_decisions=0 fence=0 ;;
    '## '*) unfinished; in_slices=0 in_decisions=0 fence=0 ;;
    'Done when: '?*) ((in_slices)) && undone="" ;;
    '### '*)
      unfinished
      if ((in_slices)); then
        n=$((n + 1))
        [[ $line =~ $slice_re ]] || echo "$plan: '$line' is not '### <n>. <title> — done|open'"
        [[ $line =~ $done_re ]] || undone=$line
        [[ $line =~ $done_re || $line =~ $tier_re ]] ||
          echo "$plan: '$line' names no tier: '— open (mechanical|development|design)'"
      else
        echo "$plan: '$line' sits outside '## Slices'; only slices are '###'"
      fi
      ;;
    esac
  done <"$plan"
  unfinished
  ((n)) || echo "$plan: no slices"
}

lint() {
  local out="" plan
  if [[ ${1:-} == --test ]]; then
    # A broken check could pass every plan, so it proves itself on fixtures first.
    for plan in scripts/fixtures/plans/pass-*.md; do
      out=$(lacks "$plan")
      [[ -z $out ]] || { echo "fixture should pass: $out"; return 1; }
    done
    for plan in scripts/fixtures/plans/fail-*.md; do
      [[ -n $(lacks "$plan") ]] || { echo "fixture should fail: $plan"; return 1; }
    done
    return 0
  fi
  for plan in $(plans); do
    out+=$(lacks "$plan")
    [[ -z $out || $out == *$'\n' ]] || out+=$'\n'
  done
  [[ -z $out ]] || { printf '%s' "$out"; return 1; }
}

case ${1:-} in
'') index ;;
--lint) lint "${2:-}" ;;
--sync) sync ;;
*)
  plan="$dir/$1.md"
  [[ -f $plan ]] || { echo "no plan $plan"; exit 1; }
  shift
  if (($# == 0)); then
    outline "$plan"
  else
    scripts/doc.sh "$plan" "$@"
  fi
  ;;
esac
