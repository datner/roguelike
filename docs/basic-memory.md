---
title: Basic Memory features
type: reference
permalink: roguelike/basic-memory
---

# Basic Memory features

What Basic Memory 1.0 offers, read from `https://docs.basicmemory.com/llms-full.txt` (970 KB) and its `skills/` on GitHub on 2026-11-30, triaged for this repo so nobody reads those again. Re-read only a page named here, as `https://docs.basicmemory.com/<path>.md`.

## Observations

- [rule] Mine Basic Memory's skills for their procedures; never install them. Each is 1.5–2.5k tokens of generic, project-agnostic walkthrough that loads on any matching request; the procedure, rewritten for this repo as a script or a few lines in the knowledge-base skill, costs nothing until used.
- [rule] A check that an upstream skill does by having the agent read every note becomes a script in `scripts/check.sh` here; the agent only judges what the script flags.
- [in-use] Observations with categories, `@effective` ranges, typed relations, `bm_search` items/categories/filters/compact, `bm_read` section, `bm_edit` commands, one `adr` schema, `bm doctor`.
- [gap] Note types: 71 notes are `type: note` (plans, GDD, bible, glossary) and memory notes carry Claude auto-memory types (`feedback`, `user`, `project`), so `note_types` filters and `bm_schema validate`/`diff` cannot address them.
- [gap] Notes with no `## Relations`: ADR 0035, `telling/samples`, `telling/proof`, `words`.
- [gap] No measure of whether a search answers a question; plan-observations used an ad-hoc three-question baseline.
- [idea] From memory-schema: a schema per type (plan, memory, glossary), validated in `check.sh`, and `bm_schema diff` when a format changes.
- [idea] From memory-curate and memory-defrag: an audit script listing orphans, unresolved relations and near-duplicate titles; a plan `[decision]` contradicted by a later ADR gets dated, not deleted; recency is not evidence.
- [idea] `locked: true` on script-owned notes such as `MAP.md`: refuses `bm_write`/`bm_edit`, while scripts writing the file directly still work.
- [skip] `bm hook` (SessionStart brief, PreCompact capture) and memory-continue/capture/tasks: plans and the SessionStart checklist already carry state, and the brief costs tokens every session.
- [skip] Wiki `index.md`/`log.md` (`bm wiki rebuild`) and OKF export: `MAP.md` already indexes the project.
- [skip] Cloud, agents, live notes/Comark, comments, documents import, Pocketbook, memory-onboarding/quest/literary-analysis/research/ingest/reflect: cloud-only or no use for a single-owner code repo.

## Relations

- part_of [[Memory]]
- relates_to [[knowledge-graph]]
- relates_to [[plan-observations]]