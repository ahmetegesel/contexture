import { describe, expect, test } from "bun:test"
import { Loop } from "../../core/src/phase"
import { registerHandoff } from "../src/handoff"
import type { LoopRuntime } from "../src/loop"
import type { Session } from "../src/state"

const limits = { line: 1000, handoffSteps: 4, handoffTries: 1 }

interface Tool {
  name: string
  description: string
  input: { type: "object"; properties: Record<string, unknown>; additionalProperties: false }
  options?: { codemode?: boolean; namespace?: string }
  execute: (
    input: Record<string, never>,
    toolContext: { sessionID: string },
  ) => Promise<{ content: string }>
}

const bench = (hash: string | null) => {
  const loop = new Loop(limits)
  loop.observe(1200, "tool-calls")
  loop.setBaseline("baseline-hash")
  loop.request()
  loop.orderIdentity("msg_order_1", "<record-order>write</record-order>")
  const events: Array<{ event: string; data: Record<string, unknown> }> = []
  let seals = 0
  let fetched = 0
  const session = {
    loopFor: async () => loop,
    unitOf: async () => "portable-runtime",
    saveLoop: async () => {},
    held: () => null,
  } as unknown as Session
  const runtime = {
    recordHash: async () => {
      fetched += 1
      return hash === null ? null : { hash, pages: 19 }
    },
    sealRound: async () => {
      seals += 1
      return { anchor: "A2" }
    },
    stopOnStorageError: async () => {},
  } as unknown as LoopRuntime
  let tool: Tool | null = null
  registerHandoff({
    session,
    loop: runtime,
    log: (event, data) => events.push({ event, data: data ?? {} }),
    add: (spec) => {
      tool = spec as unknown as Tool
    },
  })
  return {
    loop,
    tool: tool as Tool,
    events,
    seals: () => seals,
    fetched: () => fetched,
  }
}

describe("the handoff tool", () => {
  test("the tool names the handoff, dictates no entry, and its no-open refusal names the command", async () => {
    const b = bench("baseline-hash")
    expect(b.tool.name).toBe("handoff")
    expect(b.tool.options).toEqual({ codemode: false, namespace: "contexture" })
    expect(b.tool.description).toContain("contexture_handoff")
    expect(b.tool.description.toLowerCase()).toContain("handoff")
    expect(b.tool.description.toLowerCase()).not.toContain("entry")
    expect(b.tool.input.properties).toEqual({})
    const waiting = bench("baseline-hash")
    waiting.loop.state.phase = "waiting"
    const result = await waiting.tool.execute({}, { sessionID: "session" })
    expect(result.content).toContain("no handoff is open")
    expect(result.content).toContain("/handoff")
  })

  test("an unchanged hash accepts too, since a closed unit can never move it and an idle sweep may write nothing", async () => {
    const b = bench("baseline-hash")
    // The record did not move: a closed unit refuses every write, and an idle
    // unit's handoff sweep may have nothing to write. The handoff still ends
    // here and the plugin compacts; the next period boots from the record.
    const result = await b.tool.execute({}, { sessionID: "session" })
    expect(result.content).toContain("Handoff recorded")
    expect(b.seals()).toBe(1)
    expect(b.fetched()).toBe(1)
    expect(b.loop.state.phase).toBe("handed")
    const check = b.events.find((line) => line.event === "handoff-check")
    expect(check?.data.changed).toBe(false)
    expect(check?.data.fresh).toBe(check?.data.baseline)
    expect(b.events.some((line) => line.event === "handoff-refused")).toBe(false)
    const accepted = b.events.find((line) => line.event === "handoff-accepted")
    expect(accepted?.data.changed).toBe(false)
  })

  test("a changed hash accepts, checks the pages whole, and seals the round", async () => {
    const b = bench("written-hash")
    const result = await b.tool.execute({}, { sessionID: "session" })
    expect(result.content).toContain("Handoff recorded")
    expect(b.seals()).toBe(1)
    expect(b.loop.state.phase).toBe("handed")
    expect(b.loop.state.entry).toBe("")
    const check = b.events.find((line) => line.event === "handoff-check")
    expect(check?.data.baseline).toBe("baseline-hash")
    expect(check?.data.fresh).toBe("written-hash")
    expect(check?.data.changed).toBe(true)
    expect(check?.data.pages).toBe(19)
  })

  test("refuses when no baseline was kept, before any fetch", async () => {
    const b = bench("written-hash")
    b.loop.state.recordHash = ""
    const result = await b.tool.execute({}, { sessionID: "session" })
    expect(result.content).toContain("no record baseline")
    expect(b.fetched()).toBe(0)
    expect(b.seals()).toBe(0)
  })

  test("refuses when the fresh fetch fails", async () => {
    const b = bench(null)
    const result = await b.tool.execute({}, { sessionID: "session" })
    expect(result.content).toContain("could not be fetched")
    expect(b.seals()).toBe(0)
    expect(b.events.some((line) => line.event === "handoff-refused" && line.data.reason === "record-fetch-failed")).toBe(true)
  })

  test("a second call after acceptance is idempotent and does not seal twice", async () => {
    const b = bench("written-hash")
    await b.tool.execute({}, { sessionID: "session" })
    const again = await b.tool.execute({}, { sessionID: "session" })
    expect(again.content).toContain("already recorded")
    expect(b.seals()).toBe(1)
  })
})
