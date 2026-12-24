import { afterAll, describe, expect, test } from "bun:test"
import { mkdirSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { Loop } from "../../core/src/phase"
import { replayKey, type ReplayRecord } from "../../core/src/replay"
import { defaults, type Config } from "../src/config"
import type { PluginContext } from "../src/deps"
import { registerHooks } from "../src/hooks"
import { makeLoop, type LoopRuntime } from "../src/loop"
import { makeReplay, type ReplayRuntime } from "../src/replay"
import { subscribeEvents } from "../src/events"
import { createState, makeSession, type SessionState } from "../src/state"

const root = join(process.cwd(), ".contexture/tmp/task-4-compaction-period/compaction-test")
const directory = join(root, "workspace")

afterAll(() => {
  rmSync(root, { recursive: true, force: true })
})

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

const tick = async (predicate: () => boolean, attempts = 200) => {
  for (let index = 0; index < attempts; index++) {
    if (predicate()) return true
    await new Promise((resolve) => setTimeout(resolve, 1))
  }
  return predicate()
}

interface Bench {
  replay: ReplayRuntime
  runtime: LoopRuntime
  loop: Loop
  state: SessionState
  handlers: Map<string, (event: Record<string, unknown>) => Promise<void>>
  events: Array<{ event: string; data: Record<string, unknown> }>
  rows: Map<string, string>
  script: Map<string, { code: number; stdout: string; stderr: string }>
  sent: string[]
  feed: Feed
  stop: () => void
  stored: () => Promise<ReplayRecord | null>
  count: (event: string) => number
}

const config = (over: Partial<Config> = {}): Config => ({
  ...defaults,
  unit: "portable-runtime",
  lineTokens: 1000,
  nativeLineTokens: 5000,
  stamp: true,
  bootCommands: [],
  ...over,
})

const bench = async (
  over: Partial<Config> = {},
  watchOnly = false,
  onCall?: (args: string[]) => void,
): Promise<Bench> => {
  mkdirSync(directory, { recursive: true })
  writeFileSync(join(directory, "AGENTS.local.md"), "# local\n")
  const events: Array<{ event: string; data: Record<string, unknown> }> = []
  const handlers = new Map<string, (event: Record<string, unknown>) => Promise<void>>()
  const sent: string[] = []
  const script = new Map<string, { code: number; stdout: string; stderr: string }>([
    ["compose", { code: 0, stdout: "compose: composed AGENTS.generated.md\n", stderr: "" }],
    ["cat AGENTS.generated.md", { code: 0, stdout: "law layer\n", stderr: "" }],
    ["cat AGENTS.workspace.md", { code: 0, stdout: "workspace overlay\n", stderr: "" }],
    ["cat AGENTS.local.md", { code: 0, stdout: "local overlay\n", stderr: "" }],
    ["config load", { code: 0, stdout: "config: ok\n", stderr: "" }],
    ["help --all", { code: 0, stdout: "help table\n", stderr: "" }],
    ["unit list", { code: 0, stdout: "unit list\n", stderr: "" }],
    ["rhythm list", { code: 0, stdout: "rhythm list\n", stderr: "" }],
    ["unit load portable-runtime", { code: 0, stdout: "page one", stderr: "" }],
    ["unit load portable-runtime 2", { code: 0, stdout: "page two", stderr: "" }],
    ["unit load portable-runtime 3", { code: 0, stdout: "page three", stderr: "" }],
    ["unit load portable-runtime 4", { code: 1, stdout: "", stderr: "no more pages" }],
    ["rhythm current portable-runtime", { code: 0, stdout: "rhythm in force: work 6 EXECUTE\n", stderr: "" }],
    ["docs query --index", { code: 0, stdout: "index\n", stderr: "" }],
    ["docs query workspace conventions", { code: 0, stdout: "conventions\n", stderr: "" }],
    ["git status -sb", { code: 0, stdout: "## sandbox\n", stderr: "" }],
    ["unit stamp portable-runtime", { code: 0, stdout: "stamped portable-runtime at A3\n", stderr: "" }],
  ])
  const rows = new Map<string, string>()
  const store = {
    async get(key: string) {
      return rows.get(key)
    },
    async set(key: string, value: string) {
      rows.set(key, value)
    },
  }
  const cfg = config(over)
  const state = createState(cfg)
  state.line = 260000
  state.reserve = 0
  const log = (event: string, data?: Record<string, unknown>) => events.push({ event, data: data ?? {} })
  const session = makeSession({ storage: store, config: cfg, log, state })
  const loop = new Loop({ line: 1000, handoffSteps: 4, handoffTries: 1 })
  state.loops.set("session", loop)
  state.mapped.set("session", "portable-runtime")
  const eventsFeed = feed()
  const ctx = {
    storage: store,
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
  const replay = makeReplay({
    directory,
    config: cfg,
    log,
    session,
    store,
    laneParent: (sessionID) => state.children.get(sessionID) ?? null,
    limits: () => ({ line: state.line, reserve: state.reserve }),
    run: async (args) => {
      const key = args.join(" ")
      onCall?.(args)
      return script.get(key) ?? { code: 0, stdout: key + "\n", stderr: "" }
    },
    cat: async (args) => {
      const key = "cat " + args.join(" ")
      return script.get(key) ?? { code: 0, stdout: key + "\n", stderr: "" }
    },
    git: async (args) => {
      const key = "git " + args.join(" ")
      return script.get(key) ?? { code: 0, stdout: key + "\n", stderr: "" }
    },
  })
  const runtime = makeLoop({
    ctx,
    config: cfg,
    run: async () => ({ code: 0, stdout: "", stderr: "" }),
    replay,
    log,
    session,
  })
  const meter = {
    resolveLine: async () => {},
    weigh: async () => null,
    weightGauge: () => null,
    gaugeNow: () => ({ window: 100000, usable: 95000, reserve: 100, line: 90100, configured: 1000, effective: 1000 }),
    lineNow: () => 1000,
  }
  await registerHooks({
    ctx,
    config: cfg,
    watchOnly,
    session,
    state,
    meter: meter as never,
    loop: runtime,
    replay,
    texts: { check: () => null },
    block: {
      place: async () => ({
        kind: "placed",
        form: "unit",
        text: "",
        bytes: 0,
        hash: "",
        removedParts: 0,
        dropped: [],
      }),
      invalidate: () => {},
      bytes: () => 0,
    },
    log,
    hook: async (name, handler) => {
      handlers.set(name, handler as never)
      return undefined
    },
  })
  const controller = subscribeEvents({
    ctx: ctx as never,
    config: cfg,
    watchOnly,
    session,
    state,
    meter: meter as never,
    loop: runtime,
    log,
  })
  await tick(() => true)
  return {
    replay,
    runtime,
    loop,
    state,
    handlers,
    events,
    rows,
    script,
    sent,
    feed: eventsFeed,
    stop: () => controller.abort(),
    stored: async () => {
      const value = rows.get(replayKey("session"))
      return value ? (JSON.parse(value) as ReplayRecord) : null
    },
    count: (event) => events.filter((line) => line.event === event).length,
  }
}

const waitingAfterHandoff = async (b: Bench) => {
  const first = await b.replay.buildNext("session", "portable-runtime")
  expect(first?.period).toBe(1)
  const loop = b.loop
  loop.state.period = first?.period ?? 0
  loop.state.phase = "handed"
  loop.state.round = 1
  loop.state.sealed = 0
  await b.runtime.sealRound("session", loop, "handoff-tool")
  expect((await b.stored())?.period).toBe(2)
  loop.state.phase = "compacting"
  loop.compacted()
  loop.observe(500, "tool-calls")
  expect(loop.state.phase).toBe("waiting")
  expect(loop.state.round).toBe(1)
}

const prompt = () => [{ id: "msg_user", role: "user", content: [{ type: "text", text: "the prompt" }] }]

describe("a compaction while the loop is waiting", () => {
  test("seals one new period, stamps once, supplies no result, and the next request places it", async () => {
    const b = await bench()
    await waitingAfterHandoff(b)
    const before = await b.stored()
    const stamps = b.count("stamp")
    const builds = b.count("replay-built")
    const event: Record<string, unknown> = { sessionID: "session", system: [], messages: prompt() }
    await b.handlers.get("compaction")?.(event)
    const after = await b.stored()
    expect(after?.period).toBe(3)
    expect(after?.hash).not.toBe(before?.hash)
    expect(b.count("stamp")).toBe(stamps + 1)
    expect(b.count("replay-built")).toBe(builds + 1)
    expect(event.result).toBeUndefined()
    const hook = b.events.find((line) => line.event === "compaction-hook")
    expect(hook?.data.kind).toBe("no-order")
    expect(hook?.data.supplied).toBe(false)
    expect(hook?.data.sealed).toBe(true)
    await b.handlers.get("context")?.({
      sessionID: "session",
      model: { providerID: "deepseek", id: "deepseek-flash" },
      system: [],
      messages: prompt(),
      options: {},
    })
    const placed = [...b.events].reverse().find((line) => line.event === "replay-placed")
    expect(placed?.data.period).toBe(3)
    expect(placed?.data.hash).toBe(after?.hash)
    b.stop()
  })

  test("handoff, no-order compaction, handoff builds and stamps each period once", async () => {
    const b = await bench()
    await waitingAfterHandoff(b)
    await b.handlers.get("compaction")?.({
      sessionID: "session",
      system: [],
      messages: prompt(),
    })
    expect((await b.stored())?.period).toBe(3)
    expect(b.loop.state.noOrderCompaction).toBe(true)
    b.feed.push({
      type: "session.compaction.ended",
      data: { sessionID: "session", reason: "manual", text: "OpenCode's own summary", tokens: {}, cost: 0 },
    })
    await tick(() => b.events.some((line) => line.event === "compaction-ended"))
    const ended = b.events.find((line) => line.event === "compaction-ended")
    expect(ended?.data.kind).toBe("no-order")
    expect(ended?.data.continued).toBe(false)
    expect(b.events.some((line) => line.event === "continuation")).toBe(false)
    expect(b.loop.state.noOrderCompaction).toBe(false)
    expect(b.loop.state.phase).toBe("waiting")
    expect(b.loop.state.round).toBe(1)

    b.loop.observe(1200, "tool-calls")
    expect(b.loop.state.round).toBe(2)
    b.loop.setBaseline("baseline")
    b.loop.request()
    b.loop.handoff("entry-2")
    const builds = b.count("replay-built")
    const stamps = b.count("stamp")
    await b.runtime.sealRound("session", b.loop, "handoff-tool")
    const after = await b.stored()
    expect(after?.period).toBe(4)
    expect(b.count("replay-built")).toBe(builds + 1)
    expect(b.count("stamp")).toBe(stamps + 1)
    expect(b.events.some((line) => line.event === "seal-adopted")).toBe(false)
    expect(b.events.filter((line) => line.event === "replay-built").map((line) => line.data.period)).toEqual([1, 2, 3, 4])
    expect(b.events.filter((line) => line.event === "stamp").map((line) => line.data.period)).toEqual([1, 2, 3, 4])
    b.stop()
  })

  test("a failed seal at such a compaction follows the failure path and stores nothing", async () => {
    for (const mode of ["first-page", "stamp-moved"] as const) {
      let armed = false
      let stampedAfterArm = false
      let b: Bench
      b = await bench({}, false, (args) => {
        if (!armed) return
        const key = args.join(" ")
        if (key === "unit stamp portable-runtime") stampedAfterArm = true
        if (mode === "stamp-moved" && stampedAfterArm && key === "unit load portable-runtime") {
          // The record moved while the refused stamp was checked.
          b.script.set("unit load portable-runtime", { code: 0, stdout: "page one moved", stderr: "" })
        }
      })
      await waitingAfterHandoff(b)
      const before = await b.stored()
      if (mode === "first-page") {
        b.script.set("unit load portable-runtime", { code: 1, stdout: "", stderr: "no record\n" })
      } else {
        b.script.set("unit stamp portable-runtime", { code: 1, stdout: "", stderr: "the unit is closed\n" })
        armed = true
      }
      const event: Record<string, unknown> = { sessionID: "session", system: [], messages: prompt() }
      await b.handlers.get("compaction")?.(event)
      expect(b.loop.state.phase).toBe("failed")
      expect((await b.stored())?.period).toBe(before?.period)
      expect(event.result).toBeUndefined()
      expect(b.events.some((line) => line.event === "no-order-seal-failed")).toBe(true)
      const hook = b.events.find((line) => line.event === "compaction-hook")
      expect(hook?.data.kind).toBe("no-order")
      expect(hook?.data.supplied).toBe(false)
      expect(hook?.data.sealed).toBe(false)
      b.stop()
    }
  })

  test("a refused stamp with the record unchanged seals the no-order period without a stamp", async () => {
    const b = await bench()
    await waitingAfterHandoff(b)
    const before = await b.stored()
    b.script.set("unit stamp portable-runtime", { code: 1, stdout: "", stderr: "the unit is closed\n" })
    const event: Record<string, unknown> = { sessionID: "session", system: [], messages: prompt() }
    await b.handlers.get("compaction")?.(event)
    expect(b.loop.state.phase).not.toBe("failed")
    const after = await b.stored()
    expect(after?.period).toBe((before?.period ?? 0) + 1)
    expect(after?.stamped).toBe(false)
    expect(after?.sealedHash).toBe(after?.recordHash)
    expect(after?.sealedHash).not.toBe("")
    expect(event.result).toBeUndefined()
    expect(b.events.some((line) => line.event === "no-order-seal-failed")).toBe(false)
    const hook = b.events.find((line) => line.event === "compaction-hook")
    expect(hook?.data.kind).toBe("no-order")
    expect(hook?.data.sealed).toBe(true)
    b.stop()
  })
})

describe("the sessions the waiting seal leaves alone", () => {
  test("a lane runs no loop and seals nothing at its own compaction", async () => {
    const b = await bench()
    b.state.children.set("lane", "parent")
    b.state.mapped.set("parent", "portable-runtime")
    const builds = b.count("replay-built")
    const stamps = b.count("stamp")
    const event: Record<string, unknown> = { sessionID: "lane", system: [], messages: [] }
    await b.handlers.get("compaction")?.(event)
    expect(event.result).toBeUndefined()
    expect(b.count("replay-built")).toBe(builds)
    expect(b.count("stamp")).toBe(stamps)
    expect(b.events.some((line) => line.event === "lane-compaction")).toBe(true)
    b.stop()
  })

  test("a session with no unit seals nothing", async () => {
    const b = await bench()
    b.state.mapped.delete("session")
    const builds = b.count("replay-built")
    const stamps = b.count("stamp")
    const event: Record<string, unknown> = { sessionID: "session", system: [], messages: [] }
    await b.handlers.get("compaction")?.(event)
    expect(event.result).toBeUndefined()
    expect(b.count("replay-built")).toBe(builds)
    expect(b.count("stamp")).toBe(stamps)
    const hook = b.events.find((line) => line.event === "compaction-hook")
    expect(hook?.data.kind).toBe("native")
    expect(hook?.data.sealed).toBe(false)
    b.stop()
  })

  test("a held session seals nothing", async () => {
    const b = await bench()
    b.state.disabled.set("session", "too-low")
    const builds = b.count("replay-built")
    const stamps = b.count("stamp")
    const event: Record<string, unknown> = { sessionID: "session", system: [], messages: [] }
    await b.handlers.get("compaction")?.(event)
    expect(event.result).toBeUndefined()
    expect(b.count("replay-built")).toBe(builds)
    expect(b.count("stamp")).toBe(stamps)
    expect(b.events.some((line) => line.event === "compaction-hook-held")).toBe(true)
    b.stop()
  })

  test("watch only logs the compaction and seals nothing", async () => {
    const b = await bench({}, true)
    const builds = b.count("replay-built")
    const stamps = b.count("stamp")
    const event: Record<string, unknown> = { sessionID: "session", system: [], messages: [] }
    await b.handlers.get("compaction")?.(event)
    expect(event.result).toBeUndefined()
    expect(b.count("replay-built")).toBe(builds)
    expect(b.count("stamp")).toBe(stamps)
    expect(b.events.some((line) => line.event === "watch-compaction")).toBe(true)
    b.stop()
  })
})

describe("the recovery of a failed loop", () => {
  const context = () => ({
    sessionID: "session",
    model: { providerID: "deepseek", id: "deepseek-flash" },
    system: [],
    messages: prompt(),
    options: {},
  })

  test("a failed loop whose stored period and sealed hash prove the compaction landed recovers without a new build or stamp", async () => {
    const b = await bench()
    await waitingAfterHandoff(b)
    const period = (await b.stored())?.period ?? 0
    const builds = b.count("replay-built")
    const stamps = b.count("stamp")
    b.loop.state.phase = "failed"
    b.loop.state.finish = "compaction-failed"
    await b.handlers.get("context")?.(context())
    expect(b.loop.state.phase).toBe("continued")
    expect(b.events.some((line) => line.event === "loop-recovered" && line.data.mode === "adopted")).toBe(true)
    expect(b.count("replay-built")).toBe(builds)
    expect(b.count("stamp")).toBe(stamps)
    expect((await b.stored())?.period).toBe(period)
    b.stop()
  })

  test("a failed loop whose record moved rebuilds the next period once", async () => {
    const b = await bench()
    await waitingAfterHandoff(b)
    const period = (await b.stored())?.period ?? 0
    const builds = b.count("replay-built")
    const stamps = b.count("stamp")
    b.loop.state.phase = "failed"
    b.loop.state.finish = "compaction-failed"
    b.script.set("unit load portable-runtime", { code: 0, stdout: "page one moved", stderr: "" })
    await b.handlers.get("context")?.(context())
    expect(b.loop.state.phase).toBe("continued")
    expect(b.events.some((line) => line.event === "loop-recovered" && line.data.mode === "rebuilt")).toBe(true)
    expect(b.count("replay-built")).toBe(builds + 1)
    expect(b.count("stamp")).toBe(stamps + 1)
    expect((await b.stored())?.period).toBe(period + 1)
    b.stop()
  })
})

describe("auto compaction during phase handed", () => {
  test("completes the round, promotes period 2, and yields 0 replay-placement-missing and 0 compaction-ended-unrelated", async () => {
    const b = await bench()
    const first = await b.replay.buildNext("session", "portable-runtime")
    expect(first?.period).toBe(1)
    const loop = b.loop
    loop.state.period = first?.period ?? 0
    loop.observe(1200, "tool-calls")
    loop.request()
    loop.handoff("e1")
    await b.runtime.sealRound("session", loop, "handoff-tool")
    const sealed = await b.stored()
    expect(sealed?.period).toBe(2)
    expect(loop.state.phase).toBe("handed")

    // Pre-compaction throwaway request keeps period 1 active (Bug A).
    await b.handlers.get("context")?.({
      sessionID: "session",
      model: { providerID: "deepseek", id: "deepseek-flash" },
      system: [],
      messages: prompt(),
      options: {},
    })
    const beforePlaced = [...b.events].reverse().find((line) => line.event === "replay-placed")
    expect(beforePlaced?.data.period).toBe(1)

    // OpenCode auto-compacts before idle fires.
    const compactEvent: Record<string, unknown> = { sessionID: "session", system: [], messages: prompt() }
    await b.handlers.get("compaction")?.(compactEvent)
    expect(compactEvent.result).toBeDefined()
    expect(loop.state.phase).toBe("compacting")

    b.feed.push({
      type: "session.compaction.ended",
      data: { sessionID: "session", reason: "auto", text: "summary", tokens: {}, cost: 0 },
    })
    await tick(() => b.events.some((line) => line.event === "compaction-ended"))
    expect(loop.state.phase).toBe("continued")

    // Next request promotes period 2 cleanly with no placement miss or unrelated compaction.
    await b.handlers.get("context")?.({
      sessionID: "session",
      model: { providerID: "deepseek", id: "deepseek-flash" },
      system: [],
      messages: prompt(),
      options: {},
    })
    const afterPlaced = [...b.events].reverse().find((line) => line.event === "replay-placed")
    expect(afterPlaced?.data.period).toBe(2)
    expect(afterPlaced?.data.hash).toBe(sealed?.hash)
    expect(b.count("replay-placement-missing")).toBe(0)
    expect(b.count("compaction-ended-unrelated")).toBe(0)
    b.stop()
  })
})
