---
name: tool-friction
description: Measure how often agents trip on this project's hooks and tools, from the session transcripts, and fix the causes so blocks go down. Use when the owner asks how agents are doing with the tools or hooks, why a session fought the hooks, or to tune a hook, a block message, the SessionStart checklist or a helper script; and after any such change, to compare against the numbers before it.
---

# Tool friction

```bash
scripts/friction.sh 10                 # last 10 sessions: calls, errors, blocks, top hook; then blocks per hook
scripts/friction.sh --blocks 5         # every blocked command, by hook
scripts/friction.sh --session d3d7df29 # one session, subagents included
scripts/friction.sh --pi 14            # pi's sessions (worktrees, calls inside codemode): blocks per kind, scripts lost, rewrites
```

Most sessions now run in pi; its guards (`.pi/extensions/guards.ts`) name no hook file, so `--pi` sorts blocks by message. A guard may rewrite a call instead of refusing only under the memory note "Guard rewrites on evidence"; a promised recheck goes in `.pi/rechecks.json`, which the main session raises when due.

It reads Claude Code's transcripts from the main checkout, whichever checkout it runs in. Blocks per 100 calls is the number to compare; sessions differ in size. Note the current rate in the commit message before a change and rerun after a few sessions.

`.claude/hooks/lsp-for-symbols.sh` doesn't block: it notes an rg for a definition with the call that replaces it. Its columns are `sym` (such lookups) and `chain` (mean search calls right after one); under blocks `chain` was about 0.5, so if it climbs past 1, agents are exploring again: make the note a block.

## Read the blocks

Sort each blocked command by kind and fix by it:

- **Habit, right block** (`rg "fn x"`, `sed -n`, `head file`): make the right tool fit the habit (take the same inputs, batch in one Bash call) and have the message print the ready replacement command. A command to copy is followed; a procedure to re-plan is not.
- **False positive** (a use like `Tile::Boulder`, a regex name search): narrow the hook's pattern and add the case to its header comment.
- **Dead end** (the right tool failed, e.g. the LSP indexing, and the fallback is blocked too): give the hook a way out while that holds, set from a PostToolUse hook on the failing tool.
- **Retry** (the same thing reworded): the message gave no way forward; fix the message, not the retry detection.
- **Conflicting instruction** (the harness's prompt encourages cat, sed and grep): name the conflict in the checklist line, with the replacement.

## Rules

- Keep batching: several commands in one Bash call save turns; a block refuses one part and its message says to resend with that part replaced.
- A rule only in the SessionStart checklist fades by mid-session; the block message is where teaching works. Put a before → after example in both.
- Block only where the command does harm a note can't undo (a shell edit skips rustfmt and the Edit's read check; a whole-file cat costs the file). Where the cost is what comes after, a note on the result works.
