#!/usr/bin/env bun
// Pin check of the five tables and README against the built ctx and the shipped source.
// Usage (from the branch worktree root):
//   bun one-wave/table-pins.ts [<repo-root>] [<ctx-path>] [--plant[=<case>]]
//
// Arguments: repo root (default the parent of one-wave/), built ctx path (default
// <root>/target/release/ctx; --ctx=<path> also works), and --plant[=<case>] which plants one
// failing pin so the instrument reads red. Scratch is fresh under
// <root>/.contexture/tmp/table-pins-<pid> and is removed on exit.
//
// Checks: README section 8 counts and sha256 against the five tables and total; the transfer
// refusal line and write-first order (and no old wrong-unit-first wording); close without
// outcome refused and no old close rc 0 claim; wider joins refused and the one joined form
// landed, plus a scan of tables and drafts for old + join teachings; the four record alias
// refusals and the bootstrap positional refusal, plus a scan for never invented and never
// refused; docs-discipline 1.16.1 in manifest and module file and no 1.16.0 in the tables;
// format 1 gate: catalog list rc 0, unit list rc 1 with the pinned line, and the tables naming
// extension catalog add/update/list; store help check's usage line and the commands
// --leftovers row; the authoring and shipped starter work show pins against binary output and
// no REFRESH in the tables; hygiene: JSON blocks in unit-containers and docs-containers parse,
// 42 usage rows (37 ctx unit and 5 ctx rhythm), zero dash punctuation in the six files.
//
// Output: MISMATCH rows for failures, then "table pins: <n> checked, <m> mismatches".
// Exit 0 clean, 1 mismatches, 2 harness error.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { join, resolve } from 'node:path';

const TABLE_FILES = [
  'unit-containers.md',
  'commands.md',
  'door-and-record-form.md',
  'hooks.md',
  'docs-containers.md',
] as const;
const ALL_TABLE_FILES = [...TABLE_FILES, 'README.md'] as const;

type RunResult = { status: number | null; stdout: string; stderr: string };
type Mismatch = { name: string; detail: string };

let checked = 0;
const mismatches: Mismatch[] = [];

function check(name: string, ok: boolean, detail = ''): void {
  checked += 1;
  if (!ok) {
    mismatches.push({ name, detail });
    console.log(`MISMATCH ${name}: ${detail}`);
  }
}

function parseArgs(argv: string[]): {
  root: string;
  ctxPath: string;
  plant: string | null;
} {
  const positional: string[] = [];
  let ctxArg: string | null = null;
  let plant: string | null = null;
  for (const arg of argv) {
    if (arg === '--plant') {
      plant = 'version';
    } else if (arg.startsWith('--plant=')) {
      const value = arg.slice('--plant='.length);
      plant = value || 'version';
    } else if (arg.startsWith('--ctx=')) {
      ctxArg = arg.slice('--ctx='.length);
      if (!ctxArg) throw new Error('--ctx needs a path');
    } else if (arg.startsWith('--')) {
      throw new Error(`unknown option ${arg}`);
    } else {
      positional.push(arg);
    }
  }
  if (positional.length > 2) {
    throw new Error(`unexpected argument ${positional[2]}`);
  }
  const fallback = resolve(import.meta.dir, '..');
  const root = positional[0] ? resolve(positional[0]) : fallback;
  const ctxPath = resolve(root, ctxArg ?? positional[1] ?? 'target/release/ctx');
  return { root, ctxPath, plant };
}

function runCtx(
  ctxPath: string,
  cwd: string,
  env: NodeJS.ProcessEnv,
  args: string[],
  input?: string,
): RunResult {
  const res = spawnSync(ctxPath, args, {
    cwd,
    env,
    input,
    encoding: 'utf8',
    timeout: 60000,
    maxBuffer: 8 * 1024 * 1024,
  });
  if (res.error) {
    throw new Error(`ctx ${args.join(' ')} failed to start: ${res.error.message}`);
  }
  return {
    status: res.status,
    stdout: res.stdout ?? '',
    stderr: res.stderr ?? '',
  };
}

function sha256(data: Buffer): string {
  return createHash('sha256').update(data).digest('hex');
}

function outputLines(text: string): string[] {
  return text.replace(/\r\n/g, '\n').replace(/\n$/, '').split('\n');
}

function sameLines(a: string[], b: string[]): { ok: boolean; detail: string } {
  const max = Math.max(a.length, b.length);
  for (let i = 0; i < max; i++) {
    if (a[i] !== b[i]) {
      return {
        ok: false,
        detail: `line ${i + 1}: pin=${JSON.stringify(a[i] ?? '<missing>')} binary=${JSON.stringify(b[i] ?? '<missing>')}`,
      };
    }
  }
  return { ok: true, detail: '' };
}

function extractPinBlock(text: string, marker: string): string[] | null {
  const lines = text.split(/\r?\n/);
  const start = lines.findIndex((line) => line.includes(marker));
  if (start < 0) return null;
  let open = -1;
  for (let i = start + 1; i < lines.length; i++) {
    if (/^\s*```/.test(lines[i])) {
      open = i;
      break;
    }
  }
  if (open < 0) return null;
  const fenceIndent = (lines[open].match(/^\s*/) ?? [''])[0].length;
  const body: string[] = [];
  for (let i = open + 1; i < lines.length; i++) {
    if (/^\s*```\s*$/.test(lines[i])) return body;
    const line = lines[i];
    body.push(line.startsWith(' '.repeat(fenceIndent)) ? line.slice(fenceIndent) : line);
  }
  return null;
}

function parseReadmeRows(text: string): Map<string, { lines: number; bytes: number; sha: string }> {
  const rows = new Map<string, { lines: number; bytes: number; sha: string }>();
  for (const line of text.split(/\r?\n/)) {
    const m = line.match(/^\|\s*`([^`]+)`\s*\|\s*([\d,]+)\s*\|\s*([\d,]+)\s*\|\s*`([0-9a-f]{64})`\s*\|$/);
    if (m) {
      rows.set(m[1], {
        lines: Number(m[2].replaceAll(',', '')),
        bytes: Number(m[3].replaceAll(',', '')),
        sha: m[4],
      });
    }
  }
  return rows;
}

function parseReadmeTotal(text: string): { lines: number; bytes: number } | null {
  for (const line of text.split(/\r?\n/)) {
    const m = line.match(
      /^\|\s*\*\*Total \(five tables\)\*\*\s*\|\s*\*\*([\d,]+)\*\*\s*\|\s*\*\*([\d,]+)\*\*\s*\|/,
    );
    if (m) {
      return {
        lines: Number(m[1].replaceAll(',', '')),
        bytes: Number(m[2].replaceAll(',', '')),
      };
    }
  }
  return null;
}

function parseJsonBlocks(text: string): { count: number; errors: string[] } {
  const lines = text.split(/\r?\n/);
  let count = 0;
  const errors: string[] = [];
  for (let i = 0; i < lines.length; i++) {
    if (!/^```json\s*$/.test(lines[i])) continue;
    const start = i + 1;
    const body: string[] = [];
    let j = start;
    while (j < lines.length && !/^```\s*$/.test(lines[j])) {
      body.push(lines[j]);
      j++;
    }
    if (j >= lines.length) {
      errors.push(`line ${start}: unterminated json block`);
      break;
    }
    count += 1;
    try {
      JSON.parse(body.join('\n'));
    } catch (err) {
      errors.push(`line ${start}: ${err instanceof Error ? err.message : String(err)}`);
    }
    i = j;
  }
  return { count, errors };
}

function usageRowCounts(text: string): {
  unitHeadings: number;
  rhythmHeadings: number;
  unitUsage: number;
  rhythmUsage: number;
} {
  let unitHeadings = 0;
  let rhythmHeadings = 0;
  let unitUsage = 0;
  let rhythmUsage = 0;
  let current: 'unit' | 'rhythm' | null = null;
  let seenUsage = false;
  for (const line of text.split(/\r?\n/)) {
    const heading = line.match(/^#### (ctx unit|ctx rhythm) /);
    if (heading) {
      current = heading[1] === 'ctx unit' ? 'unit' : 'rhythm';
      seenUsage = false;
      if (current === 'unit') unitHeadings += 1;
      else rhythmHeadings += 1;
      continue;
    }
    if (/^#{2,4} /.test(line)) {
      current = null;
      seenUsage = false;
      continue;
    }
    if (/^- \*\*Usage\*\*:/.test(line) && current && !seenUsage) {
      seenUsage = true;
      if (current === 'unit') unitUsage += 1;
      else rhythmUsage += 1;
    }
  }
  return { unitHeadings, rhythmHeadings, unitUsage, rhythmUsage };
}

function dashViolations(text: string): string[] {
  const out: string[] = [];
  const lines = text.split(/\r?\n/);
  for (let i = 0; i < lines.length; i++) {
    const raw = lines[i];
    if (raw.includes('\u2014') || raw.includes('\u2013')) {
      out.push(`line ${i + 1}: em or en dash`);
      continue;
    }
    let line = raw.replace(/^\s*/, '');
    if (line.startsWith('- ')) line = line.slice(2);
    if (/[ \t]-[ \t]/.test(line) || /[ \t]-$/.test(line)) {
      out.push(`line ${i + 1}: spaced hyphen`);
    }
  }
  return out;
}

const FORBIDDEN_JOIN_TEACHINGS: Array<{ name: string; pattern: RegExp }> = [
  { name: 'joined by +', pattern: /joined by `?\+`?/i },
  { name: 'joined by `+`', pattern: /joined by `\+`/ },
  { name: 'acts joined by', pattern: /acts joined by/i },
  { name: 'one command joined by', pattern: /one command joined by/i },
  { name: 'joined in one command', pattern: /joined in one command/i },
  { name: 'command of acts joined', pattern: /command of acts joined/i },
  { name: 'moment holding two acts', pattern: /moment holding two acts/i },
  { name: 'plan tick + scope conclude teaching', pattern: /plan tick \+ scope conclude/ },
  { name: 'note let-go + note add teaching', pattern: /note let-go \+ note add/ },
  { name: 'scope drop + scope drop teaching', pattern: /scope drop \+ scope drop/ },
  { name: 'written with + and land whole', pattern: /written with `?\+`? and land whole/i },
];

function findPattern(text: string, pattern: RegExp): string | null {
  const line = text.split(/\r?\n/).findIndex((l) => pattern.test(l));
  return line >= 0 ? `line ${line + 1}` : null;
}

function main(): number {
  const { root, ctxPath, plant } = parseArgs(process.argv.slice(2));
  if (!existsSync(root)) throw new Error(`repo root does not exist: ${root}`);
  if (!existsSync(ctxPath)) throw new Error(`built ctx does not exist: ${ctxPath}`);
  const tablesDir = join(root, 'one-wave', 'tables');
  const draftsDir = join(root, 'one-wave', 'drafts');
  if (!existsSync(tablesDir)) throw new Error(`no tables folder: ${tablesDir}`);
  if (!existsSync(draftsDir)) throw new Error(`no drafts folder: ${draftsDir}`);

  const scratch = join(root, '.contexture', 'tmp', `table-pins-${process.pid}`);
  mkdirSync(scratch, { recursive: true });
  const env: NodeJS.ProcessEnv = { ...process.env, CTX_CEILING_DIRECTORIES: scratch };
  delete env.CTX_STORAGE_DRIVER;
  delete env.CTX_UNIT;
  delete env.CTX_HOOK_POINT;
  delete env.CTX_MIGRATE_DRY_RUN;

  try {
    // Read the tables and drafts once; scans run over these texts.
    const tableTexts = new Map<string, string>();
    for (const name of ALL_TABLE_FILES) {
      tableTexts.set(name, readFileSync(join(tablesDir, name), 'utf8'));
    }
    const draftTexts = new Map<string, string>();
    for (const name of readdirSync(draftsDir).filter((n) => n.endsWith('.md')).sort()) {
      draftTexts.set(name, readFileSync(join(draftsDir, name), 'utf8'));
    }

    // Plant one known bad pin so the instrument reads red.
    let plantedHash = false;
    if (plant !== null) {
      const caseName = plant.toLowerCase();
      if (['hash', 'sha', 'sha256'].includes(caseName)) {
        plantedHash = true;
        console.log(`PLANT ${plant}: one expected README sha256 takes a planted wrong value`);
      } else if (['transfer', 'transfer-order', 'order', 'wrong-order'].includes(caseName)) {
        tableTexts.set(
          'commands.md',
          `${tableTexts.get('commands.md')}\nwrong unit first\n`,
        );
        console.log(`PLANT ${plant}: injected old transfer wording into the scanned tables`);
      } else if (['version', 'docs-version', '1.16.0'].includes(caseName)) {
        tableTexts.set('README.md', `${tableTexts.get('README.md')}\n1.16.0\n`);
        console.log(`PLANT ${plant}: injected 1.16.0 into the scanned tables`);
      } else if (['join', 'joins', 'joined'].includes(caseName)) {
        tableTexts.set('commands.md', `${tableTexts.get('commands.md')}\njoined by \`+\`\n`);
        console.log(`PLANT ${plant}: injected an old + join teaching into the scanned tables`);
      } else if (['alias', 'aliases', 'alias-rule'].includes(caseName)) {
        tableTexts.set(
          'commands.md',
          `${tableTexts.get('commands.md')}\nnever invented and never refused\n`,
        );
        console.log(`PLANT ${plant}: injected old alias wording into the scanned tables`);
      } else if (['close', 'close-outcome'].includes(caseName)) {
        tableTexts.set('hooks.md', `${tableTexts.get('hooks.md')}\noutcome as not said\n`);
        console.log(`PLANT ${plant}: injected old close wording into the scanned tables`);
      } else if (['rhythm', 'refresh', 'rhythm-pin'].includes(caseName)) {
        tableTexts.set('commands.md', `${tableTexts.get('commands.md')}\nREFRESH\n`);
        console.log(`PLANT ${plant}: injected REFRESH into the scanned tables`);
      } else {
        tableTexts.set('README.md', `${tableTexts.get('README.md')}\n1.16.0\n`);
        console.log(`PLANT ${plant}: injected 1.16.0 into the scanned tables (default plant)`);
      }
      // Scans below reuse tableTexts, so rebuild the merged view after planting.
    }
    const allTexts = [...tableTexts.entries(), ...draftTexts.entries()];
    const tableEntries = [...tableTexts.entries()];

    // 1. README section 8 counts and sha256 against the five tables and the total.
    const readmeText = (tableTexts.get('README.md') ?? '').replace(/\n1\.16\.0\n$/, '');
    const rows = parseReadmeRows(readmeText);
    let sumLines = 0;
    let sumBytes = 0;
    for (const file of TABLE_FILES) {
      const data = readFileSync(join(tablesDir, file));
      const text = data.toString('utf8');
      const lines = (text.match(/\n/g) ?? []).length;
      const bytes = data.length;
      const sha = sha256(data);
      sumLines += lines;
      sumBytes += bytes;
      const row = rows.get(file);
      const expectedSha =
        plantedHash && file === 'unit-containers.md' && row
          ? row.sha.startsWith('0')
            ? 'f'.repeat(64)
            : '0'.repeat(64)
          : row?.sha;
      check(
        `README section 8 ${file}`,
        row !== undefined && row.lines === lines && row.bytes === bytes && expectedSha === sha,
        row
          ? `row lines=${row.lines} bytes=${row.bytes} sha=${expectedSha}; computed lines=${lines} bytes=${bytes} sha=${sha}`
          : 'row missing',
      );
    }
    const total = parseReadmeTotal(readmeText);
    check(
      'README section 8 total',
      total !== null && total.lines === sumLines && total.bytes === sumBytes,
      total
        ? `row lines=${total.lines} bytes=${total.bytes}; computed lines=${sumLines} bytes=${sumBytes}`
        : 'total row missing',
    );

    // Fresh format 2 workspace, and a format 1 copy of it for the gate.
    const ws = join(scratch, 'ws');
    mkdirSync(ws, { recursive: true });
    const init = runCtx(ctxPath, scratch, env, [
      'init',
      '--non-interactive',
      `--dir=${ws}`,
    ]);
    if (init.status !== 0) {
      throw new Error(`ctx init failed rc ${init.status}: ${init.stderr.trim()}`);
    }
    const ws1 = join(scratch, 'ws1');
    cpSync(ws, ws1, { recursive: true });
    const config1 = join(ws1, '.contexture', 'config');
    const configText = readFileSync(config1, 'utf8');
    if (!/^record\.format: 2$/m.test(configText)) {
      throw new Error('fresh workspace configuration carries no record.format: 2');
    }
    writeFileSync(config1, configText.replace(/^record\.format: 2$/m, 'record.format: 1'));

    // 2. Transfer refusal line and write-first order.
    const transfer = runCtx(ctxPath, ws, env, [
      'unit',
      'transfer',
      'signup-city',
      'onboarding-week',
      '--task=find-the-drop',
    ]);
    const transferLine =
      'refused: transfer is retired; write it in the right unit first (ctx unit note add, ctx unit scope begin, ctx unit wait on, ctx unit finding settle), then let go, withdraw, or drop the thing in the wrong unit (ctx unit note let-go, ctx unit wait let-go, ctx unit finding withdraw, ctx unit scope drop); two writes, each its own command';
    check(
      'transfer refusal rc 1 and exact line',
      transfer.status === 1 && transfer.stderr.trim() === transferLine,
      `rc=${transfer.status} stderr=${JSON.stringify(transfer.stderr.trim())}`,
    );
    check(
      'transfer refusal write-first order',
      transfer.stderr.includes('write it in the right unit first') &&
        transfer.stderr.includes('ctx unit wait on') &&
        transfer.stderr.includes('ctx unit wait let-go') &&
        transfer.stderr.indexOf('write it in the right unit first') <
          transfer.stderr.indexOf('then let go, withdraw, or drop'),
      `stderr=${JSON.stringify(transfer.stderr.trim())}`,
    );
    const transferTable = tableTexts.get('commands.md') ?? '';
    check(
      'transfer refusal pinned in commands.md',
      transferTable.includes(transferLine) && transferTable.includes('write it in the right unit first'),
      'pinned transfer line not found in commands.md',
    );
    const wrongUnitFirst = tableEntries
      .map(([name, text]) => ({ name, hit: findPattern(text, /wrong unit first/i) }))
      .filter((x) => x.hit);
    check(
      'tables carry no old wrong-unit-first transfer order',
      wrongUnitFirst.length === 0,
      wrongUnitFirst.map((x) => `${x.name}:${x.hit}`).join('; '),
    );

    // 3. Close without outcome refused and no old close rc 0 claim.
    const closeBegin = runCtx(ctxPath, ws, env, [
      'unit',
      'begin',
      'close-unit',
      '--objective=close pin check',
    ]);
    check(
      'close setup unit begun',
      closeBegin.status === 0,
      `rc=${closeBegin.status} stderr=${closeBegin.stderr.trim()}`,
    );
    const closeRun = runCtx(ctxPath, ws, env, ['unit', 'close', 'close-unit']);
    const closeLine =
      'refused: close: unit close-unit has no outcome; say what the unit ended with (--outcome="...")';
    check(
      'close without outcome rc 1 and exact line',
      closeRun.status === 1 && closeRun.stderr.trim() === closeLine,
      `rc=${closeRun.status} stderr=${JSON.stringify(closeRun.stderr.trim())}`,
    );
    const closeTable = tableTexts.get('commands.md') ?? '';
    const hooksTable = tableTexts.get('hooks.md') ?? '';
    check(
      'commands.md pins close refusal and requires outcome',
      closeTable.includes(
        'refused: close: unit signup-city has no outcome; say what the unit ended with (--outcome="...")',
      ) &&
        closeTable.includes('any call without it refuses rc 1 naming `--outcome`'),
      'close refusal or requirement wording missing in commands.md',
    );
    check(
      'hooks.md says close without outcome refuses rc 1 naming --outcome',
      hooksTable.includes('any call without an outcome refuses rc 1 naming `--outcome`'),
      'hooks close refusal wording missing',
    );
    const oldCloseClaims = allTexts
      .map(([name, text]) => ({
        name,
        hit: findPattern(text, /outcome as not said|today's old call records the outcome|records the outcome as not said/i),
      }))
      .filter((x) => x.hit);
    check(
      'no old close rc 0 claim in tables or drafts',
      oldCloseClaims.length === 0,
      oldCloseClaims.map((x) => `${x.name}:${x.hit}`).join('; '),
    );

    // 4. Wider joins refused and the one joined form lands; scan for + join teachings.
    const wide1 = runCtx(ctxPath, ws, env, [
      'unit',
      'begin',
      'join-wide',
      '--objective=wide one',
      '+',
      'scope',
      'begin',
      'join-wide',
      's1',
      '--objective=wide two',
    ]);
    check(
      'begin + scope begin refused',
      wide1.status === 1,
      `rc=${wide1.status} stdout=${JSON.stringify(wide1.stdout.trim())} stderr=${JSON.stringify(wide1.stderr.trim())}`,
    );
    const wide1Landed = runCtx(ctxPath, ws, env, ['unit', 'get', 'unit#join-wide']);
    check(
      'begin + scope begin landed nothing',
      wide1Landed.status !== 0,
      `rc=${wide1Landed.status} stdout=${JSON.stringify(wide1Landed.stdout.trim())}`,
    );
    const beginJoin = runCtx(ctxPath, ws, env, [
      'unit',
      'begin',
      'join-unit',
      '--objective=join pin check',
    ]);
    const beginJoinScope1 = runCtx(ctxPath, ws, env, [
      'unit',
      'scope',
      'begin',
      'join-unit',
      's1',
      '--objective=first scope',
    ]);
    const beginJoinScope2 = runCtx(ctxPath, ws, env, [
      'unit',
      'scope',
      'begin',
      'join-unit',
      's2',
      '--objective=second scope',
    ]);
    const planAdd = runCtx(ctxPath, ws, env, [
      'unit',
      'plan',
      'add',
      'join-unit',
      's2',
      '--line=one',
    ]);
    check(
      'join setup unit, scopes, and plan line',
      beginJoin.status === 0 &&
        beginJoinScope1.status === 0 &&
        beginJoinScope2.status === 0 &&
        planAdd.status === 0,
      `rc=${beginJoin.status}/${beginJoinScope1.status}/${beginJoinScope2.status}/${planAdd.status}`,
    );
    const wide2 = runCtx(ctxPath, ws, env, [
      'unit',
      'plan',
      'tick',
      'join-unit',
      's2',
      '--line=1',
      '+',
      'scope',
      'conclude',
      'join-unit',
      's2',
      '--outcome=done',
    ]);
    check(
      'plan tick + scope conclude refused',
      wide2.status === 1,
      `rc=${wide2.status} stdout=${JSON.stringify(wide2.stdout.trim())} stderr=${JSON.stringify(wide2.stderr.trim())}`,
    );
    const waitOn = runCtx(ctxPath, ws, env, [
      'unit',
      'wait',
      'on',
      'join-unit',
      '--on=human',
      '--for=a reply',
      '--about=none',
    ]);
    const waitMatch = waitOn.stdout.match(/^waiting (\S+) /m);
    const waitId = waitMatch ? waitMatch[1] : 'w1';
    check(
      'wait on for joined form',
      waitOn.status === 0,
      `rc=${waitOn.status} stdout=${JSON.stringify(waitOn.stdout.trim())} stderr=${JSON.stringify(waitOn.stderr.trim())}`,
    );
    const joined = runCtx(ctxPath, ws, env, [
      'unit',
      'wait',
      'arrived',
      'join-unit',
      waitId,
      '--what=the ruling',
      '+',
      'finding',
      'settle',
      'join-unit',
      'RULE_JOIN',
      '--statement=a rule',
      '--reason=because',
    ]);
    check(
      'wait arrived + finding settle lands one write',
      joined.status === 0 &&
        joined.stdout.includes('arrived on ') &&
        joined.stdout.includes('settled RULE_JOIN') &&
        joined.stdout.includes('2 acts landed as one write'),
      `rc=${joined.status} stdout=${JSON.stringify(joined.stdout.trim())} stderr=${JSON.stringify(joined.stderr.trim())}`,
    );
    const joinTeachings: string[] = [];
    for (const [name, text] of [...tableTexts.entries(), ...draftTexts.entries()]) {
      for (const rule of FORBIDDEN_JOIN_TEACHINGS) {
        const hit = findPattern(text, rule.pattern);
        if (hit) joinTeachings.push(`${name}:${hit} ${rule.name}`);
      }
    }
    check(
      'tables and drafts teach no old + joins beyond the one joined form',
      joinTeachings.length === 0,
      joinTeachings.join('; '),
    );
    const commandsText = tableTexts.get('commands.md') ?? '';
    check(
      'commands.md teaches the one joined form',
      commandsText.includes('One joined form lands: `ctx unit wait arrived ... + finding settle ...`') &&
        commandsText.includes('only `ctx unit wait arrived ... + finding settle ...` lands as one joined write'),
      'one joined form text missing in commands.md',
    );

    // 5. Four record alias refusals and bootstrap positional refusal; scan for never refused.
    const aliasBegin = runCtx(ctxPath, ws, env, [
      'unit',
      'begin',
      'alias-unit',
      '--objective=alias pin check',
    ]);
    check(
      'alias setup unit begun',
      aliasBegin.status === 0,
      `rc=${aliasBegin.status} stderr=${aliasBegin.stderr.trim()}`,
    );
    const aliasCases: Array<{ name: string; flag: string; expect: string }> = [
      { name: '--thread', flag: '--thread=open', expect: '--thread is gone' },
      { name: '--closes', flag: '--closes=x', expect: '--closes is gone' },
      { name: '--supersedes', flag: '--supersedes=x', expect: '--supersedes is gone' },
      { name: '--knowledge', flag: '--knowledge', expect: '--knowledge is gone' },
    ];
    for (const c of aliasCases) {
      const res = runCtx(ctxPath, ws, env, [
        'unit',
        'record',
        'alias-unit',
        '--what=q',
        c.flag,
      ]);
      check(
        `record alias refusal ${c.name}`,
        res.status === 1 && res.stdout.trim() === '' && res.stderr.includes(c.expect),
        `rc=${res.status} stdout=${JSON.stringify(res.stdout.trim())} stderr=${JSON.stringify(res.stderr.trim())}`,
      );
    }
    const bootstrapFlag = runCtx(ctxPath, ws, env, [
      'unit',
      'bootstrap',
      'alias-boot',
      '--objective=x',
    ]);
    const bootstrapLine =
      'refused: bootstrap: --objective is not a flag of the alias; write the objective by place: ctx unit bootstrap <slug> "<objective>" [<repos>]';
    check(
      'bootstrap positional refusal rc 1 and exact line',
      bootstrapFlag.status === 1 && bootstrapFlag.stderr.trim() === bootstrapLine,
      `rc=${bootstrapFlag.status} stderr=${JSON.stringify(bootstrapFlag.stderr.trim())}`,
    );
    const aliasTeachings = allTexts
      .map(([name, text]) => ({
        name,
        hit: findPattern(text, /never invented and never refused|never refused/i),
      }))
      .filter((x) => x.hit);
    check(
      'tables and drafts carry no never-refused alias rule',
      aliasTeachings.length === 0,
      aliasTeachings.map((x) => `${x.name}:${x.hit}`).join('; '),
    );

    // 6. Docs-discipline version 1.16.1 and no 1.16.0 in the tables.
    const manifest = readFileSync(join(root, 'extensions', 'docs-discipline', 'manifest'), 'utf8');
    const moduleFile = readFileSync(
      join(root, 'extensions', 'docs-discipline', '.contexture', 'extensions', 'modules', 'docs', 'module'),
      'utf8',
    );
    check(
      'docs-discipline manifest version 1.16.1',
      manifest.split(/\r?\n/)[1]?.trim() === '# version: 1.16.1',
      `line 2: ${JSON.stringify(manifest.split(/\r?\n/)[1] ?? '')}`,
    );
    check(
      'docs-discipline module file version 1.16.1',
      moduleFile.split(/\r?\n/)[1]?.trim() === '# version: 1.16.1',
      `line 2: ${JSON.stringify(moduleFile.split(/\r?\n/)[1] ?? '')}`,
    );
    const oldVersion = tableEntries
      .map(([name, text]) => ({ name, hit: findPattern(text, /1\.16\.0/) }))
      .filter((x) => x.hit);
    check(
      'tables carry no docs version 1.16.0',
      oldVersion.length === 0,
      oldVersion.map((x) => `${x.name}:${x.hit}`).join('; '),
    );
    check(
      '1.15.1 baselines kept in hooks.md',
      (tableTexts.get('hooks.md') ?? '').includes('`# version: 1.15.1`'),
      'hooks.md lost its 1.15.1 before column',
    );

    // 7. Format 1 gate: catalog list rc 0, unit list rc 1 and pinned text, tables name catalog verbs.
    const gateCatalog = runCtx(ctxPath, ws1, env, ['extension', 'catalog', 'list']);
    check(
      'format 1 extension catalog list rc 0',
      gateCatalog.status === 0,
      `rc=${gateCatalog.status} stderr=${JSON.stringify(gateCatalog.stderr.trim())}`,
    );
    const gateExtensionList = runCtx(ctxPath, ws1, env, ['extension', 'list']);
    check(
      'format 1 extension list rc 0',
      gateExtensionList.status === 0,
      `rc=${gateExtensionList.status} stderr=${JSON.stringify(gateExtensionList.stderr.trim())}`,
    );
    const gateUnitList = runCtx(ctxPath, ws1, env, ['unit', 'list']);
    const gateLine =
      'ctx: this workspace is at record format 1; run ctx migrate to move it to format 2 first (ERR_INVALID_TRANSITION)';
    check(
      'format 1 unit list rc 1 with pinned line',
      gateUnitList.status === 1 && gateUnitList.stderr.trim() === gateLine,
      `rc=${gateUnitList.status} stderr=${JSON.stringify(gateUnitList.stderr.trim())}`,
    );
    const readmeNow = tableTexts.get('README.md') ?? '';
    const docsContainersNow = tableTexts.get('docs-containers.md') ?? '';
    const hooksNow = tableTexts.get('hooks.md') ?? '';
    check(
      'README names extension catalog add, update, list at the gate',
      ['extension catalog add', 'extension catalog update', 'extension catalog list'].every((p) =>
        readmeNow.includes(p),
      ),
      'one catalog verb missing in README.md',
    );
    check(
      'docs-containers names extension catalog add, update, list at the gate',
      docsContainersNow.includes('the extension catalog verbs `add`, `update`, and `list`'),
      'catalog verbs wording missing in docs-containers.md',
    );
    check(
      'hooks names extension catalog add, update, list at the gate',
      hooksNow.includes('extension catalog verbs add, update, and list') &&
        ['extension catalog add', 'extension catalog update', 'extension catalog list'].every((p) =>
          hooksNow.includes(p),
        ),
      'catalog verbs wording missing in hooks.md',
    );

    // 8. Store help check usage line and commands --leftovers row.
    const storeHelp = runCtx(ctxPath, ws, env, ['store', 'help', 'check']);
    const storeUsage =
      'ctx store check <container> [--declaration=<file>] | --leftovers [--sweep [--dry-run] [--delete]]';
    check(
      'store help check prints the pinned usage line',
      storeHelp.status === 0 &&
        storeHelp.stdout.split(/\r?\n/).some((l) => l.trim() === storeUsage),
      `rc=${storeHelp.status} usage missing: ${storeUsage}`,
    );
    const storeLeftovers = runCtx(ctxPath, ws, env, ['store', 'check', '--leftovers']);
    check(
      'store check --leftovers rc 0 on a clean workspace',
      storeLeftovers.status === 0,
      `rc=${storeLeftovers.status} stdout=${JSON.stringify(storeLeftovers.stdout.trim())} stderr=${JSON.stringify(storeLeftovers.stderr.trim())}`,
    );
    const storeRow = commandsText
      .split(/\r?\n/)
      .find((line) => line.startsWith('| store | `ctx store check'));
    check(
      'commands.md store check row pins --leftovers usage',
      storeRow !== undefined &&
        storeRow.includes('--leftovers [--sweep [--dry-run] [--delete]]') &&
        storeRow.includes('changed surface (round five)'),
      storeRow ? 'row lacks the pinned usage or changed surface word' : 'store check row missing',
    );

    // 9. Rhythm show authoring and shipped starter work outputs against the pins; no REFRESH.
    const authoringShow = runCtx(ctxPath, ws, env, ['rhythm', 'show', 'authoring']);
    check(
      'rhythm show authoring rc 0',
      authoringShow.status === 0,
      `rc=${authoringShow.status} stderr=${authoringShow.stderr.trim()}`,
    );
    const authoringPin = extractPinBlock(commandsText, 'pinned `ctx rhythm show authoring`');
    if (authoringPin === null) {
      check('rhythm show authoring pin block found', false, 'pin block missing in commands.md');
    } else {
      const cmp = sameLines(authoringPin, outputLines(authoringShow.stdout));
      check('rhythm show authoring matches its pin block', cmp.ok, cmp.detail);
      check(
        'authoring pin step 8 is SETTLE',
        authoringPin.some((l) => l.startsWith('  8. SETTLE:')),
        'step 8 SETTLE line missing in the authoring pin',
      );
    }
    const starterWorkPath = join(
      root,
      'extensions',
      'starter-rhythms',
      '.contexture',
      'extensions',
      'rhythms',
      'work.md',
    );
    const starterWork = readFileSync(starterWorkPath, 'utf8');
    const rhythmWrite = runCtx(ctxPath, ws, env, ['rhythm', 'write', 'work'], starterWork);
    check(
      'rhythm write work from the shipped starter work.md rc 0',
      rhythmWrite.status === 0,
      `rc=${rhythmWrite.status} stderr=${rhythmWrite.stderr.trim()}`,
    );
    const workShow = runCtx(ctxPath, ws, env, ['rhythm', 'show', 'work']);
    check(
      'rhythm show work rc 0',
      workShow.status === 0,
      `rc=${workShow.status} stderr=${workShow.stderr.trim()}`,
    );
    const workPin = extractPinBlock(commandsText, 'pinned `ctx rhythm show work`');
    if (workPin === null) {
      check('rhythm show work pin block found', false, 'pin block missing in commands.md');
    } else {
      const cmp = sameLines(workPin, outputLines(workShow.stdout));
      check('rhythm show work matches the shipped starter pin block', cmp.ok, cmp.detail);
      check(
        'work pin ends at gate 10 SETTLE',
        workPin.some((l) => l.startsWith('  10. SETTLE:')),
        'gate 10 SETTLE line missing in the work pin',
      );
      check(
        'work pin use when and activation are the starter rhythm',
        workPin.includes('  use when: a work request arrives and no other rhythm matches') &&
          workPin.includes('  activation: auto'),
        'work pin use when or activation differs from the starter rhythm',
      );
    }
    const refreshHits = tableEntries
      .map(([name, text]) => ({ name, hit: findPattern(text, /REFRESH/) }))
      .filter((x) => x.hit);
    check(
      'tables carry no REFRESH',
      refreshHits.length === 0,
      refreshHits.map((x) => `${x.name}:${x.hit}`).join('; '),
    );

    // 10. Hygiene: JSON blocks parse, 42 usage rows, zero dashes.
    const unitContainersNow = tableTexts.get('unit-containers.md') ?? '';
    const unitJson = parseJsonBlocks(unitContainersNow);
    check(
      'unit-containers JSON blocks parse (16)',
      unitJson.count === 16 && unitJson.errors.length === 0,
      `count=${unitJson.count} errors=${unitJson.errors.join('; ') || 'none'}`,
    );
    const docsJson = parseJsonBlocks(docsContainersNow);
    check(
      'docs-containers JSON blocks parse (26)',
      docsJson.count === 26 && docsJson.errors.length === 0,
      `count=${docsJson.count} errors=${docsJson.errors.join('; ') || 'none'}`,
    );
    const usage = usageRowCounts(commandsText);
    check(
      'commands has 37 ctx unit usage rows',
      usage.unitHeadings === 37 && usage.unitUsage === 37,
      `headings=${usage.unitHeadings} usage=${usage.unitUsage}`,
    );
    check(
      'commands has 5 ctx rhythm usage rows',
      usage.rhythmHeadings === 5 && usage.rhythmUsage === 5,
      `headings=${usage.rhythmHeadings} usage=${usage.rhythmUsage}`,
    );
    check(
      'commands has 42 usage rows in all',
      usage.unitUsage + usage.rhythmUsage === 42,
      `unit=${usage.unitUsage} rhythm=${usage.rhythmUsage}`,
    );
    const dashHits: string[] = [];
    for (const [name, text] of tableEntries) {
      for (const hit of dashViolations(text)) dashHits.push(`${name}: ${hit}`);
    }
    check(
      'six table files carry zero dash punctuation',
      dashHits.length === 0,
      dashHits.slice(0, 8).join('; '),
    );

    const mismatchesNow = mismatches.length;
    console.log(`table pins: ${checked} checked, ${mismatchesNow} mismatches`);
    return mismatchesNow > 0 ? 1 : 0;
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

try {
  process.exit(main());
} catch (err) {
  console.error(`table-pins: ${err instanceof Error ? err.message : String(err)}`);
  process.exit(2);
}
