import { describe, expect, test } from "bun:test"
import { registerLoad } from "../src/load"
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

const page = (text: string) => ({ code: 0, stdout: text + "\n", stderr: "" })

const script = () =>
  new Map<string, { code: number; stdout: string; stderr: string }>([
    ["unit load portable-runtime", page("page one")],
    ["unit load portable-runtime 2", page("page two")],
    ["unit load portable-runtime 3", { code: 1, stdout: "", stderr: "no more pages" }],
  ])

const bench = (
  options: { unit?: string | null; parent?: string | null; parentUnit?: string | null } = {},
  pages = script(),
) => {
  const calls: string[][] = []
  const events: Array<{ event: string; data: Record<string, unknown> }> = []
  let tool: Tool | null = null
  const session = {
    unitOf: async (sessionID: string) =>
      sessionID === "session" ? (options.unit === undefined ? "portable-runtime" : options.unit) : (options.parentUnit ?? null),
  } as unknown as Session
  registerLoad({
    session,
    run: async (args) => {
      calls.push(args)
      const key = args.join(" ")
      return pages.get(key) ?? { code: 0, stdout: key + "\n", stderr: "" }
    },
    log: (event, data) => events.push({ event, data: data ?? {} }),
    laneParent: (sessionID) => (sessionID === "session" ? (options.parent ?? null) : null),
    add: (spec) => {
      tool = spec as unknown as Tool
    },
  })
  return { tool: tool as Tool, calls, events }
}

describe("the load tool", () => {
  test("returns every page joined in one result", async () => {
    const b = bench()
    const result = await b.tool.execute({}, { sessionID: "session" })
    expect(result.content).toBe("page one\npage two\n")
    expect(b.calls).toEqual([
      ["unit", "load", "portable-runtime"],
      ["unit", "load", "portable-runtime", "2"],
      ["unit", "load", "portable-runtime", "3"],
    ])
    const logged = b.events.find((line) => line.event === "load")
    expect(logged?.data.pages).toBe(2)
    expect(logged?.data.code).toBe(1)
  })

  test("describes the one call and where to use it", () => {
    const b = bench()
    expect(b.tool.name).toBe("unit_load")
    expect(b.tool.description).toContain("one call")
    expect(b.tool.description).toContain("joined")
    expect(b.tool.description).toContain("reopening")
    expect(b.tool.description).toContain("mid-period")
    expect(b.tool.input.properties).toEqual({})
  })

  test("a failed first page refuses and reads no page two", async () => {
    const pages = script()
    pages.set("unit load portable-runtime", { code: 1, stdout: "", stderr: "no record\n" })
    const b = bench({}, pages)
    const result = await b.tool.execute({}, { sessionID: "session" })
    expect(result.content).toContain("could not be loaded")
    expect(result.content).toContain("exit code 1")
    expect(b.calls).toHaveLength(1)
    expect(b.events.some((line) => line.event === "load-refused")).toBe(true)
  })

  test("no unit refuses before any call", async () => {
    const b = bench({ unit: null })
    const result = await b.tool.execute({}, { sessionID: "session" })
    expect(result.content).toContain("no unit")
    expect(b.calls).toHaveLength(0)
  })

  test("a lane reads its parent's unit", async () => {
    const b = bench({ unit: null, parent: "parent", parentUnit: "portable-runtime" })
    const result = await b.tool.execute({}, { sessionID: "session" })
    expect(result.content).toContain("page one")
    expect(b.calls[0]).toEqual(["unit", "load", "portable-runtime"])
  })
})
