/**
 * The session to unit memory, free of OpenCode's types.
 *
 * The mapping is one ctx.storage row per session, written at the first load and
 * read again on resume. The loop's state is kept per session beside it.
 */

import type { LoopState, Phase } from "./phase"

export interface Store {
  get(key: string): Promise<unknown>
  set(key: string, value: string): Promise<void>
}

export const sessionKey = (sessionID: string) => "session:" + sessionID
export const loopKey = (sessionID: string) => "loop:" + sessionID

const PHASES: Phase[] = ["waiting", "ordered", "handoff", "handed", "compacting", "continued", "native", "failed"]

export async function rememberLoop(store: Store, sessionID: string, state: LoopState): Promise<void> {
  await store.set(loopKey(sessionID), JSON.stringify(state))
}

export async function recallLoop(store: Store, sessionID: string): Promise<Partial<LoopState> | null> {
  const value = await store.get(loopKey(sessionID))
  if (typeof value !== "string" || value === "") return null
  let parsed: unknown
  try {
    parsed = JSON.parse(value)
  } catch {
    return null
  }
  if (typeof parsed !== "object" || parsed === null) return null
  const state = parsed as Record<string, unknown>
  if (typeof state.phase !== "string" || !PHASES.includes(state.phase as Phase)) return null
  if (typeof state.round !== "number" || typeof state.anchor !== "string") return null
  return state as Partial<LoopState>
}

export async function recallUnit(store: Store, sessionID: string): Promise<string | null> {
  const value = await store.get(sessionKey(sessionID))
  return typeof value === "string" && value !== "" ? value : null
}

/** First load wins: a session belongs to one unit for its life. */
export async function rememberUnit(
  store: Store,
  sessionID: string,
  unit: string,
): Promise<"stored" | "existing-same" | "existing-other"> {
  const current = await recallUnit(store, sessionID)
  if (current === unit) return "existing-same"
  if (current !== null) return "existing-other"
  await store.set(sessionKey(sessionID), unit)
  return "stored"
}
