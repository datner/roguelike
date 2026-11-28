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

## Format

```markdown
---                             (frontmatter: basic-memory adds it; see CLAUDE.md, Knowledge base)
status: open                    (with open_slices: written by `scripts/plans.sh --sync`; don't edit)
---
# Plan: <title>

Summary: <one sentence: what exists once it is built>
Read first: <docs, ADRs and code a builder needs, optional>.

## Goal
## Decisions
## Slices
### <n>. <title> — open        (`— done` once committed; `— done (ADR 0022)` may name what it added)
## Out of scope
## Connections                  (or an `Exempt:` line, see the rule)
## Relations                    (last; links for basic-memory, below)
```

Other `##` sections (follow-ups, as built, open questions) go after these and before `## Relations`;
`###` is only for slices.

### A slice

A slice is a procedure the `Slice` agent follows cold, so it is written as one:

```markdown
### 3. Sleep — open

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

### Tiers

A tier is the cheapest model that can build the slice without thrashing. The plan's author
judges it when the slice is written; the main session sends the slice to that model.

| Tier | Model | A slice is this when | Stops and reports at |
| --- | --- | --- | --- |
| `mechanical` | Haiku | every step names its files and the change, and nothing is left to judge: a rename, rows of data, regenerated references, docs brought up to date | 40 tool calls |
| `development` | Sonnet | code and tests inside one crate or along a seam that exists, with every choice made in `## Decisions` | 80 tool calls |
| `design` | Opus | it makes a seam or crosses crates, turns on feel or wording, or the code may not be as the plan assumes | 120 tool calls |

- Write slices so that most are `development`. Pull a run of mechanical steps out into a slice
  of its own when it is more than a few steps; split a `design` slice that would not fit its
  budget before it is ever sent.
- A slice trips upward, one tier at a time. The agent stops at its tier's budget, or when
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
