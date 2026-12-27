/**
 * After a builder compacts, sends it back to its brief: the slice skill's rule
 * to reread it may not survive the summary, and a builder that forgets it
 * searches for everything a second time.
 *
 * Only builders (RL_TASK set by the rl-* profile, as in guards.ts).
 */
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";

export default function builderBriefExtension(pi: ExtensionAPI) {
  const task = /^\d+$/.exec(process.env.RL_TASK ?? "")?.[0];
  if (!task) return;

  pi.on("session_compact", async () => {
    // "steer" reaches a run in progress before its next model call; triggerTurn
    // covers a manual /compact while idle.
    pi.sendMessage(
      {
        customType: "builder-brief",
        content:
          `You were compacted on T${task}. Before any search: read your plan's brief ` +
          "(the docs/briefs/ file on its `Read first:` line, `scripts/plans.sh NAME`), " +
          "then .pi/skills/slice/SKILL.md if you no longer have its text, then `tsk brief`. " +
          "Look up only what the brief does not say.",
        display: true,
      },
      { deliverAs: "steer", triggerTurn: true },
    );
  });
}
