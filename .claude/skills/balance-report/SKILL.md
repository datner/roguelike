---
name: balance-report
description: Runs the balance bench and publishes its readable report as a private artifact, with a short written reading of what stands out and what moved. Use when the owner asks for the balance report, a balance page, or how builds compare.
---

# Balance report

The bench measures; you only read. Every number on the page comes from `bench` (docs/plans/balance.md); never type one in.

1. **Make the page:** `cargo balance --full --page <scratchpad>/balance.html 2>&1` in the background (several minutes). Relay its `^bench: ` lines as one short line each; wait for its exit, never poll.
2. **Read it:** `bench/report.md` (headlines, Off target; or `cargo balance --print`) and `git log --oneline -15 -- data game/src bench`. Per-scenario numbers are in `bench/report.json` and the page.
3. **Write the reading:** replace the `<!--READING-->` comment in the generated page with three to six short `<p>` paragraphs, plain words, no headings:
   - what stands out in the headline flags (an outlier, a dominated build, one that runs dry, one far behind its peers);
   - what moved since the committed report, and the commit likely behind it;
   - the floors: who survives how deep, what kills them, the Off target list against `bench/targets.ron` ("~" levels are extrapolated);
   - the hazards: where each build's hazard climbs and what kills it there; any hazard ratio whose interval excludes 1;
   - the frontier: which builds sit on it and which lag it at their own XP;
   - luck before any "A beats B": read the Luck panel's luck share and P(deeper) first, call a pair a win only when its interval clears 50%, say what 200 seeds cannot tell apart;
   - growth against the floors: each build's difficulty beta and verdict (out-paces, matches, falls behind, "can't say"), and where its absorption turns. None is good or bad: say which, where and how sure; deep floors are survivors only;
   - one sentence on what the bench cannot see (dolls never hit back; simple policies; the floor bot never rests) when it bears on a conclusion.
   Name builds and numbers exactly as the report has them; say "likely" for an unverified commit. Whether a number is a problem is the owner's call.
4. **Publish** the file with the Artifact tool (`icon: "chart"`); republishing from the same path updates the page.
5. Reply with the link and the reading's first sentence. Don't commit the page; `bench/report.*` is committed only with a change that moved it.
