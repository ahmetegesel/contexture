import { afterAll, describe, expect, mock, test } from "bun:test"
import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { Loop } from "../../core/src/phase"
import { defaults, type Config } from "../src/config"
import { makeReplay } from "../src/replay"
import type { Session } from "../src/state"

mock.module("@opencode/plugin", () => ({
  Plugin: { define: (definition: unknown) => definition },
}))

const root = join(process.cwd(), ".contexture/tmp/build-the-plugin-on-the-new-record/no-stamp-test")
const directory = join(root, "workspace")

afterAll(() => {
  rmSync(root, { recursive: true, force: true })
})

const sourceFiles = (dir: string): string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name)
    if (entry.isDirectory()) return sourceFiles(path)
    return entry.name.endsWith(".ts") || entry.name.endsWith(".tsx") ? [path] : []
  })

const bench = (config: Partial<Config> = {}) => {
  mkdirSync(directory, { recursive: true })
  const calls: string[][] = []
  const rows = new Map<string, string>()
  const script = new Map<string, { code: number; stdout: string; stderr: string }>([
    ["unit load portable-runtime", { code: 0, stdout: "page one", stderr: "" }],
    ["unit load portable-runtime 2", { code: 1, stdout: "", stderr: "no more pages" }],
    ["rhythm current portable-runtime", { code: 0, stdout: "rhythm in force\n", stderr: "" }],
    ["git status -sb", { code: 0, stdout: "## main\n", stderr: "" }],
  ])
  const store = {
    async get(key: string) {
      return rows.get(key)
    },
    async set(key: string, value: string) {
      rows.set(key, value)
    },
  }
  const session = {
    unitOf: async () => "portable-runtime",
    map: async () => "stored",
    loopFor: async () => new Loop({ line: 1000, handoffSteps: 4, handoffTries: 1 }),
    saveLoop: async () => {},
    watchFor: () => ({ unit: "", bytes: 0, steps: 0 }),
    held: () => null,
  } as unknown as Session
  const replay = makeReplay({
    directory,
    config: { ...defaults, ...config },
    log: () => {},
    session,
    store,
    laneParent: () => null,
    run: async (args) => {
      calls.push(args)
      const key = args.join(" ")
      return script.get(key) ?? { code: 0, stdout: key + "\n", stderr: "" }
    },
    cat: async () => ({ code: 0, stdout: "", stderr: "" }),
    git: async (args) => {
      const key = "git " + args.join(" ")
      calls.push(["git", ...args])
      return script.get(key) ?? { code: 0, stdout: "", stderr: "" }
    },
  })
  return { replay, calls, rows }
}

const hasStamp = (calls: string[][]) => calls.some((args) => args.includes("stamp"))

describe("no code path runs ctx unit stamp", () => {
  test("the plugin source names no ctx unit stamp command", () => {
    const files = [
      ...sourceFiles(join(import.meta.dir, "../src")),
      ...sourceFiles(join(import.meta.dir, "../../core/src")),
    ]
    expect(files.length).toBeGreaterThan(10)
    for (const file of files) {
      const code = readFileSync(file, "utf8")
      expect(code, file).not.toMatch(/ctx unit stamp/)
      expect(code, file).not.toMatch(/["']unit["']\s*,\s*["']stamp["']/)
    }
  })

  test("buildNext and the agent's own load run no stamp command and write nothing to the record", async () => {
    const b = bench()
    const built = await b.replay.buildNext("session", "portable-runtime")
    expect(built).not.toBeNull()
    expect(hasStamp(b.calls)).toBe(false)
    expect(b.calls).toEqual([
      ["unit", "load", "portable-runtime"],
      ["unit", "load", "portable-runtime", "2"],
      ["rhythm", "current", "portable-runtime"],
      ["git", "status", "-sb"],
    ])
    const callsBefore = b.calls.length
    const other = bench()
    await other.replay.observeLoad({
      sessionID: "session",
      id: "call_load",
      tool: "shell",
      status: "completed",
      input: { command: "ctx run ctx unit load portable-runtime" },
      result: { metadata: { exit: 0 } },
    })
    expect(other.calls.length).toBeGreaterThan(0)
    expect(hasStamp(other.calls)).toBe(false)
    for (const args of other.calls) {
      expect(["load", "current", "status"]).toContain(args[1])
    }
    expect(other.rows.get("replay:session")).toContain('"version":2')
    expect(b.calls.length).toBe(callsBefore)
  })

  test("the configuration has no stamp key", () => {
    expect(defaults).not.toHaveProperty("stamp")
    expect(Object.keys(defaults)).not.toContain("stamp")
  })
})
