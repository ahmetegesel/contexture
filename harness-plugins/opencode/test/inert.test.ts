import { afterAll, describe, expect, mock, test } from "bun:test"
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { INERT_LINE } from "../../core/src/lines"
import { CURRENT_RECORD_FORMAT, recordFormatOf, recordSwitch } from "../src/inert"

/**
 * The record switch and the inert plugin on an older record format.
 *
 * On a workspace at record format 2 the plugin takes over again: the setup
 * registers the command, the tools, the law block, the hooks, and the event
 * stream, and no inert line is sent. On a workspace at record format 0 or 1 the
 * plugin takes over nothing and registers only one context hook that tells the
 * user and the agent, once per session, in one plain line, to run ctx migrate.
 */

mock.module("@opencode/plugin", () => ({
  Plugin: { define: (definition: unknown) => definition },
}))

interface SetupModule {
  setupPlugin: (ctx: unknown, overrides?: Record<string, unknown>) => Promise<() => void>
  default: { id: string; setup: (ctx: unknown) => Promise<() => void> }
}

const loaded = (await import("../src/index")) as unknown as SetupModule

const root = join(process.cwd(), ".contexture/tmp/r2-plugin-inert/inert-test")

afterAll(() => {
  rmSync(root, { recursive: true, force: true })
})

const workspace = (name: string, config: string | null): string => {
  const directory = join(root, name)
  rmSync(directory, { recursive: true, force: true })
  mkdirSync(join(directory, ".contexture"), { recursive: true })
  if (config !== null) writeFileSync(join(directory, ".contexture", "config"), config)
  return directory
}

interface Sent {
  sessionID: string
  text: string
  delivery?: string
  metadata?: Record<string, unknown>
}

interface Recorder {
  hooks: Map<string, (event: Record<string, unknown>) => Promise<void>>
  tools: unknown[]
  commands: unknown[]
  toolHooks: Map<string, (event: Record<string, unknown>) => Promise<void>>
  sent: Sent[]
  rows: Map<string, string>
  compacts: number
  subscribed: boolean
  modelLists: number
  runCalls: string[][]
}

const recorder = (): Recorder => ({
  hooks: new Map(),
  tools: [],
  commands: [],
  toolHooks: new Map(),
  sent: [],
  rows: new Map(),
  compacts: 0,
  subscribed: false,
  modelLists: 0,
  runCalls: [],
})

const contextOf = (directory: string, rec: Recorder) => ({
  location: { directory },
  storage: {
    get: async (key: string) => rec.rows.get(key),
    set: async (key: string, value: string) => {
      rec.rows.set(key, value)
    },
  },
  model: {
    list: async () => {
      rec.modelLists += 1
      return { data: [] }
    },
  },
  session: {
    synthetic: async (input: Sent) => {
      rec.sent.push(input)
      return { id: "msg_sent_" + rec.sent.length }
    },
    context: async () => [],
    compact: async () => {
      rec.compacts += 1
    },
    hook: async (name: string, handler: (event: Record<string, unknown>) => Promise<void>) => {
      rec.hooks.set(name, handler)
      return undefined
    },
  },
  command: {
    transform: async (edit: (editor: { add: (spec: unknown) => void }) => void) => {
      edit({ add: (spec) => rec.commands.push(spec) })
    },
  },
  tool: {
    transform: async (edit: (editor: { add: (spec: unknown) => void }) => void) => {
      edit({ add: (spec) => rec.tools.push(spec) })
    },
    hook: async (name: string, handler: (event: Record<string, unknown>) => Promise<void>) => {
      rec.toolHooks.set(name, handler)
      return undefined
    },
  },
  event: {
    subscribe: () => {
      rec.subscribed = true
      return (async function* () {})()
    },
  },
})

const fakeRun = (rec: Recorder, probeCode: number) => async (args: string[]) => {
  rec.runCalls.push(args)
  return {
    code: probeCode,
    stdout: "",
    stderr:
      probeCode === 0
        ? ""
        : "ctx: this workspace is at record format 1; run ctx migrate to move it to format 2 first (ERR_INVALID_TRANSITION)\n",
  }
}

const expectInertLine = async (
  rec: Recorder,
  sessionID: string,
  expectSeen: number,
): Promise<void> => {
  const event = {
    sessionID,
    system: [{ type: "text", text: "the system prompt" }],
    messages: [{ id: "msg_user", role: "user", content: [{ type: "text", text: "hello" }] }],
    options: {},
  }
  const before = JSON.stringify(event)
  const hook = rec.hooks.get("context")
  expect(hook).toBeDefined()
  await hook?.(event)
  expect(rec.sent).toHaveLength(expectSeen + 1)
  expect(rec.sent[expectSeen].sessionID).toBe(sessionID)
  expect(rec.sent[expectSeen].text).toBe(INERT_LINE)
  expect(rec.sent[expectSeen].metadata?.source).toBe("contexture-plugin")
  expect(rec.sent[expectSeen].metadata?.step).toBe("inert")
  // The request itself is left exactly as it came: no block, no replay, no order.
  expect(JSON.stringify(event)).toBe(before)
  await hook?.(event)
  expect(rec.sent).toHaveLength(expectSeen + 1)
}

const expectNothingRegistered = (rec: Recorder): void => {
  expect(rec.tools).toEqual([])
  expect(rec.commands).toEqual([])
  expect(rec.toolHooks.size).toBe(0)
  expect(rec.subscribed).toBe(false)
  expect(rec.rows.size).toBe(0)
  expect(rec.compacts).toBe(0)
  expect(rec.modelLists).toBe(0)
  expect([...rec.hooks.keys()]).toEqual(["context"])
  for (const absent of ["compaction", "experimental.idle", "prompt"]) {
    expect(rec.hooks.has(absent), absent).toBe(false)
  }
}

describe("the record format reading", () => {
  test("reads an explicit format, an absent or malformed value, and the shell-era entry", () => {
    const two = workspace("format-two", "record.format: 2\n")
    const one = workspace("format-one", "# comment\nsearch.timeout: 10\nrecord.format = 1\n")
    const absent = workspace("format-absent", "search.timeout: 10\n")
    const malformed = workspace("format-malformed", "record.format: two\n")
    const quoted = workspace("format-quoted", 'record.format: "2"\n')
    const shell = workspace("format-shell", "record.format: 1\n")
    writeFileSync(join(shell, ".contexture", "ctx"), "")
    expect(recordFormatOf(two)).toBe(2)
    expect(recordFormatOf(one)).toBe(1)
    expect(recordFormatOf(absent)).toBeNull()
    expect(recordFormatOf(malformed)).toBeNull()
    expect(recordFormatOf(quoted)).toBe(2)
    expect(recordFormatOf(shell)).toBe(0)
    expect(CURRENT_RECORD_FORMAT).toBe(2)
  })

  test("the switch is the record format: format 2 and an absent format take over without one ctx call", async () => {
    const two = workspace("switch-two", "record.format: 2\n")
    const rec = recorder()
    const answer = await recordSwitch(two, fakeRun(rec, 1))
    expect(answer).toEqual({ inert: false, format: 2, reason: "new-record" })
    expect(rec.runCalls).toEqual([])

    const absent = workspace("switch-absent", null)
    const recAbsent = recorder()
    const absentAnswer = await recordSwitch(absent, fakeRun(recAbsent, 1))
    expect(absentAnswer).toEqual({ inert: false, format: 2, reason: "new-record" })
    expect(recAbsent.runCalls).toEqual([])
  })

  test("format 1 and format 0 are inert naming ctx migrate, with no probe and no old-record branch", async () => {
    const one = workspace("switch-one", "record.format: 1\n")
    const recOne = recorder()
    const answerOne = await recordSwitch(one, fakeRun(recOne, 0))
    expect(answerOne).toEqual({ inert: true, format: 1, reason: "migrate-required" })
    expect(recOne.runCalls).toEqual([])

    const zero = workspace("switch-zero", "record.format: 1\n")
    writeFileSync(join(zero, ".contexture", "ctx"), "")
    const recZero = recorder()
    const answerZero = await recordSwitch(zero, fakeRun(recZero, 0))
    expect(answerZero).toEqual({ inert: true, format: 0, reason: "migrate-required" })
    expect(recZero.runCalls).toEqual([])
  })
})

describe("the plugin on the new record", () => {
  test("the default export registers the command, tools, block, and hooks on a format 2 workspace", async () => {
    expect(loaded.default.id).toBe("contexture.opencode")
    expect(typeof loaded.default.setup).toBe("function")
    const two = workspace("default-export-two", "record.format: 2\n")
    const rec = recorder()
    const dispose = await loaded.default.setup(contextOf(two, rec))
    expect(rec.commands.length).toBeGreaterThan(0)
    expect(rec.tools.length).toBeGreaterThan(0)
    expect(rec.toolHooks.size).toBeGreaterThan(0)
    expect(rec.subscribed).toBe(true)
    expect(rec.hooks.has("context")).toBe(true)
    expect(rec.hooks.has("compaction")).toBe(true)
    expect(rec.sent).toEqual([])
    expect(existsSync(join(two, ".contexture/tmp/opencode-plugin/plugin.log"))).toBe(true)
    dispose()
  })

  test("format 2 registers the command, the tools, the block, the hooks, and sends no inert line", async () => {
    const two = workspace("setup-two", "record.format: 2\n")
    const rec = recorder()
    const dispose = await loaded.setupPlugin(contextOf(two, rec), { run: fakeRun(rec, 1) })
    expect(rec.runCalls).toEqual([])
    expect(rec.commands.length).toBeGreaterThan(0)
    expect(rec.tools.length).toBeGreaterThan(0)
    expect(rec.toolHooks.size).toBeGreaterThan(0)
    expect([...rec.hooks.keys()].sort()).toEqual(["compaction", "context", "experimental.idle", "prompt"])
    expect(rec.subscribed).toBe(true)
    expect(rec.sent).toEqual([])
    dispose()
  })

  test("format 1 registers the same inert line and nothing that takes over", async () => {
    const one = workspace("setup-one-gated", "record.format: 1\n")
    const rec = recorder()
    const dispose = await loaded.setupPlugin(contextOf(one, rec), { run: fakeRun(rec, 1) })
    expect(rec.runCalls).toEqual([])
    expectNothingRegistered(rec)
    await expectInertLine(rec, "session-gated", 0)
    dispose()
    expect(rec.compacts).toBe(0)
  })

  test("the inert line is one plain line naming ctx migrate", () => {
    expect(INERT_LINE).not.toContain("\n")
    expect(INERT_LINE).toContain("takes over nothing")
    expect(INERT_LINE).toContain("ctx migrate")
    expect(INERT_LINE).toContain("older format")
  })
})
