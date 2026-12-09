import { gauge, type Gauge } from "../../core/src/gauge"
import * as lines from "../../core/src/lines"
import { readingOf, recordRoom, prefixTokens, type WeightReading } from "../../core/src/weight"
import type { Loop } from "../../core/src/phase"
import type { Config } from "./config"
import type { Log } from "./log"
import type { Session, SessionState } from "./state"
import { meterPath, writeMeterFile, type MeterFile } from "./meter"

/**
 * The gauge, the line, and the weight meter.
 *
 * The window and the line come from the model the session runs; the replay
 * weight is a byte count converted at the measured density and written to the
 * meter file. Nothing here reads ctx's text.
 */

export interface MeteringDeps {
  modelList: () => Promise<unknown>
  config: Config
  log: Log
  state: SessionState
  session: Session
  directory: string
  /** The bytes of the law block placed in the system prompt; part of the prefix. */
  blockBytes?: () => number
  /** Puts one plain line in front of the session; the half-room warning only. */
  notify?: (sessionID: string, text: string, step: string) => Promise<void>
}

export interface Metering {
  resolveLine: (model: { providerID?: string; id?: string } | undefined) => Promise<void>
  weigh: (
    sessionID: string,
    loop: Loop,
    unit: string,
    bytes: number,
    source: string,
    anchor?: string,
  ) => Promise<WeightReading | null>
  weightGauge: (sessionID: string) => Gauge | null
  gaugeNow: (sessionID: string) => Gauge | null
  lineNow: () => number
}

const gaugeKey = (model: { providerID?: string; id?: string } | undefined): string => {
  if (!model?.providerID || !model?.id) return ""
  return model.providerID + "/" + model.id
}

export function makeMetering(deps: MeteringDeps): Metering {
  const { modelList, config, log, state, session, directory, notify } = deps
  const blockBytes = () => {
    const value = deps.blockBytes?.() ?? 0
    return Number.isFinite(value) && value > 0 ? value : 0
  }
  const prefixBytes = () => config.prefixBytes + blockBytes()

  const weightGauge = (sessionID: string): Gauge | null => {
    const key = state.modelBySession.get(sessionID) ?? ""
    const g = key === "" ? undefined : state.gaugeByModel.get(key)
    if (!g) return null
    return config.weightWindowTokens > 0 && config.weightWindowTokens !== g.window
      ? gauge(config.weightWindowTokens)
      : g
  }

  const gaugeNow = (sessionID: string): Gauge | null => {
    const key = state.modelBySession.get(sessionID) ?? ""
    return key === "" ? null : (state.gaugeByModel.get(key) ?? null)
  }

  const roomFor = (sessionID: string): { g: Gauge; room: number } | null => {
    const g = weightGauge(sessionID)
    if (!g) return null
    return { g, room: recordRoom(g, prefixBytes()) }
  }

  const resolveLine = async (model: { providerID?: string; id?: string } | undefined) => {
    const key = gaugeKey(model)
    if (key === "") return
    if (state.gauged.has(key)) return
    state.gauged.add(key)
    try {
      const listedModels = (await modelList()) as {
        data?: Array<{ providerID?: string; id?: string; limit: { context: number; input?: number } }>
      }
      const models = listedModels?.data ?? []
      const found = models.find((entry) => entry.providerID === model?.providerID && entry.id === model?.id)
      if (!found) {
        log("gauge-model-missing", { model: key })
        return
      }
      const window = Math.min(found.limit.input ?? found.limit.context, found.limit.context)
      const g = gauge(window, config.lineTokens, config.linePercent)
      state.gaugeByModel.set(key, g)
      state.productLine = g.line
      state.reserve = g.reserve
      if (state.line === 0) {
        state.line = g.effective
        for (const loop of state.loops.values()) loop.limits.line = state.line
      }
      const wg = config.weightWindowTokens > 0 ? gauge(config.weightWindowTokens) : g
      const room = recordRoom(wg, prefixBytes())
      log("gauge", {
        model: key,
        window,
        usable: g.usable,
        reserve: g.reserve,
        line: g.line,
        configured: g.configured,
        linePercent: config.linePercent,
        percent: g.percent,
        effective: g.effective,
        prefixBytes: prefixBytes(),
        blockBytes: blockBytes(),
        prefixTokens: prefixTokens(prefixBytes()),
        weightWindowTokens: config.weightWindowTokens > 0 ? config.weightWindowTokens : undefined,
        room,
        quarter: room / 4,
      })
    } catch (error) {
      log("gauge-failed", { model: key, error: String(error) })
    }
  }

  const weigh = async (
    sessionID: string,
    loop: Loop,
    unit: string,
    bytes: number,
    source: string,
    anchor = "",
  ): Promise<WeightReading | null> => {
    const found = roomFor(sessionID)
    if (!found) {
      log("weight-no-room", { sessionID, unit, source, bytes })
      return null
    }
    const reading = readingOf(bytes, found.room, config.charsPerToken)
    loop.weigh(reading)
    if (reading.half && !loop.state.halfWarned) {
      loop.state.halfWarned = true
      try {
        await notify?.(sessionID, lines.halfRoomLine(reading.tokens, reading.room), "half-room")
      } catch (error) {
        log("half-room-warning-failed", { sessionID, unit, source, error: String(error) })
      }
      log("half-room-warning", {
        sessionID,
        unit,
        source,
        tokens: reading.tokens,
        room: reading.room,
        percent: Number((reading.percent * 100).toFixed(2)),
      })
    }
    await session.saveLoop(sessionID, loop)
    const file: MeterFile = {
      time: new Date().toISOString(),
      sessionID,
      unit,
      anchor,
      source,
      advised: loop.state.weight.advised,
      pending: loop.state.weight.pending,
      ...reading,
    }
    try {
      writeMeterFile(meterPath(directory, config.meterPath), file)
    } catch (error) {
      log("weight-meter-failed", { sessionID, unit, source, error: String(error) })
    }
    log("weight", {
      sessionID,
      unit,
      source,
      anchor,
      bytes,
      tokens: reading.tokens,
      room: reading.room,
      quarter: reading.quarter,
      percent: Number((reading.percent * 100).toFixed(2)),
      above: reading.above,
      half: reading.half,
      advised: loop.state.weight.advised,
      pending: loop.state.weight.pending,
      charsPerToken: config.charsPerToken,
      prefixBytes: prefixBytes(),
      blockBytes: blockBytes(),
      window: found.g.window,
      testRoom: config.weightWindowTokens > 0 ? config.weightWindowTokens : undefined,
    })
    return reading
  }

  const lineNow = () => state.line || state.productLine

  return { resolveLine, weigh, weightGauge, gaugeNow, lineNow }
}
