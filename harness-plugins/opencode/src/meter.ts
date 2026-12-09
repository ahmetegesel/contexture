import { mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { dirname, isAbsolute, join } from "node:path"
import type { WeightReading } from "../../core/src/weight"

/**
 * The weight meter's reading file and its TUI slot claim.
 *
 * The server plugin writes one reading after every weigh; the TUI part reads it
 * and appends the meter to the prompt footer status row, never replacing it.
 * The claim is kept free of the TUI's JSX so the registration can be tested
 * with no model and no renderer.
 */

export const METER_SLOT = "prompt.footer.status" as const

export const DEFAULT_METER_PATH = ".contexture/tmp/opencode-plugin/weight.json"

export interface MeterFile extends WeightReading {
  time: string
  sessionID: string
  unit: string
  anchor: string
  source: string
  advised: boolean
  pending: boolean
}

export interface MeterClaim<Render extends (input: { sessionID?: string }) => unknown> {
  append: typeof METER_SLOT
  render: Render
}

export function meterPath(directory: string, configured: string): string {
  return isAbsolute(configured) ? configured : join(directory, configured)
}

export function meterPathFor(directory: string): string {
  try {
    const raw = JSON.parse(readFileSync(join(directory, "harness-plugins/opencode/config.json"), "utf8")) as {
      meterPath?: unknown
    }
    if (typeof raw.meterPath === "string" && raw.meterPath !== "") return meterPath(directory, raw.meterPath)
  } catch {
    // the default path is the contract when the config cannot be read
  }
  return meterPath(directory, DEFAULT_METER_PATH)
}

export function readMeterFile(path: string): MeterFile | null {
  try {
    const raw = JSON.parse(readFileSync(path, "utf8")) as Partial<MeterFile>
    if (
      typeof raw.bytes !== "number" ||
      typeof raw.tokens !== "number" ||
      typeof raw.room !== "number" ||
      typeof raw.quarter !== "number" ||
      typeof raw.percent !== "number" ||
      typeof raw.above !== "boolean"
    ) {
      return null
    }
    return {
      time: typeof raw.time === "string" ? raw.time : "",
      sessionID: typeof raw.sessionID === "string" ? raw.sessionID : "",
      unit: typeof raw.unit === "string" ? raw.unit : "",
      anchor: typeof raw.anchor === "string" ? raw.anchor : "",
      source: typeof raw.source === "string" ? raw.source : "",
      advised: raw.advised === true,
      pending: raw.pending === true,
      bytes: raw.bytes,
      tokens: raw.tokens,
      room: raw.room,
      quarter: raw.quarter,
      percent: raw.percent,
      above: raw.above,
      half: raw.half === true,
    }
  } catch {
    return null
  }
}

export function writeMeterFile(path: string, reading: MeterFile): void {
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, JSON.stringify(reading, null, 2) + "\n")
}

export function meterClaim<Render extends (input: { sessionID?: string }) => unknown>(
  render: Render,
): MeterClaim<Render> {
  return { append: METER_SLOT, render }
}
