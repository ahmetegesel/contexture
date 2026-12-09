import { describe, expect, test } from "bun:test"
import { gauge } from "../src/gauge"
import { nativeCheck, replayWeight } from "../src/guard"

const ONE_M = gauge(1048576)
const PROOF = gauge(1048576, 260000)

describe("the start-of-session guards", () => {
  test("the product line needs OpenCode's line at least the reserve above it", () => {
    expect(ONE_M.usable).toBe(996147)
    expect(ONE_M.reserve).toBe(49807)
    expect(ONE_M.effective).toBe(946340)
    const ok = nativeCheck(ONE_M, 998576)
    expect(ok.ok).toBe(true)
    if (ok.ok) expect(ok.required).toBe(996147)
    expect(nativeCheck(ONE_M, 996147).ok).toBe(true)
    const low = nativeCheck(ONE_M, 996146)
    expect(low.ok).toBe(false)
    if (!low.ok) expect(low.reason).toBe("too-low")
    // OpenCode's default 15 percent buffer puts its line below the plugin line.
    const defaulted = nativeCheck(ONE_M, 891290)
    expect(defaulted.ok).toBe(false)
    if (!defaulted.ok) expect(defaulted.reason).toBe("too-low")
  })

  test("an undeclared line takes OpenCode's default, and an unknown window acts on nothing", () => {
    const derived = nativeCheck(ONE_M, 0)
    expect(derived.ok).toBe(false)
    if (!derived.ok) {
      expect(derived.reason).toBe("too-low")
      expect(derived.native).toBe(891290)
    }
    const unknown = nativeCheck(gauge(0), 1000)
    expect(unknown.ok).toBe(false)
    if (!unknown.ok) expect(unknown.reason).toBe("unknown-window")
  })

  test("the committed share leaves the guards open at a 1M window", () => {
    const g = gauge(1_000_000, 0, 57.5)
    expect(g.effective).toBe(575000)
    const check = nativeCheck(g, 0)
    expect(check.ok).toBe(true)
    if (check.ok) {
      expect(check.native).toBe(850000)
      expect(check.required).toBe(622500)
    }
  })

  test("the proof line passes with the reserve above it", () => {
    expect(PROOF.effective).toBe(260000)
    expect(PROOF.reserve).toBe(49807)
    const check = nativeCheck(PROOF, 320000)
    expect(check.ok).toBe(true)
    if (check.ok) expect(check.required).toBe(309807)
    const low = nativeCheck(PROOF, 309806)
    expect(low.ok).toBe(false)
  })

  test("the old 190000 line is below the replay plus the reserve by design", () => {
    const weight = replayWeight(763860, 3.74, 190000, 49807)
    expect(weight.tokens).toBe(204241)
    expect(weight.reaches).toBe(true)
    const proof = replayWeight(763860, 3.74, 260000, 49807)
    expect(proof.reaches).toBe(false)
    const edge = replayWeight(763860, 3.74, 204241 + 49807, 49807)
    expect(edge.reaches).toBe(true)
  })

  test("a zero or negative density never reports a heavy replay", () => {
    expect(replayWeight(763860, 0, 190000, 49807).tokens).toBe(0)
    expect(replayWeight(763860, 0, 190000, 49807).reaches).toBe(false)
  })
})
