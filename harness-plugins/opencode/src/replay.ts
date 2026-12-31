import { mkdirSync, writeFileSync } from "node:fs"
import { isAbsolute, join } from "node:path"
import { parseLoadCommand } from "../../core/src/boot"
import { replayWeight } from "../../core/src/guard"
import {
  fabricatedBytes,
  fabricate,
  hashPages,
  hashReplay,
  OPENING_LINE,
  placeMessages,
  replayKey,
  sha256,
  stepOf,
  type Placement,
  type ReplayMessage,
  type ReplayRecord,
  type ReplayStep,
  type StartKind,
} from "../../core/src/replay"
import type { Store } from "../../core/src/session"
import type { Config } from "./config"
import type { CtxRun } from "./ctx"
import type { Log } from "./log"
import type { Session } from "./state"

/**
 * The replayed boot's OpenCode side: build a period's fabricated record load by
 * really running its commands, store the bytes and hash in plugin storage, and
 * place them around the stored messages. The replay is the unit's load pages,
 * the rhythm in force, and the tree's status; the law block in
 * the system prompt carries everything that is not a call the agent would make.
 * It never reads ctx's output beyond measuring, hashing, and placing it whole;
 * the only value it takes out of a command is its exit code.
 */

export interface ContextLike {
  sessionID: string
  messages: unknown[]
}

export interface ToolLike {
  sessionID: string
  id?: string
  tool: string
  status?: string
  codemode?: boolean
  messageID?: string
  input?: unknown
  result?: unknown
}

export interface ReplayDeps {
  directory: string
  run: CtxRun
  cat: CtxRun
  git: CtxRun
  config: Config
  log: Log
  session: Session
  store: Store
  laneParent: (sessionID: string) => string | null
  onBuilt?: (sessionID: string, record: ReplayRecord) => Promise<void>
  /** The effective line and reserve the too-heavy guard checks against. */
  limits?: () => { line: number; reserve: number }
  onRefused?: (input: {
    sessionID: string
    unit: string
    reason: "too-heavy"
    tokens: number
    reserve: number
    line: number
    bytes: number
    period: number
  }) => Promise<void>
  now?: () => Date
}

/** The stored period row plus the loop round the seal built it for. */
export type PeriodRecord = ReplayRecord & { round?: number }

export interface PlaceOptions {
  /** Keep the previously placed period active while a sealed compaction is pending. */
  keepActive?: boolean
}

export interface ReplayRuntime {
  place: (event: ContextLike, options?: PlaceOptions) => Promise<Placement | null>
  observeLoad: (event: ToolLike) => Promise<void>
  buildNext: (sessionID: string, unit: string, round?: number) => Promise<PeriodRecord | null>
  recordHash: (unit: string) => Promise<{ hash: string; pages: number } | null>
  stored: (sessionID: string) => Promise<PeriodRecord | null>
}

const START_KINDS: StartKind[] = ["new", "compaction", "lane", "restart"]

const tagOf = (sessionID: string, period: number) =>
  "p" + period + "-" + sha256(sessionID).slice(0, 8)

const commandOfInput = (input: unknown): string => {
  if (!input || typeof input !== "object") return ""
  const record = input as Record<string, unknown>
  return [record.command, record.cmd, record.code].filter((value) => typeof value === "string").join("\n")
}

/** The unit the agent asked to bootstrap, or null for any other call. */
const bootstrapOf = (event: ToolLike): string | null => {
  if (event.tool !== "unit_bootstrap") return null
  if (!event.input || typeof event.input !== "object") return null
  const unit = (event.input as { unit?: unknown }).unit
  return typeof unit === "string" && unit !== "" ? unit : null
}

const exitOf = (result: unknown): number | null => {
  if (!result || typeof result !== "object") return null
  const metadata = (result as { metadata?: unknown }).metadata
  if (!metadata || typeof metadata !== "object") return null
  const record = metadata as Record<string, unknown>
  if (typeof record.exit === "number") return record.exit
  if (record.timeout === true || record.killed === true) return 1
  return null
}

const toolCallsOf = (result: unknown): Array<Record<string, unknown>> => {
  if (!result || typeof result !== "object") return []
  const metadata = (result as { metadata?: unknown }).metadata
  if (!metadata || typeof metadata !== "object") return []
  const calls = (metadata as { toolCalls?: unknown }).toolCalls
  if (!Array.isArray(calls)) return []
  return calls.filter((call): call is Record<string, unknown> => !!call && typeof call === "object")
}

/** Whether the outer execute's structured metadata names a bootstrap of this unit. */
const ranBootstrapFor = (result: unknown, unit: string): boolean =>
  toolCallsOf(result).some((call) => {
    if (call.tool !== "unit_bootstrap") return false
    const input = call.input
    if (!input || typeof input !== "object") return false
    return (input as { unit?: unknown }).unit === unit
  })

const validRecord = (value: unknown): value is PeriodRecord => {
  if (!value || typeof value !== "object") return false
  const record = value as Record<string, unknown>
  if ("stamped" in record || "anchor" in record || "sealedHash" in record || "prefix" in record) return false
  return (
    record.version === 2 &&
    typeof record.unit === "string" &&
    typeof record.period === "number" &&
    record.period >= 1 &&
    (record.round === undefined || (typeof record.round === "number" && record.round >= 0)) &&
    typeof record.start === "string" &&
    START_KINDS.includes(record.start as StartKind) &&
    typeof record.complete === "boolean" &&
    typeof record.replay === "string" &&
    typeof record.bytes === "number" &&
    record.bytes >= 0 &&
    typeof record.hash === "string" &&
    typeof record.recordHash === "string" &&
    typeof record.pages === "number" &&
    typeof record.steps === "number" &&
    typeof record.builtAt === "string" &&
    typeof record.loadCall === "string"
  )
}

export function makeReplay(deps: ReplayDeps): ReplayRuntime {
  const { directory, run, cat, git, config, log, session, store, laneParent } = deps
  const now = deps.now ?? (() => new Date())
  const memory = new Map<string, PeriodRecord>()
  const active = new Map<string, PeriodRecord>()
  const pendingAnchors = new Map<string, { unit: string; loadCall: string }>()

  const evidence = (sessionID: string, record: ReplayRecord) => {
    if (config.evidenceDir === "") return
    try {
      const folder = isAbsolute(config.evidenceDir) ? config.evidenceDir : join(directory, config.evidenceDir)
      mkdirSync(folder, { recursive: true })
      writeFileSync(join(folder, sessionID + ".json"), JSON.stringify({ sessionID, ...record }, null, 2) + "\n")
    } catch (error) {
      log("replay-evidence-failed", { sessionID, error: String(error) })
    }
  }

  const readStored = async (sessionID: string): Promise<PeriodRecord | null> => {
    const known = memory.get(sessionID)
    if (known) return known
    let value: unknown
    try {
      value = await store.get(replayKey(sessionID))
    } catch (error) {
      log("replay-read-failed", { sessionID, error: String(error) })
      return null
    }
    if (typeof value !== "string" || value === "") return null
    let parsed: unknown
    try {
      parsed = JSON.parse(value)
    } catch {
      log("replay-malformed", { sessionID })
      return null
    }
    if (!validRecord(parsed)) {
      const legacy = typeof parsed === "object" && parsed !== null && (parsed as { version?: unknown }).version === 1
      if (legacy) log("replay-legacy-rebuilt", { sessionID, version: 1 })
      else log("replay-malformed", { sessionID })
      return null
    }
    memory.set(sessionID, parsed)
    if (!active.has(sessionID)) active.set(sessionID, parsed)
    log("replay-restored", {
      sessionID,
      unit: parsed.unit,
      period: parsed.period,
      start: parsed.start,
      complete: parsed.complete,
      hash: parsed.hash,
      bytes: Buffer.byteLength(parsed.replay),
    })
    return parsed
  }

  const save = async (
    sessionID: string,
    record: PeriodRecord,
    options: { keepActive?: boolean } = {},
  ) => {
    memory.set(sessionID, record)
    if (!options.keepActive || !active.has(sessionID)) active.set(sessionID, record)
    try {
      await store.set(replayKey(sessionID), JSON.stringify(record))
    } catch (error) {
      log("replay-write-failed", { sessionID, period: record.period, error: String(error) })
    }
    evidence(sessionID, record)
  }

  const runStep = async (argv: string[], program: "ctx" | "cat" | "git"): Promise<ReplayStep> => {
    const args = argv.slice(1)
    const result = program === "ctx" ? await run(args) : program === "cat" ? await cat(args) : await git(args)
    return stepOf(argv, result)
  }

  const runLoads = async (unit: string, purpose: "replay" | "baseline" = "replay") => {
    const steps: ReplayStep[] = []
    const pages: string[] = []
    const first = await runStep(["ctx", "unit", "load", unit], "ctx")
    steps.push(first)
    if (first.code !== 0) {
      log(purpose === "baseline" ? "record-hash-refused" : "replay-load-refused", {
        unit,
        page: 1,
        code: first.code,
        reason: "the first load page failed",
      })
      return { ok: false, steps, pages, code: first.code }
    }
    pages.push(first.stdout)
    for (let page = 2; ; page++) {
      const next = await runStep(["ctx", "unit", "load", unit, String(page)], "ctx")
      if (next.code !== 0) {
        log("replay-page-loop-end", { unit, page, code: next.code })
        break
      }
      steps.push(next)
      pages.push(next.stdout)
    }
    return { ok: true, steps, pages, code: 0 }
  }

  const runSuffix = async (unit: string) => {
    const entries: string[][] = [["ctx", "rhythm", "current", unit], ["git", "status", "-sb"]]
    const steps: ReplayStep[] = []
    for (const argv of entries) {
      const kind = argv[0] === "git" ? "git" : "ctx"
      steps.push(await runStep(argv, kind))
    }
    return steps
  }

  const logSteps = (sessionID: string, unit: string, period: number, steps: ReplayStep[], offset = 0) => {
    steps.forEach((step, index) => {
      log("replay-step", {
        sessionID,
        unit,
        period,
        index: offset + index,
        command: step.command,
        code: step.code,
        stdoutBytes: Buffer.byteLength(step.stdout),
        stdoutSha256: sha256(step.stdout),
        stderrBytes: Buffer.byteLength(step.stderr),
        textBytes: Buffer.byteLength(step.text),
      })
    })
  }

  const buildFull = async (
    sessionID: string,
    unit: string,
    kind: StartKind,
    round = 0,
  ): Promise<PeriodRecord | null> => {
    const existing = await readStored(sessionID)
    const period = existing && existing.unit === unit && kind === "compaction" ? existing.period + 1 : 1
    const loads = await runLoads(unit)
    if (!loads.ok) {
      log("replay-refused", {
        sessionID,
        unit,
        kind,
        period,
        code: loads.code,
        reason: "the first load page failed; the adapter acts on nothing for this session",
      })
      return null
    }
    const suffix = await runSuffix(unit)
    const steps = [...loads.steps, ...suffix]
    const messages = fabricate(steps, tagOf(sessionID, period), OPENING_LINE)
    const replay = fabricatedBytes(messages)
    const record: PeriodRecord = {
      version: 2,
      unit,
      period,
      round,
      start: kind,
      complete: true,
      replay,
      bytes: Buffer.byteLength(replay),
      hash: hashReplay(messages),
      recordHash: hashPages(loads.pages),
      pages: loads.pages.length,
      steps: steps.length,
      builtAt: now().toISOString(),
      loadCall: "",
    }
    logSteps(sessionID, unit, period, steps)
    log("replay-built", {
      sessionID,
      unit,
      period,
      round,
      start: kind,
      hash: record.hash,
      recordHash: record.recordHash,
      bytes: Buffer.byteLength(record.replay),
      pages: record.pages,
      steps: record.steps,
    })
    const keepActive = kind === "compaction" && existing !== null && existing.unit === unit
    await save(sessionID, record, { keepActive })
    await deps.onBuilt?.(sessionID, record)
    return record
  }

  /**
   * The agent's own first load completed. Pages 2 to the last are fabricated
   * after its real result, with the rhythm in force and the tree's status after
   * them. Nothing is placed before the load. The row names the load call so
   * every later request places the same replay after that result.
   */
  const completeNew = async (
    sessionID: string,
    unit: string,
    loadCall: string,
    kind: StartKind = "new",
  ): Promise<PeriodRecord | null> => {
    const existing = await readStored(sessionID)
    if (existing && existing.complete && existing.unit === unit) {
      log("replay-already-complete", { sessionID, unit, period: existing.period })
      return existing
    }
    // A stored period for another unit is a switch: the new unit starts at
    // period 1 and its row replaces the old unit's.
    const period = existing && existing.unit === unit ? existing.period : 1
    const loads = await runLoads(unit)
    if (!loads.ok) {
      log("replay-refused", {
        sessionID,
        unit,
        period,
        code: loads.code,
        reason: "the first load page failed; the adapter acts on nothing for this session",
      })
      return null
    }
    const suffix = await runSuffix(unit)
    const fabricatedSteps = [...loads.steps.slice(1), ...suffix]
    const messages = fabricate(fabricatedSteps, tagOf(sessionID, period) + "-b", "")
    const replay = fabricatedBytes(messages)
    const record: PeriodRecord = {
      version: 2,
      unit,
      period,
      round: 0,
      start: kind,
      complete: true,
      replay,
      bytes: Buffer.byteLength(replay),
      hash: hashReplay(messages),
      recordHash: hashPages(loads.pages),
      pages: loads.pages.length,
      steps: fabricatedSteps.length,
      builtAt: now().toISOString(),
      loadCall,
    }
    logSteps(sessionID, unit, record.period, fabricatedSteps, 0)
    log("replay-record", {
      sessionID,
      unit,
      period: record.period,
      pages: record.pages,
      recordHash: record.recordHash,
      firstPageLeftAsGiven: true,
      loadCall,
    })
    log("replay-built", {
      sessionID,
      unit,
      period: record.period,
      start: kind,
      hash: record.hash,
      recordHash: record.recordHash,
      bytes: Buffer.byteLength(record.replay),
      pages: record.pages,
      steps: record.steps,
    })
    await save(sessionID, record)
    await deps.onBuilt?.(sessionID, record)
    return record
  }

  const watchMeasure = async (sessionID: string, unit: string) => {
    const loads = await runLoads(unit)
    if (!loads.ok) {
      log("watch-replay-failed", { sessionID, unit, code: loads.code })
      return
    }
    const suffix = await runSuffix(unit)
    const steps = [...loads.steps, ...suffix]
    const messages = fabricate(steps, tagOf(sessionID, 1), "")
    const bytes = Buffer.byteLength(fabricatedBytes(messages))
    const watch = session.watchFor(sessionID)
    watch.unit = unit
    watch.bytes = bytes
    log("watch-replay", {
      sessionID,
      unit,
      bytes,
      hash: hashReplay(messages),
      pages: loads.pages.length,
      steps: steps.length,
      composeSuppressed: true,
    })
  }

  const place = async (event: ContextLike, options: PlaceOptions = {}): Promise<Placement | null> => {
    if (config.watchOnly) return null
    const sessionID = event.sessionID
    let stored = await readStored(sessionID)
    if (!stored) {
      const parent = laneParent(sessionID)
      if (parent !== null) {
        const unit = await session.unitOf(parent)
        if (!unit) {
          log("lane-unmapped", { sessionID, parent, reason: "the parent session has no unit" })
          return null
        }
        log("lane-pending", { sessionID, parent, unit, reason: "the lane's own first load builds the record" })
        return null
      } else {
        const unit = await session.unitOf(sessionID)
        if (!unit) {
          log("new-session-pending", {
            sessionID,
            reason: "no unit is known before the agent's own load; only the law block is placed",
          })
          return null
        }
        stored = await buildFull(sessionID, unit, "restart")
        if (!stored) return null
        log("replay-restart", { sessionID, unit, period: stored.period, bytes: stored.bytes })
      }
    }
    const prior = active.get(sessionID)
    const usePrior = options.keepActive === true && prior !== undefined && prior.unit === stored.unit
    const record = usePrior ? prior : stored
    if (!usePrior) active.set(sessionID, stored)
    const limits = deps.limits?.()
    if (limits && limits.line > 0) {
      const weight = replayWeight(record.bytes, config.charsPerToken, limits.line, limits.reserve)
      if (weight.reaches) {
        const input = {
          sessionID,
          unit: record.unit,
          reason: "too-heavy" as const,
          tokens: weight.tokens,
          reserve: weight.reserve,
          line: weight.line,
          bytes: record.bytes,
          period: record.period,
        }
        log("too-heavy", input)
        await deps.onRefused?.(input)
        return null
      }
    }
    let fabricated: ReplayMessage[]
    try {
      const parsed = JSON.parse(record.replay) as unknown
      if (!Array.isArray(parsed)) throw new Error("the replay is not an array")
      fabricated = parsed as ReplayMessage[]
    } catch (error) {
      log("replay-unreadable", { sessionID, period: record.period, error: String(error) })
      return null
    }
    const placed = placeMessages(event.messages, fabricated, record.loadCall)
    if (!placed) {
      log("replay-placement-missing", {
        sessionID,
        unit: record.unit,
        period: record.period,
        loadCall: record.loadCall,
        reason: "the agent's own first load message is not in the request; acting on nothing",
      })
      return null
    }
    event.messages.splice(0, event.messages.length, ...placed.messages)
    log("replay-placed", {
      sessionID,
      unit: record.unit,
      period: record.period,
      start: record.start,
      complete: record.complete,
      hash: record.hash,
      recordHash: record.recordHash,
      bytes: Buffer.byteLength(record.replay),
      fabricated: fabricated.length,
      at: placed.at,
      suffixAt: placed.suffixAt,
      messages: placed.messages.length,
    })
    return placed
  }

  /**
   * A unit_bootstrap run inside Code Mode reports its own inner call id to
   * execute.after, while the request only carries the outer execute call's
   * tool-result id. Once the outer execute event arrives for the same message,
   * its structured metadata.toolCalls names the inner bootstrap, so the stored
   * period moves its loadCall to the outer execute id. A missing outer event
   * or metadata leaves the inner id in place and placement still refuses.
   */
  const anchorOuterExecute = async (event: ToolLike): Promise<boolean> => {
    if (event.tool !== "execute") return false
    const messageID = typeof event.messageID === "string" ? event.messageID : ""
    if (messageID === "") return false
    const key = event.sessionID + "\u0000" + messageID
    const pending = pendingAnchors.get(key)
    if (!pending) return false
    const outerCall = typeof event.id === "string" ? event.id : ""
    if (outerCall === "") return false
    const record = await readStored(event.sessionID)
    if (!record || record.unit !== pending.unit || record.loadCall !== pending.loadCall) return false
    if (!ranBootstrapFor(event.result, pending.unit)) return false
    const moved: PeriodRecord = { ...record, loadCall: outerCall }
    pendingAnchors.delete(key)
    await save(event.sessionID, moved)
    log("replay-anchor-moved", {
      sessionID: event.sessionID,
      unit: pending.unit,
      messageID,
      from: pending.loadCall,
      to: outerCall,
    })
    return true
  }

  const observeLoad = async (event: ToolLike): Promise<void> => {
    if (await anchorOuterExecute(event)) return
    const bootstrapUnit = bootstrapOf(event)
    if (bootstrapUnit !== null) {
      // The bootstrap tool is the agent's own page 1 load: it ran the create
      // and returned the first page, so the takeover fabricates pages 2 to the
      // last and the suffix after that call, as after a shell load, and maps
      // the session here.
      if (config.watchOnly) return
      if (event.status !== "completed") {
        log("bootstrap-incomplete", { sessionID: event.sessionID, unit: bootstrapUnit, status: event.status })
        return
      }
      const callID = typeof event.id === "string" ? event.id : ""
      const mapped = await session.unitOf(event.sessionID)
      if (mapped && mapped !== bootstrapUnit) {
        log("load-ignored", {
          sessionID: event.sessionID,
          mapped,
          loaded: bootstrapUnit,
        })
        return
      }
      const record = await completeNew(event.sessionID, bootstrapUnit, callID)
      if (!record) return
      const messageID = typeof event.messageID === "string" ? event.messageID : ""
      if (event.codemode === true && messageID !== "" && callID !== "") {
        pendingAnchors.set(event.sessionID + "\u0000" + messageID, {
          unit: bootstrapUnit,
          loadCall: callID,
        })
      }
      const outcome = await session.map(event.sessionID, bootstrapUnit, "bootstrap")
      log("load-mapped", {
        sessionID: event.sessionID,
        unit: bootstrapUnit,
        callID,
        outcome,
        period: record.period,
        hash: record.hash,
        recordHash: record.recordHash,
        via: "bootstrap",
      })
      return
    }
    const command = commandOfInput(event.input)
    if (command === "") return
    const load = parseLoadCommand(command)
    if (!load) return
    const callID = typeof event.id === "string" ? event.id : ""
    if (config.watchOnly) {
      if (event.status !== "completed") return
      log("watch-load", {
        sessionID: event.sessionID,
        unit: load.unit,
        page: load.page,
        tool: event.tool,
        callID,
      })
      const watch = session.watchFor(event.sessionID)
      if (watch.unit !== load.unit || watch.bytes === 0) await watchMeasure(event.sessionID, load.unit)
      return
    }
    if (event.status !== "completed") {
      log("load-incomplete", {
        sessionID: event.sessionID,
        unit: load.unit,
        page: load.page,
        status: event.status,
      })
      return
    }
    if (load.page !== null && load.page > 1) {
      log("load-page", { sessionID: event.sessionID, unit: load.unit, page: load.page, callID })
      return
    }
    const mapped = await session.unitOf(event.sessionID)
    if (mapped && mapped !== load.unit) {
      log("load-ignored", {
        sessionID: event.sessionID,
        mapped,
        loaded: load.unit,
      })
      return
    }
    const exit = exitOf(event.result)
    if (exit !== null && exit !== 0) {
      log("replay-refused", {
        sessionID: event.sessionID,
        unit: load.unit,
        period: 0,
        code: exit,
        reason: "the agent's own first load page failed; the adapter acts on nothing for this session",
      })
      return
    }
    const kind: StartKind = laneParent(event.sessionID) !== null ? "lane" : "new"
    const record = await completeNew(event.sessionID, load.unit, callID, kind)
    if (!record) return
    const outcome = await session.map(event.sessionID, load.unit, "load")
    log("load-mapped", {
      sessionID: event.sessionID,
      unit: load.unit,
      page: load.page,
      callID,
      outcome,
      period: record.period,
      hash: record.hash,
      recordHash: record.recordHash,
    })
  }

  const recordHash = async (unit: string) => {
    const loads = await runLoads(unit, "baseline")
    if (!loads.ok) return null
    return { hash: hashPages(loads.pages), pages: loads.pages.length }
  }

  return {
    place,
    observeLoad,
    buildNext: (sessionID, unit, round = 0) => buildFull(sessionID, unit, "compaction", round),
    recordHash,
    stored: readStored,
  }
}
