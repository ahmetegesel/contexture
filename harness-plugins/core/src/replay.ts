import { createHash } from "node:crypto"
import { CONTINUATION_LINE } from "./lines"

/**
 * The replayed boot's pure parts: the fabricated step shape, the placement of
 * a replay around the agent's own first load, the record hash, and the stored
 * period row. Nothing here runs a command or talks to OpenCode, so the no-model
 * tests hold the order, the pairing, the placement, and the hash stability
 * without a sandbox.
 */

export type StartKind = "new" | "compaction" | "lane" | "restart"

export interface RunResult {
  code: number
  stdout: string
  stderr: string
}

export interface ReplayStep {
  argv: string[]
  command: string
  code: number
  stdout: string
  stderr: string
  /** What the v2.4.1 shell tool would have shown the model for this call. */
  text: string
}

export interface ReplayMessage {
  id: string
  role: "user" | "assistant" | "tool"
  content: Array<Record<string, unknown>>
}

export interface ReplayRecord {
  version: 1
  unit: string
  period: number
  start: StartKind
  complete: boolean
  /**
   * The second version stored a fabricated boot prefix before the agent's own
   * first load and kept its message count here. New rows store 0; a row with a
   * positive count is read as it was stored, for its split placement alone.
   */
  prefix: number
  /** The exact JSON of the fabricated message array, the period's bytes. */
  replay: string
  bytes: number
  hash: string
  recordHash: string
  /**
   * The record hash taken after this period's own stamp. An adoption compares
   * it with a fresh hash, so the period's stamp is not mistaken for the agent's
   * later writes; empty when the period is not stamped or the fetch failed.
   */
  sealedHash: string
  pages: number
  steps: number
  builtAt: string
  stamped: boolean
  /** The agent's own first load call, for the suffix placement. */
  loadCall: string
  anchor: string
}

export const REPLAY_MARKER = "[plugin replay, not your own run] "

export const CALL_LINE = REPLAY_MARKER + "this call is the plugin's replay, not your own."

export const OPENING_LINE =
  "The harness has already run this period's boot. The tool calls and results below are the plugin's replay of that boot, not your own actions. Read them as the record's boot and continue from them."

export const PRE_STAMP_LINE =
  "The load pages in this replay were captured before this period's stamp; the record already includes it."

export function openingLine(stamped: boolean): string {
  return stamped ? OPENING_LINE + " " + PRE_STAMP_LINE : OPENING_LINE
}

export const replayKey = (sessionID: string) => "replay:" + sessionID

export const sha256 = (value: string) => createHash("sha256").update(value, "utf8").digest("hex")

export const commandOf = (argv: string[]) => argv.join(" ")

/** What the v2.4.1 shell tool puts in a completed call's text content. */
export const outputText = (result: RunResult) => {
  const combined = result.stdout + result.stderr
  const shown = combined === "" ? "(no output)" : combined
  return result.code === 0 ? shown : shown + "\nExit code: " + result.code
}

export const stepOf = (argv: string[], result: RunResult): ReplayStep => ({
  argv,
  command: commandOf(argv),
  code: result.code,
  stdout: result.stdout,
  stderr: result.stderr,
  text: outputText(result),
})

const pad = (n: number) => String(n).padStart(3, "0")

/**
 * A fabricated step is a real assistant tool call followed by its tool result:
 * the shell tool the session really has, one call per assistant message, its
 * result in the next tool message, with the same id on both. The opening line,
 * when the start has one, is a user message in front of the array and is part of
 * the hashed bytes. The opening line and every tool result carry the replay
 * marker, so the model reads the fabricated call as the plugin's replay and not
 * as its own.
 */
export function fabricate(steps: ReplayStep[], tag: string, opening = ""): ReplayMessage[] {
  const messages: ReplayMessage[] = []
  if (opening !== "") {
    messages.push({
      id: "msg_replay_" + tag + "_open",
      role: "user",
      content: [{ type: "text", text: opening }],
    })
  }
  steps.forEach((item, index) => {
    const call = "call_replay_" + tag + "_" + pad(index)
    messages.push({
      id: "msg_replay_" + tag + "_" + pad(index) + "a",
      role: "assistant",
      content: [
        { type: "text", text: CALL_LINE },
        { type: "tool-call", id: call, name: "shell", input: { command: item.command } },
      ],
    })
    messages.push({
      id: "msg_replay_" + tag + "_" + pad(index) + "b",
      role: "tool",
      content: [
        {
          type: "tool-result",
          id: call,
          name: "shell",
          result: { type: "text", value: REPLAY_MARKER + item.text },
        },
      ],
    })
  })
  return messages
}

export const fabricatedBytes = (messages: ReplayMessage[]) => JSON.stringify(messages)

/** One hash for the whole fabricated array, the period's replay hash. */
export const hashReplay = (messages: ReplayMessage[]) => sha256(fabricatedBytes(messages))

/** The record's hash: the load pages' own output bytes joined in page order. */
export const hashPages = (pages: string[]) => sha256(pages.join(""))

export interface Placement {
  messages: unknown[]
  at: number
  suffixAt: number | null
}

const roleOf = (message: unknown): string => {
  if (message && typeof message === "object" && typeof (message as { role?: unknown }).role === "string") {
    return (message as { role: string }).role
  }
  return ""
}

const isUser = (message: unknown) => roleOf(message) === "user"

const isToolResultFor = (message: unknown, callID: string): boolean => {
  if (roleOf(message) !== "tool") return false
  const content = (message as { content?: unknown }).content
  if (!Array.isArray(content)) return false
  return content.some((part) => {
    if (!part || typeof part !== "object") return false
    return (part as { type?: unknown }).type === "tool-result" && (part as { id?: unknown }).id === callID
  })
}

// A turn with parallel tool calls stores one tool message per result, so the
// load's result is followed by its siblings. The replay goes after the whole
// run: a splice between them orphans every result past the first.
const afterToolRun = (messages: readonly unknown[], index: number): number => {
  let at = index + 1
  while (at < messages.length && roleOf(messages[at]) === "tool") at += 1
  return at
}

/**
 * Known unit after a compaction, a restart, or in a lane: the opening line and
 * the whole replay go in front of the stored messages. A new session's completed
 * load names its call and the replay goes after that call's result, never before
 * the agent's own load. A row built by the second version still carries a
 * positive prefix, and its split placement is read as it was stored: the prefix
 * after the first user message and the rest after the load result. The function
 * never mutates the stored array.
 */
export function placeMessages(
  stored: readonly unknown[],
  fabricated: readonly ReplayMessage[],
  prefix: number,
  loadCall: string,
): Placement | null {
  if (prefix > 0) {
    const head = fabricated.slice(0, prefix)
    const tail = fabricated.slice(prefix)
    const firstUser = stored.findIndex(isUser)
    const at = firstUser < 0 ? stored.length : firstUser + 1
    const withHead = [...stored.slice(0, at), ...head, ...stored.slice(at)]
    if (tail.length === 0) return { messages: withHead, at, suffixAt: null }
    const legacyAt = withHead.findIndex((message) => isToolResultFor(message, loadCall))
    if (legacyAt < 0) return null
    const suffixAt = afterToolRun(withHead, legacyAt)
    return {
      messages: [...withHead.slice(0, suffixAt), ...tail, ...withHead.slice(suffixAt)],
      at,
      suffixAt,
    }
  }
  if (loadCall !== "") {
    const loadAt = stored.findIndex((message) => isToolResultFor(message, loadCall))
    if (loadAt < 0) return null
    const at = afterToolRun(stored, loadAt)
    return {
      messages: [...stored.slice(0, at), ...fabricated, ...stored.slice(at)],
      at,
      suffixAt: at,
    }
  }
  // A compaction's continuation is the sentence the agent obeys: the period's
  // boot follows it, so the record is below the line that names it. A restart
  // and a lane carry no continuation and keep the boot in front.
  const carries = (message: unknown, text: string): boolean => {
    if (!message || typeof message !== "object") return false
    const content = (message as { content?: unknown }).content
    if (!Array.isArray(content)) return false
    return content.some((part) => {
      if (!part || typeof part !== "object") return false
      return (part as { type?: unknown }).type === "text" && (part as { text?: unknown }).text === text
    })
  }
  let continuationAt = -1
  for (let index = stored.length - 1; index >= 0; index--) {
    if (carries(stored[index], CONTINUATION_LINE)) {
      continuationAt = index
      break
    }
  }
  if (continuationAt >= 0) {
    const at = continuationAt + 1
    return {
      messages: [...stored.slice(0, at), ...fabricated, ...stored.slice(at)],
      at,
      suffixAt: null,
    }
  }
  return { messages: [...fabricated, ...stored], at: 0, suffixAt: null }
}

/**
 * A bootCommands entry is one command line beginning with ctx. The value is
 * refused when the configuration is read, never trimmed into something else.
 */
export function bootCommandsOf(value: unknown): string[] {
  if (value === undefined) return []
  if (!Array.isArray(value)) throw new Error("bootCommands must be a list of strings")
  return value.map((item, index) => {
    if (typeof item !== "string") throw new Error("bootCommands[" + index + "] must be a string")
    const line = item.trim()
    if (!/^ctx(\s|$)/.test(line)) throw new Error("bootCommands[" + index + "] must begin with ctx: " + JSON.stringify(item))
    return line
  })
}

export function bootArgv(lines: string[]): string[][] {
  return lines.map((line) => line.trim().split(/\s+/))
}
