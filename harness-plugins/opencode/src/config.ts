import { readFileSync } from "node:fs"
import { join } from "node:path"
import { bootCommandsOf } from "../../core/src/replay"

/**
 * The plugin's configuration, one file beside its source.
 *
 * `unit` is the fallback unit a compaction summary may name; `lineTokens` lowers
 * the handoff line for a test and never raises it; `linePercent` lowers it to a
 * share of the model's window, and the lower of the two wins; `handoffOrder`
 * replaces the default order body whole when it is not empty; the default body
 * is the word followed by the workspace's own handoff law, cut when the period's
 * block is built.
 * `weightWindowTokens` is a
 * named test room for the weight, zero meaning the model's own window;
 * `charsPerToken` and `prefixBytes` are the measured densities the weight uses.
 * `nativeLineTokens` replaces OpenCode's own compaction line; zero derives
 * OpenCode's default, 15 percent of the window and at least 16,000 tokens free,
 * and a declared value still replaces the derived one. `watchOnly` makes the plugin
 * observe and log without acting: no order,
 * no compaction, no continuation, no stamp, no synthetic message, and no
 * fabricated step. `bootCommands` lists the commands a workspace adds to the
 * boot after the rhythm in force; each is a command line beginning with ctx and
 * a value that does not is refused when the configuration is read. `evidenceDir`
 * copies each period's replay row for a proof and is empty in the product. The
 * log and meter paths default to the workspace scratch; a proof's own
 * configuration points them at its output folder.
 */
export interface Config {
  unit: string
  watchOnly: boolean
  lineTokens: number
  linePercent: number
  handoffOrder: string
  weightWindowTokens: number
  charsPerToken: number
  nativeLineTokens: number
  prefixBytes: number
  handoffSteps: number
  handoffTries: number
  handoffOutputTokens: number
  stamp: boolean
  childProbe: boolean
  bootCommands: string[]
  evidenceDir: string
  logPath: string
  meterPath: string
}

export const defaults: Config = {
  unit: "",
  watchOnly: false,
  lineTokens: 0,
  linePercent: 0,
  handoffOrder: "",
  weightWindowTokens: 0,
  charsPerToken: 3.74,
  nativeLineTokens: 0,
  prefixBytes: 56649,
  handoffSteps: 24,
  handoffTries: 1,
  handoffOutputTokens: 8192,
  stamp: true,
  childProbe: false,
  bootCommands: [],
  evidenceDir: "",
  logPath: ".contexture/tmp/opencode-plugin/plugin.log",
  meterPath: ".contexture/tmp/opencode-plugin/weight.json",
}

/**
 * The read check: the list is a list of command lines, each beginning with ctx.
 * A wrong shape throws here, before the adapter registers anything.
 */
export function validateConfig(raw: Partial<Config>): Config {
  const config: Config = { ...defaults, ...raw }
  config.bootCommands = bootCommandsOf(raw.bootCommands)
  if (typeof config.handoffOrder !== "string") {
    throw new Error("handoffOrder must be a string")
  }
  if (typeof config.linePercent !== "number" || !Number.isFinite(config.linePercent) || config.linePercent < 0) {
    throw new Error("linePercent must be a non-negative number")
  }
  if (typeof config.evidenceDir !== "string") throw new Error("evidenceDir must be a string")
  return config
}

export function loadConfig(directory: string): Config {
  const path = join(directory, "harness-plugins/opencode/config.json")
  let raw: Partial<Config>
  try {
    raw = JSON.parse(readFileSync(path, "utf8")) as Partial<Config>
  } catch {
    return validateConfig({})
  }
  return validateConfig(raw)
}
