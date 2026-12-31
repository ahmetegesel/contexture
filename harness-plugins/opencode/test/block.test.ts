import { afterAll, beforeAll, describe, expect, test } from "bun:test"
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { bootLoadLine, bootSetupLine, bootStampLine, handoffLine } from "../../core/src/lines"
import { sha256 } from "../../core/src/replay"
import { makeBlock, type BlockEvent, type BlockRuntime } from "../src/block"
import { defaults } from "../src/config"
import { HELD_BOOT_LOAD, HELD_BOOT_SETUP, HELD_BOOT_STAMP, HELD_HANDOFF, HELD_LOADER } from "../src/hold"

/**
 * The laws block and its request carriers.
 *
 * The block is built from ctx's output in the boot's order, each part whole
 * under a label; the three boot steps the plugin runs and the handoff text are replaced in place
 * by the plugin's own lines; the loader is removed from the system parts and
 * an instruction message carrying it is dropped whole. The same form builds
 * the same bytes, and a loader path whose text is not the held loader holds
 * the session before anything changes.
 */

const root = join(process.cwd(), ".contexture/tmp/place-the-laws/block-test")
const directory = join(root, "workspace")

const config = { ...defaults, bootCommands: ["ctx unit list", "ctx rhythm list"] }

const layer = () =>
  "@laws\n  a law line\n\n@boot\n" +
  HELD_BOOT_SETUP.text +
  "  2. boot is unconditional at a fresh context\n" +
  "  3. get the field with ctx rhythm list\n" +
  "  4. propose the unit and the rhythm; no match names the design loop\n" +
  HELD_BOOT_LOAD.text +
  "  6. read the rhythm in force with ctx rhythm current\n" +
  "  7. the ground check\n" +
  HELD_BOOT_STAMP.text +
  "  9. continue in the confirmed rhythm or the design loop\n" +
  "  10. new work with unit_bootstrap\n" +
  "  an extension's boot line\n\n@handoff\n" +
  HELD_HANDOFF.text +
  "  a module's handoff line\n\n@close\n  a close line\n\n@refresh\n  a refresh line\n\n@record\n  a record line\n"

const workspace =
  "# workspace overlay\n@append @laws\n  the planted workspace line\n\n@append @close\n  the planted workspace close line\n"
const local =
  "# local overlay\n@append @boot\n  the planted local boot line\n\n@append @close\n  the planted local close line\n"

const write = (name: string, text: string) => writeFileSync(join(directory, name), text)

const setup = () => {
  rmSync(root, { recursive: true, force: true })
  mkdirSync(directory, { recursive: true })
  write("AGENTS.generated.md", layer())
  write("AGENTS.workspace.md", workspace)
  write("AGENTS.local.md", local)
}

const cat = async (args: string[]) => {
  try {
    return { code: 0, stdout: readFileSync(join(directory, args[0]), "utf8"), stderr: "" }
  } catch {
    return { code: 1, stdout: "", stderr: "missing\n" }
  }
}

const runner = (overrides: Record<string, { code: number; stdout: string; stderr: string }> = {}) =>
  async (args: string[]) => {
    const key = args.join(" ")
    const hit = overrides[key]
    if (hit) return hit
    if (key === "compose") return { code: 0, stdout: "", stderr: "" }
    return { code: 0, stdout: key + "\n", stderr: "" }
  }

const runtime = (overrides: Record<string, { code: number; stdout: string; stderr: string }> = {}): BlockRuntime =>
  makeBlock({
    directory,
    run: runner(overrides),
    cat,
    config,
    log: () => {},
  })

const event = (system: unknown[] = [], messages: unknown[] = []): BlockEvent => ({ system, messages })

const parts = (event: BlockEvent) =>
  event.system.filter(
    (part) =>
      typeof part === "object" &&
      part !== null &&
      typeof (part as { metadata?: unknown }).metadata === "object" &&
      (part as { metadata: { contexture?: unknown } }).metadata?.contexture !== undefined,
  )

const textOf = (part: unknown) =>
  typeof part === "object" && part !== null && typeof (part as { text?: unknown }).text === "string"
    ? (part as { text: string }).text
    : ""

const labels = (text: string) => [...text.matchAll(/^\[(.+)\]$/gm)].map((match) => match[1])

const message = (paths: string[], text: string) => ({
  id: "msg_instruction",
  role: "user",
  content: [{ type: "text", text }],
  metadata: { instruction: { paths } },
})

beforeAll(setup)

afterAll(() => {
  rmSync(root, { recursive: true, force: true })
})

describe("the laws block", () => {
  test("the boot's sources stand in order, each whole under its label", async () => {
    setup()
    const place = runtime()
    const request = event()
    const outcome = await place.place(request, null)
    expect(outcome.kind).toBe("placed")
    if (outcome.kind !== "placed") return
    expect(labels(outcome.text)).toEqual([
      "ctx compose",
      "AGENTS.generated.md (the law layer)",
      "AGENTS.workspace.md (the shared overlay)",
      "AGENTS.local.md (the local amendment)",
      "ctx config load",
      "ctx help --all",
      "ctx unit help --usage begin close reopen update scope plan note wait finding lane load get history refers events search check list diagnose migrate",
      "boot command: ctx unit list",
      "boot command: ctx rhythm list",
    ])
    const usageLabel = "ctx unit help --usage begin close reopen update scope plan note wait finding lane load get history refers events search check list diagnose migrate"
    expect(outcome.text).toContain("[" + usageLabel + "]\nunit help --usage begin close reopen update scope plan note wait finding lane load get history refers events search check list diagnose migrate\n")
    expect(outcome.text).toContain(workspace)
    expect(outcome.text).toContain(local)
    expect(outcome.text.startsWith("<contexture-block>")).toBe(true)
    expect(outcome.text.endsWith("</contexture-block>")).toBe(true)
    expect(textOf(parts(request)[0])).toBe(outcome.text)
  })

  test("a fresh workspace without AGENTS.workspace.md still places the block", async () => {
    setup()
    rmSync(join(directory, "AGENTS.workspace.md"))
    const place = runtime()
    const outcome = await place.place(event(), null)
    expect(outcome.kind).toBe("placed")
    if (outcome.kind !== "placed") return
    expect(labels(outcome.text)).toEqual([
      "ctx compose",
      "AGENTS.generated.md (the law layer)",
      "AGENTS.local.md (the local amendment)",
      "ctx config load",
      "ctx help --all",
      "ctx unit help --usage begin close reopen update scope plan note wait finding lane load get history refers events search check list diagnose migrate",
      "boot command: ctx unit list",
      "boot command: ctx rhythm list",
    ])
  })

  test("a fresh workspace with no AGENTS.local.md still places the block", async () => {
    setup()
    rmSync(join(directory, "AGENTS.local.md"))
    const place = runtime()
    const outcome = await place.place(event(), null)
    expect(outcome.kind).toBe("placed")
    if (outcome.kind !== "placed") return
    expect(labels(outcome.text)).toEqual([
      "ctx compose",
      "AGENTS.generated.md (the law layer)",
      "AGENTS.workspace.md (the shared overlay)",
      "ctx config load",
      "ctx help --all",
      "ctx unit help --usage begin close reopen update scope plan note wait finding lane load get history refers events search check list diagnose migrate",
      "boot command: ctx unit list",
      "boot command: ctx rhythm list",
    ])
    expect(outcome.text).toContain(workspace)
    expect(outcome.text).not.toContain(local)
  })

  test("a fresh workspace with both optional overlays absent still places the block", async () => {
    setup()
    rmSync(join(directory, "AGENTS.workspace.md"))
    rmSync(join(directory, "AGENTS.local.md"))
    const place = runtime()
    const outcome = await place.place(event(), null)
    expect(outcome.kind).toBe("placed")
    if (outcome.kind !== "placed") return
    expect(labels(outcome.text)).toEqual([
      "ctx compose",
      "AGENTS.generated.md (the law layer)",
      "ctx config load",
      "ctx help --all",
      "ctx unit help --usage begin close reopen update scope plan note wait finding lane load get history refers events search check list diagnose migrate",
      "boot command: ctx unit list",
      "boot command: ctx rhythm list",
    ])
    expect(outcome.text).not.toContain("[AGENTS.workspace.md (the shared overlay)]")
    expect(outcome.text).not.toContain("[AGENTS.local.md (the local amendment)]")
  })

  test("the plugin's lines replace only the boot steps it runs, and the agent's steps stay", async () => {
    setup()
    const place = runtime()
    const outcome = await place.place(event(), null)
    if (outcome.kind !== "placed") throw new Error("the block was not placed")
    expect(outcome.text).toContain("  " + bootSetupLine() + "\n  2. boot is unconditional at a fresh context")
    expect(outcome.text).toContain("  " + bootLoadLine(false) + "\n  6. read the rhythm in force with ctx rhythm current")
    expect(outcome.text).toContain("  " + bootStampLine() + "\n  9. continue in the confirmed rhythm or the design loop")
    expect(outcome.text).toContain("  3. get the field with ctx rhythm list")
    expect(outcome.text).toContain("  4. propose the unit and the rhythm; no match names the design loop")
    expect(outcome.text).toContain("  7. the ground check")
    expect(outcome.text).toContain("  10. new work with unit_bootstrap")
    expect(outcome.text).toContain("    " + handoffLine() + "\n  a module's handoff line")
    expect(outcome.text).not.toContain(HELD_BOOT_SETUP.text)
    expect(outcome.text).not.toContain(HELD_BOOT_LOAD.text)
    expect(outcome.text).not.toContain(HELD_BOOT_STAMP.text)
    expect(outcome.text).not.toContain(HELD_HANDOFF.text)
    expect(outcome.text).not.toContain(bootLoadLine(true))
    expect(outcome.text).toContain("  an extension's boot line")
    expect(outcome.text).toContain("the planted workspace line")
    expect(outcome.text).toContain("the planted local boot line")
  })

  test("a unit loaded takes the record's own load step", async () => {
    setup()
    const place = runtime()
    const outcome = await place.place(event(), "portable-runtime")
    if (outcome.kind !== "placed") throw new Error("the block was not placed")
    expect(outcome.form).toBe("unit")
    expect(outcome.text).toContain("  " + bootLoadLine(true) + "\n  6. read the rhythm in force with ctx rhythm current")
    expect(outcome.text).not.toContain(bootLoadLine(false))
    expect(outcome.text).toContain("  " + bootSetupLine())
    expect(outcome.text).toContain("  " + bootStampLine())
    expect(outcome.text).toContain(handoffLine())
  })

  test("the order is the word and the workspace's own handoff law, in order", async () => {
    setup()
    const place = runtime()
    const outcome = await place.place(event(), "portable-runtime")
    if (outcome.kind !== "placed") throw new Error("the block was not placed")
    const order = await place.order("unit")
    expect(order.startsWith("handoff\n")).toBe(true)
    expect(order).toContain("\n@handoff\n")
    expect(order).toContain("  a module's handoff line")
    expect(order).toContain(handoffLine())
    expect(order).not.toContain(HELD_HANDOFF.text)
    expect(order).toContain("\n@close\n  a close line\n")
    expect(order).toContain("\n@refresh\n  a refresh line\n")
    expect(order).toContain("@append @close\n  the planted workspace close line")
    expect(order).toContain("@append @close\n  the planted local close line")
    expect(order.indexOf("\n@handoff\n")).toBeLessThan(order.indexOf("\n@close\n"))
    expect(order.indexOf("\n@close\n")).toBeLessThan(order.indexOf("\n@refresh\n"))
    expect(order.indexOf("\n@refresh\n")).toBeLessThan(order.indexOf("the planted workspace close line"))
    expect(order.indexOf("the planted workspace close line")).toBeLessThan(order.indexOf("the planted local close line"))
  })

  test("a one byte change in the held load step holds the handoff", async () => {
    setup()
    write("AGENTS.generated.md", layer().replace("    2. verify", "    3. verify"))
    const place = runtime()
    expect(await place.place(event(), null)).toEqual({ kind: "held", text: "handoff" })
  })

  test("two sessions and a lane of one form build the same bytes", async () => {
    setup()
    const first = runtime()
    const second = runtime()
    const lane = runtime()
    const one = await first.place(event(), null)
    const two = await second.place(event(), null)
    const three = await lane.place(event(), null)
    if (one.kind !== "placed" || two.kind !== "placed" || three.kind !== "placed") throw new Error("a block was not placed")
    expect(one.text).toBe(two.text)
    expect(two.text).toBe(three.text)
    expect(one.hash).toBe(two.hash)
    expect(two.hash).toBe(three.hash)
    expect(one.bytes).toBe(Buffer.byteLength(one.text))
    expect(one.hash).toBe(sha256(one.text))
  })

  test("one block part stands on every request of a session", async () => {
    setup()
    const place = runtime()
    const request = event()
    const one = await place.place(request, "portable-runtime")
    const two = await place.place(request, "portable-runtime")
    if (one.kind !== "placed" || two.kind !== "placed") throw new Error("a block was not placed")
    expect(parts(request)).toHaveLength(1)
    expect(textOf(parts(request)[0])).toBe(one.text)
    expect(two.text).toBe(one.text)
    expect(two.hash).toBe(one.hash)
  })

  test("a form change replaces the one part with the other form's block", async () => {
    setup()
    const place = runtime()
    const request = event()
    const none = await place.place(request, null)
    const unit = await place.place(request, "portable-runtime")
    if (none.kind !== "placed" || unit.kind !== "placed") throw new Error("a block was not placed")
    expect(parts(request)).toHaveLength(1)
    expect(textOf(parts(request)[0])).toBe(unit.text)
    expect(unit.text).not.toBe(none.text)
    expect(place.bytes()).toBe(unit.bytes)
  })

  test("invalidate drops the cache so the next placement runs the sources again", async () => {
    setup()
    let composes = 0
    const counted = async (args: string[]) => {
      if (args.join(" ") === "compose") {
        composes += 1
        return { code: 0, stdout: "composed\n", stderr: "" }
      }
      return { code: 0, stdout: args.join(" ") + "\n", stderr: "" }
    }
    const place = makeBlock({ directory, run: counted, cat, config, log: () => {} })
    const one = await place.place(event(), null)
    const two = await place.place(event(), null)
    if (one.kind !== "placed" || two.kind !== "placed") throw new Error("a block was not placed")
    expect(composes).toBe(1)
    expect(two.text).toBe(one.text)
    expect(place.bytes()).toBe(one.bytes)
    place.invalidate()
    const three = await place.place(event(), null)
    if (three.kind !== "placed") throw new Error("a block was not placed after the invalidation")
    expect(composes).toBe(2)
    expect(three.text).toBe(one.text)
    expect(place.bytes()).toBe(one.bytes)
  })
})

describe("the request carriers", () => {
  test("the held loader is removed from a system part", async () => {
    setup()
    const place = runtime()
    const part = { type: "text", text: "before\n" + HELD_LOADER.text + "after\n" }
    const request = event([part])
    const outcome = await place.place(request, null)
    if (outcome.kind !== "placed") throw new Error("the block was not placed")
    expect(textOf(part)).not.toContain(HELD_LOADER.text)
    expect(textOf(part)).toContain("before")
    expect(textOf(part)).toContain("after")
    expect(outcome.removedParts).toBe(1)
    expect(parts(request)).toHaveLength(1)
  })

  test("an instruction message carrying the held loader is dropped whole", async () => {
    setup()
    const place = runtime()
    const loader = join(directory, "AGENTS.md")
    const carrier = message([loader], "Instructions from: " + loader + "\n" + HELD_LOADER.text)
    const request = event([], [carrier])
    const outcome = await place.place(request, null)
    if (outcome.kind !== "placed") throw new Error("the block was not placed")
    expect(request.messages).toHaveLength(0)
    expect(outcome.dropped).toEqual([loader])
  })

  test("a workspace loader path whose text is not the held loader holds before any change", async () => {
    setup()
    const place = runtime()
    const loader = join(directory, "AGENTS.md")
    const carrier = message([loader], "Instructions from: " + loader + "\n# contexture v0.91.0: the base loader\nnot the held rule text\n")
    const request = event([{ type: "text", text: "the base prompt" }], [carrier])
    const before = JSON.stringify(request)
    const outcome = await place.place(request, null)
    expect(outcome).toEqual({ kind: "held", text: "loader" })
    expect(JSON.stringify(request)).toBe(before)
    expect(parts(request)).toHaveLength(0)
  })

  test("a nested AGENTS.md instruction message does not hold the session and is left alone", async () => {
    setup()
    const place = runtime()
    const nested = join(directory, "sub/AGENTS.md")
    const carrier = message([nested], "Instructions from: " + nested + "\n# subproject rules\n")
    const request = event([], [carrier])
    const outcome = await place.place(request, null)
    expect(outcome.kind).toBe("placed")
    if (outcome.kind !== "placed") return
    expect(request.messages).toHaveLength(1)
    expect(outcome.dropped).toEqual([])
  })

  test("a loader-bearing system part is stripped again on the next request", async () => {
    setup()
    const place = runtime()
    const request = event([], [{ id: "msg_user", role: "user", content: [{ type: "text", text: "work" }] }])
    await place.place(request, null)
    request.system.push({ type: "text", text: "Instructions from: /ws/AGENTS.md\n" + HELD_LOADER.text })
    const outcome = await place.place(request, null)
    expect(outcome.kind).toBe("placed")
    expect(JSON.stringify(request)).not.toContain(HELD_LOADER.text)
    expect(parts(request)).toHaveLength(1)
  })

  test("a re-injected instruction message is dropped on the next request", async () => {
    setup()
    const place = runtime()
    const request = event([], [{ id: "msg_user", role: "user", content: [{ type: "text", text: "work" }] }])
    const one = await place.place(request, null)
    request.messages.push(
      message(["/base/AGENTS.md"], "Instructions from: /base/AGENTS.md\n" + HELD_LOADER.text),
    )
    const two = await place.place(request, null)
    if (one.kind !== "placed" || two.kind !== "placed") throw new Error("a block was not placed")
    expect(request.messages).toHaveLength(1)
    expect(parts(request)).toHaveLength(1)
    expect(two.text).toBe(one.text)
  })

  test("a failed source refuses the block and changes no request", async () => {
    setup()
    const place = runtime({ compose: { code: 1, stdout: "", stderr: "compose failed\n" } })
    const request = event([{ type: "text", text: "the base prompt" }], [])
    const before = JSON.stringify(request)
    const outcome = await place.place(request, null)
    expect(outcome).toEqual({ kind: "refused", command: "ctx compose", code: 1 })
    expect(JSON.stringify(request)).toBe(before)
  })

  test("a layer without the held boot steps holds the boot", async () => {
    setup()
    write("AGENTS.generated.md", "@boot\n  some other steps\n")
    const place = runtime()
    const request = event()
    expect(await place.place(request, null)).toEqual({ kind: "held", text: "boot" })
    expect(request.system).toHaveLength(0)
  })

  test("a layer without the held handoff text holds the handoff", async () => {
    setup()
    write(
      "AGENTS.generated.md",
      "@boot\n" +
        HELD_BOOT_SETUP.text +
        HELD_BOOT_LOAD.text +
        HELD_BOOT_STAMP.text +
        "@handoff\n  some other text\n",
    )
    const place = runtime()
    const request = event()
    expect(await place.place(request, null)).toEqual({ kind: "held", text: "handoff" })
    expect(request.system).toHaveLength(0)
  })

  test("the handoff line carries the law's ask and check before the call of contexture_handoff", () => {
    const line = handoffLine()
    const ask =
      "the gaps close now, never after compaction, and while the context is still full improve the quality and fix what was missed"
    const check = "ctx unit check <unit> exits clean"
    const call = "call contexture_handoff once when the handoff's writes are done"
    expect(HELD_HANDOFF.text).toContain(ask)
    expect(HELD_HANDOFF.text).toContain(check)
    expect(line).toContain(ask)
    expect(line).toContain(check)
    expect(line).toContain(call)
    expect(line.indexOf(ask)).toBeLessThan(line.indexOf(call))
  })
})
