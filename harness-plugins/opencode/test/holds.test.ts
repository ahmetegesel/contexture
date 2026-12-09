import { afterAll, describe, expect, test } from "bun:test"
import { mkdirSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { HELD_BOOT, HELD_HANDOFF, HELD_LOADER, heldSwap } from "../src/hold"
import { makeTextGate } from "../src/texts"

/**
 * The one comparison and the text gate.
 *
 * The loader's rule text, the core's boot steps, and the handoff text are held
 * as plain files beside the adapter; held-texts.test.ts pins each copy to its
 * source and line range. A text is intercepted only when the held bytes stand
 * in it exactly, so one changed byte in the carrier or in the copy reads as a
 * mismatch and the session is held.
 */

const root = join(process.cwd(), ".contexture/tmp/hold-the-texts/texts-test")
const directory = join(root, "workspace")

const LETTER = /[A-Za-z]/

/** One byte changed inside the text, at its first letter, never a newline. */
function oneByteOff(text: string): string {
  const at = text.split("").findIndex((char) => LETTER.test(char))
  const changed = text[at] === "x" ? "y" : "x"
  return text.slice(0, at) + changed + text.slice(at + 1)
}

const writeLayer = (boot: string, handoff: string) =>
  writeFileSync(
    join(directory, "AGENTS.generated.md"),
    "  an extension's boot line\n" + boot + "  a module's boot line\n\n@record\n" + handoff + "  an extension's handoff line\n",
  )

const buildWorkspace = () => {
  rmSync(root, { recursive: true, force: true })
  mkdirSync(directory, { recursive: true })
  writeFileSync(join(directory, "AGENTS.md"), "# contexture v0.91.0: the base loader\n" + HELD_LOADER.text)
  writeLayer(HELD_BOOT.text, HELD_HANDOFF.text)
}

afterAll(() => {
  rmSync(root, { recursive: true, force: true })
})

describe("the one comparison", () => {
  test("a carrier that holds one of the three texts exactly is matched", () => {
    for (const held of [HELD_LOADER, HELD_BOOT, HELD_HANDOFF]) {
      const carrier = "before\n" + held.text + "after\n"
      expect(heldSwap(carrier, held, "")).toBe("before\nafter\n")
      expect(heldSwap(carrier, held, "own line\n")).toBe("before\nown line\nafter\n")
    }
  })

  test("one byte changed in the carrier is not matched", () => {
    for (const held of [HELD_LOADER, HELD_BOOT, HELD_HANDOFF]) {
      const carrier = "before\n" + oneByteOff(held.text) + "after\n"
      expect(heldSwap(carrier, held, "")).toBeNull()
    }
  })

  test("one byte changed in the held copy is not matched", () => {
    for (const held of [HELD_LOADER, HELD_BOOT, HELD_HANDOFF]) {
      const stale = { name: held.name, text: oneByteOff(held.text) }
      const carrier = "before\n" + held.text + "after\n"
      expect(heldSwap(carrier, stale, "")).toBeNull()
    }
  })

  test("an empty held copy never matches", () => {
    expect(heldSwap("any text", { name: "handoff", text: "" }, "")).toBeNull()
  })
})

describe("the text gate", () => {
  test("all three texts identical lets the workspace through", () => {
    buildWorkspace()
    expect(makeTextGate(directory).check()).toBeNull()
  })

  test("a loader one byte off names the loader", () => {
    buildWorkspace()
    writeFileSync(join(directory, "AGENTS.md"), "# contexture v0.91.0: the base loader\n" + oneByteOff(HELD_LOADER.text))
    expect(makeTextGate(directory).check()).toBe("loader")
  })

  test("a boot step one byte off names the boot", () => {
    buildWorkspace()
    writeLayer(oneByteOff(HELD_BOOT.text), HELD_HANDOFF.text)
    expect(makeTextGate(directory).check()).toBe("boot")
  })

  test("a handoff text one byte off names the handoff", () => {
    buildWorkspace()
    writeLayer(HELD_BOOT.text, oneByteOff(HELD_HANDOFF.text))
    expect(makeTextGate(directory).check()).toBe("handoff")
  })

  test("a missing law layer names the boot", () => {
    buildWorkspace()
    rmSync(join(directory, "AGENTS.generated.md"))
    expect(makeTextGate(directory).check()).toBe("boot")
  })
})
