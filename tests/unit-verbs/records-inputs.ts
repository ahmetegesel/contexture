import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { RECORD_ROOT } from '../support/drawer';

const BORN = '2026-12-25T08:00:00.000000Z';

interface DeclSpec {
  readonly parent: string;
  readonly name: string;
  readonly description: string;
  readonly minting: string;
  readonly fields: readonly string[];
  readonly moves: readonly string[];
}

function declaration(spec: DeclSpec): string {
  const rows = [
    'module: "unit"',
    `parent: "${spec.parent}"`,
    `name: "${spec.name}"`,
    `description: "${spec.description}"`,
    `minting: "${spec.minting}"`,
    ...spec.fields.map((f) => `fields: "${f}"`),
    ...spec.moves.map((m) => `moves: "${m}"`),
    'remove: "never"',
    `_born: "${BORN}"`,
    `_changed: "${BORN}"`,
    '_change: "not_said"',
    '_version: "1"',
  ];
  return `${rows.join('\n')}\n`;
}

const DECLS: Readonly<Record<string, DeclSpec>> = {
  '_decl/unit': {
    parent: '',
    name: 'unit',
    description: 'one unit of work, its state, objective, outcome, and the rhythm stamp it carries',
    minting: 'given',
    fields: [
      'title: optional line',
      'objective: required line',
      'status: required line one-of active|closed',
      'outcome: optional line',
      'part_of: optional line',
      'repos: optional line list',
      'ref_units: optional line list',
      'rhythm_stamp: optional block',
      'original: optional block never',
    ],
    moves: [
      'begin from none to active needs objective',
      'close from active to closed needs outcome',
      'reopen from closed to active needs how, why',
    ],
  },
  '_decl/unit/scope': {
    parent: 'unit',
    name: 'scope',
    description: 'a scope of work inside a unit',
    minting: 'given',
    fields: [
      'objective: required line',
      'criteria: optional line',
      'plan: optional block',
      'status: required line one-of waiting|in_hand|concluded|dropped',
      'part_of: required line',
      'outcome: optional line',
      'dropped_why: optional line',
      'title: optional line',
      'description: optional line',
      'details: optional line',
      'original: optional block never',
    ],
    moves: [
      'begin from none to in_hand|waiting needs objective',
      'turn to from waiting to in_hand',
      'park from in_hand to waiting',
      'conclude from in_hand|waiting to concluded needs outcome',
      'drop from waiting|in_hand to dropped needs why',
      'reopen from concluded|dropped to waiting needs how, why',
    ],
  },
  '_decl/unit/note': {
    parent: 'unit',
    name: 'note',
    description: 'a note of what was said, in front until it is put right, digested, or let go',
    minting: 'generated',
    fields: [
      'text: required line never',
      'said_by: optional line never',
      'about: optional line list',
      'puts_right: optional line never',
      'status: required line one-of in_front|put_right|digested|let_go',
      'left_why: optional line',
    ],
    moves: [
      'add from none to in_front needs text',
      'put right from in_front to put_right',
      'digest from in_front to digested',
      'let go from in_front to let_go needs why',
      'back from digested to in_front',
    ],
  },
  '_decl/unit/wait': {
    parent: 'unit',
    name: 'wait',
    description: 'a wait on what another person or a lane will bring back',
    minting: 'generated',
    fields: [
      'on: required line',
      'for: required line',
      'about: optional line list',
      'status: required line one-of open|arrived|let_go',
      'what: optional line',
      'read_at: optional line',
      'finding: optional line',
      'child: optional line never',
      'why: optional line',
    ],
    moves: [
      'on from none to open needs on, for',
      'arrived from open to arrived',
      'let go from open to let_go needs why',
    ],
  },
  '_decl/unit/finding': {
    parent: 'unit',
    name: 'finding',
    description: 'a finding that stands, is replaced, or is withdrawn',
    minting: 'given',
    fields: [
      'statement: required line',
      'said_by: optional line never',
      'reason: optional line',
      'ruled_out: optional line',
      'settled_in: optional line',
      'digests: optional line list',
      'status: required line one-of stands|replaced|withdrawn',
      'successor: optional line never',
      'withdrawn_why: optional line',
      'details: optional block',
      'original: optional block never',
    ],
    moves: [
      'settle from none to stands needs statement',
      'replace from stands to replaced needs successor',
      'withdraw from stands to withdrawn needs why',
    ],
  },
  '_decl/unit/entry': {
    parent: 'unit',
    name: 'entry',
    description: 'an old journal entry carried as it stood',
    minting: 'given',
    fields: [
      'what: required line never',
      'date: required line never',
      'period: optional line never',
      'group: optional line never',
      'thread: optional line never',
      'knowledge: optional line one-of true|false never',
      'rhythm: optional line never',
      'closes: optional line list never',
      'supersedes: optional line list never',
      'status: required line one-of in_front|digested|left',
      'left_why: optional line',
      'original: optional block never',
    ],
    moves: [
      'record from none to in_front|digested|left',
      'digest from in_front to digested',
      'let go from in_front to left needs why',
      'back from digested to in_front',
    ],
  },
  '_decl/unit/lane': {
    parent: 'unit',
    name: 'lane',
    description: 'one lane sent out from a unit, its brief, its report, and the scope it was handed from',
    minting: 'given',
    fields: [
      'brief: required block',
      'report: optional block',
      'handed_from: required line never',
      'original: optional block never',
    ],
    moves: [],
  },
  '_decl/unit/lane/journal': {
    parent: 'unit/lane',
    name: 'journal',
    description: "a lane's journal entry as it was written",
    minting: 'given',
    fields: [
      'what: required line never',
      'date: optional line never',
      'period: optional line never',
      'group: optional line never',
      'thread: optional line never',
      'original: optional block never',
    ],
    moves: [],
  },
};

// the unit namespace's declaration records, one file per container, so the new record commands
// parse their declarations on a fresh staged drawer
export function plantUnitDeclarations(sb: string): void {
  for (const [key, spec] of Object.entries(DECLS)) {
    const path = join(sb, RECORD_ROOT, `${key}.md`);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, declaration(spec));
  }
}

// one stored record raw at a key in the unit namespace
export function plantUnitRecord(sb: string, key: string, body: string): void {
  const path = join(sb, RECORD_ROOT, `${key}.md`);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, body);
}

// one stored record's bytes read back
export function readUnitRecord(sb: string, key: string): string {
  return readFileSync(join(sb, RECORD_ROOT, `${key}.md`), 'utf8');
}
