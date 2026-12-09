/**
 * Run two and the environment: a compaction requested from outside the loop
 * while it waits, its new period built and stamped before it, the next request
 * placing that period's replay, and the model loading no record page after it.
 * Usage:
 *
 *   bun harness-plugins/proof/verify-task6.ts <run-two item dir> [<run-one item dir>]
 */
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { basename, dirname, join, resolve } from "node:path"
import * as lines from "../core/src/lines"

const dir = resolve(process.argv[2] ?? "")
const one = process.argv[3] ?? ""
if (dir === "" || !existsSync(join(dir, "plugin.log"))) {
  console.error("usage: bun harness-plugins/proof/verify-task6.ts <run-two item dir> [<run-one item dir>]")
  process.exit(2)
}
const read = (base: string, name: string) => (existsSync(join(base, name)) ? readFileSync(join(base, name), "utf8") : "")
const json = (base: string, name: string): unknown => {
  const raw = read(base, name)
  if (raw === "") return null
  try {
    return JSON.parse(raw)
  } catch {
    return null
  }
}
const text = (name: string) => read(dir, name)
const log = text("plugin.log")
  .trim()
  .split("\n")
  .filter((line) => line !== "")
  .map((line) => JSON.parse(line) as Record<string, unknown>)
const config = (json(dir, "config.json") ?? {}) as Record<string, unknown>
const unit = String(config.unit ?? "portable-runtime")
const events = (name: string) => log.filter((line) => line.event === name)
const number = (value: unknown) => Number(value ?? 0)
const seconds = (value: unknown) => Date.parse(String(value ?? ""))
const checks: Array<[string, boolean, string]> = []
const check = (name: string, ok: boolean, detail: string) => checks.push([name, ok, detail])

interface Message {
  id?: string
  type?: string
  text?: string
  content?: Array<{ type?: string; text?: string } | { name?: string; state?: { input?: Record<string, unknown> } }>
  summary?: string
  reason?: string
  metadata?: Record<string, unknown>
  model?: { id?: string; providerID?: string }
}
interface Session {
  messages?: Message[]
}
const session = (json(dir, "session.json") ?? {}) as Session
const messages = session.messages ?? []
const commands = messages.flatMap((message) =>
  (message.content ?? [])
    .filter((part) => (part as { type?: string }).type === "tool")
    .map((part) => String((part as { state?: { input?: Record<string, unknown> } }).state?.input?.command ?? "")),
)
const bootOf = (command: string): string => {
  if (/\bctx\s+unit\s+load\b/.test(command)) return "record page"
  if (/\bctx\s+compose\b/.test(command)) return "compose"
  if (/\bctx\s+unit\s+list\b/.test(command)) return "unit list"
  if (/\bctx\s+rhythm\b/.test(command)) return "rhythm"
  if (/\bctx\s+config\s+load\b/.test(command)) return "config load"
  if (/\bctx\s+help\b/.test(command)) return "help"
  if (/\bctx\s+docs\s+query\b/.test(command)) return "docs query"
  if (/cat\s+\S*AGENTS\.(generated|workspace|local)\.md/.test(command)) return "law file"
  return ""
}

// --- the loop was waiting, with no order before the compaction ------------
const idle = events("idle").filter((line) => line.sessionID === read(dir, "session-id.txt").trim())
const phaseBefore = String(idle[idle.length - 1]?.phase ?? "")
check("the loop was waiting before the outside compaction", phaseBefore === "waiting", phaseBefore || "missing")
check("no order was served before the outside compaction", events("order-injected").length === 0, String(events("order-injected").length))
const hook = events("compaction-hook")[0]
check("the hook is the no-order compaction", hook?.kind === "no-order", String(hook?.kind))
check("the hook supplies no result and seals a period", hook?.supplied === false && hook?.sealed === true && hook?.noModelCall === false, `${String(hook?.supplied)}/${String(hook?.sealed)}/${String(hook?.noModelCall)}`)
check("the hook phase was waiting", hook?.phase === "waiting", String(hook?.phase))
check("no plugin compaction request stands behind it", events("compaction-requested").length === 0, String(events("compaction-requested").length))

// --- the new period was built and stamped before the compaction -----------
const builds = events("replay-built").sort((a, b) => number(a.period) - number(b.period))
check("two periods: the new session and the one after the outside compaction", builds.length === 2, builds.map((build) => number(build.period)).join(","))
const period2 = builds.find((build) => number(build.period) === 2)
check("period 2 starts at a compaction", period2?.start === "compaction", String(period2?.start))
check("period 2 is stamped", period2?.stamped === true, String(period2?.stamped))
check("period 2 was built before the compaction hook", period2 !== undefined && seconds(period2.time) <= seconds(hook?.time), `${String(period2?.time)} <= ${String(hook?.time)}`)
const seal = events("seal").find((line) => line.via === "no-order-compaction")
check("the seal is the no-order one", seal !== undefined, String(events("seal").length))
check("one stamp for period 2", events("stamp").filter((line) => number(line.period) === 2).length === 1, String(events("stamp").filter((line) => number(line.period) === 2).length))

// --- the compaction is OpenCode's, with its own summary and a model call --
const ends = events("compaction-ended")
check("the compaction ended as a no-order one", ends.length === 1 && ends[0].kind === "no-order" && ends[0].continued === false, `${String(ends[0]?.kind)}/${String(ends[0]?.continued)}`)
check("the compaction is manual", ends[0]?.reason === "manual", String(ends[0]?.reason))
check("the compaction used model tokens and cost", Number((ends[0]?.tokens as { input?: number })?.input ?? 0) > 0 && Number((ends[0]?.tokens as { output?: number })?.output ?? 0) > 0, JSON.stringify(ends[0]?.tokens ?? {}))
const compactions = messages.filter((message) => message.type === "compaction")
check("one compaction message", compactions.length === 1, String(compactions.length))
const summary = String(compactions[0]?.summary ?? "")
check("the summary is OpenCode's, not the fixed one", summary.length > lines.summary(unit, 0).length && summary !== lines.summary(unit, 0), `${summary.length} bytes`)
check("the summary carries no keepID", (compactions[0]?.metadata?.keepID ?? undefined) === undefined, String(compactions[0]?.metadata?.keepID))
check("the summary is the model's", compactions[0]?.reason === "manual" && compactions[0]?.model?.id === "deepseek-v4.1-flash" && compactions[0]?.model?.providerID === "opencode-go", `${String(compactions[0]?.model?.providerID)}/${String(compactions[0]?.model?.id)}`)
check("no continuation followed the outside compaction", events("continuation").length === 0, String(events("continuation").length))

// --- the next request places the new period's replay ----------------------
const placed = events("replay-placed").filter((line) => seconds(line.time) > seconds(ends[0]?.time))
const next = placed[0]
check("the next request places period 2 at the boot", next !== undefined && number(next.period) === 2 && next.start === "compaction" && number(next.at) === 0, next ? `${number(next.period)}/${String(next.start)}/${number(next.at)}` : "missing")
check("the placed hash is the period 2 build", next !== undefined && next.hash === period2?.hash, String(next?.hash ?? "").slice(0, 8))

// --- the model loads no record page after it ------------------------------
const compactionIndex = messages.findIndex((message) => message.type === "compaction")
const after = commands.slice(
  messages
    .slice(0, compactionIndex)
    .reduce((sum, message) => sum + (message.content ?? []).filter((part) => (part as { type?: string }).type === "tool").length, 0),
)
const boots = after.map((command) => ({ command, kind: bootOf(command) })).filter((item) => item.kind !== "")
check("the model runs no record page or law load after the compaction", boots.length === 0, boots.map((item) => `${item.kind}: ${item.command.slice(0, 60)}`).join(" | "))
check("the model runs no tool call at all after the compaction", after.length === 0, `${after.length} tool calls`)

// --- the answer came from the replay --------------------------------------
const answers = messages
  .filter((message) => message.type === "assistant")
  .flatMap((message) => (message.content ?? []).filter((part) => (part as { type?: string }).type === "text").map((part) => String((part as { text?: string }).text ?? "")))
  .join("\n")
check("the answer is the resumed line", /RESUMED\s+A\d+/.test(answers), answers.slice(-160))
const sid = read(dir, "session-id.txt").trim()
check("one session carried both messages", sid !== "" && messages.filter((message) => message.type === "user").length === 2, `${messages.filter((message) => message.type === "user").length} user messages`)

// --- the environment from the run's own files -----------------------------
const wallsHost = text("walls-host.txt")
const wallsInside = text("walls-inside.txt")
const dfLine = (mount: string) => wallsInside.split("\n").find((line) => line.trim().endsWith(" " + mount)) ?? ""
check("the workspace cap is named", /workspace_cap: 1g/.test(wallsHost), wallsHost.split("\n")[0] ?? "")
check("the home cap is named", /home_cap: 1g/.test(wallsHost), wallsHost.split("\n")[1] ?? "")
check("the output cap is named", /out_cap: 2g/.test(wallsHost), wallsHost.split("\n")[2] ?? "")
check("the five places read their sizes", [["/sandbox/ws", 1024], ["/home/agent", 1024], ["/out", 2048], ["/tmp", 256], ["/dev/shm", 256]].every(([mount, size]) => new RegExp(`\\s${size}\\s`).test(dfLine(String(mount)))), ["/sandbox/ws", "/home/agent", "/out", "/tmp", "/dev/shm"].map(dfLine).join(" | "))
check("the guard source is hashed", /[0-9a-f]{64}\s+\/sandbox\/ws\/\.opencode\/plugins\/sandbox-guard\.ts/.test(wallsInside), wallsInside.split("\n").find((line) => line.includes("sandbox-guard")) ?? "missing")
check("the guard log was empty at the start", /guard-log-bytes[\s\S]*?(0 \/out\/guard\.log|guard\.log absent)/.test(wallsInside), "guard log")
check("the evidence folder was cleared at the start", /out_files_after: 0/.test(text("evidence-at-start.txt")) && /evidence_paths_after: 0/.test(text("evidence-at-start.txt")), text("evidence-at-start.txt").slice(-160))
check("the lock was held", /^pid: \d+/m.test(text("lock-held.txt")) && /head: [0-9a-f]{40}/.test(text("lock-held.txt")), text("lock-held.txt").split("\n")[0] ?? "")
check("the product commit is 85ed43bd", /product: 85ed43bd647aced1b72f7475ee2ddae761c9d9fe/.test(text("lock-held.txt")), "product")
check("no container or run process was left", text("containers-after.txt").trim() === "" && text("processes-after.txt").trim() === "", `${text("containers-after.txt").trim()} / ${text("processes-after.txt").trim()}`)

// --- the first run's own count, when bundled beside it --------------------
if (one !== "") {
  const oneDir = resolve(one)
  const oneJson = join(dirname(oneDir), "recompute", basename(oneDir) + ".json")
  const first = (existsSync(oneJson) ? JSON.parse(readFileSync(oneJson, "utf8")) : null) as { failed?: number; orders?: number } | null
  check("run one's own count is zero failures and at least five orders", first !== null && first.failed === 0 && number(first.orders) >= 5, first ? JSON.stringify(first) : "missing")
}

const failed = checks.filter(([, ok]) => !ok)
const report = {
  runTwo: {
    session: sid,
    summaryBytes: summary.length,
    summaryHead: summary.slice(0, 120),
    tokens: ends[0]?.tokens,
    period2: period2
      ? { period: number(period2.period), hash: String(period2.hash), recordHash: String(period2.recordHash), bytes: number(period2.bytes) }
      : null,
    phaseBefore,
    afterTools: after.length,
    answer: answers.slice(-200),
  },
  checks: checks.length,
  failed: failed.length,
  failures: failed.map(([name, , detail]) => ({ name, detail })),
}
const outDir = process.env.RECOMPUTE_OUT ?? join(dirname(dir), "recompute")
mkdirSync(outDir, { recursive: true })
const outFile = join(outDir, basename(dir) + "-verify.json")
writeFileSync(outFile, JSON.stringify(report, null, 2) + "\n")
for (const [name, ok, detail] of checks) console.log((ok ? "ok   " : "FAIL ") + name + " :: " + detail)
console.log(`${checks.length} checks, ${failed.length} failed`)
console.log(`verify written to ${outFile}`)
if (failed.length > 0) process.exit(1)
