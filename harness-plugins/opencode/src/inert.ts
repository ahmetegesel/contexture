import { existsSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { inertLine } from "../../core/src/lines"
import type { CtxRun } from "./ctx"
import type { Log } from "./log"

/**
 * The record switch.
 *
 * The switch is the workspace's record format, read once at the plugin's start
 * from the drawer's configuration file: an absent or malformed value reads as
 * the current format 2. Format 2 takes over again. A workspace at format 0 or
 * 1 is refused: the plugin takes over nothing and registers only one line that
 * names ctx migrate.
 */

export const CURRENT_RECORD_FORMAT = 2

export type InertReason = "migrate-required"

export interface RecordSwitch {
  inert: boolean
  format: number
  reason: "new-record" | InertReason
}

/**
 * The workspace's record format from its drawer: an engine entry reads 0, an
 * explicit record.format reads its number, and an absent, unreadable or
 * malformed value reads null (the current format, the new record).
 */
export function recordFormatOf(directory: string): number | null {
  const drawer = join(directory, ".contexture")
  if (existsSync(join(drawer, "ctx")) || existsSync(join(drawer, "ctx.exe"))) return 0
  let content = ""
  try {
    content = readFileSync(join(drawer, "config"), "utf8")
  } catch {
    return null
  }
  for (const raw of content.split("\n")) {
    const line = raw.endsWith("\r") ? raw.slice(0, -1) : raw
    const lead = line.replace(/^[ \t]+/, "")
    if (lead === "" || lead.startsWith("#")) continue
    let separator = -1
    for (let at = 0; at < line.length; at++) {
      const char = line[at]
      if (char === ":" || char === "=") {
        separator = at
        break
      }
    }
    if (separator < 0) continue
    const key = line.slice(0, separator).replace(/^[ \t]+|[ \t]+$/g, "")
    if (key !== "record.format") continue
    let value = line.slice(separator + 1).replace(/^[ \t]+/, "")
    if (value === "") continue
    if (value.startsWith('"') || value.startsWith("'")) {
      const quote = value[0]
      const end = value.indexOf(quote, 1)
      if (end < 1) return null
      value = value.slice(1, end)
    } else {
      const comment = value.indexOf("#")
      if (comment >= 0) value = value.slice(0, comment)
      value = value.replace(/[ \t]+$/, "")
    }
    if (value === "") continue
    if (!/^\d+$/.test(value)) return null
    return Number(value)
  }
  return null
}

/**
 * Whether the plugin takes over in this workspace: format 2 (and an absent or
 * malformed value, read as the current format) takes over; format 0 or 1 is
 * refused with the one line that names ctx migrate.
 */
export async function recordSwitch(directory: string, _run: CtxRun): Promise<RecordSwitch> {
  const read = recordFormatOf(directory)
  if (read === null || read === CURRENT_RECORD_FORMAT) {
    return { inert: false, format: read ?? CURRENT_RECORD_FORMAT, reason: "new-record" }
  }
  return { inert: true, format: read, reason: "migrate-required" }
}

export interface InertLineDeps {
  hook: (name: string, handler: (event: { sessionID: string }) => Promise<void>) => Promise<unknown>
  synthetic: (input: {
    sessionID: string
    text: string
    metadata?: Record<string, unknown>
  }) => Promise<unknown>
  log: Log
  format: number
  reason: InertReason
}

/**
 * The older-format plugin's one act: the first request of each session is told,
 * in one plain synthetic line that the user and the agent see, that the plugin
 * takes over nothing on an older record format and names ctx migrate. Nothing
 * else is registered; the request itself is left exactly as it came.
 */
export async function registerInertLine(deps: InertLineDeps): Promise<void> {
  const { hook, synthetic, log, format, reason } = deps
  const told = new Set<string>()
  await hook("context", async (event) => {
    const sessionID = event.sessionID
    if (told.has(sessionID)) return
    told.add(sessionID)
    const text = inertLine()
    log("inert-seen", { sessionID, format, reason })
    try {
      await synthetic({
        sessionID,
        text,
        metadata: { source: "contexture-plugin", step: "inert", format, reason },
      })
      log("inert-line", { sessionID, bytes: Buffer.byteLength(text) })
    } catch (error) {
      log("inert-line-failed", { sessionID, error: String(error) })
    }
  })
}
