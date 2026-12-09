---
title: Audit agent transcripts
type: memory
permalink: roguelike/memory/audit-agent-transcripts
summary: after an agent returns and the next is dispatched, audit its transcript (Explore,
  jq) and fix what it did wrong at the cause
---

# Audit agent transcripts

When a Slice (or other) agent returns, review its report, then dispatch the next job, then audit the returned agent's transcript for violations or delinquent behaviour worth correcting.

## Observations

- [rule] After an agent returns and the next one is dispatched, audit the finished agent's transcript for rule violations and delinquent behaviour.
- [rule] Audit every slice of a new model or plan, then one in three, and always a slice that tripped (a hook block twice, `blocked: tier`, a failed check it committed through, a report whose counts the parent could not match). Why: the `stock` trial (7 slices, deepseek-v4.1-flash) found a repeated cause, not seven new ones, after the third audit; the owner approved sampling on 2026-12-09.
- [why] The report says what the agent claims it did; the transcript shows how. Problems there (skipped tools, blocked-hook workarounds, whole-file reads, unverified claims) should be corrected in hooks, the Slice agent or project rules.
- [apply] Dispatch first, so the audit doesn't hold up the plan. Hand the audit to an `Explore` subagent (sonnet) that reads the JSONL with `jq`, because the transcript is too large for the main session. It checks the transcript against CLAUDE.md, the memory notes and the tool checklist, and returns findings only.
- [apply] For each finding, fix the cause (hook, agent definition, rule) or note it as a follow-up. Don't just report it.
- [rule] The audit names where each lesson went: a memory note, a plan's As built line or an ADR.
- [why] A lesson left only in a commit message or the conversation is lost to search.

## Relations

- part_of [[Memory]]
- relates_to [[Use the project tools]]
- relates_to [[Slices by tier]]
