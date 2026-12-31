import { afterAll, describe, expect, mock, test } from "bun:test"
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { HELD_BOOT_LOAD, HELD_BOOT_SETUP, HELD_BOOT_STAMP, HELD_HANDOFF, HELD_LOADER } from "../src/hold"

mock.module("@opencode/plugin", () => ({
  Plugin: { define: (definition: unknown) => definition },
}))

interface SetupModule {
  setupPlugin: (ctx: unknown, overrides?: Record<string, unknown>) => Promise<() => void>
}

const loaded = (await import("../src/index")) as unknown as SetupModule

const root = join(process.cwd(), ".contexture/tmp/build-the-plugin-on-the-new-record/setup-test")
const directory = join(root, "workspace")
const logPath = join(directory, ".contexture/tmp/opencode-plugin/plugin.log")

afterAll(() => {
  rmSync(root, { recursive: true, force: true })
})

const layer = () =>
  "@laws\n  a law line\n\n@boot\n" +
  HELD_BOOT_SETUP.text +
  "  2. boot is unconditional at a fresh context\n" +
  HELD_BOOT_LOAD.text +
  "  6. read the rhythm in force with ctx rhythm current\n" +
  HELD_BOOT_STAMP.text +
  "  9. continue in the confirmed rhythm or the design loop\n" +
  "  10. new work with unit_bootstrap\n\n@handoff\n" +
  HELD_HANDOFF.text +
  "  a module's handoff line\n\n@close\n  a close line\n\n@refresh\n  a refresh line\n"

interface Sent {
  sessionID: string
  text: string
  metadata?: Record<string, unknown>
}

const prepare = (): void => {
  rmSync(root, { recursive: true, force: true })
  mkdirSync(join(directory, "harness-plugins/opencode"), { recursive: true })
  writeFileSync(join(directory, "AGENTS.md"), "# contexture v0.97.0: the base loader\n" + HELD_LOADER.text)
  writeFileSync(join(directory, "AGENTS.generated.md"), layer())
  writeFileSync(
    join(directory, "harness-plugins/opencode/config.json"),
    JSON.stringify({ linePercent: 50, bootCommands: [] }),
  )
}

const readLog = (): Array<Record<string, unknown>> =>
  readFileSync(logPath, "utf8")
    .trim()
    .split("\n")
    .filter((line) => line !== "")
    .map((line) => JSON.parse(line) as Record<string, unknown>)

const recorder = (seedRows: Record<string, string> = {}) => {
  const rows = new Map<string, string>(Object.entries(seedRows))
  const handlers = new Map<string, (event: Record<string, unknown>) => Promise<void>>()
  const toolHooks = new Map<string, (event: Record<string, unknown>) => Promise<void>>()
  const sent: Sent[] = []
  const calls: string[][] = []
  const rec = {
    rows,
    handlers,
    toolHooks,
    sent,
    calls,
    tools: [] as unknown[],
    commands: [] as unknown[],
  }
  const script = new Map<string, { code: number; stdout: string; stderr: string }>([
    ["unit load portable-runtime", { code: 0, stdout: "page one", stderr: "" }],
    ["unit load portable-runtime 2", { code: 1, stdout: "", stderr: "no more pages" }],
    ["rhythm current portable-runtime", { code: 0, stdout: "rhythm in force\n", stderr: "" }],
  ])
  const ctx = {
    location: { directory },
    storage: {
      get: async (key: string) => rows.get(key),
      set: async (key: string, value: string) => {
        rows.set(key, value)
      },
    },
    model: {
      list: async () => ({
        data: [{ providerID: "deepseek", id: "deepseek-flash", limit: { context: 1000000 } }],
      }),
    },
    session: {
      synthetic: async (input: Sent) => {
        sent.push(input)
        return { id: "msg_sent_" + sent.length }
      },
      context: async () => [],
      compact: async () => {},
      hook: async (name: string, handler: (event: Record<string, unknown>) => Promise<void>) => {
        handlers.set(name, handler)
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
        toolHooks.set(name, handler)
        return undefined
      },
    },
    event: {
      subscribe: () => (async function* () {})(),
    },
  }
  const overrides = {
    run: async (args: string[]) => {
      calls.push(args)
      const key = args.join(" ")
      if (args[0] === "unit" && args[1] === "help") return { code: 0, stdout: "unit help usage\n", stderr: "" }
      if (args[0] === "config") return { code: 0, stdout: "config: ok\n", stderr: "" }
      if (args[0] === "help") return { code: 0, stdout: "help table\n", stderr: "" }
      if (args[0] === "compose") return { code: 0, stdout: "composed\n", stderr: "" }
      return script.get(key) ?? { code: 0, stdout: key + "\n", stderr: "" }
    },
    cat: async (args: string[]) => {
      try {
        return { code: 0, stdout: readFileSync(join(directory, args[0]), "utf8"), stderr: "" }
      } catch {
        return { code: 1, stdout: "", stderr: "missing\n" }
      }
    },
    git: async (args: string[]) => {
      calls.push(["git", ...args])
      if (args.join(" ") === "status -sb") return { code: 0, stdout: "## main\n", stderr: "" }
      return { code: 0, stdout: "", stderr: "" }
    },
  }
  return { rec, ctx, overrides }
}

describe("the setup on a format 2 workspace", () => {
  test("places the block with both optional overlays absent and sends no inert line", async () => {
    prepare()
    const { rec, ctx, overrides } = recorder()
    const dispose = await loaded.setupPlugin(ctx, overrides)
    const event = {
      sessionID: "session-fresh",
      model: { providerID: "deepseek", id: "deepseek-flash" },
      system: [{ type: "text", text: "the base prompt" }],
      messages: [{ id: "msg_user", role: "user", content: [{ type: "text", text: "hello" }] }],
      options: {},
    }
    await rec.handlers.get("context")?.(event)
    expect(rec.sent).toEqual([])
    const block = (event.system as Array<{ text?: string; metadata?: Record<string, unknown> }>).find(
      (part) => part.metadata?.contexture !== undefined,
    )
    expect(block?.text).toBeDefined()
    expect(block?.text).toContain("[AGENTS.generated.md (the law layer)]")
    expect(block?.text).not.toContain("[AGENTS.workspace.md (the shared overlay)]")
    expect(block?.text).not.toContain("[AGENTS.local.md (the local amendment)]")
    expect(block?.text).toContain("[ctx unit help --usage")
    const setup = readLog().find((line) => line.event === "setup")
    expect(setup?.recordFormat).toBe(2)
    expect(setup).not.toHaveProperty("stamp")
    expect(rec.calls.some((args) => args.includes("stamp"))).toBe(false)
    dispose()
  })
})

describe("the onBuilt compaction guard", () => {
  test("a compaction build keeps the block cache and another build invalidates it", async () => {
    prepare()
    const { rec, ctx, overrides } = recorder({ "session:session": "portable-runtime" })
    const dispose = await loaded.setupPlugin(ctx, overrides)
    const context = {
      sessionID: "session",
      model: { providerID: "deepseek", id: "deepseek-flash" },
      system: [],
      messages: [{ id: "msg_user", role: "user", content: [{ type: "text", text: "work" }] }],
      options: {},
    }
    await rec.handlers.get("context")?.(context)
    const afterContext = readLog().filter((line) => line.event === "block-invalidated").length
    expect(afterContext).toBeGreaterThan(0)
    const builtRestart = readLog().find((line) => line.event === "replay-built" && line.start === "restart")
    expect(builtRestart).toBeDefined()

    await rec.handlers.get("compaction")?.({ sessionID: "session", system: [], messages: [] })
    const log = readLog()
    const builtCompaction = log.find((line) => line.event === "replay-built" && line.start === "compaction")
    expect(builtCompaction).toBeDefined()
    expect(builtCompaction?.period).toBe(2)
    const invalidations = log.filter((line) => line.event === "block-invalidated").length
    expect(invalidations).toBe(afterContext)
    expect(log.some((line) => line.event === "no-order-seal-failed")).toBe(false)
    expect(rec.calls.some((args) => args.includes("stamp"))).toBe(false)
    dispose()
  })
})
