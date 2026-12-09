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
    expect(b.tool.description.toLowerCase()).toContain("handoff")
    expect(b.tool.description.toLowerCase()).not.toContain("entry")
    expect(b.tool.input.properties).toEqual({})
    const waiting = bench("baseline-hash")
    waiting.loop.state.phase = "waiting"
    const result = await waiting.tool.execute({}, { sessionID: "session" })
    expect(result.content).toContain("no handoff is open")
    expect(result.content).toContain("/handoff")
  })

  test("a failed record command leaves the hash equal and the tool refuses with what to write", async () => {
    const b = bench("baseline-hash")
    // The agent's record command exits non zero and writes nothing, so the
    // fresh fetch returns the same pages and the baseline hash is unchanged.
    const failedRecord = async () => ({ code: 1, stdout: "", stderr: "record refused" })
    const record = await failedRecord()
    expect(record.code).not.toBe(0)
    const result = await b.tool.execute({}, { sessionID: "session" })
    expect(result.content).toContain("Refused")
    expect(result.content).toContain("nothing was written")
    expect(result.content).toContain("Write the handoff the law asks for")
    expect(result.content).not.toContain("ctx run ctx unit record")
    expect(b.seals()).toBe(0)
    expect(b.fetched()).toBe(1)
    expect(b.loop.state.phase).toBe("handoff")
    const check = b.events.find((line) => line.event === "handoff-check")
    expect(check?.data.changed).toBe(false)
    expect(check?.data.fresh).toBe(check?.data.baseline)
    expect(b.events.some((line) => line.event === "handoff-refused" && line.data.reason === "unchanged-hash")).toBe(true)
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
