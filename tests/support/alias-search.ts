import { join } from 'node:path';
import { newPkg, writeManifest } from './packages';
import { put } from './tree';

// memoPkg: an extension carrying a module named memo whose search verb answers one row naming
// the module by its installed folder, so an aliased install answers under its alias. The script
// is planted executable; the mode is the fixture's, not a case's, so the shared support file
// keeps the moved search case out of the POSIX-only census.
export function memoPkg(sb: string, name: string): string {
  const p = newPkg(sb, name);
  const dir = join(p, '.contexture/extensions/modules/memo');
  put(join(dir, 'module'), `# summary: the memo search fixture of ${name}\n# version: 1.0.0\n# command: search scripts/search\n`);
  put(join(dir, 'scripts/search'), [
    '#!/bin/sh',
    'm=${CTX_MODULE_DIR##*/}',
    `printf '{"query":"needle","mode":"exact","total":1,"rows":[{"module":"%s","container":"%s/c","type":"memo","id":"one","address":"%s#c/one","snippet":"a needle","read":"ctx %s get c/one"}]}\\n' "$m" "$m" "$m" "$m"`,
    '',
  ].join('\n'), 0o755);
  writeManifest(p);
  return p;
}
