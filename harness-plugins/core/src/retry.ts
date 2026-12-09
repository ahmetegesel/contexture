/**
 * The storage retry ladder.
 *
 * A passing failure, a storage exit that a later attempt can clear such as a
 * lock, is tried up to ten times with waits doubling from 100 ms to at most
 * 5 s. A refusal that will not change, a semantic exit or a corrupt record, is
 * not retried. The caller stops the turn when the last attempt still fails.
 */

export interface Attempt {
  code: number
  stdout: string
  stderr: string
}

export interface RetryOptions {
  tries?: number
  baseMs?: number
  maxMs?: number
  sleep?: (ms: number) => Promise<void>
  log?: (event: string, data?: Record<string, unknown>) => void
}

export function passingFailure(result: Attempt): boolean {
  if (result.code !== 2) return false
  return !/ERR_STORAGE_CORRUPT|ERR_INVALID_ARGUMENT|ERR_CAPABILITY_UNSUPPORTED/.test(result.stderr)
}

const wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms))

export async function withStorageRetry<T extends Attempt>(
  operation: () => Promise<T>,
  options: RetryOptions = {},
): Promise<{ result: T; tries: number; waits: number[] }> {
  const tries = options.tries ?? 10
  const base = options.baseMs ?? 100
  const max = options.maxMs ?? 5000
  const sleep = options.sleep ?? wait
  const waits: number[] = []
  let result = await operation()
  let attempt = 1
  while (attempt < tries && passingFailure(result)) {
    const capped = Math.min(base * 2 ** (attempt - 1), max)
    waits.push(capped)
    options.log?.("storage-retry", { attempt, code: result.code, stderr: result.stderr.trim().slice(0, 200), waitMs: capped })
    await sleep(capped)
    result = await operation()
    attempt += 1
  }
  options.log?.("storage-attempts", { tries: attempt, code: result.code, waits })
  return { result, tries: attempt, waits }
}
