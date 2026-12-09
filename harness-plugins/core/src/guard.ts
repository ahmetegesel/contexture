/**
 * The start-of-session guards, as pure decisions.
 *
 * OpenCode's compaction stays on and its own line stays above the plugin's line
 * by at least the reserve, so a handoff that is never made falls to OpenCode's
 * summarising compaction rather than to an overflow. The plugin's surface cannot
 * read the app's compaction settings at v2.4.1, so a declared nativeLineTokens
 * replaces the line, and without one the plugin derives OpenCode's default: 15
 * percent of the window, at least 16000 tokens, kept free. A replay that with
 * the reserve already reaches the line is too heavy for the window and the
 * adapter acts on nothing.
 */

import type { Gauge } from "./gauge"
import { recordTokens } from "./weight"

export type NativeReason = "unknown-window" | "too-low"

export type NativeCheck =
  | { ok: true; native: number; required: number }
  | { ok: false; reason: NativeReason; native: number; required: number }

/** OpenCode's default compaction line: the window less 15 percent, at least 16000, free. */
export function nativeLine(window: number): number {
  if (!(window > 0)) return 0
  return window - Math.max(Math.floor(window * 0.15), window >= 32_000 ? 16_000 : 0)
}

export function nativeCheck(g: Gauge, nativeLineTokens: number): NativeCheck {
  const required = g.effective + g.reserve
  if (g.window <= 0 || g.usable <= 0 || g.effective <= 0) {
    return { ok: false, reason: "unknown-window", native: nativeLineTokens, required: 0 }
  }
  const native = nativeLineTokens > 0 ? nativeLineTokens : nativeLine(g.window)
  if (!(native > 0)) return { ok: false, reason: "unknown-window", native, required }
  if (native < required) return { ok: false, reason: "too-low", native, required }
  return { ok: true, native, required }
}

export interface ReplayWeight {
  tokens: number
  reserve: number
  line: number
  /** tokens plus the reserve reaches the line: the unit is too heavy for this window. */
  reaches: boolean
}

export function replayWeight(
  bytes: number,
  charsPerToken: number,
  line: number,
  reserve: number,
): ReplayWeight {
  const tokens = recordTokens(bytes, charsPerToken)
  return { tokens, reserve, line, reaches: line > 0 && tokens + reserve >= line }
}
