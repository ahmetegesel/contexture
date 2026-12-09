import { describe, expect, test } from "bun:test"
import { registerReopen } from "../src/reopen"
import type { Session } from "../src/state"

interface Tool {
  name: string
  description: string
  input: { type: "object"; properties: Record<string, unknown>; additionalProperties: false }
  execute: (
    input: Record<string, never>,
    toolContext: { sessionID: string },
  ) => Promise<{ content: string }>
}

const bench = (
  options: { held?: string | null; lane?: string | null; unit?: string | null; code?: number } = {},
) => {
  const calls: string[][] = []
  const events: Array<{ event: string; data: Record<string, unknown> }> = []
  let tool: Tool | null = null
  const session = {
    held: () => options.held ?? null,
    unitOf: async () => (options.unit === undefined ? "portable-runtime" : options.unit),
  } as unknown as Session
  registerReopen({
    session,
    run: async (args) => {
      calls.push(args)
      return { code: options.code ?? 0, stdout: "", stderr: "" }
    },
    log: (event, data) => events.push({ event, data: data ?? {} }),
    laneParent: () => options.lane ?? null,
    add: (spec) => {
      tool = spec as unknown as Tool
    },
  })
  return { tool: tool as Tool, calls, events }
}

describe("the reopen tool", () => {
  test("names the continuation and dictates no handoff", () => {
    const b = bench()
    expect(b.tool.name).toBe("unit_reopen")
    expect(b.tool.description).toContain("closed unit")
    expect(b.tool.description).toContain("unit_load")
    expect(b.tool.description).toContain("period-end")
    expect(b.tool.description).toContain("unrelated")
    expect(b.tool.input.properties).toEqual({})
  })

  test("reopens the session's unit and points at the load and the period-end writes", async () => {
    const b = bench()
    const result = await b.tool.execute({}, { sessionID: "session" })
    expect(b.calls).toEqual([["unit", "reopen", "portable-runtime"]])
    expect(result.content).toContain("is open")
    expect(result.content).toContain("unit_load")
    expect(result.content).toContain("period-end")
    expect(result.content).toContain("Do not call the handoff tool")
    expect(result.content).toContain("does not compact")
    expect(b.events.some((line) => line.event === "reopen")).toBe(true)
  })

  test("a refused reopen names the exit code and writes nothing", async () => {
    const b = bench({ code: 1 })
    const result = await b.tool.execute({}, { sessionID: "session" })
    expect(result.content).toContain("Refused")
    expect(result.content).toContain("exit code 1")
    expect(result.content).not.toContain("is open")
    expect(b.calls).toHaveLength(1)
    expect(b.events.some((line) => line.event === "reopen-refused" && line.data.code === 1)).toBe(true)
  })

  test("no unit refuses before any call", async () => {
    const b = bench({ unit: null })
    const result = await b.tool.execute({}, { sessionID: "session" })
    expect(result.content).toContain("no unit")
    expect(b.calls).toHaveLength(0)
  })

  test("a held session and a lane refuse before any call", async () => {
    const held = bench({ held: "text-boot" })
    const heldResult = await held.tool.execute({}, { sessionID: "session" })
    expect(heldResult.content).toContain("not running")
    expect(held.calls).toHaveLength(0)

    const lane = bench({ lane: "parent" })
    const laneResult = await lane.tool.execute({}, { sessionID: "session" })
    expect(laneResult.content).toContain("lane")
    expect(lane.calls).toHaveLength(0)
  })
})
