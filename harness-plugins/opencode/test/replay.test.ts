import { afterAll, describe, expect, test } from "bun:test"
import { mkdirSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { Loop } from "../../core/src/phase"
import { CALL_LINE, fabricatedBytes, fabricate, hashPages, hashReplay, OPENING_LINE, openingLine, PRE_STAMP_LINE, REPLAY_MARKER, replayKey, sha256, type ReplayRecord } from "../../core/src/replay"
import { continuation } from "../../core/src/lines"
import type { Store } from "../../core/src/session"
import { defaults, type Config } from "../src/config"
import { makeReplay, type ReplayDeps, type ToolLike } from "../src/replay"
import type { Session } from "../src/state"

const root = join(process.cwd(), ".contexture/tmp/build-the-replayed-boot/replay-test")
const directory = join(root, "workspace")

afterAll(() => {
  rmSync(root, { recursive: true, force: true })
})

interface Bench {
  replay: ReturnType<typeof makeReplay>
  calls: string[]
  events: Array<{ event: string; data: Record<string, unknown> }>
  rows: Map<string, string>
  stored: () => Promise<ReplayRecord | null>
  built: () => ReplayRecord | null
  watch: () => { unit: string; anchor: string; bytes: number; steps: number } | undefined
  script: Map<string, { code: number; stdout: string; stderr: string }>
  refused: Array<Record<string, unknown>>
  mapped: (sessionID: string) => string | undefined
}

const config = (over: Partial<Config> = {}): Config => ({
  ...defaults,
  bootCommands: ["ctx docs query --index", "ctx docs query workspace conventions"],
  ...over,
})

const bench = (
  over: Partial<Config> = {},
  seed: Record<string, string> = {},
  limits?: () => { line: number; reserve: number },
  onCall?: (args: string[]) => void,
): Bench => {
  mkdirSync(directory, { recursive: true })
  writeFileSync(join(directory, "AGENTS.local.md"), "# local\n")
  const calls: string[] = []
  const events: Array<{ event: string; data: Record<string, unknown> }> = []
  const refused: Array<Record<string, unknown>> = []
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
  const rows = new Map<string, string>(Object.entries(seed))
  const mapped = new Map<string, string>([["parent", "portable-runtime"]])
  const watches = new Map<string, { unit: string; anchor: string; bytes: number; steps: number }>()
  const store: Store = {
    async get(key) {
      return rows.get(key)
    },
    async set(key, value) {
      rows.set(key, value)
    },
  }
  const session = {
    unitOf: async (sessionID: string) => {
      const found = mapped.get(sessionID)
      if (found) return found
      const row = rows.get("session:" + sessionID)
      return typeof row === "string" && row !== "" ? row : null
    },
    map: async (sessionID: string, unit: string) => {
      const current = mapped.get(sessionID)
      if (current === unit) return "existing-same"
      if (current !== undefined) return "existing-other"
      mapped.set(sessionID, unit)
      return "stored"
    },
    loopFor: async () => new Loop({ line: 190000, handoffSteps: 4, handoffTries: 1 }),
    saveLoop: async () => {},
    watchFor: (sessionID: string) => {
      const found = watches.get(sessionID)
      if (found) return found
      const created = { unit: "", anchor: "", bytes: 0, steps: 0 }
      watches.set(sessionID, created)
      return created
    },
    held: () => null,
  } as unknown as Session
  let built: ReplayRecord | null = null
  const deps: ReplayDeps = {
    directory,
    config: config(over),
    log: (event, data) => events.push({ event, data: data ?? {} }),
    session,
    store,
    laneParent: (sessionID) => (sessionID === "lane" ? "parent" : null),
    limits,
    onRefused: async (input) => {
      refused.push(input as unknown as Record<string, unknown>)
    },
    now: () => new Date("2026-12-06T00:00:00.000Z"),
    onBuilt: async (_sessionID, record) => {
      built = record
    },
    run: async (args) => {
      const key = args.join(" ")
      calls.push("ctx " + key)
      onCall?.(args)
      return script.get(key) ?? { code: 0, stdout: key + "\n", stderr: "" }
    },
    cat: async (args) => {
      const key = "cat " + args.join(" ")
      calls.push(key)
      return script.get(key) ?? { code: 0, stdout: key + "\n", stderr: "" }
    },
    git: async (args) => {
      const key = "git " + args.join(" ")
      calls.push(key)
      return script.get(key) ?? { code: 0, stdout: key + "\n", stderr: "" }
    },
  }
  return {
    replay: makeReplay(deps),
    calls,
    events,
    rows,
    stored: async () => {
      const value = rows.get(replayKey("session"))
      return value ? (JSON.parse(value) as ReplayRecord) : built
    },
    built: () => built,
    watch: () => watches.get("session"),
    script,
    refused,
    mapped: (sessionID) => mapped.get(sessionID),
  }
}

const loaded = (unit = "portable-runtime", id = "call_load"): ToolLike => ({
  sessionID: "session",
  id,
  tool: "shell",
  status: "completed",
  input: { command: "ctx run ctx unit load " + unit },
  result: { metadata: { exit: 0 } },
})

const loadedLane = (unit = "portable-runtime", id = "call_load"): ToolLike => ({
  ...loaded(unit, id),
  sessionID: "lane",
})

const storedMessages = () => [
  { id: "msg_user", role: "user", content: [{ type: "text", text: "the brief" }] },
  {
    id: "msg_load",
    role: "assistant",
    content: [{ type: "tool-call", id: "call_load", name: "shell", input: { command: "ctx unit load portable-runtime" } }],
  },
  {
    id: "msg_load_result",
    role: "tool",
    content: [{ type: "tool-result", id: "call_load", name: "shell", result: { type: "text", value: "page one" } }],
  },
]

describe("the replay builder", () => {
  test("runs the record's steps: the load pages, the rhythm in force, the tree's status, and the stamp last", async () => {
    const b = bench()
    const record = await b.replay.buildNext("session", "portable-runtime")
    expect(record).not.toBeNull()
    expect(b.calls).toEqual([
      "ctx unit load portable-runtime",
      "ctx unit load portable-runtime 2",
      "ctx unit load portable-runtime 3",
      "ctx unit load portable-runtime 4",
      "ctx rhythm current portable-runtime",
      "git status -sb",
      "ctx unit stamp portable-runtime",
      "ctx unit load portable-runtime",
      "ctx unit load portable-runtime 2",
      "ctx unit load portable-runtime 3",
      "ctx unit load portable-runtime 4",
    ])
    expect(record?.pages).toBe(3)
    expect(record?.recordHash).toBe(hashPages(["page one", "page two", "page three"]))
    expect(record?.sealedHash).toBe(hashPages(["page one", "page two", "page three"]))
    expect(record?.hash).toBe(sha256(record?.replay ?? ""))
    expect(record?.prefix).toBe(0)
    expect(record?.loadCall).toBe("")
    expect(record?.stamped).toBe(true)
    expect(b.events.filter((line) => line.event === "stamp")).toHaveLength(1)
    expect(b.events.find((line) => line.event === "stamp")?.data.stdout).toBe("stamped portable-runtime at A3\n")
  })

  test("a failing step is placed with its real output and the replay goes on", async () => {
    const b = bench()
    b.script.set("rhythm current portable-runtime", { code: 2, stdout: "", stderr: "unknown unit\n" })
    const record = await b.replay.buildNext("session", "portable-runtime")
    expect(record).not.toBeNull()
    const messages = JSON.parse(record?.replay ?? "[]") as Array<{ content: Array<Record<string, unknown>> }>
    const failed = messages.find((message) =>
      message.content.some(
        (part) =>
          part?.type === "tool-call" &&
          (part.input as { command?: string } | undefined)?.command === "ctx rhythm current portable-runtime",
      ),
    )
    expect(failed).toBeDefined()
    const index = messages.indexOf(failed as { content: Array<Record<string, unknown>> })
    const result = messages[index + 1]?.content[0]?.result as { value?: string } | undefined
    expect(result?.value).toBe(REPLAY_MARKER + "unknown unit\n\nExit code: 2")
    const commands = messages.flatMap((message) =>
      message.content
        .filter((part) => part.type === "tool-call")
        .map((part) => (part.input as { command?: string } | undefined)?.command ?? ""),
    )
    expect(commands.at(-1)).toBe("ctx unit stamp portable-runtime")
    expect(b.calls.filter((call) => call === "ctx unit load portable-runtime")).toHaveLength(2)
  })

  test("the page loop ends on the first non-zero next page and the first page's failure acts on nothing", async () => {
    const b = bench()
    const record = await b.replay.buildNext("session", "portable-runtime")
    expect(record?.pages).toBe(3)
    expect(b.calls).toContain("ctx unit load portable-runtime 4")
    expect(record?.replay).not.toContain("unit load portable-runtime 4")
    expect(b.events.some((line) => line.event === "replay-page-loop-end" && line.data.code === 1)).toBe(true)

    const failed = bench()
    failed.script.set("unit load portable-runtime", { code: 1, stdout: "", stderr: "no record\n" })
    const none = await failed.replay.buildNext("session", "portable-runtime")
    expect(none).toBeNull()
    expect(failed.calls).not.toContain("ctx unit stamp portable-runtime")
    expect(failed.events.some((line) => line.event === "replay-refused" && line.data.code === 1)).toBe(true)
  })

  test("a refused stamp with the record unchanged stores the period without a stamp", async () => {
    const b = bench()
    b.script.set("unit stamp portable-runtime", { code: 1, stdout: "", stderr: "the unit is closed\n" })
    const record = await b.replay.buildNext("session", "portable-runtime")
    expect(record).not.toBeNull()
    expect(record?.stamped).toBe(false)
    expect(record?.recordHash).toBe(hashPages(["page one", "page two", "page three"]))
    expect(record?.sealedHash).toBe(record?.recordHash ?? "")
    expect(b.rows.get(replayKey("session"))).toBe(JSON.stringify(record))
    expect(b.events.some((line) => line.event === "stamp-refused")).toBe(true)
    expect(b.events.some((line) => line.event === "replay-built" && line.data.stamped === false)).toBe(true)
    const messages = JSON.parse(record?.replay ?? "[]") as Array<{ content: Array<Record<string, unknown>> }>
    const commands = messages.flatMap((message) =>
      message.content
        .filter((part) => part.type === "tool-call")
        .map((part) => (part.input as { command?: string } | undefined)?.command ?? ""),
    )
    expect(commands).not.toContain("ctx unit stamp portable-runtime")
    expect(commands).toContain("ctx unit load portable-runtime")
    expect(commands).toContain("git status -sb")
  })

  test("a refused stamp with the record moved stores nothing and the handoff stops", async () => {
    let stamped = false
    let b: Bench
    b = bench({}, {}, undefined, (args) => {
      const key = args.join(" ")
      if (key === "unit stamp portable-runtime") stamped = true
      if (stamped && key === "unit load portable-runtime") {
        // The record moved between the pre-stamp fetch and the check after the
        // refused stamp: the period cannot be adopted on an unchanged hash.
        b.script.set("unit load portable-runtime", { code: 0, stdout: "page one moved", stderr: "" })
      }
    })
    b.script.set("unit stamp portable-runtime", { code: 1, stdout: "", stderr: "the unit is closed\n" })
    const none = await b.replay.buildNext("session", "portable-runtime")
    expect(none).toBeNull()
    expect(b.rows.get(replayKey("session"))).toBeUndefined()
    expect(b.calls.filter((call) => call === "ctx unit load portable-runtime").length).toBe(2)
    expect(b.events.some((line) => line.event === "stamp-refused")).toBe(true)
    expect(b.events.some((line) => line.event === "replay-built")).toBe(false)
  })

  test("one hash across the requests of a period and a stable byte string", async () => {
    const b = bench()
    const record = await b.replay.buildNext("session", "portable-runtime")
    expect(record).not.toBeNull()
    const messages = storedMessages()
    const first = await b.replay.place({ sessionID: "session", messages: [...messages] })
    const second = await b.replay.place({ sessionID: "session", messages: [...messages] })
    expect(first).not.toBeNull()
    expect(second).not.toBeNull()
    expect(b.rows.get(replayKey("session"))).toBe(JSON.stringify(record))
    expect(record?.hash).toBe(sha256(record?.replay ?? ""))
    expect(b.events.filter((line) => line.event === "replay-placed").map((line) => line.data.hash)).toEqual([
      record?.hash,
      record?.hash,
    ])
  })

  test("after a compaction the kept stretch and the continuation come before the opening and the whole replay", async () => {
    const b = bench()
    const record = await b.replay.buildNext("session", "portable-runtime")
    expect(record?.start).toBe("compaction")
    const replay = JSON.parse(record?.replay ?? "[]") as Array<{ role: string; content: Array<{ text?: string }> }>
    const line = continuation()
    const stretch = [
      { role: "user", content: [{ type: "text", text: "<record-order>the handoff</record-order>" }] },
      { role: "assistant", content: [{ type: "text", text: "handoff written" }] },
      { role: "user", content: [{ type: "text", text: line }] },
    ]
    const placed = await b.replay.place({ sessionID: "session", messages: [...stretch] })
    expect(placed).not.toBeNull()
    const messages = placed?.messages as Array<{ role: string; content: Array<{ text?: string }> }>
    expect(messages.slice(0, stretch.length).map((message) => message.content[0]?.text)).toEqual([
      "<record-order>the handoff</record-order>",
      "handoff written",
      line,
    ])
    expect(messages[stretch.length]?.content[0]?.text).toBe(openingLine(record?.stamped === true))
    expect(messages.length).toBe(replay.length + stretch.length)
  })

  test("a restart places the stored replay with no command and no second stamp", async () => {
    const b = bench()
    const record = await b.replay.buildNext("session", "portable-runtime")
    expect(record).not.toBeNull()
    b.calls.splice(0)
    const calls: string[] = []
    const restarted = makeReplay({
      directory,
      config: config(),
      log: () => {},
      session: {
        unitOf: async () => "portable-runtime",
        map: async () => "existing-same",
        loopFor: async () => new Loop({ line: 190000, handoffSteps: 4, handoffTries: 1 }),
        saveLoop: async () => {},
        watchFor: () => ({ unit: "", anchor: "", bytes: 0, steps: 0 }),
      } as unknown as Session,
      store: {
        async get(key) {
          return b.rows.get(key)
        },
        async set(key, value) {
          b.rows.set(key, value)
        },
      },
      laneParent: () => null,
      now: () => new Date("2026-12-06T00:00:00.000Z"),
      run: async (args) => {
        calls.push("ctx " + args.join(" "))
        return { code: 0, stdout: "", stderr: "" }
      },
      cat: async () => ({ code: 0, stdout: "", stderr: "" }),
      git: async () => ({ code: 0, stdout: "", stderr: "" }),
    })
    const placed = await restarted.place({ sessionID: "session", messages: storedMessages() })
    expect(placed).not.toBeNull()
    expect(calls).toEqual([])
    expect(b.events.filter((line) => line.event === "stamp")).toHaveLength(1)
  })

  test("a lane places nothing before its own load, takes the unit from its parent, and takes no stamp", async () => {
    const b = bench()
    const first = await b.replay.place({ sessionID: "lane", messages: storedMessages().slice(0, 1) })
    expect(first).toBeNull()
    expect(b.calls).toEqual([])
    expect(b.rows.get(replayKey("lane"))).toBeUndefined()
    expect(b.events.some((line) => line.event === "lane-pending")).toBe(true)
    await b.replay.observeLoad(loadedLane())
    expect(b.calls).toEqual([
      "ctx unit load portable-runtime",
      "ctx unit load portable-runtime 2",
      "ctx unit load portable-runtime 3",
      "ctx unit load portable-runtime 4",
      "ctx rhythm current portable-runtime",
      "git status -sb",
    ])
    const record = JSON.parse(b.rows.get(replayKey("lane")) ?? "{}") as ReplayRecord
    expect(record.start).toBe("lane")
    expect(record.unit).toBe("portable-runtime")
    expect(record.stamped).toBe(false)
    expect(record.loadCall).toBe("call_load")
    const placed = await b.replay.place({ sessionID: "lane", messages: storedMessages() })
    expect(placed).not.toBeNull()
    const result = placed?.messages as Array<{ role: string; content: Array<Record<string, unknown>> }>
    expect(result[0]?.role).toBe("user")
    expect(result[0]?.content[0]?.text).toBe("the brief")
    const loadAt = result.findIndex((message) =>
      message.content.some((part) => part.type === "tool-result" && part.id === "call_load"),
    )
    expect(loadAt).toBeGreaterThan(0)
    const commands = result.slice(loadAt + 1).flatMap((message) =>
      message.content
        .filter((part) => part.type === "tool-call")
        .map((part) => (part.input as { command?: string } | undefined)?.command ?? ""),
    )
    expect(commands).not.toContain("ctx unit load portable-runtime")
    expect(commands).toContain("ctx unit load portable-runtime 2")
    expect(commands).toContain("ctx rhythm current portable-runtime")
    expect(commands).not.toContain("ctx unit stamp portable-runtime")
    expect(commands.at(-1)).toBe("git status -sb")
  })

  test("a queued command message follows the placed period as the next user message", async () => {
    const b = bench()
    const record = await b.replay.buildNext("session", "portable-runtime")
    expect(record).not.toBeNull()
    const placed = await b.replay.place({
      sessionID: "session",
      messages: [{ id: "msg_next", role: "user", content: [{ type: "text", text: "continue with X" }] }],
    })
    expect(placed).not.toBeNull()
    const messages = placed?.messages as Array<{ role: string; content: Array<{ text?: string }> }>
    expect(messages[0]?.content[0]?.text).toBe(openingLine(record?.stamped === true))
    expect(messages.at(-1)?.role).toBe("user")
    expect(messages.at(-1)?.content[0]?.text).toBe("continue with X")
  })

  test("a brand new session places nothing before the agent's own load and answers its completed load after it", async () => {
    const b = bench()
    const first = await b.replay.place({ sessionID: "session", messages: storedMessages().slice(0, 1) })
    expect(first).toBeNull()
    expect(b.calls).toEqual([])
    expect(b.rows.get(replayKey("session"))).toBeUndefined()
    await b.replay.observeLoad(loaded())
    expect(b.calls).toEqual([
      "ctx unit load portable-runtime",
      "ctx unit load portable-runtime 2",
      "ctx unit load portable-runtime 3",
      "ctx unit load portable-runtime 4",
      "ctx rhythm current portable-runtime",
      "git status -sb",
      "ctx unit stamp portable-runtime",
    ])
    const record = JSON.parse(b.rows.get(replayKey("session")) ?? "{}") as ReplayRecord
    expect(record.complete).toBe(true)
    expect(record.prefix).toBe(0)
    expect(record.loadCall).toBe("call_load")
    expect(record.hash).toBe(sha256(record.replay))
    expect(record.recordHash).toBe(hashPages(["page one", "page two", "page three"]))
    const stored = storedMessages()
    const placed = await b.replay.place({ sessionID: "session", messages: [...stored] })
    expect(placed).not.toBeNull()
    const messages = placed?.messages as Array<{ role: string; content: Array<Record<string, unknown>> }>
    expect(messages[0]?.content[0]?.text).toBe("the brief")
    const loadAt = messages.findIndex((message) =>
      message.content.some((part) => part.type === "tool-result" && part.id === "call_load"),
    )
    const rhythmAt = messages.findIndex((message) =>
      message.content.some((part) => (part.input as { command?: string } | undefined)?.command === "ctx rhythm current portable-runtime"),
    )
    expect(loadAt).toBeGreaterThan(0)
    expect(rhythmAt).toBeGreaterThan(loadAt)
    expect(messages[loadAt]?.content[0]?.result).toEqual(stored[2]?.content[0]?.result)
    const commands = messages.slice(loadAt + 1).flatMap((message) =>
      message.content
        .filter((part) => part.type === "tool-call")
        .map((part) => (part.input as { command?: string } | undefined)?.command ?? ""),
    )
    const pageOne = commands.filter((command) => command === "ctx unit load portable-runtime")
    expect(pageOne).toHaveLength(0)
    expect(commands).toContain("ctx unit load portable-runtime 2")
    expect(commands.indexOf("ctx rhythm current portable-runtime")).toBeGreaterThan(
      commands.indexOf("ctx unit load portable-runtime 3"),
    )
    expect(commands.at(-1)).toBe("ctx unit stamp portable-runtime")
  })

  test("a unit_bootstrap call is the agent's own page 1 load: the takeover fabricates the rest after it and maps", async () => {
    const b = bench()
    const boot = {
      id: "msg_boot",
      role: "assistant",
      content: [
        {
          type: "tool-call",
          id: "call_boot",
          name: "unit_bootstrap",
          input: { unit: "portable-runtime", objective: "the new work" },
        },
      ],
    }
    const result = {
      id: "msg_boot_result",
      role: "tool",
      content: [
        {
          type: "tool-result",
          id: "call_boot",
          name: "unit_bootstrap",
          result: { type: "text", value: "LOAD INCOMPLETE (page 1 of 3)" },
        },
      ],
    }
    await b.replay.observeLoad({
      sessionID: "session",
      id: "call_boot",
      tool: "unit_bootstrap",
      status: "completed",
      input: { unit: "portable-runtime", objective: "the new work" },
    })
    const record = JSON.parse(b.rows.get(replayKey("session")) ?? "{}") as ReplayRecord
    expect(record.start).toBe("new")
    expect(record.complete).toBe(true)
    expect(record.loadCall).toBe("call_boot")
    expect(record.stamped).toBe(true)
    expect(record.pages).toBe(3)
    expect(record.recordHash).toBe(hashPages(["page one", "page two", "page three"]))
    expect(b.mapped("session")).toBe("portable-runtime")
    const fabricated = JSON.parse(record.replay) as Array<{ content: Array<Record<string, unknown>> }>
    const commands = fabricated.flatMap((message) =>
      message.content
        .filter((part) => part.type === "tool-call")
        .map((part) => (part.input as { command?: string } | undefined)?.command ?? ""),
    )
    expect(commands).toEqual([
      "ctx unit load portable-runtime 2",
      "ctx unit load portable-runtime 3",
      "ctx rhythm current portable-runtime",
      "git status -sb",
      "ctx unit stamp portable-runtime",
    ])
    const placed = await b.replay.place({
      sessionID: "session",
      messages: [
        { id: "msg_user", role: "user", content: [{ type: "text", text: "build the new thing" }] },
        boot,
        result,
      ],
    })
    expect(placed).not.toBeNull()
    const messages = placed?.messages as Array<{ content: Array<Record<string, unknown>> }>
    const resultAt = messages.findIndex((message) =>
      message.content.some((part) => part.type === "tool-result" && part.id === "call_boot"),
    )
    expect(resultAt).toBeGreaterThan(0)
    expect(messages[resultAt]?.content[0]?.result).toEqual(result.content[0]?.result)
    const after = messages.slice(resultAt + 1).flatMap((message) =>
      message.content
        .filter((part) => part.type === "tool-call")
        .map((part) => (part.input as { command?: string } | undefined)?.command ?? ""),
    )
    expect(after[0]).toBe("ctx unit load portable-runtime 2")
    expect(b.events.some((line) => line.event === "load-mapped" && line.data.via === "bootstrap")).toBe(true)
    expect(b.events.some((line) => line.event === "replay-record" && line.data.loadCall === "call_boot")).toBe(true)
  })

  test("a Code Mode unit_bootstrap anchors to the outer execute result and places after the whole tool run", async () => {
    const b = bench()
    await b.replay.observeLoad({
      sessionID: "session",
      id: "call_inner",
      tool: "unit_bootstrap",
      status: "completed",
      codemode: true,
      messageID: "msg_turn",
      input: { unit: "portable-runtime", objective: "the new work" },
    })
    const inner = JSON.parse(b.rows.get(replayKey("session")) ?? "{}") as ReplayRecord
    expect(inner.loadCall).toBe("call_inner")
    await b.replay.observeLoad({
      sessionID: "session",
      id: "call_outer",
      tool: "execute",
      status: "completed",
      messageID: "msg_turn",
      input: { code: "const r = await tools.unit_bootstrap({ unit: \"portable-runtime\" }); return r" },
      result: {
        metadata: {
          toolCalls: [{ tool: "unit_bootstrap", status: "completed", input: { unit: "portable-runtime" } }],
        },
      },
    })
    const record = JSON.parse(b.rows.get(replayKey("session")) ?? "{}") as ReplayRecord
    expect(record.loadCall).toBe("call_outer")
    const moved = b.events.find((line) => line.event === "replay-anchor-moved")
    expect(moved?.data).toMatchObject({
      sessionID: "session",
      unit: "portable-runtime",
      messageID: "msg_turn",
      from: "call_inner",
      to: "call_outer",
    })
    expect(b.events.filter((line) => line.event === "replay-placement-missing")).toHaveLength(0)
    const messages = [
      { id: "msg_user", role: "user", content: [{ type: "text", text: "build the new thing" }] },
      {
        id: "msg_calls",
        role: "assistant",
        content: [
          {
            type: "tool-call",
            id: "call_outer",
            name: "execute",
            input: { code: "const r = await tools.unit_bootstrap({ unit: \"portable-runtime\" }); return r" },
          },
          { type: "tool-call", id: "call_sibling", name: "shell", input: { command: "ctx unit list" } },
        ],
      },
      {
        id: "msg_outer_result",
        role: "tool",
        content: [
          {
            type: "tool-result",
            id: "call_outer",
            name: "execute",
            result: { type: "text", value: "LOAD COMPLETE" },
          },
        ],
      },
      {
        id: "msg_sibling_result",
        role: "tool",
        content: [
          { type: "tool-result", id: "call_sibling", name: "shell", result: { type: "text", value: "unit list" } },
        ],
      },
    ]
    expect(JSON.stringify(messages)).not.toContain("call_inner")
    const placed = await b.replay.place({ sessionID: "session", messages: [...messages] })
    expect(placed).not.toBeNull()
    expect(placed?.at).toBe(4)
    expect(b.events.filter((line) => line.event === "replay-placement-missing")).toHaveLength(0)
    const placedMessages = placed?.messages as Array<{ role: string; content: Array<Record<string, unknown>> }>
    expect(placedMessages.slice(0, 4).map((message) => message.role)).toEqual(["user", "assistant", "tool", "tool"])
    expect(placedMessages[2]?.content[0]?.id).toBe("call_outer")
    expect(placedMessages[3]?.content[0]?.id).toBe("call_sibling")
    const commands = placedMessages.slice(4).flatMap((message) =>
      message.content
        .filter((part) => part.type === "tool-call")
        .map((part) => (part.input as { command?: string } | undefined)?.command ?? ""),
    )
    expect(commands[0]).toBe("ctx unit load portable-runtime 2")
  })

  test("a missing or mismatched outer execute result keeps the inner anchor and still logs placement missing", async () => {
    const b = bench()
    await b.replay.observeLoad({
      sessionID: "session",
      id: "call_inner",
      tool: "unit_bootstrap",
      status: "completed",
      codemode: true,
      messageID: "msg_turn",
      input: { unit: "portable-runtime", objective: "the new work" },
    })
    await b.replay.observeLoad({
      sessionID: "session",
      id: "call_outer",
      tool: "execute",
      status: "completed",
      messageID: "msg_turn",
      input: { code: "const r = await tools.unit_bootstrap({ unit: \"portable-runtime\" }); return r" },
      result: { metadata: {} },
    })
    await b.replay.observeLoad({
      sessionID: "session",
      id: "call_other",
      tool: "execute",
      status: "completed",
      messageID: "msg_turn",
      input: { code: "const r = await tools.unit_bootstrap({ unit: \"other-unit\" }); return r" },
      result: {
        metadata: {
          toolCalls: [{ tool: "unit_bootstrap", status: "completed", input: { unit: "other-unit" } }],
        },
      },
    })
    const record = JSON.parse(b.rows.get(replayKey("session")) ?? "{}") as ReplayRecord
    expect(record.loadCall).toBe("call_inner")
    expect(b.events.some((line) => line.event === "replay-anchor-moved")).toBe(false)
    const messages = [
      { id: "msg_user", role: "user", content: [{ type: "text", text: "build the new thing" }] },
      {
        id: "msg_calls",
        role: "assistant",
        content: [
          {
            type: "tool-call",
            id: "call_outer",
            name: "execute",
            input: { code: "const r = await tools.unit_bootstrap({ unit: \"portable-runtime\" }); return r" },
          },
        ],
      },
      {
        id: "msg_outer_result",
        role: "tool",
        content: [
          {
            type: "tool-result",
            id: "call_outer",
            name: "execute",
            result: { type: "text", value: "LOAD COMPLETE" },
          },
        ],
      },
    ]
    expect(JSON.stringify(messages)).not.toContain("call_inner")
    const placed = await b.replay.place({ sessionID: "session", messages })
    expect(placed).toBeNull()
    const missing = b.events.filter((line) => line.event === "replay-placement-missing")
    expect(missing).toHaveLength(1)
    expect(missing[0]?.data.loadCall).toBe("call_inner")
  })

  test("a switch replaces the old unit's stored period with the new unit's first", async () => {
    const old = {
      version: 1 as const,
      unit: "old-unit",
      period: 4,
      round: 1,
      start: "compaction" as const,
      complete: true,
      prefix: 0,
      replay: "[]",
      bytes: 2,
      hash: "old-hash",
      recordHash: "old-record",
      sealedHash: "old-sealed",
      pages: 1,
      steps: 1,
      builtAt: "2026-12-06T00:00:00.000Z",
      stamped: true,
      loadCall: "",
      anchor: "A7",
    }
    const b = bench({}, { [replayKey("session")]: JSON.stringify(old) })
    await b.replay.observeLoad({
      sessionID: "session",
      id: "call_boot",
      tool: "unit_bootstrap",
      status: "completed",
      input: { unit: "portable-runtime", objective: "the new work", switch: true },
    })
    const record = await b.stored()
    expect(record?.unit).toBe("portable-runtime")
    expect(record?.period).toBe(1)
    expect(record?.loadCall).toBe("call_boot")
    expect(record?.recordHash).toBe(hashPages(["page one", "page two", "page three"]))
    expect(b.mapped("session")).toBe("portable-runtime")
    expect(b.events.some((line) => line.event === "replay-record" && line.data.loadCall === "call_boot")).toBe(true)
  })

  test("later requests place the same completed replay whole after the load result", async () => {
    const b = bench()
    await b.replay.observeLoad(loaded())
    const one = await b.replay.place({ sessionID: "session", messages: storedMessages() })
    const two = await b.replay.place({ sessionID: "session", messages: storedMessages() })
    expect(one).not.toBeNull()
    expect(two).not.toBeNull()
    expect(JSON.stringify(one?.messages)).toBe(JSON.stringify(two?.messages))
    expect(b.events.filter((line) => line.event === "replay-placed")).toHaveLength(2)
  })

  test("a mapped session with no stored replay builds and places the shorter replay in front", async () => {
    const b = bench({}, { "session:session": "portable-runtime" })
    const placed = await b.replay.place({ sessionID: "session", messages: storedMessages() })
    expect(placed).not.toBeNull()
    expect(b.calls).toEqual([
      "ctx unit load portable-runtime",
      "ctx unit load portable-runtime 2",
      "ctx unit load portable-runtime 3",
      "ctx unit load portable-runtime 4",
      "ctx rhythm current portable-runtime",
      "git status -sb",
      "ctx unit stamp portable-runtime",
      "ctx unit load portable-runtime",
      "ctx unit load portable-runtime 2",
      "ctx unit load portable-runtime 3",
      "ctx unit load portable-runtime 4",
    ])
    const record = JSON.parse(b.rows.get(replayKey("session")) ?? "{}") as ReplayRecord
    expect(record.start).toBe("restart")
    expect(record.period).toBe(1)
    expect(placed?.at).toBe(0)
    const messages = placed?.messages as Array<{ role: string; content: Array<{ text?: string }> }>
    expect(messages[0]?.content[0]?.text).toBe(openingLine(record.stamped))
    expect(b.events.some((line) => line.event === "replay-restart" && line.data.unit === "portable-runtime")).toBe(true)
  })

  test("an old prefix row is still placed as it was stored", async () => {
    const legacySteps = [
      { argv: ["ctx", "compose"], command: "ctx compose", code: 0, stdout: "ok\n", stderr: "", text: "ok\n" },
      { argv: ["ctx", "unit", "list"], command: "ctx unit list", code: 0, stdout: "unit\n", stderr: "", text: "unit\n" },
    ]
    const legacyMessages = fabricate(legacySteps, "legacy")
    const legacy: ReplayRecord = {
      version: 1,
      unit: "portable-runtime",
      period: 1,
      start: "new",
      complete: true,
      prefix: legacyMessages.length,
      replay: fabricatedBytes(legacyMessages),
      bytes: Buffer.byteLength(fabricatedBytes(legacyMessages)),
      hash: hashReplay(legacyMessages),
      recordHash: hashPages(["page one"]),
      sealedHash: "",
      pages: 1,
      steps: 3,
      builtAt: "2026-12-06T00:00:00.000Z",
      stamped: true,
      loadCall: "call_load",
      anchor: "",
    }
    const b = bench({}, { [replayKey("session")]: JSON.stringify(legacy) })
    const placed = await b.replay.place({ sessionID: "session", messages: storedMessages() })
    expect(placed).not.toBeNull()
    expect(placed?.at).toBe(1)
    const messages = placed?.messages as Array<{ content: Array<Record<string, unknown>> }>
    expect(messages[0]?.content[0]?.text).toBe("the brief")
    const compose = messages[1]?.content.find((part) => part.type === "tool-call")
    expect((compose?.input as { command?: string } | undefined)?.command).toBe("ctx compose")
    const loadAt = messages.findIndex((message) =>
      (message.content as Array<Record<string, unknown>>).some((part) => part.type === "tool-result"),
    )
    expect(loadAt).toBeGreaterThan(1)
  })

  test("a lane started after the parent wrote has a new record hash equal to its own fetch", async () => {
    const b = bench()
    const parent = await b.replay.buildNext("session", "portable-runtime")
    expect(parent?.recordHash).toBe(hashPages(["page one", "page two", "page three"]))
    b.script.set("unit load portable-runtime", { code: 0, stdout: "page one plus the entry", stderr: "" })
    b.script.set("unit load portable-runtime 2", { code: 0, stdout: "page two plus the entry", stderr: "" })
    b.script.set("unit load portable-runtime 3", { code: 0, stdout: "page three plus the entry", stderr: "" })
    b.script.set("unit load portable-runtime 4", { code: 1, stdout: "", stderr: "done" })
    const first = await b.replay.place({ sessionID: "lane", messages: storedMessages().slice(0, 1) })
    expect(first).toBeNull()
    await b.replay.observeLoad(loadedLane())
    const lane = JSON.parse(b.rows.get(replayKey("lane")) ?? "{}") as ReplayRecord
    expect(lane.recordHash).not.toBe(parent?.recordHash)
    expect(lane.recordHash).toBe(
      hashPages(["page one plus the entry", "page two plus the entry", "page three plus the entry"]),
    )
  })

  test("the meter is fed the replay's own bytes", async () => {
    const b = bench()
    const record = await b.replay.buildNext("session", "portable-runtime")
    expect(record).not.toBeNull()
    const event = b.events.find((line) => line.event === "replay-built")
    expect(event?.data.bytes).toBe(Buffer.byteLength(record?.replay ?? ""))
    expect(record?.bytes).toBe(Buffer.byteLength(record?.replay ?? ""))
    expect(b.built()?.bytes).toBe(record?.bytes ?? -1)
    expect(Buffer.byteLength(b.built()?.replay ?? "")).toBe(event?.data.bytes)
  })

  test("watch-only measures a read-only replay, with no compose and no stamp, and sets the watch bytes", async () => {
    const b = bench({ watchOnly: true })
    const placed = await b.replay.place({ sessionID: "session", messages: storedMessages() })
    expect(placed).toBeNull()
    await b.replay.observeLoad(loaded())
    expect(b.calls).toEqual([
      "ctx unit load portable-runtime",
      "ctx unit load portable-runtime 2",
      "ctx unit load portable-runtime 3",
      "ctx unit load portable-runtime 4",
      "ctx rhythm current portable-runtime",
      "git status -sb",
    ])
    expect(b.calls).not.toContain("ctx compose")
    expect(b.calls).not.toContain("ctx unit stamp portable-runtime")
    const event = b.events.find((line) => line.event === "watch-replay")
    expect(event?.data.bytes).toBeGreaterThan(0)
    expect(event?.data.composeSuppressed).toBe(true)
    expect(event?.data.stampSuppressed).toBe(true)
    expect(b.watch()?.bytes).toBe(event?.data.bytes)
    expect(b.watch()?.unit).toBe("portable-runtime")
  })

  test("the record hash runs the load pages only, hashes them in order, and stores no replay", async () => {
    const b = bench()
    const fetched = await b.replay.recordHash("portable-runtime")
    expect(fetched?.hash).toBe(hashPages(["page one", "page two", "page three"]))
    expect(fetched?.pages).toBe(3)
    expect(b.calls).toEqual([
      "ctx unit load portable-runtime",
      "ctx unit load portable-runtime 2",
      "ctx unit load portable-runtime 3",
      "ctx unit load portable-runtime 4",
    ])
    expect(b.rows.get(replayKey("session"))).toBeUndefined()
  })

  test("a failed first page makes the record hash null", async () => {
    const b = bench()
    b.script.set("unit load portable-runtime", { code: 1, stdout: "", stderr: "no record\n" })
    expect(await b.replay.recordHash("portable-runtime")).toBeNull()
    expect(b.events.some((line) => line.event === "record-hash-refused" && line.data.code === 1)).toBe(true)
    expect(b.calls).toEqual(["ctx unit load portable-runtime"])
  })

  test("a replay that with the reserve reaches the line is refused before placement", async () => {
    const b = bench({}, {}, () => ({ line: 1000, reserve: 500 }))
    const record = await b.replay.buildNext("session", "portable-runtime")
    expect(record).not.toBeNull()
    const placed = await b.replay.place({ sessionID: "session", messages: storedMessages() })
    expect(placed).toBeNull()
    expect(b.refused).toHaveLength(1)
    expect(b.refused[0]?.reason).toBe("too-heavy")
    expect(b.refused[0]?.line).toBe(1000)
    const log = b.events.find((line) => line.event === "too-heavy")
    expect(log?.data.tokens).toBeGreaterThan(0)
    expect(log?.data.bytes).toBe(record?.bytes)
  })

  test("the same replay passes at the proof line with its headroom", async () => {
    const b = bench({}, {}, () => ({ line: 260000, reserve: 49807 }))
    const record = await b.replay.buildNext("session", "portable-runtime")
    expect(record).not.toBeNull()
    const placed = await b.replay.place({ sessionID: "session", messages: storedMessages() })
    expect(placed).not.toBeNull()
    expect(b.refused).toHaveLength(0)
  })

  test("the config refuses a bootCommands entry that does not begin with ctx", async () => {
    const { validateConfig } = await import("../src/config")
    expect(validateConfig({ bootCommands: ["ctx help --all"] }).bootCommands).toEqual(["ctx help --all"])
    expect(() => validateConfig({ bootCommands: ["env ctx help"] })).toThrow("must begin with ctx")
    expect(() => validateConfig({ bootCommands: [42 as unknown as string] })).toThrow("must be a string")
    expect(validateConfig({ handoffOrder: "" }).handoffOrder).toBe("")
    expect(() => validateConfig({ handoffOrder: 42 as unknown as string })).toThrow("handoffOrder must be a string")
    expect(validateConfig({ handoffOrder: "write only" }).handoffOrder).toBe("write only")
  })

  test("the fabricated replay is marked as the plugin's replay, not the agent's own", () => {
    const steps = [
      { argv: ["ctx", "unit", "load", "u"], command: "ctx unit load u", code: 0, stdout: "ok", stderr: "", text: "ok" },
    ]
    const withOpening = fabricate(steps, "marker", OPENING_LINE)
    expect(OPENING_LINE).toContain("not your own")
    expect(withOpening[0]?.content[0]?.text).toBe(OPENING_LINE)
    const call = withOpening[1]?.content[0] as { type?: string; text?: string }
    expect(call?.type).toBe("text")
    expect(call?.text).toBe(CALL_LINE)
    expect((withOpening[1]?.content[1] as { type?: string })?.type).toBe("tool-call")
    const marked = withOpening[2]?.content[0] as { result?: { value?: string } }
    expect(marked?.result?.value?.startsWith(REPLAY_MARKER)).toBe(true)
    const bare = fabricate(steps, "marker-bare")
    const bareCall = bare[0]?.content[0] as { type?: string; text?: string }
    expect(bareCall?.type).toBe("text")
    expect(bareCall?.text?.startsWith(REPLAY_MARKER)).toBe(true)
    const bareResult = bare[1]?.content[0] as { result?: { value?: string } }
    expect(bareResult?.result?.value?.startsWith(REPLAY_MARKER)).toBe(true)
  })

  test("the stamped replay's opening says the load pages are pre-stamp and the unstamped does not", () => {
    expect(openingLine(true)).toBe(OPENING_LINE + " " + PRE_STAMP_LINE)
    expect(openingLine(false)).toBe(OPENING_LINE)
    expect(PRE_STAMP_LINE).toContain("captured before this period's stamp")
    expect(PRE_STAMP_LINE).toContain("the record already includes it")
  })

  test("a compaction build keeps the prior period active while keepActive is true, then promotes after compaction", async () => {
    const b = bench()
    await b.replay.observeLoad(loaded())
    const first = JSON.parse(b.rows.get(replayKey("session")) ?? "{}") as ReplayRecord
    expect(first.period).toBe(1)
    expect(first.start).toBe("new")

    const sealed = await b.replay.buildNext("session", "portable-runtime", 1)
    expect(sealed?.period).toBe(2)
    expect(sealed?.start).toBe("compaction")
    expect((await b.replay.stored("session"))?.period).toBe(2)

    const preCompaction = await b.replay.place({ sessionID: "session", messages: storedMessages() }, { keepActive: true })
    expect(preCompaction?.at).toBe(3)
    const preEvent = [...b.events].reverse().find((line) => line.event === "replay-placed")
    expect(preEvent?.data.period).toBe(1)
    expect(preEvent?.data.hash).toBe(first.hash)

    const postCompaction = await b.replay.place({ sessionID: "session", messages: storedMessages() })
    expect(postCompaction?.at).toBe(0)
    const postEvent = [...b.events].reverse().find((line) => line.event === "replay-placed")
    expect(postEvent?.data.period).toBe(2)
    expect(postEvent?.data.hash).toBe(sealed?.hash)
  })
})
