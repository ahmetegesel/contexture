import { join } from 'node:path';
import { exec, type Run } from './exec';
import { FIXTURE_DRIVER_NAME } from './fixture';
import { fileKey } from './keys';
import { placedName } from './native';
import type { Driver } from './stage';

export function driverPath(sb: string, driver: Driver): string {
  const path = driver === 'fixture'
    ? join(sb, '.contexture/extensions/storage/drivers/fixture', FIXTURE_DRIVER_NAME)
    : join(sb, '.contexture/storage/drivers/posix/driver');
  // the posix driver is a placed native entry: Windows names it driver.exe, and the resolver's
  // answers spell a path with forward slashes, whatever the host. The fixture driver's part
  // carries the host suffix too: the resolver builds the part's driver through sys::placed, so
  // Windows looks for driver.exe. Its hooks stay extensionless, the exact hooks/<hook> path the
  // engine starts.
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
