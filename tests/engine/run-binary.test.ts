import { readdirSync } from 'node:fs';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';
import { beforeAll, expect } from 'vitest';
import { filterFile, writeModule } from '../support/modules';
import { chmodPlant, ROOT_USER } from '../support/plants';
import { sandbox } from '../support/sandbox';
import { stage } from '../support/stage';
import { firstByteDifference, put } from '../support/tree';
import { run } from '../support/unit';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


function ustar(entries: readonly (readonly [string, Buffer])[]): Buffer {
  const blocks: Buffer[] = [];
  for (const [name, body] of entries) {
    const header = Buffer.alloc(512);
    header.write(name, 0, 'ascii');
    header.write('0000644\0', 100, 'ascii');
    header.write('0000000\0', 108, 'ascii');
    header.write('0000000\0', 116, 'ascii');
    header.write(`${body.length.toString(8).padStart(11, '0')}\0`, 124, 'ascii');
    header.write('00000000000\0', 136, 'ascii');
    header.fill(' ', 148, 156);
    header.write('0', 156, 'ascii');
    header.write('ustar\0', 257, 'ascii');
    header.write('00', 263, 'ascii');
    const sum = header.reduce((total, byte) => total + byte, 0);
    header.write(`${sum.toString(8).padStart(6, '0')}\0 `, 148, 'ascii');
    blocks.push(header, body, Buffer.alloc((512 - (body.length % 512)) % 512));
  }
  return Buffer.concat([...blocks, Buffer.alloc(1024)]);
}

const TAR = ustar([
  ['notes.txt', Buffer.from('one\ntwo\n')],
  ['raw.bin', Buffer.from([0x1b, 0x5b, 0x31, 0x6d, 0xff, 0xfe, 0x00, 0x0a])],
]);
const TGZ = gzipSync(TAR);
const TEXT = {
  'no-final-lf': Buffer.from('abc'),
  'multi-lf': Buffer.from('a\n\n\n'),
  'lf-only': Buffer.from('\n\n\n'),
  'nul-in-window': Buffer.from('x\0y\n'),
} as const;
const ESC_RED = Buffer.from('\x1b[31mred\x1b[0m\n');
const ESC_INVALID = Buffer.from([0x1b, 0x5b, 0x31, 0x6d, 0x58, 0xff, 0x0a]);
const BINARY_LINE = '[ctx: binary stream passed through unchanged]\n';

describe.concurrent('the run binary passthrough', () => {
  let sb: string;
  beforeAll(() => {
    sb = stage('posix', 'run-binary');
    for (const [name, bytes] of Object.entries({ tar: TAR, tgz: TGZ, ...TEXT, 'esc-red': ESC_RED, 'esc-invalid': ESC_INVALID })) put(join(sb, 'fx', name), bytes);
    writeModule(sb, 'modules', 'merging', {
      manifest: '# summary: the merged stream fixture filter\n',
      filters: [filterFile('merge', { stream: 'merged' }, '{ print }')],
    });
  });
  const both = (name: string, bytes: Buffer, flags: readonly string[] = [], env?: Record<string, string>) =>
    Promise.all([run(sb, ['run', ...flags, 'cat', `fx/${name}`], { env }), run(sb, ['run', ...flags], { input: bytes, env })]);
  it.skipIf(ROOT_USER)('[the-engine-r14] with no writable scratch the piped form warns and passes stdin through uncompacted, byte for byte, rc 0 (skipped as root, where the plant cannot take)', async ({ onTestFinished }) => {
    const own = stage('posix', 'run-binary-noscratch');
    const alt = sandbox('run-binary-noscratch-tmpdir');
    chmodPlant(join(own, '.contexture/tmp'), 0o555, 0o755, onTestFinished);
    chmodPlant(alt, 0o555, 0o755, onTestFinished);
    const repeated = Buffer.from('same line\n'.repeat(50));
    const r = await run(own, ['run'], { input: repeated, env: { TMPDIR: alt } });
    expect(r.code).toBe(0);
    expect(firstByteDifference(r.bytes, repeated)).toBe(-1);
    expect(r.stderr).toContain(`ctx run: cannot create a capture file in ${alt}\n`);
  });
});
