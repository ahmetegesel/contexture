import { describe, expect, test } from "bun:test"
import type { Session } from "../src/state"
import type { ToolSpec } from "../src/tool"
import { registerUnitTools } from "../src/unit"

const bench = (
  options: {
    held?: string | null
    lane?: string | null
    unit?: string | null
    code?: number
    watchOnly?: boolean
  } = {},
) => {
  const calls: string[][] = []
  const events: Array<{ event: string; data: Record<string, unknown> }> = []
  const names: string[] = []
  let tool: ToolSpec | null = null
  const session = {
    held: () => options.held ?? null,
    unitOf: async () => (options.unit === undefined ? "portable-runtime" : options.unit),
  } as unknown as Session
  registerUnitTools({
    session,
    run: async (args) => {
      calls.push(args)
      return { code: options.code ?? 0, stdout: "", stderr: "" }
    },
    log: (event, data) => events.push({ event, data: data ?? {} }),
    laneParent: () => options.lane ?? null,
    watchOnly: options.watchOnly ?? false,
    add: (spec) => {
      names.push(spec.name)
      if (spec.name === "unit_reopen") tool = spec as unknown as ToolSpec
    },
  })
  return { tool: tool as unknown as ToolSpec, names, calls, events }
}

describe("the reopen tool", () => {
  test("is offered only when the plugin acts; the load is offered in every mode", () => {
    expect(bench().names).toEqual(["unit_load", "unit_reopen", "unit_bootstrap"])
    expect(bench({ watchOnly: true }).names).toEqual(["unit_load"])
  })

  test("names the continuation and dictates no handoff", () => {
    const b = bench()
    expect(b.tool.name).toBe("unit_reopen")
    expect(b.tool.description).toContain("closed unit")
    expect(b.tool.description).toContain("unit_load")
    expect(b.tool.description).toContain("handoff's writes")
    expect(b.tool.description).not.toContain("period-end")
    expect(b.tool.description).toContain("unrelated")
    expect(b.tool.input.properties).toEqual({})
  })

  test("reopens the session's unit and points at the load and the handoff's writes", async () => {
    const b = bench()
    const result = await b.tool.execute({}, { sessionID: "session" })
    expect(b.calls).toEqual([["unit", "reopen", "portable-runtime"]])
    expect(result.content).toContain("is open")
    expect(result.content).toContain("unit_load")
    expect(result.content).toContain("handoff's writes")
    expect(result.content).not.toContain("period-end")
    expect(result.content).toContain("Do not call the handoff tool")
    expect(result.content).toContain("does not compact")
    expect(result.content).not.toContain("steps 1 to 3")
    expect(b.events.some((line) => line.event === "unit-reopen")).toBe(true)
  })

  test("a refused reopen names the exit code and writes nothing", async () => {
    const b = bench({ code: 1 })
    const result = await b.tool.execute({}, { sessionID: "session" })
    expect(result.content).toContain("Refused")
    expect(result.content).toContain("exit code 1")
    expect(result.content).not.toContain("is open")
    expect(b.calls).toHaveLength(1)
    expect(b.events.some((line) => line.event === "unit-reopen-refused" && line.data.code === 1)).toBe(true)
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
    expect(heldResult.content).toContain("session is held")
    expect(heldResult.content).toContain("text-boot")
    expect(heldResult.content).toContain("boot")
    expect(heldResult.content).not.toContain("not running")
    expect(held.calls).toHaveLength(0)

    const lane = bench({ lane: "parent" })
    const laneResult = await lane.tool.execute({}, { sessionID: "session" })
    expect(laneResult.content).toContain("lane")
    expect(lane.calls).toHaveLength(0)
  })
})
