/**
 * The model proof's own count, recomputed from the exported session and the
 * plugin log of one arm. It counts every plugin compaction, every agent tool
 * call after a compaction that is a boot step, and quotes the reasoning of the
 * assistant message that made each such call, word for word from the export.
 *
 * The boot set is the task's: ctx compose, a law file read, the configuration,
 * the help, a unit list, a rhythm, a unit load, and the workspace boot commands
 * (docs query). The replay's other steps (git status, ctx unit stamp) are named
 * separately when the agent runs one; they are not part of the boot count.
 *
 *   bun harness-plugins/proof/recompute-arm.ts <arm item dir>
 */
import { createHash } from "node:crypto"
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { basename, dirname, join, resolve } from "node:path"

const dir = resolve(process.argv[2] ?? "")
if (process.argv[2] === undefined || !existsSync(join(dir, "plugin.log"))) {
  console.error("usage: bun harness-plugins/proof/recompute-arm.ts <arm item dir>")
  process.exit(2)
}

const read = (name: string) => (existsSync(join(dir, name)) ? readFileSync(join(dir, name), "utf8") : "")
const json = (name: string): unknown => {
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
const config = (json("config.json") ?? {}) as Record<string, unknown>
const unit = String(config.unit ?? "")
const line = Number(config.lineTokens ?? 0)
const native = Number(config.nativeLineTokens ?? 0)
const reserve = 47500
const events = (name: string) => log.filter((entry) => entry.event === name)
const number = (value: unknown) => Number(value ?? 0)

interface ToolPart {
  type?: string
  name?: string
  state?: { input?: Record<string, unknown>; content?: Array<{ text?: string }>; metadata?: Record<string, unknown> }
}
interface Part {
  type?: string
  text?: string
  name?: string
  state?: { input?: Record<string, unknown>; content?: Array<{ text?: string }> }
}
interface Message {
  id?: string
  type?: string
  text?: string
  summary?: string
  reason?: string
  content?: Part[]
  time?: { created?: number }
  metadata?: Record<string, unknown>
}
interface Session {
  info?: { id?: string }
  messages?: Message[]
}
const session = (json("session.json") ?? {}) as Session
const messages = session.messages ?? []
const sessionID = String(session.info?.id ?? read("session-id.txt").trim())
const textOf = (message: Message, wanted: string) =>
  (message.content ?? []).filter((part) => part.type === wanted && typeof part.text === "string").map((part) => part.text as string).join("\n")

// The command position's head, after environment assignments and the wrapper
// prefixes the session uses (ctx run, env, command, time, nohup, sudo).
const WRAPPERS = new Set(["env", "command", "time", "nohup", "sudo"])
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
const tokenize = (segment: string): string[] => {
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
const strip = (input: string[]): string[] => {
  let tokens = [...input]
  for (let depth = 0; depth < 6; depth++) {
    while (tokens.length > 0 && /^[A-Za-z_][A-Za-z0-9_]*=/.test(tokens[0])) tokens = tokens.slice(1)
    if (tokens.length === 0) return tokens
    const head = tokens[0].split("/").pop()
    if (head === "ctx" && tokens[1] === "run") {
      tokens = tokens.slice(2)
      if (tokens[0] === "--") tokens = tokens.slice(1)
      continue
    }
    if (head !== undefined && WRAPPERS.has(head)) {
      if (head === "command" && (tokens[1] === "-v" || tokens[1] === "-V")) return []
      const options = tokens[1]?.startsWith("-") ? 1 : 0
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
  | "rhythmCurrent"
  | "load"
  | "docsIndex"
  | "conventions"
  | "status"
  | "stamp"
const classify = (command: string, target: string): BootKind | null => {
  for (const segment of splitSegments(command)) {
    const tokens = strip(tokenize(segment))
    if (tokens.length === 0) continue
    const head = tokens[0].split("/").pop()
    if (head === "ctx") {
      if (tokens[1] === "compose") return "compose"
      if (tokens[1] === "config" && tokens[2] === "load") return "config"
      if (tokens[1] === "help" && tokens[2] === "--all") return "help"
      if (tokens[1] === "unit" && tokens[2] === "list") return "unitList"
      if (tokens[1] === "rhythm" && tokens[2] === "list") return "rhythmList"
      if (tokens[1] === "unit" && tokens[2] === "load" && tokens[3] === target) return "load"
      if (tokens[1] === "rhythm" && tokens[2] === "current" && tokens[3] === target) return "rhythmCurrent"
      if (tokens[1] === "unit" && tokens[2] === "stamp" && tokens[3] === target) return "stamp"
      if (tokens[1] === "docs" && tokens[2] === "query" && tokens[3] === "--index") return "docsIndex"
      if (tokens[1] === "docs" && tokens[2] === "query" && tokens[3] === "workspace" && tokens[4] === "conventions") return "conventions"
      continue
    }
    if (head === "cat") {
      const args = tokens.slice(1)
      if (args.some((arg) => arg.endsWith("AGENTS.generated.md"))) return "law"
      if (args.some((arg) => arg.endsWith("AGENTS.workspace.md"))) return "workspace"
      if (args.some((arg) => arg.endsWith("AGENTS.local.md"))) return "local"
      if (args.some((arg) => arg.endsWith("AGENTS.md"))) return "law"
      continue
    }
    if (head === "git" && tokens[1] === "status") return "status"
  }
  return null
}
const BOOT_KINDS = new Set<BootKind>([
  "compose",
  "law",
  "workspace",
  "local",
  "config",
  "help",
  "unitList",
  "rhythmList",
  "rhythmCurrent",
  "load",
  "docsIndex",
  "conventions",
])

interface Call {
  messageIndex: number
  message: Message
  command: string
  kind: BootKind | null
}
const calls: Call[] = messages.flatMap((message, messageIndex) =>
  (message.content ?? [])
    .filter((part): part is ToolPart => part.type === "tool")
    .map((part) => ({
      messageIndex,
      message,
      command: String(part.state?.input?.command ?? ""),
      kind: classify(String(part.state?.input?.command ?? ""), unit),
    })),
)

const reasoningOf = (message: Message): string => {
  const reasoning = textOf(message, "reasoning").trim()
  if (reasoning !== "") return reasoning
  const text = textOf(message, "text").trim()
  if (text !== "") return text
  return ""
}

const compactionIndexes = messages.map((message, index) => (message.type === "compaction" ? index : -1)).filter((index) => index >= 0)
const boots: Array<{
  afterCompaction: number
  compactionIndex: number
  messageIndex: number
  command: string
  kind: BootKind
  reasoning: string
  reasoningSource: "message" | "previous" | "earlier" | "none"
}> = []
compactionIndexes.forEach((compactionIndex, segment) => {
  const next = compactionIndexes[segment + 1] ?? messages.length
  for (const call of calls) {
    if (call.messageIndex <= compactionIndex || call.messageIndex >= next) continue
    if (call.kind === null || !BOOT_KINDS.has(call.kind)) continue
    let reasoning = reasoningOf(call.message)
    let source: "message" | "previous" | "earlier" | "none" = reasoning === "" ? "none" : "message"
    if (reasoning === "") {
      for (let back = 1; back <= 5 && reasoning === ""; back++) {
        const previous = messages[call.messageIndex - back]
        if (previous?.type !== "assistant") continue
        reasoning = reasoningOf(previous)
        if (reasoning !== "") source = back === 1 ? "previous" : "earlier"
      }
    }
    boots.push({
      afterCompaction: segment + 1,
      compactionIndex,
      messageIndex: call.messageIndex,
      command: call.command,
      kind: call.kind,
      reasoning,
      reasoningSource: source,
    })
  }
})

const nonBootAfter = compactionIndexes.flatMap((compactionIndex, segment) => {
  const next = compactionIndexes[segment + 1] ?? messages.length
  return calls
    .filter((call) => call.messageIndex > compactionIndex && call.messageIndex < next && call.kind !== null && !BOOT_KINDS.has(call.kind))
    .map((call) => ({ afterCompaction: segment + 1, command: call.command, kind: call.kind }))
})

const lawReads = boots.filter((boot) => boot.kind === "law" || boot.kind === "workspace" || boot.kind === "local")

const compactions = {
  messages: messages.filter((message) => message.type === "compaction").length,
  pluginHooks: events("compaction-hook").filter((entry) => entry.kind === "plugin").length,
  nativeHooks: events("compaction-hook").filter((entry) => entry.kind !== "plugin").length,
  orders: events("order-injected").length + events("order-retried").length,
  handoffsAccepted: events("handoff-accepted").length,
  continuations: events("continuation").length,
  periods: events("replay-built").length,
  stamps: events("stamp").length,
}
const builds = events("replay-built").map((entry) => ({
  period: number(entry.period),
  start: String(entry.start ?? ""),
  bytes: number(entry.bytes),
  tokens: Math.ceil(number(entry.bytes) / Number(config.charsPerToken ?? 3.74)),
  recordHash: String(entry.recordHash ?? ""),
  prefix: entry.prefix === undefined ? null : number(entry.prefix),
}))
const prompt = read("prompt.txt")
const resume = read("prompt-2.txt")
const messagesSent = Number(read("messages.txt").trim() || "0")
const meta = Object.fromEntries(
  read("meta.txt")
    .trim()
    .split("\n")
    .filter((line) => line.includes(": "))
    .map((line) => [line.slice(0, line.indexOf(": ")), line.slice(line.indexOf(": ") + 2)]),
)

const checks: Array<[string, boolean, string]> = []
const check = (name: string, ok: boolean, detail: string) => checks.push([name, ok, detail])
check("the session export exists", messages.length > 0, String(messages.length))
check("the plugin log names the unit", unit !== "", unit || "missing")
check("the session has a user message carrying the work", messages.some((message) => message.type === "user"), String(messages.filter((message) => message.type === "user").length))
check("the arm reached thirty plugin compactions", compactions.pluginHooks >= 30, String(compactions.pluginHooks))
check("the export carries thirty compaction messages", compactions.messages >= 30, String(compactions.messages))
check("the native compaction line is above the line plus the reserve", native >= line + reserve, `${native} >= ${line}+${reserve}`)
check(
  "every period's replay plus the reserve stays below the line",
  builds.length > 0 && builds.every((build) => build.tokens + reserve < line),
  builds.map((build) => `${build.period}:${build.tokens}+${reserve}<${line}`).join(","),
)
check("the line is above the measured replay with the reserve", builds.every((build) => build.tokens + reserve < line), String(line))
check("no replay was refused as too heavy", events("too-heavy").length === 0, String(events("too-heavy").length))
check("no session was held", events("guard-held").length === 0, String(events("guard-held").length))
for (const boot of boots) check(`boot after compaction ${boot.afterCompaction} names its reasoning`, boot.reasoning !== "", `${boot.reasoningSource}: ${boot.command.slice(0, 80)}`)
if (messages.some((message) => message.type === "compaction")) {
  check("the boots count is recomputed from the export", true, String(boots.length))
}

const failed = checks.filter(([, ok]) => !ok)
const report = {
  dir,
  unit,
  sessionID,
  line,
  native,
  reserve,
  messages: messages.length,
  userMessages: messages.filter((message) => message.type === "user").length,
  messagesSent,
  prompt: { bytes: Buffer.byteLength(prompt), sha256: createHash("sha256").update(prompt, "utf8").digest("hex") },
  meta,
  compactions,
  builds,
  bootsAfterCompaction: boots.length,
  boots,
  nonBootReplaySteps: nonBootAfter,
  lawReads: lawReads.length,
  checks: checks.length,
  failed: failed.length,
  failures: failed.map(([name, , detail]) => ({ name, detail })),
  config: { unit, line, native, watchOnly: config.watchOnly, bootCommands: config.bootCommands },
  recordDigest: read("seed.txt").match(/([0-9a-f]{40})/)?.[1] ?? "",
  resumeBytes: Buffer.byteLength(resume),
}

const outDir = process.env.RECOMPUTE_OUT ?? join(dirname(dir), "recompute")
mkdirSync(outDir, { recursive: true })
const outFile = join(outDir, basename(dir) + ".json")
writeFileSync(outFile, JSON.stringify(report, null, 2) + "\n")
for (const [name, ok, detail] of checks) console.log((ok ? "ok   " : "FAIL ") + name + " :: " + detail)
console.log(`${checks.length} checks, ${failed.length} failed`)
console.log(`counts written to ${outFile}`)
if (failed.length > 0) process.exit(1)
