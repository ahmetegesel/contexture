import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gauge } from "../../core/src/gauge"
import { Loop } from "../../core/src/phase"
import { loadConfig, validateConfig, type Config } from "../src/config"
import type { PluginContext } from "../src/deps"
import { subscribeEvents } from "../src/events"
import { registerHooks } from "../src/hooks"
import type { LoopRuntime } from "../src/loop"
import type { Metering } from "../src/metering"
import type { ReplayRuntime } from "../src/replay"
import { createState, makeSession, type SessionState } from "../src/state"

/**
 * The no-act drills: watch only, the user stop, and a lane, driven through the
 * real hooks and event stream over a fake OpenCode. It writes one log and one
 * session export per scenario, so "acts on nothing" is asserted on the record
 * the harness would keep, never on memory.
 */

const root = process.env.NO_ACT_DRILL_ROOT ?? join(process.cwd(), ".contexture/tmp/build-the-fallbacks/no-act")
const out = join(root, "out")
mkdirSync(out, { recursive: true })

interface Stored {
  id: string
  type: string
  text: string
  metadata?: Record<string, unknown>
  time: { created: number }
}

const feed = () => {
  const queue: Record<string, unknown>[] = []
  let wake: (() => void) | null = null
  return {
    subscribe: () => ({
      [Symbol.asyncIterator]: () => ({
        async next() {
          if (queue.length > 0) return { value: queue.shift(), done: false }
          await new Promise<void>((resolve) => (wake = resolve))
          return { value: queue.shift(), done: false }
        },
      }),
    }),
    push: (event: Record<string, unknown>) => {
      queue.push(event)
      const resolve = wake
      wake = null
      resolve?.()
    },
  }
}

const tick = async (predicate: () => boolean) => {
  for (let index = 0; index < 200; index++) {
    if (predicate()) return true
    await new Promise((resolve) => setTimeout(resolve, 1))
  }
  return predicate()
}

const now = () => Date.now()
const user = (text: string): Stored => ({ id: "msg_user_1", type: "user", text, time: { created: now() } })
const assistant = (text: string): Stored => ({ id: "msg_assistant_1", type: "assistant", text, time: { created: now() } })

interface Bench {
  log: Array<{ event: string; data: Record<string, unknown> }>
  sent: string[]
  compacts: () => number
  places: () => number
  messages: Stored[]
  events: ReturnType<typeof feed>
  handlers: Map<string, (event: Record<string, unknown>) => Promise<void>>
  state: SessionState
  loop: Loop
  stop: () => void
}

const bench = async (options: { watchOnly: boolean; loop?: Loop; config?: Config }): Promise<Bench> => {
  const loop = options.loop ?? new Loop({ line: 1000, handoffSteps: 4, handoffTries: 1 })
  const config = options.config ?? validateConfig({ unit: "portable-runtime", nativeLineTokens: 60000, lineTokens: 1000 })
  const state = createState(config)
  state.line = 1000
  state.reserve = 100
  state.loops.set("session", loop)
  state.mapped.set("session", "portable-runtime")
  state.mapped.set("parent", "portable-runtime")
  state.children.set("lane", "parent")
  state.modelBySession.set("session", "deepseek/deepseek-flash")
  state.modelBySession.set("parent", "deepseek/deepseek-flash")
  state.gaugeByModel.set("deepseek/deepseek-flash", gauge(1048576, 1000))

  const log: Array<{ event: string; data: Record<string, unknown> }> = []
  const sent: string[] = []
  const messages: Stored[] = []
  const eventsFeed = feed()
  let compacts = 0
  let places = 0
  const store = {
    async get() {
      return undefined
    },
    async set() {},
  }
  const session = makeSession({ storage: store, config, log: (event, data) => log.push({ event, data: data ?? {} }), state })
  session.unitOf = async (sessionID: string) =>
    sessionID === "lane" ? null : sessionID === "parent" || sessionID === "session" ? "portable-runtime" : null
  const replay = {
    place: async (event: { sessionID: string; messages: unknown[] }) => {
      if (event.sessionID === "lane") {
        places += 1
        event.messages.push({
          id: "msg_fabricated_1",
          role: "assistant",
          content: [{ type: "tool-call", id: "call_fabricated_1", name: "shell", input: { command: "ctx compose" } }],
        })
        return { messages: event.messages, at: 0, suffixAt: null }
      }
      return null
    },
    observeLoad: async () => {},
    buildNext: async () => null,
    recordHash: async () => ({ hash: "baseline", pages: 19 }),
    stored: async () => null,
  } as unknown as ReplayRuntime
  let seals = 0
  const runtime = {
    sealRound: async () => {
      seals += 1
    },
    continueAfterCompaction: async () => {},
    stopOnStorageError: async () => {},
    waitFor: async () => {},
    sealedRound: () => true,
    refreshTotal: async () => 1200,
    recordHash: async () => ({ hash: "baseline", pages: 19 }),
  } as unknown as LoopRuntime
  const meter = {
    resolveLine: async () => {},
    weigh: async () => null,
    weightGauge: () => gauge(1048576, 1000),
    gaugeNow: () => gauge(1048576, 1000),
    lineNow: () => 1000,
  } as unknown as Metering
  const handlers = new Map<string, (event: Record<string, unknown>) => Promise<void>>()
  const ctx = {
    storage: store,
    session: {
      synthetic: async (input: { text: string; metadata?: Record<string, unknown> }) => {
        sent.push(input.text)
        messages.push({
          id: "msg_synthetic_" + sent.length,
          type: "synthetic",
          text: input.text,
          metadata: input.metadata,
          time: { created: now() },
        })
        return { id: "msg_sent_" + sent.length }
      },
      context: async () => [],
      compact: async () => {
        compacts += 1
      },
    },
    model: { list: async () => ({ data: [] }) },
    event: { subscribe: () => eventsFeed.subscribe() },
  } as unknown as PluginContext & { event: { subscribe: unknown } }
  const block = {
    place: async () => ({
      kind: "placed" as const,
      form: "unit" as const,
      text: "",
      bytes: 0,
      hash: "",
      removedParts: 0,
      dropped: [] as string[],
    }),
    order: async () => "handoff",
    invalidate: () => {},
    bytes: () => 0,
  }
  await registerHooks({
    ctx: ctx as never,
    config,
    watchOnly: options.watchOnly,
    session,
    state,
    meter,
    loop: runtime,
    replay,
    texts: { check: () => null },
    block,
    log: (event, data) => log.push({ event, data: data ?? {} }),
    hook: async (name, handler) => {
      handlers.set(name, handler as never)
      return undefined
    },
  })
  const controller = subscribeEvents({
    ctx: ctx as never,
    config,
    watchOnly: options.watchOnly,
    session,
    state,
    meter,
    loop: runtime,
    block,
    log: (event, data) => log.push({ event, data: data ?? {} }),
  })
  await tick(() => true)
  return {
    log,
    sent,
    compacts: () => compacts,
    places: () => places,
    messages,
    events: eventsFeed,
    handlers,
    state,
    loop,
    stop: () => controller.abort(),
  }
}

const exportOf = (sessionID: string, title: string, messages: Stored[]) => ({
  info: { id: sessionID, title, outcome: "succeeded", time: { created: now(), updated: now() } },
  messages,
})

const write = (name: string, value: unknown) => writeFileSync(join(out, name), JSON.stringify(value, null, 2) + "\n")

const step = (sessionID: string, total: number) => ({
  type: "session.step.ended",
  data: {
    sessionID,
    tokens: { input: total, output: 0, reasoning: 0, cache: { read: 0, write: 0 } },
    finish: "tool-calls",
  },
})

const watch = async () => {
  const b = await bench({ watchOnly: true })
  b.messages.push(user("watch this session"))
  await b.handlers.get("context")?.({
    sessionID: "session",
    model: { providerID: "deepseek", id: "deepseek-flash" },
    system: [],
    messages: b.messages,
    options: {},
  })
  b.events.push(step("session", 1200))
  await tick(() => b.log.some((line) => line.event === "watch-step"))
  b.messages.push(assistant("the model's own step"))
  b.events.push({
    type: "session.compaction.ended",
    data: { sessionID: "session", reason: "auto", text: "a summary", tokens: {}, cost: 0 },
  })
  await tick(() => b.log.some((line) => line.event === "watch-compaction-ended"))
  await b.handlers.get("experimental.idle")?.({ sessionID: "session" })
  b.stop()
  const watchStep = b.log.find((line) => line.event === "watch-step")
  const facts = {
    scenario: "watch",
    places: b.places(),
    synthetics: b.sent.length,
    compactions: b.compacts(),
    wouldOrder: watchStep?.data.wouldOrder,
    crossed: watchStep?.data.crossed,
    log: b.log.map((line) => line.event),
    exportMessages: b.messages.map((message) => message.type),
    export: exportOf("ses_watch", "watch only", b.messages),
  }
  write("watch.json", facts)
  if (b.places() !== 0) throw new Error("watch only placed a replay")
  if (b.sent.length !== 0) throw new Error("watch only sent a synthetic line")
  if (b.compacts() !== 0) throw new Error("watch only requested a compaction")
  if (b.messages.some((message) => message.type === "synthetic")) throw new Error("watch only stored a synthetic")
  if (b.messages.some((message) => message.type === "compaction")) throw new Error("watch only stored a compaction")
  return facts
}

const stop = async () => {
  const loop = new Loop({ line: 1000, handoffSteps: 4, handoffTries: 1 })
  const b = await bench({ watchOnly: false, loop })
  b.messages.push(user("work the ballast"))
  await b.handlers.get("context")?.({
    sessionID: "session",
    model: { providerID: "deepseek", id: "deepseek-flash" },
    system: [],
    messages: b.messages,
    options: {},
  })
  b.events.push(step("session", 1200))
  await tick(() => b.sent.length === 1)
  const beforeStop = b.sent.length
  b.events.push({ type: "session.execution.interrupted", data: { sessionID: "session", reason: "user" } })
  await tick(() => b.log.some((line) => line.event === "user-stop"))
  await b.handlers.get("experimental.idle")?.({ sessionID: "session" })
  b.events.push(step("session", 1200))
  await tick(() => b.log.some((line) => line.event === "step-ended"))
  await new Promise((resolve) => setTimeout(resolve, 10))
  const afterStop = b.sent.length
  await b.handlers.get("prompt")?.({ sessionID: "session", prompt: { text: "continue" } })
  await b.handlers.get("experimental.idle")?.({ sessionID: "session" })
  const afterPrompt = b.sent.length
  b.messages.push(assistant("the model's own step"))
  b.stop()
  const facts = {
    scenario: "stop",
    beforeStop,
    afterStop,
    afterPrompt,
    stopped: loop.state.stopped,
    phase: loop.state.phase,
    log: b.log.map((line) => line.event),
    synthetics: b.sent,
    export: exportOf("ses_stop", "user stop", b.messages),
  }
  write("stop.json", facts)
  if (beforeStop !== 1) throw new Error("no order was served before the stop")
  if (afterStop !== 1) throw new Error("the stop let an order through")
  if (afterPrompt !== 2) throw new Error("the next user message did not resume the order")
  if (b.log.some((line) => line.event === "continuation")) throw new Error("a continuation followed the stop")
  return facts
}

const lane = async () => {
  const b = await bench({ watchOnly: false })
  b.events.push({
    type: "session.created",
    data: { sessionID: "lane", parentID: "session", agent: "build", title: "lane" },
  })
  await tick(() => b.log.some((line) => line.event === "session-created"))
  b.messages.push(user("the dispatcher's brief"))
  await b.handlers.get("context")?.({
    sessionID: "lane",
    model: { providerID: "deepseek", id: "deepseek-flash" },
    system: [],
    messages: b.messages,
    options: {},
  })
  await b.handlers.get("experimental.idle")?.({ sessionID: "lane" })
  b.events.push(step("lane", 5000))
  await tick(() => b.log.some((line) => line.event === "step-unmapped"))
  b.events.push({ type: "session.compaction.ended", data: { sessionID: "lane", reason: "auto", text: "x", tokens: {}, cost: 0 } })
  await tick(() => b.log.some((line) => line.event === "lane-compaction"))
  b.messages.push(assistant("the lane's own step"))
  b.stop()
  const facts = {
    scenario: "lane",
    places: b.places(),
    synthetics: b.sent.length,
    compactions: b.compacts(),
    log: b.log.map((line) => line.event),
    exportMessages: b.messages.map((message) => message.type),
    export: exportOf("ses_lane", "a lane", b.messages),
  }
  write("lane.json", facts)
  if (b.places() !== 1) throw new Error("the lane did not place its replay")
  if (b.sent.length !== 0) throw new Error("the lane sent a synthetic line")
  if (b.compacts() !== 0) throw new Error("the lane requested a compaction")
  return facts
}

const product = async () => {
  const root = join(import.meta.dir, "../../..")
  const config = loadConfig(root)
  const bootCommands = ["ctx docs query --index", "ctx docs query workspace conventions"]
  if (config.watchOnly !== false) throw new Error("the committed product configuration is watch only")
  if (config.linePercent !== 57.5) throw new Error("the committed product configuration does not set the 57.5 percent line")
  if (config.unit !== "") throw new Error("the committed product configuration names a fallback unit")
  if (config.lineTokens !== 0) throw new Error("the committed product configuration lowers the line")
  if (config.nativeLineTokens !== 0) throw new Error("the committed product configuration declares a native line")
  if (config.evidenceDir !== "") throw new Error("the committed product configuration writes an evidence folder")
  if (config.logPath !== ".contexture/tmp/opencode-plugin/plugin.log")
    throw new Error("the committed product configuration moves the log")
  if (config.meterPath !== ".contexture/tmp/opencode-plugin/weight.json")
    throw new Error("the committed product configuration moves the meter")
  if (JSON.stringify(config.bootCommands) !== JSON.stringify(bootCommands))
    throw new Error("the committed product configuration does not carry the two boot commands")
  const b = await bench({ watchOnly: config.watchOnly, config })
  b.messages.push(user("the product's first request"))
  await b.handlers.get("context")?.({
    sessionID: "fresh",
    model: { providerID: "opencode-go", id: "deepseek-v4.1-flash" },
    system: [],
    messages: b.messages,
    options: {},
  })
  b.events.push(step("fresh", 1200))
  await tick(() => b.log.some((line) => line.event === "step-unmapped"))
  b.events.push({
    type: "session.compaction.ended",
    data: { sessionID: "fresh", reason: "auto", text: "a summary", tokens: {}, cost: 0 },
  })
  await tick(() => b.log.some((line) => line.event === "compaction-hook"))
  await b.handlers.get("experimental.idle")?.({ sessionID: "fresh" })
  await b.handlers.get("prompt")?.({ sessionID: "fresh", prompt: { text: "a later message" } })
  b.messages.push(assistant("the model's own step"))
  b.stop()
  const watched = b.log.filter((line) => line.event.startsWith("watch-")).map((line) => line.event)
  const requests = b.log.filter((line) => line.event === "request").length
  const facts = {
    scenario: "product",
    watchOnly: config.watchOnly,
    linePercent: config.linePercent,
    unit: config.unit,
    lineTokens: config.lineTokens,
    nativeLineTokens: config.nativeLineTokens,
    evidenceDir: config.evidenceDir,
    logPath: config.logPath,
    meterPath: config.meterPath,
    bootCommands: config.bootCommands,
    places: b.places(),
    synthetics: b.sent.length,
    compactions: b.compacts(),
    stamps: b.log.filter((line) => line.event === "stamp").length,
    requests,
    watched,
    exportMessages: b.messages.map((message) => message.type),
  }
  write("product.json", facts)
  if (watched.length !== 0) throw new Error("the product configuration read the watch path")
  if (requests !== 1) throw new Error("the product configuration never read the acting request path")
  if (b.places() !== 0) throw new Error("the product configuration placed a replay")
  if (b.sent.length !== 0) throw new Error("the product configuration sent a synthetic line")
  if (b.compacts() !== 0) throw new Error("the product configuration requested a compaction")
  if (facts.stamps !== 0) throw new Error("the product configuration stamped a period")
  if (b.messages.some((message) => message.type === "synthetic" || message.type === "compaction"))
    throw new Error("the product configuration stored a synthetic or a compaction")
  return facts
}

const result = { watch: await watch(), stop: await stop(), lane: await lane(), product: await product() }
write("no-act.json", result)
console.log(JSON.stringify(result, null, 2))
