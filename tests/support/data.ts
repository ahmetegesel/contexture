import { join } from 'node:path';
import { exec, type Run } from './exec';

export function data(sb: string, fn: string, args: readonly string[] = [], payload: string | Buffer = '', env: Record<string, string> = {}, timeout?: number): Promise<Run> {
  return exec(join(sb, '.contexture/modules/unit/scripts/data'), [fn, ...args], {
    cwd: sb,
    input: payload,
    env: { CTX_STORE_ROOT: sb, ...env },
    ...(timeout === undefined ? {} : { timeout }),
  });
}
