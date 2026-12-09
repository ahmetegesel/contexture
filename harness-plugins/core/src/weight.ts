/**
 * The replay weight: the size the period's replay has now, the room it has to
 * fit in, and the advice at a quarter of that room.
 *
 * The replay is measured in bytes when it is built and converted at the density
 * the provider measured for this record, 3.74 characters per token, not the
 * harness's four character gauge, which undercounts the record by about seven
 * percent. The room is the usable window less the non-replay prefix and the
 * reserve. The crossing test is exact: tokens times four reaches the room, and
 * half the room is the plain warning.
 *
 * One advice per above-quarter period: a weigh below the quarter re-arms the
 * meter, and only a served advice clears the pending flag. Nothing here trims,
 * closes, or writes the record or the replay.
 */

import type { Gauge } from "./gauge"

export const RECORD_CHARS_PER_TOKEN = 3.74
export const PREFIX_BYTES = 56649
export const PREFIX_CHARS_PER_TOKEN = 4

export interface WeightReading {
  bytes: number
  tokens: number
  room: number
  quarter: number
  percent: number
  above: boolean
  /** The record takes at least half of its room: the plain warning and the meter mark. */
  half: boolean
}

export interface WeightState extends WeightReading {
  advised: boolean
  pending: boolean
}

export const emptyWeight = (): WeightState => ({
  bytes: 0,
  tokens: 0,
  room: 0,
  quarter: 0,
  percent: 0,
  above: false,
  half: false,
  advised: false,
  pending: false,
})

export function recordTokens(bytes: number, charsPerToken = RECORD_CHARS_PER_TOKEN): number {
  if (!(bytes > 0) || !(charsPerToken > 0)) return 0
  return Math.ceil(bytes / charsPerToken)
}

export function prefixTokens(bytes = PREFIX_BYTES, charsPerToken = PREFIX_CHARS_PER_TOKEN): number {
  if (!(bytes > 0) || !(charsPerToken > 0)) return 0
  return Math.round(bytes / charsPerToken)
}

export function recordRoom(g: Gauge, prefixBytes = PREFIX_BYTES): number {
  return Math.max(0, g.usable - prefixTokens(prefixBytes) - g.reserve)
}

export function readingOf(
  bytes: number,
  room: number,
  charsPerToken = RECORD_CHARS_PER_TOKEN,
): WeightReading {
  const tokens = recordTokens(bytes, charsPerToken)
  const quarter = room > 0 ? room / 4 : 0
  const percent = room > 0 ? tokens / room : 0
  return {
    bytes,
    tokens,
    room,
    quarter,
    percent,
    above: room > 0 && tokens * 4 >= room,
    half: room > 0 && tokens * 2 >= room,
  }
}

/**
 * Fold a new reading into the crossing state. Above the quarter it is pending
 * until an advice is served; a reading below the quarter clears both flags, so
 * the next crossing gets its own advice.
 */
export function observeWeight(state: WeightState, reading: WeightReading): WeightState {
  if (!reading.above) {
    return { ...reading, advised: false, pending: false }
  }
  return { ...reading, advised: state.advised, pending: state.pending || !state.advised }
}

/** The advice was put in front of the agent: this above-quarter period is done. */
export function serveWeight(state: WeightState): WeightState {
  if (!state.pending) return state
  return { ...state, advised: true, pending: false }
}

const kilo = (value: number) =>
  value >= 1000 ? (value / 1000).toFixed(1) + "k" : String(Math.max(0, Math.round(value)))

/** One footer line: the replay tokens against its room, a ten cell bar, the percent. */
export function meterText(state: WeightReading | null | undefined): string {
  if (!state || !(state.room > 0)) return "rec -"
  const filled = Math.max(0, Math.min(10, Math.round(state.percent * 10)))
  const bar = "|".repeat(filled) + ".".repeat(10 - filled)
  const percent = (state.percent * 100).toFixed(1)
  const mark = state.half ? "!!" : state.above ? "!" : ""
  return `rec ${kilo(state.tokens)}/${kilo(state.room)} ${bar} ${percent}%${mark}`
}

/** The one advice line, one line, at the turn boundary after a crossing. */
export function adviceLine(state: WeightReading): string {
  const percent = (state.percent * 100).toFixed(1)
  return (
    `<record-advice tokens="${state.tokens}" room="${state.room}" quarter="${state.quarter}" percent="${percent}">` +
    `The period's replay is ${state.tokens} tokens, ${percent} percent of its ${state.room} token room. Write the next record entries compactly. The plugin does not trim or close anything.` +
    "</record-advice>"
  )
}
