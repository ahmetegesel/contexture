import { describe, expect, test } from "bun:test"
import { parseLoadCommand } from "../src/boot"

describe("the load command", () => {
  test("reads plain, wrapped, separated and quoted forms", () => {
    expect(parseLoadCommand("ctx unit load portable-runtime")).toEqual({ unit: "portable-runtime", page: null })
    expect(parseLoadCommand("ctx unit load portable-runtime 2")).toEqual({ unit: "portable-runtime", page: 2 })
    expect(parseLoadCommand("cd /sandbox/ws && ctx run ctx unit load portable-runtime")).toEqual({
      unit: "portable-runtime",
      page: null,
    })
    expect(parseLoadCommand("ctx run -- ctx unit load 'portable-runtime'")).toEqual({
      unit: "portable-runtime",
      page: null,
    })
    expect(parseLoadCommand('FOO=1 ctx run "ctx unit load portable-runtime"')).toEqual({
      unit: "portable-runtime",
      page: null,
    })
  })

  test("does not read a mention, a help call, or another verb", () => {
    expect(parseLoadCommand("echo ctx unit load portable-runtime")).toBeNull()
    expect(parseLoadCommand('grep -n "ctx unit load" AGENTS.md')).toBeNull()
    expect(parseLoadCommand("ctx unit load --help")).toBeNull()
    expect(parseLoadCommand("ctx unit load")).toBeNull()
    expect(parseLoadCommand("ctx unit list")).toBeNull()
    expect(parseLoadCommand("ctx run git status -sb")).toBeNull()
  })
})
