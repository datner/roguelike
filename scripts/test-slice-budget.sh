#!/usr/bin/env bash
# Tests .claude/hooks/slice-budget.sh with synthetic hook inputs and fake transcripts.
# Usage: scripts/test-slice-budget.sh   (quiet on success; run by check.sh as `slice-budget`)
# No `-e`: a refused hook call is an expected case this script checks for.
set -uo pipefail
cd "$(dirname "$0")/.."
hook="$PWD/.claude/hooks/slice-budget.sh"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
export SLICE_BUDGET_STATE="$scratch/state"
export SLICE_GUARDS_LOG="$scratch/log.jsonl"
fails=0

transcript() { # MODEL -> path of a fake transcript whose last assistant message has MODEL
  local t="$scratch/t-$1.jsonl"
  printf '{"type":"assistant","message":{"model":"claude-%s-5"}}\n' "$1" >"$t"
  echo "$t"
}
# call ID MODEL TOOL JSON_TOOL_INPUT -> exit code of the hook
call() {
  jq -nc --arg id "$1" --arg tool "$3" --argjson ti "$4" --arg tp "$(transcript "$2")" \
    '{agent_id: $id, agent_type: "Slice", tool_name: $tool, tool_input: $ti, agent_transcript_path: $tp}' |
    "$hook" >/dev/null 2>&1
  echo $?
}
# pad ID MODEL N: make calls with distinct reads until N calls are done
pad() {
  local i
  for ((i = 1; i <= $3; i++)); do call "$1" "$2" Read "{\"file_path\":\"/f$1/$i\"}" >/dev/null; done
}
expect() { # NAME WANT GOT
  if [[ $2 != "$3" ]]; then
    echo "FAIL $1: want exit $2, got $3"
    fails=$((fails + 1))
  fi
}

# Parallel calls are all counted.
for i in {1..20}; do call p1 sonnet Read "{\"file_path\":\"/p/$i\"}" >/dev/null & done
wait
expect "20 parallel calls counted" 20 "$(cat "$SLICE_BUDGET_STATE/p1/n")"
# Haiku: call 20 with no edit is blocked.
pad h1 haiku 19
expect "haiku call 20 no edit" 2 "$(call h1 haiku Read '{"file_path":"/x/20"}')"
# Haiku: an edit at call 5 lets call 20 pass.
pad h2 haiku 4
expect "haiku edit at 5" 0 "$(call h2 haiku Edit '{"file_path":"/x/e"}')"
pad h2 haiku 14
expect "haiku call 20 after edit" 0 "$(call h2 haiku Read '{"file_path":"/x/20"}')"
# Haiku: runaway ceiling.
pad h3 haiku 1
call h3 haiku Edit '{"file_path":"/x/e"}' >/dev/null
pad h3 haiku 78
expect "haiku call 81" 2 "$(call h3 haiku Read '{"file_path":"/x/81"}')"
# A repeated Read is blocked, a different range is not.
call r1 sonnet Read '{"file_path":"/a","offset":1,"limit":5}' >/dev/null
expect "repeated read" 2 "$(call r1 sonnet Read '{"file_path":"/a","offset":1,"limit":5}')"
expect "other range" 0 "$(call r1 sonnet Read '{"file_path":"/a","offset":6,"limit":5}')"
# The same Bash command passes after an Edit, not before.
call b1 sonnet Bash '{"command":"cargo check"}' >/dev/null
expect "repeated bash" 2 "$(call b1 sonnet Bash '{"command":"cargo check"}')"
call b1 sonnet Edit '{"file_path":"/x"}' >/dev/null
expect "bash after edit" 0 "$(call b1 sonnet Bash '{"command":"cargo check"}')"
# A call that returned no result (ToolNoResult, sent by the OpenCode plugin) can be retried,
# is not counted, and leaves other commands and other agents' memory alone.
no_result() { # ID TOOL JSON_TOOL_INPUT
  jq -nc --arg id "$1" --arg tool "$2" --argjson ti "$3" --arg tp "$(transcript sonnet)" \
    '{hook_event_name: "ToolNoResult", agent_id: $id, agent_type: "Slice", tool_name: $tool, tool_input: $ti, agent_transcript_path: $tp}' |
    "$hook" >/dev/null 2>&1
}
call t1 sonnet Bash '{"command":"slow"}' >/dev/null
call t1 sonnet Bash '{"command":"other"}' >/dev/null
no_result t1 Bash '{"command":"slow"}'
expect "retry after no result" 0 "$(call t1 sonnet Bash '{"command":"slow"}')"
expect "genuine repeat after the retry" 2 "$(call t1 sonnet Bash '{"command":"slow"}')"
expect "other command still a repeat" 2 "$(call t1 sonnet Bash '{"command":"other"}')"
expect "no-result event is not a call" 5 "$(cat "$SLICE_BUDGET_STATE/t1/n")"
call t2 sonnet Read '{"file_path":"/t","offset":1,"limit":5}' >/dev/null
no_result t2 Read '{"file_path":"/t","offset":1,"limit":5}'
expect "read retry after no result" 0 "$(call t2 sonnet Read '{"file_path":"/t","offset":1,"limit":5}')"
expect "genuine repeated read" 2 "$(call t2 sonnet Read '{"file_path":"/t","offset":1,"limit":5}')"
# The 4th outside read is blocked, the 3rd is not.
for i in 1 2 3; do got=$(call o1 sonnet Read "{\"file_path\":\"$HOME/.cargo/registry/src/f$i.rs\"}"); done
expect "3rd outside read" 0 "$got"
expect "4th outside read" 2 "$(call o1 sonnet Read '{"file_path":"/nix/store/abc/f4"}')"
# git commit: Sonnet at 81 is blocked, Haiku at 50 is not.
pad c1 sonnet 80
expect "sonnet commit at 81" 2 "$(call c1 sonnet Bash '{"command":"git commit -m x"}')"
call c2 haiku Edit '{"file_path":"/x/e"}' >/dev/null
pad c2 haiku 48
expect "haiku commit at 50" 0 "$(call c2 haiku Bash '{"command":"git commit -m x"}')"
# The hand-back always passes, even past every ceiling.
pad d1 haiku 130
expect "handback" 0 "$(call d1 haiku SubagentHandback '{"message":"x"}')"
# Other agents pass untouched.
jq -nc '{agent_id: "z", agent_type: "Explore", tool_name: "Read", tool_input: {}}' | "$hook" >/dev/null 2>&1
expect "other agent" 0 $?
# Each block appended one line to the log: h1, h3, r1, b1, o1, c1, and every call past 120 or 80 by d1 (130 pads)
# are counted, so check the guards named instead of a total.
for g in orientation ceiling repeat-read repeat-bash tangent commit; do
  grep -q "\"guard\":\"$g\"" "$SLICE_GUARDS_LOG" || {
    echo "FAIL log: no $g line"
    fails=$((fails + 1))
  }
done
lines=$(wc -l <"$SLICE_GUARDS_LOG")
blocked_total=$(jq -s 'length' "$SLICE_GUARDS_LOG")
expect "log is one JSON line per block" "$lines" "$blocked_total"

((fails == 0)) || exit 1
