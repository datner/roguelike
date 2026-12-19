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
#   plans.sh --board [NAME]       put each open slice without a `Task:` line on the tsk board, write the line,
#                                 then set every open slice's title and `--after` (`--board --test` proves it)
#   plans.sh --drift [NAME]       where the plan and the tsk board disagree, one line each (read-only; run by hand, never by check.sh)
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
  # A game-system plan (it has a `## Connections` list, not an `Exempt:` line) names the crate its
  # rules go in, so no system lands in `game` by default (docs/decisions: game crates and layers).
  # Only an open plan is held to it: a finished one is history.
  if rg -q '^## Connections$' "$plan" && ! rg -q '^Exempt: ' "$plan" && ! rg -q '^Crate: \S' "$plan" &&
    [[ $(slice_rows "$plan" | cut -f2 | rg -c '^open$' || true) -gt 0 ]]; then
    echo "$plan: a game-system plan (it has a '## Connections' list) has no 'Crate: <crate> (layer <n>)' line"
  fi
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

# The pi profile a tier dispatches to: the first `code` in that tier's row of the table in
# docs/plans/README.md (Tiers), the one place the table lives.
tier_table=$dir/README.md
model_of() {
  local row
  row=$(rg -m1 -N "^\| \`$1\` \|" "$tier_table" 2>/dev/null | cut -d'|' -f3 || true)
  if [[ $row =~ \`([^\`]+)\` ]]; then echo "${BASH_REMATCH[1]}"; else echo '?'; fi
}

# What a dispatcher can send now from one plan: each open slice whose Needs are all done; if there
# are open slices and none is ready, which slices each is waiting on. Silent for a finished plan.
ready_plan() {
  local plan=$1 name rows num st tier title needs task ref waits notes open=0 ready=0 blocked=""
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
    # A slice without its sites makes its builder hunt for them (T20): not ready.
    # Matched on the captured text, never `slice_part | rg -q`: rg -q quits at the first hit, the
    # writer dies of SIGPIPE, and pipefail called a long slice that has both lines lacking them.
    if [[ -z $waits && $tier != mechanical && $tier != - ]]; then
      notes=$'\n'$(slice_part "$plan" "$num" notes)
      [[ $notes == *$'\n'"Scout: "* ]] || waits="a 'Scout:' line, which it lacks"
      [[ $notes == *$'\n'"Writes: "* ]] || waits+="${waits:+, }a 'Writes:' line, which it lacks"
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
    # A long slice with both lines is ready: `slice_part | rg -q` died of SIGPIPE under pipefail
    # and called bot-bracket 7 and longer-floors 6 lacking the Scout and Writes they had.
    out=$(ready_plan scripts/fixtures/plans/pass-ready-long.md)
    [[ $out == *' 1. Long ['* ]] || { echo "--ready should list a long slice with Scout and Writes: $out"; return 1; }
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
  # A missing `Crate:` on a plan written before ADR 0046 is named but does not fail the check: the
  # main session adds the line when it next touches the plan. A fixture still fails (lacks).
  [[ -z $out ]] || printf '%s' "$out"
  [[ -z $(grep -v "has no 'Crate: " <<<"$out" || true) ]] || return 1
}

# `tsk` on the scratch store when PLANS_TSK_STATE_DIR is set (Decisions), so tests never touch the owner's board.
tsk_() {
  if [[ -n ${PLANS_TSK_STATE_DIR:-} ]]; then tsk "$@" --state-dir "$PLANS_TSK_STATE_DIR"; else tsk "$@"; fi
}

# Writes `Task: T<n>` on the line after the `Needs:` line of each slice named in $2 (words
# `<num>=T<n>`) of the plan $1, through a temp file; every other line stays as it was.
write_tasks() {
  local plan=$1 map=" $2 " line num="" in_slices=0 tmp
  tmp=$(mktemp)
  while IFS= read -r line || [[ -n $line ]]; do
    printf '%s\n' "$line"
    case $line in
    '## Slices') in_slices=1 ;;
    '## '*) in_slices=0 num="" ;;
    '### '*)
      num=""
      if ((in_slices)) && [[ $line =~ $slice_re ]]; then
        num=${line#'### '}
        num=${num%%. *}
      fi
      ;;
    'Needs:'*)
      if [[ -n $num && $map =~ " $num="(T[0-9]+)" " ]]; then
        printf 'Task: %s\n' "${BASH_REMATCH[1]}"
        num=""
      fi
      ;;
    esac
  done <"$plan" >"$tmp"
  cp "$tmp" "$plan"
  rm -f "$tmp"
}

# The slice $2 of the plan $1, for the board: `notes` prints its text (the brief: no `Needs:`/`Task:`
# line, no blank edges), `steps` prints its top-level bullets one per line.
slice_part() {
  local plan=$1 want=$2 kind=$3 line in_slices=0 on=0 n started=0 pending=""
  while IFS= read -r line || [[ -n $line ]]; do
    case $line in
    '## Slices') in_slices=1; continue ;;
    '### '*)
      on=0
      if ((in_slices)) && [[ $line =~ $slice_re ]]; then
        n=${line#'### '}
        [[ ${n%%. *} == "$want" ]] && on=1
      fi
      continue
      ;;
    '## '*) in_slices=0; on=0; continue ;;
    esac
    ((on)) || continue
    if [[ $kind == steps ]]; then
      [[ $line == '- '* ]] && printf '%s\n' "${line#- }"
      continue
    fi
    [[ $line == Needs:* || $line == Task:* ]] && continue
    if [[ -z $line ]]; then ((started)) && pending+=$'\n'; continue; fi
    printf '%s%s\n' "$pending" "$line"
    pending="" started=1
  done <"$plan"
}

# The tsk profile of each tier, from the README's tier table (`model_of`): only a task `--board`
# creates gets one. The rl-* profiles (~/.config/nix-darwin/home.nix) carry this repo's prompt.
profile_of() { model_of "$1"; }

# The notes a task is made with: two pointer lines. `fill_plan` replaces exactly this with the brief.
pointer_notes() { printf 'Plan: docs/plans/%s.md, slice %s (scripts/plans.sh %s %s)\nTier: %s' "$1" "$2" "$1" "$2" "$3"; }

# Gives each open slice's task its brief (the slice text as notes) and its steps (the slice's bullets),
# once: only a task whose notes are still the bare pointer is touched, so notes or steps the owner
# changed are never overwritten (the coordinator skill: ask before writing into the owner's fields).
fill_plan() {
  local plan=$1 name rows num st tier title needs task cur body step rc=0
  name=$(basename "$plan" .md)
  rows=$(slice_rows "$plan")
  while IFS=$'\t' read -r num st tier title needs task; do
    [[ $st == open && $task != - ]] || continue
    cur=$(tsk_ list "$task" --json | jq -r '.[0].notes // ""')
    [[ $cur == "$(pointer_notes "$name" "$num" "$tier")" ]] || continue
    body=$(slice_part "$plan" "$num" notes)
    tsk_ edit "$task" --notes "$(pointer_notes "$name" "$num" "$tier")"$'\n\n'"$body" >/dev/null || { echo "$name $num: notes of $task failed"; rc=1; continue; }
    while IFS= read -r step; do
      [[ -n $step ]] || continue
      tsk_ steps "$task" add "$step" >/dev/null || { echo "$name $num: a step of $task failed"; rc=1; }
    done < <(slice_part "$plan" "$num" steps)
    echo "$name $num. ${title} ($task): brief and steps"
  done <<<"$rows"
  return $rc
}

# One plan onto the board: a task for each open slice without a `Task:` line (one `tsk add` call),
# the `Task:` lines written, then each open slice's title and `--after` set. Returns 1 if anything failed.
board_plan() {
  local plan=$1 name rows num st tier title needs task project rc=0 objs="" out kind i number ref words=""
  local code error
  local -a todo=() refs afters
  local -A task_of=() state_of=()
  name=$(basename "$plan" .md)
  project=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
  rows=$(slice_rows "$plan")
  while IFS=$'\t' read -r num st tier title needs task; do
    [[ $st == open && $task == - ]] || continue
    todo+=("$num")
    objs+=$(jq -nc --arg title "$num. $title" \
      --arg notes "$(pointer_notes "$name" "$num" "$tier")" \
      --arg thread "$name" --arg project "$project" \
      --arg assignee "$(profile_of "$tier")" \
      '{title: $title, notes: $notes, thread: $thread, project: $project, assignee: $assignee}')$'\n'
  done <<<"$rows"
  if ((${#todo[@]})); then
    # A plan with a refused item exits 1 but still prints its result, and the valid items are saved.
    out=$(jq -s . <<<"$objs" | tsk_ add --file -) || rc=1
    while IFS=$'\t' read -r kind i number title; do
      num=${todo[i]}
      words+="${words:+ }$num=T$number"
      [[ $kind == created ]] && echo "$name $num. ${title#*. } -> T$number"
    done < <(jq -r '(.created[]? | ["created", .i, .number, .title]), (.existing[]? | ["existing", .i, .number, .title]) | @tsv' <<<"$out")
    while IFS=$'\t' read -r i code error; do
      echo "$name ${todo[i]}: $code $error"
    done < <(jq -r '.failed[]? | [.i, .code, .error] | @tsv' <<<"$out")
    [[ -z $words ]] || write_tasks "$plan" "$words"
  fi
  rows=$(slice_rows "$plan")
  while IFS=$'\t' read -r num st tier title needs task; do
    state_of[$num]=$st
    [[ $task == - ]] || task_of[$num]=$task
  done <<<"$rows"
  while IFS=$'\t' read -r num st tier title needs task; do
    [[ $st == open && $task != - ]] || continue
    afters=()
    if [[ $needs != none && $needs != - ]]; then
      IFS=, read -ra refs <<<"$needs"
      for ref in "${refs[@]}"; do
        if [[ ${state_of[$ref]:-} == open && -n ${task_of[$ref]:-} ]]; then afters+=(--after "${task_of[$ref]}"); fi
      done
    fi
    ((${#afters[@]})) || afters=(--clear-after)
    # No base: tsk starts from origin/HEAD, which is current while main is pushed.
    tsk_ edit "$task" --title "$num. $title" --clear-base "${afters[@]}" >/dev/null || { echo "$name $num: tsk edit $task failed"; rc=1; }
  done <<<"$rows"
  fill_plan "$plan" || rc=1
  return $rc
}

# `--board [NAME]`: NAME, or every plan with an open slice, onto the board.
board() {
  local plan rc=0
  tsk --version >/dev/null 2>&1 || { echo 'tsk not found'; exit 1; }
  if [[ -n ${1:-} ]]; then
    plan="$dir/$1.md"
    [[ -f $plan ]] || { echo "no plan $plan"; return 1; }
    board_plan "$plan"
    return
  fi
  for plan in $(plans); do
    board_plan "$plan" || rc=1
  done
  return $rc
}

# One plan against the board: a line for each way a slice's task and its heading disagree. Says nothing
# about a plan with no `Task:` line (never imported).
drift_plan() {
  local plan=$1 name rows num st tier title needs task has_task=0 json rc status btitle prefix
  name=$(basename "$plan" .md)
  rows=$(slice_rows "$plan")
  while IFS=$'\t' read -r num st tier title needs task; do
    [[ $task == - ]] || has_task=1
  done <<<"$rows"
  ((has_task)) || return 0
  while IFS=$'\t' read -r num st tier title needs task; do
    if [[ $task == - ]]; then
      [[ $st != open ]] || echo "$name $num. $title: no task, run --board"
      continue
    fi
    prefix="$name $num. $title ($task)"
    rc=0
    json=$(tsk_ list "$task" --json 2>/dev/null) || rc=$?
    if ((rc == 2)); then
      echo "$prefix: not on the board"
      continue
    elif ((rc != 0)); then
      echo "$prefix: tsk list failed (exit $rc)"
      continue
    fi
    status=$(jq -r '.[0].status' <<<"$json")
    btitle=$(jq -r '.[0].title' <<<"$json")
    if [[ $st == done && $status == review ]]; then
      echo "$prefix: awaiting approval"
    elif [[ $st == done && $status != done ]]; then
      echo "$prefix: done in the plan, $status on the board"
    elif [[ $st == open && $status == done ]]; then
      echo "$prefix: done on the board, open in the plan"
    fi
    [[ $st == done || $btitle == "$num. $title" ]] || echo "$prefix: title differs, run --board"
  done <<<"$rows"
  return 0
}

# `--drift [NAME]`: read-only; NAME, or every plan, against the board. Exit 0 whatever it finds.
drift() {
  local plan
  tsk --version >/dev/null 2>&1 || { echo 'tsk not found'; exit 1; }
  if [[ -n ${1:-} ]]; then
    plan="$dir/$1.md"
    [[ -f $plan ]] || { echo "no plan $plan"; return 1; }
    drift_plan "$plan"
    return
  fi
  for plan in $(plans); do
    drift_plan "$plan"
  done
  return 0
}

# `--board --test`: pass-needs.md onto an empty scratch board, then a second time. A subshell, so its
# `dir` and PLANS_TSK_STATE_DIR never leak.
board_test() (
  local scratch out t1 t2 sum content tier
  scratch=$(mktemp -d)
  trap 'rm -rf "$scratch"' EXIT
  mkdir "$scratch/plans"
  cp scripts/fixtures/plans/pass-needs.md "$scratch/plans/needs.md"
  dir=$scratch/plans
  PLANS_TSK_STATE_DIR=$scratch/state
  board >/dev/null || { echo "--board should succeed on the fixture"; exit 1; }
  t1=$(rg -m1 -N '^Task: (T[0-9]+)$' -r '$1' "$dir/needs.md")
  t2=$(rg -N '^Task: (T[0-9]+)$' -r '$1' "$dir/needs.md" | tail -n 1)
  [[ -n $t1 && -n $t2 && $t1 != "$t2" ]] || { echo "--board should write a different Task line on each slice"; exit 1; }
  tier=$(slice_rows scripts/fixtures/plans/pass-needs.md | head -n 1 | cut -f3)
  [[ $(tsk_ list "$t1" --json | jq -r '.[0].assignee') == "$(profile_of "$tier")" ]] ||
    { echo "--board should assign the tier's profile to $t1"; exit 1; }
  [[ $(tsk_ list "$t2" --json | jq -r '[.[0].after[].task | "T\(.)"] | join(",")') == "$t1" ]] ||
    { echo "--board should set $t2 to run after $t1"; exit 1; }
  [[ $(tsk_ list "$t1" --json | jq -r '.[0].notes') == *$'\n\n'* ]] ||
    { echo "--board should write the slice text into the notes of $t1"; exit 1; }
  [[ $(tsk_ list "$t1" --json | jq '.[0].steps | length') -gt 0 ]] ||
    { echo "--board should add the slice's bullets as steps on $t1"; exit 1; }
  sum=$(cksum <"$dir/needs.md")
  out=$(board)
  [[ -z $out ]] || { echo "a second --board should print nothing: $out"; exit 1; }
  [[ $(cksum <"$dir/needs.md") == "$sum" ]] || { echo "a second --board should change no file"; exit 1; }
  # --drift: slice 1 done in the plan and in `review` on the board is "awaiting approval", slice 2 agrees.
  [[ -z $(drift) ]] || { echo "--drift should print nothing right after --board: $(drift)"; exit 1; }
  content=$(<"$dir/needs.md")
  printf '%s\n' "${content/'### 1. First — open (mechanical)'/'### 1. First — done'}" >"$dir/needs.md"
  tsk_ status "$t1" review >/dev/null || { echo "tsk status $t1 review failed"; exit 1; }
  out=$(drift)
  [[ $out == "needs 1. First ($t1): awaiting approval" ]] ||
    { echo "--drift should print only 'awaiting approval' for slice 1: $out"; exit 1; }
)

case ${1:-} in
'') index ;;
--board) if [[ ${2:-} == --test ]]; then board_test; else board "${2:-}"; fi ;;
--drift) drift "${2:-}" ;;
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
