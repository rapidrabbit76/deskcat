import { createConnection } from "node:net"
import { homedir } from "node:os"
import { join } from "node:path"

const socket = join(homedir(), "Library/Application Support/DeskCat/hooks/events.sock")
const signals = new Map([
  ["session.execution.started", "start"],
  ["session.tool.success", "tool"],
  ["session.tool.failed", "error"],
  ["permission.asked", "ask"],
  ["form.created", "ask"],
  ["session.execution.succeeded", "done"],
  ["session.execution.failed", "failed"],
])

function notify(signal) {
  const client = createConnection(socket)
  client.on("error", () => client.destroy())
  client.setTimeout(250, () => client.destroy())
  client.end("opencode " + signal + "\n")
}

export default {
  id: "deskcat",
  setup(ctx) {
    const controller = new AbortController()
    const { signal } = controller
    async function listen() {
      for await (const event of ctx.event.subscribe({ types: [...signals.keys()], signal })) {
        if (signal.aborted) return
        if (event.location && event.location.directory !== ctx.location.directory) continue
        const reaction = signals.get(event.type)
        if (reaction) notify(reaction)
      }
    }
    listen().catch(() => {
      if (!signal.aborted) console.warn("DeskCat event stream ended")
    })
    return () => controller.abort()
  },
}
