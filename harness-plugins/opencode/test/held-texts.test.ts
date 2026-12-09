import { describe, expect, test } from "bun:test"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { HELD_BOOT, HELD_HANDOFF, HELD_LOADER } from "../src/hold"

/**
 * The three held texts against this tree's own sources, by source and line range.
 *
 * The plugin intercepts a text only when it is identical to the copy it holds.
 * Each held file is the exact bytes of a named range of a source file in this
 * tree, and the structural assertion beside the range catches a block that grew
 * past it. A change to a source without the same change to its held copy turns
 * this test red, so the two are reconciled in one change.
 */

const tree = (path: string) => readFileSync(join(import.meta.dir, "..", "..", "..", path), "utf8")

/** The exact bytes of a 1-based inclusive line range, its line endings included. */
function span(text: string, from: number, to: number): string {
  return text.split("\n").slice(from - 1, to).join("\n") + "\n"
}

describe("the held texts against this tree", () => {
  test("the loader copy is base/AGENTS.md lines 2-6", () => {
    const loader = tree("base/AGENTS.md")
    expect(HELD_LOADER.text).toBe(loader.slice(loader.indexOf("\n") + 1))
    expect(HELD_LOADER.text).toBe(span(loader, 2, 6))
  })

  test("the boot copy is base/.contexture/laws/core.md lines 30-39", () => {
    const core = tree("base/.contexture/laws/core.md")
    const start = core.indexOf("@boot\n") + "@boot\n".length
    const end = core.indexOf("\n\n", start)
    expect(HELD_BOOT.text).toBe(core.slice(start, end + 1))
    expect(HELD_BOOT.text).toBe(span(core, 30, 39))
  })

  test("the handoff copy is the load step, base/.contexture/modules/unit/laws line 88", () => {
    const unit = tree("base/.contexture/modules/unit/laws")
    const start = unit.indexOf("    2. verify with the bounded cold read")
    expect(start).toBeGreaterThanOrEqual(0)
    const end = unit.indexOf("\n", start) + 1
    expect(HELD_HANDOFF.text).toBe(unit.slice(start, end))
    expect(HELD_HANDOFF.text).toBe(span(unit, 88, 88))
  })
})
