import { describe, expect, test } from "bun:test"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { gauge } from "../../core/src/gauge"
import { nativeCheck } from "../../core/src/guard"
import { defaults, loadConfig, validateConfig } from "../src/config"

/**
 * The committed configuration is the product's for this workspace: the line at
 * 57.5 percent of the window, watch only not switched on, and the two boot
 * commands, every other key at its default. These tests load the committed file
 * the plugin reads, not a fixture.
 */

const root = join(import.meta.dir, "../../..")
const committed = JSON.parse(
  readFileSync(join(root, "harness-plugins/opencode/config.json"), "utf8"),
) as Record<string, unknown>
const loaded = loadConfig(root)

const bootCommands = ["ctx docs query --index", "ctx docs query workspace conventions"]
const product = validateConfig({ linePercent: 57.5, bootCommands })

describe("the product configuration", () => {
  test("the committed file is exactly the percentage and the two boot commands", () => {
    expect(Object.keys(committed).sort()).toEqual(["bootCommands", "linePercent"])
    expect(committed.linePercent).toBe(57.5)
    expect(committed.watchOnly).toBeUndefined()
    expect(committed.bootCommands).toEqual(bootCommands)
  })

  test("every other key takes the code's default", () => {
    expect(loaded).toEqual(product)
    expect(defaults.watchOnly).toBe(false)
    expect(defaults.unit).toBe("")
    expect(defaults.lineTokens).toBe(0)
    expect(defaults.linePercent).toBe(0)
    expect(defaults.nativeLineTokens).toBe(0)
    expect(defaults.evidenceDir).toBe("")
    expect(defaults.logPath).toBe(".contexture/tmp/opencode-plugin/plugin.log")
    expect(defaults.meterPath).toBe(".contexture/tmp/opencode-plugin/weight.json")
  })

  test("the line is 57.5 percent of the window and never above the gauge's own", () => {
    expect(loaded.linePercent).toBe(57.5)
    for (const window of [1, 100, 10_000, 100_000, 1_000_000, 2_000_000]) {
      const g = gauge(window, loaded.lineTokens, loaded.linePercent)
      expect(g.effective).toBeLessThanOrEqual(g.line)
    }
    const g = gauge(1_000_000, loaded.lineTokens, loaded.linePercent)
    expect(g.line).toBe(902500)
    expect(g.configured).toBe(575000)
    expect(g.percent).toBe(575000)
    expect(g.effective).toBe(575000)
  })

  test("with OpenCode's defaults at a 1M window the guards hold no session", () => {
    const g = gauge(1_000_000, loaded.lineTokens, loaded.linePercent)
    const check = nativeCheck(g, loaded.nativeLineTokens)
    expect(check.ok).toBe(true)
    if (check.ok) {
      expect(check.native).toBe(850000)
      expect(check.required).toBe(622500)
    }
  })

  test("the log and the meter stay under the workspace scratch and no evidence folder is written", () => {
    expect(loaded.logPath).toBe(".contexture/tmp/opencode-plugin/plugin.log")
    expect(loaded.meterPath).toBe(".contexture/tmp/opencode-plugin/weight.json")
    expect(loaded.evidenceDir).toBe("")
  })

  test("there is no fallback unit, no native line declared, and watch only is off", () => {
    expect(loaded.unit).toBe("")
    expect(loaded.nativeLineTokens).toBe(0)
    expect(loaded.watchOnly).toBe(false)
    expect(loaded.bootCommands).toEqual(bootCommands)
  })
})
