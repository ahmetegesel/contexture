import { describe, expect, test } from "bun:test"
import { CONTINUATION_LINE } from "../../core/src/lines"
import { Loop } from "../../core/src/phase"
import { defaults } from "../src/config"
import type { PluginContext } from "../src/deps"
import { COMMAND_TEXT_PREFIX, makeLoop } from "../src/loop"
import type { ReplayRuntime } from "../src/replay"
import type { Session } from "../src/state"

const limits = { line: 1000, handoffSteps: 4, handoffTries: 1 }

const midTurn = () => {
  const loop = new Loop(limits)
  loop.observe(1200, "tool-calls")
  loop.setBaseline("before")
  loop.request()
  loop.orderIdentity("msg_order_1", "<record-order>write</record-order>")
  loop.handoff("2026-12-06-event-1")
  loop.idle()
  loop.compactionRequested()
  loop.compacted()
  return loop
}

const bench = (loop: Loop, duringSave?: () => void) => {
  const sent: string[] = []
  const events: Array<{ event: string; data: Record<string, unknown> }> = []
  const ctx = {
    storage: { get: async () => undefined, set: async () => {} },
    session: {
      synthetic: async (input: { text: string }) => {
        sent.push(input.text)
        return { id: "msg_sent_" + sent.length }
      },
      context: async () => [],
      compact: async () => {},
    },
    model: { list: async () => ({ data: [] }) },
  } as unknown as PluginContext
  const replay = {
    place: async () => null,
    observeLoad: async () => {},
    buildNext: async () => null,
    recordHash: async () => null,
    stored: async () => null,
  } as unknown as ReplayRuntime
  const session = {
    unitOf: async () => "portable-runtime",
    map: async () => "stored",
    loopFor: async () => loop,
    saveLoop: async () => {
      duringSave?.()
    },
    watchFor: () => ({ unit: "", anchor: "", bytes: 0, steps: 0 }),
    held: () => null,
  } as unknown as Session
  const runtime = makeLoop({
    ctx,
    config: { ...defaults, unit: "portable-runtime" },
    run: async () => ({ code: 0, stdout: "", stderr: "" }),
    replay,
    log: (event, data) => events.push({ event, data: data ?? {} }),
    session,
  })
  return { runtime, sent, events }
}

describe("the seal after a kill", () => {
  test("a prepared period is adopted with no build and no second stamp", async () => {
    const prepared = {
      version: 1 as const,
      unit: "portable-runtime",
      period: 2,
      round: 1,
      start: "compaction" as const,
      complete: true,
      prefix: 0,
      replay: "[]",
      bytes: 2,
      hash: "prepared-hash",
      recordHash: "prepared-record",
      sealedHash: "prepared-sealed",
      pages: 1,
      steps: 1,
      builtAt: "2026-12-06T00:00:00.000Z",
      stamped: true,
      loadCall: "",
      anchor: "A7",
    }
    let builds = 0
    let saves = 0
    const loop = new Loop(limits)
    loop.state.phase = "handed"
    loop.state.round = 1
    loop.state.sealed = 0
    loop.state.period = 1
    const runtime = makeLoop({
      ctx: {} as PluginContext,
      config: { ...defaults, unit: "portable-runtime" },
      run: async () => ({ code: 0, stdout: "", stderr: "" }),
      replay: {
        stored: async () => prepared,
        recordHash: async () => ({ hash: "prepared-sealed", pages: 1 }),
        buildNext: async () => {
          builds += 1
          return null
        },
      } as unknown as ReplayRuntime,
      log: () => {},
      session: {
        unitOf: async () => "portable-runtime",
        saveLoop: async () => {
          saves += 1
        },
      } as unknown as Session,
    })
    const result = await runtime.sealRound("session", loop, "handoff-tool")
    expect(result.anchor).toBe("A7")
    expect(builds).toBe(0)
    expect(saves).toBe(1)
    expect(loop.state.sealed).toBe(1)
  })

  test("an unstamped prepared period is adopted on its sealed hash, with no build and no stamp", async () => {
    const prepared = {
      version: 1 as const,
      unit: "portable-runtime",
      period: 2,
      round: 1,
      start: "compaction" as const,
      complete: true,
      prefix: 0,
      replay: "[]",
      bytes: 2,
      hash: "prepared-hash",
      recordHash: "prepared-record",
      sealedHash: "prepared-record",
      pages: 1,
      steps: 1,
      builtAt: "2026-12-06T00:00:00.000Z",
      stamped: false,
      loadCall: "",
      anchor: "A7",
    }
    const next = { ...prepared, period: 3, hash: "next-hash", anchor: "A9" }
    let builds = 0
    let saves = 0
    const loop = new Loop(limits)
    loop.state.phase = "handed"
    loop.state.round = 1
    loop.state.sealed = 0
    loop.state.period = 1
    const runtime = makeLoop({
      ctx: {} as PluginContext,
      config: { ...defaults, unit: "portable-runtime" },
      run: async () => ({ code: 0, stdout: "", stderr: "" }),
      replay: {
        stored: async () => prepared,
        recordHash: async () => ({ hash: "prepared-record", pages: 1 }),
        buildNext: async () => {
          builds += 1
          return next
        },
      } as unknown as ReplayRuntime,
      log: () => {},
      session: {
        unitOf: async () => "portable-runtime",
        saveLoop: async () => {
          saves += 1
        },
      } as unknown as Session,
    })
    const result = await runtime.sealRound("session", loop, "handoff-tool")
    expect(result.anchor).toBe("A7")
    expect(builds).toBe(0)
    expect(saves).toBe(1)
    expect(loop.state.sealed).toBe(1)
    expect(loop.state.period).toBe(2)
  })

  test("a stale prepared period is rebuilt when the record moved since the kill", async () => {
    const prepared = {
      version: 1 as const,
      unit: "portable-runtime",
      period: 2,
      round: 1,
      start: "compaction" as const,
      complete: true,
      prefix: 0,
      replay: "[]",
      bytes: 2,
      hash: "prepared-hash",
      recordHash: "prepared-record",
      sealedHash: "prepared-sealed",
      pages: 1,
      steps: 1,
      builtAt: "2026-12-06T00:00:00.000Z",
      stamped: true,
      loadCall: "",
      anchor: "A7",
    }
    const next = { ...prepared, period: 3, round: 1, hash: "next-hash", recordHash: "fresh-record", sealedHash: "next-sealed", anchor: "A9" }
    let builds = 0
    let hashed = 0
    const events: Array<{ event: string; data: Record<string, unknown> }> = []
    const loop = new Loop(limits)
    loop.state.phase = "waiting"
    loop.state.round = 1
    loop.state.sealed = 1
    loop.state.period = 1
    const runtime = makeLoop({
      ctx: {} as PluginContext,
      config: { ...defaults, unit: "portable-runtime" },
      run: async () => ({ code: 0, stdout: "", stderr: "" }),
      replay: {
        stored: async () => prepared,
        recordHash: async () => {
          hashed += 1
          return { hash: "fresh-record", pages: 1 }
        },
        buildNext: async () => {
          builds += 1
          return next
        },
      } as unknown as ReplayRuntime,
      log: (event, data) => events.push({ event, data: data ?? {} }),
      session: {
        unitOf: async () => "portable-runtime",
        saveLoop: async () => {},
      } as unknown as Session,
    })
    const result = await runtime.sealRound("session", loop, "handoff-tool", { force: true })
    expect(hashed).toBe(1)
    expect(builds).toBe(1)
    expect(result.anchor).toBe("A9")
    expect(loop.state.period).toBe(3)
    const rebuilt = events.find((line) => line.event === "seal-rebuilt")
    expect(rebuilt?.data.preparedSealedHash).toBe("prepared-sealed")
    expect(rebuilt?.data.freshRecordHash).toBe("fresh-record")
    expect(events.some((line) => line.event === "seal-adopted")).toBe(false)
  })

  test("a prepared period is rebuilt when the record cannot be fetched for the check", async () => {
    const prepared = {
      version: 1 as const,
      unit: "portable-runtime",
      period: 2,
      round: 1,
      start: "compaction" as const,
      complete: true,
      prefix: 0,
      replay: "[]",
      bytes: 2,
      hash: "prepared-hash",
      recordHash: "prepared-record",
      sealedHash: "prepared-sealed",
      pages: 1,
      steps: 1,
      builtAt: "2026-12-06T00:00:00.000Z",
      stamped: true,
      loadCall: "",
      anchor: "A7",
    }
    const next = { ...prepared, period: 3, hash: "next-hash", anchor: "A9" }
    let builds = 0
    const loop = new Loop(limits)
    loop.state.phase = "handed"
    loop.state.round = 1
    loop.state.sealed = 0
    loop.state.period = 1
    const runtime = makeLoop({
      ctx: {} as PluginContext,
      config: { ...defaults, unit: "portable-runtime" },
      run: async () => ({ code: 0, stdout: "", stderr: "" }),
      replay: {
        stored: async () => prepared,
        recordHash: async () => null,
        buildNext: async () => {
          builds += 1
          return next
        },
      } as unknown as ReplayRuntime,
      log: () => {},
      session: {
        unitOf: async () => "portable-runtime",
        saveLoop: async () => {},
      } as unknown as Session,
    })
    const result = await runtime.sealRound("session", loop, "handoff-tool")
    expect(builds).toBe(1)
    expect(result.anchor).toBe("A9")
  })

  test("a period already placed at a no-order compaction is not adopted by the next round", async () => {
    const current = {
      version: 1 as const,
      unit: "portable-runtime",
      period: 3,
      round: 1,
      start: "compaction" as const,
      complete: true,
      prefix: 0,
      replay: "[]",
      bytes: 2,
      hash: "current-hash",
      recordHash: "current-record",
      pages: 1,
      steps: 1,
      builtAt: "2026-12-06T00:00:00.000Z",
      stamped: true,
      loadCall: "",
      anchor: "A7",
    }
    const next = { ...current, period: 4, round: 2, hash: "next-hash", anchor: "A9" }
    let builds = 0
    const loop = new Loop(limits)
    loop.state.phase = "handoff"
    loop.state.round = 2
    loop.state.sealed = 1
    loop.state.period = 3
    const runtime = makeLoop({
      ctx: {} as PluginContext,
      config: { ...defaults, unit: "portable-runtime" },
      run: async () => ({ code: 0, stdout: "", stderr: "" }),
      replay: {
        stored: async () => current,
        buildNext: async () => {
          builds += 1
          return next
        },
      } as unknown as ReplayRuntime,
      log: () => {},
      session: {
        unitOf: async () => "portable-runtime",
        saveLoop: async () => {},
      } as unknown as Session,
    })
    const result = await runtime.sealRound("session", loop, "handoff-tool")
    expect(builds).toBe(1)
    expect(result.anchor).toBe("A9")
    expect(loop.state.period).toBe(4)
    expect(loop.state.sealed).toBe(2)
    expect(loop.state.stamps).toBe(1)
  })

  test("a prepared period built at an earlier round is not adopted even while it is ahead", async () => {
    const prepared = {
      version: 1 as const,
      unit: "portable-runtime",
      period: 3,
      round: 1,
      start: "compaction" as const,
      complete: true,
      prefix: 0,
      replay: "[]",
      bytes: 2,
      hash: "prepared-hash",
      recordHash: "prepared-record",
      pages: 1,
      steps: 1,
      builtAt: "2026-12-06T00:00:00.000Z",
      stamped: true,
      loadCall: "",
      anchor: "A7",
    }
    const next = { ...prepared, period: 4, round: 2, hash: "next-hash", anchor: "A9" }
    let builds = 0
    const loop = new Loop(limits)
    loop.state.phase = "handoff"
    loop.state.round = 2
    loop.state.sealed = 1
    loop.state.period = 1
    const runtime = makeLoop({
      ctx: {} as PluginContext,
      config: { ...defaults, unit: "portable-runtime" },
      run: async () => ({ code: 0, stdout: "", stderr: "" }),
      replay: {
        stored: async () => prepared,
        buildNext: async () => {
          builds += 1
          return next
        },
      } as unknown as ReplayRuntime,
      log: () => {},
      session: {
        unitOf: async () => "portable-runtime",
        saveLoop: async () => {},
      } as unknown as Session,
    })
    const result = await runtime.sealRound("session", loop, "handoff-tool")
    expect(builds).toBe(1)
    expect(result.anchor).toBe("A9")
    expect(loop.state.period).toBe(4)
    expect(loop.state.sealed).toBe(2)
    expect(loop.state.stamps).toBe(1)
  })
})

describe("the continuation", () => {
  test("a mid-turn compaction sends one constant line that names nothing", async () => {
    const loop = midTurn()
    const b = bench(loop)
    await b.runtime.continueAfterCompaction("session", loop, "compaction-ended")
    expect(b.sent).toEqual([CONTINUATION_LINE])
    expect(b.sent[0]).not.toContain("portable-runtime")
    expect(b.sent[0]).not.toContain("round")
    expect(b.events.some((line) => line.event === "continuation")).toBe(true)
    await b.runtime.continueAfterCompaction("session", loop, "compaction-ended")
    expect(b.sent).toEqual([CONTINUATION_LINE])
    expect(b.events.some((line) => line.event === "continuation-skipped" && line.data.reason === "already-claimed")).toBe(
      true,
    )
  })

  test("the command's text is sent once as the fresh period's first message", async () => {
    const loop = new Loop(limits)
    loop.manual("baseline", "next step")
    loop.handoff("entry")
    loop.idle()
    loop.compacted()
    const b = bench(loop)
    await b.runtime.continueAfterCompaction("session", loop, "compaction-ended")
    expect(b.sent).toEqual([COMMAND_TEXT_PREFIX + "\n\nnext step"])
    expect(loop.state.manualMessage).toBe("")
    expect(b.events.some((line) => line.event === "command-message")).toBe(true)
    const sentEvent = b.events.find((line) => line.event === "command-message")
    expect(sentEvent?.data.bytes).toBe("next step".length)
    expect(sentEvent?.data.sentBytes).toBe(COMMAND_TEXT_PREFIX.length + 2 + "next step".length)
    await b.runtime.continueAfterCompaction("session", loop, "compaction-ended")
    expect(b.sent).toEqual([COMMAND_TEXT_PREFIX + "\n\nnext step"])
  })

  test("a stopped session drops the command's text without sending it", async () => {
    const loop = new Loop(limits)
    loop.manual("baseline", "next step")
    loop.userStopped()
    const b = bench(loop)
    await b.runtime.continueAfterCompaction("session", loop, "compaction-ended")
    expect(b.sent).toEqual([])
    expect(loop.state.manualMessage).toBe("")
    expect(b.events.some((line) => line.event === "command-message-dropped")).toBe(true)
  })

  test("a stopped session sends no continuation", async () => {
    const loop = midTurn()
    loop.userStopped()
    const b = bench(loop)
    await b.runtime.continueAfterCompaction("session", loop, "compaction-ended")
    expect(b.sent).toEqual([])
    expect(b.events.some((line) => line.event === "continuation-skipped" && line.data.reason === "stopped")).toBe(true)
  })

  test("an idle-stop crossing sends no continuation", async () => {
    const loop = new Loop(limits)
    loop.observe(1200, "stop")
    loop.setBaseline("before")
    expect(loop.idle().kind).toBe("order")
    loop.orderIdentity("msg_order_1", "<record-order>write</record-order>")
    loop.handoff("2026-12-06-event-1")
    loop.idle()
    loop.compactionRequested()
    loop.compacted()
    const b = bench(loop)
    await b.runtime.continueAfterCompaction("session", loop, "compaction-ended")
    expect(b.sent).toEqual([])
    expect(b.events.some((line) => line.event === "continuation-skipped" && line.data.reason === "idle-stop")).toBe(true)
  })

  test("a fallback compaction with no accepted handoff sends no continuation", async () => {
    const loop = new Loop(limits)
    loop.observe(1200, "tool-calls")
    loop.setBaseline("before")
    loop.request()
    loop.state.phase = "compacting"
    loop.compactionRequested()
    loop.compacted()
    const b = bench(loop)
    await b.runtime.continueAfterCompaction("session", loop, "compaction-ended")
    expect(b.sent).toEqual([])
    expect(
      b.events.some((line) => line.event === "continuation-skipped" && line.data.reason === "handoff-not-accepted"),
    ).toBe(true)
  })

  test("a step that moves the state during the save wins over the continuation", async () => {
    const loop = midTurn()
    let moved = false
    const b = bench(loop, () => {
      if (moved) return
      moved = true
      loop.observe(2000, "tool-calls")
    })
    await b.runtime.continueAfterCompaction("session", loop, "compaction-ended")
    expect(b.sent).toEqual([])
    expect(b.events.some((line) => line.event === "continuation-skipped" && line.data.reason === "state-moved")).toBe(true)
  })
})
