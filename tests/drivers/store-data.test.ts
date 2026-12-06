import { chmodSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { DOCS_SHAPED, dataFile, moduleDir } from '../support/data-file';
import { RECORD_ROOT } from '../support/drawer';
import { exec } from '../support/exec';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const STORE_DATA = join(ROOT, 'base/.contexture/storage/scripts/store-data');

function workspace(): string {
  const sb = sandbox('store-data');
  mkdirSync(join(sb, '.contexture/modules'), { recursive: true });
  dataFile(sb, 'extensions', 'docs', DOCS_SHAPED);
  return sb;
}

const storeData = (sb: string, ns: string) => exec(STORE_DATA, [ns], { cwd: sb, env: { CTX_STORE_WORKSPACE: sb } });
const listing = (sb: string, ...extra: string[]) => exec(STORE_DATA, ['--list', ...extra], { cwd: sb, env: { CTX_STORE_WORKSPACE: sb } });

async function answerLines(sb: string, ns: string): Promise<string[]> {
  const r = await storeData(sb, ns);
  expect(r.stderr).toBe('');
  expect(r.code).toBe(0);
  return r.stdout.split('\n').slice(0, -1);
}

async function refusal(sb: string, ns: string, rc: number, reason: string): Promise<void> {
  const r = await storeData(sb, ns);
  expect(r.stdout).toBe('');
  expect(r.stderr).toBe(`store-data: ${reason}\n`);
  expect(r.code).toBe(rc);
}

const probe = (fields: string) => `root: probe-root\nsuffix: .txt\nkey: <a>/<b>\n${fields}`;

describe.concurrent('store-data, the data file reader', () => {





  const record = (sb: string, pkg: string, lines: string) => {
    mkdirSync(join(sb, '.contexture/extensions/.state'), { recursive: true });
    writeFileSync(join(sb, '.contexture/extensions/.state', `${pkg}.files`), `package ${pkg}\nversion 1.0.0\nkind feature\n${lines}`);
  };
  const ROOTED = 'root: docs\nfallback_root: old-docs\nsuffix: .md\nkey: <repo>/<slug>\n';



  it('[modules-r10, the-engine-r-cj0ey] an install record area or record that exists but cannot be read refuses an extension module rc 2 naming no path, the listing leaving it out with one line and exiting 1, while a workspace module still answers', async () => {
    const sb = workspace();
    dataFile(sb, 'modules', 'wsmod', 'key: <a>\n');
    record(sb, 'docs-pro', 'module docs docs\n');
    const state = join(sb, '.contexture/extensions/.state');
    const line = "store-data: the install record area cannot be read, so the storage root of namespace 'docs' is unknown\n";
    chmodSync(state, 0o000);
    try {
      expect(await storeData(sb, 'docs')).toMatchObject({ code: 2, stdout: '', stderr: line });
      expect((await answerLines(sb, 'wsmod')).slice(0, 2)).toEqual(['wsmod', 'wsmod']);
      const list = await listing(sb);
      expect([list.code, list.stdout, list.stderr]).toEqual([1, 'wsmod\twsmod\n', `store-data: namespace 'docs': ${line.slice('store-data: '.length)}`]);
    } finally {
      chmodSync(state, 0o755);
    }
    chmodSync(join(state, 'docs-pro.files'), 0o000);
    try {
      expect(await storeData(sb, 'docs')).toMatchObject({ code: 2, stdout: '', stderr: line });
    } finally {
      chmodSync(join(state, 'docs-pro.files'), 0o644);
    }
  });










  const legacy = (fallback: string, root = 'new-root') => `root: ${root}\nfallback_root: ${fallback}\nsuffix: .md\nkey: <u>/<path...>\nsearch: documents\ndocument: <u>/state state session -\n`;
  const withFallback = (sb: string, ns: string) => exec(STORE_DATA, [ns, '--with-fallback'], { cwd: sb, env: { CTX_STORE_WORKSPACE: sb } });









  const STATUS = 'status: optional line one-of OPEN|PICKED|DROPPED default OPEN';
  const FIELDED = [
    'root: idea-root', 'key: <id>', 'search: documents', 'document: <id> body idea -',
    `field: ${STATUS}`, 'field:   what: required block', '# a comment between field lines', 'field: dumped: optional line default today', '',
  ].join('\n');
  const UNFIELDED = FIELDED.split('\n').filter((l) => !l.startsWith('field:')).join('\n');
  const asked = (sb: string, ns: string, ...flags: string[]) => exec(STORE_DATA, [ns, ...flags], { cwd: sb, env: { CTX_STORE_WORKSPACE: sb } });
  const okLines = async (sb: string, ns: string, ...flags: string[]) => {
    const r = await asked(sb, ns, ...flags);
    expect([r.code, r.stderr]).toEqual([0, '']);
    return r.stdout;
  };



  const UNSEARCHED = ['key: <unit>/<path...>', 'suffix: .md', 'search: documents', 'document: <unit>/journal journal entry @entry', 'unsearched: <unit>/state', 'unsearched:   <unit>/lanes/<lane>/notes', 'field: what: optional line', ''].join('\n');
  const UNLISTED = UNSEARCHED.split('\n').filter((l) => !l.startsWith('unsearched:')).join('\n');






  const RESERVED = 'json, limit, type, mode, container, id, ref, unset, stdin, any name starting with add-, any name starting with remove-';


});
