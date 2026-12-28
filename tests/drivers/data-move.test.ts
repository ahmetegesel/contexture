import { rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec } from '../support/exec';
import { holdMove, moveToken } from '../support/locks';
import { fixtureOnly } from '../support/posix';
import { FIXTURE_DRIVER_REASON, FIXTURE_SELECTED, stageFormatOne } from '../support/stage';
import { put } from '../support/tree';
import { run } from '../support/unit';

const { describe, it } = fixtureOnly(FIXTURE_SELECTED, FIXTURE_DRIVER_REASON);

// The storage move carries a module's own drawer: the doorway writes its keys under the
// configured driver, and a move of the record to another driver copies the declared namespace
// like any other, the same keys reading back through the doorway once the workspace is switched.

const DATA = 'root: .contexture/notes\nkey: <id>\n';

function notes(sb: string): Record<string, string> {
  put(join(sb, '.contexture/modules/notes/module'), '# summary: a module with a drawer of its own\n# data-format: 1\n');
  put(join(sb, '.contexture/modules/notes/data'), DATA);
  return { CTX_MODULE: 'notes', CTX_MODULE_DIR: join(sb, '.contexture/modules/notes') };
}

describe('the storage move over a module drawer the doorway wrote', { concurrent: false }, () => {
  it('copies the drawer from the fixture driver to posix, and the doorway reads the same keys under the new driver', async () => {
    const sb = stageFormatOne('fixture', 'data-move');
    const tag = notes(sb);
    const write = (key: string, value: string) =>
      exec(join(sb, '.contexture/storage/scripts/driver-resolver'), ['record.put', 'notes', key], {
        cwd: sb,
        input: value,
        env: { CTX_ROOT: sb },
      });
    expect((await write('k1', 'first note\n')).code).toBe(0);
    expect((await write('k2', 'second note\n')).code).toBe(0);
    expect(await run(sb, ['_data', 'root'], { env: { ...tag, CTX_HOOK_POINT: 'install' } })).toMatchObject({ code: 0, stdout: '{"namespace":"notes","root":".contexture/fixture/.contexture/notes"}\n' });

    // the copy runs as the installer runs it: under the move's freeze with the holder's token
    const release = holdMove(sb, 'posix', 'live', 'fixture');
    const copied = await exec(join(sb, '.contexture/storage/scripts/store-move'), ['copy', 'fixture', 'posix'], {
      cwd: sb,
      env: { CTX_ROOT: sb, ...moveToken() },
      timeout: 300_000,
    });
    release();
    expect([copied.code, copied.stderr]).toEqual([0, '']);

    writeFileSync(join(sb, '.contexture/config'), '');
    expect(await run(sb, ['_data', 'root'], { env: tag })).toMatchObject({ code: 0, stdout: '{"namespace":"notes","root":".contexture/notes"}\n' });
    expect(await run(sb, ['_data', 'get', 'k1'], { env: tag })).toMatchObject({ code: 0, stdout: 'first note\n' });
    expect(await run(sb, ['_data', 'get', 'k2'], { env: tag })).toMatchObject({ code: 0, stdout: 'second note\n' });
    expect((await run(sb, ['_data', 'list'], { env: tag })).stdout).toBe('{"namespace":"notes","keys":["k1","k2"]}\n');
    rmSync(join(sb, '.contexture/fixture'), { recursive: true, force: true });
  }, 600_000);
});
