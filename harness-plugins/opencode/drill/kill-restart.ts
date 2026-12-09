import { mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { Loop, type LoopState } from "../../core/src/phase"
import { loopKey, recallUnit, rememberLoop, sessionKey, type Store } from "../../core/src/session"
import { validateConfig } from "../src/config"
import { makeProgram, makeRun } from "../src/ctx"
import type { PluginContext } from "../src/deps"
import { makeLog } from "../src/log"
import { makeLoop } from "../src/loop"
import { makeReplay } from "../src/replay"
import { createState, makeSession } from "../src/state"

/**
 * The kill and restart drill. `prepare` builds a period, prepares the next one
 * through sealRound, and is killed with SIGKILL between the replay row's save
 * and the loop row's save. `resume` restores the stale loop row and must adopt
 * the prepared period: no command runs again and no second stamp is written.
 * Run it through kill-restart.sh; it needs a scratch workspace with its own
 * drawer and a copy of the record.
 */

const SESSION = "ses_kill_drill"
const UNIT = "portable-runtime"
const mode = process.argv[2] ?? ""
const scenario = process.argv[3] ?? "handoff"
const force = scenario === "no-order"
const root = process.env.KILL_DRILL_SCRATCH ?? join(process.cwd(), ".contexture/tmp/build-the-fallbacks/kill-drill")
const ws = join(root, "ws")
const out = join(root, "out")
const statePath = join(out, "state-" + scenario + ".json")
const resultPath = join(out, "result-" + scenario + "-" + mode + ".json")
mkdirSync(out, { recursive: true })

const config = validateConfig({
  unit: UNIT,
  lineTokens: 260000,
  nativeLineTokens: 320000,
  charsPerToken: 3.74,
  stamp: true,
  bootCommands: [],
  logPath: join(out, "plugin.log"),
  meterPath: join(out, "weight.json"),
})

const readRows = (): Record<string, string> => {
  try {
    const parsed = JSON.parse(readFileSync(statePath, "utf8")) as { rows?: Record<string, string> }
    return parsed.rows ?? {}
  } catch {
    return {}
  }
}

const rows = readRows()
const store: Store = {
  async get(key) {
    const value = rows[key]
    return value
  },
  async set(key, value) {
    rows[key] = value
    writeFileSync(statePath, JSON.stringify({ rows }, null, 2) + "\n")
  },
}

const log = makeLog(join(out, "drill-" + scenario + "-" + mode + ".jsonl"))
const state = createState(config)
const session = makeSession({ storage: store, config, log, state })
const run = makeRun(ws)
const cat = makeProgram(ws, "cat")
const git = makeProgram(ws, "git")
const replay = makeReplay({
  directory: ws,
  run,
  cat,
  git,
  config,
  log,
  session,
  store,
  laneParent: () => null,
  limits: () => ({ line: state.line, reserve: state.reserve }),
})
const loop = makeLoop({ ctx: {} as PluginContext, config, run, replay, log, session })

let killArmed = false
let builds = 0
const realSave = session.saveLoop
session.saveLoop = async (sessionID: string, current: Loop) => {
  if (killArmed) {
    killArmed = false
    process.kill(process.pid, "SIGKILL")
    await new Promise(() => {})
  }
  await realSave(sessionID, current)
}
const realBuild = replay.buildNext
replay.buildNext = async (sessionID: string, unit: string, round?: number) => {
  builds += 1
  return realBuild(sessionID, unit, round)
}

const finish = (result: Record<string, unknown>) => {
  writeFileSync(resultPath, JSON.stringify(result, null, 2) + "\n")
  console.log(JSON.stringify(result))
}

if (mode === "prepare") {
  const mapping = await recallUnit(store, SESSION)
  if (mapping === null) await store.set(sessionKey(SESSION), UNIT)
  const first = await replay.buildNext(SESSION, UNIT)
  if (!first) throw new Error("the first period was not built")
  const current = await session.loopFor(SESSION)
  current.state.phase = scenario === "no-order" ? "waiting" : "handed"
  current.state.round = 1
  current.state.sealed = scenario === "no-order" ? 1 : 0
  current.state.period = first.period
  current.state.handoffDone = true
  current.state.recordHash = "baseline"
  await rememberLoop(store, SESSION, current.state)
  log("drill-prepare", {
    scenario,
    period: first.period,
    bytes: first.bytes,
    stamped: first.stamped,
    round: current.state.round,
    sealed: current.state.sealed,
  })
  killArmed = true
  await loop.sealRound(SESSION, current, "handoff-tool", { force })
  throw new Error("the kill did not land")
}

if (mode === "resume") {
  const restored = await recallLoopRow()
  if (restored === null) throw new Error("the loop row was not restored")
  log("drill-resume", {
    scenario,
    force,
    phase: restored.state.phase,
    round: restored.state.round,
    sealed: restored.state.sealed,
    period: restored.state.period,
  })
  const result = await loop.sealRound(SESSION, restored, "handoff-tool", { force })
  const prepared = await replay.stored(SESSION)
  finish({
    mode,
    scenario,
    force,
    anchor: result.anchor,
    phase: restored.state.phase,
    round: restored.state.round,
    sealed: restored.state.sealed,
    period: prepared?.period ?? 0,
    stamped: prepared?.stamped ?? false,
    recordHash: prepared?.recordHash ?? "",
    bytes: prepared?.bytes ?? 0,
    builds,
  })
} else if (mode !== "prepare") {
  throw new Error("usage: kill-restart.ts prepare|resume [handoff|no-order]")
}

async function recallLoopRow(): Promise<Loop | null> {
  const value = await store.get(loopKey(SESSION))
  if (typeof value !== "string" || value === "") return null
  const parsed = JSON.parse(value) as Partial<LoopState>
  return new Loop({ line: config.lineTokens, handoffSteps: 4, handoffTries: 1 }, parsed)
}
