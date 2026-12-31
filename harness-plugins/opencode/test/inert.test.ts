import { afterAll, describe, expect, mock, test } from "bun:test"
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { INERT_LINE, heldLine } from "../../core/src/lines"
import { CURRENT_RECORD_FORMAT, recordFormatOf, recordSwitch } from "../src/inert"

/**
 * The inert switch and the inert plugin on the new record.
 *
 * On a workspace at record format 2, and on a format 1 workspace under the new
 * ctx whose format gate refuses the unit commands, the plugin registers nothing
 * that takes over: no command, no tool, no law block, no replay, no stamp, no
 * handoff order, no idle carry-on, and no compaction hook, so OpenCode's own
 * compaction runs as without the plugin. It registers only one context hook
 * that tells the user and the agent, once per session, in one plain line, that
 * the plugin is inert on the new record until it is reworked.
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

  test("the switch is the record format once: format 2 goes inert without one ctx call", async () => {
    const two = workspace("switch-two", "record.format: 2\n")
    const rec = recorder()
    const answer = await recordSwitch(two, fakeRun(rec, 1))
    expect(answer).toEqual({ inert: true, format: 2, reason: "new-record" })
    expect(rec.runCalls).toEqual([])

    const absent = workspace("switch-absent", null)
    const recAbsent = recorder()
    const absentAnswer = await recordSwitch(absent, fakeRun(recAbsent, 1))
    expect(absentAnswer).toEqual({ inert: true, format: 2, reason: "new-record" })
    expect(recAbsent.runCalls).toEqual([])
  })

  test("format 1 under the new ctx is refused the unit commands, so the switch is inert", async () => {
    const one = workspace("switch-one-gated", "record.format: 1\n")
    const rec = recorder()
    const answer = await recordSwitch(one, fakeRun(rec, 1))
    expect(answer).toEqual({ inert: true, format: 1, reason: "format-one-gated" })
    expect(rec.runCalls).toEqual([["unit", "list"]])
  })

  test("format 1 under the older ctx answers the unit commands, so the switch does not go inert", async () => {
    const one = workspace("switch-one-old", "record.format: 1\n")
    const rec = recorder()
    const answer = await recordSwitch(one, fakeRun(rec, 0))
    expect(answer).toEqual({ inert: false, format: 1, reason: "old-record" })
    expect(rec.runCalls).toEqual([["unit", "list"]])
  })
})

describe("the plugin on the new record", () => {
  test("the default export is wired to the inert setup on a format 2 workspace", async () => {
    expect(loaded.default.id).toBe("contexture.opencode")
    expect(typeof loaded.default.setup).toBe("function")
    const two = workspace("default-export-two", "record.format: 2\n")
    const rec = recorder()
    const dispose = await loaded.default.setup(contextOf(two, rec))
    expectNothingRegistered(rec)
    await expectInertLine(rec, "session-default", 0)
    expect(existsSync(join(two, ".contexture/tmp/opencode-plugin/plugin.log"))).toBe(true)
    dispose()
  })

  test("format 2 registers nothing that takes over and says the one inert line once per session", async () => {
    const two = workspace("setup-two", "record.format: 2\n")
    const rec = recorder()
    const dispose = await loaded.setupPlugin(contextOf(two, rec), { run: fakeRun(rec, 1) })
    expect(rec.runCalls).toEqual([])
    expectNothingRegistered(rec)
    await expectInertLine(rec, "session-one", 0)
    await expectInertLine(rec, "session-two", 1)
    dispose()
    expect(rec.compacts).toBe(0)
    expect(rec.sent.map((line) => line.text)).toEqual([INERT_LINE, INERT_LINE])
  })

  test("format 1 under the new ctx registers the same inert line and nothing that takes over", async () => {
    const one = workspace("setup-one-gated", "record.format: 1\n")
    const rec = recorder()
    const dispose = await loaded.setupPlugin(contextOf(one, rec), { run: fakeRun(rec, 1) })
    expect(rec.runCalls).toEqual([["unit", "list"]])
    expectNothingRegistered(rec)
    await expectInertLine(rec, "session-gated", 0)
    dispose()
    expect(rec.compacts).toBe(0)
  })

  test("the inert line is one plain line naming the new record and the rework", () => {
    expect(INERT_LINE).not.toContain("\n")
    expect(INERT_LINE).toContain("inert on the new record")
    expect(INERT_LINE).toContain("until it is reworked")
    expect(INERT_LINE).toContain("takes over nothing")
    expect(INERT_LINE).toContain("OpenCode's own compaction runs as without the plugin")
  })

  test("format 1 under an older ctx fails the held text check and the session is held with one line", async () => {
    const one = workspace("setup-one-old", "record.format: 1\n")
    writeFileSync(join(one, "AGENTS.md"), "# an older loader\n  an old rule\n")
    writeFileSync(join(one, "AGENTS.generated.md"), "@laws\n  an old law line\n")
    const rec = recorder()
    const dispose = await loaded.setupPlugin(contextOf(one, rec), { run: fakeRun(rec, 0) })
    expect(rec.runCalls).toEqual([["unit", "list"]])
    expect(rec.tools.length).toBeGreaterThan(0)
    const event = {
      sessionID: "session-old-record",
      system: [{ type: "text", text: "the system prompt" }],
      messages: [{ id: "msg_user", role: "user", content: [{ type: "text", text: "hello" }] }],
      options: {},
    }
    const before = JSON.stringify(event)
    const hook = rec.hooks.get("context")
    expect(hook).toBeDefined()
    await hook?.(event)
    expect(rec.sent).toHaveLength(1)
    expect(rec.sent[0].text).toBe(heldLine("loader"))
    expect(rec.sent[0].metadata?.reason).toBe("text-loader")
    expect(JSON.stringify(event)).toBe(before)
    dispose()
  })
})
