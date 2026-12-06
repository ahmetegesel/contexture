import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { LEFTOVERS_STAMP, RECORD_ROOT } from './drawer';

// a resolver that logs the function of every call it serves and, when asked, answers the
// sweep of one unit with a refusal carrying a count of items swept before it, doing nothing
export function sweepResolver(sb: string, refuseUnit = ''): { env: Record<string, string>; calls: () => string[] } {
  const log = join(sb, 'resolver-calls');
  const path = join(sb, 'logging-resolver');
  writeFileSync(path, [
    '#!/bin/sh',
    'printf \'%s\\n\' "$1" >> "$CALL_LOG"',
    'if [ "$1" = storage.sweep ] && [ -n "$REFUSE_UNIT" ]; then',
    '  for a in "$@"; do',
    '    if [ "$a" = "--prefix=$REFUSE_UNIT/" ]; then printf \'storage.sweep: error: the sweep could not move one of the stray files (3 items swept before it) (ERR_STORAGE_WRITE)\\n\' >&2; exit 2; fi',
    '  done',
    'fi',
    'exec "$REAL_RESOLVER" "$@"',
    '',
  ].join('\n'), { mode: 0o755 });
  writeFileSync(log, '');
  return {
    env: { CTX_STORE_RESOLVER: path, CALL_LOG: log, REFUSE_UNIT: refuseUnit, REAL_RESOLVER: join(sb, '.contexture/storage/scripts/driver-resolver') },
    calls: () => {
      const seen = readFileSync(log, 'utf8').split('\n').filter(Boolean);
      writeFileSync(log, '');
      return seen;
    },
  };
}

// a resolver that logs the function of every call it serves (and, on a sweep call, the day's
// mark as the sweep finds it), and refuses the probe when asked to
export function countingResolver(sb: string, refuseProbe = false): { env: Record<string, string>; calls: () => string[]; seenMarks: () => string } {
  const log = join(sb, 'resolver-calls');
  const marks = join(sb, 'marks-at-sweep');
  const path = join(sb, 'counting-resolver');
  writeFileSync(path, [
    '#!/bin/sh',
    'printf \'%s\\n\' "$1" >> "$COUNT_LOG"',
    'if [ "$1" = storage.sweep ]; then cat "$STAMP" >> "$MARKS" 2>/dev/null || printf \'none\\n\' >> "$MARKS"; fi',
    'if [ "$1" = storage.leftovers ] && [ "$REFUSE_PROBE" = 1 ]; then printf \'storage.leftovers: error: the probe refused for the test (ERR_STORAGE_READ)\\n\' >&2; exit 2; fi',
    'exec "$REAL_RESOLVER" "$@"',
    '',
  ].join('\n'), { mode: 0o755 });
  writeFileSync(log, '');
  writeFileSync(marks, '');
  return {
    env: { CTX_STORE_RESOLVER: path, COUNT_LOG: log, MARKS: marks, STAMP: join(sb, LEFTOVERS_STAMP), REFUSE_PROBE: refuseProbe ? '1' : '0', REAL_RESOLVER: join(sb, '.contexture/storage/scripts/driver-resolver') },
    calls: () => {
      const seen = readFileSync(log, 'utf8').split('\n').filter(Boolean);
      writeFileSync(log, '');
      return seen;
    },
    seenMarks: () => {
      const seen = readFileSync(marks, 'utf8');
      writeFileSync(marks, '');
      return seen;
    },
  };
}

export type WrapMode = 'silent' | 'foreign' | 'before';

export function wrapResolver(sb: string, call: string, mode: WrapMode): Record<string, string> {
  const path = join(sb, 'wrapper-resolver');
  writeFileSync(path, [
    '#!/bin/sh',
    'if [ "$1" = "$WRAP_CALL" ]; then',
    '  case "$WRAP_MODE" in',
    '    silent) exit 2 ;;',
    `    foreign) printf 'probe: a foreign line naming %s\\n' "$WRAP_NAMED" >&2; exit 2 ;;`,
    `    before) printf 'probe: a foreign line naming %s\\n' "$WRAP_NAMED" >&2 ;;`,
    '  esac',
    'fi',
    'exec "$REAL_RESOLVER" "$@"',
    '',
  ].join('\n'), { mode: 0o755 });
  return { CTX_STORE_RESOLVER: path, REAL_RESOLVER: join(sb, '.contexture/storage/scripts/driver-resolver'), WRAP_CALL: call, WRAP_MODE: mode, WRAP_NAMED: join(sb, RECORD_ROOT) };
}

// a resolver that refuses the named call with its own line and code, as the storage layer does
export function saidResolver(sb: string, call: string, line: string): Record<string, string> {
  const path = join(sb, 'said-resolver');
  writeFileSync(path, [
    '#!/bin/sh',
    'if [ "$1" = "$WRAP_CALL" ]; then',
    `  printf '%s\\n' "$WRAP_LINE" >&2; exit 2`,
    'fi',
    'exec "$REAL_RESOLVER" "$@"',
    '',
  ].join('\n'), { mode: 0o755 });
  return { CTX_STORE_RESOLVER: path, REAL_RESOLVER: join(sb, '.contexture/storage/scripts/driver-resolver'), WRAP_CALL: call, WRAP_LINE: line };
}
