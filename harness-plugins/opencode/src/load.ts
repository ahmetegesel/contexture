import type { CtxRun } from "./ctx"
import type { Log } from "./log"
import type { Session } from "./state"

/**
 * The load tool: the record whole in one call.
 *
 * It runs the unit's load pages until a page exits non-zero and returns the
 * pages joined, so a re-read after a reopen is one call instead of many shell
 * commands. It reads only each page's exit code; the pages go back whole. The
 * boot keeps the loader's own ctx unit load, so no law changes.
 */

interface LoadSpec {
  name: string
  description: string
  input: {
    type: "object"
    properties: Record<string, unknown>
    additionalProperties: false
  }
  execute: (input: Record<string, never>, toolContext: { sessionID: string }) => Promise<{ content: string }>
}

export interface LoadDeps {
  session: Session
  run: CtxRun
  log: Log
  laneParent: (sessionID: string) => string | null
  add: (spec: LoadSpec) => void
}

export function registerLoad(deps: LoadDeps): void {
  const { session, run, log, laneParent, add } = deps

  add({
    name: "unit_load",
    description:
      "Load the session's unit record whole in one call: every page, joined. Use it after reopening a closed unit, or when the record must be read again mid-period, instead of running ctx unit load page by page; the boot keeps the loader's own ctx unit load.",
    input: {
      type: "object",
      properties: {},
      additionalProperties: false,
    },
    execute: async (_input: Record<string, never>, toolContext: { sessionID: string }) => {
      const sessionID = toolContext.sessionID
      const parent = laneParent(sessionID)
      const unit = (await session.unitOf(sessionID)) ?? (parent !== null ? await session.unitOf(parent) : null)
      if (!unit) return { content: "Refused: no unit is mapped to this session." }
      const pages: string[] = []
      let loaded = 0
      let code = 0
      for (let page = 1; ; page++) {
        const args = page === 1 ? ["unit", "load", unit] : ["unit", "load", unit, String(page)]
        const result = await run(args)
        if (result.code !== 0) {
          code = result.code
          break
        }
        pages.push(result.stdout)
        loaded += 1
      }
      if (loaded === 0) {
        log("load-refused", { sessionID, unit, code })
        return {
          content: "Refused: the record could not be loaded (exit code " + code + "). Stop and report the storage error.",
        }
      }
      log("load", { sessionID, unit, pages: loaded, code })
      return { content: pages.join("") }
    },
  })
}
