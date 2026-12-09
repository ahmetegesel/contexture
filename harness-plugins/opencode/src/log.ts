import { appendFileSync } from "node:fs"

/**
 * The plugin's one log line writer.
 *
 * The log is best effort: a failed write never stops the loop.
 */

export type Log = (event: string, data?: Record<string, unknown>) => void

export function makeLog(path: string): Log {
  return (event, data = {}) => {
    try {
      appendFileSync(path, JSON.stringify({ time: new Date().toISOString(), event, ...data }) + "\n")
    } catch {
      // the log is best effort; the loop still runs
    }
  }
}
