---
name: add-brief
description: Write or update a live brief in docs/briefs/, the facts one session hands to the next on the same plan (path:line:col, what was turned down, what misled). Use on /add-brief, when asked for a brief or handover, or before ending a session that worked from one. Not for decisions (the plan or an ADR) or for how to work here (docs/memory/).
---

# Add a brief

A brief saves the next session the lookups this one made. Its schema is `docs/schemas/brief.md`; `docs/briefs/dive-risk.md` is the example.

The user's request, if there is one, is the focus: what the next session must be able to live on. It decides what goes in, and outranks what the session spent most of its time on. If it names something this session never found out, look that up, or write it as `[open]`. With no request, cover the plan this session worked on; if there were several unrelated ones, take the last and say so in the report.

## Steps

1. **Find the brief to update.** Look for one that links the plan: `rg -l '\[\[PLAN\]\]' docs/briefs`. If there is one, update it; never write a second for the same plan. If it is an older `type: note`, convert it to the schema.
2. **Gather from the session, not from new reading.** Keep what you had to look up and would need again: where a thing is, the rule or formula there, who reads it, what the owner turned down and why, what misled you. Leave out what the plan, the GDD or `CLAUDE.md` already says, and the story of the session.
3. **Check it.** Get the positions of Rust symbols in one `codemode` call to `rust_lsp_workspace_symbols` (each hit has `path`, `line`, `col`). A claim that you did not read yourself is marked "Scout". When updating, correct or delete a line that is no longer true; don't add a second one beside it.
4. **Write it**, `docs/briefs/NAME.md`, named for the plan or the topic its plans share:
   - frontmatter: `title`, `type: brief`, `permalink: roguelike/briefs/NAME`, `updated: YYYY-MM-DD`, `commit: "HASH"` (`git rev-parse --short HEAD`, in quotes);
   - a summary of two to four sentences;
   - one line per fact, grouped under `##` headings by subject: `- [find] What is true. path:line:col`. Also `[rejected]`, `[gotcha]` and `[open]`. No line wraps or ends in `)`;
   - `## Relations`, with `- relates_to [[PLAN]]` for each plan.
5. **Point the plan at it.** Add the brief's path to the plan's `Read first:` line and `- relates_to [[NAME]]` to its Relations, if they are missing.
6. **Run** `project_check` with `steps: ["docs"]`, then commit the brief and the plan (`docs: brief NAME`).

Report the path, how many lines were added, corrected and removed, and anything in the focus you could not answer.
