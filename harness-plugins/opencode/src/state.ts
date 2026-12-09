import type { Gauge } from "../../core/src/gauge"
import { Loop, type LoopState } from "../../core/src/phase"
import { recallLoop, rememberLoop, rememberUnit, sessionKey, type Store } from "../../core/src/session"
import type { Config } from "./config"
import type { Log } from "./log"

/**
 * The adapter's per-session state: the session to unit memory, the loop of each
 * session, the children OpenCode reports, the gauge of each model, and the
 * watch-only progress.
 */

export interface WatchState {
  unit: string
  anchor: string
  bytes: number
  steps: number
}

export interface SessionState {
  loops: Map<string, Loop>
  mapped: Map<string, string>
  children: Map<string, string | null>
  modelBySession: Map<string, string>
  gaugeByModel: Map<string, Gauge>
  watchMap: Map<string, WatchState>
  gauged: Set<string>
  line: number
  reserve: number
  productLine: number
  /** The sessions the start-of-session guards hold, with the reason. */
  disabled: Map<string, string>
  /** The sessions whose start checks ran once in this process. */
  started: Set<string>
  /** The sessions whose three held texts were checked once. */
  checked: Set<string>
  /** The lanes whose first request rebuilt the block in this process. */
  lanes: Set<string>
}

export function createState(config: Config): SessionState {
  return {
    loops: new Map<string, Loop>(),
    mapped: new Map<string, string>(),
    children: new Map<string, string | null>(),
    modelBySession: new Map<string, string>(),
    gaugeByModel: new Map<string, Gauge>(),
    watchMap: new Map<string, WatchState>(),
    gauged: new Set<string>(),
    line: config.lineTokens > 0 ? config.lineTokens : 0,
    reserve: 0,
    productLine: 0,
    disabled: new Map<string, string>(),
    started: new Set<string>(),
    checked: new Set<string>(),
    lanes: new Set<string>(),
  }
}

export interface SessionDeps {
  storage: Store
  config: Config
  log: Log
  state: SessionState
}

export interface Session {
  unitOf: (sessionID: string) => Promise<string | null>
  map: (sessionID: string, unit: string, source: string) => Promise<string>
  /** A new unit in the same session: the mapping is overwritten, by the human's inference. */
  remap: (sessionID: string, unit: string, source: string) => Promise<string>
  loopFor: (sessionID: string) => Promise<Loop>
  saveLoop: (sessionID: string, loop: Loop) => Promise<void>
  watchFor: (sessionID: string) => WatchState
  /** The guard reason that holds this session, or null when it may act. */
  held: (sessionID: string) => string | null
}

export function makeSession(deps: SessionDeps): Session {
  const { storage, config, log, state } = deps

  const limits = () => ({
    line: state.line || 100000,
    handoffSteps: config.handoffSteps,
    handoffTries: config.handoffTries,
  })

  const saveLoop = async (sessionID: string, loop: Loop) => {
    try {
      await rememberLoop(storage, sessionID, loop.state)
    } catch (error) {
      log("loop-persist-failed", { sessionID, error: String(error) })
    }
  }

  const loopFor = async (sessionID: string): Promise<Loop> => {
    const found = state.loops.get(sessionID)
    if (found) return found
    let restored: Partial<LoopState> | null = null
    try {
      restored = await recallLoop(storage, sessionID)
    } catch (error) {
      log("loop-restore-failed", { sessionID, error: String(error) })
    }
    const created = new Loop(limits(), restored ?? {})
    state.loops.set(sessionID, created)
    if (restored) {
      log("loop-restored", {
        sessionID,
        phase: created.state.phase,
        round: created.state.round,
        sealed: created.state.sealed,
        awaitingStep: created.state.awaitingStep,
        compactionRequestedRound: created.state.compactionRequestedRound,
      })
    }
    return created
  }

  const unitOf = async (sessionID: string): Promise<string | null> => {
    const local = state.mapped.get(sessionID)
    if (local) return local
    try {
      const stored = await storage.get("session:" + sessionID)
      if (typeof stored === "string" && stored !== "") {
        state.mapped.set(sessionID, stored)
        log("mapping-restored", { sessionID, unit: stored })
        return stored
      }
    } catch (error) {
      log("mapping-read-failed", { sessionID, error: String(error) })
    }
    return null
  }

  const map = async (sessionID: string, unit: string, source: string): Promise<string> => {
    if (state.children.get(sessionID)) return "child"
    try {
      const result = await rememberUnit(storage, sessionID, unit)
      if (result !== "existing-other") state.mapped.set(sessionID, unit)
      log("mapped", { sessionID, unit, source, result })
      return result
    } catch (error) {
      state.mapped.set(sessionID, unit)
      log("mapping-write-failed", { sessionID, unit, source, error: String(error) })
      return "unpersisted"
    }
  }

  const watchFor = (sessionID: string): WatchState => {
    const found = state.watchMap.get(sessionID)
    if (found) return found
    const created: WatchState = { unit: "", anchor: "", bytes: 0, steps: 0 }
    state.watchMap.set(sessionID, created)
    return created
  }

  const remap = async (sessionID: string, unit: string, source: string): Promise<string> => {
    state.mapped.set(sessionID, unit)
    try {
      await storage.set(sessionKey(sessionID), unit)
    } catch (error) {
      log("remap-write-failed", { sessionID, unit, source, error: String(error) })
      return "unpersisted"
    }
    log("remapped", { sessionID, unit, source })
    return "remapped"
  }

  const held = (sessionID: string): string | null => state.disabled.get(sessionID) ?? null

  return { unitOf, map, remap, loopFor, saveLoop, watchFor, held }
}
