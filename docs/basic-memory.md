---
title: Basic Memory features
type: reference
permalink: roguelike/basic-memory
---

# Basic Memory features

What Basic Memory 1.0 offers, read from `https://docs.basicmemory.com/llms-full.txt` (970 KB) and its `skills/` on GitHub on 2026-11-30, triaged for this repo so nobody reads those again. Re-read only a page named here, as `https://docs.basicmemory.com/<path>.md`.

## Observations

- [checked] Risk, MAP's `[module]` lines pushing "why" hits out of the top five: kb-eval why 10/10 after slice 2 and in the closing run (baseline 10/10), so it did not show.
- [checked] Risk, a done plan's `[decision]` outranking the ADR that replaced it: no why question missed (10/10), and a replaced decision carries `@effective[from,to)`; the eval holds no question aimed at one, so this is a check of the why-score, not a proof.
- [gap] Risk, "where" questions still missing: 7/10 at the closing run (14/20 baseline to 17/20, misses: save version, free blow when stepping out of reach, health reduced by damage; `min_similarity` 0.7 fixes only the third). Follow-up: a `Built in:` paths line on each done slice.
- [checked] Risk, the whole score below half: 17/20 (floor 17), so `kb-first.sh` enforcing a search does help and stays as is. The watcher indexes plain edits (slice 5) and the plan schema enforces `status` (slice 3), so neither needs a guard.
- [rule] Mine Basic Memory's skills for their procedures; never install them. Each is 1.5–2.5k tokens of generic, project-agnostic walkthrough that loads on any matching request; the procedure, rewritten for this repo as a script or a few lines in the knowledge-base skill, costs nothing until used.
- [rule] A check that an upstream skill does by having the agent read every note becomes a script in `scripts/check.sh` here; the agent only judges what the script flags.
- [in-use] Observations with categories, `@effective` ranges, typed relations, `bm_search` items/categories/filters/compact, `bm_read` section, `bm_edit` commands, one `adr` schema, `bm doctor`.
- [in-use] Note types: `type: plan` and `type: memory` with schemas in `docs/schemas/`, validated in `check.sh` step `decisions`; the GDD, bible, glossary stay `note`.
- [in-use] Every note has a `## Relations` section, enforced by `scripts/links.sh` (except the generated `telling/samples` and `telling/proof`).
- [in-use] `scripts/kb-eval.sh` measures whether a search answers a question: 20 questions in `scripts/kb-eval.tsv`, step `kb-eval` of `full`; `KB_MIN_SIM` and `KB_PAGE_SIZE` tune it.
- [in-use] From memory-schema: a schema per type (plan, memory), validated in `check.sh`; `bm_schema diff` when a format changes.
- [idea] From memory-curate and memory-defrag: an audit script listing orphans, unresolved relations and near-duplicate titles; a plan `[decision]` contradicted by a later ADR gets dated, not deleted; recency is not evidence.
- [in-use] `locked: true` on script-owned notes such as `MAP.md`: refuses `bm_write`/`bm_edit`, while scripts writing the file directly still work.
- [skip] `bm hook` (SessionStart brief, PreCompact capture) and memory-continue/capture/tasks: plans and the SessionStart checklist already carry state, and the brief costs tokens every session.
- [skip] Wiki `index.md`/`log.md` (`bm wiki rebuild`) and OKF export: `MAP.md` already indexes the project.
- [skip] Cloud, agents, live notes/Comark, comments, documents import, Pocketbook, memory-onboarding/quest/literary-analysis/research/ingest/reflect: cloud-only or no use for a single-owner code repo.

## Relations

- part_of [[Memory]]
- relates_to [[knowledge-graph]]
- relates_to [[plan-observations]]