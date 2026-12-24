import { describe, expect, test } from "bun:test"
import * as lines from "../../core/src/lines"
import { Loop } from "../../core/src/phase"
import type { BlockOutcome, BlockRuntime } from "../src/block"
import { defaults } from "../src/config"
import type { PluginContext } from "../src/deps"
import { registerHooks } from "../src/hooks"
import type { LoopRuntime } from "../src/loop"
import type { Metering } from "../src/metering"
import type { ReplayRuntime } from "../src/replay"
import type { Session } from "../src/state"
import type { TextGate } from "../src/texts"

const limits = { line: 1000, handoffSteps: 4, handoffTries: 1 }

interface Bench {
  sent: string[]
  events: Array<{ event: string; data: Record<string, unknown> }>
  handlers: Map<string, (event: Record<string, unknown>) => Promise<void>>
  state: Record<string, unknown>
  places: () => number
  placeOptions: Array<{ keepActive?: boolean } | undefined>
  seals: () => number
  compacts: () => number
}

const placedBlock: BlockOutcome = {
  kind: "placed",
  form: "unit",
  text: "BLOCK",
  bytes: 5,
  hash: "block-hash",
  removedParts: 0,
  dropped: [],
}

const bench = async (
  loop: Loop,
  refresh?: () => Promise<number>,
  over: Record<string, unknown> = {},
  texts: TextGate = { check: () => null },
  block: BlockRuntime = {
    place: async () => placedBlock,
    order: async () => "handoff",
    invalidate: () => {},
    bytes: () => 0,
  },
  runtimeOver: Partial<LoopRuntime> = {},
): Promise<Bench> => {
  const sent: string[] = []
  let compacts = 0
  const events: Array<{ event: string; data: Record<string, unknown> }> = []
  const handlers = new Map<string, (event: Record<string, unknown>) => Promise<void>>()
  const config = { ...defaults, unit: "portable-runtime", nativeLineTokens: 5000, ...over }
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
    checked: new Set<string>(),
    lanes: new Set<string>(),
  }
  const session = {
    unitOf: async () => "portable-runtime",
    map: async () => "stored",
    loopFor: async () => loop,
    saveLoop: async () => {},
    watchFor: () => ({ unit: "", anchor: "", bytes: 0, steps: 0 }),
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
      compact: async () => {
        compacts += 1
      },
    },
    model: { list: async () => ({ data: [] }) },
  } as unknown as PluginContext
  let places = 0
  const placeOptions: Array<{ keepActive?: boolean } | undefined> = []
  const replay = {
    place: async (_event: unknown, options?: { keepActive?: boolean }) => {
      places += 1
      placeOptions.push(options)
      return null
    },
    observeLoad: async () => {},
    buildNext: async () => null,
    recordHash: async () => null,
    stored: async () => null,
  } as unknown as ReplayRuntime
  let seals = 0
  const runtime = {
    sealRound: async () => {
      seals += 1
      return { anchor: "A2" }
    },
    continueAfterCompaction: async () => {},
    stopOnStorageError: async () => {},
    waitFor: async () => {},
    sealedRound: () => true,
    refreshTotal: refresh ?? (async () => 1200),
    recordHash: async () => null,
    ...runtimeOver,
  } as unknown as LoopRuntime
  const meter = {
    resolveLine: async () => {},
    weigh: async () => null,
    weightGauge: () => null,
    gaugeNow: () => ({ window: 100000, usable: 95000, reserve: 100, line: 90100, configured: 1000, effective: 1000 }),
    lineNow: () => 1000,
  } as unknown as Metering
  await registerHooks({
    ctx,
    config,
    watchOnly: false,
    session,
    state: state as never,
    meter,
    loop: runtime,
    replay,
    texts,
    block,
    log: (event, data) => events.push({ event, data: data ?? {} }),
    hook: async (name, handler) => {
      handlers.set(name, handler as never)
      return undefined
    },
  })
  return {
    sent,
    events,
    handlers,
    state: state as unknown as Record<string, unknown>,
    places: () => places,
    placeOptions,
    seals: () => seals,
    compacts: () => compacts,
  }
}

const midTurnLoop = () => {
  const loop = new Loop(limits)
  loop.observe(1200, "tool-calls")
  loop.setBaseline("before")
  loop.request()
  loop.orderIdentity("msg_order_1", "<record-order>write</record-order>")
  loop.handoff("2026-12-06-event-1")
  loop.idle()
  loop.compactionRequested()
  return loop
}

describe("the session hooks", () => {
  test("the context hook bounds the handoff request at 8192 output tokens once", async () => {
    const loop = new Loop(limits)
    loop.observe(1200, "tool-calls")
    loop.request()
    const b = await bench(loop)
    const context = b.handlers.get("context")
    expect(context).toBeDefined()
    const event = { sessionID: "session", system: [], messages: [], options: {} as { maxTokens?: number } }
    await context?.(event)
    expect(event.options.maxTokens).toBe(8192)
    expect(loop.state.bound).toBe(false)
    expect(b.events.filter((line) => line.event === "handoff-bound")).toHaveLength(1)
    await context?.({ sessionID: "session", system: [], messages: [], options: {} })
    expect(b.events.filter((line) => line.event === "handoff-bound")).toHaveLength(1)
  })

  test("the compaction hook answers with the fixed summary and the order's id, with no model call", async () => {
    const loop = midTurnLoop()
    const b = await bench(loop)
    const compaction = b.handlers.get("compaction")
    const order = "<record-order>the handoff</record-order>"
    const event = {
      sessionID: "session",
      system: [],
      messages: [
        { id: "msg_order_1", role: "user", content: [{ type: "text", text: order }] },
        { id: "msg_write", role: "assistant", content: [{ type: "text", text: "written" }] },
      ],
    }
    await compaction?.(event)
    const result = (event as { result?: { summary: string; metadata?: { keepID?: string } } }).result
    expect(result?.summary).toBe(lines.summary("portable-runtime", 1))
    expect(result?.metadata?.keepID).toBe("msg_order_1")
    const line = b.events.find((entry) => entry.event === "compaction-hook")
    expect(line?.data.noModelCall).toBe(true)
    expect(line?.data.keepIDSource).toBe("loop")
  })

  test("the compaction hook finds the order by its text when the id was not returned", async () => {
    const loop = new Loop(limits)
    loop.observe(1200, "tool-calls")
    loop.request()
    const order = "<record-order>by text</record-order>"
    loop.orderIdentity("", order)
    loop.handoff("2026-12-06-event-1")
    const b = await bench(loop)
    const compaction = b.handlers.get("compaction")
    const event = {
      sessionID: "session",
      system: [],
      messages: [
        { id: "msg_other", role: "user", content: [{ type: "text", text: "earlier" }] },
        { id: "msg_order_2", role: "user", content: [{ type: "text", text: order }] },
        { id: "msg_write", role: "assistant", content: [{ type: "text", text: "written" }] },
      ],
    }
    await compaction?.(event)
    const result = (event as { result?: { metadata?: { keepID?: string } } }).result
    expect(result?.metadata?.keepID).toBe("msg_order_2")
    expect(b.events.find((entry) => entry.event === "compaction-hook")?.data.keepIDSource).toBe("order-text")
  })

  test("the idle race cannot admit a second line beside the continuation", async () => {
    const loop = midTurnLoop()
    expect(loop.state.phase).toBe("compacting")
    const b = await bench(loop, async () => {
      loop.compacted()
      loop.claimContinuation()
      return 1200
    })
    const idle = b.handlers.get("experimental.idle")
    await idle?.({ sessionID: "session" })
    expect(b.sent).toEqual([])
    expect(b.events.some((line) => line.event === "idle-compaction-moved")).toBe(true)
  })

  test("the idle race cannot admit an order after a step moved the round during the refresh", async () => {
    const loop = midTurnLoop()
    const b = await bench(loop, async () => {
      loop.compacted()
      loop.claimContinuation()
      loop.observe(1300, "tool-calls")
      return 1300
    })
    const idle = b.handlers.get("experimental.idle")
    await idle?.({ sessionID: "session" })
    expect(b.sent).toEqual([])
    expect(loop.state.round).toBe(2)
    expect(b.events.some((line) => line.event === "idle-compaction-moved")).toBe(true)
  })

  test("an idle before the meter resolves never crosses", async () => {
    const loop = new Loop({ line: 0, handoffSteps: 4, handoffTries: 1 })
    const b = await bench(
      loop,
      async () => {
        loop.state.total = 575847
        return 575847
      },
      {},
      undefined,
      undefined,
      { recordHash: async () => ({ hash: "baseline", pages: 1 }) },
    )
    b.state.line = 0
    const idle = b.handlers.get("experimental.idle")
    await idle?.({ sessionID: "session" })
    expect(b.sent).toEqual([])
    expect(loop.state.phase).toBe("waiting")
    expect(loop.state.round).toBe(0)
    expect(b.events.some((line) => line.event === "observe-skipped" && line.data.finish === "idle")).toBe(true)
    b.state.line = 575000
    loop.limits.line = 575000
    await idle?.({ sessionID: "session" })
    expect(b.sent).toHaveLength(1)
    expect(loop.state.phase).toBe("handoff")
    expect(b.events.some((line) => line.event === "order-injected" && line.data.via === "idle")).toBe(true)
  })

  test("a manual handoff's compaction ends with no continuation and is not retried", async () => {
    const loop = new Loop(limits)
    loop.manual("baseline")
    loop.handoff("entry")
    const b = await bench(loop, undefined, {}, undefined, undefined, {
      waitFor: async () => {
        loop.compacted()
      },
    })
    const idle = b.handlers.get("experimental.idle")
    await idle?.({ sessionID: "session" })
    expect(b.compacts()).toBe(1)
    expect(loop.state.phase).toBe("compacting")
    await idle?.({ sessionID: "session" })
    expect(b.compacts()).toBe(1)
    expect(loop.state.phase).toBe("continued")
    expect(b.events.some((line) => line.event === "compaction-retry")).toBe(false)
    expect(loop.state.phase).not.toBe("failed")
  })

  test("OpenCode's default line is derived and holds nothing", async () => {
    const loop = new Loop(limits)
    const b = await bench(loop, undefined, { nativeLineTokens: 0 })
    const context = b.handlers.get("context")
    const event = {
      sessionID: "session",
      model: { providerID: "deepseek", id: "deepseek-flash" },
      system: [],
      messages: [],
      options: {},
    }
    await context?.(event)
    expect(b.sent).toEqual([])
    expect(b.places()).toBe(1)
    expect(b.events.some((line) => line.event === "guard")).toBe(false)
    expect((b.state.disabled as Map<string, string>).get("session")).toBeUndefined()
  })

  test("a native line below the plugin line plus the reserve holds the session", async () => {
    const loop = new Loop(limits)
    const b = await bench(loop, undefined, { nativeLineTokens: 500 })
    const context = b.handlers.get("context")
    await context?.({
      sessionID: "session",
      model: { providerID: "deepseek", id: "deepseek-flash" },
      system: [],
      messages: [],
      options: {},
    })
    expect(b.sent).toHaveLength(1)
    expect(b.sent[0]).toContain("compaction line 500 is below")
    expect(b.sent[0]).toContain("at least 1100 is required")
    expect(b.places()).toBe(0)
    expect(b.events.find((line) => line.event === "guard")?.data.reason).toBe("too-low")
  })

  test("the compaction hook leaves no result for an unaccepted handoff and seals the next period", async () => {
    const loop = new Loop(limits)
    loop.observe(1200, "tool-calls")
    loop.setBaseline("before")
    loop.request()
    const b = await bench(loop)
    const compaction = b.handlers.get("compaction")
    const event = {
      sessionID: "session",
      system: [],
      messages: [{ id: "msg_order", role: "user", content: [{ type: "text", text: "<record-order>x</record-order>" }] }],
    }
    await compaction?.(event)
    expect((event as { result?: unknown }).result).toBeUndefined()
    expect(b.seals()).toBe(1)
    expect(loop.state.phase).toBe("compacting")
    expect(loop.state.nativeCompaction).toBe(true)
    const line = b.events.find((entry) => entry.event === "compaction-hook")
    expect(line?.data.kind).toBe("native-handoff")
    expect(line?.data.supplied).toBe(false)
    expect(line?.data.sealed).toBe(true)
  })

  test("a stop holds every order and continuation until the next user message", async () => {
    const loop = new Loop(limits)
    loop.observe(1200, "tool-calls")
    loop.setBaseline("before")
    loop.request()
    loop.orderIdentity("msg_order_1", "<record-order>write</record-order>")
    loop.userStopped()
    const b = await bench(loop)
    const idle = b.handlers.get("experimental.idle")
    await idle?.({ sessionID: "session" })
    expect(b.sent).toEqual([])
    expect(loop.state.phase).toBe("handoff")
    const prompt = b.handlers.get("prompt")
    await prompt?.({ sessionID: "session", prompt: { text: "continue" } })
    expect(loop.state.stopped).toBe(false)
    await idle?.({ sessionID: "session" })
    expect(b.sent).toHaveLength(1)
    expect(b.sent[0]).toContain("<record-order")
    expect(b.sent[0]).toContain('retry="true"')
  })

  test("three identical texts let the first request through and the check runs once", async () => {
    const loop = new Loop(limits)
    let checks = 0
    const b = await bench(loop, undefined, {}, {
      check: () => {
        checks += 1
        return null
      },
    })
    const context = b.handlers.get("context")
    const event = { sessionID: "session", system: [], messages: [], options: {} as { maxTokens?: number } }
    await context?.(event)
    expect(checks).toBe(1)
    expect(b.places()).toBe(1)
    expect(b.sent).toEqual([])
    expect(b.events.find((line) => line.event === "texts-recognised")?.data.texts).toBe(3)
    await context?.(event)
    expect(checks).toBe(1)
    expect(b.places()).toBe(2)
  })

  test("a text that differs holds the session with its one line and changes no request", async () => {
    const loop = new Loop(limits)
    const b = await bench(loop, undefined, {}, { check: () => "handoff" })
    const context = b.handlers.get("context")
    const event = {
      sessionID: "session",
      system: [{ type: "text", text: "the base prompt" }],
      messages: [{ id: "msg_1", role: "user", content: [{ type: "text", text: "hello" }] }],
      options: {} as { maxTokens?: number },
    }
    const before = JSON.stringify({ system: event.system, messages: event.messages, maxTokens: event.options.maxTokens })
    await context?.(event)
    expect(JSON.stringify({ system: event.system, messages: event.messages, maxTokens: event.options.maxTokens })).toBe(
      before,
    )
    expect(b.places()).toBe(0)
    expect(b.sent).toEqual([lines.heldLine("handoff")])
    expect((b.state.disabled as Map<string, string>).get("session")).toBe("text-handoff")
    expect(b.events.find((line) => line.event === "guard" && line.data.reason === "text-handoff")?.data.text).toBe("handoff")
    await context?.(event)
    expect(b.places()).toBe(0)
    expect(b.sent).toHaveLength(1)
    expect(b.events.some((line) => line.event === "guard-held")).toBe(true)
    expect(lines.heldLine("handoff")).toContain("held")
    expect(lines.heldLine("handoff")).not.toContain("not running")
    expect(lines.heldLine("handoff")).toContain("next request")
  })

  test("a session held on a text mismatch clears on its next request once the workspace files match", async () => {
    const loop = new Loop(limits)
    let calls = 0
    const b = await bench(loop, undefined, {}, {
      check: () => {
        calls += 1
        return calls === 1 ? "loader" : null
      },
    })
    const context = b.handlers.get("context")
    const event = {
      sessionID: "session",
      system: [{ type: "text", text: "the base prompt" }],
      messages: [{ id: "msg_1", role: "user", content: [{ type: "text", text: "hello" }] }],
      options: {} as { maxTokens?: number },
    }
    await context?.(event)
    expect((b.state.disabled as Map<string, string>).get("session")).toBe("text-loader")
    expect(b.places()).toBe(0)
    expect(b.sent).toEqual([lines.heldLine("loader")])

    await context?.(event)
    expect(calls).toBe(2)
    expect((b.state.disabled as Map<string, string>).has("session")).toBe(false)
    expect(b.places()).toBe(1)
    expect(b.events.some((line) => line.event === "guard-cleared" && line.data.previous === "text-loader")).toBe(true)
  })

  test("a block carrier that differs holds the session with the loader line and changes no request", async () => {
    const loop = new Loop(limits)
    const b = await bench(loop, undefined, {}, { check: () => null }, {
      place: async () => ({ kind: "held", text: "loader" }),
      order: async () => "handoff",
      invalidate: () => {},
      bytes: () => 0,
    })
    const context = b.handlers.get("context")
    const event = {
      sessionID: "session",
      system: [{ type: "text", text: "the base prompt" }],
      messages: [{ id: "msg_1", role: "user", content: [{ type: "text", text: "hello" }] }],
      options: {} as { maxTokens?: number },
    }
    const before = JSON.stringify(event)
    await context?.(event)
    expect(JSON.stringify(event)).toBe(before)
    expect(b.places()).toBe(0)
    expect(b.sent).toEqual([lines.heldLine("loader")])
    expect((b.state.disabled as Map<string, string>).get("session")).toBe("text-loader")
    expect(b.events.find((line) => line.event === "guard" && line.data.reason === "text-loader")?.data.text).toBe("loader")
  })

  test("a block that cannot be built holds the session with its line and changes no request", async () => {
    const loop = new Loop(limits)
    const b = await bench(loop, undefined, {}, { check: () => null }, {
      place: async () => ({ kind: "refused", command: "ctx compose", code: 1 }),
      order: async () => "handoff",
      invalidate: () => {},
      bytes: () => 0,
    })
    const context = b.handlers.get("context")
    const event = {
      sessionID: "session",
      system: [{ type: "text", text: "the base prompt" }],
      messages: [{ id: "msg_1", role: "user", content: [{ type: "text", text: "hello" }] }],
      options: {} as { maxTokens?: number },
    }
    const before = JSON.stringify(event)
    await context?.(event)
    expect(JSON.stringify(event)).toBe(before)
    expect(b.places()).toBe(0)
    expect(b.sent).toEqual([lines.blockLine("ctx compose")])
    expect((b.state.disabled as Map<string, string>).get("session")).toBe("block")
  })

  test("the block is placed with the session's unit before the replay", async () => {
    const loop = new Loop(limits)
    const seen: Array<string | null> = []
    const b = await bench(loop, undefined, {}, { check: () => null }, {
      place: async (_event, unit) => {
        seen.push(unit)
        return placedBlock
      },
      invalidate: () => {},
      bytes: () => 0,
    })
    const context = b.handlers.get("context")
    const event = { sessionID: "session", system: [], messages: [], options: {} }
    await context?.(event)
    await context?.(event)
    expect(seen).toEqual(["portable-runtime", "portable-runtime"])
    expect(b.places()).toBe(2)
  })

  test("a lane's first request rebuilds the block before placing it", async () => {
    const loop = new Loop(limits)
    let invalidations = 0
    let order: string[] = []
    const b = await bench(loop, undefined, {}, { check: () => null }, {
      place: async () => {
        order.push("place")
        return placedBlock
      },
      invalidate: () => {
        invalidations += 1
        order.push("invalidate")
      },
      bytes: () => 0,
    })
    ;(b.state.children as Map<string, string | null>).set("lane", "parent")
    const context = b.handlers.get("context")
    const event = { sessionID: "lane", system: [], messages: [], options: {} }
    await context?.(event)
    expect(invalidations).toBe(1)
    expect(order).toEqual(["invalidate", "place"])
    expect(b.events.some((line) => line.event === "block-rebuilt" && line.data.point === "lane")).toBe(true)
    await context?.(event)
    expect(invalidations).toBe(1)
  })

  test("a lane places the block and no replay, and runs no loop of its own", async () => {
    const loop = new Loop(limits)
    const b = await bench(loop)
    ;(b.state.children as Map<string, string | null>).set("lane", "parent")
    const context = b.handlers.get("context")
    await context?.({
      sessionID: "lane",
      model: { providerID: "deepseek", id: "deepseek-flash" },
      system: [],
      messages: [],
      options: {},
    })
    expect(b.places()).toBe(1)
    expect(b.sent).toEqual([])
    expect(b.events.some((line) => line.event === "lane-request")).toBe(true)
    const idle = b.handlers.get("experimental.idle")
    await idle?.({ sessionID: "lane" })
    expect(b.events.some((line) => line.event === "lane-idle")).toBe(true)
    const compaction = b.handlers.get("compaction")
    const event = { sessionID: "lane", system: [], messages: [] }
    await compaction?.(event as never)
    expect((event as { result?: unknown }).result).toBeUndefined()
    expect(b.events.some((line) => line.event === "lane-compaction")).toBe(true)
  })

  test("the context hook keeps the active replay during handed and compacting phases only", async () => {
    const loop = new Loop(limits)
    const b = await bench(loop)
    const context = b.handlers.get("context")
    const event = { sessionID: "session", system: [], messages: [], options: {} }
    await context?.(event)
    loop.state.phase = "handed"
    await context?.(event)
    loop.state.phase = "compacting"
    await context?.(event)
    loop.state.phase = "continued"
    await context?.(event)
    expect(b.placeOptions).toEqual([undefined, { keepActive: true }, { keepActive: true }, undefined])
  })

  test("a no-order compaction marks itself in flight before sealRound and reconciles a racing handoff", async () => {
    const loop = new Loop(limits)
    loop.state.round = 1
    let sawNoOrderDuringSeal = false
    const b = await bench(loop, undefined, {}, undefined, undefined, {
      sealRound: async () => {
        sawNoOrderDuringSeal = loop.state.noOrderCompaction
        loop.state.round = 2
        loop.state.phase = "handoff"
        return { anchor: "" }
      },
    })
    const compaction = b.handlers.get("compaction")
    await compaction?.({ sessionID: "session", system: [], messages: [] })
    expect(sawNoOrderDuringSeal).toBe(true)
    expect(loop.state.phase).toBe("compacting")
    expect(loop.state.nativeCompaction).toBe(true)
    expect(loop.state.noOrderCompaction).toBe(false)
    const line = b.events.find((entry) => entry.event === "compaction-hook")
    expect(line?.data.afterPhase).toBe("compacting")
    expect(line?.data.afterRound).toBe(2)
  })

  test("a plugin compaction hook in handed phase with a sealed round transitions to compacting", async () => {
    const loop = new Loop(limits)
    loop.observe(1200, "tool-calls")
    loop.request()
    loop.handoff("e1")
    loop.stamped("A2", 2, 1)
    const b = await bench(loop, undefined, {}, undefined, undefined, {
      sealedRound: (current) => current.state.sealed === current.state.round,
    })
    const compaction = b.handlers.get("compaction")
    const event: { sessionID: string; system: unknown[]; messages: unknown[]; result?: { summary: string } } = {
      sessionID: "session",
      system: [],
      messages: [],
    }
    await compaction?.(event)
    expect(event.result?.summary).toBeDefined()
    expect(loop.state.phase).toBe("compacting")
    expect(loop.state.awaitingStep).toBe(true)
    expect(loop.state.compactionRequestedRound).toBe(1)
    const line = b.events.find((entry) => entry.event === "compaction-hook")
    expect(line?.data.kind).toBe("plugin")
    expect(line?.data.phase).toBe("handed")
    expect(line?.data.afterPhase).toBe("compacting")

    // Unsealed handed compaction leaves phase at handed so an incomplete round is not compacted.
    const unsealed = new Loop(limits)
    unsealed.observe(1200, "tool-calls")
    unsealed.request()
    unsealed.handoff("e1")
    const b2 = await bench(unsealed, undefined, {}, undefined, undefined, {
      sealedRound: (current) => current.state.sealed === current.state.round,
    })
    const event2: { sessionID: string; system: unknown[]; messages: unknown[]; result?: { summary: string } } = {
      sessionID: "session",
      system: [],
      messages: [],
    }
    await b2.handlers.get("compaction")?.(event2)
    expect(event2.result?.summary).toBeDefined()
    expect(unsealed.state.phase).toBe("handed")
  })
})
