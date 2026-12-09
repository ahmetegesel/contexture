import type { CtxRun } from "./ctx"
import type { Log } from "./log"
import type { Session } from "./state"
import { heldRefusal, laneRefusal, noUnitRefusal, type ToolSpec } from "./tool"

/**
 * The unit tools: the plugin's door to the unit's own verbs, one family.
 *
 * unit_load returns the record whole in one call; unit_reopen opens a closed
 * unit and hands the agent the continuation's order; unit_bootstrap creates a
 * unit and returns its first load page, so the takeover fabricates the rest as
 * it does after the agent's own boot. Each resolves the session's unit (a load
 * may read a lane's parent unit), refuses without one where one is needed, and
 * speaks through the verb's exit code and the pages or the line it returns.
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

interface BootstrapInput {
  unit: string
  objective: string
  repos: string
}

const bootstrapInput = (input: unknown): BootstrapInput | null => {
  if (!input || typeof input !== "object") return null
  const values = input as Record<string, unknown>
  const unit = typeof values.unit === "string" ? values.unit.trim() : ""
  const objective = typeof values.objective === "string" ? values.objective.trim() : ""
  const repos = typeof values.repos === "string" ? values.repos.trim() : ""
  if (unit === "" || objective === "") return null
  return { unit, objective, repos }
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
    execute: async (_input: unknown, toolContext: { sessionID: string }) => {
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

  // The load writes nothing, so it is offered in every mode; the reopen and the
  // bootstrap write the record, so they sit beside the handoff and act only when
  // the plugin does.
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
    execute: async (_input: unknown, toolContext: { sessionID: string }) => {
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

  add({
    name: "unit_bootstrap",
    description:
      "Create the session's new unit and load its record in one call: pass the slug, the objective, and the optional repos. Use it when the human's message starts a new unit here, before any record write; the record then loads as the boot does, so do not run ctx unit bootstrap or ctx unit load yourself.",
    input: {
      type: "object",
      properties: {
        unit: { type: "string", description: "the unit slug" },
        objective: { type: "string", description: "the unit's one-line objective" },
        repos: { type: "string", description: "optional comma-separated repository names" },
      },
      required: ["unit", "objective"],
      additionalProperties: false,
    },
    execute: async (input: unknown, toolContext: { sessionID: string }) => {
      const sessionID = toolContext.sessionID
      const held = session.held(sessionID)
      if (held !== null) return { content: heldRefusal(held) }
      if (laneParent(sessionID) !== null) {
        return { content: "Refused: a lane does not create a unit; the dispatcher does." }
      }
      const existing = await session.unitOf(sessionID)
      if (existing) {
        return {
          content: "Refused: this session already has a unit (" + existing + "); start a new session for a new unit.",
        }
      }
      const values = bootstrapInput(input)
      if (!values) return { content: "Refused: a new unit needs a slug and an objective." }
      const args = ["unit", "bootstrap", values.unit, values.objective]
      if (values.repos !== "") args.push(values.repos)
      const created = await run(args)
      if (created.code !== 0) {
        log("unit-bootstrap-refused", { sessionID, unit: values.unit, code: created.code })
        return {
          content:
            "Refused: the unit could not be created (exit code " +
            created.code +
            "); it may already exist or the arguments may be malformed.",
        }
      }
      // The map is written before the load: the takeover builds the period
      // after the tool's own call, and a failed load still leaves the session
      // mapped so unit_load can be used.
      await session.map(sessionID, values.unit, "bootstrap")
      const first = await run(["unit", "load", values.unit])
      if (first.code !== 0) {
        log("unit-bootstrap-load-refused", { sessionID, unit: values.unit, code: first.code })
        return {
          content:
            "Refused: the unit was created but its record could not be loaded (exit code " +
            first.code +
            "). Load it with unit_load and report the storage error.",
        }
      }
      log("unit-bootstrap", { sessionID, unit: values.unit, bytes: Buffer.byteLength(first.stdout) })
      return { content: first.stdout }
    },
  })
}
