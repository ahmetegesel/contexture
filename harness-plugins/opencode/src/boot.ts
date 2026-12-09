import type { ReplayRuntime } from "./replay"

/**
 * Boot delivery's tool side: hand every completed tool call to the replay, which
 * recognises the agent's own load command from the command text, maps the
 * session at its first load, and builds the period's replay.
 */

export interface ToolEvent {
  sessionID: string
  id?: string
  tool: string
  status?: string
  input?: unknown
  result?: unknown
}

export interface BootDeps {
  replay: ReplayRuntime
  hook: (name: string, handler: (event: ToolEvent) => Promise<void>) => Promise<unknown>
}

export async function registerBoot(deps: BootDeps): Promise<void> {
  const { replay, hook } = deps

  await hook("execute.after", async (event) => {
    await replay.observeLoad(event)
  })
}
