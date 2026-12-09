#!/usr/bin/env bash
# Reads build plans (docs/plans/, format in its README) a piece at a time, so a session never reads
# a whole plan to learn what it is, where it stands, or what one slice asks.
# Usage:
#   plans.sh                      every plan: status and summary; open slices listed under it
#   plans.sh NAME                 one plan's header lines, then its outline (scripts/doc.sh)
#   plans.sh NAME PART...         just those parts: a slice by its number ("3", "1b"), a section by
#                                 words of its heading ("goal", "out of scope")
#   plans.sh --lint [--test]      check every plan follows the format (fixtures with --test)
#   plans.sh --ready [NAME]       the open slices whose `Needs:` are all done (what a dispatcher sends next),
#                                 with tier and model; says what each waits on if none can start
#   plans.sh --sync               set each plan's frontmatter `type: plan`, `status` and `open_slices` from its slices
# NAME is a file stem (`fights-2`).
set -euo pipefail
cd "$(dirname "$0")/.."

dir=${PLANS_DIR:-docs/plans}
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
  needs_lacks "$plan"
}

# One tab-separated row per slice: number, done|open, tier ("-" if none), title, Needs value ("-" if
# no `Needs:` line), Task value ("-" if none). A placeholder, never an empty field, because `read`
# folds runs of tabs.
slice_rows() {
  local line in_slices=0 num="" st="" tier="" title="" needs="" task=""
  flush() { if [[ -n $num ]]; then printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$num" "$st" "${tier:--}" "$title" "${needs:--}" "${task:--}"; fi; num=""; }
  while IFS= read -r line || [[ -n $line ]]; do
    case $line in
    '## Slices') in_slices=1 ;;
    '## '*) flush; in_slices=0 ;;
    '### '*)
      flush
      if ((in_slices)) && [[ $line =~ $slice_re ]]; then
        num=${line#'### '}
        num=${num%%. *}
        title=${line#*. }
        title=${title% — *}
        st=open
        [[ $line =~ $done_re ]] && st=done
        tier=""
        [[ $line =~ \((mechanical|development|design)\)$ ]] && tier=${BASH_REMATCH[1]}
        needs=""
        task=""
      fi
      ;;
    'Needs:'*)
      if [[ -n $num && -z $needs ]]; then
        needs=${line#Needs:}
        needs=${needs//[[:space:]]/}
      fi
      ;;
    'Task:'*)
      if [[ -n $num && -z $task ]]; then
        task=${line#Task:}
        task=${task//[[:space:]]/}
      fi
      ;;
    esac
  done <"$1"
  flush
}

# The status (done|open) of slice number $2 in the rows $1, `missing` if the plan has no such slice.
status_of() {
  local n s _
  while IFS=$'\t' read -r n s _; do
    if [[ $n == "$2" ]]; then echo "$s"; return; fi
  done <<<"$1"
  echo missing
}

# An open slice says what it needs: `Needs: none` or the numbers of slices of the same plan, so a
# dispatcher can tell a real dependency from a guess. Done slices are history and exempt. A slice
# names its tsk task (`T<number>`) at most once, and no two slices of a plan name the same one.
needs_lacks() {
  local plan=$1 rows num st tier title needs task ref prior seen=""
  local -a refs
  rows=$(slice_rows "$plan")
  while IFS=$'\t' read -r num st tier title needs task; do
    if [[ $task != - && ! $task =~ ^T[0-9]+$ ]]; then
      echo "$plan: slice $num: '$task' in its Task is not 'T<number>'"
    elif [[ $task != - ]]; then
      if [[ $seen == *" $task="* ]]; then
        prior=${seen#*" $task="}
        echo "$plan: slice $num names $task, which slice ${prior%% *} already names"
      fi
      seen+=" $task=$num"
    fi
    [[ $st == open ]] || continue
    if [[ $needs == - ]]; then
      echo "$plan: slice $num has no 'Needs:' line ('Needs: none' or slice numbers)"
      continue
    fi
    [[ $needs == none ]] && continue
    IFS=, read -ra refs <<<"$needs"
    for ref in "${refs[@]}"; do
      if [[ ! $ref =~ ^[0-9][0-9a-z]*$ ]]; then
        echo "$plan: slice $num: '$ref' in its Needs is not 'none' or a slice number"
      elif [[ $ref == "$num" ]]; then
        echo "$plan: slice $num needs itself"
      elif [[ $(status_of "$rows" "$ref") == missing ]]; then
        echo "$plan: slice $num needs slice $ref, which the plan does not have"
      fi
    done
  done <<<"$rows"
  return 0
}

# The model a tier dispatches to: the first `code` in that tier's row of the table in the
# opencode-harness plan, the one place the table lives.
tier_table=$dir/opencode-harness.md
model_of() {
  local row
  row=$(rg -m1 -N "^\| \`$1\` \|" "$tier_table" 2>/dev/null | cut -d'|' -f3 || true)
  if [[ $row =~ \`([^\`]+)\` ]]; then echo "${BASH_REMATCH[1]}"; else echo '?'; fi
}

# What a dispatcher can send now from one plan: each open slice whose Needs are all done; if there
# are open slices and none is ready, which slices each is waiting on. Silent for a finished plan.
ready_plan() {
  local plan=$1 name rows num st tier title needs task ref waits open=0 ready=0 blocked=""
  local -a refs
  name=$(basename "$plan" .md)
  rows=$(slice_rows "$plan")
  while IFS=$'\t' read -r num st tier title needs task; do
    [[ $st == open ]] || continue
    open=$((open + 1))
    [[ $task != - ]] || task=""
    waits=""
    if [[ $needs == - ]]; then
      waits="a 'Needs:' line, which it lacks"
    elif [[ $needs != none ]]; then
      IFS=, read -ra refs <<<"$needs"
      for ref in "${refs[@]}"; do
        [[ $(status_of "$rows" "$ref") == done ]] || waits+="${waits:+, }slice $ref ($(status_of "$rows" "$ref"))"
      done
    fi
    if [[ -z $waits ]]; then
      ready=$((ready + 1))
      printf '%s %s. %s [%s -> %s]%s\n' "$name" "$num" "$title" "$tier" "$(model_of "$tier")" "${task:+ $task}"
    else
      blocked+="  $num. $title: waits on $waits"$'\n'
    fi
  done <<<"$rows"
  if ((open && !ready)); then
    printf '%s: every open slice is blocked\n%s' "$name" "$blocked"
  fi
}

# `--ready [NAME]`: what can be built right now, in one plan or in every open plan.
ready() {
  local plan out
  if [[ -n ${1:-} ]]; then
    plan="$dir/$1.md"
    [[ -f $plan ]] || { echo "no plan $plan"; return 1; }
    out=$(ready_plan "$plan")
    if [[ -n $out ]]; then echo "$out"; else echo "$1: no open slices"; fi
    return 0
  fi
  for plan in $(plans); do
    out=$(ready_plan "$plan")
    if [[ -n $out ]]; then echo "$out"; fi
  done
}

lint() {
  local out="" plan name pairs="" task plan_name names seen_tasks=""
  local num st tier title needs t n
  if [[ ${1:-} == --test ]]; then
    # A broken check could pass every plan, so it proves itself on fixtures first.
    for plan in scripts/fixtures/plans/pass-*.md; do
      out=$(lacks "$plan")
      [[ -z $out ]] || { echo "fixture should pass: $out"; return 1; }
    done
    for plan in scripts/fixtures/plans/fail-*.md; do
      [[ -n $(lacks "$plan") ]] || { echo "fixture should fail: $plan"; return 1; }
    done
    # The Needs rejections must be for their own reason, not for some other flaw of the fixture.
    [[ $(lacks scripts/fixtures/plans/fail-open-no-needs.md) == *"no 'Needs:' line"* ]] ||
      { echo "fixture should fail for a missing Needs"; return 1; }
    [[ $(lacks scripts/fixtures/plans/fail-needs-unknown.md) == *"needs slice 99, which the plan does not have"* ]] ||
      { echo "fixture should fail for an unknown slice in Needs"; return 1; }
    [[ $(lacks scripts/fixtures/plans/fail-task-form.md) == *"in its Task is not 'T<number>'"* ]] ||
      { echo "fixture should fail for a Task that is not a tsk id"; return 1; }
    # The same for --ready: slice 2 needs slice 1, so only slice 1 is ready; and a plan whose open
    # slices wait on each other says so instead of printing nothing.
    out=$(ready_plan scripts/fixtures/plans/pass-needs.md)
    [[ $out == *' 1. First ['* && $out != *' 2. Second ['* ]] || { echo "--ready should list only slice 1: $out"; return 1; }
    out=$(ready_plan scripts/fixtures/plans/pass-blocked.md)
    [[ $out == *'every open slice is blocked'* && $out == *'waits on slice 2 (open)'* ]] ||
      { echo "--ready should report a blocked plan: $out"; return 1; }
    return 0
  fi
  for plan in $(plans); do
    out+=$(lacks "$plan")
    [[ -z $out || $out == *$'\n' ]] || out+=$'\n'
  done
  # A task belongs to one plan: two plans naming the same task means one was copied into the other.
  for plan in $(plans); do
    name=$(basename "$plan" .md)
    while IFS=$'\t' read -r num st tier title needs task; do
      [[ $task == - ]] || pairs+="$task"$'\t'"$name"$'\n'
    done <<<"$(slice_rows "$plan")"
  done
  while IFS=$'\t' read -r task plan_name; do
    [[ -n $task ]] || continue
    [[ $seen_tasks != *" $task "* ]] || continue
    seen_tasks+=" $task "
    names=""
    while IFS=$'\t' read -r t n; do
      [[ $t == "$task" ]] || continue
      [[ ", $names, " != *", $n, "* ]] || continue
      names+="${names:+, }$n"
    done <<<"$pairs"
    if [[ $names == *,* ]]; then echo "$task is named by plans: $names"; fi
  done <<<"$pairs"
  [[ -z $out ]] || { printf '%s' "$out"; return 1; }
}

case ${1:-} in
'') index ;;
--lint) lint "${2:-}" ;;
--ready) ready "${2:-}" ;;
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
