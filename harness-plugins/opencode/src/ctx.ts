/**
 * The plugin's door to ctx, cat, and git: one spawn helper, bounded by a
 * timeout.
 *
 * The ctx calls run ctx directly, not through `ctx run`: the runner compacts the
 * stream, and the replay needs the exact bytes the record produced. The output
 * never enters the model's context except as the replay the plugin places.
 */

export interface RunResult {
  code: number
  stdout: string
  stderr: string
}

export type CtxRun = (args: string[], timeoutMs?: number) => Promise<RunResult>
export type GitRun = (args: string[], timeoutMs?: number) => Promise<RunResult>

const makeExec =
  (directory: string, program: string) =>
  async (args: string[], timeoutMs = 120000): Promise<RunResult> => {
    const proc = Bun.spawn([program, ...args], {
      cwd: directory,
      stdout: "pipe",
      stderr: "pipe",
      env: { ...process.env },
    })
    let timedOut = false
    const timer = setTimeout(() => {
      timedOut = true
      try {
        proc.kill()
      } catch {
        // the process already ended
      }
    }, timeoutMs)
    const [stdout, stderr, code] = await Promise.all([
      new Response(proc.stdout).text(),
      new Response(proc.stderr).text(),
      proc.exited,
    ])
    clearTimeout(timer)
    return { code, stdout, stderr: timedOut ? stderr + "\n(plugin: " + program + " timed out after " + timeoutMs + "ms)" : stderr }
  }

export function makeRun(directory: string): CtxRun {
  return makeExec(directory, "ctx")
}

export function makeProgram(directory: string, program: string): CtxRun {
  return makeExec(directory, program)
}

export function makeGit(directory: string): CtxRun {
  return makeExec(directory, "git")
}
