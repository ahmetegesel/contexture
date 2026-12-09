import { readFileSync } from "node:fs"
import { join } from "node:path"

/**
 * The three texts the plugin holds, byte for byte from this tree's own sources:
 * the loader's rule text, the core's boot steps, and the handoff's load step.
 *
 * heldSwap is the one read into a text: a literal replace whose search is the
 * held copy. An identical match is replaced and every other text comes back
 * unchanged, so a byte the plugin does not hold is a mismatch, never a guess.
 */

export type HeldName = "loader" | "boot" | "handoff"

export interface HeldText {
  name: HeldName
  text: string
}

const held = (name: HeldName): HeldText => ({
  name,
  text: readFileSync(join(import.meta.dir, "..", "hold", name + ".txt"), "utf8"),
})

export const HELD_LOADER = held("loader")
export const HELD_BOOT = held("boot")
export const HELD_HANDOFF = held("handoff")

/** The held bytes replaced by the replacement, or null when they do not stand in the text. */
export function heldSwap(text: string, held: HeldText, replacement: string): string | null {
  if (held.text === "") return null
  const next = text.replace(held.text, () => replacement)
  return next === text ? null : next
}
