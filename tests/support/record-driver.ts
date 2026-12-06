import { existsSync, mkdirSync, readFileSync, utimesSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { driverPath } from './driver';
import { chmodPlant, pathPlant } from './plants';
import { fresh } from './snapshot';

const WINDOWS = process.platform === 'win32';
const SIX = ['list', 'get', 'put', 'delete', 'batch', 'scan'];
const PAST = new Date('2020-01-01T00:00:00Z');
const EXT = '.contexture/extensions/storage/drivers';

export interface Card {
  optional?: string[];
  contract?: string;
  store?: string[];
  mode?: string;
  modes?: string;
  extra?: string;
}

const extPath = (sb: string, name: string) => join(sb, EXT, name, 'driver');

// a wrapper card at the extension root under a name, no install record, serving the target; the
// resolver starts it through its shebang, so a shell driver is the facility under test
export function wrap(path: string, target: string, { optional = [], contract = '4', store = SIX, mode = 'exact', modes, extra = '' }: Card = {}): string {
  const list = modes ?? `[{"name":"${mode}","description":"the ${mode} rule"}]`;
  const card = `{"driver":"planted","version":"4.0.0","contract":"${contract}","store":[${store.map((s) => `"${s}"`).join(',')}],"search_modes":${list},"optional":[${optional.map((s) => `"${s}"`).join(',')}]${extra}}`;
  mkdirSync(join(path, '..'), { recursive: true });
  writeFileSync(path, `#!/bin/sh\nif [ "\${1:-}" = capability ]; then\n  echo '${card}'\n  exit 0\nfi\nexec "${target}" "$@"\n`, { mode: 0o755 });
  utimesSync(path, PAST, PAST);
  return path;
}

export function plant(sb: string, name: string, target: string, card: Card = {}): string {
  wrap(extPath(sb, name), target, card);
  return name;
}

// a driver at the extension root under a name that logs each function it serves (the card aside)
// and serves the posix driver's answers
export function recording(sb: string, name: string): () => string[] {
  const log = join(sb, `${name}.log`);
  const path = wrap(extPath(sb, name), driverPath(sb, 'posix'));
  const body = readFileSync(path, 'utf8').replace('exec "', `printf '%s\\n' "$1" >> '${log}'\nexec "`);
  writeFileSync(path, body, { mode: 0o755 });
  return () => (existsSync(log) ? readFileSync(log, 'utf8').split('\n').filter(Boolean) : []);
}

// the unwritable verdict folder: POSIX takes the mode away from the drawer; Windows cannot carry
// the mode, so a file stands where the folder goes and the same cache write fails
export function unwritableDrawer(onTestFinished: (fn: () => void) => void): [string, string] {
  const sb = fresh(FRESH);
  const w = plant(sb, 'ro', driverPath(sb, 'posix'));
  const dir = join(sb, '.contexture/tmp/driver-verdicts');
  if (WINDOWS) {
    mkdirSync(join(sb, '.contexture/tmp'), { recursive: true });
    writeFileSync(dir, 'blocked\n');
  } else {
    mkdirSync(dir, { recursive: true });
    chmodPlant(dir, 0o555, 0o755, onTestFinished);
  }
  return [sb, w];
}

let FRESH = '';

// the seed the resolver's unwritable case starts from; the case's own module seeds it once
export function setUnwritableSeed(seed: string): void {
  FRESH = seed;
}

// the batch-manifest plant: a shell shim of base64 that chmods the one-line manifest read only;
// the native posix driver keeps no manifest, so on Windows the plant is the empty environment
export function manifestPlant(): Record<string, string> {
  if (WINDOWS) return {};
  const BASE64 = ['/usr/bin/base64', '/bin/base64'].find((p) => existsSync(p));
  if (!BASE64) throw new Error('no base64 binary for the manifest plant');
  return pathPlant('base64', `for m in .contexture/tmp/store-batch.*/man; do\n  [ -f "$m" ] && [ "$(wc -l < "$m")" -eq 1 ] && chmod 400 "$m"\ndone\nexec "${BASE64}" "$@"`);
}
