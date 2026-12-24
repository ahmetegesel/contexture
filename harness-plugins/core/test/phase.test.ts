import { describe, expect, test } from "bun:test"
import { Loop, type Limits } from "../src/phase"
import { readingOf } from "../src/weight"

const limits = (over: Partial<Limits> = {}): Limits => ({
  line: 1000,
  handoffSteps: 4,
  handoffTries: 1,
  ...over,
})

describe("the loop", () => {
  test("crosses, orders at the next step, hands off, compacts, continues, and waits again", () => {
    const loop = new Loop(limits())
    expect(loop.observe(400).kind).toBe("none")
    expect(loop.observe(1000).kind).toBe("crossed")
    expect(loop.state.round).toBe(1)
    expect(loop.request().kind).toBe("order")
    expect(loop.state.phase).toBe("handoff")
    expect(loop.handoff("r1").kind).toBe("accepted")
    expect(loop.idle().kind).toBe("compact")
    expect(loop.compacted()).toBe(true)
    expect(loop.state.phase).toBe("continued")
    expect(loop.state.compactions).toBe(1)
    expect(loop.observe(900).kind).toBe("continued")
    expect(loop.state.phase).toBe("waiting")
  })

  test("a switched unit starts over with no round, stamp, or handoff from the old one", () => {
    const loop = new Loop(limits())
    loop.observe(1200)
    loop.request()
    loop.handoff("entry")
    loop.idle()
    loop.compacted()
    loop.stamped("A7", 4)
    loop.state.round = 2
    loop.switched()
    expect(loop.state.phase).toBe("waiting")
    expect(loop.state.round).toBe(0)
    expect(loop.state.sealed).toBe(0)
    expect(loop.state.period).toBe(0)
    expect(loop.state.anchor).toBe("")
    expect(loop.state.handoffDone).toBe(false)
    expect(loop.state.recordHash).toBe("")
    expect(loop.state.continuationDue).toBe(false)
  })

  test("a manual handoff keeps the command's text once and a switch clears it", () => {
    const loop = new Loop(limits())
    expect(loop.manual("baseline", "continue with X")).toBe(true)
    expect(loop.state.manualMessage).toBe("continue with X")
    expect(loop.takeManualMessage()).toBe("continue with X")
    expect(loop.state.manualMessage).toBe("")
    const second = new Loop(limits())
    second.manual("baseline", "second")
    second.switched()
    expect(second.state.manualMessage).toBe("")
  })

  test("orders at idle when the turn ends on the crossing step", () => {
    const loop = new Loop(limits())
    loop.observe(1200)
    expect(loop.state.phase).toBe("ordered")
    const decision = loop.idle()
    expect(decision.kind).toBe("order")
    expect(loop.state.orderServed).toBe("idle")
  })

  test("serves a retry once, then stops insisting and leaves the compaction", () => {
    const loop = new Loop(limits())
    loop.observe(1200)
    loop.request()
    expect(loop.idle().kind).toBe("order-retry")
    expect(loop.state.phase).toBe("handoff")
    expect(loop.state.bound).toBe(true)
    const fallback = loop.idle()
    expect(fallback.kind).toBe("native")
    expect(loop.state.phase).toBe("native")
    expect(loop.state.continuationDue).toBe(false)
    expect(loop.idle().kind).toBe("none")
  })

  test("does not accept a record write without the handoff tool", () => {
    const loop = new Loop(limits())
    loop.observe(1200)
    loop.request()
    expect(loop.idle().kind).toBe("order-retry")
    const fallback = loop.idle()
    expect(fallback.kind).toBe("native")
    expect(loop.state.compactions).toBe(0)
  })

  test("repeats the order once mid-turn, then abandons the crossing", () => {
    const loop = new Loop(limits())
    loop.observe(1200, "tool-calls")
    loop.request()
    expect(loop.observe(1200).kind).toBe("none")
    expect(loop.observe(1200).kind).toBe("none")
    expect(loop.observe(1200).kind).toBe("none")
    expect(loop.observe(1200).kind).toBe("handoff-retry")
    expect(loop.state.handoffTries).toBe(1)
    expect(loop.state.bound).toBe(true)
    expect(loop.observe(1200).kind).toBe("none")
    expect(loop.observe(1200).kind).toBe("none")
    expect(loop.observe(1200).kind).toBe("none")
    expect(loop.observe(1200).kind).toBe("handoff-abandoned")
    expect(loop.state.phase).toBe("native")
    expect(loop.observe(3000).kind).toBe("none")
  })

  test("a native compaction seals an abandoned crossing and waits for its end", () => {
    const loop = new Loop(limits())
    loop.observe(1200)
    loop.request()
    loop.idle()
    expect(loop.idle().kind).toBe("native")
    loop.nativeCompactionStarted()
    expect(loop.state.phase).toBe("compacting")
    expect(loop.state.nativeCompaction).toBe(true)
    expect(loop.state.awaitingStep).toBe(true)
    expect(loop.idle().kind).toBe("none")
    expect(loop.compacted()).toBe(true)
    expect(loop.state.phase).toBe("continued")
    expect(loop.state.nativeCompaction).toBe(false)
  })

  test("orders at every crossing for five crossings with no limit on handoffs", () => {
    const loop = new Loop(limits())
    for (let round = 1; round <= 5; round += 1) {
      if (round > 1) expect(loop.claimContinuation()).toBe(true)
      expect(loop.observe(2000).kind).toBe("crossed")
      expect(loop.state.round).toBe(round)
      expect(loop.idle().kind).toBe("order")
      expect(loop.handoff("r" + round).kind).toBe("accepted")
      expect(loop.idle().kind).toBe("compact")
      loop.compactionRequested()
      expect(loop.compacted()).toBe(true)
      expect(loop.state.phase).toBe("continued")
    }
  })

  test("a compaction with no order advances the period and not the round", () => {
    const loop = new Loop(limits())
    loop.state.round = 2
    loop.state.period = 3
    loop.state.sealed = 2
    loop.noOrderCompactionStarted()
    expect(loop.state.awaitingStep).toBe(true)
    expect(loop.state.noOrderCompaction).toBe(true)
    expect(loop.state.round).toBe(2)
    loop.stamped("A9", 4)
    expect(loop.state.period).toBe(4)
    expect(loop.state.stamps).toBe(1)
    expect(loop.state.sealed).toBe(2)
    expect(loop.state.round).toBe(2)
    expect(loop.noOrderCompactionEnded()).toBe(true)
    expect(loop.state.noOrderCompaction).toBe(false)
    expect(loop.state.awaitingStep).toBe(false)
    expect(loop.state.compactions).toBe(1)
    expect(loop.state.round).toBe(2)
    expect(loop.noOrderCompactionEnded()).toBe(false)
  })

  test("claims one continuation per round", () => {
    const loop = new Loop(limits())
    loop.observe(1200)
    loop.request()
    loop.handoff("r1")
    loop.idle()
    loop.compacted()
    expect(loop.state.awaitingStep).toBe(true)
    expect(loop.claimContinuation()).toBe(true)
    expect(loop.claimContinuation()).toBe(false)
    loop.observe(1500)
    expect(loop.state.awaitingStep).toBe(false)
    expect(loop.state.round).toBe(2)
    loop.request()
    loop.handoff("r2")
    loop.idle()
    loop.compacted()
    expect(loop.claimContinuation()).toBe(true)
  })

  test("refuses a handoff with no open order", () => {
    const loop = new Loop(limits())
    const refused = loop.handoff("x")
    expect(refused.kind).toBe("refused")
  })

  test("fails closed after a compaction failure", () => {
    const loop = new Loop(limits())
    loop.failed("compaction-failed")
    expect(loop.observe(5000).kind).toBe("none")
    expect(loop.idle().kind).toBe("none")
  })

  test("does not order while a compaction is requested or awaited", () => {
    const loop = new Loop(limits())
    loop.observe(1200)
    loop.request()
    loop.handoff("r1")
    expect(loop.idle().kind).toBe("compact")
    loop.compactionRequested()
    expect(loop.state.awaitingStep).toBe(true)
    expect(loop.idle().kind).toBe("none")
    expect(loop.compacted()).toBe(true)
    expect(loop.idle().kind).toBe("none")
    loop.observe(900)
    expect(loop.state.awaitingStep).toBe(false)
    expect(loop.idle().kind).toBe("none")
  })

  test("marks a compaction retried once", () => {
    const loop = new Loop(limits())
    expect(loop.markCompactionRetried()).toBe(true)
    expect(loop.markCompactionRetried()).toBe(false)
  })

  test("does not carry on after the user stopped, and a new prompt clears it", () => {
    const loop = new Loop(limits())
    loop.userStopped()
    const stopped = loop.idle()
    expect(stopped.kind).toBe("held")
    if (stopped.kind === "held") expect(stopped.reason).toBe("stopped")
    loop.userPrompted()
    expect(loop.idle().kind).toBe("none")
  })

  test("a user stop refuses an open order, a retry, and a compaction too", () => {
    const loop = new Loop(limits())
    loop.observe(1200)
    loop.request()
    loop.userStopped()
    const decision = loop.idle()
    expect(decision.kind).toBe("held")
    if (decision.kind === "held") expect(decision.reason).toBe("stopped")
    expect(loop.state.phase).toBe("handoff")
  })

  test("keeps the landed entry slug when the handoff tool is called with an empty one", () => {
    const loop = new Loop(limits())
    loop.observe(1200)
    loop.request()
    loop.handoff("2026-12-06-event-1")
    loop.handoff("")
    expect(loop.state.entry).toBe("2026-12-06-event-1")
  })

  test("serves the weight advice once at an idle boundary, never below the quarter", () => {
    const loop = new Loop(limits())
    loop.weigh(readingOf(900, 4098))
    expect(loop.state.weight.pending).toBe(false)
    expect(loop.idle().kind).toBe("none")

    loop.weigh(readingOf(3835, 4098))
    expect(loop.state.weight.tokens).toBe(1026)
    expect(loop.state.weight.pending).toBe(true)
    expect(loop.idle().kind).toBe("advice")
    expect(loop.state.weight.pending).toBe(true)
    expect(loop.serveAdvice()).toBe(true)
    expect(loop.state.weight.advised).toBe(true)
    expect(loop.state.weight.pending).toBe(false)

    expect(loop.idle().kind).toBe("none")
    loop.weigh(readingOf(4000, 4098))
    expect(loop.state.weight.pending).toBe(false)
    expect(loop.idle().kind).toBe("none")
  })

  test("a restart keeps the weight crossing state", () => {
    const loop = new Loop(limits())
    loop.weigh(readingOf(3835, 4098))
    const restored = new Loop(limits(), loop.state)
    expect(restored.state.weight.pending).toBe(true)
    expect(restored.state.weight.tokens).toBe(1026)
    expect(restored.idle().kind).toBe("advice")
  })

  test("an idle observation cannot clear a compaction wait or cross beside the continuation", () => {
    const loop = new Loop(limits())
    loop.observe(1200)
    loop.request()
    loop.handoff("r1")
    loop.idle()
    loop.compactionRequested()
    loop.compacted()
    expect(loop.state.phase).toBe("continued")
    expect(loop.state.awaitingStep).toBe(true)
    expect(loop.claimContinuation()).toBe(true)
    const stale = loop.observe(3000, "idle")
    expect(stale.kind).toBe("none")
    expect(loop.state.phase).toBe("continued")
    expect(loop.state.round).toBe(1)
    expect(loop.state.awaitingStep).toBe(true)
    expect(loop.observe(3000, "tool-calls").kind).toBe("crossed")
    expect(loop.state.awaitingStep).toBe(false)
    expect(loop.state.round).toBe(2)
  })

  test("keeps the record baseline and the order identity across a restart", () => {
    const loop = new Loop(limits())
    loop.observe(1200)
    loop.setBaseline("record-a")
    loop.request()
    loop.orderIdentity("msg_order_1", "<record-order>one</record-order>")
    const restored = new Loop(limits(), loop.state)
    expect(restored.state.recordHash).toBe("record-a")
    expect(restored.state.orderID).toBe("msg_order_1")
    expect(restored.state.orderText).toBe("<record-order>one</record-order>")
    expect(restored.state.continuationDue).toBe(true)
  })

  test("abandons a crossing when the record baseline failed", () => {
    const loop = new Loop(limits())
    loop.observe(1200)
    expect(loop.state.round).toBe(1)
    expect(loop.abandonCrossing()).toBe(true)
    expect(loop.state.phase).toBe("waiting")
    expect(loop.state.round).toBe(0)
    expect(loop.idle().kind).toBe("none")
  })

  test("a continuation is due only when the order was served at the next step", () => {
    const next = new Loop(limits())
    next.observe(1200)
    next.request()
    expect(next.state.continuationDue).toBe(true)

    const idle = new Loop(limits())
    idle.observe(1200)
    expect(idle.idle().kind).toBe("order")
    expect(idle.state.continuationDue).toBe(false)

    const retried = new Loop(limits())
    retried.observe(1200)
    retried.request()
    retried.idle()
    expect(retried.state.orderServed).toBe("idle")
    expect(retried.state.continuationDue).toBe(false)
  })

  test("bounds each handoff turn at four observed steps", () => {
    const loop = new Loop(limits())
    loop.observe(1200)
    loop.request()
    expect(loop.observe(1200).kind).toBe("none")
    expect(loop.observe(1200).kind).toBe("none")
    expect(loop.observe(1200).kind).toBe("none")
    expect(loop.observe(1200).kind).toBe("handoff-retry")
    expect(loop.state.handoffSteps).toBe(0)
    loop.handoff("r1")
    expect(loop.state.phase).toBe("handed")
    expect(loop.idle().kind).toBe("compact")
  })

  test("observe ignores steps while a no-order compaction is in flight", () => {
    const loop = new Loop(limits())
    loop.state.round = 1
    loop.noOrderCompactionStarted()
    expect(loop.observe(2000, "tool-calls").kind).toBe("none")
    expect(loop.state.phase).toBe("waiting")
    expect(loop.state.round).toBe(1)
    expect(loop.state.awaitingStep).toBe(true)
    expect(loop.state.noOrderCompaction).toBe(true)
    expect(loop.noOrderCompactionEnded()).toBe(true)
    expect(loop.observe(2000, "tool-calls").kind).toBe("crossed")
    expect(loop.state.round).toBe(2)
  })

  test("stamped with forRound does not seal a newer round and native or failure clears noOrderCompaction", () => {
    const loop = new Loop(limits())
    loop.state.round = 1
    loop.state.sealed = 1
    loop.noOrderCompactionStarted()
    loop.state.round = 2
    loop.stamped("A5", 3, 1)
    expect(loop.state.period).toBe(3)
    expect(loop.state.sealed).toBe(1)
    loop.stamped("A6", 4, 2)
    expect(loop.state.sealed).toBe(2)
    loop.nativeCompactionStarted()
    expect(loop.state.noOrderCompaction).toBe(false)
    expect(loop.state.nativeCompaction).toBe(true)
    loop.noOrderCompactionStarted()
    loop.failed("boom")
    expect(loop.state.noOrderCompaction).toBe(false)
  })

  test("handedCompactionStarted transitions only from handed to compacting and marks compaction requested", () => {
    const loop = new Loop(limits())
    expect(loop.handedCompactionStarted()).toBe(false)
    expect(loop.state.phase).toBe("waiting")

    loop.observe(1200)
    loop.request()
    loop.handoff("r1")
    expect(loop.state.phase).toBe("handed")
    expect(loop.handedCompactionStarted()).toBe(true)
    expect(loop.state.phase).toBe("compacting")
    expect(loop.state.awaitingStep).toBe(true)
    expect(loop.state.compactionRequestedRound).toBe(1)
    expect(loop.state.nativeCompaction).toBe(false)
    expect(loop.state.noOrderCompaction).toBe(false)
    expect(loop.handedCompactionStarted()).toBe(false)
    expect(loop.compacted()).toBe(true)
    expect(loop.state.phase).toBe("continued")
  })
})
