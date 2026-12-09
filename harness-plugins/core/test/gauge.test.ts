import { describe, expect, test } from "bun:test"
import { fullness, gauge } from "../src/gauge"

describe("the gauge", () => {
  test("uses the 95 percent window and the larger of 5 percent or 10240", () => {
    const g = gauge(1048576)
    expect(g.usable).toBe(996147)
    expect(g.reserve).toBe(49807)
    expect(g.line).toBe(946340)
    expect(g.effective).toBe(946340)
  })

  test("lowers the line to the configured value and never raises it", () => {
    expect(gauge(1048576, 190000).effective).toBe(190000)
    expect(gauge(1048576, 990000).effective).toBe(946340)
    expect(gauge(1048576, 946340).effective).toBe(946340)
    expect(gauge(1048576, 0).effective).toBe(946340)
    expect(gauge(1048576, -5).effective).toBe(946340)
    expect(gauge(1048576, 946340).configured).toBe(946340)
    expect(gauge(1048576, 0).configured).toBeNull()
  })

  test("lowers the line to a share of the window, and the lower configured value wins", () => {
    const percent = gauge(1_000_000, 0, 57.5)
    expect(percent.line).toBe(902500)
    expect(percent.percent).toBe(575000)
    expect(percent.configured).toBe(575000)
    expect(percent.effective).toBe(575000)
    expect(gauge(1_000_000, 500000, 57.5).effective).toBe(500000)
    expect(gauge(1_000_000, 800000, 57.5).effective).toBe(575000)
    expect(gauge(1_000_000, 0, 0).percent).toBeNull()
    expect(gauge(1_000_000, 0, 200).effective).toBe(902500)
    for (const window of [1, 100, 10_000, 100_000, 1_000_000, 2_000_000]) {
      expect(gauge(window, 0, 57.5).effective).toBeLessThanOrEqual(gauge(window, 0, 57.5).line)
    }
  })

  test("keeps the 10240 floor on a small window", () => {
    const g = gauge(16384)
    expect(g.usable).toBe(15564)
    expect(g.reserve).toBe(10240)
    expect(g.line).toBe(5324)
  })

  test("sums the five buckets", () => {
    expect(fullness({ input: 1, output: 2, reasoning: 3, cache: { read: 4, write: 5 } })).toBe(15)
  })
})
