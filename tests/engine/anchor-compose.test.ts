import {
  accessSync,
  constants,
  cpSync,
  existsSync,
  lstatSync,
  mkdirSync,
  readdirSync,
  readlinkSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { isAbsolute, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ctx } from '../support/ctx';
import { layerBytes, synth } from '../support/laws';
import { sandbox } from '../support/sandbox';
import { stageCopy } from '../support/stage';
import { treeState } from '../support/tree';
import { run } from '../support/unit';

const WINDOWS = process.platform === 'win32';
const SUFFIX = WINDOWS ? '.exe' : '';
const ANCHOR = `.contexture/runtime${SUFFIX}`;
const ENTRIES = [
  '.contexture/storage/scripts/driver-resolver',
  '.contexture/storage/scripts/store-data',
  '.contexture/storage/scripts/store-clear',
  '.contexture/storage/scripts/store-move',
  '.contexture/storage/scripts/driver-behavior',
  '.contexture/storage/drivers/posix/driver',
  '.contexture/modules/unit/scripts/data',
].map((p) => `${p}${SUFFIX}`);
const PLACED = [ANCHOR, ...ENTRIES];
const ENTRY_TARGETS = [
  '../../runtime',
  '../../runtime',
  '../../runtime',
  '../../runtime',
  '../../runtime',
  '../../../runtime',
  '../../../runtime',
].map((t) => `${t}${SUFFIX}`);

interface Stat {
  lstat?: ReturnType<typeof lstatSync>;
  error?: unknown;
}

function probe(path: string): Stat {
  try {
    return { lstat: lstatSync(path) };
  } catch (error) {
    return { error };
  }
}

// the tests' independent reading of the readiness contract: an absolute link to, or a plain
// executable, anchor and seven executable files on unix; regular nonempty files on Windows
function anchorReady(sb: string): boolean {
  const anchor = join(sb, ANCHOR);
  const entries = ENTRIES.map((e) => join(sb, e));
  if (WINDOWS) {
    const nonempty = (p: string): boolean => {
      const s = probe(p);
      return s.lstat !== undefined && s.lstat.isFile() && s.lstat.size > 0;
    };
    return nonempty(anchor) && entries.every(nonempty);
  }
  const anchorStat = probe(anchor);
  if (anchorStat.lstat === undefined) return false;
  let anchorOk = false;
  if (anchorStat.lstat.isSymbolicLink()) {
    anchorOk = isAbsolute(readlinkSync(anchor)) && executableFile(anchor);
  } else if (anchorStat.lstat.isFile()) {
    anchorOk = executableFile(anchor);
  }
  if (!anchorOk) return false;
  return entries.every(executableFile);
}

function executableFile(path: string): boolean {
  try {
    accessSync(path, constants.X_OK);
    return statSync(path).isFile();
  } catch {
    return false;
  }
}

function runtimeState(sb: string): string {
  return PLACED.map((rel) => {
    const s = probe(join(sb, rel));
    if (s.lstat === undefined) return `${rel}: absent`;
    if (s.lstat.isSymbolicLink()) return `${rel}: link:${readlinkSync(join(sb, rel))}`;
    if (s.lstat.isDirectory()) return `${rel}: dir`;
    return `${rel}: file:${s.lstat.size}:${s.lstat.mtimeMs}`;
  }).join('\n');
}

// a tree snapshot that reads links without following them, so a broken runtime layout compares
function lstatTree(dir: string): string {
  if (!existsSync(dir)) return '';
  const lines: string[] = [];
  const walk = (at: string, rel: string): void => {
    for (const name of readdirSync(at).sort()) {
      const p = join(at, name);
      const r = rel === '' ? name : `${rel}/${name}`;
      const st = lstatSync(p);
      if (st.isSymbolicLink()) lines.push(`${r}: link:${readlinkSync(p)}`);
      else if (st.isDirectory()) {
        lines.push(`${r}/`);
        walk(p, r);
      } else lines.push(`${r}: file:${st.size}`);
    }
  };
  walk(dir, '');
  return lines.join('\n');
}

function clearAnchor(sb: string): void {
  rmSync(join(sb, ANCHOR), { recursive: true, force: true });
}

function clearAll(sb: string): void {
  for (const rel of PLACED) rmSync(join(sb, rel), { recursive: true, force: true });
}

describe.concurrent('ctx compose runtime anchor repair', () => {
  it('repairs all eight missing with their parent folders and then the record reads', async () => {
    const sb = stageCopy('posix', 'anchor-fresh');
    clearAll(sb);
    rmSync(join(sb, '.contexture/storage/scripts'), { recursive: true, force: true });
    rmSync(join(sb, '.contexture/storage/drivers/posix'), { recursive: true, force: true });
    rmSync(join(sb, '.contexture/modules/unit/scripts'), { recursive: true, force: true });
    expect(anchorReady(sb)).toBe(false);
    const r = await run(sb, ['compose']);
    expect([r.code, r.stderr]).toEqual([0, 'compose: composed AGENTS.generated.md\n']);
    expect(anchorReady(sb)).toBe(true);
    if (!WINDOWS) {
      const anchor = join(sb, ANCHOR);
      expect(lstatSync(anchor).isSymbolicLink()).toBe(true);
      expect(isAbsolute(readlinkSync(anchor))).toBe(true);
      ENTRIES.forEach((entry, i) => {
        expect(lstatSync(join(sb, entry)).isSymbolicLink()).toBe(true);
        expect(readlinkSync(join(sb, entry))).toBe(ENTRY_TARGETS[i]);
      });
    }
    const list = await ctx(sb, 'unit', 'list');
    expect([list.code, list.stderr]).toEqual([0, '']);
  });

  it('repairs a missing anchor only', async () => {
    const sb = stageCopy('posix', 'anchor-missing-anchor');
    expect((await run(sb, ['compose'])).code).toBe(0);
    expect(anchorReady(sb)).toBe(true);
    clearAnchor(sb);
    expect(anchorReady(sb)).toBe(false);
    const r = await run(sb, ['compose']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(anchorReady(sb)).toBe(true);
  });

  it('repairs a dangling anchor: a missing link target on unix, a zero-byte file on Windows', async () => {
    const sb = stageCopy('posix', 'anchor-dangling');
    expect((await run(sb, ['compose'])).code).toBe(0);
    clearAnchor(sb);
    if (WINDOWS) writeFileSync(join(sb, ANCHOR), '');
    else symlinkSync(join(sb, 'missing-ctx-binary'), join(sb, ANCHOR));
    expect(anchorReady(sb)).toBe(false);
    const r = await run(sb, ['compose']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(anchorReady(sb)).toBe(true);
  });

  it('repairs one missing entry to all seven plus the anchor', async () => {
    const sb = stageCopy('posix', 'anchor-missing-entry');
    expect((await run(sb, ['compose'])).code).toBe(0);
    rmSync(join(sb, ENTRIES[2]!), { force: true });
    expect(anchorReady(sb)).toBe(false);
    const r = await run(sb, ['compose']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(anchorReady(sb)).toBe(true);
  });

  it('leaves the tree unchanged under --check whether the layer is stale or current, writing no runtime', async () => {
    const stale = synth();
    const beforeStale = lstatTree(join(stale, '.contexture'));
    const checkStale = await run(stale, ['compose', '--check']);
    expect(checkStale.code).toBe(1);
    expect(checkStale.stderr).toContain('compose: stale: AGENTS.generated.md');
    expect(lstatTree(join(stale, '.contexture'))).toBe(beforeStale);
    expect(existsSync(join(stale, ANCHOR))).toBe(false);

    const current = synth();
    expect((await run(current, ['compose'])).code).toBe(0);
    clearAnchor(current);
    rmSync(join(current, ENTRIES[0]!), { force: true });
    expect(anchorReady(current)).toBe(false);
    const beforeCurrent = lstatTree(join(current, '.contexture'));
    const checkCurrent = await run(current, ['compose', '--check']);
    expect([checkCurrent.code, checkCurrent.stderr]).toEqual([0, '']);
    expect(lstatTree(join(current, '.contexture'))).toBe(beforeCurrent);
    expect(anchorReady(current)).toBe(false);
  });

  it('never repairs on help or usage refusals', async () => {
    for (const args of [['--help'], ['-h'], ['--bogus'], ['help'], ['--check', '--check']]) {
      const sb = synth();
      const before = treeState(join(sb, '.contexture'));
      const r = await run(sb, ['compose', ...args]);
      expect([args.join(' '), r.code], args.join(' ')).toEqual([args.join(' '), args[0] === '--help' || args[0] === '-h' ? 0 : 1]);
      expect(treeState(join(sb, '.contexture'))).toBe(before);
      expect(existsSync(join(sb, ANCHOR))).toBe(false);
    }
  });

  it('leaves a ready drawer unchanged on a second compose, silent and rc 0', async () => {
    const sb = stageCopy('posix', 'anchor-ready-again');
    expect((await run(sb, ['compose'])).code).toBe(0);
    expect(anchorReady(sb)).toBe(true);
    const runtime = runtimeState(sb);
    const layer = layerBytes(sb);
    const again = await run(sb, ['compose']);
    expect([again.code, again.stdout, again.stderr]).toEqual([0, '', '']);
    expect(runtimeState(sb)).toBe(runtime);
    expect(layerBytes(sb)).toEqual(layer);
  });

  it('leaves a format 0 drawer refused and its tree unchanged', async () => {
    const sb = stageCopy('posix', 'anchor-format0');
    writeFileSync(join(sb, '.contexture/config'), 'record.format: 0\n');
    const before = treeState(join(sb, '.contexture'));
    const r = await run(sb, ['compose']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('ERR_INVALID_TRANSITION');
    expect(treeState(join(sb, '.contexture'))).toBe(before);
    expect(existsSync(join(sb, ANCHOR))).toBe(false);
  });

  it('leaves a non-workspace folder refused and unchanged', async () => {
    const sb = sandbox('anchor-noworkspace');
    mkdirSync(join(sb, 'sub'), { recursive: true });
    writeFileSync(join(sb, 'sub/note.txt'), 'not a workspace\n');
    const before = treeState(join(sb, 'sub'));
    const r = await run(sb, ['compose']);
    expect(r.code).toBe(1);
    expect(r.stderr).not.toBe('');
    expect(treeState(join(sb, 'sub'))).toBe(before);
    // the exec harness itself stages its scratch under the working folder; the compose wrote no
    // runtime path or composed layer
    expect(readdirSync(join(sb, '.contexture'))).toEqual(['tmp']);
    expect(existsSync(join(sb, 'AGENTS.generated.md'))).toBe(false);
  });

  it('normalizes seven plain copies with no anchor, and leaves a complete plain runtime with an anchor alone', async () => {
    const sb = stageCopy('posix', 'anchor-plain-copies');
    expect(existsSync(join(sb, ANCHOR))).toBe(false);
    for (const entry of ENTRIES) {
      expect(probe(join(sb, entry)).lstat?.isFile()).toBe(true);
    }
    expect((await run(sb, ['compose'])).code).toBe(0);
    expect(anchorReady(sb)).toBe(true);
    if (!WINDOWS) expect(lstatSync(join(sb, ANCHOR)).isSymbolicLink()).toBe(true);

    const plain = stageCopy('posix', 'anchor-plain-runtime');
    cpSync(join(plain, ENTRIES[0]!), join(plain, ANCHOR));
    expect(anchorReady(plain)).toBe(true);
    const runtime = runtimeState(plain);
    expect(runtime).not.toContain(': link:');
    expect(runtime).toContain(`${ANCHOR}: file:`);
    expect((await run(plain, ['compose'])).code).toBe(0);
    expect(anchorReady(plain)).toBe(true);
    expect(runtimeState(plain)).toBe(runtime);
  });
});
