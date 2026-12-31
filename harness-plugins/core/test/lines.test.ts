import { describe, expect, test } from "bun:test"
import {
  CONTINUATION_LINE,
  HANDOFF_WORD,
  INERT_LINE,
  bootLoadLine,
  bootSetupLine,
  bootStampLine,
  continuation,
  handoffLine,
  inertLine,
  order,
  orderRetry,
  summary,
} from "../src/lines"

describe("the plugin's lines", () => {
  test("the boot step lines carry only the steps the harness runs", () => {
    expect(bootSetupLine()).toContain("the harness has placed")
    expect(bootSetupLine()).toContain("the workspace wins")
    expect(bootLoadLine(false)).toContain("ctx unit load <unit> once")
    expect(bootLoadLine(false)).toContain("pages 2 to the last")
    expect(bootLoadLine(false)).toContain("the rhythm in force, and the tree's status")
    expect(bootLoadLine(false)).not.toContain("stamp")
    expect(bootLoadLine(true)).toContain("the record below is the agent's own load")
    for (const line of [bootLoadLine(false), bootLoadLine(true)]) {
      expect(line).toContain("its scopes in hand and waiting, its notes, waits, findings, old entries")
      expect(line).toContain("the reference units (ref_units) read-only, and the rhythm line")
    }
    expect(bootStampLine()).toContain("no period is stamped")
    expect(bootStampLine()).toContain('--rhythm="<name> <N> <GATE>"')
    expect(bootStampLine()).toContain("rhythm_stamp")
    expect(bootStampLine()).toContain("print the next gate")
    expect(bootStampLine()).not.toContain("ctx unit stamp")
    for (const line of [bootSetupLine(), bootLoadLine(false), bootLoadLine(true), bootStampLine()]) {
      expect(line).not.toContain("ctx rhythm list")
      expect(line).not.toContain("design loop")
    }
  })

  test("the handoff load step names the exposed handoff tool", () => {
    expect(handoffLine()).toContain("call contexture_handoff once")
    expect(handoffLine()).not.toContain("handoff tool")
  })

  test("the order opens with the one word and dictates no entry, group, or command", () => {
    expect(HANDOFF_WORD).toBe("handoff")
    expect(HANDOFF_WORD).not.toContain("ctx ")
    expect(HANDOFF_WORD).not.toContain("--group")
  })

  test("the order renders the body and carries the round and the retry flag", () => {
    const body = HANDOFF_WORD + "\n\nhand off {unit} in round {round}"
    const first = order(body, "portable-runtime", 2)
    expect(first).toContain('<record-order round="2">')
    expect(first).toContain("hand off portable-runtime in round 2")
    expect(first).not.toContain("{unit}")
    expect(first).not.toContain(" of=")
    expect(first).not.toContain("retry")
    const again = orderRetry(body, "portable-runtime", 2)
    expect(again).toContain('<record-order round="2" retry="true">')
  })

  test("the order names its origin and its standing after the body", () => {
    const body = HANDOFF_WORD + "\n\nhand off {unit} in round {round}"
    const first = order(body, "portable-runtime", 2)
    expect(first).toContain("served by the plugin because a handoff started, not written by the human; it stands on its own")
    expect(first.indexOf("hand off portable-runtime")).toBeLessThan(first.indexOf("served by the plugin because a handoff started"))
    const again = orderRetry(body, "portable-runtime", 2)
    expect(again).toContain("served by the plugin because a handoff started")
  })

  test("the fixed summary ends with the round and names no limit", () => {
    const text = summary("portable-runtime", 4)
    expect(text.endsWith("The next move is on the record. Round 4.")).toBe(true)
    expect(text).not.toContain("Round 4 of")
    expect(text).not.toContain("maxRounds")
  })

  test("the continuation is one constant line that names nothing", () => {
    expect(continuation()).toBe(CONTINUATION_LINE)
    expect(CONTINUATION_LINE).not.toContain("portable-runtime")
    expect(CONTINUATION_LINE).not.toContain("round")
    expect(CONTINUATION_LINE).not.toContain("anchor")
    expect(CONTINUATION_LINE).not.toContain("sandbox-ballast")
  })

  test("the inert line is one plain line naming the new record and the rework", () => {
    expect(inertLine()).toBe(INERT_LINE)
    expect(INERT_LINE).not.toContain("\n")
    expect(INERT_LINE).toContain("inert on the new record until it is reworked")
    expect(INERT_LINE).toContain("takes over nothing")
    expect(INERT_LINE).toContain("OpenCode's own compaction runs as without the plugin")
  })
})
