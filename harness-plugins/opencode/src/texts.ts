import { readFileSync } from "node:fs"
import { join } from "node:path"
import { HELD_BOOT, HELD_HANDOFF, HELD_LOADER, heldSwap, type HeldName, type HeldText } from "./hold"

/**
 * The workspace's texts against the three held copies: the loader file the
 * harness injects, and the composed law layer where the core's boot steps and
 * the handoff's load step stand. A text that is missing, or that does not carry
 * the held bytes exactly, holds the session before any request changes.
 */

export interface TextGate {
  /** The first held text the workspace does not carry exactly, or null when all three match. */
  check: () => HeldName | null
}

const read = (path: string): string => {
  try {
    return readFileSync(path, "utf8")
  } catch {
    return ""
  }
}

const found = (text: string, held: HeldText): boolean => heldSwap(text, held, "") !== null

export function makeTextGate(directory: string): TextGate {
  return {
    check: () => {
      const loader = read(join(directory, "AGENTS.md"))
      const layer = read(join(directory, "AGENTS.generated.md"))
      if (!found(loader, HELD_LOADER)) return "loader"
      if (!found(layer, HELD_BOOT)) return "boot"
      if (!found(layer, HELD_HANDOFF)) return "handoff"
      return null
    },
  }
}
