---
permalink: roguelike/plans/readme
title: Plans
type: note
---

# Plans

Build plans, one per file, each a handoff: goal, decisions, slices marked done as they land, out of scope. A game system earns its place by reaching into the others and being read back (`docs/gdd.md`, "Interconnection"); "The rule" below makes every plan say how.

## Reading them

`scripts/plans.sh` lists every plan with its status and open slices; `scripts/plans.sh NAME` outlines one; `scripts/plans.sh NAME PART...` prints only those parts (a slice by number, a section by words of its heading). Read a whole plan only to edit most of it. `scripts/doc.sh` reads any markdown file this way.

The board: `scripts/plans.sh --board [NAME]` puts each open slice on the owner's tsk board as a task on the plan's thread, waiting (`after`) on its `Needs:`, with the slice text as notes and its bullets as steps, and writes its `Task:` line (commit it with the plan). Run it when a plan is written or a slice added. `--drift [NAME]` lists where plan and board disagree. The plan holds what a slice is; the board holds where it stands, and only the owner sets a task `done`. After auditing a builder's report the main session runs `tsk edit T<n> --on owner`.

## Format

```markdown
---                             (frontmatter: basic-memory adds it; see CLAUDE.md, Knowledge base)
status: open                    (with open_slices: written by `scripts/plans.sh --sync`; don't edit)
---
# Plan: <title>

Summary: <one sentence: what exists once it is built>
Read first: <docs, ADRs and code a builder needs, optional>.
Crate: <the crate its rules go in and its layer, e.g. `game-camp (new, layer 1)`; game-system plans only>

## Goal
## Decisions                  (observation lines, below)
## Slices
### <n>. <title> — open        (`— done` once committed; `— done (ADR 0022)` may name what it added)
## Out of scope
## Connections                  (or an `Exempt:` line, see the rule)
## Relations                    (last; links for basic-memory, below)
```

Other `##` sections (follow-ups, as built, open questions) go between those and `## Relations`; `###` is only for slices.

Decisions are basic-memory observations, as an ADR's are (`docs/decisions/README.md`): each is one unwrapped `- [decision] **Name.** …` line, its reason a `- [why] …` line right under it. A lead paragraph (a bold name alone, or ending in `:`) may introduce a run of them; a table or code block sits at column 0 after a blank line; no line ends in `)`. `scripts/plans.sh --lint` rejects a plain bullet in Decisions and `scripts/check.sh` a wrapped line.

### A slice

A slice is a procedure the builder (the `slice` skill) follows cold:

```markdown
### 3. Sleep — open (development)

Needs: 2
Task: T12   (written by scripts/plans.sh --board; never by hand)

- Add `Sleeps` (blueprint part) and `Dozing` (saved marker); bump `SAVE_VERSION`.
- If a dozer still acts after a turn, fix `decide` before writing the odds handler.
  Why: the odds tests assume a dozer stands still.
- Test each way to wake and each way not to.

Done when: the tests above pass, `scripts/check.sh` is green, the slice is marked done and committed.
```

- Each bullet is one imperative action in the [[Glossary]]'s terms; a condition goes first ("If X, do Y"); a step whose reason isn't obvious gets a `Why:` line so the builder can adapt when the code differs. Design reasons belong in `## Decisions`.
- `Done when:` ends every open slice: what must be true, checkable without asking. "The check is green" means `scripts/check.sh --changed`; a plan's last slice is the same for the builder; the main session runs the whole `scripts/check.sh` when it lands it.
- An open slice's heading ends with its tier: `— open (mechanical)`, `(development)` or `(design)`.
- `Needs: none`, or `Needs: 2, 5` naming slices of the same plan: real dependencies only. `scripts/plans.sh --ready [NAME]` prints each open slice whose `Needs:` are done, with its tier and pi profile.
- A `mechanical` slice has a `Scout:` line after `Needs:` (below). A `design` or `development` slice has a `Scout:` too, and a `Writes:` line naming every file it changes, fixtures included (T20 hunted 35 calls for sites its Scout missed). `--lint` checks all of this, and the `Task:` line's form; done slices are history and keep their old form.

### Tiers

A tier is the cheapest model that can build the slice without thrashing; the plan's author judges it when writing the slice.

| Tier | Profile | A slice is this when | Stops and reports at |
| --- | --- | --- | --- |
| `mechanical` | `rl-deepseek` (pi) / `rl-haiku` (Claude Code) | writing the code is all that is left: the plan made every choice and names the sites, a tool proves it done, no problem to solve on the way | no edit by call 20, a repeated call, a 4th outside read, or 80 calls |
| `development` | `rl-sonnet` (pi and Claude Code) | code and tests inside one crate or along a seam that exists, every choice made in `## Decisions` | no edit by call 25, or 80 tool calls |
| `design` | `rl-opus` (pi and Claude Code) | it makes a seam, turns on feel or wording, or the code may not be as the plan assumes | no edit by call 30, or 120 tool calls |

- The guards (`.pi/extensions/guards.ts`) count these calls: a `codemode` script is one call however many `tools.*` calls it makes, a `tsk` call never counts, and the edit that ends the orientation is never refused.
- Make as many slices `mechanical` as can be: list its sites by running the query while writing (LSP references or `ast-grep run -p`), write out any new type, signature or variant, give a change across many sites as one ast-grep rewrite, name each test with what it sets up and asserts, and end on a `Done when:` a tool decides. What stays `development` is a problem the plan has not solved (an algorithm to find, a design to fit, content to invent). Split a `design` slice that would not fit its budget.
- A slice that exists only because wording, feel or a number is undecided is not a slice: it is a question for the owner, answered into `## Decisions`.
- A slice that adds a `Mode`, `Input` or `Keys` variant names the frontend match arms it breaks and the tests that reach the new state, and is `design`: it crosses crates.
- A slice with a problem to solve is `development` and keeps its small tail (`mod` line, docs, regenerated `MAP.md` or shots); never a slice of the tail alone. One dispatch may carry several non-overlapping mechanical slices of one plan.
- Size never raises a tier, only problem solving or immersive writing; a job that needs a massive context is split. A slice costs about 10 calls of overhead, one Read per file area and one Edit per site.
- `Scout:` (under `Needs:`) holds the queries that find every site: one `scripts/item.sh --range NAME... [PATH]` for named Rust items, then one `cargo rq has|refs|find …` per content site in `data/` (never `rg` over `data/`), then one `rg -n PATTERN PATH` (or `ast-grep run -p`) per other kind of site. The plan's author (an Opus design session) writes it from queries run while writing the slice; a Sonnet main session never writes or extends one (it never scouts): a slice without one goes back to Opus. The main session copies it into the brief; the child runs them first, in one batch. A query that finds nothing is the child's `blocked: tier`: the plan is stale, fix it and resend. Line numbers in steps are hints; `Scout:` is the truth.
- A judgement a tool could make (finding sites, checking a rule held) gets the tool (a script, an ast-grep rule, a plan query), not a higher tier.
- A slice trips one tier up: the builder stops at its budget, after `check.sh` fails twice, or on a choice the plan doesn't make; it leaves its work uncommitted and reports `blocked: tier`. The main session settles any open question in the plan, then sends it up with the report so the next builder continues. Haiku's cap is a checkpoint, not a size limit: review the direction, then send another pass, elevate, or fix it yourself. Change the heading's tier when a slice trips; a slice that trips out of `design` is split in the plan.
- Dispatching: `tsk dispatch T<n>`, nothing else (tsk finds Rex from `REX_BLOCK`; the profile runs `direnv allow` on the new worktree). tsk starts the builder from `origin/main` (tasks carry no base), so the builder sees only what is pushed: a slice that needs a commit not yet on `origin` waits until the main session pushes `main` (builders never push). The task's assignee is its tier's pi profile (`--board` sets it; `tsk edit T<n> --assignee <profile>` fixes one). This project's prompt in tsk's config (`~/.config/nix-darwin/home.nix`) replaces tsk's default for every profile dispatched here: the builder commits, never pushes, and hands back with `--on main`. Put the brief (earlier departures, the `Scout:` queries, one `Ask:` line per question for a subagent) in the task's notes with `tsk edit T<n> --append-notes`. An `Ask: AGENT: question` line names `scout` (where code lives, what calls it), `design` or `lore` (what the docs say of the slice's terms) or `content` (what `data/` holds); the main session phrases it from the slice's own text and looks nothing up. The builder sends every `Ask:` as a parallel `subagent` call in its first turn.
- Landing a handed-back task: the `tsk` tool's `land` cherry-picks its commits onto `main`. It resolves conflicts in generated files itself (`docs/MAP.md`, the memory index, a plan's synced frontmatter), regenerates them, and amends the result into the landed commit; it stops only on a conflict in a file someone wrote. Then `project_check` (changed) and `finish`.

`## Relations` is what `bm_context` walks, one `- <relation> [[title]]` a line: `part_of [[Plans]]`; `builds_on` each doc, plan and ADR in `Read first:`; `relates_to` each other plan or ADR named. A target is a note's `title` (a plan's is its file name, an ADR's its file name without `.md`, the GDD's `gdd`); `scripts/links.sh` rejects a link to a note that doesn't exist. `## Connections` names systems, not notes.

## The rule

Every game-system plan ends with a `## Connections` section of two lists:

- **Reads**: systems this one takes as input;
- **Read by**: systems that take this one as input.

Each entry is `- <system>: <mechanism>`, the system one word from the list below. A **connection is a mechanism, not a mention**: a function, a data field, an event or a condition through which one system changes what another does. "Phases affect styles" is not one; "`Style.thrives` multiplies style XP in a phase, read in `style.rs`'s training" is. A connection that only shows text (a log line, a panel) does not count.

Each list names **at least two systems**. A connection planned but not built is marked *(planned: <plan or slice>)* and counts; one only in the GDD is marked *(gdd)* and does not.

A game-system plan also carries a `Crate:` line after `Read first:` naming the crate its rules go in (`scripts/units.tsv`, ADR 0046); `scripts/plans.sh --lint` refuses an open plan with a `## Connections` list and no such line.

Plans for tools and frontends build no game system and carry `Exempt: <reason>` instead. So does a plan that extends another system's plan (`Exempt: extends dives; …`): its mechanisms are listed in that plan's section, so a system is judged once, whole.

`scripts/connections.sh` checks this, run by `scripts/check.sh`. A new system joins the list below when its first plan is written.

Systems: skills, styles, discovery, techniques, spells, combat, lore, training, origins, phases, dives, legacy, health, ai, factions, situations, talking, crafting, endings, judgement, settlers, encounters, telling, vaults

## Template

```markdown
## Connections

**Reads**
- <system>: <the mechanism, with a code pointer once built>

**Read by**
- <system>: …
```
