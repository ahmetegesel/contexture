import { existsSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { inertLine } from "../../core/src/lines"
import type { CtxRun } from "./ctx"
import type { Log } from "./log"

/**
 * The inert switch on the new record.
 *
 * The plugin goes inert on the new record until it is reworked. The switch is
 * the workspace's record format, read once at the plugin's start from the
 * drawer's configuration file: an absent or malformed value reads as the
 * current format 2, a shell-era engine entry reads format 0, and every value
 * but 1 is the new record, so the plugin takes over nothing there.
 *
 * A workspace still at record format 1 under the new ctx has the format gate
 * refuse its unit commands, so the plugin asks ctx unit list for its exit code
 * only: a refusal means the gate stands, and the plugin goes inert with the
 * same line. A format 1 workspace under an older ctx answers that read, but it
 * meets the held texts all the same: the held copies now carry the new laws,
 * so the workspace's loader or composed law layer fails the held text check
 * and the session is held with one line before any request changes; the
 * old-record behaviour does not run. A shell-era engine entry reads format 0,
 * which is not 1, so the switch goes inert there too and the session is told
 * the same inert-on-the-new-record line.
 */

export const CURRENT_RECORD_FORMAT = 2

export type InertReason = "new-record" | "format-one-gated"

export interface RecordSwitch {
  inert: boolean
  format: number
  reason: InertReason | "old-record"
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
 * Whether the plugin goes inert in this workspace: the record format is read
 * once, and only a format 1 workspace asks ctx unit list whether the format
 * gate refuses the unit commands.
 */
export async function recordSwitch(directory: string, run: CtxRun): Promise<RecordSwitch> {
  const read = recordFormatOf(directory)
  if (read !== 1) {
    return { inert: true, format: read ?? CURRENT_RECORD_FORMAT, reason: "new-record" }
  }
  const probe = await run(["unit", "list"], 15000)
  if (probe.code !== 0) {
    return { inert: true, format: read, reason: "format-one-gated" }
  }
  return { inert: false, format: read, reason: "old-record" }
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
 * The inert plugin's one act: the first request of each session is told, in
 * one plain synthetic line that the user and the agent see, that the plugin is
 * inert on the new record until it is reworked. Nothing else is registered;
 * the request itself is left exactly as it came.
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
