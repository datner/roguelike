---
permalink: roguelike/plans/readme
title: Plans
type: note
---

# Plans

Build plans, one per file, each a handoff: goal, decisions, slices marked done as they land, out of
scope. A game system earns its place by reaching into the others and being read back (`docs/gdd.md`,
"Interconnection"); this page holds the rule that makes every plan say how.

## Reading them

`scripts/plans.sh` lists every plan with its status and summary, and the open slices under it.
`scripts/plans.sh NAME` outlines one (header, sections with their sizes, slices);
`scripts/plans.sh NAME PART...` prints only those parts: a slice by its number (`3`, `1b`), a section
by words of its heading (`decisions`, `"out of scope"`). Read a whole plan only to edit most of it.
Outlines and parts come from `scripts/doc.sh`, which reads any markdown file this way.

The board. `scripts/plans.sh --board [NAME]` puts each open slice on the owner's tsk board as a
task on the plan's thread, waiting (`after`) on the tasks of the slices it needs, and writes its
`Task:` line, with the slice's text as the task's notes and its bullets as steps (once, never over
notes the owner changed); run it when a plan is written or a slice is added, and commit the `Task:` lines with
the plan. `scripts/plans.sh --drift [NAME]` lists where the plan and the board disagree. The plan
holds what a slice is; the board holds where it stands, and only the owner sets a task `done`. After auditing a slice agent's report the main session runs
`tsk edit T<n> --on owner`, so the review waits on the owner.

## Format

```markdown
---                             (frontmatter: basic-memory adds it; see CLAUDE.md, Knowledge base)
status: open                    (with open_slices: written by `scripts/plans.sh --sync`; don't edit)
---
# Plan: <title>

Summary: <one sentence: what exists once it is built>
Read first: <docs, ADRs and code a builder needs, optional>.

## Goal
## Decisions                  (observation lines, below)
## Slices
### <n>. <title> — open        (`— done` once committed; `— done (ADR 0022)` may name what it added)
## Out of scope
## Connections                  (or an `Exempt:` line, see the rule)
## Relations                    (last; links for basic-memory, below)
```

Other `##` sections (follow-ups, as built, open questions) go after these and before `## Relations`;
`###` is only for slices.

Decisions are basic-memory observations, as an ADR's are (`docs/decisions/README.md`): each is one unwrapped `- [decision] **Name.** …` line, its reason a `- [why] …` line right under it that names what it justifies. A lead paragraph (a bold name alone, or ending in `:`) may introduce a run of them; a table or code block sits at column 0 after a blank line; nested bullets may follow a line. No line ends in `)`. `scripts/plans.sh --lint` rejects a plain bullet in Decisions and `scripts/check.sh` a wrapped line.

### A slice

A slice is a procedure the `Slice` agent follows cold, so it is written as one:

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

- Each bullet is one imperative action. Name the things it touches in the [[Glossary]]'s terms.
- A condition goes first: "If X, do Y", not "Do Y if X".
- A step whose reason isn't obvious gets a `Why:` line, so the agent can adapt when the code
  differs from the plan instead of following it blindly. Obvious steps get none.
- `Done when:` ends every open slice: what must be true, checkable without asking. "The
  check is green" there means `scripts/check.sh --changed`, which runs only what the slice's
  files can break; a plan's last slice names the whole `scripts/check.sh`. `scripts/plans.sh
  --lint` rejects an open slice without one; done slices are history and keep their old form.
- Design reasons belong in `## Decisions`, not in the slice; the slice points there.
- An open slice's heading ends with its tier: `— open (mechanical)`, `(development)` or
  `(design)`. `scripts/plans.sh --lint` rejects an open slice without one.
- A `mechanical` slice has a `Scout:` line after `Needs:`: the queries that find its sites
  (Tiers).
- An open slice says what it needs on its own line under the heading, before the bullets:
  `Needs: none`, or `Needs: 2, 5` naming slices of the same plan by number. It lists only real
  dependencies, not the order the author happened to write them in. `scripts/plans.sh --lint`
  rejects an open slice without the line and one naming a slice the plan does not have; done
  slices are history and keep their old form. `scripts/plans.sh --ready [NAME]` prints each open
  slice whose `Needs:` are all done with its tier and the model that tier dispatches to (the
  table in `opencode-harness`), which is what a dispatcher reads to see what to send next.
- An open slice on the board names its task on a `Task: T<n>` line right after `Needs:`,
  written by `scripts/plans.sh --board` (the `tsk-plans` plan). `--lint` checks its form and
  that no two slices name one task.

### Tiers

A tier is the cheapest model that can build the slice without thrashing. The plan's author
judges it when the slice is written; the main session sends the slice to that model.

| Tier | Model | A slice is this when | Stops and reports at |
| --- | --- | --- | --- |
| `mechanical` | Haiku (`pi-deepseek` under pi, a trial) | writing the code is all that is left: the plan has made every choice and names the sites, a tool proves it done, and there is no complex problem to solve on the way | no edit by call 20, a repeated call, a 4th outside read, or 80 calls |
| `development` | Sonnet (`pi-sonnet` under pi) | code and tests inside one crate or along a seam that exists, with every choice made in `## Decisions` | 80 tool calls |
| `design` | Opus (`pi-opus` under pi) | it makes a seam, turns on feel or wording, or the code may not be as the plan assumes | 120 tool calls |

- Write slices so that as many as can be are `mechanical`. A plan's author naming sites and
  code costs less than Sonnet finding them, and Haiku costs a fraction of either. Make a
  `development` slice mechanical while writing the plan:
  - List its sites by running the query now (the LSP's references, or an `ast-grep run -p`
    from the `ast-grep` skill) and name them in the step; never "every caller of X".
  - Write the code the step needs: a new type, signature or variant written out; a short body
    given as its behaviour, case by case; a change across many sites given as one ast-grep
    rewrite (`-p '…' -r '…'`) the step applies.
  - Name each test with what it sets up and asserts.
  - End with a `Done when:` a tool decides: named tests pass, an ast-grep rule reports nothing,
    `scripts/check.sh --changed` is green. A Haiku slice whose result only a reader could judge
    is a `development` slice.

  What stays `development`: a problem the plan has not solved (an algorithm to find, a design
  to fit, content to invent). Code the child writes from a clear description, such as a short
  body or the cases of a test, does not by itself keep a slice there. Pull a run of mechanical steps out
  of a development slice into a slice of its own; split a `design` slice that would not fit its
  budget before it is ever sent.
- A design slice that exists only because wording, feel or a number is undecided is not a slice:
  it is an open question for the owner, answered in the design conversation and written into
  `## Decisions`, leaving a development or mechanical slice behind.
- One dispatch may carry several mechanical slices of the same plan whose sites do not overlap:
  the brief lists them in order, and the child commits each separately.
- A development slice short only of sites and written-out code is specified out by a `spec` child
  (`.opencode/agents/spec.md`) before it is dispatched; the main session reviews the markdown diff
  and only then sends it as `mechanical`.
- A slice that adds a `Mode`, `Input` or `Keys` variant names the frontend match arms it breaks
  and the tests that reach the new state (every window test that starts a new hero, say), and is
  tagged `design`: it crosses crates. Why: `first-scene` slice 2 tripped on both.
- A `mechanical` slice is a body of work: code to write where what it does is already decided.
  Writing it out in the plan helps Haiku but is not what makes it mechanical. A slice with a
  problem to solve is `development`, and that slice keeps its own small tail:
  the `mod` line, the docs, the regenerated `MAP.md` or shots. Never make a slice of the tail
  alone. Why: a slice costs about 15 calls before its first edit, and a tail is two or three;
  Sonnet does those in passing for less than a Haiku slice of its own.
- Count a slice's calls when writing it: about 10 of overhead (the slice, one `item.sh`, two
  `cargo check`s, `check.sh --changed`, the commit, the report), one Read per file area and one
  Edit per site. The count is not a limit: size never raises a tier, only problem solving or immersive writing
  does, and a job that needs a massive context is split. The replay of `vaults` slice 3 (15 sites
  in 7 files) took 40: 16 before its first edit, 13 of them Reads.
- A `mechanical` slice says what to scout, and the child scouts it first. Its `Scout:` line,
  under `Needs:`, holds the queries that find every site the slice touches: one
  `scripts/item.sh --range NAME... [PATH]` for the named Rust items (`Type::method` for a method,
  a PATH where a name is ambiguous), then one `rg -n PATTERN PATH` (or `ast-grep run -p`) for
  each other kind of site (struct literals, data ids, doc headings). The plan's author writes it
  from the queries run while writing the slice; the main session copies it into the brief, with
  any site an earlier departure added. The child runs them as its first calls, in one batch, and
  pairs each result with the step it belongs to. Why: the Haiku runs of `vaults` and
  `first-hour` spent 17 to 31 of their 40 calls orienting (finding sites, guessing which file a
  symbol is in); named queries make that two or three calls. Running them in the child, not
  the main session, means line numbers are never stale and the main session reads no code. The
  `slice-budget` hook (no edit by call 20, a repeated call, a 4th outside read) stops a child
  that strays from the queries.
  - A query that finds nothing, or a site not as the slice describes, is `blocked: tier` from
    the child: the plan's code is stale, so the main session fixes the plan (or re-tiers the
    slice) and sends it again.
  - Line numbers in a slice's steps ("near 1145") are hints; `Scout:` is the source of truth.
- If a slice trips out of `mechanical` on a judgement a tool could make (finding the sites,
  checking a rule held), add the tool (a script, an ast-grep rule, a query in the plan) rather
  than tagging future slices like it `development`.
- Haiku's cap is a checkpoint, not a size limit: it is there because Haiku is prone to going on
  adventures. When a `mechanical` run stops at it, review the direction of the work, then send
  it another pass, or elevate it, or make the changes yourself. A straightforward job that needs
  no massive context can run to hundreds of calls on Haiku.
- A slice trips upward, one tier at a time (a `mechanical` cap stop only if that review says
  so). The agent stops at its tier's budget, or when
  `check.sh` has failed twice, or when it meets a choice the plan does not make; it leaves its
  work uncommitted in the tree and reports `blocked: tier` with what is done and what is not.
  The main session then judges the slice for the next tier (it is not sent up blindly: a
  question the plan left open is answered in the plan first) and sends it there with the
  report, so the next agent continues and does not start again.
- A slice that trips out of `design` is too big: split it in the plan into smaller slices,
  each with its tier, and send those. The main session does not build it itself.
- When a slice trips, change its tier in the heading, so the plan records what it took. Why
  tiers at all: a cheaper model that takes 350k tokens and 120 tool calls has cost more than
  the dearer one that would have done it in a third of that.
- Dispatching a slice that has a task: `tsk dispatch T<n>` (or `tsk status T<n> started`). The
  task's assignee is its tier's pi profile (`scripts/plans.sh --board` sets `pi-deepseek`,
  `pi-sonnet` or `pi-opus`; `tsk edit T<n> --assignee <profile>` fixes one), so the dispatch
  launches that model in its own worktree. Put the brief (earlier departures, the `Scout:`
  queries) in the task's notes with `tsk edit T<n> --append-notes`, since the builder reads the
  task. `--no-dispatch` is for doing a task yourself, not for sending it. (`pi-harness`, Decisions.)

`## Relations` is what `bm_context` walks (both ways), one `- <relation> [[title]]` a line:
`part_of [[Plans]]`; `builds_on` each doc, plan and ADR in `Read first:`; `relates_to` each other plan
or ADR the plan names. A target is a note's `title` (a plan's is its file name, an ADR's its file name
without `.md`, the GDD's `gdd`); `scripts/links.sh`, run by `scripts/check.sh`, rejects a link
to a note that doesn't exist. `## Connections` names systems, not notes, and stays as it is.
`scripts/plans.sh --lint`, run by `scripts/check.sh`, checks the title, `Summary:`, `## Goal`,
`## Slices` and every slice heading.

## The rule

Every game-system plan ends with a `## Connections` section of two lists:

- **Reads**: systems this one takes as input;
- **Read by**: systems that take this one as input.

Each entry is `- <system>: <mechanism>`, the system one word from the list below. A **connection is a
mechanism, not a mention**: a function, a data field, an event or a condition through which one
system changes what another does. "Phases affect styles" is not one; "`Style.thrives` multiplies
style XP in a phase, read in `style.rs`'s training" is. A connection that only shows text (a log line,
a panel) does not count.

Each list names **at least two systems**. A connection planned but not built is marked
*(planned: <plan or slice>)* and counts; one only in the GDD is marked *(gdd)* and does not.

Plans for tools and frontends build no game system and carry `Exempt: <reason>` instead. So does a
plan that extends another system's plan (`Exempt: extends dives; …`): its mechanisms are listed in
that plan's section, so a system is judged once, whole.

`scripts/connections.sh` checks this, run by `scripts/check.sh`. A new system joins the list below
when its first plan is written.

Systems: skills, styles, discovery, techniques, spells, combat, lore, training, origins, phases, dives, legacy, health, ai, factions, situations, talking, crafting, endings, judgement, settlers, encounters, telling, vaults

## Template

```markdown
## Connections

**Reads**
- <system>: <the mechanism, with a code pointer once built>
- <system>: …

**Read by**
- <system>: …
- <system>: …
```

## Candidates

Connections the audit found worth building, none needed to pass: an origin's starting lore (origins →
lore), fletching (crafting → bow dancing), legacy weathering by phase.
