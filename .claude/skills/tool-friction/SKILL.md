---
name: tool-friction
description: Measure how often agents trip on this project's hooks and tools, from the session transcripts, and fix the causes so blocks go down. Use when the owner asks how agents are doing with the tools or hooks, why a session fought the hooks, or to tune a hook, a block message, the SessionStart checklist or a helper script; and after any such change, to compare against the numbers before it.
---

# Tool friction

The hooks in `.claude/hooks/` refuse habits that cost tokens (an rg for a
definition, reading files through Bash, shell edits). Each refusal costs a
turn, and an agent that doesn't know what to do instead costs several. The
goal is fewer blocks, not more rules: a block that keeps firing means the
right tool doesn't fit the habit yet.

## Measure

```bash
scripts/friction.sh 10                 # last 10 sessions: calls, errors, blocks, top hook; then blocks per hook
scripts/friction.sh --blocks 5         # every blocked command, by hook
scripts/friction.sh --session d3d7df29 # one session, subagents included
```

It reads two sources, from the main checkout whichever checkout it runs in:
Claude Code's transcripts, and OpenCode's sessions (`opencode session list`,
then `opencode session export`, mapped onto the transcript shape; a session's
subagents are found through its `subagent` calls). `N` is per harness; rows
are told apart by id (`ses_…` is OpenCode). OpenCode's blocks are the tool
errors that match a line of `opencode-blocks.jsonl` (the plugin's refusal log
in the main checkout's state directory, `{time, session, tool, hook, message}`; lines from before `hook`
existed are told by their message), and the last line of the output counts
the whole log. `--session` takes a Claude id prefix first, else an OpenCode
top-level prefix; a subagent needs its full `ses_…` id unless it was refused
once. Two gaps: `sym`/`chain` count only blocked rg lookups for OpenCode (a
note is not in the export), and the per-hook counts are of the sessions
listed, not of the log.

Blocks per 100 calls is the number to compare; sessions differ in size.
Before a change, note the current rate in the commit message; after a few
sessions, run it again.

`.claude/hooks/lsp-for-symbols.sh` doesn't block: it notes an rg for a
definition, because that rg used to start an exploratory phase (rg, a Read
window, rg again) that `scripts/item.sh`, the LSP or ast-grep end in one call.
Its columns are `sym` (definition rgs, blocked before the switch or noted
after) and `chain` (mean search calls right after one). Under blocks
`chain` was about 0.5 (sessions of 2026-11-28); the note works if it stays
near that. If it climbs past 1, agents are exploring again: make it a block
again.

## Read the blocks

Sort each blocked command into one of these, and fix by its kind:

- **Habit, right block.** The agent did what its training does (`rg "fn x"`,
  `sed -n`, `head file`). Make the right tool fit the habit's shape: take the
  same inputs (several names at once, as `scripts/item.sh` does), batch in the
  same Bash call, and have the block message print the ready replacement
  command. A command to copy is followed; a procedure to re-plan is not.
- **False positive.** The command was not what the hook targets (a use like
  `Tile::Boulder`, a regex name search, a filter on a pipe). Narrow the hook's
  pattern, and add the case to its header comment.
- **Dead end.** The right tool failed and the fallback is blocked too (the
  LSP still indexing). Give the hook a way out while that holds, set from a
  PostToolUse hook on the failing tool, as `.claude/hooks/lsp-for-symbols.sh` does.
- **Retry.** The same blocked thing reworded. The message didn't give a way
  forward the agent took; fix the message, not the retry detection.
- **Conflicting instruction.** Something else in the context said the
  opposite (the harness's auto mode prompt encourages cat, sed and grep). Name
  the conflict in the checklist line, with the replacement.

## Rules

- Keep batching: several commands in one Bash call save turns. A block
  refuses one part; its message says to resend the call with that part
  replaced, never to split it.
- A rule that lives only in the SessionStart checklist fades by mid-session;
  the block message is where teaching works. Put a before → after example in
  both.
- Block only where letting the command run does harm a note can't undo (a
  shell edit skips rustfmt and the Edit's read check; a whole-file cat costs
  the file). Where the cost is what comes after the command, a note on its
  result lands when the next step is chosen.
- Rewrite a command in place (a PreToolUse hook returning a changed input)
  only when the translation is exact and the numbers show it still dominates
  after the block message hands over a ready command. Print a banner line
  saying what was rewritten; never rewrite silently.
- Never shadow a tool with a shell alias or function: scripts and the owner's
  terminal use the real one.
- After changing a hook, replay the blocked commands from `--blocks` through
  it (pipe a PreToolUse JSON into the script) and check each one's exit code.
