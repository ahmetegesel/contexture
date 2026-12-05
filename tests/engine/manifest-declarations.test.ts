import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { addFile, installPkg, newPkg, uninstall } from '../support/packages';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { run } from '../support/unit';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


function writeModule(sb: string, name: string, manifest: string, files: Record<string, [string, number]> = {}): string {
  const dir = join(sb, '.contexture/modules', name);
  put(join(dir, 'module'), manifest);
  for (const [rel, [text, mode]] of Object.entries(files)) put(join(dir, rel), text, mode);
  return dir;
}

describe('the manifest declaration lines outside the binary', () => {
  it('a migrated module answers its command, help, hook and filter; a header script beside it declares nothing', async () => {
    const sb = stage('posix', 'manifest-declarations');
    const dir = writeModule(
      sb,
      'declared',
      [
        '# summary: the declared fixture',
        '# command: say ./bin/say --module {module}',
        '# command: path echo',
        '# hook: load-pre ./hooks/z-first',
        '# hook: load-pre ./hooks/a-second',
        '# filter: mark ./bin/mark',
      ].join('\n'),
    );
    put(join(dir, 'help/say'), [
      'summary: say the words',
      'usage: ctx declared say <word>',
      'help: prints the word and the module folder',
      'help-from: code',
    ].join('\n'));
    put(join(sb, '.contexture/modules/declared/bin/say'), '#!/bin/sh\nif [ "${CTX_HELP:-}" = 1 ]; then printf "computed\\n"; exit 0; fi\nfor a in "$@"; do printf "%s\\n" "$a"; done\n', 0o755);
    put(join(sb, '.contexture/modules/declared/hooks/z-first'), '#!/bin/sh\nprintf Z >> marker\n', 0o755);
    put(join(sb, '.contexture/modules/declared/hooks/a-second'), '#!/bin/sh\nprintf A >> marker\n', 0o755);
    put(join(sb, '.contexture/modules/declared/filter-rules/mark'), 'match: ^zzz\nformat-only: layout\n');
    put(join(sb, '.contexture/modules/declared/bin/mark'), '#!/bin/sh\ncat >/dev/null\nprintf "MARK\\n"\n', 0o755);
    put(join(sb, '.contexture/modules/old/scripts/hi'), '#!/bin/sh\n# summary: say hi\n# usage: ctx old hi\necho old\n', 0o755);
    put(join(sb, '.contexture/modules/old/module'), '# summary: the old fixture\n');

    const help = await run(sb, ['help']);
    expect(help.code).toBe(0);
    expect(help.stdout).toContain('the declared fixture');
    expect(help.stdout).not.toContain('the old fixture');
    expect(help.stdout).toContain('declared');

    const say = await run(sb, ['declared', 'say', 'hello']);
    expect(say.code).toBe(0);
    expect(say.stdout).toContain('--module');
    expect(say.stdout).toContain(join(sb, '.contexture/modules/declared'));
    expect(say.stdout.endsWith('hello\n')).toBe(true);

    const bare = await run(sb, ['declared', 'path', 'hi']);
    expect(bare.code).toBe(0);
    expect(bare.stdout).toBe('hi\n');

    const detail = await run(sb, ['declared', 'help', 'say']);
    expect(detail.code).toBe(0);
    expect(detail.stdout).toContain('ctx declared say: say the words');
    expect(detail.stdout).toContain('prints the word and the module folder');
    expect(detail.stdout).toContain('computed\n');
    const flag = await run(sb, ['declared', 'say', '-h']);
    expect(flag.code).toBe(0);
    expect(flag.stdout).toBe(detail.stdout);

    const hooks = await run(sb, ['_hooks', 'load-pre']);
    expect(hooks.code).toBe(0);
    expect(readFileSync(join(sb, 'marker'), 'utf8')).toBe('ZA');

    const old = await run(sb, ['old', 'hi']);
    expect(old.code).toBe(1);
    expect(old.stderr).toContain('unknown command: old');
    expect(old.stdout).toBe('');

    const filtered = await run(sb, ['run'], { input: 'zzz aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n' });
    expect(filtered.code).toBe(0);
    expect(filtered.stdout).toBe('MARK\n');
    expect(readFileSync(join(dir, 'module'), 'utf8')).toContain('# command: say ./bin/say --module {module}');
  });

  it('a declared install and uninstall hook runs at the extension lifecycle', async () => {
    const sb = stage('posix', 'manifest-declarations-install');
    const pkg = newPkg(sb, 'declared-hooks');
    const dir = join(pkg, '.contexture/extensions/modules/declared-hooks');
    put(
      join(dir, 'module'),
      ['# summary: the declared hook module', '# hook: install ./bin/install', '# hook: uninstall ./bin/uninstall'].join('\n'),
    );
    put(join(dir, 'bin/install'), '#!/bin/sh\nprintf installed > "$CTX_ROOT/hook-install-marker"\n', 0o755);
    put(join(dir, 'bin/uninstall'), '#!/bin/sh\nprintf uninstalled > "$CTX_ROOT/hook-uninstall-marker"\n', 0o755);
    addFile(pkg, 'modules/declared-hooks/data', 'key: <id>');
    const install = await installPkg(sb, pkg);
    expect(install.code).toBe(0);
    expect(existsSync(join(sb, 'hook-install-marker'))).toBe(true);
    const remove = await uninstall(sb, 'declared-hooks', '--delete-data');
    expect(remove.code).toBe(0);
    expect(existsSync(join(sb, 'hook-uninstall-marker'))).toBe(true);
  });
});
