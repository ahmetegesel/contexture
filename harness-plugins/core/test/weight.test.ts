import { describe, expect, test } from "bun:test"
import { gauge } from "../src/gauge"
import {
  adviceLine,
  emptyWeight,
  meterText,
  observeWeight,
  prefixTokens,
  readingOf,
  recordRoom,
  recordTokens,
  serveWeight,
  type WeightReading,
} from "../src/weight"

const ONE_M = gauge(1048576)
const FLOOR_256K = gauge(262144)
const TEST_30K = gauge(30000)

const tokensReading = (tokens: number, room: number): WeightReading => ({
  bytes: Math.ceil(tokens * 3.74),
  tokens,
  room,
  quarter: room / 4,
  percent: tokens / room,
  above: tokens * 4 >= room,
  half: tokens * 2 >= room,
})

describe("the record weight", () => {
  test("the record tokens use the provider measured density", () => {
    expect(recordTokens(603193)).toBe(161282)
    expect(recordTokens(607097)).toBe(162326)
    expect(recordTokens(0)).toBe(0)
    expect(recordTokens(-1)).toBe(0)
    const tokens = recordTokens(12345)
    expect(tokens * 3.74 >= 12345).toBe(true)
    expect((tokens - 1) * 3.74 < 12345).toBe(true)
  })

  test("the prefix is the master's measured non-record prefix at the harness gauge", () => {
    expect(prefixTokens(56649)).toBe(14162)
    expect(prefixTokens(0)).toBe(0)
  })

  test("the room is usable less the prefix and the reserve at each window", () => {
    expect(recordRoom(ONE_M)).toBe(932178)
    expect(recordRoom(FLOOR_256K)).toBe(222422)
    expect(recordRoom(TEST_30K)).toBe(4098)
  })

  test("the quarter is exact and the crossing is tokens times four against the room", () => {
    const reading = readingOf(607097, recordRoom(FLOOR_256K))
    expect(reading.tokens).toBe(162326)
    expect(reading.quarter).toBe(222422 / 4)
    expect(reading.percent).toBeCloseTo(0.7298, 3)
    expect(reading.above).toBe(true)
    expect(reading.half).toBe(true)

    const below = readingOf(607097, recordRoom(ONE_M))
    expect(below.above).toBe(false)
    expect(below.half).toBe(false)
    expect(below.percent).toBeCloseTo(0.1741, 3)

    const edge = tokensReading(1024, 4098)
    expect(edge.above).toBe(false)
    const past = tokensReading(1025, 4098)
    expect(past.above).toBe(true)
  })

  test("one advice per crossing, and a drop below the quarter re-arms it", () => {
    let state = emptyWeight()
    state = observeWeight(state, tokensReading(900, 4098))
    expect(state.above).toBe(false)
    expect(state.pending).toBe(false)
    expect(state.advised).toBe(false)

    state = observeWeight(state, tokensReading(1025, 4098))
    expect(state.above).toBe(true)
    expect(state.pending).toBe(true)
    expect(state.advised).toBe(false)

    state = serveWeight(state)
    expect(state.pending).toBe(false)
    expect(state.advised).toBe(true)

    state = observeWeight(state, tokensReading(1500, 4098))
    expect(state.above).toBe(true)
    expect(state.pending).toBe(false)
    expect(state.advised).toBe(true)

    state = observeWeight(state, tokensReading(900, 4098))
    expect(state.above).toBe(false)
    expect(state.advised).toBe(false)
    expect(state.pending).toBe(false)

    state = observeWeight(state, tokensReading(1030, 4098))
    expect(state.pending).toBe(true)
  })

  test("the advice is one line and names the weight, room, and quarter", () => {
    const reading = readingOf(607097, 222422)
    const line = adviceLine(reading)
    expect(line.split("\n").length).toBe(1)
    expect(line).toContain('tokens="162326"')
    expect(line).toContain('room="222422"')
    expect(line).toContain('quarter="55605.5"')
    expect(line).toContain("73.0 percent")
    expect(line).toContain("does not trim or close")
  })

  test("the meter shows the reading, its bar, the quarter mark, and the half mark", () => {
    expect(meterText(null)).toBe("rec -")
    expect(meterText(emptyWeight())).toBe("rec -")
    const below = readingOf(603193, 932178)
    expect(meterText(below)).toBe("rec 161.3k/932.2k ||........ 17.3%")
    const above = readingOf(607097, 222422)
    expect(meterText(above)).toBe("rec 162.3k/222.4k |||||||... 73.0%!!")
    const quarterOnly = readingOf(1122000, 932178)
    expect(quarterOnly.above).toBe(true)
    expect(quarterOnly.half).toBe(false)
    expect(meterText(quarterOnly)).toBe("rec 300.0k/932.2k |||....... 32.2%!")
  })
})
