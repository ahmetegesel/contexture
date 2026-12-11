import { describe, expect, test } from "bun:test"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { HELD_BOOT_LOAD, HELD_BOOT_SETUP, HELD_BOOT_STAMP, HELD_HANDOFF, HELD_LOADER } from "../src/hold"

/**
 * The held texts against this tree's own sources, by source and line range.
 *
 * The plugin intercepts a text only when it is identical to the copy it holds.
 * Each held file is the exact bytes of a named range of a source file in this
 * tree: the loader, the three boot steps the plugin runs, and the handoff load
 * step. A change to a source without the same change to its held copy turns
 * this test red, so the two are reconciled in one change; the agent's other
 * boot steps are not held and ride ctx's output.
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

  test("the boot setup copy is base/.contexture/laws/core.md line 30", () => {
    const core = tree("base/.contexture/laws/core.md")
    const start = core.indexOf("@boot\n") + "@boot\n".length
    const end = core.indexOf("\n\n", start)
    const section = core.slice(start, end + 1)
    expect(HELD_BOOT_SETUP.text).toBe(span(core, 30, 30))
    expect(section).toContain(HELD_BOOT_SETUP.text)
  })

  test("the boot load copy is base/.contexture/laws/core.md line 34", () => {
    const core = tree("base/.contexture/laws/core.md")
    const start = core.indexOf("@boot\n") + "@boot\n".length
    const end = core.indexOf("\n\n", start)
    const section = core.slice(start, end + 1)
    expect(HELD_BOOT_LOAD.text).toBe(span(core, 34, 34))
    expect(section).toContain(HELD_BOOT_LOAD.text)
  })

  test("the boot stamp copy is base/.contexture/laws/core.md line 37", () => {
    const core = tree("base/.contexture/laws/core.md")
    const start = core.indexOf("@boot\n") + "@boot\n".length
    const end = core.indexOf("\n\n", start)
    const section = core.slice(start, end + 1)
    expect(HELD_BOOT_STAMP.text).toBe(span(core, 37, 37))
    expect(section).toContain(HELD_BOOT_STAMP.text)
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
