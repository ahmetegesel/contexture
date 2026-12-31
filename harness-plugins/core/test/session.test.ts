import { describe, expect, test } from "bun:test"
import { loopKey, recallLoop, recallUnit, rememberLoop, rememberUnit, sessionKey, type Store } from "../src/session"
import { Loop } from "../src/phase"

function store(seed: Record<string, string> = {}): Store & { rows: Map<string, string> } {
  const rows = new Map(Object.entries(seed))
  return {
    rows,
    async get(key) {
      return rows.get(key)
    },
    async set(key, value) {
      rows.set(key, value)
    },
  }
}

describe("the session to unit memory", () => {
  test("remembers one unit and restores it from a new process", async () => {
    const rows = store()
    expect(await rememberUnit(rows, "ses_1", "portable-runtime")).toBe("stored")
    expect(rows.rows.get(sessionKey("ses_1"))).toBe("portable-runtime")
    expect(await recallUnit(rows, "ses_1")).toBe("portable-runtime")
    expect(await recallUnit(rows, "ses_2")).toBeNull()
  })

  test("first load wins, and the same unit does not write again", async () => {
    const rows = store()
    await rememberUnit(rows, "ses_1", "portable-runtime")
    expect(await rememberUnit(rows, "ses_1", "portable-runtime")).toBe("existing-same")
    expect(await rememberUnit(rows, "ses_1", "other-unit")).toBe("existing-other")
    expect(await recallUnit(rows, "ses_1")).toBe("portable-runtime")
  })
})

describe("the loop state memory", () => {
  test("persists the phase, round, and sealed round for a restart", async () => {
    const rows = store()
    const loop = new Loop(
      { line: 1000, handoffSteps: 4, handoffTries: 1 },
      { phase: "handoff", round: 2, sealed: 1 },
    )
    await rememberLoop(rows, "ses_1", loop.state)
    expect(rows.rows.get(loopKey("ses_1"))).toContain('"phase":"handoff"')
    const restored = await recallLoop(rows, "ses_1")
    expect(restored?.phase).toBe("handoff")
    expect(restored?.round).toBe(2)
    expect(restored?.sealed).toBe(1)
  })

  test("a pre-migration loop row carrying an anchor still restores", async () => {
    const rows = store({
      [loopKey("ses_old")]: JSON.stringify({ phase: "waiting", round: 1, sealed: 0, anchor: "A9", stamps: 1 }),
    })
    const restored = await recallLoop(rows, "ses_old")
    expect(restored?.phase).toBe("waiting")
    expect(restored?.round).toBe(1)
  })

  test("a missing or malformed row restores nothing", async () => {
    const rows = store({ [loopKey("ses_bad")]: "{not json", [loopKey("ses_phase")]: '{"phase":"lost","round":1}' })
    expect(await recallLoop(rows, "ses_none")).toBeNull()
    expect(await recallLoop(rows, "ses_bad")).toBeNull()
    expect(await recallLoop(rows, "ses_phase")).toBeNull()
  })
})
