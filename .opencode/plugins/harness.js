// Runs the hooks of .claude/settings.json inside OpenCode, so each rule has one
// copy. Calls are rewritten into Claude Code's hook input; exit 2 refuses.
import { spawnSync } from "node:child_process"
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { fileURLToPath } from "node:url"

const root = fileURLToPath(new URL("../..", import.meta.url)).replace(/\/$/, "")
const state = join(root, ".claude/state")
const names = { shell: "Bash", read: "Read", edit: "Edit", write: "Write", patch: "Edit" }
// slice-budget.sh reads the tier from the model named in a Claude transcript.
const tiers = { mechanical: "haiku", development: "sonnet", design: "opus" }

// A slice's brief carries its own `Tier:` line: delegate_task picks no agent.
export const briefTier = (messages) => {
  const brief = messages.find((m) => (m.type ?? m.role) === "user")
  const line = JSON.stringify(brief ?? "").match(/(?:^|\\n|")Tier: (mechanical|development|design)\b/)
  return line ? tiers[line[1]] : undefined
}

const claudeName = (tool) => names[tool] ?? tool

// One input per touched file: a patch names several.
const claudeInputs = ({ tool, input = {} }) => {
  if (tool === "shell") return [{ command: input.command }]
  const paths = tool === "patch"
    ? [...String(input.patchText).matchAll(/^\*\*\* (?:Add|Update) File: (.+)$/gm)].map((m) => m[1])
    : [input.path]
  return paths.map((path) => (path ? { ...input, file_path: resolve(root, path) } : input))
}

const transcript = (tier) => {
  const file = join(tmpdir(), `opencode-tier-${tier}.jsonl`)
  writeFileSync(file, JSON.stringify({ type: "assistant", message: { model: tier } }) + "\n")
  return file
}

const hookInput = (phase, event, tool, toolInput) =>
  JSON.stringify({
    hook_event_name: phase,
    session_id: event.sessionID,
    tool_name: tool,
    tool_input: toolInput,
    ...(event.tier && {
      agent_id: event.sessionID,
      agent_type: "Slice",
      agent_transcript_path: transcript(event.tier),
    }),
  })

// A call that returned no result (`opencode-pty request timed out`) is not a
// repeat when retried. This lives in the plugin, not in settings.json, because
// Claude Code's PostToolUseFailure also fires for a command that exits non-zero,
// and there a repeat of a red command must stay refused. Only the repeat guard
// has anything to forget.
export const forgetCall = (event) => {
  const tool = claudeName(event.tool)
  if (!event.tier || (tool !== "Bash" && tool !== "Read")) return
  for (const toolInput of claudeInputs(event)) {
    spawnSync("bash", [join(root, ".claude/hooks/slice-budget.sh")], {
      cwd: root,
      input: hookInput("ToolNoResult", event, tool, toolInput),
      encoding: "utf8",
      timeout: 5000,
      env: { ...process.env, CLAUDE_PROJECT_DIR: root, HARNESS: "opencode" },
    })
  }
}

// Returns the hooks' added context; throws on the first refusal.
export const runHooks = (phase, event) => {
  const { hooks } = JSON.parse(readFileSync(join(root, ".claude/settings.json"), "utf8"))
  const tool = claudeName(event.tool)
  const context = []
  for (const toolInput of claudeInputs(event)) {
    const stdin = hookInput(phase, event, tool, toolInput)
    for (const group of hooks[phase] ?? []) {
      if (group.matcher && !new RegExp(`^(?:${group.matcher})$`).test(tool)) continue
      for (const { command, timeout = 60 } of group.hooks) {
        const run = spawnSync("bash", ["-c", command], {
          cwd: root,
          input: stdin,
          encoding: "utf8",
          timeout: timeout * 1000,
          env: { ...process.env, CLAUDE_PROJECT_DIR: root, HARNESS: "opencode" },
        })
        if (run.status === 2) {
          mkdirSync(state, { recursive: true })
          appendFileSync(
            join(state, "opencode-blocks.jsonl"),
            // `hook` names the refusing script so scripts/friction.sh can tabulate it as for Claude.
            JSON.stringify({
              time: new Date().toISOString(),
              session: event.sessionID,
              tool,
              hook: command.match(/hooks\/([a-z0-9-]+)\.sh/)?.[1],
              message: run.stderr.trim(),
            }) + "\n",
          )
          throw new Error(run.stderr.trim())
        }
        try {
          const added = JSON.parse(run.stdout).hookSpecificOutput?.additionalContext
          if (added) context.push(added)
        } catch {}
      }
    }
  }
  return context
}

// The dev shell, as direnv-env.sh gives Claude: a GUI frontend starts OpenCode
// without it. A checkout nobody ran `direnv allow` in gets nothing.
export const devShell = () => {
  const run = spawnSync("direnv", ["export", "json"], { cwd: root, encoding: "utf8", timeout: 300_000 })
  if (run.status !== 0 || !run.stdout.trim()) return {}
  return Object.fromEntries(Object.entries(JSON.parse(run.stdout)).filter(([, value]) => value !== null))
}

export default {
  id: "roguelike.harness",
  async setup(ctx) {
    await ctx.shell.hook("create.before", (event) => {
      // The flag keeps /etc/zshenv from replacing the dev shell's PATH.
      Object.assign(event.env, devShell(), { __NIX_DARWIN_SET_ENVIRONMENT_DONE: "1" })
    })
    // Context from a PreToolUse hook has nowhere to go until the call returns.
    const pending = new Map()
    const sessions = new Map()
    const tierOf = async (sessionID) => {
      if (!sessions.has(sessionID)) sessions.set(sessionID, briefTier(await ctx.session.context({ sessionID })))
      return sessions.get(sessionID)
    }
    // Calls that began and have not settled. A session issues its next call only
    // after the last returned, so an identical call arriving while the first is
    // still listed means the first ended with no result and no `execute.after`.
    const open = new Map()
    await ctx.tool.hook("execute.before", async (event) => {
      event.tier = await tierOf(event.sessionID)
      const same = JSON.stringify([event.sessionID, event.tool, event.input])
      for (const [id, call] of open) {
        if (call.same !== same) continue
        open.delete(id)
        pending.delete(id)
        forgetCall(call.event)
      }
      pending.set(event.id, runHooks("PreToolUse", event))
      open.set(event.id, { same, event })
    })
    await ctx.tool.hook("execute.after", async (event) => {
      const before = pending.get(event.id) ?? []
      pending.delete(event.id)
      const call = open.get(event.id)
      open.delete(event.id)
      if (event.status !== "completed") {
        if (call) forgetCall(call.event)
        return
      }
      const added = [...before, ...runHooks("PostToolUse", { ...event, tier: await tierOf(event.sessionID) })]
      if (!added.length) return
      const { content } = event.result
      const text = added.join("\n")
      event.result = {
        ...event.result,
        content: Array.isArray(content) ? [...content, { type: "text", text }] : `${content}\n${text}`,
      }
    })
  },
}
