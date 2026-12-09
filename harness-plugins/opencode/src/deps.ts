import type { Buckets } from "../../core/src/gauge"

/**
 * The slice of OpenCode's plugin context the adapter uses, named structurally
 * so every responsibility module takes only what it calls.
 */

export interface SessionApi {
  synthetic(input: {
    sessionID: string
    text: string
    delivery?: "steer"
    metadata?: Record<string, unknown>
  }): Promise<unknown>
  context(input: { sessionID: string }): Promise<Array<{ type: string; tokens?: Buckets }>>
  compact(input: { sessionID: string }): Promise<unknown>
}

export interface ModelApi {
  list(): Promise<unknown>
}

export interface StorageApi {
  get(key: string): Promise<unknown>
  set(key: string, value: string): Promise<void>
}

export interface PluginContext {
  storage: StorageApi
  session: SessionApi
  model: ModelApi
}
