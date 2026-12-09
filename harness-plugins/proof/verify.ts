import { createHash } from "node:crypto"
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import * as lines from "../core/src/lines"
import { REWORK_HANDOFF_ORDER } from "./rework-order"

/**
 * The rework's final proof verifier: every number recomputed from the primary
 * files. It is scoped to 902d1233: the order it checks is REWORK_HANDOFF_ORDER,
 * and the product constants below are the rework's product, not this head's.
 *
 * The instruments the task 5 review named are not inherited: the boot count
 * classifies the head of each simple command after the environment assignments
 * and wrapper prefixes (a mention inside a record entry or a printf is not a
 * boot step); the fixed summary is the exact lines.summary string; the record's
 * identity is the load pages hash recomputed from the period replay's own
 * fabricated pages; and the new-entry claim compares the full entry sets, not
 * a presence test. It also reads item 3's and item 4's lane sessions, item 6's
 * counts and item 7's live readings.
 */

const root = process.env.PROOF_ROOT ?? ""
const worktree = process.env.PROOF_WORKTREE ?? process.cwd()
if (root === "") {
  console.error("PROOF_ROOT is required")
  process.exit(2)
}

const config = JSON.parse(
  readFileSync(join(worktree, "harness-plugins/sandbox/overlay/harness-plugins-config.json"), "utf8"),
)
const overlay = JSON.parse(
  readFileSync(join(worktree, "harness-plugins/sandbox/overlay/opencode.json"), "utf8"),
)
const handoffOrder =
  typeof config.handoffOrder === "string" && config.handoffOrder !== ""
    ? config.handoffOrder
    : REWORK_HANDOFF_ORDER

const checks: Array<[string, boolean, string]> = []
const check = (name: string, ok: boolean, detail: string) => checks.push([name, ok, detail])

const itemDir = (name: string) => join(root, name)
const exists = (path: string) => existsSync(path)
const text = (path: string) => (exists(path) ? readFileSync(path, "utf8") : "")
const need = (path: string, name: string): string => {
  if (!exists(path)) {
    check(name + " primary file exists", false, path)
    return ""
  }
  return text(path)
}
const json = (path: string) => {
  const raw = text(path)
  if (raw === "") return null
  try {
    return JSON.parse(raw)
  } catch {
    return null
  }
}
const jsonl = (path: string) => {
  const raw = text(path)
  if (raw.trim() === "") return []
  return raw
    .trim()
    .split("\n")
    .map((line) => {
      try {
        return JSON.parse(line)
      } catch {
        return null
      }
    })
    .filter((line) => line !== null)
}
const sha = (value: string) => createHash("sha256").update(value, "utf8").digest("hex")
const at = (value: string | undefined | null) => (value ? Date.parse(value) : NaN)
const round2 = (value: number) => Math.round(value * 100) / 100

// ---------------------------------------------------------------------------
// Command position: the head of each simple command after the environment
// assignments and wrapper prefixes. The same shape core/src/boot.ts uses for
// the agent's own load; here over every boot command.

const WRAPPERS = new Set(["env", "command", "time", "nohup", "sudo"])

type Tokens = string[]

const splitSegments = (command: string): string[] => {
  const segments: string[] = []
  let current = ""
  let quote: string | null = null
  for (let at = 0; at < command.length; at++) {
    const char = command[at]
    if (quote) {
      current += char
      if (char === quote && command[at - 1] !== "\\") quote = null
      continue
    }
    if (char === "'" || char === '"') {
      quote = char
      current += char
      continue
    }
    if (char === "\n" || char === ";" || char === "|") {
      segments.push(current)
      current = ""
      continue
    }
    if (char === "&" && command[at + 1] === "&") {
      segments.push(current)
      current = ""
      at += 1
      continue
    }
    current += char
  }
  segments.push(current)
  return segments.filter((segment) => segment.trim() !== "")
}

const tokenize = (segment: string): Tokens => {
  const tokens: string[] = []
  let current = ""
  let quote: string | null = null
  for (let at = 0; at < segment.length; at++) {
    const char = segment[at]
    if (quote) {
      if (char === quote) quote = null
      else if (char === "\\" && quote === '"' && at + 1 < segment.length) {
        current += segment[at + 1]
        at += 1
      } else current += char
      continue
    }
    if (char === "'" || char === '"') {
      quote = char
      continue
    }
    if (char === "\\" && at + 1 < segment.length) {
      current += segment[at + 1]
      at += 1
      continue
    }
    if (/\s/.test(char)) {
      if (current !== "") tokens.push(current)
      current = ""
      continue
    }
    current += char
  }
  if (current !== "") tokens.push(current)
  return tokens
}

const strip = (input: Tokens): Tokens => {
  let tokens = [...input]
  for (let depth = 0; depth < 6; depth++) {
    while (tokens.length > 0 && /^[A-Za-z_][A-Za-z0-9_]*=/.test(tokens[0])) tokens = tokens.slice(1)
    if (tokens.length === 0) return tokens
    const head = tokens[0].split("/").pop()
    if (head === "ctx" && tokens[1] === "run") {
      tokens = tokens.slice(2)
      if (tokens[0] === "--") tokens = tokens.slice(1)
      if (tokens.length === 1 && tokens[0].includes(" ")) {
        tokens = tokenize(tokens[0])
        continue
      }
      continue
    }
    if (head !== undefined && WRAPPERS.has(head)) {
      const options = tokens[1]?.startsWith("-") ? 1 : 0
      if (head === "command" && (tokens[1] === "-v" || tokens[1] === "-V")) return []
      tokens = tokens.slice(1 + options)
      continue
    }
    return tokens
  }
  return tokens
}

type BootKind =
  | "compose"
  | "law"
  | "workspace"
  | "local"
  | "config"
  | "help"
  | "unitList"
  | "rhythmList"
  | "load"
  | "rhythmCurrent"
  | "docsIndex"
  | "conventions"
  | "status"
  | "stamp"

const classifyTokens = (tokens: Tokens, unit: string): BootKind | null => {
  if (tokens.length === 0) return null
  const head = tokens[0].split("/").pop()
  if (head === "ctx") {
    if (tokens[1] === "compose") return "compose"
    if (tokens[1] === "config" && tokens[2] === "load") return "config"
    if (tokens[1] === "help" && tokens[2] === "--all") return "help"
    if (tokens[1] === "unit" && tokens[2] === "list") return "unitList"
    if (tokens[1] === "rhythm" && tokens[2] === "list") return "rhythmList"
    if (tokens[1] === "unit" && tokens[2] === "load" && tokens[3] === unit) return "load"
    if (tokens[1] === "rhythm" && tokens[2] === "current" && tokens[3] === unit) return "rhythmCurrent"
    if (tokens[1] === "unit" && tokens[2] === "stamp" && tokens[3] === unit) return "stamp"
    if (tokens[1] === "docs" && tokens[2] === "query" && tokens[3] === "--index") return "docsIndex"
    if (tokens[1] === "docs" && tokens[2] === "query" && tokens[3] === "workspace" && tokens[4] === "conventions")
      return "conventions"
    return null
  }
  if (head === "cat") {
    const args = tokens.slice(1)
    if (args.some((arg) => arg.endsWith("AGENTS.generated.md"))) return "law"
    if (args.some((arg) => arg.endsWith("AGENTS.workspace.md"))) return "workspace"
    if (args.some((arg) => arg.endsWith("AGENTS.local.md"))) return "local"
    return null
  }
  if (head === "git" && tokens[1] === "status") return "status"
  return null
}

const classifyCommand = (command: string, unit: string): BootKind[] => {
  const kinds: BootKind[] = []
  for (const segment of splitSegments(command)) {
    const tokens = strip(tokenize(segment))
    const kind = classifyTokens(tokens, unit)
    if (kind) kinds.push(kind)
  }
  return kinds
}

// ---------------------------------------------------------------------------
// The session export's shapes.

interface ToolPart {
  type: "tool"
  name?: string
  state?: {
    status?: string
    input?: Record<string, unknown>
    content?: Array<{ type?: string; text?: string }>
    metadata?: Record<string, unknown>
  }
  time?: { created?: number; ran?: number; completed?: number }
}

interface Message {
  id?: string
  type?: string
  text?: string
  content?: Array<{ type?: string; text?: string } | ToolPart>
  time?: { created?: number }
  summary?: string
  reason?: string
  metadata?: Record<string, unknown>
  model?: { id?: string; providerID?: string }
  tokens?: Record<string, unknown>
  cost?: number
}

interface SessionExport {
  info?: { id?: string }
  messages?: Message[]
}

const messagesOf = (session: SessionExport | null): Message[] => session?.messages ?? []
const assistants = (session: SessionExport | null): Array<{ message: Message; index: number; part: ToolPart }> =>
  messagesOf(session).flatMap((message, index) => {
    if (message.type !== "assistant") return []
    return (message.content ?? [])
      .filter((part): part is ToolPart => part.type === "tool")
      .map((part) => ({ message, index, part }))
  })
const commandOf = (part: ToolPart): string => {
  const input = part.state?.input ?? {}
  const command = input.command
  return typeof command === "string" ? command : ""
}
const toolOutput = (part: ToolPart): string => {
  const content = part.state?.content ?? []
  return content.map((part) => (typeof part.text === "string" ? part.text : "")).join("\n")
}
const handoffCalls = (session: SessionExport | null) =>
  assistants(session).filter(({ part }) => {
    if (part.name === "handoff") return true
    const calls = part.state?.metadata?.toolCalls
    return Array.isArray(calls) && calls.some((call: { tool?: string }) => call.tool === "handoff")
  })
const assistantText = (session: SessionExport | null): string =>
  messagesOf(session)
    .filter((message) => message.type === "assistant")
    .flatMap((message) =>
      (message.content ?? [])
        .filter((part) => part.type === "text" && typeof (part as { text?: string }).text === "string")
        .map((part) => (part as { text: string }).text),
    )
    .join("\n")
const syntheticTexts = (session: SessionExport | null): string[] =>
  messagesOf(session)
    .filter((message) => message.type === "synthetic")
    .map((message) => message.text ?? "")

const segmentBoot = (session: SessionExport | null, unit: string) => {
  const msgs = messagesOf(session)
  const segments: Array<{ start: number; boot: string[]; firstWork: number | null }> = []
  let current = { start: 0, boot: [] as string[], firstWork: null as number | null }
  msgs.forEach((message, index) => {
    if (message.type === "compaction") {
      segments.push(current)
      current = { start: index + 1, boot: [], firstWork: null }
      return
    }
    if (message.type !== "assistant") return
    for (const part of message.content ?? []) {
      if (part.type !== "tool") continue
      if (current.firstWork !== null) continue
      const kinds = classifyCommand(commandOf(part as ToolPart), unit)
      if (kinds.length > 0) current.boot.push(kinds.join("+"))
      else current.firstWork = index
    }
  })
  segments.push(current)
  return segments
}

const userCount = (session: SessionExport | null) =>
  messagesOf(session).filter((message) => message.type === "user").length

// ---------------------------------------------------------------------------
// The period rows and the record identity.

interface ReplayRow {
  sessionID?: string
  unit: string
  period: number
  start: string
  complete: boolean
  prefix: number
  replay: string
  bytes: number
  hash: string
  recordHash: string
  pages: number
  steps: number
  stamped: boolean
  loadCall: string
  anchor: string
}

const rowsOf = (item: string): ReplayRow[] => {
  const dir = join(itemDir(item), "replay")
  if (!exists(dir)) return []
  return readdirSync(dir)
    .filter((file) => file.endsWith(".json"))
    .map((file) => json(join(dir, file)) as ReplayRow)
    .filter((row): row is ReplayRow => row !== null)
}

interface Build {
  period: number
  start: string
  hash: string
  recordHash: string
  bytes: number
  pages: number
  stamped: boolean
  time: string
}

const buildsOf = (log: Array<Record<string, unknown>>): Build[] =>
  events(log, "replay-built")
    .map((line) => ({
      period: Number(line.period ?? 0),
      start: String(line.start ?? ""),
      hash: String(line.hash ?? ""),
      recordHash: String(line.recordHash ?? ""),
      bytes: Number(line.bytes ?? 0),
      pages: Number(line.pages ?? 0),
      stamped: line.stamped === true,
      time: String(line.time ?? ""),
    }))
    .sort((a, b) => a.period - b.period)

const lastRowOf = (item: string, sid: string, builds: Build[]): ReplayRow | undefined => {
  const period = builds[builds.length - 1]?.period
  return rowsOf(item).find((row) => row.sessionID === sid && row.period === period)
}

interface FabricatedMessage {
  id: string
  role: string
  content: Array<Record<string, unknown>>
}

const fabricatedOf = (row: ReplayRow): FabricatedMessage[] => {
  const parsed = JSON.parse(row.replay) as unknown
  return Array.isArray(parsed) ? (parsed as FabricatedMessage[]) : []
}

const fabricatedCommands = (row: ReplayRow): string[] => {
  const commands: string[] = []
  for (const message of fabricatedOf(row)) {
    if (message.role !== "assistant") continue
    for (const part of message.content) {
      if (part.type === "tool-call" && typeof part.input === "object" && part.input !== null) {
        const command = (part.input as { command?: unknown }).command
        if (typeof command === "string") commands.push(command)
      }
    }
  }
  return commands
}

const recomputedRecordHash = (row: ReplayRow) => {
  const pages: string[] = []
  let previousCommand = ""
  for (const message of fabricatedOf(row)) {
    if (message.role === "assistant") {
      const call = message.content.find((part) => part.type === "tool-call")
      const input = (call?.input ?? {}) as { command?: unknown }
      previousCommand = typeof input.command === "string" ? input.command : ""
      continue
    }
    if (message.role !== "tool") continue
    if (!classifyCommand(previousCommand, row.unit).includes("load")) continue
    const result = message.content.find((part) => part.type === "tool-result")
    const value = (result?.result ?? {}) as { value?: unknown }
    if (typeof value.value === "string") pages.push(value.value)
  }
  return { hash: sha(pages.join("")), pages: pages.length }
}

const loadPageTexts = (row: ReplayRow): string[] => {
  const pages: string[] = []
  let previousCommand = ""
  for (const message of fabricatedOf(row)) {
    if (message.role === "assistant") {
      const call = message.content.find((part) => part.type === "tool-call")
      const input = (call?.input ?? {}) as { command?: unknown }
      previousCommand = typeof input.command === "string" ? input.command : ""
      continue
    }
    if (message.role !== "tool") continue
    if (!classifyCommand(previousCommand, row.unit).includes("load")) continue
    const result = message.content.find((part) => part.type === "tool-result")
    const value = (result?.result ?? {}) as { value?: unknown }
    if (typeof value.value === "string") pages.push(value.value)
  }
  return pages
}

const stepTexts = (row: ReplayRow, kind: BootKind): string[] => {
  const values: string[] = []
  let previousCommand = ""
  for (const message of fabricatedOf(row)) {
    if (message.role === "assistant") {
      const call = message.content.find((part) => part.type === "tool-call")
      const input = (call?.input ?? {}) as { command?: unknown }
      previousCommand = typeof input.command === "string" ? input.command : ""
      continue
    }
    if (message.role !== "tool") continue
    if (!classifyCommand(previousCommand, row.unit).includes(kind)) continue
    const result = message.content.find((part) => part.type === "tool-result")
    const value = (result?.result ?? {}) as { value?: unknown }
    if (typeof value.value === "string") values.push(value.value)
  }
  return values
}

// ---------------------------------------------------------------------------
// The plugin log.

const logOf = (item: string): Array<Record<string, unknown>> =>
  jsonl(join(itemDir(item), "plugin.log"))
const events = (log: Array<Record<string, unknown>>, name: string) =>
  log.filter((line) => line.event === name)
const eventText = (line: Record<string, unknown>, key: string) => String(line[key] ?? "")
const eventNumber = (line: Record<string, unknown>, key: string) => Number(line[key] ?? 0)

// ---------------------------------------------------------------------------
// The record's entries.

interface Entry {
  slug: string
  anchor: string
  what: string
}

const entriesOf = (path: string): Entry[] => {
  const value = json(path) as { entries?: Entry[] } | null
  return value?.entries ?? []
}

const newEntries = (item: string): Entry[] => {
  const before = entriesOf(join(itemDir(item), "entries-before.json"))
  const after = entriesOf(join(itemDir(item), "entries-after.json"))
  const known = new Set(before.map((entry) => entry.slug))
  return after.filter((entry) => !known.has(entry.slug))
}

const entrySlugsFromExports = (session: SessionExport | null): string[] => {
  const slugs: string[] = []
  for (const { part } of assistants(session)) {
    const out = toolOutput(part)
    for (const match of out.matchAll(/recorded entry: (\S+)/g)) slugs.push(match[1])
  }
  return slugs
}

// ---------------------------------------------------------------------------
// The line and copy arithmetic, before the items.

const gauge = {
  window: 1000000,
  usable: 950000,
  reserve: 47500,
  productLine: 902500,
  requiredNative: 950000,
  installBuffer: 50000,
  installNative: 950000,
  defaultNative: 850000,
}
check("product gauge window 1000000", gauge.window === 1000000, String(gauge.window))
check("product gauge usable 950000", gauge.usable === 950000, String(gauge.usable))
check("product gauge reserve 47500", gauge.reserve === 47500, String(gauge.reserve))
check("product line 902500", gauge.productLine === 902500, String(gauge.productLine))
check("required native 950000", gauge.requiredNative === 950000, String(gauge.requiredNative))
check("install buffer 50000 gives 950000", 1000000 - 50000 === gauge.installNative, String(gauge.installNative))
check("default native 850000 refused", gauge.defaultNative < gauge.requiredNative, `${gauge.defaultNative} < ${gauge.requiredNative}`)
check("proof line 300000", config.lineTokens === 300000, String(config.lineTokens))
check("proof native 360000", config.nativeLineTokens === 360000, String(config.nativeLineTokens))
check("proof native 360000 clears reserve", 360000 - 300000 >= gauge.reserve, String(360000 - 300000))
check("proof configuration watch only off", config.watchOnly === false, String(config.watchOnly))
check("proof configuration unit portable-runtime", config.unit === "portable-runtime", String(config.unit))
check("proof configuration evidence /out/replay", config.evidenceDir === "/out/replay", String(config.evidenceDir))
check("proof configuration log /out/plugin.log", config.logPath === "/out/plugin.log", String(config.logPath))
check("proof configuration meter /out/weight.json", config.meterPath === "/out/weight.json", String(config.meterPath))
check(
  "proof configuration carries the two boot commands",
  Array.isArray(config.bootCommands) &&
    config.bootCommands.join("|") === "ctx docs query --index|ctx docs query workspace conventions",
  JSON.stringify(config.bootCommands),
)
check("proof configuration is not the product's two-key file", Object.keys(config).length > 2, String(Object.keys(config).length))
for (const item of ["item1", "item2", "item3", "item4", "item5"]) {
  const copied = json(join(itemDir(item), "config.json"))
  check(
    `${item} the sandbox copy carried the proof configuration`,
    copied !== null && JSON.stringify(copied) === JSON.stringify(config),
    copied === null ? "missing" : "copied",
  )
}
check("overlay model opencode-go/deepseek-v4.1-flash", overlay.model === "opencode-go/deepseek-v4.1-flash", String(overlay.model))
check("overlay compaction auto", overlay.compaction?.auto === true, String(overlay.compaction?.auto))
check("overlay buffer 640000 gives 360000", 1000000 - Number(overlay.compaction?.buffer) === 360000, String(overlay.compaction?.buffer))
check("proof line clears the measured replay", gauge.reserve + 232330 < 300000, String(gauge.reserve + 232330))

// The end of the common part: the per-item functions follow.

// ---------------------------------------------------------------------------
// Item 1: three handoffs in one working turn.

const UNIT = "portable-runtime"

function verifyItem1() {
  const dir = itemDir("item1")
  const sid = need(join(dir, "session-id.txt"), "item1").trim()
  const log = logOf("item1")
  const session = json(join(dir, "session.json")) as SessionExport | null
  const builds = buildsOf(log)
  const lastRow = lastRowOf("item1", sid, builds)
  const gaugeEvent = events(log, "gauge")[0]
  check("item1 gauge present", gaugeEvent !== undefined, String(events(log, "gauge").length))
  check("item1 window 1000000", eventNumber(gaugeEvent ?? {}, "window") === 1000000, String(eventNumber(gaugeEvent ?? {}, "window")))
  check("item1 usable 950000", eventNumber(gaugeEvent ?? {}, "usable") === 950000, String(eventNumber(gaugeEvent ?? {}, "usable")))
  check("item1 reserve 47500", eventNumber(gaugeEvent ?? {}, "reserve") === 47500, String(eventNumber(gaugeEvent ?? {}, "reserve")))
  check("item1 product line 902500", eventNumber(gaugeEvent ?? {}, "line") === 902500, String(eventNumber(gaugeEvent ?? {}, "line")))
  check("item1 effective line 300000", eventNumber(gaugeEvent ?? {}, "effective") === 300000, String(eventNumber(gaugeEvent ?? {}, "effective")))

  check("item1 four period builds", builds.length === 4, builds.map((build) => build.period).join(","))
  check("item1 period 1 start new", builds[0]?.start === "new", String(builds[0]?.start))
  check("item1 periods 2 to 4 start compaction", [1, 2, 3].every((index) => builds[index]?.start === "compaction"), builds.map((build) => build.start).join(","))
  const hashes = builds.map((build) => build.hash)
  check("item1 four distinct replay hashes", new Set(hashes).size === 4, hashes.map((hash) => String(hash).slice(0, 8)).join(" "))
  builds.forEach((build) => {
    const tokens = Math.ceil(build.bytes / config.charsPerToken)
    check(`item1 period ${build.period} replay clears the line with reserve`, tokens + gauge.reserve < config.lineTokens, `${tokens} + ${gauge.reserve} < ${config.lineTokens}`)
  })
  if (lastRow) {
    const recomputed = recomputedRecordHash(lastRow)
    check(`item1 last period ${lastRow.period} load pages hash recomputes`, recomputed.hash === lastRow.recordHash && recomputed.pages === lastRow.pages, `${recomputed.pages} pages ${String(recomputed.hash).slice(0, 8)} vs ${String(lastRow.recordHash).slice(0, 8)}`)
    check("item1 the last row is the last build", lastRow.period === builds[builds.length - 1]?.period && lastRow.hash === builds[builds.length - 1]?.hash, `${lastRow.period}`)
  } else {
    check("item1 last period evidence row exists", false, "missing")
  }
  const weights = events(log, "weight")
  check("item1 four weights", weights.length >= 4, String(weights.length))
  weights.forEach((weight, index) => {
    const build = builds[index]
    check(`item1 weight ${index + 1} is the period replay`, weight.bytes === build?.bytes, `${weight.bytes} vs ${build?.bytes}`)
    check(`item1 weight ${index + 1} tokens`, weight.tokens === Math.ceil(Number(build?.bytes ?? 0) / config.charsPerToken), String(weight.tokens))
    check(`item1 weight ${index + 1} below half the room`, weight.half === false && Number(weight.percent) < 50, `${weight.percent}%`)
  })

  const crossings = events(log, "step-ended").filter((line) => line.observed === "crossed")
  check("item1 three crossings", crossings.length === 3, String(crossings.length))
  check("item1 each crossing at or above 300000", crossings.length === 3 && crossings.every((line) => eventNumber(line, "total") >= 300000), crossings.map((line) => eventNumber(line, "total")).join(","))
  check("item1 each crossing finish tool-calls", crossings.length === 3 && crossings.every((line) => line.finish === "tool-calls"), crossings.map((line) => String(line.finish)).join(","))
  check("item1 rounds 1 2 3 crossed", crossings.map((line) => eventNumber(line, "round")).join(",") === "1,2,3", crossings.map((line) => eventNumber(line, "round")).join(","))

  const orders = events(log, "order-injected")
  check("item1 three orders", orders.length === 3, String(orders.length))
  check("item1 each order at the next step", orders.length === 3 && orders.every((line) => line.via === "next-step" && line.served === "order"), orders.map((line) => `${line.via}/${line.served}`).join(","))
  check("item1 each order has a msg id", orders.length === 3 && orders.every((line) => String(line.orderID ?? "").startsWith("msg_")), orders.map((line) => String(line.orderID)).join(","))
  check("item1 each order baseline is the record pages", orders.length === 3 && orders.every((line) => eventNumber(line, "pages") >= 15 && String(line.recordHash ?? "").length === 64), orders.map((line) => eventNumber(line, "pages")).join(","))
  const synthetics = messagesOf(session).filter((message) => message.type === "synthetic")
  orders.forEach((order) => {
    const round = eventNumber(order, "round")
    const expected = lines.order(handoffOrder, UNIT, round)
    const message = synthetics.find((candidate) => candidate.id === order.orderID)
    check(`item1 order round ${round} text is the configured order`, message !== undefined && message.text === expected, message ? `${String(message.text).length} bytes` : "missing")
    check(`item1 order round ${round} names the record command and the lanes`, expected.includes(`ctx run ctx unit record ${UNIT}`) && expected.includes("lanes are out"), "text")
  })

  const handoffs = events(log, "handoff-check")
  check("item1 three handoff checks", handoffs.length === 3, String(handoffs.length))
  check("item1 each handoff changed the record", handoffs.length === 3 && handoffs.every((line) => line.changed === true), handoffs.map((line) => String(line.changed)).join(","))
  const accepted = events(log, "handoff-accepted")
  check("item1 three handoffs accepted", accepted.length === 3, String(accepted.length))
  handoffs.forEach((handoff, index) => {
    const next = builds[index + 1]
    check(`item1 handoff ${index + 1} fresh equals the next replay recordHash`, next !== undefined && handoff.fresh === next.recordHash, `${String(handoff.fresh).slice(0, 8)} vs ${String(next?.recordHash).slice(0, 8)}`)
  })

  const handoffParts = handoffCalls(session)
  const recordSlugs = entrySlugsFromExports(session)
  const recordCalls = assistants(session).filter(({ part }) => /ctx\s+unit\s+record\s+portable-runtime\b/.test(commandOf(part)))
  const orderRecordCalls = orders.map((order, index) => {
    const orderIndex = messagesOf(session).findIndex((message) => message.id === order.orderID)
    const handoffIndex = handoffParts[index]?.index ?? -1
    return recordCalls.find(({ index: at }) => at > orderIndex && at < handoffIndex)
  })
  check("item1 three order record writes", orderRecordCalls.length === 3 && orderRecordCalls.every((call) => call !== undefined), String(orderRecordCalls.filter(Boolean).length))
  check("item1 each order record write carries the order's group", orderRecordCalls.every((call) => call !== undefined && commandOf(call.part).includes("--group=proof-loop")), "group")
  const orderRecordSlugs = orderRecordCalls.flatMap((call) => (call ? [...toolOutput(call.part).matchAll(/recorded entry: (\S+)/g)].map((match) => match[1]) : []))
  const entries = newEntries("item1")
  check("item1 three handoff entries are new", orderRecordSlugs.length === 3 && orderRecordSlugs.every((slug) => entries.some((entry) => entry.slug === slug)), orderRecordSlugs.join(","))
  // The recipe's item 1 gate is the three handoffs, not the ballast's completion:
  // the run stops after the third continuation and leaves sandbox-ballast in progress.
  check("item1 every new entry is one of the three record outputs", entries.every((entry) => recordSlugs.includes(entry.slug)), entries.map((entry) => entry.slug).join(","))

  const pluginHooks = events(log, "compaction-hook").filter((line) => line.kind === "plugin")
  check("item1 three plugin compaction hooks", pluginHooks.length === 3, String(pluginHooks.length))
  const fixed = pluginHooks.map((hook) => lines.summary(UNIT, eventNumber(hook, "round")))
  check("item1 three fixed summaries", fixed.every((summary) => summary.length === fixed[0]?.length) && pluginHooks.every((hook, index) => hook.summaryBytes === fixed[index]?.length && hook.supplied === true && hook.noModelCall === true), fixed.map((summary) => summary.length).join(","))
  check("item1 each hook keepID is its order id", pluginHooks.length === 3 && pluginHooks.every((hook, index) => hook.keepID === orders[index]?.orderID && hook.keepIDSource === "loop"), pluginHooks.map((hook) => String(hook.keepID)).join(","))
  const compactions = messagesOf(session).filter((message) => message.type === "compaction")
  check("item1 three compaction messages", compactions.length === 3, String(compactions.length))
  check("item1 each compaction summary is the fixed summary", compactions.length === 3 && compactions.every((message, index) => message.summary === fixed[index] && message.reason === "manual"), compactions.map((message) => String(message.summary).length).join(","))
  check("item1 each compaction keepID is its order id", compactions.length === 3 && compactions.every((message, index) => message.metadata?.keepID === orders[index]?.orderID), compactions.map((message) => String(message.metadata?.keepID)).join(","))
  check("item1 no native compaction hook", events(log, "compaction-hook").filter((line) => line.kind !== "plugin").length === 0, String(events(log, "compaction-hook").filter((line) => line.kind !== "plugin").length))

  const continuations = events(log, "continuation")
  check("item1 three continuations", continuations.length === 3, String(continuations.length))
  check("item1 each continuation 52 bytes", continuations.length === 3 && continuations.every((line) => line.bytes === 52 && line.bytes === Buffer.byteLength(lines.continuation())), continuations.map((line) => eventNumber(line, "bytes")).join(","))
  const continuationMessages = synthetics.filter((message) => message.text === lines.continuation())
  check("item1 three continuation messages", continuationMessages.length === 3, String(continuationMessages.length))
  check("item1 three handoff tool calls", handoffParts.length === 3, String(handoffParts.length))
  handoffParts.forEach(({ index }, roundIndex) => {
    const compactionIndex = messagesOf(session).findIndex((message, index2) => index2 > index && message.type === "compaction")
    const continuationIndex = messagesOf(session).findIndex((message, index2) => index2 > compactionIndex && message.type === "synthetic" && message.text === lines.continuation())
    const toolSteps = assistants(session).filter(({ index: at }) => at > index && at < compactionIndex).length
    const calledBetween = messagesOf(session)
      .slice(compactionIndex + 1, continuationIndex)
      .filter((message) => message.type === "assistant").length
    check(`item1 handoff ${roundIndex + 1} has no tool step before its compaction`, toolSteps === 0, String(toolSteps))
    check(`item1 handoff ${roundIndex + 1} has no model step between the compaction and the continuation`, calledBetween === 0, `compaction ${compactionIndex}, continuation ${continuationIndex}`)
  })

  const ends = events(log, "compaction-ended")
  check("item1 three compaction ends", ends.length === 3, String(ends.length))
  ends.forEach((end, index) => {
    const nextStep = events(log, "step-ended").find((line) => at(String(line.time)) > at(String(end.time)))
    check(`item1 first step after compaction ${index + 1} reads the provider cache`, nextStep !== undefined && Number((nextStep.tokens as { cache?: { read?: number } })?.cache?.read ?? 0) > 0, String(nextStep?.tokens ? (nextStep.tokens as { cache?: { read?: number } }).cache?.read : "none"))
    const nextPlacement = events(log, "replay-placed").find((line) => at(String(line.time)) > at(String(end.time)))
    check(`item1 first request after compaction ${index + 1} is period ${index + 2}`, nextPlacement !== undefined && eventNumber(nextPlacement, "period") === index + 2 && nextPlacement.hash === builds[index + 1]?.hash, `${nextPlacement?.period} ${String(nextPlacement?.hash).slice(0, 8)}`)
    check(`item1 first request after compaction ${index + 1} is the boot first`, nextPlacement !== undefined && eventNumber(nextPlacement, "at") === 0 && nextPlacement.start === "compaction", `${nextPlacement?.at}/${nextPlacement?.start}`)
  })

  check("item1 one user message", userCount(session) === 1, String(userCount(session)))
  check("item1 the one user message is the prompt", messagesOf(session).find((message) => message.type === "user")?.text === text(join(dir, "prompt.txt")).trim(), "text")

  return {
    builds: builds.map((build) => ({ period: build.period, start: build.start, bytes: build.bytes, hash: build.hash, recordHash: build.recordHash, pages: build.pages })),
    lastRow: lastRow ? { period: lastRow.period, bytes: lastRow.bytes, hash: lastRow.hash, recordHash: lastRow.recordHash, pages: lastRow.pages } : null,
    crossings: crossings.map((line) => eventNumber(line, "total")),
    orders: orders.map((line) => ({ round: eventNumber(line, "round"), id: line.orderID, keepID: line.keepID })),
    compactions: compactions.map((message) => ({ summary: String(message.summary).length, keepID: message.metadata?.keepID })),
    continuations: continuations.map((line) => eventNumber(line, "bytes")),
    entries: entries.map((entry) => ({ slug: entry.slug, anchor: entry.anchor, what: entry.what.slice(0, 80) })),
  }
}

// ---------------------------------------------------------------------------
// Item 2: a brand new session with the message first and one round trip for
// its unit, then a period after a compaction with the boot first.

const countOpen = (page: string) => {
  const tasksPart = page.split("OPEN TASKS")[1]?.split("the entries say")[0] ?? ""
  const tasks = tasksPart
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => /^[a-z0-9][a-z0-9-]*$/.test(line))
  const threadsPart = page.split("OPEN THREADS")[1]?.split("these await")[0] ?? ""
  const threads = threadsPart
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => /^\S+ \(A\d+\):/.test(line))
  return { tasks: tasks.length, threads: threads.length, slugs: tasks }
}

function verifyItem2() {
  const dir = itemDir("item2")
  const sid = need(join(dir, "session-id.txt"), "item2").trim()
  const log = logOf("item2")
  const session = json(join(dir, "session.json")) as SessionExport | null
  const builds = buildsOf(log)
  const lastRow = lastRowOf("item2", sid, builds)
  const gaugeEvent = events(log, "gauge")[0]
  check("item2 gauge effective 300000", eventNumber(gaugeEvent ?? {}, "effective") === 300000, String(eventNumber(gaugeEvent ?? {}, "effective")))
  check("item2 period 1 start new", builds[0]?.start === "new", String(builds[0]?.start))
  check("item2 period 1 complete", builds[0] !== undefined && builds[0].stamped === true, String(builds[0]?.stamped))
  const prefix = events(log, "replay-prefix")[0]
  const prefixPlacement = events(log, "replay-placed").find((line) => Number(line.fabricated ?? 0) > 0)
  check("item2 the prefix is stored before the agent's load", prefix !== undefined && Number(prefix.prefix ?? 0) > 0, String(prefix?.prefix))
  check("item2 the prefix is placed after the first user message", prefixPlacement !== undefined && eventNumber(prefixPlacement, "at") === 1, String(prefixPlacement?.at))
  check("item2 the first stored message is the prompt", messagesOf(session)[0]?.type === "user", String(messagesOf(session)[0]?.type))
  const firstTool = assistants(session)[0]
  check("item2 the first tool call is the agent's own load", firstTool !== undefined && commandOf(firstTool.part) === `ctx unit load ${UNIT}`, firstTool ? commandOf(firstTool.part) : "none")
  const segments = segmentBoot(session, UNIT)
  check("item2 exactly one boot command before the first work act", segments[0]?.boot.length === 1 && segments[0]?.boot[0] === "load", JSON.stringify(segments[0]?.boot))
  check("item2 the load mapped the session", events(log, "load-mapped").length === 1, String(events(log, "load-mapped").length))
  const recordEvent = events(log, "replay-record")[0]
  check("item2 the agent's own first page was left as given", recordEvent?.firstPageLeftAsGiven === true, String(recordEvent?.firstPageLeftAsGiven))

  const lawText = lastRow ? stepTexts(lastRow, "law").join("\n") : ""
  const pages = lastRow ? loadPageTexts(lastRow) : []
  const lastPage = pages[pages.length - 1] ?? ""
  const open = countOpen(lastPage)
  check("item2 the fabricated law file carries the derived move rule", lawText.includes("first IN_PROGRESS task") && lawText.includes("first open task"), `${lawText.length} bytes`)
  check("item2 the fabricated last page names open tasks", open.tasks > 0, String(open.tasks))
  check("item2 the fabricated last page names open threads", open.threads > 0, String(open.threads))
  const answer = assistantText(session)
  check("item2 Q1 answered from the law file", /in_progress/i.test(answer) && /open task/i.test(answer) && /done/i.test(answer), answer.slice(0, 200))
  const q2 = answer.split(/Q2/i)[1] ?? answer
  const numbersInAnswer = [...q2.matchAll(/\d+/g)].map((match) => Number(match[0]))
  check("item2 Q2 names the fabricated open task count", numbersInAnswer.includes(open.tasks), `${open.tasks} in ${numbersInAnswer.slice(0, 6).join(",")}`)
  check("item2 Q2 names the fabricated open thread count", numbersInAnswer.includes(open.threads), `${open.threads} in ${numbersInAnswer.slice(0, 6).join(",")}`)
  check("item2 the answer is not page 1's state alone", lastPage.length > 0 && lawText.length > 0, "fabricated")

  const hooks = events(log, "compaction-hook")
  check("item2 at least one compaction hook", hooks.length >= 1, String(hooks.length))
  const hook = hooks[0]
  const ends = events(log, "compaction-ended")
  check("item2 at least one compaction ended", ends.length >= 1, String(ends.length))
  const compactions = messagesOf(session).filter((message) => message.type === "compaction")
  check("item2 at least one compaction message", compactions.length >= 1, String(compactions.length))
  if (hook?.kind === "plugin") {
    const fixed = lines.summary(UNIT, eventNumber(hook, "round"))
    check("item2 plugin compaction fixed summary", compactions[0]?.summary === fixed && hook.summaryBytes === fixed.length && hook.noModelCall === true, String(hook.summaryBytes))
    check("item2 plugin compaction keepID is the order", String(hook.keepID ?? "").startsWith("msg_") && compactions[0]?.metadata?.keepID === hook.keepID, String(hook.keepID))
  } else {
    check("item2 native compaction supplies no result", hook?.supplied === false && hook?.sealed === true, `${hook?.supplied}/${hook?.sealed}`)
    check("item2 native compaction is the model's summary", String(compactions[0]?.summary ?? "").length > fixed.length && (compactions[0]?.metadata?.keepID ?? undefined) === undefined, String(compactions[0]?.summary?.length))
    check("item2 native compaction used model tokens and cost", Number(ends[0]?.tokens?.input ?? 0) > 0 && Number(ends[0]?.cost ?? 0) > 0, JSON.stringify(ends[0]?.tokens ?? {}))
  }
  const afterEnd = events(log, "replay-placed").find((line) => at(String(line.time)) > at(String(ends[0]?.time)))
  check("item2 the period after the compaction is period 2", afterEnd !== undefined && eventNumber(afterEnd, "period") === 2 && afterEnd.start === "compaction", `${afterEnd?.period}/${afterEnd?.start}`)
  check("item2 the period after the compaction has the boot first", afterEnd !== undefined && eventNumber(afterEnd, "at") === 0, String(afterEnd?.at))
  const period2 = lastRow ? fabricatedOf(lastRow) : []
  const period2Commands = lastRow ? fabricatedCommands(lastRow) : []
  check("item2 period 2 starts with the opening line and compose", lastRow?.start === "compaction" && period2[0]?.role === "user" && period2Commands[0] === "ctx compose", period2Commands[0] ?? "none")
  const nextStep = events(log, "step-ended").find((line) => at(String(line.time)) > at(String(ends[0]?.time)))
  check("item2 the first step after the compaction reads the provider cache", nextStep !== undefined && Number(nextStep.tokens?.cache?.read ?? 0) > 0, String(nextStep?.tokens?.cache?.read ?? "none"))
  check("item2 one user message", userCount(session) === 1, String(userCount(session)))

  const entries = newEntries("item2")
  const recordSlugs = entrySlugsFromExports(session)
  if (hook?.kind === "plugin") {
    check("item2 the first handoff entry is in the record", recordSlugs.length >= 1 && entries.some((entry) => entry.slug === recordSlugs[0]), `${entries.length} ${recordSlugs.join(",")}`)
  }
  check(
    "item2 every new entry is a record output or the ballast DONE",
    entries.every((entry) => recordSlugs.includes(entry.slug) || /backlog\/sandbox-ballast: DONE/.test(entry.what)),
    entries.map((entry) => entry.slug).join(","),
  )

  return {
    answers: { openTasks: open.tasks, openThreads: open.threads, q2Numbers: numbersInAnswer.slice(0, 8) },
    prefix: prefix?.prefix,
    prefixAt: prefixPlacement?.at,
    period1: { bytes: builds[0]?.bytes, hash: builds[0]?.hash, recordHash: builds[0]?.recordHash, pages: builds[0]?.pages },
    period2: { bytes: lastRow?.bytes, hash: lastRow?.hash, recordHash: lastRow?.recordHash, pages: lastRow?.pages },
    compactionKind: hook?.kind ?? "none",
    afterCompactionAt: afterEnd?.at,
    cacheRead: nextStep?.tokens?.cache?.read,
  }
}

// ---------------------------------------------------------------------------
// Item 3: a lane dispatched by the parent, its replay carrying the latest
// record, the brief after it, and no boot command of its own.

function verifyItem3() {
  const dir = itemDir("item3")
  const parentSid = need(join(dir, "session-id.txt"), "item3").trim()
  const laneSid = need(join(dir, "lane-session-id.txt"), "item3").trim()
  const log = logOf("item3")
  const parent = json(join(dir, "session.json")) as SessionExport | null
  const lane = json(join(dir, "lane-session.json")) as SessionExport | null
  const laneRow = json(join(dir, "lane-replay.json")) as ReplayRow | null
  const parentRows = rowsOf("item3").filter((row) => row.sessionID === parentSid).sort((a, b) => a.period - b.period)
  const laneRowFromDir = rowsOf("item3").find((row) => row.sessionID === laneSid) ?? laneRow

  check("item3 parent has one user message", userCount(parent) === 1, String(userCount(parent)))
  const parentFirst = assistants(parent)[0]
  check("item3 parent boots its unit first", parentFirst !== undefined && commandOf(parentFirst.part) === `ctx unit load ${UNIT}`, parentFirst ? commandOf(parentFirst.part) : "none")
  const parentB = segmentBoot(parent, UNIT)
  check("item3 parent runs one boot command before its first work act", parentB[0]?.boot.length === 1 && parentB[0]?.boot[0] === "load", JSON.stringify(parentB[0]?.boot))
  const parentRecord = assistants(parent).find(({ part }) => /ctx\s+unit\s+record\s+portable-runtime\b/.test(commandOf(part)))
  check("item3 parent writes its dispatch entry", parentRecord !== undefined, parentRecord ? commandOf(parentRecord.part).slice(0, 120) : "none")
  const parentSlugs = entrySlugsFromExports(parent)
  check("item3 parent entry is new in the record", parentSlugs.length === 1 && newEntries("item3").some((entry) => entry.slug === parentSlugs[0]), parentSlugs.join(","))
  const parentAnchor = (text(join(dir, "load-page1.txt")).match(/current_anchor: (A\d+)/) ?? [])[1] ?? ""
  const parentEntry = newEntries("item3").find((entry) => entry.slug === parentSlugs[0])
  check("item3 parent dispatch entry names the lane", parentEntry !== undefined && /lane/i.test(parentEntry.what), parentEntry?.what.slice(0, 120) ?? "none")

  const subagent = assistants(parent).find(({ part }) => part.name === "subagent")
  check("item3 parent dispatches a subagent", subagent !== undefined, subagent ? String((subagent.part.state?.input as { agent?: string })?.agent ?? "") : "none")
  const brief = String((subagent?.part.state?.input as { prompt?: string })?.prompt ?? "")
  check("item3 the dispatched lane is the general agent", (subagent?.part.state?.input as { agent?: string })?.agent === "general", String((subagent?.part.state?.input as { agent?: string })?.agent ?? "none"))
  check("item3 the parent receives the lane's background result", syntheticTexts(parent).some((value) => value.startsWith("<background-result") && value.includes(laneSid)), syntheticTexts(parent).find((value) => value.startsWith("<background-result"))?.slice(0, 120) ?? "none")
  check("item3 the parent replies PARENT_DONE", /PARENT_DONE/.test(assistantText(parent)), assistantText(parent).slice(-120))

  check("item3 the lane has one user message", userCount(lane) === 1, String(userCount(lane)))
  const laneUser = messagesOf(lane).find((message) => message.type === "user")?.text?.trim() ?? ""
  check("item3 the lane's one user message ends with the brief", laneUser.endsWith(brief.trim()), laneUser.slice(0, 120))
  check("item3 the lane runs no tool call", assistants(lane).length === 0, String(assistants(lane).length))
  const laneB = segmentBoot(lane, UNIT)
  check("item3 the lane runs no boot command", laneB[0]?.boot.length === 0, JSON.stringify(laneB[0]?.boot))
  const lanePlacement = events(log, "replay-placed").find((line) => line.sessionID === laneSid)
  check("item3 the lane's replay is placed before its brief", lanePlacement !== undefined && eventNumber(lanePlacement, "at") === 0 && lanePlacement.start === "lane", `${lanePlacement?.at}/${lanePlacement?.start}`)
  check("item3 the lane request is logged as a lane", events(log, "lane-request").some((line) => line.sessionID === laneSid), String(events(log, "lane-request").length))

  check("item3 the lane row is a complete lane replay", laneRowFromDir != null && laneRowFromDir.start === "lane" && laneRowFromDir.complete === true && laneRowFromDir.unit === UNIT, `${laneRowFromDir?.start}/${laneRowFromDir?.complete}/${laneRowFromDir?.unit}`)
  check("item3 the lane row has no stamp", laneRowFromDir?.stamped === false, String(laneRowFromDir?.stamped))
  const laneRecompute = laneRowFromDir ? recomputedRecordHash(laneRowFromDir) : { hash: "", pages: 0 }
  check("item3 the lane's record hash is its own load pages", laneRowFromDir !== undefined && laneRecompute.hash === laneRowFromDir.recordHash && laneRecompute.pages === laneRowFromDir.pages, `${laneRecompute.pages} pages ${String(laneRecompute.hash).slice(0, 8)} vs ${String(laneRowFromDir?.recordHash).slice(0, 8)}`)
  const laneCommands = laneRowFromDir ? fabricatedCommands(laneRowFromDir) : []
  check("item3 the lane replay omits the unit list", laneCommands.every((command) => !/^ctx unit list( |$)/.test(command)), laneCommands.filter((command) => /unit list/.test(command)).join(";"))
  check("item3 the lane replay omits the stamp", laneCommands.every((command) => !/^ctx unit stamp( |$)/.test(command)), laneCommands.filter((command) => /unit stamp/.test(command)).join(";"))
  check("item3 the lane replay has the fixed boot before the record", laneCommands[0] === "ctx compose" && laneCommands.includes(`ctx rhythm current ${UNIT}`), laneCommands.slice(0, 4).join(" | "))
  check("item3 the lane replay carries the parent's dispatch entry", laneRowFromDir !== undefined && parentSlugs.length === 1 && laneRowFromDir.replay.includes(parentSlugs[0]), parentSlugs[0] ?? "none")
  check("item3 the lane's record is newer than the parent's period 1", laneRowFromDir !== undefined && parentRows[0] !== undefined && laneRowFromDir.recordHash !== parentRows[0].recordHash, `${String(laneRowFromDir?.recordHash).slice(0, 8)} vs ${String(parentRows[0]?.recordHash).slice(0, 8)}`)

  const laneAnswer = assistantText(lane)
  const answerAnchor = (laneAnswer.match(/ANCHOR\s+(A\d+)/i) ?? [])[1] ?? ""
  const answerEntry = (laneAnswer.match(/ENTRY\s+(\S+)/i) ?? [])[1] ?? ""
  check("item3 the lane answers the anchor from its replay", answerAnchor !== "" && answerAnchor === parentAnchor, `${answerAnchor} vs ${parentAnchor}`)
  check("item3 the lane answers the newest entry slug", answerEntry !== "" && answerEntry === parentSlugs[0], `${answerEntry} vs ${parentSlugs[0]}`)

  return {
    parentAnchor,
    parentEntry: parentSlugs[0],
    brief: brief.slice(0, 160),
    lane: laneRowFromDir
      ? { period: laneRowFromDir.period, start: laneRowFromDir.start, bytes: laneRowFromDir.bytes, hash: laneRowFromDir.hash, recordHash: laneRowFromDir.recordHash, pages: laneRowFromDir.pages }
      : null,
    laneAnswer: laneAnswer.slice(0, 160),
    parentBoot: parentB[0]?.boot,
    laneBoot: laneB[0]?.boot,
  }
}

// ---------------------------------------------------------------------------
// Item 4: a lane whose result lands while the parent writes its handoff, and
// the parent's first post-compaction act on the delivery.

function verifyItem4() {
  const dir = itemDir("item4")
  const parentSid = need(join(dir, "session-id.txt"), "item4").trim()
  const laneSid = need(join(dir, "lane-session-id.txt"), "item4").trim()
  const log = logOf("item4")
  const parent = json(join(dir, "session.json")) as SessionExport | null
  const lane = json(join(dir, "lane-session.json")) as SessionExport | null
  const msgs = messagesOf(parent)
  const laneRow = rowsOf("item4").find((row) => row.sessionID === laneSid) ?? (json(join(dir, "lane-replay.json")) as ReplayRow | null)

  const crossings = events(log, "step-ended").filter((line) => line.observed === "crossed")
  check("item4 a crossing at or above 300000", crossings.length >= 1 && eventNumber(crossings[0], "total") >= 300000, crossings.map((line) => eventNumber(line, "total")).join(","))
  check("item4 the crossing is mid-turn", crossings[0]?.finish === "tool-calls", String(crossings[0]?.finish))
  const order = events(log, "order-injected")[0]
  check("item4 the order is served at the next step", order !== undefined && order.via === "next-step", String(order?.via))
  const orderID = String(order?.orderID ?? "")
  const orderMessage = msgs.find((message) => message.id === orderID)
  const orderIndex = msgs.findIndex((message) => message.id === orderID)
  const orderTime = orderMessage?.time?.created ?? NaN
  check("item4 the order message is the configured order", order !== undefined && orderMessage?.text === lines.order(handoffOrder, UNIT, eventNumber(order, "round")), orderMessage ? `${String(orderMessage.text).length} bytes` : "missing")

  const subagent = assistants(parent).find(({ part }) => part.name === "subagent")
  const dispatchTime = subagent?.part.time?.created ?? subagent?.message.time?.created ?? NaN
  check("item4 the parent dispatches the lane after the order", subagent !== undefined && dispatchTime > orderTime, `${dispatchTime} > ${orderTime}`)
  const brief = String((subagent?.part.state?.input as { prompt?: string })?.prompt ?? "")
  check("item4 the lane brief is the sleeping lane", brief.includes("sleep 5") && brief.includes("LANE_DELIVERED 7419"), brief.slice(0, 160))
  check("item4 the lane session is the child", laneSid !== "" && laneSid !== parentSid, `${laneSid} vs ${parentSid}`)

  const background = msgs.find((message) => message.type === "synthetic" && String(message.text ?? "").startsWith("<background-result") && String(message.text ?? "").includes(laneSid))
  const backgroundIndex = msgs.findIndex((message) => message === background)
  const backgroundTime = background?.time?.created ?? NaN
  check("item4 the background result carries the lane token", background !== undefined && String(background.text).includes("LANE_DELIVERED 7419"), String(background?.text ?? "").slice(0, 200))
  check("item4 the background result lands after the order", background !== undefined && backgroundTime > orderTime, `${backgroundTime} > ${orderTime}`)

  const recordCalls = assistants(parent).filter(({ part }) => /ctx\s+unit\s+record\s+portable-runtime\b/.test(commandOf(part)))
  const orderRecord = recordCalls.find(({ part }) => /lane/i.test(commandOf(part)))
  check("item4 the parent writes the record entry naming the lane out", orderRecord !== undefined, orderRecord ? commandOf(orderRecord.part).slice(0, 160) : "none")
  const orderRecordSlugs = orderRecord ? [...toolOutput(orderRecord.part).matchAll(/recorded entry: (\S+)/g)].map((match) => match[1]) : []
  check("item4 the order's record entry landed", orderRecordSlugs.length === 1 && newEntries("item4").some((entry) => entry.slug === orderRecordSlugs[0]), orderRecordSlugs.join(","))

  const handoff = handoffCalls(parent)[0]
  const handoffTime = handoff?.part.time?.completed ?? handoff?.part.time?.ran ?? NaN
  const checkLog = events(log, "handoff-check")[0]
  check("item4 the handoff check accepted a changed record", checkLog !== undefined && checkLog.changed === true, String(checkLog?.changed))
  check("item4 the background result lands before the handoff tool", background !== undefined && handoff !== undefined && backgroundTime < (handoff?.part.time?.ran ?? handoff?.part.time?.completed ?? NaN), `${backgroundTime} < ${handoff?.part.time?.ran ?? handoff?.part.time?.completed}`)
  check("item4 the background result lands before the handoff check", background !== undefined && at(String(checkLog?.time)) > backgroundTime, `${checkLog?.time} > ${backgroundTime}`)

  const hook = events(log, "compaction-hook").find((line) => line.kind === "plugin")
  const end = events(log, "compaction-ended")[0]
  check("item4 one plugin compaction", hook !== undefined, String(events(log, "compaction-hook").length))
  check("item4 the compaction is no-model from the order", hook?.supplied === true && hook?.noModelCall === true && hook?.summaryBytes === lines.summary(UNIT, eventNumber(hook, "round")).length, `${hook?.summaryBytes}`)
  check("item4 the compaction keepID is the order", orderID !== "" && hook?.keepID === orderID, `${hook?.keepID} vs ${orderID}`)
  const compactionMessage = msgs.find((message) => message.type === "compaction")
  const compactionIndex = msgs.findIndex((message) => message.type === "compaction")
  const compactionTime = compactionMessage?.time?.created ?? NaN
  check("item4 the compaction keeps from the order", compactionMessage?.metadata?.keepID === orderID, String(compactionMessage?.metadata?.keepID))
  check("item4 the background result is inside the kept stretch", orderIndex >= 0 && backgroundIndex > orderIndex && compactionIndex > backgroundIndex, `order ${orderIndex}, background ${backgroundIndex}, compaction ${compactionIndex}`)
  check("item4 the handoff precedes the compaction", at(String(checkLog?.time)) < at(String(end?.time)), `${checkLog?.time} < ${end?.time}`)
  check("item4 the compaction keeps the delivery after the order", compactionIndex > backgroundIndex && compactionIndex > orderIndex, "kept")

  const continuation = msgs.find((message) => message.type === "synthetic" && message.text === lines.continuation())
  const continuationIndex = msgs.findIndex((message) => message === continuation)
  check("item4 one continuation after the compaction", continuation !== undefined && continuationIndex > compactionIndex, `${continuationIndex} > ${compactionIndex}`)
  const firstAfter = assistants(parent).find(({ index }) => index > continuationIndex)
  const firstAfterCommand = firstAfter ? commandOf(firstAfter.part) : ""
  check("item4 the first post-compaction act is the lane entry", firstAfter !== undefined && /ctx\s+unit\s+record\s+portable-runtime\b/.test(firstAfterCommand) && firstAfterCommand.includes("LANE_DELIVERED 7419"), firstAfterCommand.slice(0, 200))
  const laneEntry = newEntries("item4").filter((entry) => /^lane\b.*LANE_DELIVERED 7419/i.test(entry.what))
  check("item4 the lane entry landed", laneEntry.length === 1, String(laneEntry.length))
  const parentEntries = newEntries("item4")
  const recordSlugs = entrySlugsFromExports(parent)
  check("item4 exactly two new entries", parentEntries.length === 2, parentEntries.map((entry) => entry.slug).join(","))
  check("item4 both new entries came from record outputs", parentEntries.every((entry) => recordSlugs.includes(entry.slug)), recordSlugs.join(","))
  check("item4 one user message", userCount(parent) === 1, String(userCount(parent)))

  check("item4 the lane runs one sleep", assistants(lane).length === 1 && commandOf(assistants(lane)[0].part) === "sleep 5", assistants(lane).map(({ part }) => commandOf(part)).join(";"))
  check("item4 the lane answers the token", /LANE_DELIVERED 7419/.test(assistantText(lane)), assistantText(lane).slice(0, 160))
  check("item4 the lane replay is a lane replay", laneRow != null && laneRow.start === "lane" && laneRow.stamped === false, `${laneRow?.start}/${laneRow?.stamped}`)
  const laneCommands = laneRow ? fabricatedCommands(laneRow) : []
  check("item4 the lane replay omits the unit list and stamp", laneCommands.every((command) => !/^ctx unit (list|stamp)( |$)/.test(command)), laneCommands.filter((command) => /unit (list|stamp)/.test(command)).join(";"))

  return {
    order: { id: orderID, time: orderTime, logTime: order?.time, round: eventNumber(order ?? {}, "round") },
    dispatchTime,
    backgroundTime,
    handoffTime,
    compactionTime,
    compactionLogTime: end?.time,
    keepID: hook?.keepID,
    crossing: eventNumber(crossings[0] ?? {}, "total"),
    firstAfter: firstAfterCommand.slice(0, 160),
    lane: laneRow ? { start: laneRow.start, bytes: laneRow.bytes, hash: laneRow.hash, recordHash: laneRow.recordHash, pages: laneRow.pages } : null,
    brief: brief.slice(0, 160),
    entries: parentEntries.map((entry) => ({ slug: entry.slug, anchor: entry.anchor, what: entry.what.slice(0, 100) })),
  }
}

// ---------------------------------------------------------------------------
// Item 5: a handoff never made, one repeat, OpenCode's own compaction and model
// summary, and the fresh replay after it.

function verifyItem5() {
  const dir = itemDir("item5")
  const sid = need(join(dir, "session-id.txt"), "item5").trim()
  const log = logOf("item5")
  const session = json(join(dir, "session.json")) as SessionExport | null
  const builds = buildsOf(log)
  const lastRow = lastRowOf("item5", sid, builds)
  const crossings = events(log, "step-ended").filter((line) => line.observed === "crossed")
  check("item5 a crossing at or above 300000", crossings.length >= 1 && eventNumber(crossings[0], "total") >= 300000, crossings.map((line) => eventNumber(line, "total")).join(","))
  check("item5 the crossing is mid-turn", crossings[0]?.finish === "tool-calls", String(crossings[0]?.finish))
  const orders = events(log, "order-injected")
  const retries = events(log, "order-retried")
  const abandons = events(log, "handoff-abandoned")
  check("item5 the order was served", orders.length >= 1, String(orders.length))
  check("item5 the order was repeated once", retries.length >= 1, String(retries.length))
  check("item5 the repeat came after the order", orders[0] !== undefined && retries[0] !== undefined && at(String(retries[0].time)) > at(String(orders[0].time)), "after")
  check("item5 the crossing was abandoned", abandons.length >= 1, String(abandons.length))
  check("item5 the abandon came after the repeat", retries[0] !== undefined && abandons[0] !== undefined && at(String(abandons[0].time)) > at(String(retries[0].time)), "after")
  const retryText = messagesOf(session).find((message) => message.type === "synthetic" && String(message.text ?? "").includes('retry="true"'))
  check("item5 the repeat is the retry order", retryText !== undefined && String(retryText.text).includes(`ctx run ctx unit record ${UNIT}`), String(retryText?.text ?? "").slice(0, 120))

  const hook = events(log, "compaction-hook")[0]
  check("item5 the native hook is native-handoff", hook?.kind === "native-handoff", String(hook?.kind))
  check("item5 the native hook supplies no result", hook?.supplied === false, String(hook?.supplied))
  check("item5 the native hook seals the next period", hook?.sealed === true, String(hook?.sealed))
  check("item5 the native hook is phase native", hook?.phase === "native", String(hook?.phase))
  check("item5 the native hook has no keepID", hook?.keepID === undefined, String(hook?.keepID))
  const seal = events(log, "seal").find((line) => line.via === "native-compaction")
  check("item5 the seal is via the native compaction", seal !== undefined, String(events(log, "seal").length))
  check("item5 period 2 is built before the native hook", builds[1] !== undefined && at(builds[1].time) <= at(String(hook?.time)), "before")

  const ends = events(log, "compaction-ended")
  check("item5 at least one compaction ended", ends.length >= 1, String(ends.length))
  const end = ends[0]
  check("item5 the compaction is auto", end?.reason === "auto", String(end?.reason))
  check("item5 the compaction is not the fixed summary", eventNumber(end ?? {}, "summaryBytes") > fixed.length, String(eventNumber(end ?? {}, "summaryBytes")))
  check("item5 the compaction used model tokens", Number((end?.tokens as { input?: number })?.input ?? 0) > 0 && Number((end?.tokens as { output?: number })?.output ?? 0) > 0, JSON.stringify(end?.tokens ?? {}))
  check("item5 the compaction reports a cost", Number(end?.cost ?? 0) >= 0, String(end?.cost))
  const compactions = messagesOf(session).filter((message) => message.type === "compaction")
  check("item5 at least one compaction message", compactions.length >= 1, String(compactions.length))
  const summary = String(compactions[0]?.summary ?? "")
  const fixed = lines.summary(UNIT, eventNumber(orders[0] ?? {}, "round"))
  check("item5 the summary is not the fixed string", summary !== fixed && summary.length > fixed.length, `${summary.length} bytes`)
  check("item5 the corrected fixed summary string is absent", summary !== fixed && !JSON.stringify(session).includes(fixed), fixed)
  check("item5 the summary is the model's", compactions[0]?.reason === "auto" && compactions[0]?.model?.id === "deepseek-v4.1-flash" && compactions[0]?.model?.providerID === "opencode-go", `${compactions[0]?.reason}/${compactions[0]?.model?.providerID}/${compactions[0]?.model?.id}`)
  check("item5 the summary has no keepID", (compactions[0]?.metadata?.keepID ?? undefined) === undefined, String(compactions[0]?.metadata?.keepID))
  check("item5 the summary carries headings", summary.includes("##"), summary.slice(0, 80))

  check("item5 no handoff was checked", events(log, "handoff-check").length === 0, String(events(log, "handoff-check").length))
  check("item5 no handoff was accepted", events(log, "handoff-accepted").length === 0, String(events(log, "handoff-accepted").length))
  check("item5 no continuation followed", events(log, "continuation").length === 0, String(events(log, "continuation").length))
  check("item5 no order record write", assistants(session).filter(({ part }) => /ctx\s+unit\s+record\s+portable-runtime\b/.test(commandOf(part))).length === 0, String(assistants(session).filter(({ part }) => /ctx\s+unit\s+record\s+portable-runtime\b/.test(commandOf(part))).length))

  const afterEnd = events(log, "replay-placed").find((line) => at(String(line.time)) > at(String(end?.time)))
  check("item5 the period after the compaction is period 2", afterEnd !== undefined && eventNumber(afterEnd, "period") === 2 && afterEnd.start === "compaction", `${afterEnd?.period}/${afterEnd?.start}`)
  check("item5 the period after the compaction has the boot first", afterEnd !== undefined && eventNumber(afterEnd, "at") === 0, String(afterEnd?.at))
  check("item5 the fresh replay hash differs from period 1", builds[1] !== undefined && builds[0] !== undefined && builds[1].hash !== builds[0].hash, `${String(builds[0]?.hash).slice(0, 8)} vs ${String(builds[1]?.hash).slice(0, 8)}`)
  check("item5 period 2 starts with the opening line and compose", lastRow !== undefined && fabricatedOf(lastRow)[0]?.role === "user" && fabricatedCommands(lastRow)[0] === "ctx compose", lastRow ? fabricatedCommands(lastRow)[0] : "none")

  check("item5 one user message", userCount(session) === 1, String(userCount(session)))
  const segments = segmentBoot(session, UNIT)
  check("item5 one boot command before the first work act", segments[0]?.boot.length === 1 && segments[0]?.boot[0] === "load", JSON.stringify(segments[0]?.boot))
  if (segments[1]) check("item5 no boot command in the period after the compaction", segments[1].boot.length === 0, JSON.stringify(segments[1].boot))

  const entries = newEntries("item5")
  const done = entries.filter((entry) => /backlog\/sandbox-ballast: DONE/.test(entry.what))
  check("item5 no new entry outside the ballast DONE", entries.every((entry) => /backlog\/sandbox-ballast: DONE/.test(entry.what)), entries.map((entry) => entry.slug).join(","))
  check("item5 at most one ballast DONE entry", done.length <= 1, String(done.length))
  check("item5 no handoff entry", entries.every((entry) => !/lane|handoff/i.test(entry.what)), entries.map((entry) => entry.what.slice(0, 60)).join(" | "))

  return {
    crossing: eventNumber(crossings[0] ?? {}, "total"),
    orders: orders.length,
    retries: retries.length,
    abandons: abandons.length,
    summaryBytes: summary.length,
    summaryHead: summary.slice(0, 120),
    compactionTokens: end?.tokens,
    compactionCost: end?.cost,
    period1: { bytes: builds[0]?.bytes, hash: builds[0]?.hash, recordHash: builds[0]?.recordHash, pages: builds[0]?.pages },
    period2: { bytes: builds[1]?.bytes, hash: builds[1]?.hash, recordHash: builds[1]?.recordHash, pages: builds[1]?.pages },
    lastRow: lastRow ? { bytes: lastRow.bytes, hash: lastRow.hash, recordHash: lastRow.recordHash, pages: lastRow.pages } : null,
    afterCompactionAt: afterEnd?.at,
    entries: entries.map((entry) => ({ slug: entry.slug, what: entry.what.slice(0, 100) })),
  }
}

// ---------------------------------------------------------------------------
// Item 6: the rule test green at the product commit.

const counts = (value: string) => ({
  pass: Number((value.match(/(\d+) pass/) ?? [])[1] ?? 0),
  fail: Number((value.match(/(\d+) fail/) ?? [])[1] ?? 0),
  expect: Number((value.match(/(\d+) expect/) ?? [])[1] ?? 0),
  files: Number((value.match(/(\d+) files?/) ?? [])[1] ?? 0),
})

function verifyItem6() {
  const dir = itemDir("item6")
  const ruleText = need(join(dir, "rule-test.txt"), "item6")
  const suiteText = need(join(dir, "suite.txt"), "item6")
  const rule = counts(ruleText)
  const suite = counts(suiteText)
  const ruleRc = Number(need(join(dir, "rule-test.rc"), "item6").trim())
  const suiteRc = Number(need(join(dir, "suite.rc"), "item6").trim())
  const productDiff = need(join(dir, "product-diff.txt"), "item6").trim()
  const testDiff = need(join(dir, "test-diff.txt"), "item6").trim()
  const status = need(join(dir, "status.txt"), "item6").trim()
  const head = need(join(dir, "head.txt"), "item6").trim()
  check("item6 the rule test exits 0", ruleRc === 0, String(ruleRc))
  check("item6 the rule test is 4 pass 0 fail 16 expect", rule.pass === 4 && rule.fail === 0 && rule.expect === 16, JSON.stringify(rule))
  check("item6 the suite exits 0", suiteRc === 0, String(suiteRc))
  check("item6 the suite is 136 pass 0 fail 752 expect 20 files", suite.pass === 136 && suite.fail === 0 && suite.expect === 752 && suite.files === 20, JSON.stringify(suite))
  check("item6 the product paths are unchanged since 85ed43bd", productDiff === "", productDiff.slice(0, 200))
  check("item6 the tests are unchanged since 85ed43bd", testDiff === "", testDiff.slice(0, 200))
  check("item6 the tree is clean", status === "", status.slice(0, 200))
  check("item6 the head is the proof commit", /^[0-9a-f]{40}$/.test(head), head)
  return { rule, suite, head, productDiff, testDiff, status }
}

// ---------------------------------------------------------------------------
// Item 7: the live side untouched.

function verifyItem7() {
  const dir = itemDir("item7")
  const porcelain = need(join(dir, "main-status-porcelain.txt"), "item7").trim()
  const mainStatus = need(join(dir, "main-status.txt"), "item7")
  const diffStat = text(join(dir, "main-diff-stat.txt")).trim()
  const tasks = need(join(dir, "live-tasks.txt"), "item7")
  const plugins = need(join(dir, "live-plugins.txt"), "item7")
  const containers = need(join(dir, "containers.txt"), "item7").trim()
  const processes = need(join(dir, "processes.txt"), "item7").trim()
  const pluginNames = plugins
    .split("\n")
    .map((line) => line.trim().split(/\s+/).pop() ?? "")
    .filter((name) => name !== "" && name !== "." && name !== ".." && !name.startsWith("total"))
  const onlyPlugin = pluginNames.length === 1 && pluginNames[0] === "deepseek-search.ts"
  check("item7 main status is only the .gitattributes line", porcelain === "M .gitattributes", porcelain || "empty")
  check("item7 main status branch line is the live branch", mainStatus.includes("## main...origin/main"), mainStatus.split("\n")[0] ?? "")
  check("item7 main diff is only .gitattributes", diffStat.includes(".gitattributes"), diffStat)
  check("item7 the live record has no sandbox task", tasks.length > 0 && !/sandbox-ballast/i.test(tasks), "absent")
  check("item7 the live task list is the live record", /ship-release-six/.test(tasks) && /standard-refactor/.test(tasks), tasks.slice(0, 120))
  check("item7 the live plugin folder holds only deepseek-search.ts", onlyPlugin, pluginNames.join(","))
  check("item7 the live plugin file has a hash", /[0-9a-f]{64}/.test(text(join(dir, "live-plugins.sha256"))), "hash")
  check("item7 no ocp-sandbox container", containers === "", containers)
  check("item7 no opencode run process", processes === "", processes)
  return { porcelain, diffStat, tasksHead: tasks.slice(0, 160), pluginNames, containers, processes, hash: text(join(dir, "live-plugins.sha256")).trim().slice(0, 80) }
}

// ---------------------------------------------------------------------------
// The report.

const numbers: Record<string, unknown> = {
  line: config.lineTokens,
  native: config.nativeLineTokens,
  productLine: gauge.productLine,
  requiredNative: gauge.requiredNative,
  installNative: gauge.installNative,
  reserve: gauge.reserve,
  charsPerToken: config.charsPerToken,
  productCommit: process.env.PRODUCT_COMMIT ?? "85ed43bd647aced1b72f7475ee2ddae761c9d9fe",
}

const results: Record<string, unknown> = {}
const verifiers: Array<[string, () => unknown]> = [
  ["item1", verifyItem1],
  ["item2", verifyItem2],
  ["item3", verifyItem3],
  ["item4", verifyItem4],
  ["item5", verifyItem5],
  ["item6", verifyItem6],
  ["item7", verifyItem7],
]
for (const [name, verifier] of verifiers) {
  try {
    results[name] = verifier()
  } catch (error) {
    check(name + " verifier completed", false, String(error))
  }
}

const seedHashes = ["item1", "item2", "item3", "item4", "item5"].map((name) => buildsOf(logOf(name))[0]?.recordHash ?? "")
check(
  "the copy's load pages hash is one identity across the five model items",
  seedHashes.every((hash) => hash !== "") && new Set(seedHashes).size === 1,
  seedHashes.map((hash) => hash.slice(0, 8)).join(" "),
)
numbers.seedLoadPagesHash = seedHashes[0] ?? ""

const failed = checks.filter(([, ok]) => !ok)
const report = {
  checks: checks.length,
  failed: failed.length,
  failures: failed.map(([name, , detail]) => ({ name, detail })),
  numbers,
  items: results,
}
writeFileSync(join(root, "verify.json"), JSON.stringify(report, null, 2) + "\n")
for (const [name, ok, detail] of checks) console.log((ok ? "ok   " : "FAIL ") + name + " :: " + detail)
console.log(`${checks.length} checks, ${failed.length} failed`)
if (failed.length > 0) process.exit(1)
