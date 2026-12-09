import { describe, expect, test } from "bun:test"
import { blocksAddressedTo, headingBlocks, sectionOf } from "../src/sections"

const layer = [
  "@laws",
  "  a law line",
  "",
  "@handoff",
  "  a module's handoff line",
  "  1. the first step",
  "  2. the load step",
  "",
  "@close",
  "  a close line",
  "",
  "@refresh",
  "  a refresh line",
  "",
].join("\n")

const overlay = ["@append @laws", "  a law block", "", "@append @close", "  a close block", "", "@append @git", "  a git block", ""].join("\n")

describe("the heading read", () => {
  test("a section runs from its heading to the line before the next heading", () => {
    expect(sectionOf(layer, "@handoff")).toBe("@handoff\n  a module's handoff line\n  1. the first step\n  2. the load step\n")
    expect(sectionOf(layer, "@close")).toBe("@close\n  a close line\n")
    expect(sectionOf(layer, "@refresh")).toBe("@refresh\n  a refresh line\n")
    expect(sectionOf(layer, "@missing")).toBeNull()
  })

  test("an indented at sign is body text, never a heading", () => {
    const text = "@handoff\n  a line\n  @not-a-heading\n  another line\n@close\n  a close line\n"
    expect(sectionOf(text, "@handoff")).toBe("@handoff\n  a line\n  @not-a-heading\n  another line")
  })

  test("an overlay block is kept whole when its heading names one of the sections", () => {
    expect(blocksAddressedTo(overlay, ["@handoff", "@close", "@refresh"])).toEqual([
      "@append @close\n  a close block\n",
    ])
    expect(blocksAddressedTo(overlay, ["@handoff", "@close", "@refresh", "@laws"])).toEqual([
      "@append @laws\n  a law block\n",
      "@append @close\n  a close block\n",
    ])
  })

  test("the blocks of a text are every heading and its body, in order", () => {
    expect(headingBlocks(overlay).map((block) => block.heading)).toEqual([
      "@append @laws",
      "@append @close",
      "@append @git",
    ])
  })
})
