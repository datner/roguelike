---
permalink: roguelike/plans/opencode-harness
title: opencode-harness
type: plan
status: done
open_slices: 0
---

# Plan: dispatching from OpenCode, off the Claude subscription

Summary: Every slice is dispatched from an OpenCode main session to the OpenCode provider's copy of its tier's model, through a `slice` subagent in the one checkout, with the friction and audit tooling reading OpenCode's own sessions, so the Claude subscription is spent on design talk and nothing else.
Read first: `.opencode/instructions.md`, `.opencode/plugins/harness.js`, `docs/plans/README.md` (Tiers), `docs/memory/OpenCode and T3 Code harness parity.md`, `.claude/agents/Slice.md`.

## Goal

The trials of 2026-12-05 dispatched OpenCode from T3 Code with `delegate_task` and a worktree,
and judged OpenCode by the cheap models it was given: `glm-5.3-flash` committed three mechanical
slices, `glm-5.3` tripped out of two development slices, so development stayed on Claude.

Running the main session *in* OpenCode changes the question, because the provider carries the
tier table's own models:

| Tier | Model dispatched to | Billed to |
| --- | --- | --- |
| `mechanical` | `opencode-go/deepseek-v4.1-flash` (trial from 2026-12-08; Haiku before) | the Go subscription |
| `development` | a Go model slice 7 picks, `opencode/claude-sonnet-5-5` until then | the Go subscription, or Zen per token |
| `design` | the main session, `claude-agent/claude-opus-5` | the Claude subscription |

The owner holds a Go subscription as well as Zen credits, and Go's Claude line stops at Haiku 5.5:
no Sonnet, no Opus. So the `mechanical` tier is settled and costs nothing beyond the
subscription — it is the tier's own model, included — while `development` is a real question
again, between a Go model strong enough for it and paying Zen for the Sonnet that is known to
build these slices. Slice 7 answers it by replay. Either way no slice needs the Claude
subscription. What stands in the way is harness plumbing, not model quality:

- No subagent is registered, so a slice lands in the main session on Opus — the one thing that
  must not happen, and what makes OpenCode drain the subscription *faster* than Claude Code today.
- `explore` inherits the main session's model, so the cheapest job (reading) runs on the dearest.
- `scripts/friction.sh` and the transcript audit read `~/.claude/projects/*.jsonl`; OpenCode keeps
  sessions in `~/.local/share/opencode/opencode.db`, so both find nothing.
- A command can die with `opencode-pty request timed out` and `slice-budget.sh`'s repeat guard
  then refuses the retry, which can end a slice over nothing.
- `lsp-for-symbols.sh` tells an OpenCode agent to load the LSP with `ToolSearch`, which does not
  exist there.
- The parity note still says OpenCode has no basic-memory server; `opencode.jsonc` gained one in
  `c9c04d6`.

## Decisions

- [decision] **OpenCode is the dispatch harness.** A main session runs in OpenCode, sends every slice to a child on the OpenCode provider, and reviews the report; Claude Code stays usable with no change, because every rule lives once in `.claude/` and reaches OpenCode through `.opencode/plugins/harness.js`.
- [why] Two harnesses with two copies of the rules was the risk the plugin was written to avoid, and nothing in the move needs a rule changed.
- [decision] **Go carries a dispatch wherever it has the model; Zen is paid for only where it does not.** `opencode-go/*` is a subscription and `opencode/*` is per-token credit, so the provider is chosen before the model.
- [why] Work that the Go subscription already covers costs nothing more, and paying Zen for it would be spending money the owner has spent once already.
- [decision] **A `mechanical` slice dispatches to `opencode-go/claude-haiku-5-5`.** It is the tier's own model and Go carries it.
- [why] Haiku 5.5 is what the tier table names and what the Claude-side slices are built by, so nothing about the tier changes except the account; `glm-5.3-flash` was only ever a stand-in for it.
- [decision] **Trial, 2026-12-08: a `mechanical` slice dispatches to `opencode-go/deepseek-v4.1-flash`** (owner's call), starting with the `stock` plan; `scout` stays on Haiku, which reads images. If it trips more often than Haiku did (the 2026-12-06 trial's numbers), the row goes back to `opencode-go/claude-haiku-5-5`.
- [why] The owner wants to see how it does; it is on Go, so the trial costs nothing beyond the subscription, and the `slice-budget` guards cap a run that strays.
- [decision] **A `development` slice dispatches to `opencode/claude-sonnet-5-5`.** Go's Claude line stops at Haiku 5.5, so there is no included copy of Sonnet to dispatch to.
- [why] Sonnet is the model these slices are already built by; the 2026-12-06 trial of `claude-haiku-5-5`, `glm-5.4` and `gpt-6-luna` on finds 2, finds 3 and vaults 5 settled it: none carried all three (Haiku carried finds 2 only; the others hit the call ceiling on finds 2), so the tier stays where the work succeeds.
- [decision] **The included Claude subscription is spent on the main session alone.** Design talk, writing a plan and a `blocked: tier` question run on `claude-agent/claude-opus-5`; children never do.
- [why] The quota is included and otherwise wasted, and design is the one job that needs the strongest model; bulk building is per-token work worth paying for.
- [decision] **`opencode-go/glm-5.3-flash` stays an option for mechanical slices, not the default.** A brief may name it when a slice is plainly rows of data.
- [why] It committed three mechanical slices in the trial, but Haiku 5.5 is the tier's baseline and Go covers both, so the default should not trade quality for nothing.
- [decision] **The brief's `Tier:` line stays the only source of a slice's tier, and the dispatcher's `model` the only source of its model.** One `slice` agent serves all three tiers.
- [why] `harness.js` reads that line to set the slice budget, and a per-tier agent would duplicate the tier in two places, which is why `slice-mechanical` was removed in `1896a4f`.
- [decision] **A `scout` subagent on `opencode-go/claude-haiku-5-5` is the default for reading jobs.** Long logs, sweeps over many files, transcript audits and image reads go to it.
- [why] `explore` inherits the parent's model, so without it the cheapest work runs on Opus.
- [decision] **A writing child works in a worktree of its own; read-only children need none and may run in parallel.** The owner reversed the one-checkout rule for dispatches on 2026-12-05; how a worktree is made and its `target/` cloned is `docs/plans/slice-fanning.md` slice 6.
- [why] Two children editing and committing in the main checkout would collide, and reading cannot; until `fan.sh` exists, one writing child at a time is still the safe way to dispatch.
- [decision] **basic-memory is the one way into `docs/` on OpenCode as it is on Claude.** `bm_search`, `bm_read`, `bm_context` and `bm_edit` through Code Mode, with `rg` and `scripts/doc.sh` for plain text only.
- [why] The server is configured in `opencode.jsonc`, so the rule that sent OpenCode agents to plain files has lost its reason, and the mixed-readings reason now argues the other way.
- [decision] **`opencode session export` is what the friction and audit tooling reads for an OpenCode session.** The existing `~/.claude/projects` reader stays for Claude Code sessions.
- [why] OpenCode keeps sessions in sqlite, so the JSONL readers return nothing and an audit would silently pass.

## Slices

### 1. The slice and scout agents — done (mechanical)

Needs: none

- Add `.opencode/agents/slice.md`, modelled on the file `1896a4f` deleted at
  `.opencode/agents/slice-mechanical.md` and recoverable with
  `git show 1896a4f^:.opencode/agents/slice-mechanical.md`. Frontmatter: `name: slice`,
  `description: Builds one slice of a plan in docs/plans/. Give it the plan name, the slice, its
  tier and anything the plan cannot know.`, `mode: subagent`,
  `model: opencode-go/claude-haiku-5-5`. Body: read `.claude/agents/Slice.md` and follow it, with the
  differences in `.opencode/instructions.md`; the tier is the brief's `Tier:` line.
  Why: the model in frontmatter is only the default, and the dispatcher overrides it per tier.
- Add `.opencode/agents/scout.md`: `name: scout`, `description: Reads and reports. Long logs,
  sweeps over many files, transcript audits, screenshots. Returns findings only, never edits.`,
  `mode: subagent`, `model: opencode-go/claude-haiku-5-5`. Body: the reading rules from
  `CLAUDE.md`'s "Finding things" in one line each, and "report findings only; make no edit and no
  commit".
- Add a `## Dispatch` section to `.opencode/instructions.md` holding the tier table from this
  plan's Goal, the rule that `model` is passed on every `subagent` call, and the two agents' names.
- Confirm each model id exists: `opencode models | rg '^opencode(-go)?/claude-(haiku|sonnet)-5-5$'`
  prints `opencode-go/claude-haiku-5-5`, `opencode/claude-haiku-5-5` and
  `opencode/claude-sonnet-5-5`, and no `opencode-go` Sonnet.

Done when: both agent files exist with the frontmatter above, `opencode models` prints both ids,
`.opencode/instructions.md` has the `## Dispatch` section, and the slice is marked done and
committed.

### 2. One real slice, dispatched — done (design)

Needs: 1

Runs in the main session: the slice is the dispatch itself, so it is not sent to a child.

- Take the next queued slice from `docs/roadmap.md`'s `Next` and send it to the `slice` agent with
  its tier's model from the table, a brief carrying a `Tier:` line of its own, the plan name, the
  slice, and a `Sites:` list if the tier is `mechanical`.
- Confirm the budget hook saw the tier: `.claude/state/slice-guards.jsonl` names the child's
  session, or the guard fired at the tier's own ceiling.
- Review the report and the diff as usual, then audit the child's transcript with a `scout` child
  reading `opencode session export`.
- If the child could not reach the dev shell, `cargo` or the knowledge base, record it in
  `docs/memory/OpenCode and T3 Code harness parity.md` as a `[apply]` line and fix the cause
  before dispatching another.

Done when: the slice is committed by the child or reported `blocked` for a reason that is not the
harness, the dispatch is recorded as an `[apply]` line in the parity note with its tool-call count,
and this slice is marked done and committed.

### 3. Friction and audit read OpenCode sessions — done (development)

Needs: 2

- Give `scripts/friction.sh` a second source: when a session id belongs to OpenCode, read it with
  `opencode session export` instead of `$HOME/.claude/projects/<slug>/<id>.jsonl`, and map its
  messages onto the shape the existing `jq` filters expect. `opencode session list` gives the
  project's sessions, newest first.
- Count the refusals logged by the plugin at `.claude/state/opencode-blocks.jsonl`
  (`{time, session, tool, message}` per line) alongside the hook blocks the Claude transcripts
  carry, so a block in OpenCode shows up in the same table.
  Why: the parity note records that `friction.sh` does not read that file, so every OpenCode
  refusal is currently invisible to the tool-friction skill.
- Keep the Claude reader working: a session that exists under `~/.claude/projects` is read as it is
  today.
- Update the `tool-friction` skill with the new source and any new flag.

Done when: `scripts/friction.sh` run with no argument summarises the most recent sessions of both
harnesses, its output names at least one refusal from `opencode-blocks.jsonl`,
`scripts/check.sh --changed` is green, and the slice is marked done and committed.

### 4. A command that times out can be retried — done (development)

Needs: none

Built: `slice-budget.sh` handles a `ToolNoResult` event by dropping that call's key from the repeat
memory (uncounted); the plugin sends it when `execute.after` reports `status: "error"`, or when an
identical call starts while the first never settled. Departure from "prefer the fix in the hook":
the hook alone cannot tell a timeout from a red `cargo check` (Claude Code's `PostToolUseFailure`
fires for both), so the event is sent only by the OpenCode plugin. OpenCode stores a timeout as a
tool part with `state.status: "error"`.

- Reproduce first: in OpenCode, a `shell` call that dies with `opencode-pty request timed out`
  followed by the same call again, and confirm `slice-budget.sh`'s repeat guard refuses the retry.
  Why: the parity note names this as the thing to fix before the next trial, and a slice can end
  on it with no work done.
- Fix it where the guard decides: a call whose previous attempt returned no result is not a repeat.
  Prefer the fix in `.claude/hooks/slice-budget.sh` so both harnesses get it; if the failed call
  never reaches the hook, record the attempt in `.opencode/plugins/harness.js` instead and say why
  in a comment.
- Test the guard still fires on a genuine repeat: the same call twice, both completing.

Done when: the reproduction no longer refuses the retry, a genuine repeated call is still refused,
`scripts/check.sh --changed` is green, and the slice is marked done and committed.

### 5. The symbol note fits the harness — done (mechanical)

Needs: none

- In `.claude/hooks/lsp-for-symbols.sh`, read the harness as the other hooks do
  (`[[ ${HARNESS:-} == opencode ]]`, as in `.claude/hooks/kb-first.sh:13` and
  `.claude/hooks/block-opencode-denied.sh:6`).
- Under OpenCode, drop the LSP sentence from the note at lines 82-84 — the one starting
  "Uses and callers: the LSP tool is deferred" — and end instead with: uses and callers come from
  `ast-grep` or `rg`; `rg` stays for content. The `scripts/item.sh` line is unchanged.
- Leave the note at line 72 (`map.sh --sigs`) as it is, except for its trailing
  "or LSP documentSymbol", which goes under OpenCode.
- Add the two cases to the hook's header comment.

Done when: the hook run with `HARNESS=opencode` on an rg for `fn foo` prints a note naming
`scripts/item.sh` and `ast-grep` and not `ToolSearch`, the same run without `HARNESS` prints
today's note unchanged, and the slice is marked done and committed.

### 6. The notes say how dispatch works now — done (mechanical)

Needs: none

- In `docs/memory/OpenCode and T3 Code harness parity.md`, replace the two `[rule]` lines that
  this plan supersedes — "Only mechanical slices are dispatched to OpenCode" and "One way into
  `docs/` per agent: OpenCode has no basic-memory server" — with the decisions above: every tier
  dispatches to the provider's copy of its model, and basic-memory is the one way into `docs/` on
  both harnesses. Keep the `[apply]` trial lines as the record.
- Replace the `[rule]` line "This project works in the one checkout, never worktrees" with the
  owner's reversal of 2026-12-05: a writing child gets a worktree of its own, its `target/` a clone
  of the main checkout's, and the main session keeps the main checkout. Add an `[apply]` line
  holding the tier table.
- Add to `.opencode/instructions.md`: independent tool calls go in one `execute` call, which costs
  one turn instead of several.
- Point the note at this plan with a `- relates_to [[opencode-harness]]` relation, and run
  `scripts/links.sh`.

Done when: `scripts/check.sh docs` is green, `bm_search` with `categories: ["rule"]` for OpenCode
dispatch returns the new lines and not the superseded ones, and the slice is marked done and
committed.

### 7. Which Go model carries a development slice — done (design)

Needs: 1

Runs in the main session: it is a dispatch and a judgement, and the one trial the one-checkout rule
lets use a worktree.

- Replay the three slices the `glm-5.3` trial of 2026-12-05 used, so the result is comparable:
  `finds` 2, `finds` 3 and `vaults` 5. `scripts/replay-base.sh NAME COMMIT` makes the branch for
  each, and the brief carries `direnv allow`, `git reset --hard replay/NAME`, a `Tier: development`
  line, the plan and the slice.
- Try the candidates in this order, stopping at the first that carries all three:
  `opencode-go/claude-haiku-5-5`, `opencode-go/glm-5.4`, `opencode-go/gpt-6-luna`.
  Why: Haiku 5.5 is the family the Claude-side slices are built by and Go includes it, so a pass
  there settles the tier at no further cost; `glm-5.4` is the successor to the model that failed.
- Judge each as the earlier trial did: committed or `blocked: tier`, the tool-call count against
  the 80-call ceiling, and whether the diff is usable on reading. A model that commits with a diff
  needing more than a fix or two has not carried the tier.
- Record every run as an `[apply]` line in `docs/memory/OpenCode and T3 Code harness parity.md`
  with its model, slices, outcomes and call counts, as the two earlier trials are recorded.
- If a candidate passes, change this plan's `development` decision to name it and update the Goal's
  table; if none does, change that decision to keep the tier on `opencode/claude-sonnet-5-5` and
  say the trial is what settled it.
- Remove each worktree when its run is judged.

Done when: the parity note holds a line per candidate run, this plan's `development` decision names
one model with no "until slice 7" clause, and the slice is marked done and committed.

## Out of scope

- Moving the main session off the Claude subscription: the included quota is the reason it stays.
- A GitHub CI run, which is the roadmap's Automation step 1 and waits on none of this.
- OpenCode `automation` jobs for the slow checks — `check.sh full`, `cargo balance` — as a
  follow-up once CI's shape is decided; a `shell` automation runs with no model and would cost
  nothing.
- Replacing the `.claude/` hooks with native OpenCode permissions: the plugin is what keeps one
  copy of each rule.
- How a dispatch's worktree is made and its `target/` cloned, which is `docs/plans/slice-fanning.md`
  slice 6; slice 7 here makes its own as a trial's sandbox, as the parity note already allows.
- The model a dispatch-only main session runs on: worth revisiting once slice 7 says which Go model
  has the judgement for a review, and the owner's `/model` call either way.

## Connections

Exempt: tooling for dispatching slices; builds no game system.

## Relations

- part_of [[Plans]]
- relates_to [[OpenCode and T3 Code harness parity]]
- relates_to [[Slices by tier]]
- relates_to [[Audit agent transcripts]]
- relates_to [[agent-tooling]]
