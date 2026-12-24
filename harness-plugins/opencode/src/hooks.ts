import { nativeCheck } from "../../core/src/guard"
import * as lines from "../../core/src/lines"
import type { Loop } from "../../core/src/phase"
import { adviceLine } from "../../core/src/weight"
import type { BlockRuntime } from "./block"
import type { Config } from "./config"
import type { PluginContext } from "./deps"
import { orderIDOf, syntheticID } from "./ids"
import type { LoopRuntime } from "./loop"
import type { Log } from "./log"
import type { Metering } from "./metering"
import type { ReplayRuntime } from "./replay"
import type { Session, SessionState } from "./state"
import type { TextGate } from "./texts"

/**
 * The session hooks: every request, the compaction, the idle boundary, and the
 * user's prompt. They read no ctx output: the request hook delegates the replay
 * placement to the replay runtime, and the loop acts only through the phase
 * machine. A lane is a child session: it gets the replay and runs no loop of its
 * own.
 */

export interface ContextEvent {
  sessionID: string
  agent?: string
  model?: { providerID?: string; id?: string }
  system: unknown[]
  messages: unknown[]
  tools?: Record<string, unknown>
  options: { maxTokens?: number }
}

export interface CompactionEvent {
  sessionID: string
  messages: unknown[]
  system: unknown[]
  result?: { summary: string; metadata?: Record<string, unknown> }
}

export interface IdleEvent {
  sessionID: string
  background?: unknown[]
}

export interface PromptEvent {
  sessionID: string
  prompt?: { text?: string }
}

export interface HooksDeps {
  ctx: PluginContext
  config: Config
  watchOnly: boolean
  session: Session
  state: SessionState
  meter: Metering
  loop: LoopRuntime
  replay: ReplayRuntime
  texts: TextGate
  block: BlockRuntime
  log: Log
  hook: <E>(name: string, handler: (event: E) => Promise<void>) => Promise<unknown>
}

export async function registerHooks(deps: HooksDeps): Promise<void> {
  const { ctx, config, watchOnly, session, state, meter, loop, replay, texts, block, log, hook } = deps

  const laneOf = (sessionID: string): string | null => {
    const parent = state.children.get(sessionID)
    return typeof parent === "string" ? parent : null
  }

  const orderBody = async (): Promise<string> =>
    config.handoffOrder !== "" ? config.handoffOrder : block.order("unit")

  // A step awaits a compaction, or a continuation already claimed this round:
  // no synthetic line may follow beside either one.
  const raced = (current: Loop) =>
    (current.state.awaitingStep && current.state.phase !== "compacting") ||
    (current.state.round > 0 && current.state.continuationRound === current.state.round)

  const announceHeld = async (
    sessionID: string,
    unit: string | null,
    reason: string,
    text: string,
    detail: Record<string, unknown> = {},
  ): Promise<void> => {
    log("guard", { sessionID, unit, reason, text: (detail as { text?: unknown }).text, detail })
    try {
      await ctx.session.synthetic({
        sessionID,
        text,
        metadata: { source: "contexture-plugin", step: "guard", reason },
      })
      log("guard-line", { sessionID, reason, bytes: Buffer.byteLength(text) })
    } catch (error) {
      log("guard-line-failed", { sessionID, reason, error: String(error) })
    }
  }

  await hook<ContextEvent>("context", async (event) => {
    if (watchOnly) {
      const key = event.model?.providerID && event.model?.id ? event.model.providerID + "/" + event.model.id : ""
      if (key !== "") state.modelBySession.set(event.sessionID, key)
      await meter.resolveLine(event.model)
      log("watch-request", {
        sessionID: event.sessionID,
        agent: event.agent,
        child: state.children.get(event.sessionID) ?? null,
        systemParts: event.system.length,
        messages: event.messages.length,
        line: meter.lineNow(),
        recordBytes: session.watchFor(event.sessionID).bytes,
      })
      return
    }
    const parent = laneOf(event.sessionID)
    const unit = (await session.unitOf(event.sessionID)) ?? (parent !== null ? await session.unitOf(parent) : null)
    const key = event.model?.providerID && event.model?.id ? event.model.providerID + "/" + event.model.id : ""
    if (key !== "") state.modelBySession.set(event.sessionID, key)
    await meter.resolveLine(event.model)
    // The three held texts are checked once per session, before the first
    // change to any request: a workspace whose loader or law layer is not what
    // the plugin holds is held with one line, and the agent boots by itself.
    if (!state.checked.has(event.sessionID)) {
      state.checked.add(event.sessionID)
      const differed = texts.check()
      if (differed !== null) {
        state.disabled.set(event.sessionID, "text-" + differed)
        await announceHeld(event.sessionID, unit, "text-" + differed, lines.heldLine(differed), { text: differed })
        return
      }
      log("texts-recognised", { sessionID: event.sessionID, texts: 3 })
    } else {
      const heldReason = session.held(event.sessionID)
      if (heldReason !== null && heldReason.startsWith("text-")) {
        const differed = texts.check()
        if (differed === null) {
          state.disabled.delete(event.sessionID)
          log("guard-cleared", {
            sessionID: event.sessionID,
            unit,
            previous: heldReason,
            reason: "texts-recognised",
          })
        } else {
          log("guard-held", { sessionID: event.sessionID, reason: heldReason })
          return
        }
      }
    }
    // A lane places the replay and runs no loop, so only a primary session
    // checks OpenCode's line. Every session's replay is weighed at placement.
    if (parent === null && !state.started.has(event.sessionID)) {
      state.started.add(event.sessionID)
      const g = meter.gaugeNow(event.sessionID)
      const check = g
        ? nativeCheck(g, config.nativeLineTokens)
        : { ok: false as const, reason: "unknown-window" as const, native: config.nativeLineTokens, required: 0 }
      if (!check.ok) {
        state.disabled.set(event.sessionID, check.reason)
        await announceHeld(
          event.sessionID,
          unit,
          check.reason,
          lines.guardLine(check.reason, state.line, state.reserve, check.native, check.required),
          {
            nativeLineTokens: config.nativeLineTokens,
            line: state.line,
            reserve: state.reserve,
            required: check.required,
          },
        )
        return
      }
      if (unit) {
        const stored = await replay.stored(event.sessionID)
        if (stored && stored.complete) {
          const current = await session.loopFor(event.sessionID)
          if (current.state.weight.bytes !== stored.bytes) {
            await meter.weigh(event.sessionID, current, unit, stored.bytes, "restore", String(stored.period))
          }
        } else if (!stored) {
          // A mapped session with no stored replay is a restart with the row
          // gone; the first request rebuilds the block and the replay places
          // the shorter period in front of the stored messages.
          block.invalidate()
          log("block-rebuilt", { sessionID: event.sessionID, unit, point: "restart" })
        }
      }
    }
    if (session.held(event.sessionID)) {
      log("guard-held", { sessionID: event.sessionID, reason: session.held(event.sessionID) })
      return
    }
    // A failed compaction whose stored period and record hash prove it landed
    // clears the stop: the loop adopts the stored period, or rebuilds the next
    // one once when the record moved, without a second round or stamp.
    if (parent === null) {
      const failed = await session.loopFor(event.sessionID)
      if (failed.state.phase === "failed" && unit) {
        const stored = await replay.stored(event.sessionID)
        if (
          stored === null ||
          !stored.complete ||
          stored.start !== "compaction" ||
          stored.sealedHash === "" ||
          (stored.round ?? 0) !== failed.state.round ||
          failed.state.sealed !== failed.state.round
        ) {
          log("loop-recovery-refused", {
            sessionID: event.sessionID,
            unit,
            round: failed.state.round,
            reason: "the stored period does not prove the compaction",
          })
        } else {
          const fresh = await loop.recordHash(unit)
          if (fresh !== null && fresh.hash === stored.sealedHash) {
            failed.recovered()
            await session.saveLoop(event.sessionID, failed)
            log("loop-recovered", {
              sessionID: event.sessionID,
              unit,
              round: failed.state.round,
              mode: "adopted",
              period: stored.period,
              sealedHash: stored.sealedHash,
              hash: fresh.hash,
            })
          } else {
            try {
              const record = await replay.buildNext(event.sessionID, unit, failed.state.round)
              if (record) {
                failed.stamped(record.anchor, record.period)
                failed.recovered()
                await session.saveLoop(event.sessionID, failed)
                log("loop-recovered", {
                  sessionID: event.sessionID,
                  unit,
                  round: failed.state.round,
                  mode: "rebuilt",
                  period: record.period,
                  sealedHash: stored.sealedHash,
                  hash: fresh?.hash ?? null,
                  bytes: record.bytes,
                })
              } else {
                log("loop-recovery-refused", {
                  sessionID: event.sessionID,
                  unit,
                  round: failed.state.round,
                  reason: "the next period could not be built",
                })
              }
            } catch (error) {
              log("loop-recovery-failed", {
                sessionID: event.sessionID,
                unit,
                round: failed.state.round,
                error: String(error),
              })
            }
          }
        }
      }
    }
    // The law block goes into the system prompt and the loader leaves every
    // carrier before the replay is placed. A lane's first request rebuilds the
    // block first, so the lane never carries an earlier period's bytes. A
    // carrier whose loader text is not the held one holds the session, as the
    // workspace files do.
    if (parent !== null && !state.lanes.has(event.sessionID)) {
      state.lanes.add(event.sessionID)
      block.invalidate()
      log("block-rebuilt", { sessionID: event.sessionID, parent, point: "lane" })
    }
    const laws = await block.place(event, unit)
    if (laws.kind === "held") {
      state.disabled.set(event.sessionID, "text-" + laws.text)
      await announceHeld(event.sessionID, unit, "text-" + laws.text, lines.heldLine(laws.text), { text: laws.text })
      return
    }
    if (laws.kind === "refused") {
      state.disabled.set(event.sessionID, "block")
      await announceHeld(event.sessionID, unit, "block", lines.blockLine(laws.command), {
        command: laws.command,
        code: laws.code,
      })
      return
    }
    const current = parent === null ? await session.loopFor(event.sessionID) : null
    const keepActive =
      current !== null && (current.state.phase === "handed" || current.state.phase === "compacting")
    const placed = await replay.place(event, keepActive ? { keepActive: true } : undefined)
    if (session.held(event.sessionID)) {
      log("guard-held", { sessionID: event.sessionID, reason: session.held(event.sessionID), placed: placed !== null })
      return
    }
    if (parent !== null || current === null) {
      log("lane-request", {
        sessionID: event.sessionID,
        parent,
        unit,
        agent: event.agent,
        systemParts: event.system.length,
        messages: event.messages.length,
        line: meter.lineNow(),
        placed: placed === null ? "none" : "placed",
      })
      return
    }
    if (unit) {
      if (current.state.weight.pending) {
        log("weight-pending", {
          sessionID: event.sessionID,
          unit,
          round: current.state.round,
          tokens: current.state.weight.tokens,
          room: current.state.weight.room,
          percent: Number((current.state.weight.percent * 100).toFixed(2)),
          above: current.state.weight.above,
          half: current.state.weight.half,
        })
      }
      if (current.state.bound) {
        event.options.maxTokens = config.handoffOutputTokens
        current.state.bound = false
        log("handoff-bound", { sessionID: event.sessionID, round: current.state.round })
      }
    }
    log("request", {
      sessionID: event.sessionID,
      agent: event.agent,
      unit,
      child: state.children.get(event.sessionID) ?? null,
      systemParts: event.system.length,
      messages: event.messages.length,
      tools: Object.keys(event.tools ?? {}).sort(),
      phase: current.state.phase,
      round: current.state.round,
      total: current.state.total,
      line: state.line,
      productLine: state.productLine,
      nativeLineTokens: config.nativeLineTokens,
      placed: placed === null ? "none" : "placed",
    })
  })

  await hook<CompactionEvent>("compaction", async (event) => {
    if (watchOnly) {
      log("watch-compaction", {
        sessionID: event.sessionID,
        messages: event.messages.length,
        systemParts: event.system.length,
      })
      return
    }
    const parent = laneOf(event.sessionID)
    if (parent !== null) {
      log("lane-compaction", {
        sessionID: event.sessionID,
        parent,
        messages: event.messages.length,
        systemParts: event.system.length,
        reason: "lanes run no loop of their own; the native compaction stands",
      })
      return
    }
    if (session.held(event.sessionID)) {
      log("compaction-hook-held", {
        sessionID: event.sessionID,
        reason: session.held(event.sessionID),
        messages: event.messages.length,
      })
      return
    }
    const mapped = await session.unitOf(event.sessionID)
    const unit = mapped ?? config.unit
    let current = state.loops.get(event.sessionID)
    if (mapped && !current) current = await session.loopFor(event.sessionID)
    const round = current?.state.round ?? 0
    const phase = current?.state?.phase ?? "unmapped"
    // Only an accepted handoff answers with the fixed summary. Ordered, handoff
    // and native phases leave the result unset, so OpenCode writes its own
    // model summary; an open crossing's next period is sealed first. A primary
    // session with its unit that is waiting or continuing seals a new period
    // with no order before it, and OpenCode's own summary stands.
    const kind =
      phase === "compacting" || phase === "handed"
        ? "plugin"
        : phase === "ordered" || phase === "handoff" || phase === "native"
          ? "native-handoff"
          : mapped && (phase === "waiting" || phase === "continued")
            ? "no-order"
            : "native"
    let sealed = false
    if (current && kind === "native-handoff") {
      try {
        await loop.sealRound(event.sessionID, current, "native-compaction")
        current.nativeCompactionStarted()
        await session.saveLoop(event.sessionID, current)
        sealed = true
      } catch (error) {
        current.failed("native-seal-failed")
        await session.saveLoop(event.sessionID, current)
        log("native-seal-failed", {
          sessionID: event.sessionID,
          unit,
          round,
          phase,
          error: String(error),
        })
      }
    }
    if (current && kind === "no-order") {
      // Mark the no-order compaction in flight before awaiting sealRound so a
      // concurrent step.ended event cannot open a crossing during the build.
      current.noOrderCompactionStarted()
      try {
        await loop.sealRound(event.sessionID, current, "no-order-compaction", { force: true })
        if (
          current.state.phase === "ordered" ||
          current.state.phase === "handoff" ||
          current.state.phase === "native"
        ) {
          current.nativeCompactionStarted()
        }
        await session.saveLoop(event.sessionID, current)
        sealed = true
      } catch (error) {
        current.failed("no-order-seal-failed")
        await session.saveLoop(event.sessionID, current)
        log("no-order-seal-failed", {
          sessionID: event.sessionID,
          unit,
          round,
          phase,
          period: current.state.period,
          error: String(error),
        })
      }
    }
    if (kind === "plugin") {
      if (current && phase === "handed" && loop.sealedRound(current)) {
        current.handedCompactionStarted()
        await session.saveLoop(event.sessionID, current)
      }
      const summary = lines.summary(unit, round)
      const keep = orderIDOf(
        event.messages,
        current?.state.orderID ?? "",
        current?.state.orderText ?? "",
      )
      event.result = {
        summary,
        metadata: keep.id !== "" ? { keepID: keep.id } : undefined,
      }
      const pluginLog: Record<string, unknown> = {
        sessionID: event.sessionID,
        unit,
        phase,
        round,
        period: current?.state.period ?? 0,
        kind,
        messages: event.messages.length,
        systemParts: event.system.length,
        summaryBytes: summary.length,
        supplied: true,
        sealed: false,
        noModelCall: true,
        keepID: keep.id || undefined,
        keepIDSource: keep.source,
      }
      if (current && current.state.phase !== phase) {
        pluginLog.afterPhase = current.state.phase
      }
      log("compaction-hook", pluginLog)
      return
    }
    const hookLog: Record<string, unknown> = {
      sessionID: event.sessionID,
      unit,
      phase,
      round,
      period: current?.state.period ?? 0,
      kind,
      messages: event.messages.length,
      systemParts: event.system.length,
      summaryBytes: 0,
      supplied: false,
      sealed,
      noModelCall: false,
    }
    if (current && (current.state.phase !== phase || current.state.round !== round)) {
      hookLog.afterPhase = current.state.phase
      hookLog.afterRound = current.state.round
    }
    log("compaction-hook", hookLog)
  })

  await hook<IdleEvent>("experimental.idle", async (event) => {
    if (watchOnly) return
    if (laneOf(event.sessionID) !== null) {
      log("lane-idle", { sessionID: event.sessionID, parent: laneOf(event.sessionID) })
      return
    }
    if (session.held(event.sessionID)) {
      log("guard-held", { sessionID: event.sessionID, reason: session.held(event.sessionID), step: "idle" })
      return
    }
    const current = await session.loopFor(event.sessionID)
    const unit = await session.unitOf(event.sessionID)
    if (!unit) {
      log("idle-unmapped", { sessionID: event.sessionID, child: state.children.get(event.sessionID) ?? null })
      return
    }
    if (current.state.awaitingStep && current.state.phase !== "compacting") {
      log("idle-awaiting-step", {
        sessionID: event.sessionID,
        unit,
        round: current.state.round,
        phase: current.state.phase,
      })
      return
    }
    const entryPhase = current.state.phase
    await loop.refreshTotal(event.sessionID, current)
    if (entryPhase === "compacting" && current.state.phase !== "compacting") {
      log("idle-compaction-moved", {
        sessionID: event.sessionID,
        unit,
        round: current.state.round,
        phase: current.state.phase,
        continuationRound: current.state.continuationRound,
      })
      await session.saveLoop(event.sessionID, current)
      return
    }
    if (current.state.awaitingStep && current.state.phase !== "compacting") {
      log("idle-awaiting-step-late", {
        sessionID: event.sessionID,
        unit,
        round: current.state.round,
        phase: current.state.phase,
      })
      await session.saveLoop(event.sessionID, current)
      return
    }
    if (current.state.phase === "waiting" || current.state.phase === "continued" || current.state.phase === "ordered") {
      if (state.line > 0) {
        current.observe(current.state.total, "idle")
      } else {
        log("observe-skipped", {
          sessionID: event.sessionID,
          unit,
          round: current.state.round,
          phase: current.state.phase,
          total: current.state.total,
          finish: "idle",
          reason: "unresolved-line",
        })
      }
    }
    if (current.state.awaitingStep && current.state.phase !== "compacting") {
      log("idle-awaiting-step-late", {
        sessionID: event.sessionID,
        unit,
        round: current.state.round,
        phase: current.state.phase,
      })
      await session.saveLoop(event.sessionID, current)
      return
    }
    if (raced(current)) {
      log("idle-raced", {
        sessionID: event.sessionID,
        unit,
        round: current.state.round,
        step: "observe",
        continuationRound: current.state.continuationRound,
      })
      await session.saveLoop(event.sessionID, current)
      return
    }
    if (current.state.phase === "ordered" && current.state.recordHash === "") {
      const baseline = await loop.recordHash(unit)
      if (!baseline) {
        current.abandonCrossing()
        await session.saveLoop(event.sessionID, current)
        log("record-baseline-failed", {
          sessionID: event.sessionID,
          unit,
          round: current.state.round,
          reason: "the first load page failed; no order is served",
        })
        return
      }
      current.setBaseline(baseline.hash)
      if (current.state.stopped) {
        await session.saveLoop(event.sessionID, current)
        log("idle-held", { sessionID: event.sessionID, unit, round: current.state.round, reason: "stopped" })
        return
      }
    }
    const decision = current.idle()
    log("idle", {
      sessionID: event.sessionID,
      unit,
      phase: current.state.phase,
      round: current.state.round,
      total: current.state.total,
      line: state.line,
      decision: decision.kind,
      hold: decision.kind === "held" ? decision.reason : undefined,
      nativeCompaction: current.state.nativeCompaction,
      weightPending: current.state.weight.pending,
      weightTokens: current.state.weight.tokens,
      weightRoom: current.state.weight.room,
      weightAbove: current.state.weight.above,
    })
    if (decision.kind === "advice") {
      const text = adviceLine(current.state.weight)
      try {
        await ctx.session.synthetic({
          sessionID: event.sessionID,
          text,
          metadata: { source: "contexture-plugin", step: "weight-advice", round: current.state.round },
        })
        current.serveAdvice()
        await session.saveLoop(event.sessionID, current)
        log("weight-advice", {
          sessionID: event.sessionID,
          unit,
          round: current.state.round,
          tokens: current.state.weight.tokens,
          room: current.state.weight.room,
          quarter: current.state.weight.quarter,
          percent: Number((current.state.weight.percent * 100).toFixed(2)),
          bytes: current.state.weight.bytes,
          above: current.state.weight.above,
          advised: current.state.weight.advised,
          pending: current.state.weight.pending,
          lineBytes: Buffer.byteLength(text),
        })
      } catch (error) {
        log("weight-advice-failed", { sessionID: event.sessionID, unit, error: String(error) })
      }
      return
    }
    if (decision.kind === "order") {
      const text = lines.order(await orderBody(), unit, current.state.round)
      await session.saveLoop(event.sessionID, current)
      if (raced(current) || current.state.stopped) {
        log("idle-raced", { sessionID: event.sessionID, unit, round: current.state.round, step: "order" })
        return
      }
      const admitted = await ctx.session.synthetic({
        sessionID: event.sessionID,
        text,
        metadata: { source: "contexture-plugin", step: "order", round: current.state.round },
      })
      current.orderIdentity(syntheticID(admitted), text)
      await session.saveLoop(event.sessionID, current)
      log("order-injected", {
        sessionID: event.sessionID,
        unit,
        round: current.state.round,
        via: "idle",
        finish: current.state.finish,
        anchor: current.state.anchor,
        recordHash: current.state.recordHash,
        orderID: current.state.orderID,
        continuationDue: current.state.continuationDue,
      })
      return
    }
    if (decision.kind === "order-retry") {
      const text = lines.orderRetry(await orderBody(), unit, current.state.round)
      await session.saveLoop(event.sessionID, current)
      if (raced(current) || current.state.stopped) {
        log("idle-raced", { sessionID: event.sessionID, unit, round: current.state.round, step: "order-retry" })
        return
      }
      const admitted = await ctx.session.synthetic({
        sessionID: event.sessionID,
        text,
        metadata: { source: "contexture-plugin", step: "order-retry", round: current.state.round },
      })
      current.orderIdentity(syntheticID(admitted), text)
      await session.saveLoop(event.sessionID, current)
      log("order-retried", {
        sessionID: event.sessionID,
        unit,
        round: current.state.round,
        try: current.state.handoffTries,
        orderID: current.state.orderID,
      })
      return
    }
    if (decision.kind === "native") {
      await session.saveLoop(event.sessionID, current)
      log("handoff-abandoned", {
        sessionID: event.sessionID,
        unit,
        round: current.state.round,
        via: "idle",
        tries: current.state.handoffTries,
        reason: "no handoff after one repeat; the compaction is left to OpenCode",
      })
      return
    }
    if (decision.kind === "compact") {
      if (raced(current) || current.state.stopped) {
        log("idle-raced", {
          sessionID: event.sessionID,
          unit,
          round: current.state.round,
          step: "compact",
          stopped: current.state.stopped,
        })
        return
      }
      current.compactionRequested()
      await session.saveLoop(event.sessionID, current)
      log("compaction-requested", {
        sessionID: event.sessionID,
        unit,
        round: current.state.round,
        via: decision.via,
        handoffDone: current.state.handoffDone,
        entry: current.state.entry,
        anchor: current.state.anchor,
        recordHash: current.state.recordHash,
        orderID: current.state.orderID,
        continuationDue: current.state.continuationDue,
        total: current.state.total,
      })
      try {
        await ctx.session.compact({ sessionID: event.sessionID })
      } catch (error) {
        current.failed("compaction-request-failed")
        await session.saveLoop(event.sessionID, current)
        log("compaction-request-failed", { sessionID: event.sessionID, error: String(error) })
        await loop.stopOnStorageError(event.sessionID, current, "compaction-request-failed", error)
      }
      return
    }
    if (decision.kind === "held") {
      log("idle-held", {
        sessionID: event.sessionID,
        unit,
        round: current.state.round,
        reason: decision.reason,
        stopped: current.state.stopped,
      })
      return
    }
    if (current.state.phase === "compacting" && current.state.continuationRound !== current.state.round) {
      if (current.state.nativeCompaction) {
        log("native-compaction-awaiting", {
          sessionID: event.sessionID,
          unit,
          round: current.state.round,
          nativeCompaction: true,
        })
        return
      }
      const compactionEnded = () => current.state.phase !== "compacting"
      await loop.waitFor(
        () => current.state.continuationRound === current.state.round || compactionEnded(),
        4000,
      )
      if (compactionEnded()) {
        await session.saveLoop(event.sessionID, current)
        return
      }
      if (current.state.continuationRound !== current.state.round) {
        if (!loop.sealedRound(current)) {
          log("compaction-unsealed", { sessionID: event.sessionID, round: current.state.round })
          await loop.stopOnStorageError(
            event.sessionID,
            current,
            "compaction-unsealed",
            "the round was not sealed before the compaction",
          )
          return
        }
        if (current.markCompactionRetried()) {
          await session.saveLoop(event.sessionID, current)
          log("compaction-retry", {
            sessionID: event.sessionID,
            unit,
            round: current.state.round,
            phase: current.state.phase,
          })
          try {
            await ctx.session.compact({ sessionID: event.sessionID })
          } catch (error) {
            log("compaction-request-failed", { sessionID: event.sessionID, error: String(error) })
            await loop.stopOnStorageError(event.sessionID, current, "compaction-request-failed", error)
            return
          }
          await loop.waitFor(
            () => current.state.continuationRound === current.state.round || compactionEnded(),
            4000,
          )
          if (compactionEnded()) {
            await session.saveLoop(event.sessionID, current)
            return
          }
        }
        if (current.state.continuationRound !== current.state.round) {
          log("compaction-ended-missing", { sessionID: event.sessionID, round: current.state.round })
          current.compacted()
          await session.saveLoop(event.sessionID, current)
          await loop.continueAfterCompaction(event.sessionID, current, "idle-fallback")
        }
      }
      return
    }
  })

  await hook<PromptEvent>("prompt", async (event) => {
    const text = event.prompt?.text ?? ""
    if (watchOnly) {
      log("watch-prompt", {
        sessionID: event.sessionID,
        bytes: Buffer.byteLength(text),
        child: state.children.get(event.sessionID) ?? null,
        unit: session.watchFor(event.sessionID).unit || undefined,
      })
      return
    }
    const parent = laneOf(event.sessionID)
    if (parent !== null) {
      log("lane-prompt", { sessionID: event.sessionID, parent, bytes: Buffer.byteLength(text) })
      return
    }
    if (session.held(event.sessionID)) {
      log("guard-held", { sessionID: event.sessionID, reason: session.held(event.sessionID), step: "prompt" })
      return
    }
    const current = await session.loopFor(event.sessionID)
    if (current.state.stopped) {
      current.userPrompted()
      await session.saveLoop(event.sessionID, current)
      log("user-prompt", { sessionID: event.sessionID, clearedStop: true, round: current.state.round })
    }
    log("prompt", {
      sessionID: event.sessionID,
      bytes: Buffer.byteLength(text),
      child: state.children.get(event.sessionID) ?? null,
      mapped: await session.unitOf(event.sessionID),
    })
  })
}
