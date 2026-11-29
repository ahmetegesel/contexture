import { join } from 'node:path';
import { exec, type Run } from './exec';
import type { Driver } from './stage';

export function driverPath(sb: string, driver: Driver): string {
  return driver === 'fixture'
    ? join(sb, '.contexture/extensions/storage/drivers/fixture/driver')
    : join(sb, '.contexture/storage/drivers/posix/driver');
}

export function driverOp(
  sb: string,
  driver: Driver,
  op: string,
  args: readonly string[] = [],
  input: string | Buffer = '',
  env: Record<string, string> = {},
  timeout?: number,
): Promise<Run> {
  return exec(driverPath(sb, driver), [op, ...args], { cwd: sb, input, env, timeout });
}
