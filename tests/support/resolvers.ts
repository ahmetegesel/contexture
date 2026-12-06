import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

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
