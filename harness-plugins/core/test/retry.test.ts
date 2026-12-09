import { describe, expect, test } from "bun:test"
import { passingFailure, withStorageRetry, type Attempt } from "../src/retry"

const attempt = (code: number, stderr = ""): Attempt => ({ code, stdout: "", stderr })

describe("the storage retry ladder", () => {
  test("retries a passing lock with waits doubling to the cap", async () => {
    const waits: number[] = []
    let calls = 0
    const run = async () => {
      calls += 1
      return calls < 4 ? attempt(2, "ERROR: ERR_STORAGE_LOCKED: the unit lock is held") : attempt(0)
    }
    const result = await withStorageRetry(run, {
      sleep: async (ms) => {
        waits.push(ms)
      },
    })
    expect(result.result.code).toBe(0)
    expect(result.tries).toBe(4)
    expect(waits).toEqual([100, 200, 400])
  })

  test("stops after ten attempts and names the last result", async () => {
    let calls = 0
    const waits: number[] = []
    const result = await withStorageRetry(
      async () => {
        calls += 1
        return attempt(2, "ERROR: ERR_STORAGE_LOCKED: the unit lock is held")
      },
      {
        sleep: async (ms) => {
          waits.push(ms)
        },
      },
    )
    expect(calls).toBe(10)
    expect(result.tries).toBe(10)
    expect(waits).toEqual([100, 200, 400, 800, 1600, 3200, 5000, 5000, 5000])
    expect(result.result.code).toBe(2)
  })

  test("a refusal that will not change is not retried", async () => {
    let calls = 0
    const result = await withStorageRetry(async () => {
      calls += 1
      return attempt(1, "ERROR: ERR_INVALID_ARGUMENT: no such unit")
    })
    expect(calls).toBe(1)
    expect(result.tries).toBe(1)
    expect(passingFailure(attempt(1, "ERROR: ERR_INVALID_ARGUMENT"))).toBe(false)
    expect(passingFailure(attempt(2, "ERROR: ERR_STORAGE_CORRUPT"))).toBe(false)
    expect(passingFailure(attempt(2, "ERROR: ERR_STORAGE_LOCKED"))).toBe(true)
  })
})
