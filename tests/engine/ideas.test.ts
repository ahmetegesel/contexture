import { spawnSync } from 'node:child_process';
import { copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { declaredRoot, lockPath, namespaceLock, placed } from '../support/drawer';
import type { Run } from '../support/exec';
import { holdLock, holdMove } from '../support/locks';
import { ROOT } from '../support/root';
import { fresh, seed } from '../support/snapshot';
import { must, run, unit, waitFor } from '../support/unit';


const LIVE = join(ROOT, '.contexture/modules/ideas');
// the suite setup built the crate; the manifest names the binary at bin/ideas on every host,
// the extensionless path the engine resolves exactly
const CRATE_BIN = join(LIVE, `rust/target/release/ideas${process.platform === 'win32' ? '.exe' : ''}`);
const VERBS = ['add', 'drop', 'get', 'list', 'pick', 'search', 'set'];

// copy the live module into a sandbox without its crate or build tree (the 11 MB target), then
// place the built binary at the manifest's name: the module's code is not the fixture under test
function copyModule(sb: string): void {
  cpSync(LIVE, join(sb, '.contexture/modules/ideas'), {
    recursive: true,
    filter: (src) => !/[\\/](rust|bin)([\\/]|$)/.test(src),
  });
  const dir = join(sb, '.contexture/modules/ideas/bin');
  mkdirSync(dir, { recursive: true });
  copyFileSync(CRATE_BIN, join(dir, 'ideas'));
}
// the idea declaration record planted through the test support: the migrated `_decl/idea` bytes,
// no moves and dumped never dropped so the shared write plan leaves set free and pick and drop
// keep their own rules
const IDEA_DECLARATION = [
  'module: "ideas"',
  'parent: ""',
  'name: "idea"',
  'description: "one idea in the dump, kept until a unit picks it up or the human drops it"',
  'minting: "given"',
  'fields: "what: required block"',
  'fields: "why: optional block"',
  'fields: "status: optional line one-of OPEN|PICKED|DROPPED default OPEN"',
  'fields: "dumped: optional line default today"',
  'fields: "picked_by: optional line"',
  'fields: "reason: optional line"',
  'fields: "note: optional block"',
  'remove: "never"',
  '_born: "2026-12-20T08:00:00.000000Z"',
  '_changed: "2026-12-20T08:00:00.000000Z"',
  '_change: "not_said"',
  '_version: "1"',
  '',
].join('\n');
const INV = 'ERR_INVALID_ARGUMENT';
const SV = 'ERR_SCHEMA_VIOLATION';
const EXISTS = 'ERR_ENTITY_EXISTS';
const MISSING = 'ERR_ENTITY_NOT_FOUND';
const MOVE = 'ERR_INVALID_TRANSITION';
const FIELDS = ['what', 'why', 'status', 'dumped', 'picked_by', 'reason', 'note'];
const SET_USAGE = 'set <id> [--<field>=<line>]... [--stdin=<field>] [--unset=<field>]... [--add-ref=<full address>]... [--remove-ref=<address>]...';
const SET_UNKNOWN = (a: string): string =>
  `unknown flag '${a}' (set takes --<field>=<line>, --stdin=<field>, and --unset=<field> for the fields what, why, status, dumped, picked_by, reason, and note, then --unset=ref, --add-ref=<full address>, and --remove-ref=<address>)`;

const today = (): string => spawnSync('date', ['+%Y-%m-%d'], { encoding: 'utf8' }).stdout.trim();
const ideas = (sb: string, args: readonly string[], input: string | Buffer = '', env?: Record<string, string>): Promise<Run> => run(sb, ['ideas', ...args], { input, env });
const dataRoot = (sb: string, driver = 'posix'): string => join(sb, placed(driver, existsSync(join(LIVE, 'data')) ? declaredRoot(join(LIVE, 'data')) : '.contexture/ideas'));

// the four mechanical fields the shared logic fills are stored and hidden from every printed view
const MECHANICAL_LINES = /^_(?:born|changed|change|version): .*\n/gm;
const stripMechanical = (text: string): string => text.replace(MECHANICAL_LINES, '');

function state(sb: string, driver = 'posix'): string {
  const root = dataRoot(sb, driver);
  if (!existsSync(root)) return '';
  return readdirSync(root, { withFileTypes: true })
    .filter((e) => e.isFile())
    .map((e) => e.name)
    .sort()
    .map((f) => `${f}=${stripMechanical(readFileSync(join(root, f), 'utf8'))}`)
    .join('\n');
}

function plant(sb: string, id: string, record: string): void {
  const dest = join(dataRoot(sb), id);
  mkdirSync(dirname(dest), { recursive: true });
  writeFileSync(dest, record);
}

function plantDeclaration(sb: string): void {
  plant(sb, '_decl/idea', IDEA_DECLARATION);
}

function stored(sb: string, id: string): string {
  return stripMechanical(readFileSync(join(dataRoot(sb), id), 'utf8'));
}

function refused(r: Run, verb: string, code: string, message: string): void {
  expect([r.code, r.stdout, r.stderr]).toEqual([1, '', `ideas ${verb}: error: ${message} (${code})\n`]);
}

async function tableVerbs(sb: string): Promise<string[]> {
  const r = await ideas(sb, []);
  expect(r.code).toBe(0);
  const body = r.stdout.split('\nverbs:\n')[1] ?? '';
  return body
    .split('\n')
    .map((l) => /^ {2}([a-z][a-z0-9_-]*) /.exec(l)?.[1])
    .filter((v): v is string => v !== undefined);
}

const DELETING = /^(delete|del|remove|rm|purge|prune|clear|destroy|erase)$/;

describe.skipIf(!existsSync(LIVE))('the ideas workspace module (needs its tracked folder .contexture/modules/ideas)', { concurrent: true }, () => {
  let sandbox: () => string;
  beforeAll(async () => {
    const snap = await seed(
      async (sb) => {
        copyModule(sb);
        plantDeclaration(sb);
        await must(unit(sb, 'bootstrap', 'demo', 'the demo objective'));
        await must(unit(sb, 'task', 'add', 'demo', 't1', '--objective=a task to point at'));
      },
      'posix',
      'ideas',
    );
    sandbox = () => fresh(snap);
  });

  it('the binary sits at the manifest\'s installed name on every host, so an .exe-only placement resolves nothing', async () => {
    // the suite setup places the Windows build under the extensionless installed name too: a
    // module-relative program is resolved by its exact path, never by a host suffix
    expect(existsSync(join(LIVE, 'bin/ideas')), 'the suite setup placed bin/ideas').toBe(true);
    const sb = sandbox();
    expect((await ideas(sb, ['list'])).code).toBe(0);
    renameSync(join(sb, '.contexture/modules/ideas/bin/ideas'), join(sb, '.contexture/modules/ideas/bin/ideas.exe'));
    const r = await ideas(sb, ['list']);
    expect(r.code, r.stderr).not.toBe(0);
  });

  it('[modules-r3] the verb table is add, drop, get, list, pick, search, and set, no verb deletes, and the one program carries them all', async () => {
    const sb = sandbox();
    expect((await run(sb, ['help'])).stdout).toMatch(/^ {2}ideas {2,}the idea dump/m);
    const verbs = await tableVerbs(sb);
    expect(verbs).toEqual(VERBS);
    expect(verbs.filter((v) => DELETING.test(v))).toEqual([]);
    // the shell scripts retire: the manifest names one module-relative program, the verb first,
    // and the module holds no scripts folder; the program is not a second, listable verb
    expect(existsSync(join(sb, '.contexture/modules/ideas/scripts'))).toBe(false);
    const manifest = join(sb, '.contexture/modules/ideas/module');
    const text = readFileSync(manifest, 'utf8');
    expect(text.split('\n').filter((l) => l.startsWith('# command: '))).toEqual(VERBS.map((v) => `# command: ${v} bin/ideas ${v}`));
    const unknown = await ideas(sb, ['delete', 'x']);
    expect(unknown.code).toBe(1);
    expect((await ideas(sb, ['add', '--help'])).stdout).toContain('ctx ideas add <id> --what=<line>|--stdin=what');
    expect((await ideas(sb, ['set', '--help'])).stdout).toContain(`ctx ideas ${SET_USAGE}`);
    const header = await tableVerbs(sb);
    expect(header.filter((v) => DELETING.test(v))).toEqual([]);
    writeFileSync(manifest, text.replace(/^# description:/m, '# command: delete bin/ideas delete\n# description:'));
    const planted = await tableVerbs(sb);
    expect(planted.filter((v) => DELETING.test(v))).toEqual(['delete']);
    const source = ['cli.rs', 'data.rs', 'wire.rs', 'record.rs', 'refs.rs'].map((f) => readFileSync(join(LIVE, 'rust/src', f), 'utf8')).join('\n');
    for (const retired of ['record-put', 'record-set', 'record-check', 'b"fields"', 'b"put"', 'b"delete"', 'b"batch"']) {
      expect(source, `retired door op ${retired}`).not.toContain(retired);
    }
    expect(source).toContain('record-write');
    expect(source).toContain('record-get');
    const setHelp = (await ideas(sb, ['set', '--help'])).stdout;
    expect(setHelp).toContain('change any field of one idea, whatever its status, in checked writes');
    expect(setHelp).toContain('the free edit, with no status gate and no pairing check');
    expect(setHelp).toContain('the moves with their pairings stay pick and drop');
    const laws = readFileSync(join(sb, '.contexture/modules/ideas/laws'), 'utf8');
    expect(laws).toContain('ctx ideas set <id> (the free edit: any field of any idea at any time, no status gate and no pairing check)');
    expect(laws).toContain('only an OPEN idea is picked or dropped');
    const module = readFileSync(join(sb, '.contexture/modules/ideas/module'), 'utf8');
    expect(module).toContain('set is the free edit, any field of any idea at any');
    expect(module).toContain('Pick and drop move only an OPEN idea and keep the pairings');
  });

  it('never delete: an idea is out of the store verbs\' reach, and every verb leaves the idea in place', async () => {
    const sb = sandbox();
    await must(ideas(sb, ['add', 'kept', '--what=an idea that stays']));
    expect((await run(sb, ['store', 'list', 'containers'])).stdout).not.toMatch(/^ideas /m);
    expect((await run(sb, ['store', 'get', 'ideas/kept'])).code).toBe(1);
    expect((await run(sb, ['store', 'delete', 'ideas/kept'])).code).toBe(1);
    await must(ideas(sb, ['list', '--json']));
    await must(ideas(sb, ['search', 'stays']));
    await must(ideas(sb, ['drop', 'kept', '--reason=dropped, still kept']));
    const got = await ideas(sb, ['get', 'kept']);
    expect([got.code, got.stdout]).toEqual([0, ['what ::', '  an idea that stays', 'status: "DROPPED"', `dumped: "${today()}"`, 'reason: "dropped, still kept"', ''].join('\n')]);
    expect(state(sb)).toMatch(/^kept=/);
  });

  it('[modules-r10] the data file declares the ideas container in field lines, and every read checks them', async () => {
    const sb = sandbox();
    const data = readFileSync(join(sb, '.contexture/modules/ideas/data'), 'utf8').split('\n');
    expect(data.filter((l) => l.startsWith('field: '))).toEqual([]);
    expect(data).toContain('root: .contexture/ideas');
    expect(data).toContain('key: <id>');
    expect(data.some((l) => l.startsWith('namespace:'))).toBe(false);
    const good = join(sb, '.contexture/modules/ideas/data');
    const lines = readFileSync(good, 'utf8').split('\n');
    writeFileSync(good, [...lines.slice(0, -1), 'field: status: mandatory line', ''].join('\n'));
    for (const args of [['list'], ['get', 'x'], ['add', 'x', '--what=y']]) {
      const r = await ideas(sb, args);
      expect(r.code).toBe(1);
      expect(r.stderr).toContain("field 'status': the presence clause is required or optional, not 'mandatory'");
      expect(r.stderr.split('\n').filter(Boolean)).toHaveLength(1);
    }
    expect(state(sb)).toBe('');
  });

  it('[modules-r10] the read default is the data file\'s: an idea with no status reads OPEN until the default leaves the field line', async () => {
    const sb = sandbox();
    plant(sb, 'bare', 'what ::\n  stored with no status\n');
    expect((await ideas(sb, ['list'])).stdout).toBe('bare | status: OPEN\n');
    expect((await ideas(sb, ['get', 'bare'])).stdout).toBe('what ::\n  stored with no status\nstatus: "OPEN"\n');
    // the read default now lives in the module's embedded idea schema (mirroring _decl/idea), not
    // in a data file field line; a data file cannot change it
    const data = join(sb, '.contexture/modules/ideas/data');
    writeFileSync(data, readFileSync(data, 'utf8').replace('key: <id>', 'key: <id>\nfield: status: optional line one-of OPEN|PICKED|DROPPED'));
    expect((await ideas(sb, ['list'])).stdout).toBe('bare | status: OPEN\n');
    expect((await ideas(sb, ['get', 'bare'])).stdout).toBe('what ::\n  stored with no status\nstatus: "OPEN"\n');
  });

  it('[the-engine-r-mrwga] add lands an idea OPEN with dumped today through the checked write, prints its id, and get prints it canonical', async () => {
    const sb = sandbox();
    const add = await ideas(sb, ['add', 'rust-driver', '--what=a driver in rust', '--why=speed']);
    expect([add.code, add.stdout, add.stderr]).toEqual([0, 'rust-driver\n', '']);
    const canonical = ['what ::', '  a driver in rust', 'why ::', '  speed', 'status: "OPEN"', `dumped: "${today()}"`, ''].join('\n');
    expect((await ideas(sb, ['get', 'rust-driver'])).stdout).toBe(canonical);
    expect(state(sb)).toBe(`rust-driver=${canonical}`);
    const raw = readFileSync(join(dataRoot(sb), 'rust-driver'), 'utf8');
    const ts = '\\d{4}-\\d{2}-\\d{2}T\\d{2}:\\d{2}:\\d{2}\\.\\d{6}Z';
    expect(raw).toMatch(new RegExp(`^what ::\\n  a driver in rust\\nwhy ::\\n  speed\\nstatus: "OPEN"\\ndumped: "\\d{4}-\\d{2}-\\d{2}"\\n_born: "${ts}"\\n_changed: "${ts}"\\n_change: "not_said"\\n_version: "1"\\n$`));
    expect((await ideas(sb, ['get', 'rust-driver'])).stdout).not.toContain('_born');
    expect((await ideas(sb, ['get', 'rust-driver', '--json'])).stdout).not.toContain('_born');
    const block = await ideas(sb, ['add', 'block-one', '--stdin=what', '--dumped=2026-01-02', '--why=one line why'], 'a block\n\nwith a blank line\n');
    expect([block.code, block.stdout, block.stderr]).toEqual([0, 'block-one\n', '']);
    expect((await ideas(sb, ['get', 'block-one'])).stdout).toBe(['what ::', '  a block', '  ', '  with a blank line', 'why ::', '  one line why', 'status: "OPEN"', 'dumped: "2026-01-02"', ''].join('\n'));
    const json = await ideas(sb, ['get', 'block-one', '--json']);
    expect(JSON.parse(json.stdout)).toEqual({ container: 'ideas', id: 'block-one', address: 'ideas#block-one', record: { what: 'a block\n\nwith a blank line', why: 'one line why', status: 'OPEN', dumped: '2026-01-02' } });
    await must(ideas(sb, ['add', 'why-block', '--what=w', '--stdin=why'], 'a why block\n'));
    expect((await ideas(sb, ['get', 'why-block'])).stdout).toContain('why ::\n  a why block\nstatus: "OPEN"\n');
  });

  it('add refuses each malformed or breaking write with one line, writing nothing', async () => {
    const sb = sandbox();
    await must(ideas(sb, ['add', 'Taken', '--what=x']));
    const before = state(sb);
    const cases: [args: string[], input: string | Buffer, code: string, message: string][] = [
      [['Taken', '--what=y'], '', EXISTS, "record 'Taken' already exists at version 1"],
      [['taken', '--what=y'], '', EXISTS, "action 1 (put 'taken'): key 'taken' folds onto 'Taken' under ASCII case; keys differing only by case never coexist in namespace 'ideas'"],
      [['TAKEN', '--what=y'], '', EXISTS, "action 1 (put 'TAKEN'): key 'TAKEN' folds onto 'Taken' under ASCII case; keys differing only by case never coexist in namespace 'ideas'"],
      [['bad id', '--what=y'], '', INV, "malformed id 'bad id' (letters, digits, underscore, and dash, starting with a letter or digit)"],
      [['-x'], '', INV, 'add takes the id first (usage: ctx ideas add <id> [flags])'],
      [['fresh'], '', SV, "field 'what' is required and absent"],
      [['fresh', '--why=only a why'], '', SV, "field 'what' is required and absent"],
      [['fresh', '--what='], '', INV, "field 'what': an empty value"],
      [['fresh', '--what=two\nlines'], '', INV, '--what takes one line (a block comes on stdin: --stdin=what)'],
      [['fresh', '--why=a\rb', '--what=x'], '', INV, '--why takes one line (a block comes on stdin: --stdin=why)'],
      [['fresh', '--stdin=what'], Buffer.from([0x62, 0x61, 0x64, 0xff, 0x0a]), INV, "field 'what': the value is not valid UTF-8"],
      [['fresh', '--stdin=what'], '', INV, "field 'what': an empty value (unset removes a field)"],
      [['fresh', '--what=x', '--status=PICKED'], '', INV, "unknown argument '--status=PICKED' (add takes --what, --why, --stdin=what or --stdin=why, --ref, and --dumped)"],
      [['fresh', '--what=x', '--picked_by=demo'], '', INV, "unknown argument '--picked_by=demo' (add takes --what, --why, --stdin=what or --stdin=why, --ref, and --dumped)"],
      [['fresh', '--what=x', '--what=y'], '', INV, "field 'what' is given twice"],
      [['fresh', '--what=x', '--stdin=what'], '', INV, "field 'what' is given twice"],
      [['fresh', '--stdin=what', '--stdin=why'], 'x\n', INV, "one block per call: --stdin names 'what' already"],
      [['fresh', '--stdin=note'], 'x\n', INV, "add reads one block of what or why on stdin, not 'note'"],
      [['fresh', '--what=x', '--dumped=yesterday'], '', INV, "field 'dumped': 'yesterday' is no calendar date YYYY-MM-DD (the month 01 to 12, the day within its month)"],
    ];
    for (const [args, input, code, message] of cases) refused(await ideas(sb, ['add', ...args], input), 'add', code, message);
    expect(state(sb)).toBe(before);
    // the declaration record is the door's authority: absent or malformed refuses in the door
    rmSync(join(dataRoot(sb), '_decl/idea'));
    refused(await ideas(sb, ['add', 'fresh2', '--what=x']), 'add', SV, "container 'idea' is not declared");
    writeFileSync(join(dataRoot(sb), '_decl/idea'), IDEA_DECLARATION.split('\n').filter((l) => !l.startsWith('minting:')).join('\n'));
    refused(await ideas(sb, ['add', 'fresh3', '--what=x']), 'add', SV, "declaration lacks field 'minting'");
    expect(state(sb)).toBe(before);
  });

  it('a value holding a newline keeps its refusal on one line through the payload escape', async () => {
    const sb = sandbox();
    const cases: [args: string[], verb: string, message: string][] = [
      [['add', 'bad\nid', '--what=x'], 'add', "malformed id 'bad\\nid' (letters, digits, underscore, and dash, starting with a letter or digit)"],
      [['add', 'fresh', '--what=x', '--dumped=bad\nid'], 'add', "field 'dumped': 'bad\\nid' is no calendar date YYYY-MM-DD (the month 01 to 12, the day within its month)"],
      [['add', 'fresh', '--what=x', '--ref=bad\nref'], 'add', "malformed ref 'bad\\nref': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes"],
      [['add', 'fresh', '--what=x', '--stdin=what\nid'], 'add', "add reads one block of what or why on stdin, not 'what\\nid'"],
      [['list', '--status=bad\nid'], 'list', "field 'status': 'bad\\nid' is not one of OPEN|PICKED|DROPPED"],
      [['pick', 'nope', '--by=bad\nid'], 'pick', "field 'picked_by': 'bad\\nid' is no unit slug (letters, digits, underscore, and dash, starting with a letter or digit)"],
      [['search', 'x', '--mode=bad\nid'], 'search', "mode 'bad\\nid' cannot answer the ideas module (it answers: exact)"],
    ];
    for (const [args, verb, message] of cases) refused(await ideas(sb, args), verb, INV, message);
  });

  it('a multi-block add creates and writes the second block under the create fingerprint, removing the created idea when that write refuses', async () => {
    const sb = sandbox();
    const before = state(sb);
    const r = await ideas(sb, ['add', 'partial', '--what=x', '--stdin=why'], Buffer.from([0x62, 0x61, 0x64, 0xff, 0x0a]));
    refused(r, 'add', INV, "field 'why': the value is not valid UTF-8");
    expect(state(sb)).toBe(before);
    refused(await ideas(sb, ['get', 'partial']), 'get', MISSING, "idea 'partial' not found");
  });

  it('a multi-block set writes the first block and restores the pre-set record when a later block refuses', async () => {
    const sb = sandbox();
    await must(ideas(sb, ['add', 'multi', '--what=one', '--why=two', '--dumped=2026-02-03']));
    const before = state(sb);
    const r = await ideas(sb, ['set', 'multi', '--what=changed', '--status=PICKED', '--stdin=why'], Buffer.from([0x62, 0x61, 0x64, 0xff, 0x0a]));
    refused(r, 'set', INV, "field 'why': the value is not valid UTF-8");
    expect(state(sb)).toBe(before);
    expect((await ideas(sb, ['get', 'multi'])).stdout).toBe(['what ::', '  one', 'why ::', '  two', 'status: "OPEN"', 'dumped: "2026-02-03"', ''].join('\n'));
  });

  it('add takes --dumped only as a real calendar date: the month 01 to 12, the day within its month, leap years counted; any other value refuses naming the field and the value', async () => {
    const sb = sandbox();
    for (const [id, d] of [['leap-4', '2024-02-29'], ['leap-400', '2000-02-29'], ['april-end', '2026-04-30'], ['year-end', '2026-12-31'], ['year-start', '2026-01-01']]) {
      await must(ideas(sb, ['add', id, '--what=x', `--dumped=${d}`]));
      expect((await ideas(sb, ['get', id])).stdout).toContain(`dumped: "${d}"\n`);
    }
    const before = state(sb);
    const bad = ['9999-99-99', '2026-00-10', '2026-13-01', '2026-01-00', '2026-01-32', '2026-02-30', '2025-02-29', '1900-02-29', '2026-04-31', '2026-06-31', '2026-09-31', '2026-11-31', '2026-1-01', '2026-01-01x', 'yesterday'];
    for (const d of bad) refused(await ideas(sb, ['add', 'fresh', '--what=x', `--dumped=${d}`]), 'add', INV, `field 'dumped': '${d}' is no calendar date YYYY-MM-DD (the month 01 to 12, the day within its month)`);
    expect(state(sb)).toBe(before);
  });

  it('a value of only blanks for what, why, or reason refuses exactly as the empty value of that field does, naming the field, writing nothing', async () => {
    const sb = sandbox();
    await must(ideas(sb, ['add', 'open-one', '--what=o']));
    const before = state(sb);
    // each blank form beside the empty form of the same field and the same door, which refused before
    const pairs: [verb: string, blank: string[], empty: string[], blankIn: string, emptyIn: string, message: string][] = [
      ['add', ['fresh', '--what= '], ['fresh', '--what='], '', '', "field 'what': an empty value"],
      ['add', ['fresh', '--what=\t \t'], ['fresh', '--what='], '', '', "field 'what': an empty value"],
      ['add', ['fresh', '--what=x', '--why=  '], ['fresh', '--what=x', '--why='], '', '', "field 'why': an empty value"],
      ['add', ['fresh', '--stdin=what'], ['fresh', '--stdin=what'], '  \n', '', "field 'what': an empty value (unset removes a field)"],
      ['add', ['fresh', '--stdin=what'], ['fresh', '--stdin=what'], ' \n\t\n\n', '\n', "field 'what': an empty value (unset removes a field)"],
      ['add', ['fresh', '--what=x', '--stdin=why'], ['fresh', '--what=x', '--stdin=why'], '\t\n', '', "field 'why': an empty value (unset removes a field)"],
      ['drop', ['open-one', '--reason= '], ['open-one', '--reason='], '', '', "field 'reason': an empty value"],
      ['drop', ['open-one', '--reason=\t'], ['open-one', '--reason='], '', '', "field 'reason': an empty value"],
    ];
    for (const [verb, blank, empty, blankIn, emptyIn, message] of pairs) {
      const b = await ideas(sb, [verb, ...blank], blankIn);
      refused(b, verb, INV, message);
      const e = await ideas(sb, [verb, ...empty], emptyIn);
      expect([b.code, b.stdout, b.stderr]).toEqual([e.code, e.stdout, e.stderr]);
    }
    expect(state(sb)).toBe(before);
    await must(ideas(sb, ['drop', 'open-one', '--reason= words beside blanks ']));
    expect((await ideas(sb, ['get', 'open-one'])).stdout).toContain('reason: " words beside blanks "\n');
  });

  it('[the-engine-r-sx11j] add checks each ref for its shape and its target through the owner\'s get before the write, and keeps the refs after the declared fields', async () => {
    const sb = sandbox();
    await must(ideas(sb, ['add', 'target', '--what=the idea pointed at']));
    const before = state(sb);
    const cases: [ref: string, code: string, message: string][] = [
      ['bad ref', INV, "malformed ref 'bad ref': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes"],
      ['unit#demo/task/none', MISSING, "ref 'unit#demo/task/none': target not found"],
      ['file#no/such/file.md', MISSING, "ref 'file#no/such/file.md': target not found"],
      ['nomodule#x', MISSING, "ref 'nomodule#x': owner 'nomodule' is not installed"],
      ['journal#x', MISSING, "ref 'journal#x': owner 'journal' is not installed"],
      ['run#x', MISSING, "ref 'run#x': owner 'run' has no get verb"],
      ['ideas#missing', MISSING, "ref 'ideas#missing': target not found"],
      ['ideas#-x', MISSING, "ref 'ideas#-x': target not found"],
    ];
    for (const [ref, code, message] of cases) refused(await ideas(sb, ['add', 'pointer', '--what=x', `--ref=${ref}`]), 'add', code, message);
    refused(await ideas(sb, ['add', 'pointer', '--what=x', '--ref=ideas#target', '--ref=ideas#target']), 'add', INV, "field 'ref' already holds 'ideas#target'");
    expect(state(sb)).toBe(before);
    const refs = ['unit#demo/task/t1', 'file#AGENTS.md', 'ideas#target', 'file#/nowhere/outside/the/workspace'];
    const add = await ideas(sb, ['add', 'pointer', '--what=points around', ...refs.map((r) => `--ref=${r}`)]);
    expect([add.code, add.stdout, add.stderr]).toEqual([0, 'pointer\n', '']);
    expect((await ideas(sb, ['get', 'pointer'])).stdout).toBe(['what ::', '  points around', 'status: "OPEN"', `dumped: "${today()}"`, ...refs.map((r) => `ref: "${r}"`), ''].join('\n'));
    expect(JSON.parse((await ideas(sb, ['get', 'pointer', '--json'])).stdout).record.ref).toEqual(refs);
    expect((await ideas(sb, ['list'])).stdout).toContain(`pointer | status: OPEN | dumped: ${today()} | ref: ${refs.join(', ')}\n`);
    await must(ideas(sb, ['pick', 'pointer', '--by=demo']));
    expect((await ideas(sb, ['get', 'pointer'])).stdout).toBe(['what ::', '  points around', 'status: "PICKED"', `dumped: "${today()}"`, 'picked_by: "demo"', ...refs.map((r) => `ref: "${r}"`), ''].join('\n'));
  });

  it('pick sets PICKED with picked_by and drop sets DROPPED with reason, each in one write printing the id, and list moves the idea', async () => {
    const sb = sandbox();
    await must(ideas(sb, ['add', 'to-pick', '--what=p', '--dumped=2026-02-03']));
    await must(ideas(sb, ['add', 'to-drop', '--what=d', '--dumped=2026-02-03']));
    expect((await ideas(sb, ['list'])).stdout).toBe('to-drop | status: OPEN | dumped: 2026-02-03\nto-pick | status: OPEN | dumped: 2026-02-03\n');
    const pick = await ideas(sb, ['pick', 'to-pick', '--by=demo']);
    expect([pick.code, pick.stdout, pick.stderr]).toEqual([0, 'to-pick\n', '']);
    const drop = await ideas(sb, ['drop', 'to-drop', '--reason=met elsewhere, (with parens)']);
    expect([drop.code, drop.stdout, drop.stderr]).toEqual([0, 'to-drop\n', '']);
    expect(state(sb)).toBe(
      [
        'to-drop=what ::\n  d\nstatus: "DROPPED"\ndumped: "2026-02-03"\nreason: "met elsewhere, (with parens)"\n',
        'to-pick=what ::\n  p\nstatus: "PICKED"\ndumped: "2026-02-03"\npicked_by: "demo"\n',
      ].join('\n'),
    );
    expect((await ideas(sb, ['list'])).stdout).toBe('');
    expect((await ideas(sb, ['list', '--status=PICKED'])).stdout).toBe('to-pick | status: PICKED | dumped: 2026-02-03 | picked_by: demo\n');
    expect((await ideas(sb, ['list', '--status=DROPPED'])).stdout).toBe('to-drop | status: DROPPED | dumped: 2026-02-03 | reason: met elsewhere, (with parens)\n');
  });

  it('[ideas-r4] pick writes the table 3 4.4 trace bytes with part status, and drop records the same part', async () => {
    const sb = sandbox();
    const old = [
      'what ::',
      '  an idea kept until a unit picks it up or the human drops one',
      'status: "OPEN"',
      'dumped: "2026-12-20"',
      '_born: "2026-12-20T11:02:09.314159Z"',
      '_changed: "2026-12-20T11:02:09.314159Z"',
      '_change: "not_said"',
      '_version: "1"',
      '',
    ].join('\n');
    plant(sb, '2026-12-20-a1b2c', old);
    await must(ideas(sb, ['pick', '2026-12-20-a1b2c', '--by=one-wave-records-and-commands']));
    const trace = readFileSync(join(dataRoot(sb), '_trace/2026-12-20-a1b2c/1'), 'utf8');
    const at = /^at: "([^"]+)"$/m.exec(trace)?.[1] ?? '';
    expect(at).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z$/);
    const fixture = [
      'record: "ideas#2026-12-20-a1b2c"',
      'version: "1"',
      `at: "${at}"`,
      'change: "not_said"',
      'part: "status"',
      'caller: "module:ideas"',
      'fingerprint: "c530456e5e3ae91ed3e9885318ec1e114a1ce2771dff475b33ed5a33444c3b51"',
      'whole ::',
      '  what ::',
      '    an idea kept until a unit picks it up or the human drops one',
      '  status: "OPEN"',
      '  dumped: "2026-12-20"',
      '  _born: "2026-12-20T11:02:09.314159Z"',
      '  _changed: "2026-12-20T11:02:09.314159Z"',
      '  _change: "not_said"',
      '  _version: "1"',
      '',
    ].join('\n');
    expect(trace).toBe(fixture);
    plant(sb, 'another', old);
    await must(ideas(sb, ['drop', 'another', '--reason=met elsewhere']));
    const dropTrace = readFileSync(join(dataRoot(sb), '_trace/another/1'), 'utf8');
    expect(dropTrace).toContain('\npart: "status"\ncaller: "module:ideas"\nfingerprint: ');
  });

  it('pick and drop refuse a missing pair, a missing idea, and an idea that is not OPEN, writing nothing', async () => {
    const sb = sandbox();
    await must(ideas(sb, ['add', 'open-one', '--what=o']));
    await must(ideas(sb, ['add', 'picked-one', '--what=p']));
    await must(ideas(sb, ['pick', 'picked-one', '--by=demo']));
    await must(ideas(sb, ['add', 'dropped-one', '--what=d']));
    await must(ideas(sb, ['drop', 'dropped-one', '--reason=gone']));
    const before = state(sb);
    const cases: [verb: string, args: string[], code: string, message: string][] = [
      ['pick', ['open-one'], INV, "pick needs --by=<unit>: field 'picked_by' pairs with status PICKED"],
      ['drop', ['open-one'], INV, "drop needs --reason=<text>: field 'reason' pairs with status DROPPED"],
      ['pick', ['open-one', '--by='], INV, "field 'picked_by': an empty value"],
      ['pick', ['open-one', '--by= '], INV, "field 'picked_by': ' ' is no unit slug (letters, digits, underscore, and dash, starting with a letter or digit)"],
      ['pick', ['open-one', '--by=\t'], INV, "field 'picked_by': '\\t' is no unit slug (letters, digits, underscore, and dash, starting with a letter or digit)"],
      ['drop', ['open-one', '--reason='], INV, "field 'reason': an empty value"],
      ['pick', ['open-one', '--by=not a unit'], INV, "field 'picked_by': 'not a unit' is no unit slug (letters, digits, underscore, and dash, starting with a letter or digit)"],
      ['drop', ['open-one', '--reason=two\nlines'], INV, "field 'reason': a line value holds a newline or a carriage return"],
      ['pick', ['open-one', '--by=a', '--by=b'], INV, "field 'picked_by' is given twice"],
      ['pick', ['open-one', '--reason=x'], INV, "unknown flag '--reason=x' (usage: ctx ideas pick <id> --by=<unit>)"],
      ['drop', ['open-one', 'extra', '--reason=x'], INV, 'drop takes one id (usage: ctx ideas drop <id> --reason=<text>)'],
      ['pick', ['bad id', '--by=demo'], INV, "malformed id 'bad id' (letters, digits, underscore, and dash, starting with a letter or digit)"],
      ['pick', ['nope', '--by=demo'], MISSING, "idea 'nope' not found"],
      ['drop', ['nope', '--reason=x'], MISSING, "idea 'nope' not found"],
      ['pick', ['picked-one', '--by=demo'], MOVE, "idea 'picked-one' is PICKED; pick moves only from OPEN"],
      ['drop', ['picked-one', '--reason=x'], MOVE, "idea 'picked-one' is PICKED; drop moves only from OPEN"],
      ['pick', ['dropped-one', '--by=demo'], MOVE, "idea 'dropped-one' is DROPPED; pick moves only from OPEN"],
      ['drop', ['dropped-one', '--reason=again'], MOVE, "idea 'dropped-one' is DROPPED; drop moves only from OPEN"],
    ];
    for (const [verb, args, code, message] of cases) refused(await ideas(sb, [verb, ...args]), verb, code, message);
    expect(state(sb)).toBe(before);
  });

  it('a stored field that a move would leave beside the wrong status refuses with the module\'s own line; the move\'s own field is overwritten', async () => {
    const sb = sandbox();
    plant(sb, 'stray-reason', 'what ::\n  w\nstatus: "OPEN"\nreason: "stray"\n');
    plant(sb, 'stray-by', 'what ::\n  w\nstatus: "OPEN"\npicked_by: "old-unit"\n');
    const before = state(sb);
    refused(await ideas(sb, ['pick', 'stray-reason', '--by=demo']), 'pick', SV, "idea 'stray-reason' holds field 'reason', which pairs only with status DROPPED, so pick would leave it beside PICKED");
    refused(await ideas(sb, ['drop', 'stray-by', '--reason=x']), 'drop', SV, "idea 'stray-by' holds field 'picked_by', which pairs only with status PICKED, so drop would leave it beside DROPPED");
    expect(state(sb)).toBe(before);
    await must(ideas(sb, ['pick', 'stray-by', '--by=demo']));
    expect((await ideas(sb, ['get', 'stray-by'])).stdout).toBe('what ::\n  w\nstatus: "PICKED"\npicked_by: "demo"\n');
    await must(ideas(sb, ['drop', 'stray-reason', '--reason=fresh reason']));
    expect((await ideas(sb, ['get', 'stray-reason'])).stdout).toBe('what ::\n  w\nstatus: "DROPPED"\nreason: "fresh reason"\n');
  });

  it('[the-engine-r-mrwga] set changes what on an OPEN, a PICKED, and a DROPPED idea alike, prints the id, and get prints the new value', async () => {
    const sb = sandbox();
    await must(ideas(sb, ['add', 'open-one', '--what=o', '--dumped=2026-02-03']));
    await must(ideas(sb, ['add', 'picked-one', '--what=p', '--dumped=2026-02-03']));
    await must(ideas(sb, ['pick', 'picked-one', '--by=demo']));
    await must(ideas(sb, ['add', 'dropped-one', '--what=d', '--dumped=2026-02-03']));
    await must(ideas(sb, ['drop', 'dropped-one', '--reason=gone']));
    const tails: [id: string, tail: string[]][] = [
      ['open-one', ['status: "OPEN"', 'dumped: "2026-02-03"']],
      ['picked-one', ['status: "PICKED"', 'dumped: "2026-02-03"', 'picked_by: "demo"']],
      ['dropped-one', ['status: "DROPPED"', 'dumped: "2026-02-03"', 'reason: "gone"']],
    ];
    for (const [id, tail] of tails) {
      const r = await ideas(sb, ['set', id, '--what=the new what']);
      expect([r.code, r.stdout, r.stderr]).toEqual([0, `${id}\n`, '']);
      expect((await ideas(sb, ['get', id])).stdout).toBe(['what ::', '  the new what', ...tail, ''].join('\n'));
    }
    expect(state(sb).match(/^[a-z-]+(?==)/gm)).toEqual(['dropped-one', 'open-one', 'picked-one']);
  });

  it('set sets each declared field by its flag or by one stdin block, and unsets each optional field', async () => {
    const sb = sandbox();
    await must(ideas(sb, ['add', 'full', '--what=w', '--dumped=2026-02-03']));
    const all = await ideas(sb, ['set', 'full', '--what=new what', '--why=a why', '--status=PICKED', '--dumped=2024-02-29', '--picked_by=demo', '--reason=a reason', '--note=a note']);
    expect([all.code, all.stdout, all.stderr]).toEqual([0, 'full\n', '']);
    expect(state(sb)).toBe(`full=${['what ::', '  new what', 'why ::', '  a why', 'status: "PICKED"', 'dumped: "2024-02-29"', 'picked_by: "demo"', 'reason: "a reason"', 'note ::', '  a note', ''].join('\n')}`);
    for (const f of ['what', 'why', 'note']) {
      const r = await ideas(sb, ['set', 'full', `--stdin=${f}`], `a ${f} block\n\nits second line\n`);
      expect([r.code, r.stdout, r.stderr]).toEqual([0, 'full\n', '']);
      expect((await ideas(sb, ['get', 'full'])).stdout).toContain(`${f} ::\n  a ${f} block\n  \n  its second line\n`);
    }
    await must(ideas(sb, ['set', 'full', '--unset=why', '--unset=status', '--unset=dumped', '--unset=picked_by', '--unset=reason', '--unset=note']));
    expect(stored(sb, 'full')).toBe('what ::\n  a what block\n  \n  its second line\n');
    await must(ideas(sb, ['set', 'full', '--status=DROPPED']));
    expect((await ideas(sb, ['get', 'full'])).stdout).toBe('what ::\n  a what block\n  \n  its second line\nstatus: "DROPPED"\n');
  });

  it('set refuses an empty or blank value of every field exactly as add and drop refuse the empty value, and the write path keeps what required, status one of its set, and dumped a date', async () => {
    const sb = sandbox();
    await must(ideas(sb, ['add', 'open-one', '--what=o']));
    const before = state(sb);
    for (const f of FIELDS) {
      for (const v of ['', ' ', '\t \t']) refused(await ideas(sb, ['set', 'open-one', `--${f}=${v}`]), 'set', INV, `field '${f}': an empty value`);
    }
    for (const f of ['what', 'why', 'note']) {
      for (const input of ['', '\n', '  \n\t\n\n']) refused(await ideas(sb, ['set', 'open-one', `--stdin=${f}`], input), 'set', INV, `field '${f}': an empty value (unset removes a field)`);
    }
    const pairs: [set: string[], other: string, otherArgs: string[]][] = [
      [['open-one', '--what= '], 'add', ['fresh', '--what=']],
      [['open-one', '--why=  '], 'add', ['fresh', '--what=x', '--why=']],
      [['open-one', '--reason=\t'], 'drop', ['open-one', '--reason=']],
    ];
    for (const [setArgs, verb, otherArgs] of pairs) {
      const s = await ideas(sb, ['set', ...setArgs]);
      const o = await ideas(sb, [verb, ...otherArgs]);
      expect([s.code, s.stdout, s.stderr.replace('ideas set:', '')]).toEqual([o.code, o.stdout, o.stderr.replace(`ideas ${verb}:`, '')]);
    }
    refused(await ideas(sb, ['set', 'open-one', '--unset=what']), 'set', SV, "field 'what' is required: unset would leave it absent");
    for (const v of ['BOGUS', 'open', 'OPEN|PICKED']) refused(await ideas(sb, ['set', 'open-one', `--status=${v}`]), 'set', SV, `field 'status': '${v}' is not one of OPEN|PICKED|DROPPED`);
    for (const d of ['2025-02-29', '2026-13-01', 'yesterday']) refused(await ideas(sb, ['set', 'open-one', `--dumped=${d}`]), 'set', INV, `field 'dumped': '${d}' is no calendar date YYYY-MM-DD (the month 01 to 12, the day within its month)`);
    expect(state(sb)).toBe(before);
  });

  it('set refuses no flag, an unknown id, an unknown flag, a field given twice, two stdin flags, a newline, and invalid UTF-8, writing nothing; the id never changes and no rename flag exists', async () => {
    const sb = sandbox();
    await must(ideas(sb, ['add', 'open-one', '--what=o']));
    const before = state(sb);
    const cases: [args: string[], input: string | Buffer, code: string, message: string][] = [
      [[], '', INV, `usage: ctx ideas ${SET_USAGE}`],
      [['open-one'], '', INV, 'set takes at least one field flag'],
      [['-x'], '', INV, 'set takes the id first (usage: ctx ideas set <id> [flags])'],
      [['open-one', 'extra', '--what=x'], '', INV, 'set takes one id (usage: ctx ideas set <id> [flags])'],
      [['bad id', '--what=x'], '', INV, "malformed id 'bad id' (letters, digits, underscore, and dash, starting with a letter or digit)"],
      [['nope', '--what=x'], '', MISSING, "idea 'nope' not found"],
      [['nope', '--add-ref=ideas#open-one'], '', MISSING, "idea 'nope' not found"],
      [['open-one', '--id=renamed'], '', INV, SET_UNKNOWN('--id=renamed')],
      [['open-one', '--bogus=x'], '', INV, SET_UNKNOWN('--bogus=x')],
      [['open-one', '--ref=ideas#open-one'], '', INV, SET_UNKNOWN('--ref=ideas#open-one')],
      [['open-one', '--what'], '', INV, SET_UNKNOWN('--what')],
      [['open-one', '--unset=bogus'], '', INV, SET_UNKNOWN('--unset=bogus')],
      [['open-one', '--unset=id'], '', INV, SET_UNKNOWN('--unset=id')],
      [['open-one', '--add-what=x'], '', INV, SET_UNKNOWN('--add-what=x')],
      [['open-one', '--what=x', '--what=y'], '', INV, "field 'what' is given twice"],
      [['open-one', '--what=x', '--stdin=what'], 'y\n', INV, "field 'what' is given twice"],
      [['open-one', '--why=x', '--unset=why'], '', INV, "field 'why' is given twice"],
      [['open-one', '--unset=note', '--unset=note'], '', INV, "field 'note' is given twice"],
      [['open-one', '--stdin=what', '--stdin=why'], 'x\n', INV, "one block per call: --stdin names 'what' already"],
      [['open-one', '--stdin=status'], 'x\n', INV, "set reads one block of what, why, or note on stdin, not 'status'"],
      [['open-one', '--stdin=ref'], 'x\n', INV, "set reads one block of what, why, or note on stdin, not 'ref'"],
      [['open-one', '--what=two\nlines'], '', INV, '--what takes one line (a block comes on stdin: --stdin=what)'],
      [['open-one', '--note=a\rb'], '', INV, '--note takes one line (a block comes on stdin: --stdin=note)'],
      [['open-one', '--reason=two\nlines'], '', INV, '--reason takes one line'],
      [['open-one', '--picked_by=a\rb'], '', INV, '--picked_by takes one line'],
      [['open-one', '--remove-ref=a\nb'], '', INV, '--remove-ref takes one line'],
      [['open-one', '--stdin=why'], Buffer.from([0x62, 0x61, 0x64, 0xff, 0x0a]), INV, "field 'why': the value is not valid UTF-8"],
      [['open-one', '--stdin=note'], Buffer.from([0xc3, 0x28, 0x0a]), INV, "field 'note': the value is not valid UTF-8"],
    ];
    for (const [args, input, code, message] of cases) refused(await ideas(sb, ['set', ...args], input), 'set', code, message);
    expect(state(sb)).toBe(before);
  });

  it('set gates nothing: a status with no pair, a pair beside the wrong status, and any one line picked_by each land', async () => {
    const sb = sandbox();
    for (const id of ['o1', 'o2', 'd1', 'p1']) await must(ideas(sb, ['add', id, `--what=${id}`, '--dumped=2026-02-03']));
    await must(ideas(sb, ['drop', 'd1', '--reason=gone']));
    const runs: [args: string[], record: string][] = [
      [['o1', '--status=PICKED'], 'what ::\n  o1\nstatus: "PICKED"\ndumped: "2026-02-03"\n'],
      [['o2', '--reason=a reason on an OPEN idea'], 'what ::\n  o2\nstatus: "OPEN"\ndumped: "2026-02-03"\nreason: "a reason on an OPEN idea"\n'],
      [['d1', '--picked_by=demo'], 'what ::\n  d1\nstatus: "DROPPED"\ndumped: "2026-02-03"\npicked_by: "demo"\nreason: "gone"\n'],
      [['p1', '--status=PICKED', '--picked_by=not a unit, (any line)'], 'what ::\n  p1\nstatus: "PICKED"\ndumped: "2026-02-03"\npicked_by: "not a unit, (any line)"\n'],
      [['p1', '--status=OPEN'], 'what ::\n  p1\nstatus: "OPEN"\ndumped: "2026-02-03"\npicked_by: "not a unit, (any line)"\n'],
      [['d1', '--status=OPEN'], 'what ::\n  d1\nstatus: "OPEN"\ndumped: "2026-02-03"\npicked_by: "demo"\nreason: "gone"\n'],
      [['o1', '--dumped=2026-05-05'], 'what ::\n  o1\nstatus: "PICKED"\ndumped: "2026-05-05"\n'],
    ];
    for (const [args, record] of runs) {
      const r = await ideas(sb, ['set', ...args]);
      expect([r.code, r.stdout, r.stderr]).toEqual([0, `${args[0]}\n`, '']);
      expect(stored(sb, args[0])).toBe(record);
    }
    // the free edit reopens either closed status, changes dumped, and traces how not_said with no
    // why and a version bump
    await must(ideas(sb, ['add', 'revive-pick', '--what=p', '--dumped=2026-02-03']));
    await must(ideas(sb, ['pick', 'revive-pick', '--by=demo']));
    await must(ideas(sb, ['add', 'revive-drop', '--what=d', '--dumped=2026-02-03']));
    await must(ideas(sb, ['drop', 'revive-drop', '--reason=gone']));
    await must(ideas(sb, ['add', 'moved-date', '--what=x', '--dumped=2026-02-03']));
    const reopenPick = await ideas(sb, ['set', 'revive-pick', '--status=OPEN']);
    expect([reopenPick.code, reopenPick.stdout, reopenPick.stderr]).toEqual([0, 'revive-pick\n', '']);
    expect((await ideas(sb, ['get', 'revive-pick'])).stdout).toBe('what ::\n  p\nstatus: "OPEN"\ndumped: "2026-02-03"\npicked_by: "demo"\n');
    expect(readFileSync(join(dataRoot(sb), 'revive-pick'), 'utf8')).toContain('_change: "not_said"\n_version: "3"\n');
    const trace = readFileSync(join(dataRoot(sb), '_trace/revive-pick/2'), 'utf8');
    expect(trace).toContain('record: "ideas#revive-pick"\nversion: "2"\n');
    expect(trace).toContain('\nchange: "not_said"\n');
    expect(trace).not.toContain('\nwhy:');
    expect(trace).toContain('\npart: "status"\n');
    const reopenDrop = await ideas(sb, ['set', 'revive-drop', '--status=OPEN']);
    expect([reopenDrop.code, reopenDrop.stdout, reopenDrop.stderr]).toEqual([0, 'revive-drop\n', '']);
    expect((await ideas(sb, ['get', 'revive-drop'])).stdout).toBe('what ::\n  d\nstatus: "OPEN"\ndumped: "2026-02-03"\nreason: "gone"\n');
    expect(readFileSync(join(dataRoot(sb), 'revive-drop'), 'utf8')).toContain('_version: "3"\n');
    const dateChange = await ideas(sb, ['set', 'moved-date', '--dumped=2025-06-07']);
    expect([dateChange.code, dateChange.stdout, dateChange.stderr]).toEqual([0, 'moved-date\n', '']);
    expect((await ideas(sb, ['get', 'moved-date'])).stdout).toBe('what ::\n  x\nstatus: "OPEN"\ndumped: "2025-06-07"\n');
    expect(readFileSync(join(dataRoot(sb), 'moved-date'), 'utf8')).toContain('_change: "not_said"\n_version: "2"\n');
    const dateTrace = readFileSync(join(dataRoot(sb), '_trace/moved-date/1'), 'utf8');
    expect(dateTrace).toContain('\nchange: "not_said"\n');
    expect(dateTrace).not.toContain('\nwhy:');
    expect(dateTrace).toContain('\npart: "dumped"\n');
    refused(await ideas(sb, ['set', 'revive-drop', '--unset=what']), 'set', SV, "field 'what' is required: unset would leave it absent");
  });

  it('[the-engine-r-sx11j] set checks an added ref before the lock as add does, removes a held ref with no target check, and applies the ref actions in flag order', async () => {
    const sb = sandbox();
    await must(ideas(sb, ['add', 'target', '--what=the idea pointed at']));
    plant(sb, 'refs', 'what ::\n  r\nstatus: "OPEN"\nref: "ideas#target"\nref: "unit#demo/task/gone"\nref: "file#AGENTS.md"\n');
    const refsOf = async (): Promise<string[]> => JSON.parse((await ideas(sb, ['get', 'refs', '--json'])).stdout).record.ref ?? [];
    const before = state(sb);
    const cases: [args: string[], code: string, message: string][] = [
      [['--add-ref=bad ref'], INV, "malformed ref 'bad ref': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes"],
      [['--add-ref='], INV, "malformed ref '': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes"],
      [['--add-ref=unit#demo/task/none'], MISSING, "ref 'unit#demo/task/none': target not found"],
      [['--add-ref=file#no/such/file.md'], MISSING, "ref 'file#no/such/file.md': target not found"],
      [['--add-ref=nomodule#x'], MISSING, "ref 'nomodule#x': owner 'nomodule' is not installed"],
      [['--add-ref=run#x'], MISSING, "ref 'run#x': owner 'run' has no get verb"],
      [['--add-ref=ideas#missing'], MISSING, "ref 'ideas#missing': target not found"],
      [['--add-ref=ideas#target'], INV, "field 'ref' already holds 'ideas#target'"],
      [['--add-ref=unit#demo/task/t1', '--add-ref=unit#demo/task/t1'], INV, "field 'ref' already holds 'unit#demo/task/t1'"],
      [['--remove-ref=ideas#absent'], INV, "field 'ref' holds no item 'ideas#absent'"],
      [['--unset=ref', '--remove-ref=ideas#target'], INV, "field 'ref' holds no item 'ideas#target'"],
      [['--remove-ref=ideas#target', '--remove-ref=ideas#target'], INV, "field 'ref' holds no item 'ideas#target'"],
      [['--remove-ref='], INV, "field 'ref': an empty value (unset removes a field)"],
      [['--why=w', '--add-ref=ideas#target'], INV, "field 'ref' already holds 'ideas#target'"],
    ];
    for (const [args, code, message] of cases) refused(await ideas(sb, ['set', 'refs', ...args]), 'set', code, message);
    expect(state(sb)).toBe(before);
    const removed = await ideas(sb, ['set', 'refs', '--remove-ref=unit#demo/task/gone', '--add-ref=unit#demo/task/t1']);
    expect([removed.code, removed.stdout, removed.stderr]).toEqual([0, 'refs\n', '']);
    expect(await refsOf()).toEqual(['ideas#target', 'file#AGENTS.md', 'unit#demo/task/t1']);
    await must(ideas(sb, ['set', 'refs', '--remove-ref=ideas#target', '--add-ref=ideas#target']));
    expect(await refsOf()).toEqual(['file#AGENTS.md', 'unit#demo/task/t1', 'ideas#target']);
    await must(ideas(sb, ['set', 'refs', '--add-ref=file#/nowhere/outside/the/workspace', '--remove-ref=file#/nowhere/outside/the/workspace']));
    expect(await refsOf()).toEqual(['file#AGENTS.md', 'unit#demo/task/t1', 'ideas#target']);
    await must(ideas(sb, ['set', 'refs', '--reason=kept refs', '--why=a why']));
    expect((await ideas(sb, ['get', 'refs'])).stdout).toBe(['what ::', '  r', 'why ::', '  a why', 'status: "OPEN"', 'reason: "kept refs"', 'ref: "file#AGENTS.md"', 'ref: "unit#demo/task/t1"', 'ref: "ideas#target"', ''].join('\n'));
    await must(ideas(sb, ['set', 'refs', '--unset=reason', '--unset=ref', '--add-ref=ideas#target', '--add-ref=file#AGENTS.md']));
    expect(state(sb)).toContain('refs=what ::\n  r\nwhy ::\n  a why\nstatus: "OPEN"\nref: "ideas#target"\nref: "file#AGENTS.md"\n');
    await must(ideas(sb, ['set', 'refs', '--unset=ref']));
    expect(stored(sb, 'refs')).toBe('what ::\n  r\nwhy ::\n  a why\nstatus: "OPEN"\n');
    await must(ideas(sb, ['set', 'refs', '--unset=ref']));
    expect(stored(sb, 'refs')).toBe('what ::\n  r\nwhy ::\n  a why\nstatus: "OPEN"\n');
  });

  it('[modules-r10] set writes the raw record: an idea stored with no status keeps no status line through a field change and through a ref change', async () => {
    const sb = sandbox();
    plant(sb, 'bare', 'what ::\n  stored with no status\n');
    await must(ideas(sb, ['set', 'bare', '--why=a why']));
    expect(stored(sb, 'bare')).toBe('what ::\n  stored with no status\nwhy ::\n  a why\n');
    await must(ideas(sb, ['set', 'bare', '--add-ref=ideas#bare']));
    expect(stored(sb, 'bare')).toBe('what ::\n  stored with no status\nwhy ::\n  a why\nref: "ideas#bare"\n');
    expect((await ideas(sb, ['get', 'bare'])).stdout).toBe('what ::\n  stored with no status\nwhy ::\n  a why\nstatus: "OPEN"\nref: "ideas#bare"\n');
  });

  it('[the-engine-r-uv5a3] set waits on the storage namespace lock and lands once it is released', async () => {
    const sb = sandbox();
    await must(ideas(sb, ['add', 'locked', '--what=w']));
    const release = holdLock(sb, namespaceLock('ideas'), 'live');
    const pending = ideas(sb, ['set', 'locked', '--why=written after the release', '--add-ref=ideas#locked']);
    expect(await waitFor(() => false, 1500)).toBe(false);
    expect(stored(sb, 'locked')).not.toContain('why ::');
    release();
    const r = await pending;
    expect([r.code, r.stdout, r.stderr]).toEqual([0, 'locked\n', '']);
    expect(stored(sb, 'locked')).toContain('why ::\n  written after the release\n');
    expect(existsSync(lockPath(sb, namespaceLock('ideas')))).toBe(false);
  }, 30_000);

  it('list is complete and uncapped in id order, --json answers every record whole, and a bad filter refuses naming it', async () => {
    const sb = sandbox();
    const ids = Array.from({ length: 25 }, (_, i) => `idea-${String(i).padStart(2, '0')}`);
    for (const id of ids) plant(sb, id, `what ::\n  ${id}\nstatus: "OPEN"\ndumped: "2026-03-04"\n`);
    plant(sb, 'zz-picked', 'what ::\n  z\nstatus: "PICKED"\npicked_by: "demo"\n');
    const text = (await ideas(sb, ['list'])).stdout.split('\n').filter(Boolean);
    expect(text).toEqual(ids.map((id) => `${id} | status: OPEN | dumped: 2026-03-04`));
    const json = JSON.parse((await ideas(sb, ['list', '--json'])).stdout);
    expect(json.container).toBe('ideas');
    expect(json.total).toBe(25);
    expect(json.records[0]).toEqual({ id: 'idea-00', address: 'ideas#idea-00', record: { what: 'idea-00', status: 'OPEN', dumped: '2026-03-04' } });
    expect(JSON.parse((await ideas(sb, ['list', '--status=DROPPED', '--json'])).stdout)).toEqual({ container: 'ideas', records: [], total: 0 });
    refused(await ideas(sb, ['list', '--status=open']), 'list', INV, "field 'status': 'open' is not one of OPEN|PICKED|DROPPED");
    refused(await ideas(sb, ['list', '--status=']), 'list', INV, "field 'status': an empty filter value");
    refused(await ideas(sb, ['list', 'all']), 'list', INV, 'list takes no operand (usage: ctx ideas list [--status=OPEN|PICKED|DROPPED] [--json])');
    refused(await ideas(sb, ['list', '--limit=5']), 'list', INV, "unknown flag '--limit=5' (usage: ctx ideas list [--status=OPEN|PICKED|DROPPED] [--json])");
    refused(await ideas(sb, ['get']), 'get', INV, 'usage: ctx ideas get <id> [--json]');
    refused(await ideas(sb, ['get', 'a', 'b']), 'get', INV, 'get takes one id (usage: ctx ideas get <id> [--json])');
    refused(await ideas(sb, ['get', 'nope']), 'get', MISSING, "idea 'nope' not found");
  });

  it('list matches --status against each status as a whole: the pipe joined form the usage prints is no status and refuses naming it, never an empty answer', async () => {
    const sb = sandbox();
    plant(sb, 'o1', 'what ::\n  o\nstatus: "OPEN"\n');
    plant(sb, 'p1', 'what ::\n  p\nstatus: "PICKED"\npicked_by: "demo"\n');
    for (const v of ['OPEN|PICKED', 'PICKED|DROPPED', 'OPEN|PICKED|DROPPED', 'OPEN|OPEN', 'PICKED|', '|OPEN', 'OPEN ', '*'])
      refused(await ideas(sb, ['list', `--status=${v}`]), 'list', INV, `field 'status': '${v}' is not one of OPEN|PICKED|DROPPED`);
    for (const [v, line] of [['OPEN', 'o1 | status: OPEN\n'], ['PICKED', 'p1 | status: PICKED | picked_by: demo\n'], ['DROPPED', '']]) expect((await ideas(sb, ['list', `--status=${v}`])).stdout).toBe(line);
  });

  it('search answers the shared shape: rows of type idea reading ctx ideas get <id>, zero hits rc 0, and ctx search groups them under ideas', async () => {
    const sb = sandbox();
    await must(ideas(sb, ['add', 'alpha', '--what=a rust driver for the store']));
    await must(ideas(sb, ['add', 'beta', '--what=b', '--stdin=why'], 'first line\nthe Rust second line\n'));
    await must(ideas(sb, ['pick', 'beta', '--by=demo']));
    const json = JSON.parse((await ideas(sb, ['search', 'rust', '--json'])).stdout);
    expect(json).toEqual({
      query: 'rust',
      mode: 'exact',
      total: 2,
      rows: [
        { module: 'ideas', container: 'ideas', type: 'idea', id: 'alpha', address: 'ideas#alpha', snippet: 'a rust driver for the store', read: 'ctx ideas get alpha' },
        { module: 'ideas', container: 'ideas', type: 'idea', id: 'beta', address: 'ideas#beta', snippet: 'the Rust second line', read: 'ctx ideas get beta' },
      ],
    });
    expect(JSON.parse((await ideas(sb, ['search', 'rust', '--json', '--limit=1', '--type=idea'])).stdout)).toMatchObject({ total: 2, rows: [{ id: 'alpha' }] });
    expect(JSON.parse((await ideas(sb, ['search', 'rust', '--type=', '--json'])).stdout)).toEqual({ query: 'rust', mode: 'exact', total: 2, rows: expect.any(Array) });
    expect((await ideas(sb, ['search', 'rust', '--limit=1'])).stdout).toBe('search "rust": 2 matches, 1 shown\n  idea ideas#alpha: a rust driver for the store\nread one: ctx ideas get <id> (the address after ideas#)\n');
    const none = await ideas(sb, ['search', 'no-such-text', '--json']);
    expect([none.code, JSON.parse(none.stdout)]).toEqual([0, { query: 'no-such-text', mode: 'exact', total: 0, rows: [] }]);
    refused(await ideas(sb, ['search', 'rust', '--type=task']), 'search', INV, "type 'task' is no ideas type (the ideas module answers type idea)");
    refused(await ideas(sb, ['search', 'rust', '--mode=hybrid']), 'search', INV, "mode 'hybrid' cannot answer the ideas module (it answers: exact)");
    refused(await ideas(sb, ['search', 'rust', '--limit=0']), 'search', INV, "--limit takes a positive whole number, not '0'");
    refused(await ideas(sb, ['search', 'a', 'b']), 'search', INV, 'search takes one query');
    const fan = { CTX_SEARCH_FANOUT: '1' };
    expect(JSON.parse((await ideas(sb, ['search', 'rust', '--type=task', '--json'], '', fan)).stdout)).toEqual({ query: 'rust', mode: 'exact', total: 0, rows: [] });
    expect(JSON.parse((await ideas(sb, ['search', 'rust', '--type=', '--json'], '', fan)).stdout)).toMatchObject({ mode: 'exact', total: 2 });
    expect(JSON.parse((await ideas(sb, ['search', 'rust', '--mode=hybrid', '--json'], '', fan)).stdout)).toMatchObject({ mode: 'exact', total: 2 });
    const all = await run(sb, ['search', 'rust', '--json']);
    expect(all.code).toBe(0);
    const group = JSON.parse(all.stdout).groups.find((g: { module: string }) => g.module === 'ideas');
    expect(group).toMatchObject({ module: 'ideas', status: 'ok', mode: 'exact', total: 2 });
    expect(group.rows.map((r: { read: string }) => r.read)).toEqual(['ctx ideas get alpha', 'ctx ideas get beta']);
  });

  it('the address ideas#<id> resolves: the unit\'s write time ref check passes through ctx ideas get and refuses a missing idea', async () => {
    const sb = sandbox();
    await must(ideas(sb, ['add', 'pointed', '--what=x']));
    expect((await unit(sb, 'record', 'demo', '--what=points at an idea', '--ref=ideas#pointed')).code).toBe(0);
    const miss = await unit(sb, 'record', 'demo', '--what=points at nothing', '--ref=ideas#absent');
    expect([miss.code, miss.stderr]).toEqual([1, "record: error: ref 'ideas#absent': target not found (ERR_ENTITY_NOT_FOUND)\n"]);
  });

  it('[the-engine-r-uv5a3] the writers serialize through the storage layer: concurrent adds of one id leave one idea, and a pick waits on a held namespace lock', async () => {
    const sb = sandbox();
    const runs = await Promise.all([1, 2, 3, 4].map((n) => ideas(sb, ['add', 'same', `--what=writer ${n}`])));
    expect(runs.filter((r) => r.code === 0)).toHaveLength(1);
    const lost = runs.filter((r) => r.code === 1);
    expect(lost).toHaveLength(3);
    for (const r of lost) expect(r.stderr).toMatch(new RegExp(`^ideas add: error: (action 1 \\(put 'same'\\): key 'same' already exists in namespace 'ideas'|record 'same' already exists at version 1) \\(${EXISTS}\\)\\n$`));
    expect(state(sb).match(/^same=/gm)).toHaveLength(1);
    for (const n of [1, 2, 3]) await must(ideas(sb, ['add', `raced-${n}`, '--what=r']));
    for (const n of [1, 2, 3]) {
      const moves = await Promise.all([ideas(sb, ['pick', `raced-${n}`, '--by=demo']), ideas(sb, ['drop', `raced-${n}`, '--reason=r']), ideas(sb, ['pick', `raced-${n}`, '--by=other'])]);
      expect(moves.filter((r) => r.code === 0)).toHaveLength(1);
      for (const r of moves.filter((m) => m.code !== 0)) expect(r.stderr).toMatch(new RegExp(`^ideas (pick|drop): error: idea 'raced-${n}' is (PICKED|DROPPED); (pick|drop) moves only from OPEN \\(${MOVE}\\)\\n$`));
    }
    const release = holdLock(sb, namespaceLock('ideas'), 'live');
    const pending = ideas(sb, ['pick', 'same', '--by=demo']);
    expect(await waitFor(() => false, 1500)).toBe(false);
    expect(readFileSync(join(dataRoot(sb), 'same'), 'utf8')).toContain('status: "OPEN"');
    release();
    const r = await pending;
    expect([r.code, r.stdout, r.stderr]).toEqual([0, 'same\n', '']);
    expect(existsSync(lockPath(sb, namespaceLock('ideas')))).toBe(false);
  }, 30_000);

  it('[the-engine-r-mvf01] while storage is being moved, add and pick refuse rc 2 under their own names with the freeze\'s message and code, and every view reads unchanged', async () => {
    const sb = sandbox();
    await must(ideas(sb, ['add', 'kept', '--what=k']));
    const before = [state(sb), (await ideas(sb, ['get', 'kept'])).stdout, (await ideas(sb, ['list'])).stdout];
    holdMove(sb, 'fixture', 'live');
    for (const [verb, args] of [['add', ['add', 'moved', '--what=m']], ['pick', ['pick', 'kept', '--by=demo']]] as const) {
      const r = await ideas(sb, args);
      expect([r.code, r.stdout, r.stderr], verb).toEqual([2, '', `ideas ${verb}: error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n`]);
    }
    expect([state(sb), (await ideas(sb, ['get', 'kept'])).stdout, (await ideas(sb, ['list'])).stdout]).toEqual(before);
  });
});
