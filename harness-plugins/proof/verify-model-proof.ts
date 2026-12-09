/**
 * The model proof's verifier: the two arms' recomputed counts and the new
 * session's steps, read from the item folders the runs left. It does not trust
 * a lane's running tally; every number it checks comes from the recompute JSON
 * that recompute-arm.ts writes from the export and the plugin log.
 *
 *   bun harness-plugins/proof/verify-model-proof.ts <arm-one item dir> <arm-two item dir> <new-session item dir>
 */
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { basename, dirname, join, resolve } from "node:path"

const args = process.argv.slice(2)
if (args.length < 3) {
  console.error("usage: bun harness-plugins/proof/verify-model-proof.ts <arm-one item dir> <arm-two item dir> <new-session item dir>")
  process.exit(2)
}
const [oneDir, twoDir, newDir] = args.map((value) => resolve(value))
const checks: Array<[string, boolean, string]> = []
const check = (name: string, ok: boolean, detail: string) => checks.push([name, ok, detail])
const text = (path: string) => (existsSync(path) ? readFileSync(path, "utf8") : "")
const json = (path: string): unknown => {
  const raw = text(path)
  if (raw === "") return null
  try {
    return JSON.parse(raw)
  } catch {
    return null
  }
}

interface Recompute {
  unit: string
  sessionID: string
  line: number
  native: number
  reserve: number
  messages: number
  userMessages: number
  messagesSent: number
  prompt: { bytes: number; sha256: string }
  compactions: {
    messages: number
    pluginHooks: number
    nativeHooks: number
    orders: number
    handoffsAccepted: number
    continuations: number
    periods: number
    stamps: number
  }
  builds: Array<{ period: number; start: string; tokens: number; prefix: number | null; recordHash: string }>
  bootsAfterCompaction: number
  boots: Array<{ afterCompaction: number; command: string; kind: string; reasoning: string; reasoningSource: string }>
  nonBootReplaySteps: Array<{ afterCompaction: number; command: string; kind: string }>
  lawReads: number
  recordDigest: string
  failed: number
}

const outDir = process.env.RECOMPUTE_OUT ?? join(dirname(oneDir), "recompute")
const recomputePath = (dir: string) => join(outDir, basename(dir) + ".json")
const one = json(recomputePath(oneDir)) as Recompute | null
const two = json(recomputePath(twoDir)) as Recompute | null

check("arm one's recompute exists", one !== null, recomputePath(oneDir))
check("arm two's recompute exists", two !== null, recomputePath(twoDir))

if (one !== null && two !== null) {
  check("arm one's recompute is clean", one.failed === 0, String(one.failed))
  check("arm two's recompute is clean", two.failed === 0, String(two.failed))
  check("both arms used the same unit", one.unit === two.unit && one.unit !== "", `${one.unit} / ${two.unit}`)
  check("both arms used the same prompt bytes", one.prompt.sha256 === two.prompt.sha256 && one.prompt.bytes === two.prompt.bytes, `${one.prompt.sha256.slice(0, 12)} / ${two.prompt.sha256.slice(0, 12)}`)
  check("both arms used the same line and native line", one.line === two.line && one.native === two.native, `${one.line}/${one.native} vs ${two.line}/${two.native}`)
  check("both arms ran on the same seed record", one.recordDigest !== "" && one.recordDigest === two.recordDigest, `${one.recordDigest} / ${two.recordDigest}`)
  check("both arms read the same seed load pages", (one.builds[0]?.recordHash ?? "") !== "" && one.builds[0]?.recordHash === two.builds[0]?.recordHash, `${one.builds[0]?.recordHash?.slice(0, 12)} / ${two.builds[0]?.recordHash?.slice(0, 12)}`)
  check("arm one reached thirty plugin compactions", one.compactions.pluginHooks >= 30, String(one.compactions.pluginHooks))
  check("arm two reached thirty plugin compactions", two.compactions.pluginHooks >= 30, String(two.compactions.pluginHooks))
  check("arm one shows the boot event is visible", one.bootsAfterCompaction > 0, String(one.bootsAfterCompaction))
  check("arm two shows no boot run by the agent after a compaction", two.bootsAfterCompaction === 0, String(two.bootsAfterCompaction))
  check("arm two read no law file after a compaction", two.lawReads === 0, String(two.lawReads))
  check("arm two ran no replay suffix step of its own", two.nonBootReplaySteps.length === 0, String(two.nonBootReplaySteps.length))
  check("every arm one boot carries the model's reasoning", one.boots.every((boot) => boot.reasoning !== ""), one.boots.map((boot) => boot.reasoningSource).join(","))
  check("arm one's first period carries the fabricated prefix", (one.builds[0]?.prefix ?? 0) > 0, String(one.builds[0]?.prefix))
  check("arm two's first period is the cut replay with prefix 0", (two.builds[0]?.prefix ?? -1) === 0, String(two.builds[0]?.prefix))
  check(
    "arm one's first replay is heavier than arm two's",
    (one.builds[0]?.tokens ?? 0) > (two.builds[0]?.tokens ?? 0),
    `${one.builds[0]?.tokens} / ${two.builds[0]?.tokens}`,
  )
  check("every arm one period clears the line with the reserve", one.builds.every((build) => build.tokens + one.reserve < one.line), one.builds.map((build) => `${build.period}:${build.tokens}`).join(","))
  check("every arm two period clears the line with the reserve", two.builds.every((build) => build.tokens + two.reserve < two.line), two.builds.map((build) => `${build.period}:${build.tokens}`).join(","))
}

// The new session's steps, read from its own export and log.
const newSession = json(join(newDir, "session.json")) as { info?: { id?: string }; messages?: Array<{ type?: string; text?: string; content?: Array<{ type?: string; text?: string; name?: string; state?: { input?: Record<string, unknown> } }> }> } | null
const newLog = text(join(newDir, "plugin.log"))
  .trim()
  .split("\n")
  .filter((line) => line !== "")
  .map((line) => JSON.parse(line) as Record<string, unknown>)
const newEvents = (name: string) => newLog.filter((entry) => entry.event === name)
const userTexts = (newSession?.messages ?? []).filter((message) => message.type === "user").map((message) => message.text ?? "")
const toolCommands = (newSession?.messages ?? []).flatMap((message) =>
  (message.content ?? []).filter((part) => part.type === "tool").map((part) => String(part.state?.input?.command ?? "")),
)
const firstPrompt = text(join(newDir, "prompt.txt"))
const unit = one?.unit ?? ""
check("the new session's first message gives the work", /reading pass/.test(firstPrompt), firstPrompt.slice(0, 80))
check("the new session's first message names no unit", unit !== "" && !firstPrompt.includes(unit), firstPrompt.includes(unit) ? unit : "absent")
check("the new session's first message says nothing about booting", !/boot/i.test(firstPrompt), firstPrompt.match(/boot/i)?.[0] ?? "absent")
check("the new session asked for the unit with a real call", toolCommands.some((command) => /ctx unit list/.test(command)), toolCommands.slice(0, 3).join(" | "))
check("the new session loaded the unit once", toolCommands.filter((command) => new RegExp(`ctx unit load ${unit}( |$)`).test(command)).length === 1, toolCommands.filter((command) => /ctx unit load/.test(command)).join(" | "))
check("the yes message names the load", userTexts.some((value) => /^yes, load /.test(value)), userTexts.slice(-2).join(" | "))
check("the plugin mapped the session at the load", newEvents("load-mapped").length === 1, String(newEvents("load-mapped").length))
check("the plugin placed the whole record at the load", newEvents("replay-placed").length > 0 && newEvents("replay-built").some((entry) => Number(entry.period) === 1 && Number(entry.pages) >= 2), String(newEvents("replay-built").length))
const sessionID = String(newSession?.info?.id ?? "")
check("the new session has one session id", sessionID !== "" && sessionID === String(newEvents("load-mapped")[0]?.sessionID ?? ""), sessionID)

// The walls and the clean stop.
const oneWalls = text(join(oneDir, "walls-inside.txt"))
const twoWalls = text(join(twoDir, "walls-inside.txt"))
for (const [name, dir] of [["arm one", oneDir], ["arm two", twoDir], ["new session", newDir]] as const) {
  check(`${name} left no container`, text(join(dir, "containers-after.txt")).trim() === "", text(join(dir, "containers-after.txt")).trim())
  check(`${name} left no run process`, text(join(dir, "processes-after.txt")).trim() === "", text(join(dir, "processes-after.txt")).trim())
}
check("arm one read the five capped places", /\/sandbox\/ws/.test(oneWalls) && /\/out/.test(oneWalls), oneWalls.split("\n")[0] ?? "")
check("arm two read the five capped places", /\/sandbox\/ws/.test(twoWalls) && /\/out/.test(twoWalls), twoWalls.split("\n")[0] ?? "")
check("arm one's guard log was empty at the start", /guard-log-bytes[\s\S]*?(0 \/out\/guard\.log|guard\.log absent)/.test(oneWalls), "guard log")
check("arm two's guard log was empty at the start", /guard-log-bytes[\s\S]*?(0 \/out\/guard\.log|guard\.log absent)/.test(twoWalls), "guard log")

const failed = checks.filter(([, ok]) => !ok)
const report = {
  unit,
  one: one
    ? {
        sessionID: one.sessionID,
        dir: oneDir,
        compactions: one.compactions,
        boots: one.bootsAfterCompaction,
        builds: one.builds.map((build) => ({ period: build.period, start: build.start, tokens: build.tokens, prefix: build.prefix })),
        bootsList: one.boots.map((boot) => ({ after: boot.afterCompaction, kind: boot.kind, command: boot.command.slice(0, 160), reasoning: boot.reasoning, source: boot.reasoningSource })),
      }
    : null,
  two: two
    ? {
        sessionID: two.sessionID,
        dir: twoDir,
        compactions: two.compactions,
        boots: two.bootsAfterCompaction,
        lawReads: two.lawReads,
        builds: two.builds.map((build) => ({ period: build.period, start: build.start, tokens: build.tokens, prefix: build.prefix })),
        nonBootReplaySteps: two.nonBootReplaySteps,
      }
    : null,
  newSession: {
    sessionID,
    firstPromptBytes: Buffer.byteLength(firstPrompt),
    userMessages: userTexts.length,
    toolCommands: toolCommands.slice(0, 12),
    loadMapped: newEvents("load-mapped").length,
    replayPlaced: newEvents("replay-placed").length,
    replayBuilt: newEvents("replay-built").map((entry) => ({ period: entry.period, bytes: entry.bytes, pages: entry.pages })),
  },
  checks: checks.length,
  failed: failed.length,
  failures: failed.map(([name, , detail]) => ({ name, detail })),
}
writeFileSync(join(outDir, "verify-model-proof.json"), JSON.stringify(report, null, 2) + "\n")
for (const [name, ok, detail] of checks) console.log((ok ? "ok   " : "FAIL ") + name + " :: " + detail)
console.log(`${checks.length} checks, ${failed.length} failed`)
console.log(`verify written to ${join(outDir, "verify-model-proof.json")}`)
if (failed.length > 0) process.exit(1)
