import { describe, expect, test } from "bun:test"
import { Loop } from "../../core/src/phase"
import type { BlockRuntime } from "../src/block"
import { defaults } from "../src/config"
import type { PluginContext } from "../src/deps"
import { subscribeEvents } from "../src/events"
import type { LoopRuntime } from "../src/loop"
import type { Metering } from "../src/metering"
import type { Session, SessionState } from "../src/state"

const limits = { line: 1000, handoffSteps: 4, handoffTries: 1 }

interface Feed {
  subscribe: () => AsyncIterable<Record<string, unknown>>
  push: (event: Record<string, unknown>) => void
}

const feed = (): Feed => {
  const queue: Record<string, unknown>[] = []
  let wake: (() => void) | null = null
  const iterator = {
    async next(): Promise<{ value: Record<string, unknown>; done: boolean }> {
      if (queue.length > 0) return { value: queue.shift() as Record<string, unknown>, done: false }
      await new Promise<void>((resolve) => (wake = resolve))
      return { value: queue.shift() as Record<string, unknown>, done: false }
    },
  }
  return {
    subscribe: () => ({ [Symbol.asyncIterator]: () => iterator }),
    push: (event) => {
      queue.push(event)
      const resolve = wake
      wake = null
      resolve?.()
    },
  }
}

const tick = async (predicate: () => boolean, attempts = 100) => {
  for (let index = 0; index < attempts; index++) {
    if (predicate()) return true
    await new Promise((resolve) => setTimeout(resolve, 1))
  }
  return predicate()
}

const bench = async (
  loop: Loop,
  watchOnly = false,
  runtimeOver: Partial<LoopRuntime> = {},
) => {
  const sent: string[] = []
  let invalidations = 0
  const events: Array<{ event: string; data: Record<string, unknown> }> = []
  const eventsFeed = feed()
  const state = {
    loops: new Map([["session", loop]]),
    mapped: new Map([["session", "portable-runtime"]]),
    children: new Map<string, string | null>(),
    modelBySession: new Map<string, string>(),
    gaugeByModel: new Map(),
    watchMap: new Map(),
    gauged: new Set<string>(),
    line: 1000,
    reserve: 100,
    productLine: 946340,
    disabled: new Map<string, string>(),
    started: new Set<string>(),
    watch: { unit: "", anchor: "", bytes: 0, steps: 0 },
  }
  const session = {
    unitOf: async () => "portable-runtime",
    map: async () => "stored",
    loopFor: async () => loop,
    saveLoop: async () => {},
    watchFor: () => state.watch,
    held: (sessionID: string) => (state.disabled as Map<string, string>).get(sessionID) ?? null,
  } as unknown as Session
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
    event: { subscribe: () => eventsFeed.subscribe() },
  } as unknown as PluginContext & { event: { subscribe: unknown } }
  const runtime = {
    sealRound: async () => ({ anchor: "A2" }),
    continueAfterCompaction: async () => {},
    stopOnStorageError: async () => {},
    waitFor: async () => {},
    sealedRound: () => true,
    refreshTotal: async () => 1200,
    recordHash: async () => ({ hash: "baseline", pages: 19 }),
    ...runtimeOver,
  } as unknown as LoopRuntime
  const meter = {
    resolveLine: async () => {},
    weigh: async () => null,
    weightGauge: () => null,
    gaugeNow: () => null,
    lineNow: () => 1000,
  } as unknown as Metering
  const block = {
    place: async () => null,
    order: async () => "handoff",
    invalidate: () => {
      invalidations += 1
    },
    bytes: () => 0,
  } as unknown as BlockRuntime
  const controller = subscribeEvents({
    ctx: ctx as never,
    config: { ...defaults, unit: "portable-runtime" },
    watchOnly,
    session,
    state: state as unknown as SessionState,
    meter,
    loop: runtime,
    block,
    log: (event, data) => events.push({ event, data: data ?? {} }),
  })
  await tick(() => true)
  return { sent, events, feed: eventsFeed, state, invalidations: () => invalidations, stop: () => controller.abort() }
}

const step = (total: number) => ({
  type: "session.step.ended",
  data: {
    sessionID: "session",
    tokens: { input: total, output: 0, reasoning: 0, cache: { read: 0, write: 0 } },
    finish: "tool-calls",
  },
})

describe("the event stream fallbacks", () => {
  test("the order repeats once, then the crossing is abandoned to OpenCode", async () => {
    const loop = new Loop(limits)
    loop.observe(1200, "tool-calls")
    loop.setBaseline("before")
    loop.request()
    const b = await bench(loop)
    for (let index = 0; index < 4; index++) b.feed.push(step(1200))
    await tick(() => b.sent.length === 1)
    expect(b.sent).toHaveLength(1)
    expect(b.sent[0]).toContain("<record-order")
    expect(b.sent[0]).toContain('retry="true"')
    expect(b.sent[0]).toContain("served by the plugin because a handoff started")
    expect(loop.state.handoffTries).toBe(1)
    expect(loop.state.phase).toBe("handoff")
    expect(b.events.some((line) => line.event === "order-retried" && line.data.via === "next-step")).toBe(true)
    for (let index = 0; index < 4; index++) b.feed.push(step(1200))
    await tick(() => b.events.some((line) => line.event === "handoff-abandoned"))
    expect(loop.state.phase).toBe("native")
    expect(b.sent).toHaveLength(1)
    expect(b.events.some((line) => line.event === "handoff-abandoned")).toBe(true)
    b.stop()
  })

  test("a stopped session gets no order after a crossing", async () => {
    const loop = new Loop(limits)
    const b = await bench(loop)
    b.feed.push({ type: "session.execution.interrupted", data: { sessionID: "session", reason: "user" } })
    await tick(() => b.events.some((line) => line.event === "user-stop"))
    expect(loop.state.stopped).toBe(true)
    b.feed.push(step(1200))
    await tick(() => b.events.some((line) => line.event === "order-suppressed"))
    expect(b.events.some((line) => line.event === "order-suppressed")).toBe(true)
    expect(b.sent).toEqual([])
    expect(loop.state.phase).toBe("ordered")
    b.stop()
  })

  test("watch only logs what it would have done and acts on nothing", async () => {
    const loop = new Loop(limits)
    const b = await bench(loop, true)
    b.feed.push(step(1200))
    await tick(() => b.events.some((line) => line.event === "watch-step"))
    const watch = b.events.find((line) => line.event === "watch-step")
    expect(watch?.data.crossed).toBe(true)
    expect(watch?.data.observedCrossed).toBe(true)
    expect(watch?.data.wouldOrder).toBe("next-step")
    expect(b.sent).toEqual([])
    b.feed.push({ type: "session.compaction.ended", data: { sessionID: "session", reason: "auto", text: "x", tokens: {}, cost: 0 } })
    await tick(() => b.events.some((line) => line.event === "watch-compaction-ended"))
    expect(b.events.some((line) => line.event === "watch-compaction-ended")).toBe(true)
    expect(b.sent).toEqual([])
    b.stop()
  })

  test("a step before the meter resolves never crosses", async () => {
    const loop = new Loop({ line: 0, handoffSteps: 4, handoffTries: 1 })
    const b = await bench(loop)
    b.state.line = 0
    b.feed.push(step(350549))
    await tick(() => b.events.some((line) => line.event === "observe-skipped"))
    const skipped = b.events.find((line) => line.event === "observe-skipped")
    expect(skipped?.data.reason).toBe("unresolved-line")
    expect(skipped?.data.total).toBe(350549)
    const ended = b.events.find((line) => line.event === "step-ended")
    expect(ended?.data.lineCrossed).toBe(false)
    expect(b.sent).toEqual([])
    expect(loop.state.phase).toBe("waiting")
    expect(loop.state.round).toBe(0)
    b.state.line = 1000
    loop.limits.line = 1000
    b.feed.push(step(1200))
    await tick(() => b.sent.length === 1)
    expect(b.sent).toHaveLength(1)
    expect(b.events.some((line) => line.event === "order-injected" && line.data.via === "next-step")).toBe(true)
    b.stop()
  })

  test("a crossing suppresses the order if a no-order compaction starts during recordHash", async () => {
    const loop = new Loop(limits)
    const b = await bench(loop, false, {
      recordHash: async () => {
        loop.noOrderCompactionStarted()
        return { hash: "baseline", pages: 1 }
      },
    })
    b.feed.push(step(1200))
    await tick(() => b.events.some((line) => line.event === "order-suppressed"))
    expect(b.sent).toEqual([])
    expect(loop.state.phase).toBe("waiting")
    expect(loop.state.round).toBe(0)
    expect(loop.state.noOrderCompaction).toBe(true)
    const suppressed = b.events.find((line) => line.event === "order-suppressed")
    expect(suppressed?.data.reason).toBe("no-order-compaction")
    b.stop()
  })

  test("compaction ended invalidates the block cache for both plugin and no-order compactions", async () => {
    const loop = new Loop(limits)
    loop.noOrderCompactionStarted()
    const b = await bench(loop)
    b.feed.push({ type: "session.compaction.ended", data: { sessionID: "session", reason: "auto", text: "s", tokens: {}, cost: 0 } })
    await tick(() => b.events.some((line) => line.event === "compaction-ended"))
    expect(b.invalidations()).toBe(1)

    loop.observe(1200, "tool-calls")
    loop.request()
    loop.handoff("e1")
    loop.idle()
    loop.compactionRequested()
    b.feed.push({ type: "session.compaction.ended", data: { sessionID: "session", reason: "manual", text: "s", tokens: {}, cost: 0 } })
    await tick(() => b.invalidations() === 2)
    expect(b.invalidations()).toBe(2)
    b.stop()
  })

  test("auto compaction ended while phase is handed and round is sealed completes cleanly", async () => {
    const loop = new Loop(limits)
    loop.observe(1200, "tool-calls")
    loop.request()
    loop.handoff("e1")
    loop.stamped("A2", 2, 1)
    let continued = 0
    const b = await bench(loop, false, {
      sealedRound: (current) => current.state.sealed === current.state.round,
      continueAfterCompaction: async () => {
        continued += 1
      },
    })
    b.feed.push({
      type: "session.compaction.ended",
      data: { sessionID: "session", reason: "auto", text: "summary", tokens: {}, cost: 0 },
    })
    await tick(() => b.events.some((line) => line.event === "compaction-ended"))
    expect(loop.state.phase).toBe("continued")
    expect(loop.state.compactions).toBe(1)
    expect(b.invalidations()).toBe(1)
    expect(continued).toBe(1)
    expect(b.events.some((line) => line.event === "compaction-ended-unrelated")).toBe(false)
    b.stop()
  })

  test("auto compaction ended while phase is handed and round is unsealed stays unrelated", async () => {
    const loop = new Loop(limits)
    loop.observe(1200, "tool-calls")
    loop.request()
    loop.handoff("e1")
    const b = await bench(loop, false, {
      sealedRound: (current) => current.state.sealed === current.state.round,
    })
    b.feed.push({
      type: "session.compaction.ended",
      data: { sessionID: "session", reason: "auto", text: "summary", tokens: {}, cost: 0 },
    })
    await tick(() => b.events.some((line) => line.event === "compaction-ended-unrelated"))
    expect(loop.state.phase).toBe("handed")
    expect(b.events.some((line) => line.event === "compaction-ended-unrelated")).toBe(true)
    b.stop()
  })
})
