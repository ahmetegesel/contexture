import { fullness } from "../../core/src/gauge"
import type { Loop } from "../../core/src/phase"
import * as lines from "../../core/src/lines"
import type { Config } from "./config"
import type { CtxRun } from "./ctx"
import type { PluginContext } from "./deps"
import type { Log } from "./log"
import type { ReplayRuntime } from "./replay"
import type { Session } from "./state"

/**
 * The loop's OpenCode side: sealing a round by building the next period's
 * replay (its stamp last), stopping the loop on a storage failure, refreshing
 * the observed fullness, and one continuation for a compaction. It runs no
 * model and reads no ctx output.
 */

export const COMMAND_TEXT_PREFIX =
  "[the /handoff command's text from the human, sent by the plugin at the fresh period's start]"

export interface LoopDeps {
  ctx: PluginContext
  config: Config
  run: CtxRun
  replay: ReplayRuntime
  log: Log
  session: Session
}

export interface LoopRuntime {
  sealRound: (
    sessionID: string,
    loop: Loop,
    via: string,
    options?: { force?: boolean },
  ) => Promise<{ anchor: string }>
  continueAfterCompaction: (sessionID: string, loop: Loop, via: string) => Promise<void>
  stopOnStorageError: (sessionID: string, loop: Loop, reason: string, error: unknown) => Promise<void>
  waitFor: (predicate: () => boolean, ms: number) => Promise<void>
  sealedRound: (loop: Loop) => boolean
  refreshTotal: (sessionID: string, loop: Loop) => Promise<number>
  recordHash: (unit: string) => Promise<{ hash: string; pages: number } | null>
}

export function makeLoop(deps: LoopDeps): LoopRuntime {
  const { ctx, replay, log, session } = deps

  const sealRound = async (
    sessionID: string,
    loop: Loop,
    via: string,
    options: { force?: boolean } = {},
  ) => {
    const round = loop.state.round
    const unit = await session.unitOf(sessionID)
    if (!unit) throw new Error("no unit is mapped to this session")
    // A round is sealed once for its handoff. A compaction with no order comes
    // with no new round and still needs the next period, so it forces the seal.
    if (!options.force && loop.state.sealed === round) return { anchor: loop.state.anchor }
    // A kill between the replay row's save and the loop row's save leaves a
    // stale loop row. The period prepared for this round is adopted only when
    // the record still hashes to what the replay was built from: no command
    // runs again, no second stamp is written. A record that moved since (an
    // entry written after the kill) rebuilds the period, so a second no-order
    // compaction in the same round can never adopt a stale replay.
    const prepared = await replay.stored(sessionID)
    if (
      prepared &&
      prepared.unit === unit &&
      prepared.start === "compaction" &&
      typeof prepared.sealedHash === "string" &&
      prepared.sealedHash !== "" &&
      (prepared.round ?? 0) === round &&
      prepared.period > loop.state.period
    ) {
      const fresh = await replay.recordHash(unit)
      if (fresh !== null && fresh.hash === prepared.sealedHash) {
        loop.stamped(prepared.anchor, prepared.period, round)
        await session.saveLoop(sessionID, loop)
        log("seal-adopted", {
          sessionID,
          unit,
          round,
          via,
          period: prepared.period,
          hash: prepared.hash,
          recordHash: prepared.recordHash,
          sealedHash: prepared.sealedHash,
          bytes: Buffer.byteLength(prepared.replay),
          anchor: prepared.anchor,
        })
        return { anchor: prepared.anchor }
      }
      log("seal-rebuilt", {
        sessionID,
        unit,
        round,
        via,
        period: prepared.period,
        preparedRecordHash: prepared.recordHash,
        preparedSealedHash: prepared.sealedHash,
        freshRecordHash: fresh?.hash ?? null,
        reason:
          fresh === null
            ? "the record could not be fetched to check the prepared period"
            : "the record moved since the period was prepared",
      })
    }
    const record = await replay.buildNext(sessionID, unit, round)
    if (!record) throw new Error("the next period's replay could not be built: the first load page failed")
    loop.stamped(record.anchor, record.period, round)
    await session.saveLoop(sessionID, loop)
    log("seal", {
      sessionID,
      unit,
      round,
      via,
      period: record.period,
      hash: record.hash,
      recordHash: record.recordHash,
      bytes: Buffer.byteLength(record.replay),
      stamped: record.stamped,
    })
    return { anchor: record.anchor }
  }

  const continuationStillDue = (loop: Loop) =>
    !loop.state.stopped &&
    loop.state.phase === "continued" &&
    loop.state.continuationRound === loop.state.round

  const continueAfterCompaction = async (sessionID: string, loop: Loop, via: string) => {
    if (loop.state.stopped) {
      if (loop.state.manualMessage !== "") {
        loop.takeManualMessage()
        await session.saveLoop(sessionID, loop)
        log("command-message-dropped", { sessionID, via, round: loop.state.round, reason: "stopped" })
      }
      log("continuation-skipped", { sessionID, via, round: loop.state.round, reason: "stopped" })
      return
    }
    // The text after /handoff is the human's next message, given in advance:
    // it goes as the fresh period's first message, once, before any continuation,
    // prefixed with the marker that names its origin.
    const message = loop.state.manualMessage
    if (message !== "") {
      loop.takeManualMessage()
      await session.saveLoop(sessionID, loop)
      const sent = COMMAND_TEXT_PREFIX + "\n\n" + message
      try {
        await ctx.session.synthetic({
          sessionID,
          text: sent,
          metadata: { source: "contexture-plugin", step: "command-message", round: loop.state.round },
        })
        log("command-message", {
          sessionID,
          via,
          round: loop.state.round,
          bytes: Buffer.byteLength(message),
          sentBytes: Buffer.byteLength(sent),
        })
      } catch (error) {
        log("command-message-failed", { sessionID, via, round: loop.state.round, error: String(error) })
      }
    }
    if (!loop.state.continuationDue) {
      log("continuation-skipped", { sessionID, via, round: loop.state.round, reason: "idle-stop" })
      return
    }
    if (!loop.state.handoffDone) {
      log("continuation-skipped", { sessionID, via, round: loop.state.round, reason: "handoff-not-accepted" })
      return
    }
    if (!loop.claimContinuation()) {
      log("continuation-skipped", { sessionID, via, round: loop.state.round, reason: "already-claimed" })
      return
    }
    await session.saveLoop(sessionID, loop)
    // The idle boundary and the event stream both run beside this: re-check
    // after every await, so a stop, a new step, or a second caller wins.
    if (!continuationStillDue(loop)) {
      log("continuation-skipped", { sessionID, via, round: loop.state.round, reason: "state-moved" })
      return
    }
    const unit = await session.unitOf(sessionID)
    if (!continuationStillDue(loop)) {
      log("continuation-skipped", { sessionID, via, round: loop.state.round, reason: "state-moved" })
      return
    }
    if (!unit) {
      log("continuation-no-unit", { sessionID, via, round: loop.state.round })
      return
    }
    const text = lines.continuation()
    try {
      await ctx.session.synthetic({
        sessionID,
        text,
        metadata: { source: "contexture-plugin", step: "continuation", round: loop.state.round },
      })
      log("continuation", {
        sessionID,
        unit,
        via,
        round: loop.state.round,
        anchor: loop.state.anchor,
        bytes: Buffer.byteLength(text),
        totalBefore: loop.state.total,
      })
    } catch (error) {
      loop.failed("continuation-failed")
      await session.saveLoop(sessionID, loop)
      log("continuation-failed", { sessionID, round: loop.state.round, error: String(error) })
    }
  }

  const stopOnStorageError = async (sessionID: string, loop: Loop, reason: string, error: unknown) => {
    loop.failed(reason)
    await session.saveLoop(sessionID, loop)
    const text = lines.storageStop(String(error))
    log("loop-stopped", { sessionID, reason, round: loop.state.round, error: String(error) })
    try {
      await ctx.session.synthetic({
        sessionID,
        text,
        delivery: "steer",
        metadata: { source: "contexture-plugin", step: "storage-stop", round: loop.state.round },
      })
    } catch (sendError) {
      log("storage-stop-message-failed", { sessionID, error: String(sendError) })
    }
  }

  const waitFor = async (predicate: () => boolean, ms: number) => {
    const start = Date.now()
    while (!predicate() && Date.now() - start < ms) {
      await new Promise((resolve) => setTimeout(resolve, 100))
    }
  }

  const sealedRound = (loop: Loop) => loop.state.sealed === loop.state.round

  const refreshTotal = async (sessionID: string, loop: Loop) => {
    try {
      const messages = await ctx.session.context({ sessionID })
      const last = [...messages].reverse().find((message) => message.type === "assistant" && message.tokens)
      if (last && last.tokens) loop.state.total = fullness(last.tokens)
    } catch (error) {
      log("fullness-read-failed", { sessionID, error: String(error) })
    }
    return loop.state.total
  }

  const recordHash = (unit: string) => replay.recordHash(unit)

  return { sealRound, continueAfterCompaction, stopOnStorageError, waitFor, sealedRound, refreshTotal, recordHash }
}
