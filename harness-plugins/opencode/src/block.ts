import { existsSync } from "node:fs"
import { join, resolve } from "node:path"
import { HANDOFF_WORD, bootLoadLine, bootSetupLine, bootStampLine, handoffLine } from "../../core/src/lines"
import { bootArgv, commandOf, sha256 } from "../../core/src/replay"
import { blocksAddressedTo, sectionOf } from "../../core/src/sections"
import type { Config } from "./config"
import type { CtxRun } from "./ctx"
import type { HeldText } from "./hold"
import { HELD_BOOT_LOAD, HELD_BOOT_SETUP, HELD_BOOT_STAMP, HELD_HANDOFF, HELD_LOADER, heldSwap } from "./hold"
import type { Log } from "./log"

/**
 * The workspace's law block for the request's system prompt.
 *
 * The block is built once per boot form from ctx's real output, in the boot's
 * order: compose, the composed law layer, both overlays, the configuration,
 * the help, and the workspace's boot commands. Each output is placed whole
 * under a label; nothing is parsed. The three boot steps the plugin runs are
 * replaced in place by the plugin's own lines, and the handoff's load step by
 * the plugin's own step, so the agent's other boot steps and every extension's
 * or overlay's line stay as written.
 *
 * The request's carriers are held to the same comparison: the held loader is
 * removed from every system part, and an instruction message whose path names
 * the workspace's own loader file is dropped whole when it carries the held
 * loader. That path whose text is not the held loader holds the session before
 * anything changes, so a half interception never happens. A message for any
 * other AGENTS.md, a nested file a read discovered, is left alone unless it
 * carries the held loader: it is not the workspace loader and never holds the
 * session.
 */

export type BlockForm = "unit" | "none"

export interface BlockEvent {
  system: unknown[]
  messages: unknown[]
}

export type BlockOutcome =
  | {
      kind: "placed"
      form: BlockForm
      text: string
      bytes: number
      hash: string
      removedParts: number
      dropped: string[]
    }
  | { kind: "held"; text: "loader" | "boot" | "handoff" }
  | { kind: "refused"; command: string; code: number }

export interface BlockRuntime {
  place: (event: BlockEvent, unit: string | null) => Promise<BlockOutcome>
  /** The default order body cut with the form's block: the word and the workspace's own law. */
  order: (form: BlockForm) => Promise<string>
  /** Drop the cached bytes so the next placement rebuilds from ctx's output. */
  invalidate: () => void
  /** The bytes of the last placed block, 0 before the first placement. */
  bytes: () => number
}

interface BuiltBlock {
  text: string
  order: string
}

const ORDER_HEADINGS = ["@handoff", "@close", "@refresh"] as const
const UNIT_USAGE_VERBS = [
  "begin",
  "close",
  "reopen",
  "update",
  "scope",
  "plan",
  "note",
  "wait",
  "finding",
  "lane",
  "load",
  "get",
  "history",
  "refers",
  "events",
  "search",
  "check",
  "list",
  "diagnose",
  "migrate",
]
const UNIT_USAGE_ARGV = ["ctx", "unit", "help", "--usage", ...UNIT_USAGE_VERBS]

export interface BlockDeps {
  directory: string
  run: CtxRun
  cat: CtxRun
  config: Config
  log: Log
}

class BlockRefusal extends Error {
  constructor(
    readonly kind: "boot" | "handoff" | "command",
    readonly command = "",
    readonly code = 0,
  ) {
    super(kind + " " + command + " " + code)
  }
}

const partText = (part: unknown): string | null => {
  if (!part || typeof part !== "object") return null
  const found = (part as { text?: unknown }).text
  return typeof found === "string" ? found : null
}

const setPartText = (part: unknown, nextText: string) => {
  if (!part || typeof part !== "object") return
  ;(part as { text: string }).text = nextText
}

const isBlockPart = (part: unknown): boolean => {
  if (!part || typeof part !== "object") return false
  const metadata = (part as { metadata?: unknown }).metadata
  if (!metadata || typeof metadata !== "object") return false
  const contexture = (metadata as { contexture?: unknown }).contexture
  if (!contexture || typeof contexture !== "object") return false
  return typeof (contexture as { block?: unknown }).block === "string"
}

const instructionPaths = (message: unknown): string[] => {
  if (!message || typeof message !== "object") return []
  const metadata = (message as { metadata?: unknown }).metadata
  if (!metadata || typeof metadata !== "object") return []
  const instruction = (metadata as { instruction?: unknown }).instruction
  if (!instruction || typeof instruction !== "object") return []
  const listed = (instruction as { paths?: unknown }).paths
  if (!Array.isArray(listed)) return []
  return listed.filter((entry): entry is string => typeof entry === "string")
}

const carries = (message: unknown, held: HeldText): boolean => {
  if (!message || typeof message !== "object") return false
  const content = (message as { content?: unknown }).content
  if (!Array.isArray(content)) return false
  return content.some((part) => {
    const carried = partText(part)
    return carried !== null && heldSwap(carried, held, "") !== null
  })
}

const stripLoader = (system: unknown[]): number => {
  let removed = 0
  for (const part of system) {
    const carried = partText(part)
    if (carried === null) continue
    let stripped = carried
    for (;;) {
      const swapped = heldSwap(stripped, HELD_LOADER, "")
      if (swapped === null) break
      stripped = swapped
    }
    if (stripped !== carried) {
      setPartText(part, stripped)
      removed += 1
    }
  }
  return removed
}

const stripBlocks = (system: unknown[]) => {
  for (let index = system.length - 1; index >= 0; index--) {
    if (isBlockPart(system[index])) system.splice(index, 1)
  }
}

export function makeBlock(deps: BlockDeps): BlockRuntime {
  const { directory, run, cat, config, log } = deps
  const workspaceLoader = resolve(directory, "AGENTS.md")
  const workspaceClaude = resolve(directory, "CLAUDE.md")
  const isWorkspaceLoader = (candidate: string): boolean => {
    const full = resolve(directory, candidate)
    return full === workspaceLoader || full === workspaceClaude
  }
  const cache = new Map<BlockForm, BuiltBlock>()
  let lastBytes = 0

  const invalidate = () => {
    const forms = cache.size
    cache.clear()
    log("block-invalidated", { forms })
  }

  const bytes = () => lastBytes

  const exec = async (argv: string[], program: "ctx" | "cat"): Promise<string> => {
    const result = program === "cat" ? await cat(argv.slice(1)) : await run(argv.slice(1))
    if (result.code !== 0) throw new BlockRefusal("command", commandOf(argv), result.code)
    return result.stdout
  }

  /**
   * The order's body: the word, then the workspace's @handoff, @close, and
   * @refresh sections as the composed layer has them with the load step
   * swapped, then the overlay blocks addressed to those sections, workspace
   * first and local after, each whole under its own heading.
   */
  const orderBody = (layer: string, workspace: string, local: string): string => {
    const parts = [HANDOFF_WORD]
    for (const heading of ORDER_HEADINGS) {
      const section = sectionOf(layer, heading)
      if (section !== null) parts.push(section)
    }
    parts.push(...blocksAddressedTo(workspace, ORDER_HEADINGS))
    if (local !== "") parts.push(...blocksAddressedTo(local, ORDER_HEADINGS))
    return parts.join("\n")
  }

  const build = async (form: BlockForm): Promise<BuiltBlock> => {
    const cached = cache.get(form)
    if (cached !== undefined) return cached
    const sections: string[] = []
    sections.push("[ctx compose]\n" + (await exec(["ctx", "compose"], "ctx")))
    const lawLayer = await exec(["cat", "AGENTS.generated.md"], "cat")
    const setupLayer = heldSwap(lawLayer, HELD_BOOT_SETUP, "  " + bootSetupLine() + "\n")
    if (setupLayer === null) throw new BlockRefusal("boot")
    const loadLayer = heldSwap(setupLayer, HELD_BOOT_LOAD, "  " + bootLoadLine(form === "unit") + "\n")
    if (loadLayer === null) throw new BlockRefusal("boot")
    const bootedLayer = heldSwap(loadLayer, HELD_BOOT_STAMP, "  " + bootStampLine() + "\n")
    if (bootedLayer === null) throw new BlockRefusal("boot")
    const handedLayer = heldSwap(bootedLayer, HELD_HANDOFF, "    " + handoffLine() + "\n")
    if (handedLayer === null) throw new BlockRefusal("handoff")
    sections.push("[AGENTS.generated.md (the law layer)]\n" + handedLayer)
    const hasWorkspace = existsSync(join(directory, "AGENTS.workspace.md"))
    const workspace = hasWorkspace ? await exec(["cat", "AGENTS.workspace.md"], "cat") : ""
    if (hasWorkspace) sections.push("[AGENTS.workspace.md (the shared overlay)]\n" + workspace)
    const local = existsSync(join(directory, "AGENTS.local.md"))
    const localText = local ? await exec(["cat", "AGENTS.local.md"], "cat") : ""
    if (local) sections.push("[AGENTS.local.md (the local amendment)]\n" + localText)
    sections.push("[ctx config load]\n" + (await exec(["ctx", "config", "load"], "ctx")))
    sections.push("[ctx help --all]\n" + (await exec(["ctx", "help", "--all"], "ctx")))
    sections.push("[" + commandOf(UNIT_USAGE_ARGV) + "]\n" + (await exec(UNIT_USAGE_ARGV, "ctx")))
    for (const argv of bootArgv(config.bootCommands)) {
      sections.push("[boot command: " + commandOf(argv) + "]\n" + (await exec(argv, "ctx")))
    }
    const blockBytes = ["<contexture-block>", ...sections, "</contexture-block>"].join("\n\n")
    const order = orderBody(handedLayer, workspace, localText)
    const built = { text: blockBytes, order }
    cache.set(form, built)
    log("block-built", {
      form,
      bytes: Buffer.byteLength(blockBytes),
      hash: sha256(blockBytes),
      sections: sections.length,
      orderBytes: Buffer.byteLength(order),
      local,
      bootCommands: config.bootCommands.length,
    })
    return built
  }

  const place = async (event: BlockEvent, unit: string | null): Promise<BlockOutcome> => {
    const form: BlockForm = unit === null ? "none" : "unit"
    const drop: number[] = []
    for (let index = 0; index < event.messages.length; index++) {
      const message = event.messages[index]
      const paths = instructionPaths(message)
      if (paths.length === 0) continue
      if (paths.some(isWorkspaceLoader)) {
        if (!carries(message, HELD_LOADER)) {
          log("block-held", { text: "loader", path: paths.join(", ") })
          return { kind: "held", text: "loader" }
        }
        drop.push(index)
      } else if (carries(message, HELD_LOADER)) {
        drop.push(index)
      }
    }
    let blockText: string
    try {
      blockText = (await build(form)).text
    } catch (error) {
      if (!(error instanceof BlockRefusal)) throw error
      if (error.kind === "command") {
        log("block-refused", { form, command: error.command, code: error.code })
        return { kind: "refused", command: error.command, code: error.code }
      }
      log("block-held", { text: error.kind })
      return { kind: "held", text: error.kind }
    }
    const removedParts = stripLoader(event.system)
    const dropped: string[] = []
    for (let index = drop.length - 1; index >= 0; index--) {
      const at = drop[index]
      dropped.push(instructionPaths(event.messages[at]).join(", "))
      event.messages.splice(at, 1)
    }
    stripBlocks(event.system)
    event.system.push({ type: "text", text: blockText, metadata: { contexture: { block: form } } })
    const size = Buffer.byteLength(blockText)
    lastBytes = size
    const hash = sha256(blockText)
    log("block-placed", {
      form,
      unit,
      bytes: size,
      hash,
      removedParts,
      dropped,
      systemParts: event.system.length,
      messages: event.messages.length,
    })
    return { kind: "placed", form, text: blockText, bytes: size, hash, removedParts, dropped }
  }

  const order = async (form: BlockForm): Promise<string> => (await build(form)).order

  return { place, order, invalidate, bytes }
}
