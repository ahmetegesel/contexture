import type { CtxRun } from "./ctx"
import type { Log } from "./log"
import type { Session } from "./state"
import { heldRefusal, laneRefusal, noUnitRefusal, type ToolSpec } from "./tool"

/**
 * The unit tools: the plugin's door to the unit's own verbs, one family.
 *
 * unit_load returns the record whole in one call, every page joined; unit_reopen
 * opens a closed unit and hands the agent the continuation's order. Both resolve
 * the session's unit (a load may read a lane's parent unit), refuse without one,
 * and speak through the verb's exit code and the pages or the line it returns.
 * The bootstrap joins them as a third spec when its takeover question is settled.
 */

export interface UnitToolsDeps {
  session: Session
  run: CtxRun
  log: Log
  laneParent: (sessionID: string) => string | null
  watchOnly: boolean
  add: (spec: ToolSpec) => void
}

/** The unit's load pages, each read whole, until a page exits non-zero. */
const loadPages = async (run: CtxRun, unit: string) => {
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
  return { pages, loaded, code }
}

export function registerUnitTools(deps: UnitToolsDeps): void {
  const { session, run, log, laneParent, watchOnly, add } = deps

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
      if (!unit) return { content: noUnitRefusal() }
      const { pages, loaded, code } = await loadPages(run, unit)
      if (loaded === 0) {
        log("unit-load-refused", { sessionID, unit, code })
        return {
          content: "Refused: the record could not be loaded (exit code " + code + "). Stop and report the storage error.",
        }
      }
      log("unit-load", { sessionID, unit, pages: loaded, code })
      return { content: pages.join("") }
    },
  })

  // The load writes nothing, so it is offered in every mode; the reopen writes
  // the record, so it sits beside the handoff and acts only when the plugin does.
  if (watchOnly) return

  add({
    name: "unit_reopen",
    description:
      "Reopen the session's closed unit when the human's next message continues its work: infer that from the message or ask the human, then call this before writing to the unit. After it, load the record with unit_load, do the handoff law's period-end writes for what happened while the unit was closed, and then continue. Do not call it when the message is unrelated to the unit.",
    input: {
      type: "object",
      properties: {},
      additionalProperties: false,
    },
    execute: async (_input: Record<string, never>, toolContext: { sessionID: string }) => {
      const sessionID = toolContext.sessionID
      const held = session.held(sessionID)
      if (held !== null) return { content: heldRefusal(held) }
      if (laneParent(sessionID) !== null) return { content: laneRefusal() }
      const unit = await session.unitOf(sessionID)
      if (!unit) return { content: noUnitRefusal() }
      const result = await run(["unit", "reopen", unit])
      if (result.code !== 0) {
        log("unit-reopen-refused", { sessionID, unit, code: result.code })
        return {
          content:
            "Refused: the unit could not be reopened (exit code " +
            result.code +
            "); it may be open already or missing. Report the storage error if it persists.",
        }
      }
      log("unit-reopen", { sessionID, unit })
      return {
        content:
          "The unit " +
          unit +
          " is open. Load the record whole with unit_load, do the handoff law's period-end writes for what happened while it was closed, then continue with the work. Do not call the handoff tool; a continuation does not compact.",
      }
    },
  })
}
