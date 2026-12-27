import { Plugin } from "@opencode/plugin"
import { mkdirSync } from "node:fs"
import { dirname, isAbsolute, join } from "node:path"
import * as lines from "../../core/src/lines"
import type { Store } from "../../core/src/session"
import { makeBlock } from "./block"
import { registerCommand } from "./command"
import { loadConfig, type Config } from "./config"
import { makeProgram, makeRun, type CtxRun } from "./ctx"
import type { PluginContext } from "./deps"
import { registerBoot } from "./boot"
import { subscribeEvents, type EventsDeps } from "./events"
import { registerHandoff } from "./handoff"
import { registerHooks } from "./hooks"
import { syntheticID } from "./ids"
import { registerInertLine, recordSwitch, type InertReason } from "./inert"
import { makeLog } from "./log"
import { makeLoop } from "./loop"
import { makeMetering } from "./metering"
import { makeReplay } from "./replay"
import { createState, makeSession } from "./state"
import { makeTextGate } from "./texts"
import { registerUnitTools } from "./unit"

/**
 * The OpenCode plugin's registration: config, log, session state, the replay,
 * the loop, the handoff tool, the session hooks, the boot delivery hooks, and
 * the event stream. Each responsibility lives in its own module; this file
 * wires them.
 *
 * The plugin is inert on the new record until it is reworked: the workspace's
 * record format is read once at setup, and on the new record (or a format 1
 * workspace whose unit commands the format gate refuses) it registers only
 * one line that tells the user and the agent why, and nothing that takes over.
 */

export interface SetupOverrides {
  run?: CtxRun
  cat?: CtxRun
  git?: CtxRun
}

export interface SetupContext {
  location: { directory: string }
  storage: Store
  model: { list: () => Promise<unknown> }
  session: {
    synthetic: (input: {
      sessionID: string
      text: string
      delivery?: "steer"
      metadata?: Record<string, unknown>
    }) => Promise<unknown>
    context: (input: { sessionID: string }) => Promise<unknown>
    compact: (input: { sessionID: string }) => Promise<unknown>
    hook: (name: never, handler: never) => Promise<unknown>
  }
  command: {
    transform: (edit: (editor: { add: (spec: never) => void }) => unknown) => Promise<unknown>
  }
  tool: {
    transform: (edit: (editor: { add: (spec: never) => void }) => unknown) => Promise<unknown>
    hook: (name: never, handler: never) => Promise<unknown>
  }
  event: unknown
}

export async function setupPlugin(ctx: SetupContext, overrides: SetupOverrides = {}) {
  const directory = ctx.location.directory
  const config: Config = loadConfig(directory)
  const watchOnly = config.watchOnly
  const logPath = isAbsolute(config.logPath) ? config.logPath : join(directory, config.logPath)
  mkdirSync(dirname(logPath), { recursive: true })
  const log = makeLog(logPath)
  const run = overrides.run ?? makeRun(directory)
  const cat = overrides.cat ?? makeProgram(directory, "cat")
  const git = overrides.git ?? makeProgram(directory, "git")

  const record = await recordSwitch(directory, run)
  if (record.inert) {
    log("inert", {
      plugin: "contexture.opencode",
      directory,
      format: record.format,
      reason: record.reason,
      watchOnly,
    })
    await registerInertLine({
      hook: (name, handler) => ctx.session.hook(name as never, handler as never),
      synthetic: (input) => ctx.session.synthetic(input),
      log,
      format: record.format,
      reason: record.reason as InertReason,
    })
    return () => {
      log("dispose", { inert: true })
    }
  }

  log("setup", {
    plugin: "contexture.opencode",
    directory,
    unit: config.unit,
    watchOnly,
    lineTokens: config.lineTokens,
    linePercent: config.linePercent,
    handoffOrder: config.handoffOrder,
    handoffOrderBytes: Buffer.byteLength(config.handoffOrder),
    weightWindowTokens: config.weightWindowTokens,
    charsPerToken: config.charsPerToken,
    nativeLineTokens: config.nativeLineTokens,
    prefixBytes: config.prefixBytes,
    handoffSteps: config.handoffSteps,
    stamp: config.stamp,
    bootCommands: config.bootCommands,
    evidenceDir: config.evidenceDir,
    logPath: config.logPath,
    meterPath: config.meterPath,
    recordFormat: record.format,
  })

  const state = createState(config)
  const session = makeSession({ storage: ctx.storage, config, log, state })
  const texts = makeTextGate(directory)
  const block = makeBlock({ directory, run, cat, config, log })
  const meter = makeMetering({
    modelList: () => ctx.model.list(),
    config,
    log,
    state,
    session,
    directory,
    blockBytes: () => block.bytes(),
    notify: async (sessionID, text, step) => {
      await ctx.session.synthetic({
        sessionID,
        text,
        metadata: { source: "contexture-plugin", step },
      })
    },
  })
  const replay = makeReplay({
    directory,
    run,
    cat,
    git,
    config,
    log,
    session,
    store: ctx.storage,
    laneParent: (sessionID) => {
      const parent = state.children.get(sessionID)
      return typeof parent === "string" ? parent : null
    },
    limits: () => ({ line: state.line, reserve: state.reserve }),
    onRefused: async (input) => {
      state.disabled.set(input.sessionID, input.reason)
      const text = lines.tooHeavyLine(input.tokens, input.reserve, input.line)
      log("guard", {
        sessionID: input.sessionID,
        unit: input.unit,
        reason: input.reason,
        tokens: input.tokens,
        reserve: input.reserve,
        line: input.line,
        bytes: input.bytes,
        period: input.period,
      })
      try {
        await ctx.session.synthetic({
          sessionID: input.sessionID,
          text,
          metadata: { source: "contexture-plugin", step: "guard", reason: input.reason },
        })
        log("guard-line", { sessionID: input.sessionID, reason: input.reason, bytes: Buffer.byteLength(text) })
      } catch (error) {
        log("guard-line-failed", { sessionID: input.sessionID, reason: input.reason, error: String(error) })
      }
    },
    onBuilt: async (sessionID, record) => {
      // Every period build invalidates the block except a compaction seal,
      // which runs before compaction ends; compaction-ended invalidates it
      // so the pre-compaction system prompt stays cache-stable.
      if (record.start !== "compaction") block.invalidate()
      const current = await session.loopFor(sessionID)
      await meter.weigh(sessionID, current, record.unit, record.bytes, "replay", record.anchor)
    },
  })
  const loop = makeLoop({ ctx: ctx as unknown as PluginContext, config, replay, log, session })

  const orderText = async (unit: string, round: number): Promise<string> => {
    const body = config.handoffOrder !== "" ? config.handoffOrder : await block.order("unit")
    return lines.order(body, unit, round)
  }
  const laneOf = (sessionID: string) => {
    const parent = state.children.get(sessionID)
    return typeof parent === "string" ? parent : null
  }
  const sendCommand = async (sessionID: string, text: string, step: string): Promise<string> => {
    const admitted = await ctx.session.synthetic({
      sessionID,
      text,
      // The command's order starts a handoff at idle, the case the loop
      // already has for an order served at idle; only a refusal steers.
      ...(step === "order" ? {} : { delivery: "steer" as const }),
      metadata: { source: "contexture-plugin", step },
    })
    return syntheticID(admitted)
  }

  await ctx.command.transform((editor) => {
    registerCommand({
      session,
      loop,
      log,
      watchOnly,
      laneOf,
      order: orderText,
      send: sendCommand,
      add: (spec) => editor.add(spec as never),
    })
  })

  // The unit tools and the handoff share one transform: the load is offered
  // in every mode, the reopen and the handoff only when the plugin acts.
  await ctx.tool.transform((editor) => {
    registerUnitTools({
      session,
      run,
      log,
      laneParent: laneOf,
      watchOnly,
      add: (spec) => editor.add(spec as never),
    })
    if (!watchOnly) {
      registerHandoff({
        session,
        loop,
        log,
        add: (spec) => editor.add(spec as never),
      })
    }
  })

  await registerHooks({
    ctx: ctx as unknown as PluginContext,
    config,
    watchOnly,
    session,
    state,
    meter,
    loop,
    replay,
    texts,
    block,
    log,
    hook: (name, handler) => ctx.session.hook(name as never, handler as never),
  })

  await registerBoot({
    replay,
    hook: (name, handler) => ctx.tool.hook(name as never, handler as never),
  })

  const controller = subscribeEvents({
    ctx: ctx as unknown as EventsDeps["ctx"],
    config,
    watchOnly,
    session,
    state,
    meter,
    loop,
    block,
    log,
  })

  return () => {
    controller.abort()
    log("dispose", { loops: state.loops.size })
  }
}

export default Plugin.define({
  id: "contexture.opencode",
  setup: (ctx) => setupPlugin(ctx as unknown as SetupContext),
})
