import type { CtxRun } from "./ctx"
import type { Log } from "./log"
import type { Session } from "./state"

/**
 * The reopen tool: the agent's way to open a closed unit again when the human's
 * next message continues its work.
 *
 * It writes nothing itself: it runs ctx unit reopen and hands the agent the
 * continuation's order, the record's load, the period's end writes the closed
 * unit could not take, and the work, with no handoff and so no second
 * compaction. The unit comes from the session; a lane and a held session refuse.
 */

interface ReopenSpec {
  name: string
  description: string
  input: {
    type: "object"
    properties: Record<string, unknown>
    additionalProperties: false
  }
  execute: (input: Record<string, never>, toolContext: { sessionID: string }) => Promise<{ content: string }>
}

export interface ReopenDeps {
  session: Session
  run: CtxRun
  log: Log
  laneParent: (sessionID: string) => string | null
  add: (spec: ReopenSpec) => void
}

export function registerReopen(deps: ReopenDeps): void {
  const { session, run, log, laneParent, add } = deps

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
      if (held !== null) {
        return { content: "Refused: the contexture plugin is not running in this session (" + held + ")." }
      }
      if (laneParent(sessionID) !== null) {
        return { content: "Refused: a lane does not reopen its unit; the dispatcher does." }
      }
      const unit = await session.unitOf(sessionID)
      if (!unit) return { content: "Refused: no unit is mapped to this session." }
      const result = await run(["unit", "reopen", unit])
      if (result.code !== 0) {
        log("reopen-refused", { sessionID, unit, code: result.code })
        return {
          content:
            "Refused: the unit could not be reopened (exit code " +
            result.code +
            "); it may be open already or missing. Report the storage error if it persists.",
        }
      }
      log("reopen", { sessionID, unit })
      return {
        content:
          "The unit " +
          unit +
          " is open. Load the record whole with unit_load, do the handoff law's period-end writes for what happened while it was closed (the refresh and the close's steps 1 to 3), then continue with the work. Do not call the handoff tool; a continuation does not compact.",
      }
    },
  })
}
