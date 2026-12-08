import { join } from 'node:path';
import { put } from './tree';

// A local catalog extension staged under .contexture/catalog before ctx init. A feature
// extension with one module part; withCommand writes a shell script and its help, which only
// the POSIX case runs. The init menu and --extensions read this folder.
export function catalogExt(sb: string, name: string, extraManifest = '', withCommand = true): string {
  const root = join(sb, '.contexture/catalog', name);
  put(join(root, 'manifest'), `# summary: the ${name} test extension\n# version: 1.0.0\n# kind: feature\n# part: module modules/${name}\n${extraManifest}`);
  const module = withCommand
    ? `# summary: the ${name} test module\n# version: 1.0.0\n# command: hello scripts/hello\n# description:\n# A test module.\n`
    : `# summary: the ${name} test module\n# version: 1.0.0\n# description:\n# A test module.\n`;
  put(join(root, '.contexture/extensions/modules', name, 'module'), module);
  if (withCommand) {
    put(join(root, '.contexture/extensions/modules', name, 'help/hello'), 'summary: say hello\n');
    put(join(root, '.contexture/extensions/modules', name, 'scripts/hello'), '#!/bin/sh\necho hello\n', 0o755);
  }
  return root;
}
