import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { ctx } from '../support/ctx';
import { addModule, extPath, installPkg, newPkg, recordText, uninstall } from '../support/packages';
import { posixOnly } from '../support/posix';
import { stage } from '../support/stage';
import { put } from '../support/tree';

const { describe, it } = posixOnly('modes');

describe.concurrent('extension-install: kept data carries its data format', () => {
  it('[the-engine-r22] a kept origin records the data format the install record held, and a reinstall restores it so ctx migrate runs the upgrade hook', async () => {
    const sb = stage('posix', 'pkg-kept-format');
    const pa = newPkg(sb, 'pkga');
    addModule(pa, 'alpha', true);
    const mod = join(pa, '.contexture/extensions/modules/alpha');
    const modulePath = join(mod, 'module');
    put(
      modulePath,
      '# summary: the alpha fixture module\n# command: hello scripts/hello\n# data-format: 1\n# description:\n# A fixture module for the extension overlay suite.\n',
    );
    expect((await installPkg(sb, pa)).code).toBe(0);
    expect(recordText(sb, 'pkga')).toContain('data-format alpha 1');
    put(join(sb, 'alpha/a/b'), 'kept value\n');
    const kept = await uninstall(sb, 'pkga', '--keep-data');
    expect(kept.code, kept.stderr).toBe(0);
    expect(readFileSync(extPath(sb, '.state/retained/alpha/origin'), 'utf8')).toBe(
      'package pkga\nversion 1.0.0\nmodule alpha alpha\ndata-format alpha 1\n',
    );
    expect(existsSync(join(sb, '.contexture/extensions/modules/alpha'))).toBe(false);
    put(
      modulePath,
      '# summary: the alpha fixture module\n# command: hello scripts/hello\n# data-format: 2\n# hook: upgrade scripts/upgrade\n# description:\n# A fixture module for the extension overlay suite.\n',
    );
    put(join(mod, 'scripts/upgrade'), '#!/bin/sh\nexit 0\n', 0o755);
    const back = await installPkg(sb, pa, '1.1.0');
    expect(back.code, back.stdout + back.stderr).toBe(0);
    expect(back.stdout).toContain('took back the kept data of alpha');
    expect(recordText(sb, 'pkga')).toContain('data-format alpha 1');
    expect(existsSync(extPath(sb, '.state/retained/alpha'))).toBe(false);
    const dry = await ctx(sb, 'migrate', '--dry-run');
    expect(dry.code, dry.stderr).toBe(0);
    expect(dry.stdout).toContain('alpha: data format 1 -> 2');
    const migrated = await ctx(sb, 'migrate');
    expect(migrated.code, migrated.stderr).toBe(0);
    expect(migrated.stdout).toContain('extension-data-format: alpha upgraded to 2');
    expect(recordText(sb, 'pkga')).toContain('data-format alpha 2');
  });
});
