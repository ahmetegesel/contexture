import { describe, expect, test } from "bun:test"
import { join } from "node:path"
import { defaults, loadConfig, validateConfig } from "../src/config"

describe("the configuration", () => {
  test("a file that still carries maxRounds loads, and the key does nothing", () => {
    const loaded = loadConfig(join(import.meta.dir, "fixtures/legacy-config"))
    expect(loaded.watchOnly).toBe(true)
    const { maxRounds, ...rest } = loaded as typeof loaded & { maxRounds?: number }
    expect(maxRounds).toBe(3)
    expect(rest).toEqual(validateConfig({ watchOnly: true }))
    expect(defaults).not.toHaveProperty("maxRounds")
    expect(defaults).not.toHaveProperty("stamp")
  })
})
