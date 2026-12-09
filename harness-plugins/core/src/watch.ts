/**
 * The watch-only line: what the plugin would have seen and would have done at
 * one step, computed with no act.
 *
 * The observed fullness is the provider's count for a session the plugin left
 * alone. A session the plugin carried also receives the period's replay, so the
 * would-be fullness adds the replay's measured tokens and the crossing is judged
 * against the prompt the plugin would have sent. This module does no I/O and
 * returns the fields the adapter logs.
 */

import { fullness, type Buckets } from "./gauge"

export type WatchOrder = "next-step" | "idle" | "none"

export interface WatchSizes {
  replayBytes: number
  replayCharsPerToken: number
}

export interface WatchInput {
  step: number
  tokens: Buckets
  line: number
  finish: string
  sizes: WatchSizes
}

export interface WatchStepLine {
  step: number
  observedFullness: number
  wouldBeFullness: number
  line: number
  crossed: boolean
  observedCrossed: boolean
  over: number
  replayBytes: number
  replayTokens: number
  wouldOrder: WatchOrder
}

const tokensAt = (bytes: number, charsPerToken: number, round: "up" | "nearest"): number => {
  if (!(bytes > 0) || !(charsPerToken > 0)) return 0
  const value = bytes / charsPerToken
  return round === "up" ? Math.ceil(value) : Math.round(value)
}

export function watchStep(input: WatchInput): WatchStepLine {
  const observedFullness = fullness(input.tokens)
  const replayTokens = tokensAt(input.sizes.replayBytes, input.sizes.replayCharsPerToken, "up")
  const wouldBeFullness = observedFullness + replayTokens
  const line = input.line > 0 ? input.line : 0
  const crossed = line > 0 && wouldBeFullness >= line
  const observedCrossed = line > 0 && observedFullness >= line
  const wouldOrder: WatchOrder = !crossed ? "none" : input.finish === "stop" ? "idle" : "next-step"
  return {
    step: input.step,
    observedFullness,
    wouldBeFullness,
    line,
    crossed,
    observedCrossed,
    over: line > 0 ? wouldBeFullness - line : 0,
    replayBytes: input.sizes.replayBytes,
    replayTokens,
    wouldOrder,
  }
}
