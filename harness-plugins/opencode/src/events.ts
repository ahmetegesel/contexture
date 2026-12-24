import { fullness, type Buckets } from "../../core/src/gauge"
import * as lines from "../../core/src/lines"
import { watchStep } from "../../core/src/watch"
import type { BlockRuntime } from "./block"
import type { Config } from "./config"
import { syntheticID } from "./ids"
import type { PluginContext } from "./deps"
import type { LoopRuntime } from "./loop"
import type { Log } from "./log"
import type { Metering } from "./metering"
import type { Session, SessionState } from "./state"

/**
 * The session event stream: OpenCode's own events, reduced to the loop's
 * transitions and the watch-only line. No event carries ctx output.
 */

type SessionEvent =
  | {
      type: "session.created"
      data: { sessionID: string; parentID?: string | null; agent?: string | null; title?: string | null }
    }
  | { type: "session.execution.interrupted"; data: { sessionID: string; reason: string } }
  | {
      type: "session.step.ended"
      data: { sessionID: string; tokens: Buckets; finish: string; cost?: unknown }
    }
  | {
      type: "session.compaction.ended"
      data: { sessionID: string; reason: string; text: string; tokens: Buckets; cost?: unknown }
    }
  | { type: "session.compaction.failed"; data: { sessionID: string; reason: string; error: unknown } }

export interface EventsDeps {
  ctx: PluginContext & {
    event: {
      subscribe(input: { types: string[]; signal: AbortSignal }): AsyncIterable<SessionEvent>
    }
  }
  config: Config
  watchOnly: boolean
  session: Session
  state: SessionState
  meter: Metering
  loop: LoopRuntime
  block: BlockRuntime
  log: Log
}

export function subscribeEvents(deps: EventsDeps): AbortController {
  const { ctx, config, watchOnly, session, state, meter, loop, block, log } = deps
  const controller = new AbortController()
  const orderBody = async (): Promise<string> =>
    config.handoffOrder !== "" ? config.handoffOrder : block.order("unit")

  void (async () => {
    try {
      for await (const event of ctx.event.subscribe({
        types: [
          "session.created",
          "session.execution.interrupted",
          "session.step.ended",
          "session.compaction.ended",
          "session.compaction.failed",
        ],
        signal: controller.signal,
      })) {
        if (event.type === "session.created") {
          state.children.set(event.data.sessionID, event.data.parentID ?? null)
          log("session-created", {
            sessionID: event.data.sessionID,
            parentID: event.data.parentID ?? null,
            agent: event.data.agent ?? null,
            title: event.data.title ?? null,
          })
          continue
        }

        if (event.type === "session.execution.interrupted") {
          const sessionID = event.data.sessionID
          if (watchOnly) {
            log("watch-interrupted", {
              sessionID,
              reason: event.data.reason,
              step: session.watchFor(sessionID).steps,
            })
            continue
          }
          const current = await session.loopFor(sessionID)
          if (event.data.reason === "user") {
            current.userStopped()
            await session.saveLoop(sessionID, current)
            log("user-stop", {
              sessionID,
              reason: event.data.reason,
              phase: current.state.phase,
              round: current.state.round,
            })
          } else {
            log("execution-interrupted", {
              sessionID,
              reason: event.data.reason,
              phase: current.state.phase,
              round: current.state.round,
            })
          }
          continue
        }

        if (event.type === "session.step.ended") {
          const sessionID = event.data.sessionID
          if (watchOnly) {
            const watch = session.watchFor(sessionID)
            watch.steps += 1
            const g = meter.weightGauge(sessionID)
            const w = watchStep({
              step: watch.steps,
              tokens: event.data.tokens,
              line: meter.lineNow(),
              finish: event.data.finish,
              sizes: {
                replayBytes: watch.bytes,
                replayCharsPerToken: config.charsPerToken,
              },
            })
            log("watch-step", {
              sessionID,
              unit: watch.unit || undefined,
              anchor: watch.anchor || undefined,
              step: w.step,
              finish: event.data.finish,
              observedFullness: w.observedFullness,
              wouldBeFullness: w.wouldBeFullness,
              line: w.line,
              crossed: w.crossed,
              observedCrossed: w.observedCrossed,
              over: w.over,
              window: g?.window ?? 0,
              windowPercent:
                g && g.window > 0 ? Number(((w.wouldBeFullness / g.window) * 100).toFixed(2)) : undefined,
              replayBytes: w.replayBytes,
              replayTokens: w.replayTokens,
              wouldOrder: w.wouldOrder,
              wouldOrderAt: w.wouldOrder === "none" ? undefined : new Date().toISOString(),
              tokens: event.data.tokens,
              cost: event.data.cost,
            })
            continue
          }
          const unit = await session.unitOf(sessionID)
          const total = fullness(event.data.tokens)
          if (!unit) {
            log("step-unmapped", {
              sessionID,
              child: state.children.get(sessionID) ?? null,
              total,
              tokens: event.data.tokens,
            })
            continue
          }
          const current = await session.loopFor(sessionID)
          const lineResolved = state.line > 0
          const observed = lineResolved ? current.observe(total, event.data.finish) : { kind: "none" as const }
          if (!lineResolved) {
            log("observe-skipped", {
              sessionID,
              unit,
              round: current.state.round,
              phase: current.state.phase,
              total,
              finish: event.data.finish,
              reason: "unresolved-line",
            })
          }
          await session.saveLoop(sessionID, current)
          log("step-ended", {
            sessionID,
            unit,
            round: current.state.round,
            phase: current.state.phase,
            total,
            line: state.line,
            finish: event.data.finish,
            tokens: event.data.tokens,
            cost: event.data.cost,
            observed: observed.kind,
            lineCrossed: lineResolved && total >= state.line,
          })
          if (observed.kind === "crossed") {
            if (current.state.stopped) {
              await session.saveLoop(sessionID, current)
              log("order-suppressed", { sessionID, unit, round: current.state.round, reason: "stopped" })
              continue
            }
            const baseline = await loop.recordHash(unit)
            if (current.state.phase !== "ordered" || current.state.noOrderCompaction) {
              if (current.state.phase === "ordered") current.abandonCrossing()
              await session.saveLoop(sessionID, current)
              log("order-suppressed", {
                sessionID,
                unit,
                round: current.state.round,
                reason: current.state.noOrderCompaction ? "no-order-compaction" : current.state.phase,
              })
              continue
            }
            if (!baseline) {
              current.abandonCrossing()
              await session.saveLoop(sessionID, current)
              log("record-baseline-failed", {
                sessionID,
                unit,
                round: current.state.round,
                reason: "the first load page failed; no order is served",
              })
              continue
            }
            current.setBaseline(baseline.hash)
            const text = lines.order(await orderBody(), unit, current.state.round)
            if (event.data.finish !== "stop") {
              try {
                const admitted = await ctx.session.synthetic({
                  sessionID,
                  text,
                  delivery: "steer",
                  metadata: { source: "contexture-plugin", step: "order", round: current.state.round },
                })
                current.orderIdentity(syntheticID(admitted), text)
                const served = current.request()
                await session.saveLoop(sessionID, current)
                log("order-injected", {
                  sessionID,
                  unit,
                  round: current.state.round,
                  via: "next-step",
                  finish: event.data.finish,
                  anchor: current.state.anchor,
                  served: served.kind,
                  recordHash: baseline.hash,
                  pages: baseline.pages,
                  orderID: current.state.orderID,
                  continuationDue: current.state.continuationDue,
                })
              } catch (error) {
                await session.saveLoop(sessionID, current)
                log("order-failed", { sessionID, round: current.state.round, error: String(error) })
              }
            } else {
              await session.saveLoop(sessionID, current)
              log("order-pending-idle", {
                sessionID,
                unit,
                round: current.state.round,
                finish: event.data.finish,
                anchor: current.state.anchor,
                recordHash: baseline.hash,
                pages: baseline.pages,
              })
            }
          }
          if (observed.kind === "handoff-retry") {
            const text = lines.orderRetry(await orderBody(), unit, current.state.round)
            try {
              const admitted = await ctx.session.synthetic({
                sessionID,
                text,
                delivery: "steer",
                metadata: { source: "contexture-plugin", step: "order-retry", round: current.state.round },
              })
              current.orderIdentity(syntheticID(admitted), text)
              await session.saveLoop(sessionID, current)
              log("order-retried", {
                sessionID,
                unit,
                round: current.state.round,
                via: "next-step",
                try: current.state.handoffTries,
                orderID: current.state.orderID,
              })
            } catch (error) {
              await session.saveLoop(sessionID, current)
              log("order-retry-failed", { sessionID, round: current.state.round, error: String(error) })
            }
          }
          if (observed.kind === "handoff-abandoned") {
            await session.saveLoop(sessionID, current)
            log("handoff-abandoned", {
              sessionID,
              unit,
              round: current.state.round,
              via: "next-step",
              steps: current.state.handoffSteps,
              tries: current.state.handoffTries,
              reason: "no handoff after one repeat; the compaction is left to OpenCode",
            })
          }
          continue
        }

        if (event.type === "session.compaction.ended") {
          const sessionID = event.data.sessionID
          if (watchOnly) {
            log("watch-compaction-ended", {
              sessionID,
              reason: event.data.reason,
              summaryBytes: event.data.text.length,
              tokens: event.data.tokens,
              cost: event.data.cost,
              step: session.watchFor(sessionID).steps,
            })
            continue
          }
          const current = await session.loopFor(sessionID)
          const unit = await session.unitOf(sessionID)
          const details = {
            sessionID,
            unit: unit ?? config.unit,
            reason: event.data.reason,
            summaryBytes: event.data.text.length,
            tokens: event.data.tokens,
            cost: event.data.cost,
            phase: current.state.phase,
            round: current.state.round,
          }
          const handedSealed = current.state.phase === "handed" && loop.sealedRound(current)
          if (current.state.phase !== "compacting" && !handedSealed) {
            // A compaction with no order before it was sealed by the hook and
            // starts no round; its end only clears the wait. No continuation
            // follows a compaction the plugin did not order.
            if (
              current.state.noOrderCompaction &&
              (current.state.phase === "waiting" || current.state.phase === "continued")
            ) {
              if (!loop.sealedRound(current)) {
                log("compaction-ended-unsealed", { sessionID, round: current.state.round })
                await loop.stopOnStorageError(
                  sessionID,
                  current,
                  "compaction-ended-unsealed",
                  "the period was not sealed",
                )
                continue
              }
              current.noOrderCompactionEnded()
              await session.saveLoop(sessionID, current)
              block?.invalidate()
              log("compaction-ended", { ...details, kind: "no-order", continued: false })
              continue
            }
            log("compaction-ended-unrelated", details)
            continue
          }
          log("compaction-ended", details)
          if (!loop.sealedRound(current)) {
            log("compaction-ended-unsealed", { sessionID, round: current.state.round })
            await loop.stopOnStorageError(sessionID, current, "compaction-ended-unsealed", "the round was not sealed")
            continue
          }
          if (handedSealed) current.handedCompactionStarted()
          if (!current.compacted()) {
            log("compaction-continue-refused", { sessionID, phase: current.state.phase })
            continue
          }
          await session.saveLoop(sessionID, current)
          block?.invalidate()
          await loop.continueAfterCompaction(sessionID, current, "compaction-ended")
          continue
        }

        if (event.type === "session.compaction.failed") {
          const sessionID = event.data.sessionID
          if (watchOnly) {
            log("watch-compaction-failed", {
              sessionID,
              reason: event.data.reason,
              error: String(event.data.error),
              step: session.watchFor(sessionID).steps,
            })
            continue
          }
          const current = await session.loopFor(sessionID)
          current.failed("compaction-failed")
          await session.saveLoop(sessionID, current)
          log("compaction-failed", {
            sessionID,
            reason: event.data.reason,
            error: String(event.data.error),
            phase: current.state.phase,
          })
          try {
            await ctx.session.synthetic({
              sessionID,
              text: lines.compactionStop(String(event.data.error)),
              delivery: "steer",
              metadata: { source: "contexture-plugin", step: "compaction-stop", round: current.state.round },
            })
          } catch (error) {
            log("compaction-stop-message-failed", { sessionID, error: String(error) })
          }
          continue
        }
      }
    } catch (error) {
      if (!controller.signal.aborted) log("event-loop-error", { error: String(error) })
    }
  })()

  return controller
}
