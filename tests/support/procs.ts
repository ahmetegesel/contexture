import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

export const HUNG_TREE = 'sleep 300 & echo $! > pids; sleep 300 & echo $! >> pids; wait';

export function alive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

// a raw kill's guard: the target must still be this worker's child. A pid freed when its
// process exited is reused under load, and a delayed watcher kill aimed at the old pid would
// then stop an unrelated case's process group (the release gate met a 604 ms SIGKILL of an
// authoring case while the installer watchers ran). The product guards its noted groups by the
// leader's start time; the harness guards its raw kills by the parent, which every launched
// child carries until it is reparented.
export const ours = (pidExpr: string, parent: number = process.pid): string =>
  `[ -n "${pidExpr}" ] && [ "$(ps -o ppid= -p ${pidExpr} 2>/dev/null | tr -d ' ')" = "${parent}" ]`;
export const killGroupIfOurs = (pidExpr: string, parent: number = process.pid): string =>
  `${ours(pidExpr, parent)} && kill -s KILL -- "-${pidExpr}"`;
export const killIfOurs = (sigExpr: string, pidExpr: string, parent: number = process.pid): string =>
  `${ours(pidExpr, parent)} && kill -s "${sigExpr}" ${pidExpr}`;

export function treePids(dir: string): number[] {
  const file = join(dir, 'pids');
  return existsSync(file) ? readFileSync(file, 'utf8').split('\n').filter(Boolean).map(Number) : [];
}
