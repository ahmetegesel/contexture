/**
 * Run one's own count: at least five record orders, five accepted handoffs with
 * a changed record hash, five plugin compactions with the fixed summary and no
 * model call, one stamp and one replay hash per period, and no record page or
 * law file loaded by the model after any compaction.
 *
 * This is the lane's instrument, not the proof verifier: it is written against
 * the primary files and imports only the product's line strings so the fixed
 * summary is the exact shipped one. It checks the rework's REWORK_HANDOFF_ORDER,
 * not the new workspace order. It reports the run as it happened, so the
 * sixth order the model crossed after the fifth continuation is named as an
 * overrun and does not hide the five complete rounds.
 *
 *   bun harness-plugins/proof/recompute-one.ts <run-one item dir>
 */
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { basename, dirname, join, resolve } from "node:path"
import * as lines from "../core/src/lines"
import { REWORK_HANDOFF_ORDER } from "./rework-order"

const dir = resolve(process.argv[2] ?? "")
if (process.argv[2] === undefined || !existsSync(join(dir, "plugin.log"))) {
  console.error("usage: bun harness-plugins/proof/recompute-one.ts <run-one item dir>")
  process.exit(2)
}

const read = (name: string) => (existsSync(join(dir, name)) ? readFileSync(join(dir, name), "utf8") : "")
const readJson = (name: string): unknown => {
  const raw = read(name)
  if (raw === "") return null
  try {
    return JSON.parse(raw)
  } catch {
    return null
  }
}
const log = read("plugin.log")
  .trim()
  .split("\n")
  .filter((line) => line !== "")
  .map((line) => JSON.parse(line) as Record<string, unknown>)
const config = (readJson("config.json") ?? {}) as Record<string, unknown>
const unit = String(config.unit ?? "portable-runtime")
const template =
  typeof config.handoffOrder === "string" && config.handoffOrder !== "" ? config.handoffOrder : REWORK_HANDOFF_ORDER
const fixedLength = lines.summary(unit, 1).length

interface ToolPart {
  name?: string
  state?: { input?: Record<string, unknown>; content?: Array<{ text?: string }> }
}
interface Message {
  id?: string
  type?: string
  text?: string
  content?: Array<{ type?: string; text?: string } | ToolPart>
  summary?: string
  reason?: string
}
interface Session {
  messages?: Message[]
}
const session = (readJson("session.json") ?? {}) as Session
const messages = session.messages ?? []
const calls = messages.flatMap((message, index) =>
  (message.content ?? [])
    .filter((part): part is ToolPart => (part as { type?: string }).type === "tool")
    .map((part) => ({ index, part, command: String(part.state?.input?.command ?? "") })),
)
const outputOf = (part: ToolPart) => (part.state?.content ?? []).map((item) => item.text ?? "").join("\n")
const events = (name: string) => log.filter((line) => line.event === name)
const number = (value: unknown) => Number(value ?? 0)
const seconds = (value: unknown) => Date.parse(String(value ?? ""))

const checks: Array<[string, boolean, string]> = []
const check = (name: string, ok: boolean, detail: string) => checks.push([name, ok, detail])

// --- orders ---------------------------------------------------------------
const orders = events("order-injected")
check("at least five orders", orders.length >= 5, String(orders.length))
const rounds = orders.map((line) => number(line.round))
check("the rounds run 1 upward with no gap", rounds.every((round, index) => round === index + 1), rounds.join(","))
const synthetics = messages.filter((message) => message.type === "synthetic")
orders.forEach((order) => {
  const round = number(order.round)
  const expected = lines.order(template, unit, round)
  const message = synthetics.find((candidate) => candidate.id === order.orderID)
  check(`order round ${round} is the configured order text`, message !== undefined && message.text === expected, message ? `${String(message.text).length} bytes` : "missing")
})

// --- the record entries and the handoffs ----------------------------------
interface Entry {
  slug: string
  anchor: string
  what: string
}
const entries = (name: string) => ((readJson(name) as { entries?: Entry[] } | null)?.entries ?? []) as Entry[]
const before = entries("entries-before.json")
const after = entries("entries-after.json")
const known = new Set(before.map((entry) => entry.slug))
const fresh = after.filter((entry) => !known.has(entry.slug))
const bySlug = new Map(after.map((entry) => [entry.slug, entry]))

const handoffParts = calls.filter(({ part }) => part.name === "handoff" || (Array.isArray(part.state?.metadata?.toolCalls) && (part.state?.metadata?.toolCalls as Array<{ tool?: string }>).some((call) => call.tool === "handoff")))
const recordCalls = calls.filter(({ command }) => /ctx\s+unit\s+record\s+portable-runtime\b/.test(command))
check("at least five handoff tool calls", handoffParts.length >= 5, String(handoffParts.length))
check("at least five order record writes", recordCalls.length >= 5, String(recordCalls.length))
check("every new entry is a record output", fresh.every((entry) => recordCalls.some(({ part }) => outputOf(part).includes(entry.slug))), fresh.map((entry) => entry.slug).join(","))


const accepted = events("handoff-accepted")
const complete = Math.min(orders.length, accepted.length, events("compaction-hook").length)
check("at least five complete rounds", complete >= 5, String(complete))
const freshHashes: string[] = []
const plans: Array<{ round: number; stopPlan: boolean; slug: string }> = []
const orderIndexes = orders.map((order) => messages.findIndex((message) => message.id === order.orderID))
orders.forEach((order, index) => {
  const round = number(order.round)
  const orderIndex = orderIndexes[index]
  const nextOrderIndex = index + 1 < orderIndexes.length ? orderIndexes[index + 1] : messages.length
  const roundHandoffs = handoffParts.filter(({ index: at }) => at > orderIndex && at < nextOrderIndex)
  const handoff = roundHandoffs[roundHandoffs.length - 1]
  const writes = recordCalls.filter(({ index: at }) => at > orderIndex && at < (handoff?.index ?? nextOrderIndex))
  const write = writes[writes.length - 1]
  const slug = write ? (outputOf(write.part).match(/recorded entry: (\S+)/) ?? [])[1] ?? "" : ""
  const entry = bySlug.get(slug)
  check(`round ${round} record write sits between its order and its handoff`, write !== undefined, slug || "none")
  check(`round ${round} record write carries the proof group`, write !== undefined && write.command.includes("--group=proof-loop"), write?.command.slice(0, 120) ?? "")
  check(`round ${round} entry is new`, entry !== undefined, slug)
  check(
    `round ${round} entry carries the round`,
    entry !== undefined && entry.what.includes(`round ${round}`) && (round > 5 || entry.what.includes(`round ${round} of 5`)),
    entry ? entry.what.slice(0, 160) : "none",
  )
  plans.push({
    round,
    stopPlan: entry !== undefined && /round 5( of 5|'s continuation)/.test(entry.what) && /stop/.test(entry.what),
    slug,
  })
  const accepted = events("handoff-check")[index]
  check(`round ${round} handoff changed the record`, accepted?.changed === true, String(accepted?.changed))
  freshHashes.push(String(accepted?.fresh ?? ""))
})
check("every handoff fresh hash is distinct", new Set(freshHashes).size === freshHashes.length && freshHashes.every((hash) => hash.length === 64), freshHashes.map((hash) => hash.slice(0, 8)).join(" "))
check("at least five handoffs accepted", accepted.length >= 5, String(accepted.length))

// --- periods and stamps ---------------------------------------------------
const builds = events("replay-built").sort((a, b) => number(a.period) - number(b.period))
function buildStart(build: Record<string, unknown> | undefined) {
  return String(build?.start ?? "")
}
check("one new period and one after each accepted handoff", builds.length === accepted.length + 1 && buildStart(builds[0]) === "new" && builds.slice(1).every((build) => buildStart(build) === "compaction"), builds.map((build) => `${number(build.period)}:${buildStart(build)}`).join(","))
const buildHashes = builds.map((build) => String(build.hash ?? ""))
check("every period has a distinct replay hash", new Set(buildHashes).size === buildHashes.length && buildHashes.every((hash) => hash.length === 64), buildHashes.map((hash) => hash.slice(0, 8)).join(" "))
check("every period stamped", builds.every((build) => build.stamped === true), builds.map((build) => String(build.stamped)).join(","))
check("one stamp event per period", events("stamp").length >= builds.length, `${events("stamp").length} stamps, ${builds.length} periods`)
check("periods numbered from 1 with no gap", builds.every((build, index) => number(build.period) === index + 1), builds.map((build) => number(build.period)).join(","))
check("each period has a build round", builds.every((build) => number(build.round) >= 0), builds.map((build) => number(build.round)).join(","))
builds.forEach((build, index) => {
  if (index === 0) return
  check(`period ${number(build.period)} is the round ${number(build.round)} handoff`, number(build.round) === index, `${number(build.round)} at ${index}`)
})

// --- the first five handoffs each changed the record ----------------------
for (let index = 0; index < Math.min(5, builds.length - 1); index++) {
  check(
    `handoff ${index + 1} fresh equals period ${index + 2}'s record hash`,
    freshHashes[index] !== "" && freshHashes[index] === String(builds[index + 1]?.recordHash ?? ""),
    `${freshHashes[index].slice(0, 8)} vs ${String(builds[index + 1]?.recordHash ?? "").slice(0, 8)}`,
  )
}

// --- compactions ----------------------------------------------------------
const hooks = events("compaction-hook")
const pluginHooks = hooks.filter((hook) => hook.kind === "plugin")
const orderIdByRound = new Map<number, string>()
for (const order of orders) orderIdByRound.set(number(order.round), String(order.orderID ?? ""))
for (const retry of events("order-retried")) orderIdByRound.set(number(retry.round), String(retry.orderID ?? ""))
check("five plugin compaction hooks", pluginHooks.length === 5, String(pluginHooks.length))
check("no native or other compaction hook", hooks.length === 5, String(hooks.length))
pluginHooks.forEach((hook, index) => {
  const round = number(hook.round)
  const fixed = lines.summary(unit, round)
  check(
    `compaction ${index + 1} supplies the fixed ${fixedLength} byte summary with no model call`,
    hook.summaryBytes === fixed.length && hook.supplied === true && hook.noModelCall === true,
    `${String(hook.summaryBytes)}/${String(hook.supplied)}/${String(hook.noModelCall)}`,
  )
  check(`compaction ${index + 1} keeps its order`, hook.keepID === orderIdByRound.get(round) && hook.keepIDSource === "loop", `${String(hook.keepID)} vs ${String(orderIdByRound.get(round))}`)
})
const compactions = messages.filter((message) => message.type === "compaction")
check("five compaction messages", compactions.length === 5, String(compactions.length))
compactions.forEach((message, index) => {
  const round = number(orders[index]?.round)
  check(`compaction ${index + 1} summary is the fixed string and manual`, message.summary === lines.summary(unit, round) && message.reason === "manual", `${String(message.summary).length}/${String(message.reason)}`)
})
check("five continuations", events("continuation").length === 5, String(events("continuation").length))

// --- first request after each compaction ----------------------------------
const ends = events("compaction-ended")
check("five compaction ends", ends.length === 5, String(ends.length))
ends.forEach((end, index) => {
  const next = events("replay-placed").find((line) => seconds(line.time) > seconds(end.time))
  check(`after compaction ${index + 1} the next request is period ${index + 2} at the boot`, next !== undefined && number(next.period) === index + 2 && next.start === "compaction" && number(next.at) === 0, next ? `${number(next.period)}/${String(next.start)}/${number(next.at)}` : "missing")
  const nextHash = builds[index + 1]?.hash
  check(`after compaction ${index + 1} the placed hash is the new period's`, next !== undefined && next.hash === nextHash, String(next?.hash ?? "").slice(0, 8))
})

// --- no record page or law file loaded by the model after a compaction ----
const bootLoad = (command: string): string => {
  const patterns: Array<[RegExp, string]> = [
    [/\bctx\s+unit\s+load\b/, "record page"],
    [/\bctx\s+compose\b/, "compose"],
    [/\bctx\s+unit\s+list\b/, "unit list"],
    [/\bctx\s+rhythm\b/, "rhythm"],
    [/\bctx\s+config\s+load\b/, "config load"],
    [/\bctx\s+help\b/, "help"],
    [/\bctx\s+docs\s+query\b/, "docs query"],
    [/cat\s+\S*AGENTS\.(generated|workspace|local)\.md/, "law file"],
    [/cat\s+\S*AGENTS\.md/, "law file"],
  ]
  for (const [pattern, name] of patterns) if (pattern.test(command)) return name
  return ""
}
const readPathOf = (part: ToolPart): string => {
  const input = part.state?.input ?? {}
  const path = input.path ?? input.filePath ?? input.file_path
  return typeof path === "string" ? path : ""
}
const lawOrRecordPath = (path: string): string => {
  if (path === "") return ""
  if (/(AGENTS(\.generated|\.workspace|\.local)?\.md|CLAUDE\.md|GEMINI\.md|CHANGELOG\.md)$/.test(path)) return "law file"
  if (path.includes("/.contexture/laws/")) return "law file"
  if (path.includes("/.contexture/units/")) return "record page"
  return ""
}
const firstCompactionAt = messages.findIndex((message) => message.type === "compaction")
const afterFirst = calls.filter(({ index }) => index > firstCompactionAt)
const loaded = afterFirst
  .flatMap(({ part, command }) => {
    const fromCommand = bootLoad(command)
    const path = part.name === "read" ? readPathOf(part) : ""
    const fromPath = lawOrRecordPath(path)
    return [fromCommand ? { kind: fromCommand, detail: command.slice(0, 120) } : null, fromPath ? { kind: fromPath, detail: path } : null].filter((item): item is { kind: string; detail: string } => item !== null)
  })
check("no record page or law file loaded by the model after the first compaction", loaded.length === 0, loaded.map((item) => `${item.kind}: ${item.detail}`).join(" | "))
const generatedRead =
  afterFirst.some(({ part }) => part.name === "read" && /AGENTS\.generated\.md$/.test(readPathOf(part))) ||
  afterFirst.some(({ command }) => /cat\s+\S*AGENTS\.generated\.md/.test(command))
check("no AGENTS.generated.md read after the first compaction", !generatedRead, generatedRead ? "AGENTS.generated.md read" : "absent")

// --- the fifth continuation and the overrun -------------------------------
const fifthContinuationIndex = messages.findIndex(
  (message, index) => message.type === "synthetic" && message.text === lines.continuation() && messages.slice(0, index).filter((candidate) => candidate.type === "compaction").length === 5,
)
const lastCalls = calls.filter(({ index }) => index > fifthContinuationIndex)
const extraOrders = orders.length - 5
const extraHandoffs = accepted.length - 5
const extraPeriods = builds.length - 6
check("the run names its overrun", extraOrders >= 0 && extraHandoffs >= 0 && extraPeriods >= 0, `${extraOrders} extra orders, ${extraHandoffs} extra handoffs, ${extraPeriods} extra periods`)
check("the ballast task stays in progress", fresh.every((entry) => !/backlog\/sandbox-ballast: DONE/.test(entry.what)), fresh.filter((entry) => /backlog\/sandbox-ballast: DONE/.test(entry.what)).map((entry) => entry.slug).join(","))
const users = messages.filter((message) => message.type === "user")
check("the session id is named", read("session-id.txt").trim().length > 0, read("session-id.txt").trim())
check("one user message carried the run", users.length === 1, `${users.length} user messages`)

const failed = checks.filter(([, ok]) => !ok)
const report = {
  dir,
  unit,
  fixedSummaryBytes: fixedLength,
  messages: users.length,
  orders: orders.length,
  handoffs: handoffParts.length,
  compactions: compactions.length,
  periods: builds.length,
  stamps: events("stamp").length,
  entries: fresh.length,
  plans,
  overrun: { orders: extraOrders, handoffs: extraHandoffs, periods: extraPeriods, callsAfterFifthContinuation: lastCalls.length, handoffToolCalls: handoffParts.length, acceptedHandoffs: accepted.length },
  checks: checks.length,
  failed: failed.length,
  failures: failed.map(([name, , detail]) => ({ name, detail })),
  builds: builds.map((build) => ({ period: number(build.period), round: number(build.round), start: buildStart(build), stamped: build.stamped === true, hash: String(build.hash ?? ""), recordHash: String(build.recordHash ?? ""), bytes: number(build.bytes) })),
  entriesList: fresh.map((entry) => ({ slug: entry.slug, anchor: entry.anchor, what: entry.what.slice(0, 200) })),
  lastCalls: lastCalls.slice(0, 12).map(({ part, command }) => ({ tool: String(part.name), command: command.slice(0, 120) })),
}
const outDir = process.env.RECOMPUTE_OUT ?? join(dirname(dir), "recompute")
mkdirSync(outDir, { recursive: true })
const outFile = join(outDir, basename(dir) + ".json")
writeFileSync(outFile, JSON.stringify(report, null, 2) + "\n")
for (const [name, ok, detail] of checks) console.log((ok ? "ok   " : "FAIL ") + name + " :: " + detail)
console.log(`${checks.length} checks, ${failed.length} failed`)
console.log(`counts written to ${outFile}`)
if (failed.length > 0) process.exit(1)
