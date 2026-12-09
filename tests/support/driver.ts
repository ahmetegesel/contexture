import { join } from 'node:path';
import { exec, type Run } from './exec';
import { fileKey } from './keys';
import { placedName } from './native';
import type { Driver } from './stage';

export function driverPath(sb: string, driver: Driver): string {
  const path = driver === 'fixture'
    ? join(sb, '.contexture/extensions/storage/drivers/fixture/driver')
    : join(sb, '.contexture/storage/drivers/posix/driver');
  // the posix driver is a placed native entry: Windows names it driver.exe, and the resolver's
  // answers spell a path with forward slashes, whatever the host. The fixture driver is the
  // storage core's posix implementation built as the suite's Rust fixture binary; its part path
  // is the fixture package's own name, not a resolver-placed engine entry.
  return driver === 'fixture' ? path : fileKey(placedName(path));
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
