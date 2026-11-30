---
title: plan-observations
type: note
permalink: roguelike/plans/plan-observations
status: open
open_slices: 4
---

# Plan: plan-observations — a plan's decisions answer a search on their own

Summary: Every plan's `## Decisions` is basic-memory observation lines (`- [decision] …`, `- [why] …`), one unwrapped line each, so `bm_search` with `items: ["observation"]` returns a plan's decision as the answer, as it already does for ADRs, the GDD, the bible and the glossary; `plans.sh --lint` and the wrapped-observation check keep it so.
Read first: `.claude/skills/knowledge-base/SKILL.md` (Searching), `docs/decisions/README.md` (the paragraph under Template on observation lines), `docs/plans/README.md` (Format).

## Goal

ADRs, the GDD, the bible and the glossary are observation lines (commits 9c8e02e, c5887a9); plans are not, so a "why does X work so" whose answer lives only in a plan (most of the built game's detail: log classes, salvage costs, dive rules) comes back as nothing or as a near-miss GDD rule. A baseline of three such questions (log classes, what a dive keeps, crafting over properties) returned no plan line in the top five.

## Decisions

- [decision] **Only `## Decisions` becomes observations.** Goal, slices, `As built:` notes, Out of scope and Connections stay prose.
- [why] Only Decisions holds what was chosen and why; slices are procedures and history, and as observations they would crowd every search with steps.
- [decision] **Every plan, done ones included.** All 48 plans with a `## Decisions` section are converted; `gui` has none (its `Ground rules` restate the invariants) and stays as it is.
- [why] Done plans are converted because they hold most of the built game's reasons; the log-colour classes, for one, are written nowhere else.
- [decision] **A plan's decision is what was planned.** No `@effective` dates: a search hit from `plans/` is read as the plan's intent, and its slices' `As built:` notes and any later ADR win over it. The knowledge-base skill says so.
- [why] A plan has no supersede chain to date its lines from, and dating 575 lines by hand is not worth what it buys.
- [decision] **Categories: `[decision]` and `[why]`, as ADRs.** A search narrows to plans with `path: "plans"`; no plan-only category.
- [decision] **One line per top-level bullet or paragraph.** `scripts/observe-decisions.sh` (one-off, deleted by slice 1) joins each wrapped top-level bullet, numbered item or paragraph into one `- [decision] …` line, keeps nested lists under it, and moves a table or code block to column 0 after a blank line. A lead paragraph (only a bold name, or ending in `:`) stays plain text: it introduces the lines under it and states nothing alone.
- [why] A script does the join because rewriting ~3000 lines by hand (or by a Haiku `Edit` whose `old_string` is a whole section) loses or alters text; the prototype run kept every plan's text identical apart from whitespace and the prefix.
- [decision] **`Why:` sentences become `[why]` lines by hand.** 45 `[decision]` lines carry a `Why:` (or `Why?`); each slice 2–5 moves them for its plans: the reason goes onto a `- [why]` line directly under its decision, from `Why:` to the end of the line, except a later sentence that states what is done (a choice, not a reason), which stays in the decision. Drop the word `Why:`; start the `[why]` by naming what it justifies, from the decision's bold name or subject, since a hit is read without its note (`- [why] Salvage gives the same every time: an XP or a roll would …`); keep the reason's own words otherwise. Two `Why:` in one line give two `[why]` lines, in order.
- [decision] **No line ends in `)`.** basic-memory reads a trailing parenthetical as a context field. The script prints each such line; slice 1 rewords it so the parenthetical sits inside the sentence or ends with `.` after it.
- [decision] **The checks cover plans.** `scripts/check.sh` step `decisions` drops its `--glob '!plans/**'`, and `plans.sh --lint` rejects a top-level `- ` bullet or numbered item in `## Decisions` that is not a `- [category] …` line (outside code fences).
- [why] The checks guard new plans too, so a plan written after this one stays searchable without anyone remembering the rule.

## Slices

### 1. Decisions as observation lines in every plan — done (mechanical)

1. Run `scripts/observe-decisions.sh $(fd -e md . docs/plans -E README.md)`. It rewrites the files and prints `path:line` for each observation line that ends in `)` (the prototype printed two: `fights.md` and `telling.md`). For each, Read that line and Edit it so it ends in `.`, with the parenthetical inside the sentence (`… the rune (ADR 0016)` → `… the rune, per ADR 0016.`).
2. `git rm -q scripts/observe-decisions.sh`.
3. In `scripts/check.sh` (the `wrapped=$(rg …` line in step `decisions`), delete ` --glob '!plans/**'`.
4. In `scripts/plans.sh`, `lacks()`: its `local` line becomes `local plan=$1 line in_slices=0 in_decisions=0 fence=0 n=0 undone=""`, and the `case`'s two arms `'## Slices') in_slices=1 ;;` and `'## '*) unfinished; in_slices=0 ;;` become (tested on the converted plans: no output; on today's: 535 lines):
   ```bash
       '## Decisions') in_decisions=1 ;;
       '```'*) fence=$((!fence)) ;;
       '- '* | [0-9]*'. '*)
         ((in_decisions && !fence)) && [[ ! $line =~ ^-\ \[[a-z-]+\]\ [^[:space:]] ]] &&
           echo "$plan: a decision is not one '- [decision] …' line: '${line:0:60}'"
         ;;
       '## Slices') in_slices=1 in_decisions=0 fence=0 ;;
       '## '*) unfinished; in_slices=0 in_decisions=0 fence=0 ;;
   ```
5. Add `scripts/fixtures/plans/pass-decisions.md`: `pass-minimal.md` with, between `## Goal`'s `Nothing.` and `## Slices`, a `## Decisions` section holding `**Lead.**`, a blank line, `- [decision] **One.** A line.`, `- [why] One because.`, then a fenced block whose body is `- not a decision`. Add `scripts/fixtures/plans/fail-decision-bullet.md`: `pass-minimal.md` with a `## Decisions` section holding `- **One.** A plain bullet.`.
6. In `docs/plans/README.md`, Format block: change the line `## Decisions` to `## Decisions                  (observation lines, below)`. After the paragraph ending ``###` is only for slices.``, add a paragraph:
   `Decisions are basic-memory observations, as an ADR's are (docs/decisions/README.md): each is one unwrapped `- [decision] **Name.** …` line, its reason a `- [why] …` line right under it that names what it justifies. A lead paragraph (a bold name alone, or ending in `:`) may introduce a run of them; a table or code block sits at column 0 after a blank line; nested bullets may follow a line. No line ends in `)`. `scripts/plans.sh --lint` rejects a plain bullet in Decisions and `scripts/check.sh` a wrapped line.`
7. In `.claude/skills/knowledge-base/SKILL.md`, Searching, first bullet: after `the glossary `[term]`;` insert `plans `[decision]`/`[why]` (a plan's intent: its slices' `As built:` notes and later ADRs win over it);` and add `plans` to the `path` examples: `(`decisions`, `memory`, `plans`, `gdd.md`)`.
8. Mark this slice done, run `scripts/check.sh docs`, commit (`docs: plans' decisions as basic-memory observations; lint and wrapped check cover plans`), staging the plan files, the two fixtures, `scripts/check.sh`, `scripts/plans.sh`, the README, the skill and the removed script.

Done when: `scripts/plans.sh --lint` and `scripts/plans.sh --lint --test` print nothing; `scripts/check.sh docs` passes; `rg -c '^- \[decision\]' docs/plans` sums to at least 575.

### 2. `[why]` lines: telling, slice-guards, look — open (mechanical)

Apply the `Why:` decision above to `docs/plans/telling.md`, `slice-guards.md`, `look.md` (12 lines). Sites: `rg -n '^- \[decision\] .*\bWhy[:?]' <files>`.

Done when: that `rg` prints nothing; `scripts/check.sh docs` passes.

### 3. `[why]` lines: self-explaining, first-hour, vaults — open (mechanical)

Apply the `Why:` decision above to `docs/plans/self-explaining.md`, `first-hour.md`, `vaults.md` (11 lines). Sites: `rg -n '^- \[decision\] .*\bWhy[:?]' <files>`.

Done when: that `rg` prints nothing; `scripts/check.sh docs` passes.

### 4. `[why]` lines: balance-stats, sound, salvage, epitaph-fixes — open (mechanical)

Apply the `Why:` decision above to `docs/plans/balance-stats.md`, `sound.md`, `salvage.md`, `epitaph-fixes.md` (11 lines). Sites: `rg -n '^- \[decision\] .*\bWhy[:?]' <files>`.

Done when: that `rg` prints nothing; `scripts/check.sh docs` passes.

### 5. `[why]` lines: ranged, setting, openings, turn-feel, motion, modular-resolution, log-scroll — open (mechanical)

Apply the `Why:` decision above to `docs/plans/ranged.md`, `setting.md`, `openings.md`, `turn-feel.md`, `motion.md`, `modular-resolution.md`, `log-scroll.md` (11 lines). Sites: `rg -n '^- \[decision\] .*\bWhy[:?]' <files>`.

Done when: that `rg` prints nothing; `scripts/check.sh docs` passes.

## Out of scope

Dating plan decisions with `@effective`; observations from slices, Goal or Out of scope; a `docs/schemas/` schema for plans; rewording decisions beyond the `Why:` split and the trailing `)`.

## Connections

Exempt: a docs and tooling change; no game system reads or writes anything here.

## Relations

- part_of [[Plans]]
- builds_on [[Decisions]]
- relates_to [[knowledge-graph]]
- relates_to [[self-explaining]]
