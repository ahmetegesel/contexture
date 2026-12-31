import type { LoopRuntime } from "./loop"
import type { Log } from "./log"
import type { Session } from "./state"

/**
 * The /handoff command: the human's start of the same handoff the line starts.
 *
 * It takes a resting loop to an open handoff with the record's hash kept and
 * serves the same order, then the handoff tool and the idle compaction act as
 * they do after a crossing. It acts on nothing, with one plain line, in watch
 * only mode, in a lane, in a held session, and while a handoff is already open.
 */

export interface CommandInvocationLike {
  sessionID: string
  prompt?: { text?: string }
}

export interface CommandSpec {
  name: string
  description: string
  execute: (input: CommandInvocationLike) => Promise<void>
}

export interface CommandDeps {
  session: Session
  loop: LoopRuntime
  log: Log
  watchOnly: boolean
  laneOf: (sessionID: string) => string | null
  order: (unit: string, round: number) => Promise<string>
  send: (sessionID: string, text: string, step: string) => Promise<string>
  add: (spec: CommandSpec) => void
}

export const HANDOFF_COMMAND = "handoff"

export function registerCommand(deps: CommandDeps): void {
  const { session, loop, log, watchOnly, laneOf, order, send, add } = deps

  const refuse = async (sessionID: string, reason: string, text: string): Promise<void> => {
    log("command-refused", { sessionID, reason })
    try {
      await send(sessionID, text, "command-refused")
    } catch (error) {
      log("command-refused-send-failed", { sessionID, reason, error: String(error) })
    }
  }

  add({
    name: HANDOFF_COMMAND,
    description:
      "Open the handoff now: the plugin serves the workspace's handoff law and compacts after contexture_handoff. Text after the command becomes the fresh period's first message.",
    execute: async (input) => {
      const sessionID = input.sessionID
      const message = typeof input.prompt?.text === "string" ? input.prompt.text : ""
      log("command", { sessionID })
      if (watchOnly) {
        await refuse(
          sessionID,
          "watch-only",
          "The contexture plugin is in watch-only mode, so /handoff acts on nothing. Turn watchOnly off and restart OpenCode.",
        )
        return
      }
      if (laneOf(sessionID) !== null) {
        await refuse(sessionID, "lane", "This is a lane, so /handoff acts on nothing. Run it in the primary session.")
        return
      }
      const held = session.held(sessionID)
      if (held !== null) {
        await refuse(
          sessionID,
          "held",
          "This session is held (" +
            held +
            "), so /handoff acts on nothing. Fix the cause named in the guard line and send another request to clear a text hold, or start a fresh session.",
        )
        return
      }
      const unit = await session.unitOf(sessionID)
      if (!unit) {
        await refuse(
          sessionID,
          "unmapped",
          "No unit is mapped to this session, so /handoff acts on nothing. Load the unit first.",
        )
        return
      }
      const current = await session.loopFor(sessionID)
      const phase = current.state.phase
      if (phase === "failed") {
        await refuse(
          sessionID,
          "failed",
          "The plugin stopped on a storage error in this session, so /handoff acts on nothing.",
        )
        return
      }
      if (phase === "ordered" || phase === "handoff" || phase === "handed" || phase === "compacting") {
        await refuse(
          sessionID,
          "open",
          "A handoff is already open in this session; finish it or wait for the compaction.",
        )
        return
      }
      const baseline = await loop.recordHash(unit)
      if (!baseline) {
        await refuse(sessionID, "baseline", "The record could not be fetched, so /handoff acts on nothing.")
        return
      }
      if (!current.manual(baseline.hash, message)) {
        await refuse(sessionID, "state", "The loop is not waiting, so /handoff acts on nothing.")
        return
      }
      const orderText = await order(unit, current.state.round)
      await session.saveLoop(sessionID, current)
      try {
        const admitted = await send(sessionID, orderText, "order")
        current.orderIdentity(admitted, orderText)
        await session.saveLoop(sessionID, current)
        log("command-opened", {
          sessionID,
          unit,
          round: current.state.round,
          recordHash: baseline.hash,
          orderBytes: Buffer.byteLength(orderText),
          message: message !== "",
          messageBytes: Buffer.byteLength(message),
        })
      } catch (error) {
        log("command-order-failed", {
          sessionID,
          unit,
          round: current.state.round,
          error: String(error),
        })
      }
    },
  })
}
