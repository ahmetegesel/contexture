/**
 * The loop as a state machine, free of OpenCode's types.
 *
 * waiting -> ordered -> handoff -> handed -> compacting -> continued -> waiting
 *
 * "ordered" is the moment the gauge crossed the line: the adapter fetches the
 * record, keeps its hash, and serves the order at the next request (mid-turn) or
 * as a synthetic at idle. "handoff" is the bounded window in which the agent
 * writes the record and calls the handoff tool; only the tool, after a fresh
 * record hash differs from the baseline, accepts. The order repeats once, at
 * the next step or at idle, then the loop enters "native": it stops insisting
 * and leaves the compaction to OpenCode. "compacting" waits for the compaction:
 * the adapter builds the next period's replay with its stamp last, then
 * compacts and continues, or leaves a native compaction to write its own
 * summary. A compaction with no order before it seals a new period from
 * waiting without starting a round; the next request places that period. A
 * failed compaction stops the loop instead of continuing on a broken record;
 * a failure whose stored period and record hash prove the compaction landed
 * recovers to the state after it.
 *
 * At idle the loop waits, or holds on the user's stop; it never reads the
 * record's text to decide whether to carry the agent on.
 */

import { emptyWeight, observeWeight, serveWeight, type WeightReading, type WeightState } from "./weight"

export type Phase = "waiting" | "ordered" | "handoff" | "handed" | "compacting" | "continued" | "native" | "failed"

export interface Limits {
  line: number
  handoffSteps: number
  handoffTries: number
}

export interface LoopState {
  phase: Phase
  round: number
  total: number
  finish: string
  handoffSteps: number
  handoffTries: number
  handoffDone: boolean
  entry: string
  /** The load pages' hash kept when the crossing was observed, before the order. */
  recordHash: string
  /** The order message's id, the compaction's keepID when it can be read. */
  orderID: string
  /** The exact order text, the id fallback when the synthetic call returns none. */
  orderText: string
  /** True only when the crossing happened while the agent was still calling tools. */
  continuationDue: boolean
  /** The text after /handoff, sent as the fresh period's first message once. */
  manualMessage: string
  compactions: number
  stamps: number
  orderServed: "none" | "next-step" | "idle"
  anchor: string
  bound: boolean
  sealed: number
  /** The last period this loop adopted or sealed; 0 before the first build. */
  period: number
  /** A compaction with no order before it is in flight; the ended event clears it. */
  noOrderCompaction: boolean
  continuationRound: number
  awaitingStep: boolean
  compactionRequestedRound: number
  compactionRetried: boolean
  /** The compaction in flight is OpenCode's own, so no manual retry follows it. */
  nativeCompaction: boolean
  stopped: boolean
  /** The half-room warning was served once for this loop. */
  halfWarned: boolean
  weight: WeightState
}

export type ObserveResult =
  | { kind: "none" }
  | { kind: "crossed" }
  | { kind: "continued" }
  | { kind: "handoff-retry" }
  | { kind: "handoff-abandoned" }

export type RequestResult = { kind: "order" } | { kind: "none" }

export type IdleResult =
  | { kind: "order" }
  | { kind: "order-retry" }
  | { kind: "compact"; via: "tool" }
  | { kind: "native" }
  | { kind: "advice" }
  | { kind: "held"; reason: "stopped" }
  | { kind: "none" }

export type HandoffResult = { kind: "accepted" } | { kind: "refused"; reason: string }

const initial = (): LoopState => ({
  phase: "waiting",
  round: 0,
  total: 0,
  finish: "unknown",
  handoffSteps: 0,
  handoffTries: 0,
  handoffDone: false,
  entry: "",
  recordHash: "",
  orderID: "",
  orderText: "",
  continuationDue: false,
  manualMessage: "",
  compactions: 0,
  stamps: 0,
  orderServed: "none",
  anchor: "",
  bound: false,
  sealed: 0,
  period: 0,
  noOrderCompaction: false,
  continuationRound: 0,
  awaitingStep: false,
  compactionRequestedRound: 0,
  compactionRetried: false,
  nativeCompaction: false,
  stopped: false,
  halfWarned: false,
  weight: emptyWeight(),
})

export class Loop {
  readonly state: LoopState

  constructor(
    readonly limits: Limits,
    state: Partial<LoopState> = {},
  ) {
    this.state = { ...initial(), ...state }
    this.state.weight = { ...emptyWeight(), ...(this.state.weight ?? {}) }
  }

  observe(total: number, finish = "unknown"): ObserveResult {
    const s = this.state
    s.total = total
    s.finish = finish
    // A no-order compaction is in flight: neither clear the wait nor open a
    // new crossing while OpenCode is compacting this session.
    if (s.noOrderCompaction) return { kind: "none" }
    // An idle boundary is never a model step: it cannot clear the wait a
    // compaction set, and it must not cross a second time beside a continuation.
    if (finish === "idle" && s.awaitingStep) return { kind: "none" }
    s.awaitingStep = false
    if (s.phase === "handoff") {
      s.handoffSteps += 1
      if (s.handoffSteps >= this.limits.handoffSteps && !s.handoffDone) {
        if (s.handoffTries < this.limits.handoffTries) {
          s.handoffTries += 1
          s.handoffSteps = 0
          s.bound = true
          return { kind: "handoff-retry" }
        }
        this.abandonHandoff()
        return { kind: "handoff-abandoned" }
      }
      return { kind: "none" }
    }
    if (s.phase !== "waiting" && s.phase !== "continued") return { kind: "none" }
    if (total < this.limits.line) {
      if (s.phase === "continued") {
        s.phase = "waiting"
        return { kind: "continued" }
      }
      return { kind: "none" }
    }
    s.round += 1
    s.phase = "ordered"
    s.handoffSteps = 0
    s.handoffTries = 0
    s.handoffDone = false
    s.entry = ""
    s.recordHash = ""
    s.orderID = ""
    s.orderText = ""
    s.continuationDue = false
    return { kind: "crossed" }
  }

  /** The record baseline was fetched; the order may now be served. */
  setBaseline(hash: string): void {
    this.state.recordHash = hash
  }

  /** The synthetic call's returned id and the text it admitted. */
  orderIdentity(id: string, text: string): void {
    this.state.orderID = id
    this.state.orderText = text
  }

  /** The baseline fetch failed: no order was served, so the round never began. */
  abandonCrossing(): boolean {
    const s = this.state
    if (s.phase !== "ordered") return false
    s.phase = "waiting"
    s.round = Math.max(0, s.round - 1)
    s.recordHash = ""
    s.orderID = ""
    s.orderText = ""
    s.continuationDue = false
    return true
  }

  request(): RequestResult {
    const s = this.state
    if (s.phase !== "ordered") return { kind: "none" }
    s.phase = "handoff"
    s.handoffSteps = 0
    s.orderServed = "next-step"
    s.bound = true
    s.continuationDue = true
    return { kind: "order" }
  }

  /**
   * The human's /handoff starts a crossing from a resting loop: a new round,
   * the record baseline kept, the handoff phase, and no continuation after the
   * compaction, so the fresh period waits for the human's next message, unless
   * the command carried a text: that text is sent as the fresh period's first
   * message and the wait ends there.
   */
  manual(hash: string, text = ""): boolean {
    const s = this.state
    if (s.phase !== "waiting" && s.phase !== "continued") return false
    s.round += 1
    s.phase = "handoff"
    s.handoffSteps = 0
    s.handoffTries = 0
    s.handoffDone = false
    s.entry = ""
    s.recordHash = hash
    s.orderID = ""
    s.orderText = ""
    s.continuationDue = false
    s.manualMessage = text
    s.orderServed = "idle"
    s.bound = true
    s.stopped = false
    return true
  }

  /** The command's queued text, taken once. */
  takeManualMessage(): string {
    const text = this.state.manualMessage
    this.state.manualMessage = ""
    return text
  }

  idle(): IdleResult {
    const s = this.state
    if (s.awaitingStep) return { kind: "none" }
    if (s.phase === "failed") return { kind: "none" }
    if (s.phase === "native") return { kind: "none" }
    if (s.stopped) return { kind: "held", reason: "stopped" }
    if (s.phase === "ordered") {
      s.phase = "handoff"
      s.handoffSteps = 0
      s.orderServed = "idle"
      s.bound = true
      s.continuationDue = false
      return { kind: "order" }
    }
    if (s.phase === "handoff") {
      if (s.handoffTries < this.limits.handoffTries) {
        s.handoffTries += 1
        s.handoffSteps = 0
        s.orderServed = "idle"
        s.continuationDue = false
        s.bound = true
        return { kind: "order-retry" }
      }
      this.abandonHandoff()
      return { kind: "native" }
    }
    if (s.phase === "handed") {
      s.phase = "compacting"
      return { kind: "compact", via: "tool" }
    }
    if (s.phase !== "waiting") return { kind: "none" }
    if (s.weight.pending) return { kind: "advice" }
    return { kind: "none" }
  }

  handoff(entry: string): HandoffResult {
    const s = this.state
    if (s.phase !== "handoff" && s.phase !== "handed") {
      return { kind: "refused", reason: "no record order is open in this session" }
    }
    if (entry !== "") s.entry = entry
    s.handoffDone = true
    s.phase = "handed"
    return { kind: "accepted" }
  }

  weigh(reading: WeightReading): void {
    this.state.weight = observeWeight(this.state.weight, reading)
  }

  serveAdvice(): boolean {
    if (!this.state.weight.pending) return false
    this.state.weight = serveWeight(this.state.weight)
    return true
  }

  compactionRequested(): void {
    const s = this.state
    s.awaitingStep = true
    s.compactionRequestedRound = s.round
    s.compactionRetried = false
    s.nativeCompaction = false
    s.noOrderCompaction = false
  }

  /** An auto compaction arrived while handed with the round ready to compact. */
  handedCompactionStarted(): boolean {
    if (this.state.phase !== "handed") return false
    this.state.phase = "compacting"
    this.compactionRequested()
    return true
  }

  markCompactionRetried(): boolean {
    if (this.state.compactionRetried) return false
    this.state.compactionRetried = true
    return true
  }

  compacted(): boolean {
    const s = this.state
    if (s.phase !== "compacting") return false
    s.phase = "continued"
    s.compactions += 1
    s.handoffSteps = 0
    s.handoffTries = 0
    s.orderServed = "none"
    s.bound = false
    s.nativeCompaction = false
    s.total = 0
    s.awaitingStep = true
    return true
  }

  claimContinuation(): boolean {
    if (this.state.continuationRound === this.state.round) return false
    this.state.continuationRound = this.state.round
    return true
  }

  stamped(anchor: string, period: number, forRound?: number): void {
    this.state.stamps += 1
    this.state.anchor = anchor
    if (forRound === undefined || forRound === this.state.round) {
      this.state.sealed = this.state.round
    }
    this.state.period = period
  }

  /**
   * The session starts a new unit: the loop begins again for the new unit's
   * first period, with no round, no stamp, and no handoff from the old one.
   */
  switched(): void {
    const s = this.state
    s.phase = "waiting"
    s.round = 0
    s.total = 0
    s.finish = "unknown"
    s.handoffSteps = 0
    s.handoffTries = 0
    s.handoffDone = false
    s.entry = ""
    s.recordHash = ""
    s.orderID = ""
    s.orderText = ""
    s.continuationDue = false
    s.manualMessage = ""
    s.orderServed = "none"
    s.anchor = ""
    s.bound = false
    s.sealed = 0
    s.period = 0
    s.noOrderCompaction = false
    s.continuationRound = 0
    s.awaitingStep = false
    s.compactionRequestedRound = 0
    s.compactionRetried = false
    s.nativeCompaction = false
    s.halfWarned = false
    s.weight = emptyWeight()
  }

  /** A compaction with no order before it seals a period and starts no round. */
  noOrderCompactionStarted(): void {
    this.state.noOrderCompaction = true
    this.state.awaitingStep = true
  }

  /** The no-order compaction ended: clear the wait, count it, and send no continuation. */
  noOrderCompactionEnded(): boolean {
    const s = this.state
    if (!s.noOrderCompaction) return false
    s.noOrderCompaction = false
    s.awaitingStep = false
    s.total = 0
    s.compactions += 1
    return true
  }

  /**
   * No handoff came after the one repeat: stop insisting for this crossing and
   * leave the compaction to OpenCode. The loop holds until a native compaction
   * or a new prompt moves it.
   */
  abandonHandoff(): boolean {
    const s = this.state
    if (s.phase !== "handoff" && s.phase !== "ordered") return false
    s.phase = "native"
    s.continuationDue = false
    s.bound = false
    return true
  }

  /** A native compaction was observed for an open crossing: seal it and wait for the end. */
  nativeCompactionStarted(): void {
    this.state.phase = "compacting"
    this.compactionRequested()
    this.state.nativeCompaction = true
    this.state.noOrderCompaction = false
  }

  /** The user stopped the session: no order, retry, compaction, or continuation follows. */
  userStopped(): void {
    this.state.stopped = true
  }

  /** A new user prompt is a fresh instruction: the stop no longer holds. */
  userPrompted(): void {
    this.state.stopped = false
  }

  failed(reason: string): void {
    this.state.phase = "failed"
    this.state.finish = reason
    this.state.noOrderCompaction = false
  }

  /**
   * A failed compaction whose stored period and record hash prove it landed
   * returns the loop to the state after a compaction, with no new round and no
   * second stamp. The caller has already adopted or rebuilt the period.
   */
  recovered(): boolean {
    const s = this.state
    if (s.phase !== "failed") return false
    s.phase = "continued"
    s.finish = "recovered"
    s.total = 0
    s.handoffSteps = 0
    s.handoffTries = 0
    s.orderServed = "none"
    s.bound = false
    s.continuationDue = false
    s.compactionRequestedRound = 0
    s.compactionRetried = false
    s.nativeCompaction = false
    s.noOrderCompaction = false
    s.awaitingStep = true
    return true
  }
}
