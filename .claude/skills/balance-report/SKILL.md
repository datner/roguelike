---
name: balance-report
description: Runs the balance bench and publishes its readable report as a private artifact, with a short written reading of what stands out and what moved. Use when the owner asks for the balance report, a balance page, or how builds compare.
---

# Balance report

The bench measures; you only read. Every number on the page comes from `bench` (docs/plans/balance.md);
never type one into the page yourself.

1. **Make the page.** Run `cargo balance --full --page <scratchpad>/balance.html 2>&1` in the background
   (Bash `run_in_background: true`; it takes several minutes). It is the report run: the sweep, the dives
   at `full_seeds`, `bench/raw.json` and its statistics, then the indicator run's numbers, all filled into
   `bench/page.html` along with the committed `bench/report.json` for "What moved". Start a `Monitor` on
   its output matching `^bench: ` lines and relay each to the owner as one short line (part, percent,
   time left) while it runs. Wait for the run's exit notification; never poll or sleep.
2. **Read it.** Read the generated `bench/report.md` (the headlines: one row a build with XP to build,
   damage per turn, damage taken and flags; one row a build per dive; Off target; or `cargo balance
   --print`), and `git log --oneline -15 -- data game/src bench` for what changed lately. The
   per-scenario numbers are in `bench/report.json` and the page, not the markdown.
3. **Write the reading.** Replace the `<!--READING-->` comment in the generated page (not the template)
   with three to six short `<p>` paragraphs, plain words, no headings:
   - what stands out, from the headline flags: an outlier, a build dominated by a peer, a build that runs
     dry (in burst or not), a build far behind its peers; the per-scenario tables are the page's, so
     look there only for a scenario that flips the order;
   - what moved since the committed report, and the commit that most likely moved it;
   - the floors: which builds survive how deep, what kills them, and the Off target list against
     `bench/targets.ron` (docs/plans/floor-bot.md); a "~" level is extrapolated, say so;
   - the hazards and their causes: the floor where each build's hazard climbs, what kills it there
     (cumulative incidence), and any hazard ratio whose interval excludes 1;
   - the frontier: which builds sit on it and which lag it at their own XP (the Strength panel);
   - luck share before any "A beats B": read the Luck panel's luck share and P(deeper) matrix first,
     and call a pair a win only when its interval clears 50%; say what 200 seeds cannot tell apart
     (the min-detectable footnote), and that a build with a thin tail (mean against worst 5%) can
     still lose to one with a fatter tail on the same mean;
   - growth against the floors (the Growth panel): each build's difficulty beta and its verdict
     (out-paces, matches, falls behind, or "can't say" where the interval spans zones), and the floor
     where its absorption turns (rises to its peak or drops away, from the table under the forest
     plot). None of the three verdicts is good or bad: say which, where and how sure, never "better";
     deep floors are survivors only, so a beta driven by the last floors is weak;
   - one sentence on what the bench cannot see (dolls never hit back; policies are simple priority
     lists; the floor bot never retreats, rests or equips), when it bears on a conclusion.
   Name builds and numbers exactly as the report has them. Say "likely" when tying a move to a commit
   you did not verify. Judging whether a number is a problem is the owner's call; say what it is.
4. **Publish** the generated file with the Artifact tool (`icon: "chart"`). Publishing again later
   from the same scratchpad path updates the same page.
5. Reply with the link and the reading's first sentence. Do not commit the page; `bench/report.md`
   and `bench/report.json` are committed only with a change that moved them.
