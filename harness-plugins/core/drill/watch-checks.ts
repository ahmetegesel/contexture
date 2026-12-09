/**
 * The watch-only checker: reads a plugin log and a session export and proves
 * the mode observed without acting.
 *
 * It is a no-model check over a run's artifacts. It fails unless the plugin
 * logged its watch setup, logged at least one step line with the four fields,
 * emitted no acting event, and left the session with one user message and no
 * synthetic message, compaction, or plugin tool.
 *
 * Usage: bun watch-checks.ts --log <plugin.log> --session <session.json>
 *        [--events <run.jsonl>] [--require-crossing]
 */

import { readFileSync } from "node:fs"

const args = process.argv.slice(2)
const value = (name: string) => {
  const at = args.indexOf("--" + name)
  return at >= 0 ? args[at + 1] : ""
}
const flag = (name: string) => args.includes("--" + name)

const logPath = value("log")
const sessionPath = value("session")
const eventsPath = value("events")

if (logPath === "" || sessionPath === "") {
  console.error("watch-checks: --log and --session are required")
  process.exit(2)
}

const checks: Array<{ name: string; pass: boolean; detail: string }> = []
const check = (name: string, pass: boolean, detail = "") => checks.push({ name, pass, detail })

const lines = readFileSync(logPath, "utf8")
  .split("\n")
  .filter((line) => line.trim() !== "")
  .map((line) => JSON.parse(line) as Record<string, unknown>)

const session = JSON.parse(readFileSync(sessionPath, "utf8")) as {
  messages?: Array<{ type?: string; text?: string; content?: unknown }>
}
const messages = session.messages ?? []

const setup = lines.find((line) => line.event === "setup")
check("the plugin logged its watch setup", setup !== undefined)
check("the setup names watchOnly true", setup?.watchOnly === true, String(setup?.watchOnly))

const watchSteps = lines.filter((line) => line.event === "watch-step")
check("at least one watch-step line", watchSteps.length > 0, String(watchSteps.length))
check(
  "one watch-step line per reported step",
  watchSteps.length > 0 && watchSteps.every((line) => typeof line.step === "number"),
)

const fields = [
  "observedFullness",
  "wouldBeFullness",
  "line",
  "crossed",
  "blockOneBytes",
  "recordBytes",
  "recordTokens",
  "wouldOrder",
  "wouldOrderAt",
  "window",
]
const missing: string[] = []
for (const line of watchSteps) {
  for (const field of fields) {
    if (field === "wouldOrderAt") continue
    if (line[field] === undefined) missing.push("step " + line.step + ": " + field)
  }
  if (line.crossed === true && line.wouldOrderAt === undefined) missing.push("step " + line.step + ": wouldOrderAt")
  if (!["next-step", "idle", "none"].includes(String(line.wouldOrder))) {
    missing.push("step " + line.step + ": wouldOrder " + String(line.wouldOrder))
  }
}
check("every watch-step carries the required fields", missing.length === 0, missing.slice(0, 5).join("; "))

const crossed = watchSteps.filter((line) => line.crossed === true)
if (flag("require-crossing")) {
  check("the line was crossed at least once", crossed.length > 0, String(crossed.length))
  check(
    "the crossing names when the order would have gone out",
    crossed.length > 0 && crossed.some((line) => line.wouldOrder !== "none" && typeof line.wouldOrderAt === "string"),
  )
  check(
    "the crossing names a real order point",
    crossed.some((line) => line.wouldOrder === "next-step" || line.wouldOrder === "idle"),
  )
}

const acting = new Set([
  "order-injected",
  "order-retried",
  "order-suppressed",
  "compaction-requested",
  "compaction-hook",
  "compaction-ended",
  "continuation",
  "carry-on",
  "carry-ceiling",
  "stamp",
  "block-two-rebuilt",
  "weight-advice",
  "load-intercepted",
  "handoff-tool",
  "handoff-accepted",
  "handoff-fallback-entry",
  "handoff-baseline",
  "mapped",
  "record-write",
  "block-one",
  "block-two",
  "weight",
  "user-stop",
])
const acted = lines.filter((line) => acting.has(String(line.event)))
check("no acting event in the log", acted.length === 0, acted.map((line) => String(line.event)).join(", "))

const compactions = messages.filter((message) => message.type === "compaction")
check("no compaction in the session", compactions.length === 0, String(compactions.length))

const synthetic = messages.filter((message) => message.type === "synthetic")
const pluginSynthetic = synthetic.filter((message) => !String(message.text ?? "").startsWith("Instructions from:"))
check(
  "no plugin synthetic message in the session",
  pluginSynthetic.length === 0,
  pluginSynthetic.length + " plugin, " + (synthetic.length - pluginSynthetic.length) + " harness",
)

const user = messages.filter((message) => message.type === "user")
check("exactly one user message", user.length === 1, String(user.length))

const handoff = lines.filter((line) => String(line.event).startsWith("handoff"))
check("no handoff tool event", handoff.length === 0)

if (eventsPath !== "") {
  const events = readFileSync(eventsPath, "utf8")
  check("the run did not call the handoff tool", !/"tool":"handoff"/.test(events))
}

for (const result of checks) {
  console.log((result.pass ? "PASS " : "FAIL ") + result.name + (result.detail ? " [" + result.detail + "]" : ""))
}
const failed = checks.filter((result) => !result.pass).length
console.log("watch checks: " + (checks.length - failed) + "/" + checks.length + " passed")
process.exit(failed === 0 ? 0 : 1)
