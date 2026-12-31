import { describe, expect, test } from "bun:test"
import { Loop } from "../../core/src/phase"
import type { Session } from "../src/state"
import type { ToolSpec } from "../src/tool"
import { registerUnitTools } from "../src/unit"

const bench = (
  options: {
    held?: string | null
    lane?: string | null
    mapped?: string | null
    bootstrapCode?: number
    loadCode?: number
    updateCode?: number
  } = {},
) => {
  const calls: string[][] = []
  const events: Array<{ event: string; data: Record<string, unknown> }> = []
  const maps: string[] = []
  const remaps: string[] = []
  const loop = new Loop({ line: 1000, handoffSteps: 4, handoffTries: 1 })
  let tool: ToolSpec | null = null
  const session = {
    held: () => options.held ?? null,
    unitOf: async () => options.mapped ?? null,
    map: async (_sessionID: string, unit: string) => {
      maps.push(unit)
      return "stored"
    },
    remap: async (_sessionID: string, unit: string) => {
      remaps.push(unit)
      return "remapped"
    },
    loopFor: async () => loop,
    saveLoop: async () => {},
  } as unknown as Session
  registerUnitTools({
    session,
    run: async (args) => {
      calls.push(args)
      if (args[0] === "unit" && args[1] === "begin") {
        return { code: options.bootstrapCode ?? 0, stdout: "", stderr: "" }
      }
      if (args[0] === "unit" && args[1] === "update") {
        return { code: options.updateCode ?? 0, stdout: "", stderr: "" }
      }
      if (args[0] === "unit" && args[1] === "load") {
        return { code: options.loadCode ?? 0, stdout: "page one\n", stderr: "" }
      }
      return { code: 0, stdout: args.join(" ") + "\n", stderr: "" }
    },
    log: (event, data) => events.push({ event, data: data ?? {} }),
    laneParent: () => options.lane ?? null,
    watchOnly: false,
    add: (spec) => {
      if (spec.name === "unit_bootstrap") tool = spec
    },
  })
  return { tool: tool as unknown as ToolSpec, calls, events, maps, remaps, loop }
}

describe("the bootstrap tool", () => {
  test("names the create and the load and declares its input", () => {
    const b = bench()
    expect(b.tool.name).toBe("unit_bootstrap")
    expect(b.tool.description).toContain("Create")
    expect(b.tool.description).toContain("one call")
    expect(b.tool.description).toContain("ctx unit begin")
    expect(b.tool.description).toContain("switch")
    expect(b.tool.input.required).toEqual(["unit", "objective"])
    expect(Object.keys(b.tool.input.properties)).toEqual(["unit", "objective", "repos", "switch"])
    expect(b.tool.input.additionalProperties).toBe(false)
  })

  test("creates the unit, maps the session, and returns the first page", async () => {
    const b = bench()
    const result = await b.tool.execute(
      { unit: "new-unit", objective: "Do the new thing", repos: "repo-a,repo-b" },
      { sessionID: "session" },
    )
    expect(b.calls).toEqual([
      ["unit", "begin", "new-unit", "--objective=Do the new thing"],
      ["unit", "update", "new-unit", "--part=repos", "--set=repo-a,repo-b", "--changed=repos given at creation"],
      ["unit", "load", "new-unit"],
    ])
    expect(b.maps).toEqual(["new-unit"])
    expect(b.remaps).toEqual([])
    expect(result.content).toBe("page one\n")
    expect(b.events.some((line) => line.event === "unit-bootstrap" && line.data.unit === "new-unit")).toBe(true)
  })

  test("leaves the repos update out when repos is empty", async () => {
    const b = bench()
    await b.tool.execute({ unit: "new-unit", objective: "Do the new thing" }, { sessionID: "session" })
    expect(b.calls).toEqual([
      ["unit", "begin", "new-unit", "--objective=Do the new thing"],
      ["unit", "load", "new-unit"],
    ])
  })

  test("a refused repos update names the exit code and reads no load", async () => {
    const b = bench({ updateCode: 1 })
    const result = await b.tool.execute(
      { unit: "new-unit", objective: "Do the new thing", repos: "repo-a" },
      { sessionID: "session" },
    )
    expect(result.content).toContain("repos could not be set")
    expect(result.content).toContain("exit code 1")
    expect(b.calls).toHaveLength(2)
    expect(b.maps).toHaveLength(0)
    expect(b.events.some((line) => line.event === "unit-bootstrap-repos-refused" && line.data.code === 1)).toBe(true)
  })

  test("a session that already has a unit refuses without switch", async () => {
    const b = bench({ mapped: "old-unit" })
    const result = await b.tool.execute({ unit: "new-unit", objective: "Do the new thing" }, { sessionID: "session" })
    expect(result.content).toContain("already has a unit")
    expect(result.content).toContain("old-unit")
    expect(result.content).toContain("switch")
    expect(b.calls).toHaveLength(0)
    expect(b.remaps).toHaveLength(0)
  })

  test("a switch moves the mapping, starts the loop over, and loads the new unit", async () => {
    const b = bench({ mapped: "old-unit" })
    b.loop.adopted(4)
    b.loop.state.round = 2
    const result = await b.tool.execute(
      { unit: "new-unit", objective: "Start the new work", switch: true },
      { sessionID: "session" },
    )
    expect(b.calls).toEqual([
      ["unit", "begin", "new-unit", "--objective=Start the new work"],
      ["unit", "load", "new-unit"],
    ])
    expect(b.maps).toEqual([])
    expect(b.remaps).toEqual(["new-unit"])
    expect(result.content).toBe("page one\n")
    expect(b.loop.state.phase).toBe("waiting")
    expect(b.loop.state.round).toBe(0)
    expect(b.loop.state.period).toBe(0)
    expect(b.events.some((line) => line.event === "unit-bootstrap" && line.data.switched === true)).toBe(true)
  })

  test("a switch to the unit the session already has refuses", async () => {
    const b = bench({ mapped: "new-unit" })
    const result = await b.tool.execute({ unit: "new-unit", objective: "Do it", switch: true }, { sessionID: "session" })
    expect(result.content).toContain("already has this unit")
    expect(b.calls).toHaveLength(0)
  })

  test("a missing slug or objective refuses before any call", async () => {
    const b = bench()
    const result = await b.tool.execute({ unit: "new-unit", objective: "  " }, { sessionID: "session" })
    expect(result.content).toContain("needs a slug and an objective")
    expect(b.calls).toHaveLength(0)
  })

  test("a held session and a lane refuse before any call", async () => {
    const held = bench({ held: "text-boot" })
    const heldResult = await held.tool.execute({ unit: "new-unit", objective: "Do it" }, { sessionID: "session" })
    expect(heldResult.content).toContain("session is held")
    expect(heldResult.content).toContain("text-boot")
    expect(heldResult.content).toContain("boot")
    expect(heldResult.content).not.toContain("not running")
    expect(held.calls).toHaveLength(0)

    const lane = bench({ lane: "parent" })
    const laneResult = await lane.tool.execute({ unit: "new-unit", objective: "Do it" }, { sessionID: "session" })
    expect(laneResult.content).toContain("lane")
    expect(lane.calls).toHaveLength(0)
  })

  test("a refused create names the exit code and reads no page", async () => {
    const b = bench({ bootstrapCode: 1 })
    const result = await b.tool.execute({ unit: "new-unit", objective: "Do it" }, { sessionID: "session" })
    expect(result.content).toContain("could not be created")
    expect(result.content).toContain("exit code 1")
    expect(b.calls).toHaveLength(1)
    expect(b.maps).toHaveLength(0)
    expect(b.events.some((line) => line.event === "unit-bootstrap-refused" && line.data.code === 1)).toBe(true)
  })

  test("a refused first load leaves the session mapped and names the exit code", async () => {
    const b = bench({ loadCode: 1 })
    const result = await b.tool.execute({ unit: "new-unit", objective: "Do it" }, { sessionID: "session" })
    expect(result.content).toContain("created but its record could not be loaded")
    expect(result.content).toContain("exit code 1")
    expect(b.calls).toHaveLength(2)
    expect(b.maps).toEqual(["new-unit"])
    expect(b.events.some((line) => line.event === "unit-bootstrap-load-refused" && line.data.code === 1)).toBe(true)
  })
})
