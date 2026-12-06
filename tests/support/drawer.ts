import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileKey } from './keys';
import { ROOT } from './root';

export const UNIT_DATA = join(ROOT, 'base/.contexture/modules/unit/data');

function field(dataFile: string, name: string): string {
  const line = readFileSync(dataFile, 'utf8')
    .split('\n')
    .map((l) => l.replace(/\r$/, ''))
    .find((l) => new RegExp(`^[ \\t]*${name}[ \\t]*:`).test(l));
  return line?.slice(line.indexOf(':') + 1).trim() ?? '';
}

export function declaredRoot(dataFile: string): string {
  return field(dataFile, 'root') || field(dataFile, 'namespace');
}

export function declaredRoots(dataFile: string): string[] {
  const fallback = field(dataFile, 'fallback_root');
  return [declaredRoot(dataFile), ...(fallback ? [fallback] : [])];
}

export function parseRecordRoot(dataFile: string = UNIT_DATA): string {
  const root = field(dataFile, 'root');
  if (root === '') throw new Error(`the unit data file declares no record root: ${dataFile}`);
  return root;
}

export const RECORD_ROOT = parseRecordRoot();

export function parseFallbackRoot(dataFile: string = UNIT_DATA): string {
  const root = field(dataFile, 'fallback_root');
  if (root === '') throw new Error(`the unit data file declares no fallback root: ${dataFile}`);
  return root;
}

export const FALLBACK_ROOT = parseFallbackRoot();

// the fixture driver's default place, holding every namespace's root under that driver
export const FIXTURE_PLACE = '.contexture/fixture';

// placed: a declared root as the named driver keeps it, below the fixture's place or as declared
export const placed = (driver: string, root: string): string => (driver === 'fixture' ? join(FIXTURE_PLACE, root) : root);

// the leftovers nudge's day mark in the drawer's scratch (the unit verb library's stamp)
export const LEFTOVERS_STAMP = '.contexture/tmp/unit-leftovers.stamp';

export const unitLock = (unit: string): string => join('unit', `${unit}.lock`);

export const namespaceLock = (namespace: string): string => `store-${namespace}.lock`;

export const libraryLock = (namespace: string): string => join('lib', `${namespace}.lock`);

export const configLock = (): string => 'config.lock';

// the doorway's conditional write lock, its own family per namespace (apart from the driver's)
export const dataLock = (namespace: string): string => join('data', `${namespace}.lock`);

export const moveMarker = (): string => 'storage-moving';

export function lockPath(sb: string, lock: string): string {
  return join(sb, '.contexture', 'tmp', 'locks', lock);
}

const escRe = (text: string): string => text.replace(/[.*+?^${}()|[\]\\/]/g, '\\$&');
// the lock path is built with join(), so Windows hands it backslashes; the pattern reads the
// record spelling, and an empty lock segment would leave an empty alternative matching every line
const LOCK_SEGMENTS = fileKey(lockPath('/', unitLock('u'))).split('/').filter(Boolean);
const NAMESPACE_LOCK = namespaceLock('\0').split('\0').map(escRe).join('[^ ]*');

export const RECORD_LEAK = new RegExp(
  [RECORD_ROOT, FALLBACK_ROOT, LOCK_SEGMENTS.slice(1, 3).join('/'), LOCK_SEGMENTS.slice(2, 4).join('/')]
    .map(escRe)
    .concat([NAMESPACE_LOCK, 'lanes\\/[^ ]*\\/(recipe|journal|report)', '(state|backlog|journal|knowledge|recipe|report)\\.md', 'sessions? (folder|drawer|directory)', '\\.contexture\\/(extensions\\/)?modules\\b', '\\.contexture\\/config\\b', '\\.contexture\\/storage\\.conf\\b', 'config\\.lock', escRe(moveMarker())])
    .join('|'),
);

export const unquoted = (line: string): string => line.replace(/["'`\\]/g, '');

export const leaks = (line: string): boolean => RECORD_LEAK.test(unquoted(line));
