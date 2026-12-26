// Pi owns the agent loop. Only the desktop can authorize a local operation,
// execute it, or approve a WebKit capture. Serialize the RPC dialogs even
// when a model asks Pi for several read operations in the same response.
import { readFileSync } from "node:fs"
import { join } from "node:path"

export default function trellisTools(pi) {
  const declarations = readFileSync(join(process.env.PI_CODING_AGENT_DIR, "tools.jsonl"), "utf8")
  let pending = Promise.resolve()
  // One Pi process per user prompt. Wait for all sibling calls before
  // switching to a final answer, including calls rejected by Pi itself.
  const limit = Number(process.env.TRELLIS_TOOL_ROUNDS) || 8
  let rounds = 0
  let stopTools = false
  let final = false
  pi.on("turn_end", ({ toolResults }) => {
    if (!toolResults.length) return
    if (final) return { continue: false }
    if (++rounds >= limit || stopTools) {
      final = true
      pi.setActiveTools([])
    }
  })
  for (const line of declarations.split("\n")) {
    if (!line.startsWith("{")) continue
    const tool = JSON.parse(line)
    pi.registerTool({
      ...tool,
      label: tool.name,
      execute(_id, args, signal, _update, ctx) {
        const run = async () => {
          if (signal?.aborted) throw new Error("Cancelled")
          const request = JSON.stringify({ name: tool.name, args })
          const reply = await ctx.ui.input("trellis.tool", request)
          if (!reply) throw new Error("Cancelled")
          const result = JSON.parse(reply)
          if (result.stopTools) stopTools = true
          if (result.error) throw new Error(result.text)
          return { content: [{ type: "text", text: result.text }, ...(result.images ?? [])], details: {} }
        }
        const result = pending.then(run)
        pending = result.then(() => {}, () => {})
        return result
      },
    })
  }
}
