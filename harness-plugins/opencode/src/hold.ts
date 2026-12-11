import { readFileSync } from "node:fs"
import { join } from "node:path"

/**
 * The texts the plugin holds, byte for byte from this tree's own sources: the
 * loader's rule text, the three boot steps the plugin runs (the setup, the
 * load, and the stamp), and the handoff's load step. The agent's other boot
 * steps are not held: they ride ctx's output and a change to them needs no
 * plugin move.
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

const held = (file: string, name: HeldName): HeldText => ({
  name,
  text: readFileSync(join(import.meta.dir, "..", "hold", file + ".txt"), "utf8"),
})

export const HELD_LOADER = held("loader", "loader")
export const HELD_BOOT_SETUP = held("boot-setup", "boot")
export const HELD_BOOT_LOAD = held("boot-load", "boot")
export const HELD_BOOT_STAMP = held("boot-stamp", "boot")
export const HELD_HANDOFF = held("handoff", "handoff")

/** The held bytes replaced by the replacement, or null when they do not stand in the text. */
export function heldSwap(text: string, held: HeldText, replacement: string): string | null {
  if (held.text === "") return null
  const next = text.replace(held.text, () => replacement)
  return next === text ? null : next
}
