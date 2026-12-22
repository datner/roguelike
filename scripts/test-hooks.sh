#!/usr/bin/env bash
# The shell guards (.claude/hooks/block-shell-edits.sh, block-bash-file-reads.sh) against the
# commands the longer-floors builders (T8-T12) really ran: one blocked and one allowed case per
# rule. A hook fails open on anything odd, so a regex slip silently lets every case through; this
# is what notices. Run by scripts/check.sh (step `hooks`).
set -uo pipefail
cd "$(dirname "$0")/.."

fail=0
# expect HOOK block|pass COMMAND
expect() {
  local hook=$1 want=$2 cmd=$3 code
  jq -nc --arg c "$cmd" '{tool_input: {command: $c}}' | bash ".claude/hooks/$hook" >/dev/null 2>&1
  code=$?
  if [[ $want == block && $code != 2 ]] || [[ $want == pass && $code != 0 ]]; then
    printf '%s should %s (exit %s): %s\n' "$hook" "$want" "$code" "$cmd"
    fail=1
  fi
}

edits=block-shell-edits.sh
expect $edits block "python3 -c 'open(\"game/src/zone.rs\",\"w\").write(s)'"
expect $edits block $'python3 - <<\'E\'\np=open("game/src/dive.rs").read()\nE'
expect $edits block "/usr/bin/python3 -c 1"
expect $edits pass "rg -n 'python3 -c' docs"
expect $edits block "sed -i '' 's/1000/208/' bench/targets.ron"
expect $edits pass "sed 's/a/b/' <<<abc"
expect $edits block "perl -pi -e 's/a/b/' f.rs"
expect $edits pass "git commit -m 'drop the perl rewrite'"
expect $edits block "cat > game/src/f.rs <<EOF"
expect $edits pass "cargo test 2>&1 > /tmp/test.log"

reads=block-bash-file-reads.sh
expect $reads block "cat docs/plans/longer-floors.md"
expect $reads pass "cat /tmp/audit/t8.md"
expect $reads block "sed -n 1,40p game/src/zone.rs"
expect $reads pass "git show HEAD:game/src/zone.rs"
expect $reads block "head -60 game/src/rooms.rs"
expect $reads pass "tsk guide | head -60"
expect $reads pass 'tail -n 20 "$f"'
expect $reads block 'cat scripts/world-uses/*.tsv'
expect $reads block 'cat game/src/*.rs'
expect $reads block 'for f in docs/*.md; do cat "$f"; done'
expect $reads pass 'sed -n 5,9p "$D/x.md"'
expect $reads pass 'tail -8 .pi/agents/$f.md'
expect $reads pass 'tail -n 40 /var/folders/x/T/run.log'
expect $reads pass 'tail -n 20 ~/.pi/agent/sessions/x.jsonl'
expect $reads block 'sed -n 775,790p game/src/opportunity.rs'
expect $reads block "awk '/fn /' game/src/vault.rs"
expect $reads pass "cargo test -p game vault 2>&1 | tail -30"
expect $reads block "rg -A30 'fn place' game/src/vault.rs"
expect $reads pass "rg -A9 'fn place' game/src/vault.rs"
expect $reads block "scripts/item.sh Dungeon && rg -n spacing game"
expect $reads pass "scripts/item.sh Dungeon"

((fail)) || echo "hooks: every case as expected"
exit "$fail"
