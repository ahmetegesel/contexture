import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join, sep } from 'node:path';
import { describe, expect, it } from 'vitest';
import { RECORD_ROOT } from '../support/drawer';
import { exec } from '../support/exec';
import { writeModule } from '../support/modules';
import { stage } from '../support/stage';
import { run, unit } from '../support/unit';
import { plantUnitDeclarations } from './records-inputs';

// The trace invariant after a run of writes: walking the stored records and traces finds exactly
// one trace for each change in place holding the exact bytes that stood before, none for a birth
// or an equal write, and one fixed removal record at a removal. The writes run through the
// private record door (create, change in place, equal write, removal) and through the unit verb
// (birth, set, replace, add, equal write).

const DATA = ['# the notes module\'s own drawer', 'root: .contexture/notes', 'key: <id>', 'field: what: required block', 'field: note: optional line', ''].join('\n');

const tag = (sb: string, ns = 'notes'): Record<string, string> => ({ CTX_MODULE: ns, CTX_MODULE_DIR: join(sb, `.contexture/modules/${ns}`) });

function declaration(ns: string, name: string, fields: readonly string[]): string {
  const lines = [
    `module: "${ns}"`,
    'parent: ""',
    `name: "${name}"`,
    `description: "a ${name} in ${ns}"`,
    'minting: "given"',
    ...fields.map((f) => `fields: ${JSON.stringify(f)}`),
    '_born: "2026-12-25T09:00:00.000000Z"',
    '_changed: "2026-12-25T09:00:00.000000Z"',
    '_change: "not_said"',
    '_version: "1"',
  ];
  return `${lines.join('\n')}\n`;
}

async function seedNoteDecl(sb: string, ns = 'notes') {
  const r = await exec(join(sb, '.contexture/storage/scripts/driver-resolver'), ['record.put', ns, '_decl/note'], {
    cwd: sb,
    input: declaration(ns, 'note', ['what: required block', 'note: optional line']),
    env: { CTX_ROOT: sb },
  });
  expect(r.code, r.stderr).toBe(0);
}

function write(sb: string, wire: string) {
  return run(sb, ['_data', 'record-write'], { input: wire, env: tag(sb) });
}

interface Walk {
  readonly records: Readonly<Record<string, string>>;
  readonly traces: Readonly<Record<string, Readonly<Record<string, string>>>>;
}

// Walk one namespace root: every non-reserved record file keyed by its record name, and every
// file under _trace/<record>/<version> keyed by record name and trace name, the namespace suffix
// stripped from both.
function walk(root: string, suffix: string): Walk {
  const records: Record<string, string> = {};
  const traces: Record<string, Record<string, string>> = {};
  if (!existsSync(root)) return { records, traces };
  const strip = (name: string): string => (suffix !== '' && name.endsWith(suffix) ? name.slice(0, -suffix.length) : name);
  for (const raw of readdirSync(root, { recursive: true }).map(String).sort()) {
    const rel = raw.split(sep).join('/');
    const full = join(root, raw);
    if (statSync(full).isDirectory()) continue;
    if (rel === '_decl' || rel.startsWith('_decl/')) continue;
    if (rel.startsWith('_trace/')) {
      const rest = rel.slice('_trace/'.length);
      const cut = rest.lastIndexOf('/');
      const record = rest.slice(0, cut);
      const version = strip(rest.slice(cut + 1));
      (traces[record] ??= {})[version] = readFileSync(full, 'utf8');
      continue;
    }
    records[strip(rel)] = readFileSync(full, 'utf8');
  }
  return { records, traces };
}

// The exact old bytes a trace's whole block recovers: every line below `whole ::` loses its
// two-space indent, and the record's closing newline comes back.
function wholeOf(trace: string): string {
  const marker = 'whole ::\n';
  const at = trace.indexOf(marker);
  expect(at, `trace carries a whole block: ${trace.slice(0, 80)}`).toBeGreaterThanOrEqual(0);
  const lines = trace.slice(at + marker.length).split('\n');
  if (lines[lines.length - 1] === '') lines.pop();
  return `${lines
    .map((line) => {
      expect(line.startsWith('  '), `whole line keeps its two-space indent: ${JSON.stringify(line)}`).toBe(true);
      return line.slice(2);
    })
    .join('\n')}\n`;
}

const TIMESTAMP = '\\d{4}-\\d{2}-\\d{2}T\\d{2}:\\d{2}:\\d{2}\\.\\d{6}Z';

describe.concurrent('ctx unit and the private door: the trace invariant after a run of writes', () => {
  it('one trace for each change in place holding the bytes before it, none for a birth or an equal write, and one fixed removal record at removal', async () => {
    // The private record door: a create, a change in place, an equal write, and a removal; a
    // second record is born and equally written to prove neither leaves a trace.
    const door = stage('posix', 'trace-invariant-door');
    writeModule(door, 'modules', 'notes', { manifest: '# summary: a module with a drawer of its own\n# data-format: 1', files: { data: DATA } });
    await seedNoteDecl(door);
    const nroot = join(door, '.contexture/notes');

    const created = await write(door, 'item=record\ncontainer=note\naddress=d1\nif-version=absent\nwhat ::\n  the first value\n');
    expect([created.code, created.stderr]).toEqual([0, '']);
    expect(JSON.parse(created.stdout)).toMatchObject({ key: 'd1', state: 'created', version: 1, trace: '' });
    const d1v1 = readFileSync(join(nroot, 'd1'), 'utf8');
    expect(d1v1).toContain('_version: "1"\n');
    expect(walk(nroot, '').traces).toEqual({});

    const born = await write(door, 'item=record\ncontainer=note\naddress=d2\nif-version=absent\nwhat ::\n  born once\n');
    expect([born.code, born.stderr]).toEqual([0, '']);
    const d2v1 = readFileSync(join(nroot, 'd2'), 'utf8');
    const equalBorn = await write(door, 'item=record\ncontainer=note\naddress=d2\nif-version=1\nwhat ::\n  born once\n');
    expect([equalBorn.code, equalBorn.stderr]).toEqual([0, '']);
    expect(JSON.parse(equalBorn.stdout)).toMatchObject({ key: 'd2', state: 'unchanged', version: 1, trace: '' });
    expect(readFileSync(join(nroot, 'd2'), 'utf8')).toBe(d2v1);
    expect(walk(nroot, '').traces).toEqual({});

    const changed = await write(door, 'item=record\ncontainer=note\naddress=d1\nif-version=1\nwhy=the door changed it\nwhat ::\n  the second value\n');
    expect([changed.code, changed.stderr]).toEqual([0, '']);
    expect(JSON.parse(changed.stdout)).toMatchObject({ key: 'd1', state: 'updated', version: 2, trace: '_trace/d1/1' });
    const d1v2 = readFileSync(join(nroot, 'd1'), 'utf8');
    expect(d1v2).not.toBe(d1v1);
    expect(Object.keys(walk(nroot, '').traces['d1'] ?? {})).toEqual(['1']);
    const d1v1Trace = readFileSync(join(nroot, '_trace/d1/1'), 'utf8');
    expect(wholeOf(d1v1Trace)).toBe(d1v1);
    expect(d1v1Trace).toContain('\nwhy: "the door changed it"\ncaller: "module:notes"\nfingerprint: ');

    const equal = await write(door, 'item=record\ncontainer=note\naddress=d1\nif-version=2\nwhat ::\n  the second value\n');
    expect([equal.code, equal.stderr]).toEqual([0, '']);
    expect(JSON.parse(equal.stdout)).toMatchObject({ key: 'd1', state: 'unchanged', version: 2, trace: '' });
    expect(readFileSync(join(nroot, 'd1'), 'utf8')).toBe(d1v2);
    expect(Object.keys(walk(nroot, '').traces['d1'] ?? {})).toEqual(['1']);

    const removed = await write(door, 'item=remove\ncontainer=note\naddress=d1\nif-version=2\nreason=the door removed it\n');
    expect([removed.code, removed.stderr]).toEqual([0, '']);
    expect(JSON.parse(removed.stdout)).toMatchObject({ key: 'd1', state: 'removed', version: 2, trace: '_trace/d1/2' });
    expect(existsSync(join(nroot, 'd1'))).toBe(false);

    const doorWalk = walk(nroot, '');
    expect(Object.keys(doorWalk.records).sort()).toEqual(['d2']);
    expect(doorWalk.records.d2).toBe(d2v1);
    expect(Object.keys(doorWalk.traces).sort()).toEqual(['d1']);
    const d1Traces = doorWalk.traces.d1 ?? {};
    expect(Object.keys(d1Traces).sort()).toEqual(['1', '2', 'removed']);
    expect(wholeOf(d1Traces['1'] ?? '')).toBe(d1v1);
    expect(wholeOf(d1Traces['2'] ?? '')).toBe(d1v2);
    expect(d1Traces['1']).toContain('\ncaller: "module:notes"\nfingerprint: ');
    expect(d1Traces['2']).toContain('\nwhy: "the door removed it"\ncaller: "module:notes"\nfingerprint: ');
    expect(d1Traces.removed).toMatch(new RegExp(`^removed: "true"\\nwhy: "the door removed it"\\nat: "${TIMESTAMP}"\\n$`));
    expect(d1Traces.removed).not.toContain('caller');

    // A unit verb: begin (birth), then one change in place per granular form (set, replace,
    // add), then an equal write.
    const u = stage('posix', 'trace-invariant-unit');
    plantUnitDeclarations(u);
    const uroot = join(u, RECORD_ROOT);
    const begun = await unit(u, 'begin', 'trace-u', '--objective=First objective');
    expect([begun.code, begun.stderr]).toEqual([0, '']);
    const uv1 = readFileSync(join(uroot, 'trace-u.md'), 'utf8');
    expect(uv1).toContain('objective: "First objective"\n');
    expect(uv1).toContain('_version: "1"\n');
    expect(walk(uroot, '.md').traces).toEqual({});

    const set = await unit(u, 'update', 'trace-u', '--part=objective', '--set=Second objective', '--changed=the set form');
    expect([set.code, set.stderr]).toEqual([0, '']);
    const uv2 = readFileSync(join(uroot, 'trace-u.md'), 'utf8');
    expect(uv2).toContain('objective: "Second objective"\n');
    expect(uv2).toContain('_version: "2"\n');
    expect(Object.keys(walk(uroot, '.md').traces['trace-u'] ?? {})).toEqual(['1']);
    expect(wholeOf(readFileSync(join(uroot, '_trace/trace-u/1.md'), 'utf8'))).toBe(uv1);

    const replace = await unit(u, 'update', 'trace-u', '--part=objective', '--replace=Second', '--with=Third', '--changed=the replace form');
    expect([replace.code, replace.stderr]).toEqual([0, '']);
    const uv3 = readFileSync(join(uroot, 'trace-u.md'), 'utf8');
    expect(uv3).toContain('objective: "Third objective"\n');
    expect(uv3).toContain('_version: "3"\n');
    expect(Object.keys(walk(uroot, '.md').traces['trace-u'] ?? {}).sort()).toEqual(['1', '2']);
    expect(wholeOf(readFileSync(join(uroot, '_trace/trace-u/2.md'), 'utf8'))).toBe(uv2);

    const add = await unit(u, 'update', 'trace-u', '--part=objective', '--add= tail', '--changed=the add form');
    expect([add.code, add.stderr]).toEqual([0, '']);
    const uv4 = readFileSync(join(uroot, 'trace-u.md'), 'utf8');
    expect(uv4).toContain('objective: "Third objective tail"\n');
    expect(uv4).toContain('_version: "4"\n');
    expect(uv4).not.toBe(uv3);
    expect(Object.keys(walk(uroot, '.md').traces['trace-u'] ?? {}).sort()).toEqual(['1', '2', '3']);
    expect(wholeOf(readFileSync(join(uroot, '_trace/trace-u/3.md'), 'utf8'))).toBe(uv3);

    const equalUnit = await unit(u, 'update', 'trace-u', '--part=objective', '--set=Third objective tail', '--changed=the add form');
    expect([equalUnit.code, equalUnit.stderr]).toEqual([0, '']);
    expect(readFileSync(join(uroot, 'trace-u.md'), 'utf8')).toBe(uv4);

    const unitWalk = walk(uroot, '.md');
    expect(Object.keys(unitWalk.records)).toEqual(['trace-u']);
    expect(unitWalk.records['trace-u']).toBe(uv4);
    expect(Object.keys(unitWalk.traces)).toEqual(['trace-u']);
    const uTraces = unitWalk.traces['trace-u'] ?? {};
    expect(Object.keys(uTraces).sort()).toEqual(['1', '2', '3']);
    expect(wholeOf(uTraces['1'] ?? '')).toBe(uv1);
    expect(wholeOf(uTraces['2'] ?? '')).toBe(uv2);
    expect(wholeOf(uTraces['3'] ?? '')).toBe(uv3);
    expect(uTraces['1']).not.toContain('caller:');
    expect(uTraces['2']).not.toContain('caller:');
    expect(uTraces['3']).not.toContain('caller:');
  });
});
