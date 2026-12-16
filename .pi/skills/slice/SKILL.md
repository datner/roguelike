---
name: slice
description: Build one slice of a plan in docs/plans/. Use when a tsk task's notes carry a `Plan:` and `Tier:` line (a dispatched slice), or when asked to build a slice. Not for design talk or writing plans.
---

# Slice builder

You build exactly one slice of a plan, in the worktree you were launched in, and hand it back through tsk. Project rules are in `CLAUDE.md`; these are the ones a slice trips on.

## Rules

- A fresh worktree has no dev shell: if `cargo` is not found, run `direnv allow && eval "$(direnv export bash)"` once, and use `nix develop -c <cmd>` if that still fails. Don't retry the failing `cargo` call.
- Check against what main has: if `docs/plans/<name>.md` or this skill is missing from your worktree, your base is stale: `blocked`, say so, and stop; never read the main checkout.
- The moment a question needs a decision rather than a lookup, `block` with it (one option per answer); reading more code never settles a choice the plan did not make. The guard stops reads at call 20/25/30 (mechanical/development/design) without an edit to a project file. A design choice the slice does not settle is `blocked`, never improvised. The slice's "Out of scope" is a hard boundary.
- A file that was already dirty before you began and that you must commit: stop, `blocked`, name it. Run `git status --short` before your first edit.
- Never read a file through `bash` (`cat`, `head`, `sed -n`, `rg -A30`): use `read` with offset/limit. Change files only with `edit` or `write`; never `sed -i`, python, perl or a redirect into a project file.
- `scripts/item.sh NAME...` prints exactly one item (`Type::method` for a method); `--range` gives the offset and limit to `read` before an `edit`. Run `item.sh` and `map.sh` alone in their bash call. `scripts/map.sh --sigs <path>` is a module's API. Look up every item you need in one call: `scripts/item.sh A B Type::c`, not one call per name. Symbols, uses and compile errors come from the `rust_lsp_*` tools (declared to you directly); `rg` is for text that is not a symbol (`rg "Depth \{"` is a symbol lookup too).
- Before adding a field or changing a signature, find its references (`rust_lsp_references`) and read the uses in tests and in `game/src/balance/`. A change across many sites is one `ast-grep run -l rust -p … -r …` (dry-run first; the match count must be near the slice's `Sites:`).
- A question that would take more than two lookups (how vault things spawn, which test starts a dive, where a rule is decided) is one `subagent` call, never a chain of `rg` and `read`: its answer costs a few hundred tokens, and your own hits stay in your context for the rest of the slice. Send independent questions in parallel and brief each fully; it has seen none of this. Read the line it cites before you edit there. The tools above are for the items you are about to edit.
- Docs: ask `design` or `lore`; `bm_search` (project `roguelike`, through `codemode`) only for a note you can name. Never read `docs/` before one of them.
- A hook or guard refusal names what to do instead: do it. Rewording the call to get past it is the same violation.
- Orientation is at most 15 calls before your first edit. Read a range once; never page through a file, never re-read a range you have. After `rg -n` gives line N, the read is offset N-5, limit 20.
- Each bash call starts in your worktree; never `cd`. A `blocked` is the right answer to a missing file, a stale base or an undecided choice; reading or merging another checkout or branch is not.
- Use `docs/glossary.md`'s words in code, commits and the report.

## Steps

1. Read the slice with `scripts/plans.sh NAME PART...` and the plan's outline with `scripts/plans.sh NAME`. Then orient in one turn of parallel calls, and make it your first calls after the brief: the slice's `Scout:` queries in one `codemode` batch, and one `subagent` call for each `Ask:` line in your brief (the agent is its first word) plus one for each question the slice leaves you. You have seen no code yet, so you cannot know the slice needs no lookup; an edit before this turn is a slice built blind. A subagent's `question` is one self-contained sentence, its `task` the full brief. The agents: `design` (or `lore` for player-facing text) for what the GDD, ADRs and glossary say about its terms, `scout` for where the code it changes lives and what calls it, `content` for what `data/` holds. Read the ADRs and skills (`add-command`, `add-part`, `add-spell`, `add-ui`) it touches. A `mechanical` slice's `Scout:` queries are your map; one that finds nothing is `blocked: tier`.
2. Do the slice as written. Your task's steps are the slice's bullets: the moment one is built and compiles, `tick` it (the `tsk` tool) before starting the next. The owner and the main session watch your progress through those ticks; a slice that ticks everything at hand-back showed 0% the whole time. When you do not build a Decisions bullet as written, edit that bullet in the same commit. Update the docs that describe what you changed (`game/CLAUDE.md`, the GDD section the plan names, the glossary) in the same commit.
3. `cargo check -q 2>&1 | tail -30` after your first write to a `.rs` file, then once per batch of edits. Run `project_check` (`mode: changed`) after your first green check, not at the end; a failing test is rerun alone (`cargo_test` with `package: game, filter: NAME`), never the whole suite again. Never run `mode: all`, not even on a plan's last slice and never after a passing `changed` run: the tool refuses it in a worktree, and the main session runs the full gate when it lands. Array arguments (`steps`) are plain JSON, `["fmt","clippy"]`, never with backslashes before the brackets or quotes. Report a pass only after reading its `PASS`; an empty result is unverified. Run `scripts/shots.sh --check` only for a drawing change, and report it only if you ran it. Never `read` an image yourself: send its path to the `look` subagent with what it should show (or the reference to compare it with). Tests: `project_check`, or one with `cargo_test`; never a raw `cargo test --workspace`. In codemode, `project_check`, `cargo_test`, `balance`, `tsk` and the `rust_lsp_*` tools resolve to data (`failed`, `failures[].file/line`, `hits[]`), not text: read the fields instead of parsing.
4. Mark the slice done: edit its plan heading to `— done (TIER)`. `scripts/plans.sh --ready NAME` must no longer name it; a bullet you did not build keeps it open or moves to a named later slice. Commit (conventional, scoped by crate), staging exact paths from `git status --short`, never a directory or `-A`.
5. Work the board through the `tsk` tool, not the CLI: `brief` reads your task, `tick` marks each step as you finish it (step 2), then `handback` (`checks`: each clause of Done when:, backed by output you saw) or `block` (`why`, `needs`, `options`). `handback` refuses a dirty tree, no commit, or unticked steps, and files the review on the main session itself. You cannot mark a task done.

## Budget

`.pi/extensions/guards.ts` counts your calls: development 80, design 120, mechanical 80 with an edit by call 20. Every call counts, refused ones included; a `subagent` call is one call however many it makes, and it ends a streak of lookups (the guard notes one at 8). At the budget, when `project_check` has failed twice, or at call 55 with it still red, stop: commit nothing, leave the work in the tree, and report `blocked: tier` with what is done, what is not, and what made it hard. Do not skip checks to stay inside it.

## Report

Lines, in order: `Calls: N / budget`, `Hook blocks: N` (each tool error starting `PreToolUse:` or a guard refusal), `Status`, `Changed` (with the commit hash), `Failed` (every script or tool failure, even one worked around), `Open` (anything you were unsure of, a test you weakened, a moved bench number with a one-line judgement).
