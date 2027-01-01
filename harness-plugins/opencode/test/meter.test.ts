import { afterAll, describe, expect, test } from "bun:test"
import { mkdirSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gauge } from "../../core/src/gauge"
import { Loop } from "../../core/src/phase"
import { meterText, readingOf } from "../../core/src/weight"
import { defaults } from "../src/config"
import { METER_SLOT, meterClaim, meterPath, readMeterFile, writeMeterFile, type MeterFile } from "../src/meter"
import { makeMetering } from "../src/metering"
import type { Session } from "../src/state"

const dir = join(process.cwd(), ".contexture/tmp/r18-weight-meter/meter-test")
const file = join(dir, "weight.json")

const reading = readingOf(607097, 222422)

const sample: MeterFile = {
  time: "2026-12-06T00:00:00.000Z",
  sessionID: "ses_test",
  unit: "portable-runtime",
  source: "record-write",
  advised: false,
  pending: true,
  ...reading,
}

afterAll(() => {
  rmSync(dir, { recursive: true, force: true })
})

describe("the weight meter", () => {
  test("registers on the prompt footer status row and renders the reading", () => {
    const claim = meterClaim((input: { sessionID?: string }) => ({
      sessionID: input.sessionID,
      text: meterText(sample),
    }))
    expect(claim.append).toBe("prompt.footer.status")
    expect(METER_SLOT).toBe("prompt.footer.status")
    const rendered = claim.render({ sessionID: "ses_test" }) as { sessionID?: string; text: string }
    expect(rendered.sessionID).toBe("ses_test")
    expect(rendered.text).toBe("rec 162.3k/222.4k |||||||... 73.0%!!")
  })

  test("writes and reads a reading file", () => {
    mkdirSync(dir, { recursive: true })
    writeMeterFile(file, sample)
    const read = readMeterFile(file)
    expect(read).toEqual(sample)
  })

  test("a missing or malformed reading reads as no reading", () => {    expect(readMeterFile(join(dir, "missing.json"))).toBeNull()
    mkdirSync(dir, { recursive: true })
    writeFileSync(file, "not json")
    expect(readMeterFile(file)).toBeNull()
    writeFileSync(file, JSON.stringify({ tokens: "NaN" }))
    expect(readMeterFile(file)).toBeNull()
  })

  test("a pre-migration reading carrying an anchor still reads", () => {
    mkdirSync(dir, { recursive: true })
    writeFileSync(file, JSON.stringify({ ...sample, anchor: "A45" }))
    const read = readMeterFile(file)
    expect(read?.tokens).toBe(sample.tokens)
    expect(read).not.toHaveProperty("anchor")
  })

  test("a configured meter path is absolute or resolved against the workspace", () => {
    expect(meterPath("/ws", "/out/weight.json")).toBe("/out/weight.json")
    expect(meterPath("/ws", ".contexture/tmp/weight.json")).toBe("/ws/.contexture/tmp/weight.json")
  })

  test("the placed block's bytes join the non-replay prefix and shrink the room", async () => {
    const g = gauge(1048576, 260000)
    const loop = new Loop({ line: 260000, handoffSteps: 4, handoffTries: 1 })
    const state = {
      loops: new Map([["session", loop]]),
      mapped: new Map([["session", "portable-runtime"]]),
      children: new Map(),
      modelBySession: new Map([["session", "deepseek/deepseek-flash"]]),
      gaugeByModel: new Map([["deepseek/deepseek-flash", g]]),
      watchMap: new Map(),
      gauged: new Set<string>(),
      line: 260000,
      reserve: g.reserve,
      productLine: g.line,
      disabled: new Map(),
      started: new Set(),
    }
    const session = {
      saveLoop: async () => {},
      watchFor: () => ({ unit: "", bytes: 0, steps: 0 }),
    } as unknown as Session
    const room = async (blockBytes: number) => {
      const meter = makeMetering({
        modelList: async () => ({ data: [] }),
        config: { ...defaults, meterPath: "weight.json" },
        log: () => {},
        state: state as never,
        session,
        directory: dir,
        blockBytes: () => blockBytes,
      })
      await meter.weigh("session", loop, "portable-runtime", 1000, "test")
      return loop.state.weight.room
    }
    const withoutBlock = await room(0)
    const withBlock = await room(53046)
    expect(withoutBlock).toBe(928424)
    expect(withBlock).toBe(915162)
    expect(withoutBlock - withBlock).toBe(13262)
  })

  test("half the room warns once at the start and marks the meter", async () => {
    const loop = new Loop({ line: 260000, handoffSteps: 4, handoffTries: 1 })
    const g = gauge(1048576, 260000)
    const state = {
      loops: new Map([["session", loop]]),
      mapped: new Map([["session", "portable-runtime"]]),
      children: new Map(),
      modelBySession: new Map([["session", "deepseek/deepseek-flash"]]),
      gaugeByModel: new Map([["deepseek/deepseek-flash", g]]),
      watchMap: new Map(),
      gauged: new Set<string>(),
      line: 260000,
      reserve: g.reserve,
      productLine: g.line,
      disabled: new Map(),
      started: new Set(),
    }
    const session = {
      saveLoop: async () => {},
      watchFor: () => ({ unit: "", bytes: 0, steps: 0 }),
    } as unknown as Session
    const sent: string[] = []
    const meter = makeMetering({
      modelList: async () => ({ data: [] }),
      config: { ...defaults, meterPath: "weight.json" },
      log: () => {},
      state: state as never,
      session,
      directory: dir,
      notify: async (_sessionID, text) => {
        sent.push(text)
      },
    })
    const bytes = 466089 * 3.74
    await meter.weigh("session", loop, "portable-runtime", bytes, "test")
    expect(loop.state.weight.half).toBe(true)
    expect(loop.state.halfWarned).toBe(true)
    expect(sent).toHaveLength(1)
    expect(sent[0]).toContain("at least half")
    const written = readMeterFile(join(dir, "weight.json"))
    expect(written?.half).toBe(true)
    await meter.weigh("session", loop, "portable-runtime", bytes, "test")
    expect(sent).toHaveLength(1)
    expect(loop.state.weight.half).toBe(true)
  })
})
