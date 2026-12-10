import { describe, expect, test } from "bun:test"
import * as lines from "../../core/src/lines"
import { Loop } from "../../core/src/phase"
import { registerCommand, type CommandSpec } from "../src/command"
import type { LoopRuntime } from "../src/loop"
import type { Session } from "../src/state"

const limits = { line: 1000, handoffSteps: 24, handoffTries: 1 }
const body = "handoff\n\nhand off in round {round}"

interface Bench {
  spec: CommandSpec
  loop: Loop
  sent: Array<{ text: string; step: string }>
  events: Array<{ event: string; data: Record<string, unknown> }>
}

const bench = (
  options: {
    watchOnly?: boolean
    laneOf?: (sessionID: string) => string | null
    held?: (sessionID: string) => string | null
    unitOf?: (sessionID: string) => Promise<string | null>
    state?: Partial<ConstructorParameters<typeof Loop>[1]>
  } = {},
): Bench => {
  const loop = new Loop(limits, options.state ?? {})
  const sent: Array<{ text: string; step: string }> = []
  const events: Array<{ event: string; data: Record<string, unknown> }> = []
  const specs: CommandSpec[] = []
  const session = {
    unitOf: options.unitOf ?? (async () => "unit"),
    loopFor: async () => loop,
    saveLoop: async () => {},
    held: options.held ?? (() => null),
  } as unknown as Session
  const runtime = {
    recordHash: async () => ({ hash: "baseline", pages: 3 }),
  } as unknown as LoopRuntime
  registerCommand({
    session,
    loop: runtime,
    log: (event, data) => events.push({ event, data: data ?? {} }),
    watchOnly: options.watchOnly ?? false,
    laneOf: options.laneOf ?? (() => null),
    order: async (unit, round) => lines.order(body, unit, round),
    send: async (_sessionID, text, step) => {
      sent.push({ text, step })
      return "msg_" + sent.length
    },
    add: (spec) => specs.push(spec),
  })
  return { spec: specs[0], loop, sent, events }
}

describe("the /handoff command", () => {
  test("it opens the handoff with the record hash kept and serves the crossing's order bytes", async () => {
    const b = bench()
    await b.spec.execute({ sessionID: "session" })
    expect(b.loop.state.phase).toBe("handoff")
    expect(b.loop.state.round).toBe(1)
    expect(b.loop.state.recordHash).toBe("baseline")
    expect(b.loop.state.orderServed).toBe("idle")
    expect(b.loop.state.continuationDue).toBe(false)
    expect(b.loop.state.handoffDone).toBe(false)
    expect(b.sent).toHaveLength(1)
    expect(b.sent[0].step).toBe("order")

    const crossing = new Loop(limits)
    crossing.observe(1200, "tool-calls")
    crossing.setBaseline("baseline")
    crossing.request()
    const crossingOrder = lines.order(body, "unit", crossing.state.round)
    expect(b.sent[0].text).toBe(crossingOrder)
    expect(b.events.some((line) => line.event === "command-opened")).toBe(true)
  })

  test("the text after the command is kept for the fresh period's first message", async () => {
    const b = bench()
    await b.spec.execute({ sessionID: "session", prompt: { text: "continue with the fix" } })
    expect(b.loop.state.manualMessage).toBe("continue with the fix")
    expect(b.sent[0].step).toBe("order")
    const opened = b.events.find((line) => line.event === "command-opened")
    expect(opened?.data.message).toBe(true)
    expect(opened?.data.messageBytes).toBe(Buffer.byteLength("continue with the fix"))
  })

  test("watch only acts on nothing and says why in one line", async () => {
    const b = bench({ watchOnly: true })
    await b.spec.execute({ sessionID: "session" })
    expect(b.loop.state.phase).toBe("waiting")
    expect(b.loop.state.round).toBe(0)
    expect(b.sent).toHaveLength(1)
    expect(b.sent[0].step).toBe("command-refused")
    expect(b.sent[0].text).toContain("watch-only mode")
  })

  test("a lane acts on nothing and says why in one line", async () => {
    const b = bench({ laneOf: () => "parent" })
    await b.spec.execute({ sessionID: "session" })
    expect(b.loop.state.phase).toBe("waiting")
    expect(b.sent[0].text).toContain("This is a lane")
  })

  test("a held session acts on nothing and says why in one line", async () => {
    const b = bench({ held: () => "text-boot" })
    await b.spec.execute({ sessionID: "session" })
    expect(b.loop.state.phase).toBe("waiting")
    expect(b.sent[0].text).toContain("session is held")
    expect(b.sent[0].text).toContain("text-boot")
    expect(b.sent[0].text).not.toContain("not running")
  })

  test("an open handoff acts on nothing and says why in one line", async () => {
    const b = bench({ state: { phase: "handoff", round: 2 } })
    await b.spec.execute({ sessionID: "session" })
    expect(b.loop.state.phase).toBe("handoff")
    expect(b.loop.state.round).toBe(2)
    expect(b.sent[0].text).toContain("already open")
  })

  test("a session with no unit acts on nothing and says why in one line", async () => {
    const b = bench({ unitOf: async () => null })
    await b.spec.execute({ sessionID: "session" })
    expect(b.loop.state.phase).toBe("waiting")
    expect(b.sent[0].text).toContain("No unit is mapped")
  })
})
