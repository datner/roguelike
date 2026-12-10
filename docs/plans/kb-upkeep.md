---
permalink: roguelike/plans/kb-upkeep
title: kb-upkeep
type: plan
status: done
open_slices: 0
---

# Plan: kb-upkeep — the knowledge base answers "where in the code" and keeps its own shape

Summary: `docs/MAP.md`'s module lines are `[module]` observations, so a search returns a code path next to the intent; plans and memory notes carry their own `type` checked by a schema; every note has relations; and a fixed question set measures whether search answers.
Read first: `docs/basic-memory.md` (what Basic Memory offers, triaged; do not re-read its upstream docs), `.claude/skills/knowledge-base/SKILL.md`, `docs/schemas/adr.md`, `scripts/map.sh`.

## Goal

A search answers "why" from ADRs, plans, the GDD and the bible, but never "where": `docs/MAP.md` is indexed as one note of plain bullets, so a question about code returns intent and the agent then greps. 71 notes share `type: note` and memory notes carry Claude auto-memory types (`feedback`, `user`, `project`), so `note_types` filters and `bm schema validate` reach only ADRs. Four notes link nowhere. And no improvement to the knowledge base has been measured beyond a three-question baseline in plan-observations.

## Decisions

- [decision] **Mine Basic Memory's skills, never install them.** Each procedure taken from them becomes a script step or a few lines in the knowledge-base skill, per `docs/basic-memory.md`.
- [why] Mining over installing: their skills are generic walkthroughs that load on any matching request and have the agent read every note; a script costs nothing until it fails.
- [decision] **MAP lines are `[module]` observations.** `scripts/map.sh` writes `- [module] \`path\` (~N) — summary` and a `## Relations` section linking each plan and ADR the summaries name. A summary ending in `)` gets a `.` appended.
- [why] MAP lines as observations: an observation hit is one line, so `bm_search` with `categories: ["module"]` returns the file to open, and a mixed search returns a module beside the decision that explains it.
- [why] The appended `.`: basic-memory reads a trailing parenthetical as an observation's context field and drops it from the text.
- [decision] **MAP is `type: map` and `locked: true`.** The lock refuses `bm_write`/`bm_edit` on it; `map.sh` writes the file directly and is not bound by it.
- [decision] **Types only where many notes share a format.** `type: plan` (written by `scripts/plans.sh --sync`, which owns plan frontmatter) and `type: memory` (every note in `docs/memory/` but its README). The GDD, bible, glossary and roadmap stay `note`: one note each, and `path` already narrows to them.
- [decision] **A schema per type, validated in `check.sh` step `decisions`.** `docs/schemas/plan.md`: optional `decision`/`why` arrays; frontmatter `status(enum): [open, done]` and `open_slices: integer`. `docs/schemas/memory.md`: `rule(array)`, optional `why`/`apply`/`preference` arrays. Start each from `bm schema infer`, keep `strict` only if every note passes it, else `warn`.
- [decision] **Every note has a `## Relations` section.** `scripts/links.sh` fails on a note without one, except `docs/telling/samples.md` and `docs/telling/proof.md`, which `scripts/tell.sh` generates for the owner to read.
- [why] Relations required: a note with no relations is reached only by search, never by `bm_context` from what it builds on.
- [decision] **A question set measures search.** `scripts/kb-eval.tsv` holds one question per line with the path that must answer it and the search mode; `scripts/kb-eval.sh` runs each through `bm tool search`, counts a hit when that path is in the top five, prints misses and fails below the floor in the file's first line. It runs as check step `kb-eval`, only when named or in `full`, like `nudge`.
- [why] The eval runs only in `full`: each question is a search over the whole index, and it measures the knowledge base, which a code slice does not change.
- [decision] **Not built: the `bm hook` lifecycle hooks, the wiki `index.md`/`log.md`, OKF export, an LLM-judged contradiction audit.** Plans and the SessionStart checklist carry state; MAP is the index; a contradiction between a plan and a later ADR is already resolved by the ADR, per the knowledge-base skill.
- [decision] **Editing rules follow a probe, not an assumption.** The knowledge-base skill's longest section (`bm_edit` versus `Edit`, then `bm reindex`) assumes the index lags a plain file edit; slice 5 tests whether the server indexes a written and an edited file by itself, and shrinks the section if it does.
- [why] The probe first: every agent carries those rules, and they may guard against a lag that no longer exists.
- [decision] **The memory index is generated.** Each memory note carries a `summary:` in frontmatter; `scripts/memory-index.sh` writes `docs/memory/README.md`'s `## Notes` list from them, as `map.sh` writes MAP. The README stays, since CLAUDE.md imports it into every session.
- [why] The generated list: "add it to the list" is a manual sync step that a forgotten memory note silently breaks.
- [decision] **An agent audit names where each lesson went.** A memory note, a plan's `As built:` line or an ADR; a lesson left in a commit message or the conversation is lost to search. Written into the memory note on auditing agent transcripts.
- [decision] **Search tuning comes from the eval.** The closing slice tries minimum-similarity floors and page sizes against `kb-eval` and writes the best into the knowledge-base skill. A first search in this plan's design session returned unrelated memory notes at scores near the real answers' (about 1.1 against 1.2), so the default ranking alone tells an agent little.
- [decision] **`scripts/doc.sh` stays, part reading included.** `bm_read` `section` needs the exact heading; `doc.sh` matches a part by number or any words of a heading, and `scripts/plans.sh` is built on it.
- [decision] **Four risks are watched, not built against.** The closing slice judges each from the eval and records it in `docs/basic-memory.md`: MAP's ~150 `[module]` lines push "why" hits out of the top five (the why-score falls after slice 2); a done plan's `[decision]` outranks the ADR that replaced it (then date done plans' decisions by script from their commits); "where" questions still miss after slice 2 (then a `Built in:` paths line on each done slice); the whole score stays below half (then `kb-first.sh` enforces a search that does not help, and is loosened rather than tightened).
- [why] Watching over building: each fix costs a sweep over many notes, and the eval shows which of them the knowledge base actually needs.

## Slices

### 1. Question set and baseline — done (development)

1. The script runs searches through the CLI; your own lookups while writing questions go through `bm_search` and `bm_read`. Run `bm tool search --help` once and settle the script's flags for a top-5 JSON result (`--json`, `--page-size 5`, `--compact`, `--items`).
2. Write `scripts/kb-eval.tsv`: first line `# floor: N` (set in step 4), then tab-separated `question	expected path	mode`, where mode is `observation` (`--items observation`) or `note`. 20 questions: 10 "why"/"what was decided" whose answer is an ADR, plan or GDD line (include the plan-observations baseline three: log classes, what a dive keeps, crafting over properties), 10 "where in the code" whose expected path is `map.md` (MAP's path as `bm_search` returns it) and whose question names a behaviour, not a file (where ammunition is nocked, which tiles an area spell covers, where the bracket runs, where AI picks a command, where the save version lives, …). Confirm each expected answer by reading it.
3. Write `scripts/kb-eval.sh` (bash, `set -euo pipefail`, header comment as `scripts/map.sh`'s): reindex once (`bm reindex -p roguelike --search`), then per line run the search, take result paths with `jq`, count a hit when the expected path is among them, print `miss: <question> (got: <top 3>)`, then `kb-eval: H/N`; exit 1 when H is below the floor.
4. Run it; set the floor to the hits it scores now. Write the score into this slice as `As built: baseline H/20 (why H/10, where H/10)`.
5. Add step `kb-eval` to `scripts/check.sh`: in `STEPS` after `nudge`, excluded from the default run and from `--changed` the way `nudge` is, a function that runs `scripts/kb-eval.sh`; update the usage header.
6. Mark this slice done, `scripts/check.sh docs kb-eval`, commit (`docs: kb-eval question set and baseline`).

Done when: `scripts/check.sh kb-eval` passes and the baseline is written above.

As built: baseline 14/20 (why 10/10, where 4/10); floor 14. `bm tool search` flags: `--json --compact --page-size 5 --items observation|note`; paths come from `.results[].file_path`. The "where" questions use mode `note` because MAP is not yet observations (slice 2 switches them to `observation`); MAP is `MAP.md`. Four "where" questions hit now (ammunition nocked, flight of a thrown thing, auto-explore, field of view); six miss (area spell, bracket, AI, save version, free blow, damage).

### 2. MAP as module observations — done (mechanical)

1. In `scripts/map.sh`, `index_line`: the `printf` becomes `printf -- '- [module] \`%s\` (~%d) — %s\n' "$f" "$lines" "$s"`, where `s=$(summary "$f")` and, when `$s` ends in `)`, `s+=.`.
2. In the index block, the frontmatter `printf` becomes `'---\npermalink: roguelike/map\ntitle: Code map\ntype: map\nlocked: true\n---\n\n'`.
3. After the crate loop, inside the `{ … } >"$out"` block, print `\n## Relations\n\n` then one `- documents [[T]]` line per distinct target, sorted: for each `docs/plans/NAME.md` named in any summary, T is NAME; for each `ADR NNNN`, T is the ADR file name without `.md` (`fd "^NNNN-" docs/decisions`). Collect them from the index lines with `rg -o`, outside the per-file loop.
4. In the header line (`echo 'Generated by …`), change `One line per module:` to `One \`[module]\` observation per module:`.
5. In `scripts/check.sh`, the `wrapped=` line: keep `--glob '!MAP.md'` (MAP lines never wrap).
6. In `.claude/skills/knowledge-base/SKILL.md`, Searching, first bullet: after `the glossary \`[term]\`;` insert `\`MAP.md\` \`[module]\` (a source file and what it does: \`categories: ["module"]\` answers "where in the code");`.
7. In `.claude/hooks/tool-checklist.sh`, item 1's text: after `the glossary's \`[term]\` definitions` insert `, and MAP's \`[module]\` lines (where in the code)`.
8. Run `scripts/map.sh`, `scripts/check.sh docs`, `scripts/check.sh kb-eval`; write `As built: kb-eval H/20` here. Mark done, commit (`docs: MAP module lines as basic-memory observations, locked`), staging `scripts/map.sh`, `docs/MAP.md`, the skill, the hook and this plan.

As built: kb-eval 17/20 (why 10/10, where 7/10); `# floor:` raised to 17. Relations are collected from a captured `$body` before the write, not in the braces.

Done when: `rg -c '^- \[module\] ' docs/MAP.md` equals `fd -e rs . game front gui bench | wc -l`; `rg -n '\)$' docs/MAP.md` prints nothing; `scripts/check.sh docs` passes.

### 3. Plan and memory types, with schemas — done (development)

1. In `scripts/plans.sh --sync`, write `type: plan` into each plan's frontmatter beside `status`/`open_slices` (replacing `type: note`); run it.
2. Set `type: memory` on every `docs/memory/*.md` but `README.md`, with `bm_edit` `set_metadata` (one call per note).
3. Call `bm_schema` with `command: "infer"` for `note_type` `plan` and then `memory` (the MCP tool, not the CLI: scripts use the CLI, agents the tools); write `docs/schemas/plan.md` and `docs/schemas/memory.md` in `adr.md`'s shape (frontmatter, a paragraph saying what it guards and where it is checked, `## Relations`), with the fields in Decisions; plan's frontmatter rules under `settings.frontmatter`.
4. In `scripts/check.sh` step `decisions`, validate `plan` and `memory` as `adr` is (one `bm schema validate` each after the one reindex), each with its own failure line. Use `--strict` for a type only if every note passes; otherwise `warn` in its schema and no `--strict`, and say so under `As built:`.
5. In `.claude/skills/knowledge-base/SKILL.md`: Searching, add a bullet `Narrow by kind with \`note_types\`: \`["plan"]\`, \`["memory"]\`, \`["adr"]\`, \`["map"]\`.`; Writing, the memory bullet gains `with \`note_type: "memory"\``.
6. `scripts/check.sh docs`, `scripts/check.sh kb-eval`; mark done, commit (`docs: plan and memory note types with schemas`).

Done when: `rg --files-without-match '^type: (plan|memory|adr|map|schema|index|reference)$' docs -g '*.md'` lists only the GDD, bible, glossary, roadmap, words, telling, plans/README, modularity, research, events and README-type notes; `scripts/check.sh docs` passes.

As built: the plan schema is strict (all 54 plans pass; every field is optional); the memory schema is `warn`, since two notes (the ones whose `bm schema validate` rows warn) lack a `[rule]` line, and check.sh fails it only on an error. `docs/modularity.md`, `research.md`, `events.md` and `plans/README.md` also stay `note`.

### 4. Every note has relations — done (development)

1. In `scripts/links.sh`, fail on a note under `docs/` with no `^## Relations` line, except `docs/telling/samples.md` and `docs/telling/proof.md`; message names the file and `docs/plans/README.md` (the Relations paragraph).
2. Add `## Relations` to `docs/decisions/0035-told-text-is-built-from-facts.md` (`relates_to` the telling plan and the ADRs it names) and `docs/words.md` (`part_of` or `relates_to` the notes that use it; read its first lines to decide). Link only notes that exist.
3. `scripts/check.sh docs`; mark done, commit (`docs: every note carries relations; links.sh enforces it`).

Done when: `rg --files-without-match '^## Relations' docs -g '*.md'` prints only the two telling files; `scripts/check.sh docs` passes.

### 5. The index follows plain edits — done (development)

1. Probe: `Write` `docs/kb-probe.md` holding a `# kb probe` heading and the line `zqxprobe7731`; run `bm status --project roguelike --wait` (no `bm reindex`); `bm_search` `zqxprobe7731` with `mode: "text"`. Then `Edit` the token to `zqxprobe7732`, wait again, search for the new token. Delete the file (`bm_delete`) and confirm it is gone from search. Write the three outcomes here as `As built:`.
2. If both the new file and the edit were found without a reindex: rewrite `.claude/skills/knowledge-base/SKILL.md`'s `## Changing a note` to at most five bullets: change docs with `Edit`/`Write` like any file; `bm_edit` when you know the place but have not read the file (its commands as now, one line); never `bm_edit` what a script owns; `expected_checksum` only when someone else may be editing. Drop the `bm reindex` bullet and the "index lags" reasoning. Keep the `bm reindex` in `scripts/check.sh`: a check should not depend on the watcher's timing.
3. If either was missed: keep the section, and replace its `bm reindex` advice with whatever the probe shows works (`bm status --wait`, or the reindex), with the probe's result as the why.
4. In a memory note on auditing agent transcripts, read its `## Observations` with `bm_read` `section`, then with `bm_edit` `replace_section` on it add, after its last line, `- [rule] The audit names where each lesson went: a memory note, a plan's As built line or an ADR.` and `- [why] A lesson left only in a commit message or the conversation is lost to search.`
5. `scripts/check.sh docs`; mark done, commit (`docs: knowledge-base editing rules follow the index watcher probe`).

As built: (1) a new plain file was found by `bm_search` text after `bm status --wait`, no reindex (the watcher also wrote frontmatter into it); (2) the `Edit` of its token was found the same way, the old token no longer matched the file; (3) after `bm_delete` the file no longer appeared in search. So step 2 applied: `## Changing a note` is now five bullets and an intro, without the `bm reindex` advice; check.sh keeps its reindex. Also checked: the plan schema's `status(enum): [open, done]` is enforced. With one plan's `status:` set to `bogus`, `bm schema validate plan --strict --project roguelike` failed (53/54 valid, exit 1; the flag is `--project`, not `-p`); the plan was restored and its `git diff` is empty.

Done when: the probe's outcomes are written above; `rg -c 'kb-probe' docs -g '!plans/kb-upkeep.md'` prints nothing; `scripts/check.sh docs` passes.

### 6. Generated memory index — done (development)

1. Give each memory note (every `docs/memory/*.md` but `README.md`) a frontmatter `summary:` holding its line's text after ` — ` in `docs/memory/README.md`'s `## Notes`, with `bm_edit` `set_metadata`.
2. In `docs/schemas/memory.md` (slice 3), add `summary: string` under `settings.frontmatter`.
3. Write `scripts/memory-index.sh` (header comment as `scripts/map.sh`'s): rewrite only the list under `## Notes` in `docs/memory/README.md` as `- [[title]] — summary`, one line per memory note, sorted by title; everything else in the file untouched.
4. Add step `memory-index` to `scripts/check.sh` beside `map`, behaving as `map` does: a stale list is rewritten and reported, to be committed with the change.
5. In `.claude/skills/knowledge-base/SKILL.md`, Writing, the memory bullet: replace `Add it to the list in \`docs/memory/README.md\`.` with `Give it a \`summary:\` in frontmatter; \`scripts/check.sh\` writes the README list from it.`
6. `scripts/check.sh docs`; mark done, commit (`docs: memory index generated from notes' summaries`).

Done when: `scripts/memory-index.sh` on a clean tree leaves `git status` clean; `scripts/check.sh docs` passes.

### 7. Measure, tune and close — done (development)

1. Run `scripts/check.sh full`; write `As built: kb-eval H/20 (why H/10, where H/10)` here, against slice 1's baseline and slice 2's.
2. Add a `KB_MIN_SIM` environment variable to `scripts/kb-eval.sh`, passed as the search's minimum similarity when set (`bm tool search --help` names the flag). Run the eval with no floor, 0.3, 0.5 and 0.7, and with `--page-size` 3 and 5. Write the table here; put the best pair into `.claude/skills/knowledge-base/SKILL.md`, Searching, as one bullet with the score that justifies it.
3. Judge the four watched risks (Decisions, the last lines) from the eval's output, and write each outcome into `docs/basic-memory.md` with `bm_edit`: a risk that showed becomes a `[gap]` line naming the follow-up; one that did not becomes a `[checked]` line with the numbers.
4. If the score rose, raise the floor in `scripts/kb-eval.tsv` to it.
5. In `docs/basic-memory.md`, `## Observations`: each `[gap]` and `[idea]` line this plan closed becomes `[in-use]`, with `bm_edit` `find_replace`.
6. Mark done, commit (`docs: kb-upkeep done`).

Done when: `scripts/check.sh full` passes; `docs/basic-memory.md` has a line for each of the four watched risks.

As built: kb-eval 17/20 (why 10/10, where 7/10) against slice 1's 14/20 (why 10/10, where 4/10); `full` passed. Grid (hits of 20; `KB_MIN_SIM` x `KB_PAGE_SIZE`):

| min similarity | page size 5 | page size 3 |
| --- | --- | --- |
| none | 17 | 17 |
| 0.3 | 17 | 17 |
| 0.5 | 17 | 17 |
| 0.7 | 18 | 17 |

The best pair (0.7, 5) gained "health reduced by damage" only, so it went into the skill as an optional bullet. The floor stays 17: `check.sh` runs the defaults, which still score 17. Risks: MAP and done-plan decisions did not push why hits out (checked), where questions still miss (gap: a `Built in:` line per done slice), the whole score is above half (checked).

## Out of scope

The `bm hook` lifecycle hooks, `bm wiki rebuild`, OKF export, Basic Memory Cloud and its agents. Splitting MAP into one note per module. Rewriting the knowledge-base skill beyond the lines named. Types or schemas for the GDD, bible or glossary.

## Connections

Exempt: agent tooling; builds no game system.

## Relations

- part_of [[Plans]]
- builds_on [[Basic Memory features]]
- builds_on [[knowledge-graph]]
- builds_on [[plan-observations]]
