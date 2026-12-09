import { describe, expect, test } from "bun:test"
import type { Buckets } from "../src/gauge"
import { watchStep, type WatchSizes } from "../src/watch"

const buckets = (total: number): Buckets => ({
  input: total,
  output: 0,
  reasoning: 0,
  cache: { read: 0, write: 0 },
})

const sizes: WatchSizes = {
  replayBytes: 619611,
  replayCharsPerToken: 3.743,
}

const LINE = 190000

describe("the watch-only step line", () => {
  test("the replay the plugin would have placed is counted and sized", () => {
    const line = watchStep({ step: 1, tokens: buckets(10000), line: LINE, finish: "tool-calls", sizes })
    expect(line.replayBytes).toBe(619611)
    expect(line.replayTokens).toBe(165539)
    expect(line.observedFullness).toBe(10000)
    expect(line.wouldBeFullness).toBe(10000 + 165539)
    expect(line.line).toBe(LINE)
    expect(line.crossed).toBe(false)
    expect(line.observedCrossed).toBe(false)
    expect(line.wouldOrder).toBe("none")
  })

  test("a crossing mid-turn would be ordered at the next step", () => {
    const line = watchStep({ step: 4, tokens: buckets(30000), line: LINE, finish: "tool-calls", sizes })
    expect(line.crossed).toBe(true)
    expect(line.over).toBe(line.wouldBeFullness - LINE)
    expect(line.wouldOrder).toBe("next-step")
  })

  test("a crossing at the end of a turn would be ordered at idle", () => {
    const line = watchStep({ step: 5, tokens: buckets(30000), line: LINE, finish: "stop", sizes })
    expect(line.crossed).toBe(true)
    expect(line.wouldOrder).toBe("idle")
  })

  test("the exact line is a crossing and one token short is not", () => {
    const replay = 165539
    const exact = watchStep({ step: 1, tokens: buckets(LINE - replay), line: LINE, finish: "tool-calls", sizes })
    expect(exact.wouldBeFullness).toBe(LINE)
    expect(exact.crossed).toBe(true)
    expect(exact.over).toBe(0)
    const short = watchStep({ step: 1, tokens: buckets(LINE - replay - 1), line: LINE, finish: "tool-calls", sizes })
    expect(short.crossed).toBe(false)
    expect(short.wouldOrder).toBe("none")
  })

  test("an unknown line or absent replay never orders anything", () => {
    const unknown = watchStep({ step: 1, tokens: buckets(999999), line: 0, finish: "tool-calls", sizes })
    expect(unknown.line).toBe(0)
    expect(unknown.crossed).toBe(false)
    expect(unknown.observedCrossed).toBe(false)
    expect(unknown.over).toBe(0)
    expect(unknown.wouldOrder).toBe("none")

    const bare = watchStep({
      step: 1,
      tokens: buckets(200000),
      line: LINE,
      finish: "tool-calls",
      sizes: { replayBytes: 0, replayCharsPerToken: 3.743 },
    })
    expect(bare.replayTokens).toBe(0)
    expect(bare.wouldBeFullness).toBe(200000)
    expect(bare.crossed).toBe(true)
    expect(bare.observedCrossed).toBe(true)
  })

  test("the observed count alone can cross when the session is past the line", () => {
    const line = watchStep({ step: 9, tokens: buckets(250000), line: LINE, finish: "stop", sizes })
    expect(line.observedCrossed).toBe(true)
    expect(line.crossed).toBe(true)
    expect(line.wouldOrder).toBe("idle")
  })
})
