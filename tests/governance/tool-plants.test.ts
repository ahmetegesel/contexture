import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { RECORD_ROOT } from '../support/drawer';
import { coversStorage } from '../support/exec';
import {
  applyEdit,
  buildPlant,
  execute,
  BIN_A,
  BIN_B,
  H40_A,
  H40_B,
  H64_A,
  H64_B,
  insertAfter,
  maskRemoval,
  maskSpan,
  maskWiden,
  oneLine,
  posixCksum,
  proof,
  SOURCE,
  TODAY,
  writeCopy,
  writeDecoy,
  type Edit,
  type Plant,
  type PlantCall,
  type PlantWorker,
  type Reading,
  type TreeFiles,
} from './tool-plants';

// The compare tool's own plants: every detection the tool carries has a small logged pair and a
// reading as designed, and every plant reads red once its detection is taken out. The pairs are
// JSONL logs written here, one call or a handful, with the storage channel and the trees the
// detection needs; the real tool is the committed tests/support/compare-calls.ts, and the
// detection-out copy is that same source with one region changed (a mask object removed, a rule
// condition disabled, or a narrowed mask widened back to its old reach for the over-reach plants).
// A detection is located by its exact source anchor; a renamed or moved anchor refuses, so a
// detection cannot be renamed away and quietly keep its plant green.
//
// The narrow masks' two readings are the point of the amended proof: a carrier's byte reads clean
// under the narrow mask (the mask hides its own carrier), and a byte the old wide mask hid outside
// the carrier reads red under the narrow one and clean under a copy widened back to the old reach.

const worker = (calls: readonly PlantCall[], extra: Partial<PlantWorker> = {}): PlantWorker => ({ calls, ...extra });
const plant = (before: readonly PlantWorker[], after: readonly PlantWorker[], extra: { list?: string; tasks?: string } = {}): Plant => ({ before, after, ...extra });
const textPlant = (before: string, after: string, one: Partial<PlantCall> = {}, two: Partial<PlantCall> = {}): Plant =>
  plant([worker([{ stdout: before, ...one }])], [worker([{ stdout: after, ...one, ...two }])]);

type Want = 'clean' | 'on-list' | 'different' | 'stale' | 'refused';

function expectReading(r: Reading, want: Want, detail?: string): void {
  if (want === 'refused') {
    expect(r.code, `expected rc 2, got ${String(r.code)}: ${r.stderr}`).toBe(2);
    if (detail !== undefined) expect(r.stderr).toContain(detail);
    return;
  }
  if (want === 'clean') {
    expect(r.code, `expected clean rc 0, got ${String(r.code)}: ${r.stdout}${r.stderr}`).toBe(0);
    expect(r.stdout).toContain('clean:');
    return;
  }
  if (want === 'on-list') {
    expect(r.code, `expected on-list rc 0, got ${String(r.code)}: ${r.stdout}${r.stderr}`).toBe(0);
    expect(r.stdout).toContain('on list:');
    return;
  }
  if (want === 'different') {
    expect(r.code, `expected red rc 1, got ${String(r.code)}: ${r.stdout}${r.stderr}`).toBe(1);
    expect(r.stdout).toContain('different:');
    return;
  }
  expect(r.code, `expected stale rc 1, got ${String(r.code)}: ${r.stdout}${r.stderr}`).toBe(1);
  expect(r.stdout).toContain('stale rows:');
}

interface PlantCase {
  name: string;
  plant: Plant;
  real: Want;
  detail?: string;
  removal?: Edit;
  removed?: Want;
  widen?: Edit;
}

const maskCase = (name: string, pair: Plant): PlantCase => ({ name: `mask: ${name}`, plant: pair, real: 'clean', removal: maskRemoval(SOURCE, name), removed: 'different' });

// the five narrowed masks' over-reach plants: the byte the old wide mask hid outside its carrier,
// read red under the narrow mask and clean under a copy widened back to the old reach
const narrowCases: readonly PlantCase[] = [
  {
    name: 'narrow: the store id mask leaves a dated slug\'s word compared',
    plant: textPlant('recorded entry: 2026-12-10-start-nudge-completed\n', 'recorded entry: 2026-12-10-stark-nudge-completed\n'),
    real: 'different',
    widen: maskWiden(SOURCE, 'store-and-docs-generated-ids', '(?![a-z0-9_-])', ''),
  },
  {
    name: 'narrow: the 40 hex mask leaves a plain hash in prose compared',
    plant: textPlant(`marker ${H40_A}\n`, `marker ${H40_B}\n`),
    real: 'different',
    widen: maskWiden(SOURCE, 'git-hashes-a-tests-own-setup-makes', "apply: atCarrier(/\\b[0-9a-f]{40}\\b/g, GIT_HASH_CARRIERS, '<git-hash>'),", "apply: pattern(/\\b[0-9a-f]{40}\\b/g, '<git-hash>'),"),
  },
  {
    name: 'narrow: the 64 hex mask leaves a fingerprint compared',
    plant: textPlant(`fingerprint: ${H64_A}\n`, `fingerprint: ${H64_B}\n`),
    real: 'different',
    widen: maskWiden(SOURCE, 'the-archive-pin-a-test-rebuilds', "apply: atCarrier(/(?<![0-9a-f])[0-9a-f]{64}\\b/g, ARCHIVE_PIN_CARRIERS, '<pin>'),", "apply: pattern(/(?<![0-9a-f])[0-9a-f]{64}\\b/g, '<pin>'),"),
  },
  {
    name: 'narrow: the ten digit mask leaves a file size compared',
    plant: textPlant('-rw-r--r-- 1 u g 1610612736 Jan 1 00:00 big\n', '-rw-r--r-- 1 u g 1610612737 Jan 1 00:00 big\n'),
    real: 'different',
    widen: maskWiden(SOURCE, 'the-local-date-and-the-epoch-second', 'apply: (text, side) => maskDateAndEpoch(text, side),', "apply: (text, side) => ({ text: text.replace(/\\b1[6-9]\\d{8}(?:-\\d+)*\\b/g, '<epoch>'), spans: 1 }),"),
  },
  {
    name: 'narrow: the digits only rule leaves a stored note compared',
    plant: plant(
      [worker([{ stdout: 'one call\n', trees: { after: { [`${RECORD_ROOT}/u1/notes.txt`]: '12345\n' } } }])],
      [worker([{ stdout: 'one call\n', trees: { after: { [`${RECORD_ROOT}/u1/notes.txt`]: '12346\n' } } }])],
    ),
    real: 'different',
    widen: oneLine(SOURCE, 'the digits-only pid slot', 'const text = digitsArePids ? raw.replace(/\\d+/g, \'<pid>\') : maskText(raw, side, CONTENT_MASKS);', 'const text = /^\\d+\\s*$/.test(raw) || digitsArePids ? raw.replace(/\\d+/g, \'<pid>\') : maskText(raw, side, CONTENT_MASKS);'),
  },
];

// the payload the suite places: a tree line at the anchor's path, its content hash the build's
const payloadTree = (content: string): TreeFiles => ({ '.contexture/ctx': { content, mode: '755' } });
const payloadCase = (): Plant => {
  const one = 'PAYLOAD-A\n';
  const two = 'PAYLOAD-B\n';
  return plant(
    [worker([{ stdout: 'same\n', trees: { after: payloadTree(one) } }])],
    [worker([{ stdout: 'same\n', trees: { after: payloadTree(two) } }])],
  );
};

// the installer's record line: its cksum is the payload bytes' own, so each side masks its line
const installerCase = (): Plant => {
  const one = 'PAYLOAD-A\n';
  const two = 'PAYLOAD-B\n';
  const line = (content: string): string => `file rwxr-xr-x ${posixCksum(Buffer.from(content, 'latin1'))} .contexture/extensions/pkg/bin/ctx\n`;
  return plant(
    [worker([{ stdout: line(one), trees: { after: payloadTree(one) } }])],
    [worker([{ stdout: line(two), trees: { after: payloadTree(two) } }])],
  );
};

// the TERM window: one get inside the store faults case's accepted set (OLD and the big pair)
const big = 'x'.repeat(4 << 20);
const termCase = (): Plant =>
  plant(
    [worker([{ fixture: 'docs-store-posix', args: ['store.get', 'docs', 'workspace/x'], stdout: 'old x\n', storage: [] }])],
    [worker([{ fixture: 'docs-store-posix', args: ['store.get', 'docs', 'workspace/x'], stdout: big, storage: [] }])],
  );

// the init stage's printed length: the stage name carries the product pid, whose digit count moves
// the printed number; the masked path and every other byte agree
const initCase = (): Plant =>
  plant(
    [worker([{ pid: 123, stderr: 'the init stage /run/one/work/init.123.0 is 270 characters, past the child-start limit of 259\n' }], { root: '/run/one' })],
    [worker([{ pid: 12345, stderr: 'the init stage /run/one/work/init.12345.0 is 272 characters, past the child-start limit of 259\n' }], { root: '/run/one' })],
  );

// the migration backup's printed length: the backup path carries the product pid inside the
// migrate-<stamp> name the stamp mask hides, so the printed number moves with the pid's digit
// count; the masked path and every other byte agree, and 269 - 4 = 270 - 5 = 265
const migrateLine = (pid: number, length: number): string =>
  `the migration's backup /run/one/work/.contexture/backups/migrate-20261212-123456-${pid} is ${length} characters, past the child-start limit of 259\n`;
const migrateCase = (): Plant =>
  plant(
    [worker([{ pid: 1234, stderr: migrateLine(1234, 269) }], { root: '/run/one' })],
    [worker([{ pid: 12345, stderr: migrateLine(12345, 270) }], { root: '/run/one' })],
  );

// the rule's null check: a number that moves by more than the pid's digit difference stays red
const migrateChangedCase = (): Plant =>
  plant(
    [worker([{ pid: 1234, stderr: migrateLine(1234, 269) }], { root: '/run/one' })],
    [worker([{ pid: 12345, stderr: migrateLine(12345, 271) }], { root: '/run/one' })],
  );

// the data helper's named pair: the drawer's own resolver under the sandbox, exactly as
// tests/support/data.ts names them and as the launch log tokenizes them
const DATA_HELPER_ENV = { CTX_STORE_ROOT: '<sandbox>', CTX_STORE_RESOLVER: '<sandbox>/.contexture/storage/scripts/driver-resolver' };

const checkA = [
  'pass live install',
  'pass command help',
  'pass hooks at their points',
  'pass filter sample',
  'pass data outside ctx _data',
  'pass uninstall leaves no file',
  'pass kept data on reinstall',
  'extension check: .: pass (7 checks)',
  '',
].join('\n');
const checkB = [
  'fail live install: the install failed: ',
  'pass command help',
  'pass hooks at their points',
  'pass filter sample',
  'pass data outside ctx _data',
  'pass uninstall leaves no file',
  'pass kept data on reinstall',
  'extension check: .: fail (1 of 7 checks)',
  '',
].join('\n');
const loadCase = (): Plant =>
  plant(
    [worker([{ fixture: 'authoring-check-abc123', stdout: checkA, code: 0 }])],
    [worker([{ fixture: 'authoring-check-abc123', stdout: checkB, code: 1 }])],
  );

// the ideas race: four adds of one id and the three moves of one raced id, one winner a side; the
// loser's refusal names the winner's status, so the two sides' answer multisets differ and only
// the case's rule settles them
const IDEAS_RAISED = "ideas add: error: key 'same' already exists in namespace 'ideas' (ERR_ENTITY_EXISTS)\n";
const moveLine = (verb: 'pick' | 'drop', status: 'PICKED' | 'DROPPED'): string =>
  `ideas ${verb}: error: idea 'raced-1' is ${status}; ${verb} moves only from OPEN (ERR_INVALID_TRANSITION)\n`;
const addWinner = (writer: number): PlantCall => ({ fixture: 'ideas-posix', args: ['ideas', 'add', 'same', `--what=writer ${writer}`], stdout: 'same\n', storage: ['store.cond'] });
const addLoser = (writer: number): PlantCall => ({ fixture: 'ideas-posix', args: ['ideas', 'add', 'same', `--what=writer ${writer}`], code: 1, stderr: IDEAS_RAISED, storage: ['store.cond'] });
const pickCall = (role: 'demo' | 'other', winner: boolean, status: 'PICKED' | 'DROPPED'): PlantCall => ({
  fixture: 'ideas-posix',
  args: ['ideas', 'pick', 'raced-1', `--by=${role}`],
  ...(winner ? { stdout: 'raced-1\n', storage: ['store.get', 'store.get', 'store.cond'] } : { code: 1, stderr: moveLine('pick', status), storage: ['store.get', 'store.get'] }),
});
const dropCall = (winner: boolean, status: 'PICKED' | 'DROPPED'): PlantCall => ({
  fixture: 'ideas-posix',
  args: ['ideas', 'drop', 'raced-1', '--reason=r'],
  ...(winner ? { stdout: 'raced-1\n', storage: ['store.get', 'store.get', 'store.cond'] } : { code: 1, stderr: moveLine('drop', status), storage: ['store.get', 'store.get'] }),
});
const ideasCalls = (winner: 'demo' | 'drop'): PlantCall[] => {
  const status: 'PICKED' | 'DROPPED' = winner === 'demo' ? 'PICKED' : 'DROPPED';
  return [
    addWinner(winner === 'demo' ? 1 : 2),
    addLoser(winner === 'demo' ? 2 : 1),
    addLoser(3),
    addLoser(4),
    pickCall('demo', winner === 'demo', status),
    pickCall('other', false, status),
    dropCall(winner === 'drop', status),
  ];
};
const ideasCase = (): Plant => plant([worker(ideasCalls('demo'))], [worker(ideasCalls('drop'))]);

// the ideas race's stored record: the rewrite's bytes are one of the case's own outcomes
const ideaRecord = (kind: 'PICKED' | 'DROPPED'): string =>
  kind === 'PICKED' ? `what ::\n  r\nstatus: "PICKED"\ndumped: "${TODAY}"\npicked_by: "demo"\n` : `what ::\n  r\nstatus: "DROPPED"\ndumped: "${TODAY}"\nreason: "r"\n`;
// the tree line's content hash is the tool's masked content, the date mask's <date> in it
const ideaTree = (raw: string): TreeFiles => ({ '.contexture/ideas/raced-1': raw });
const ideasTreeCase = (): Plant =>
  plant(
    [worker([{ fixture: 'ideas-posix', stdout: 'same\n', trees: { after: ideaTree(ideaRecord('PICKED')) } }])],
    [worker([{ fixture: 'ideas-posix', stdout: 'same\n', trees: { after: ideaTree(ideaRecord('DROPPED')) } }])],
  );

// a store answer's value_b64 carrier: the encoded text is a record entry whose slug carries an
// epoch second inside the date and epoch mask's own chain, as a store.scan answer's journal does
const encoded = (text: string): string => Buffer.from(text, 'latin1').toString('base64');
const encodedEntry = (epoch: number, body = 'a body'): string =>
  `{"namespace":"unit","items":[{"key":"demo/entry","value_b64":"${encoded(`@entry ${TODAY}-event-${epoch}\nWHAT: "${body}"\n`)}"}]}\n`;

// the resolver's two refusal lines that echo the pid a test handed in: move-release's line and
// move-freeze's line, each carrying the number the test's own worker or its exited child had
const pidRefusal = (pid: number): string =>
  `the storage moving freeze is not held by pid '${pid}'\nthe holder pid '${pid}' names no live process\n`;

const CASES: readonly PlantCase[] = [
  // the masks: each carrier byte differs, the real tool hides it, and the mask removed reads red
  maskCase('sandbox-and-run-root-paths', textPlant('root /run/before/work\n', 'root /run/after/work\n')),
  maskCase('store-and-docs-generated-ids', textPlant('notes/2026-12-10-qwoth\n', 'notes/2026-12-10-qwotz\n')),
  maskCase('the-law-layer-source-checksum', textPlant('layer sources 3776152276-50305; end\n', 'layer sources 3776152276-18946; end\n')),
  maskCase('the-local-date-and-the-epoch-second', textPlant('@entry 2026-12-10-event-1796936030-1\n', '@entry 2026-12-10-event-1796936031-1\n')),
  {
    // the mask's third sub-pattern: a stamp's local time (a migrate resume line's <date>T HH:MM:SS)
    name: 'mask: the local date mask hides a stamp\'s HH:MM:SS',
    plant: textPlant('migrate resume 2026-12-10T12:34:56 next\n', 'migrate resume 2026-12-10T12:34:57 next\n'),
    real: 'clean',
    removal: oneLine(SOURCE, 'the local time sub-pattern', "const time = pattern(/(?<![\\d:])\\d{2}:\\d{2}:\\d{2}\\b/g, '<time>')(epoch);", 'const time = { text: epoch, spans: 0 };'),
    removed: 'different',
  },
  {
    // the encoded carrier: only a value_b64 field is decoded, and the date and epoch mask's own
    // function runs on the decoded record text, so two runs' epochs inside the encoded slug pair
    name: 'mask: the-epoch-inside-an-encoded-value',
    plant: textPlant(encodedEntry(1797133843), encodedEntry(1797135423)),
    real: 'clean',
    removal: maskRemoval(SOURCE, 'the-epoch-inside-an-encoded-value'),
    removed: 'different',
  },
  {
    // the rule's reach: a changed byte inside the decoded value reads red with the rule on
    name: 'rule: the epoch inside an encoded value leaves a changed decoded byte compared',
    plant: textPlant(encodedEntry(1797133843, 'a body'), encodedEntry(1797133843, 'a bodY')),
    real: 'different',
  },
  {
    // the carrier's edge: a base64 value under another field name is not decoded, so its epoch
    // difference stays compared
    name: 'narrow: the epoch rule leaves another field\'s base64 compared',
    plant: textPlant(
      `{"blob_b64":"${encoded(`@entry ${TODAY}-event-1797133843\nWHAT: "a body"\n`)}"}\n`,
      `{"blob_b64":"${encoded(`@entry ${TODAY}-event-1797135423\nWHAT: "a body"\n`)}"}\n`,
    ),
    real: 'different',
  },
  maskCase('the-process-id-in-scratch-locks-undo-and-backup-stamps', textPlant('scratch verb.1234.1796936018\n', 'scratch verb.1235.1796936018\n')),
  {
    // the test's own pid in the resolver's two refusal lines: the numbers are the test worker's
    // own or a child's it let exit, never the product's, so only these carriers hide them
    name: 'mask: the-test-process-id-echoed',
    plant: textPlant('same\n', 'same\n', { stderr: pidRefusal(10693) }, { stderr: pidRefusal(62632) }),
    real: 'clean',
    removal: maskRemoval(SOURCE, 'the-test-process-id-echoed'),
    removed: 'different',
  },
  {
    // the rule's edge: a bare number outside the two refusal lines stays compared
    name: 'narrow: the test process id rule leaves a bare number compared',
    plant: textPlant('same\n', 'same\n', { stderr: 'a worker 10693 reported\n' }, { stderr: 'a worker 62632 reported\n' }),
    real: 'different',
  },
  {
    // the rule's reach: a changed byte of the refusal around the masked pid reads red with it
    name: 'rule: the test process id rule leaves the refusal wording compared',
    plant: textPlant(
      'same\n',
      'same\n',
      { stderr: "the holder pid '10739' names no live process\n" },
      { stderr: "the holder pid '62679' names a live process\n" },
    ),
    real: 'different',
  },
  maskCase('file-times-stored-by-the-code-graph', textPlant('{"mtime": 1796865395.6210485}\n', '{"mtime": 1796865395.6210486}\n')),
  maskCase('git-hashes-a-tests-own-setup-makes', textPlant(`cached: ${H40_A}\n`, `cached: ${H40_B}\n`)),
  maskCase('the-ephemeral-loopback-port-a-tests-server-binds', textPlant('server 127.0.0.1:54321 ready\n', 'server 127.0.0.1:54322 ready\n')),
  maskCase('the-archive-pin-a-test-rebuilds', textPlant(`pin=${H64_A}\n`, `pin=${H64_B}\n`)),
  maskCase('the-archive-length-a-test-builds', textPlant('archive: 1234 bytes\n', 'archive: 1240 bytes\n')),
  {
    name: 'mask: the-installer-record-line-of-a-placed-payload',
    plant: installerCase(),
    real: 'clean',
    removal: maskRemoval(SOURCE, 'the-installer-record-line-of-a-placed-payload'),
    removed: 'different',
  },
  {
    name: 'mask: the-store-write-temp-tail',
    plant: plant(
      [worker([{ stdout: 'same\n', trees: { after: { '.contexture/notes/.keyAbCd12': 'same\n' } } }])],
      [worker([{ stdout: 'same\n', trees: { after: { '.contexture/notes/.keyXyZ789': 'same\n' } } }])],
    ),
    real: 'clean',
    removal: maskRemoval(SOURCE, 'the-store-write-temp-tail'),
    removed: 'different',
  },
  {
    // the race body's skip is the detection; the RACE_MASKS entry only counts it
    name: 'mask: the-data-cond-race-winners-body',
    plant: plant(
      [worker([{ fixture: 'data-cond-race-posix', stdout: 'same\n', trees: { before: { '.contexture/notes/r1': 'old\n' }, after: { '.contexture/notes/r1': 'new\n' } } }])],
      [worker([{ fixture: 'data-cond-race-posix', stdout: 'same\n', trees: { before: { '.contexture/notes/r1': 'old\n' }, after: { '.contexture/notes/r1': 'other\n' } } }])],
    ),
    real: 'clean',
    removal: oneLine(SOURCE, 'the data-cond race body', 'if (raceBody(call, p)) {', 'if (false) {'),
    removed: 'different',
  },
  {
    name: 'rule: the placed payload binary\'s bytes are the build\'s',
    plant: payloadCase(),
    real: 'clean',
    removal: oneLine(SOURCE, 'the placed payload binary', 'if (/^[0-9a-f]{40}$/.test(tail) && side.payload.has(tail)) {', 'if (false) {'),
    removed: 'different',
  },

  ...narrowCases,

  // the race rules
  {
    name: 'rule: the store faults TERM window',
    plant: termCase(),
    real: 'clean',
    removal: oneLine(SOURCE, 'the TERM window', 'termState(diff.before) && termState(diff.after)', 'false'),
    removed: 'different',
  },
  {
    name: 'rule: the init stage\'s printed length',
    plant: initCase(),
    real: 'clean',
    removal: insertAfter(SOURCE, 'the printed path lengths', 'function longPathLength(one: Entry, two: Entry): boolean {', '\n  return false;'),
    removed: 'different',
  },
  {
    name: 'rule: the migration backup\'s printed length',
    plant: migrateCase(),
    real: 'clean',
    removal: insertAfter(SOURCE, 'the printed path lengths', 'function longPathLength(one: Entry, two: Entry): boolean {', '\n  return false;'),
    removed: 'different',
  },
  {
    name: 'rule: the migration backup\'s printed length leaves a changed number compared',
    plant: migrateChangedCase(),
    real: 'different',
  },
  {
    name: 'rule: the authoring check\'s live install under load',
    plant: loadCase(),
    real: 'clean',
    removal: oneLine(SOURCE, 'the live check load flake', 'loadTriggers.set(diff.before.fixture, diff.before.args);', 'void diff;'),
    removed: 'different',
  },
  {
    name: 'rule: the ideas race\'s calls',
    plant: ideasCase(),
    real: 'clean',
    removal: oneLine(SOURCE, 'the ideas race calls', "if (diff.kind === 'differ' && diff.before !== null && diff.after !== null && leftIdeas && rightIdeas) {", 'if (false) {'),
    removed: 'different',
  },
  {
    name: 'rule: the ideas race\'s stored record',
    plant: ideasTreeCase(),
    real: 'clean',
    removal: oneLine(SOURCE, 'the ideas race trees', "if (fixture !== 'ideas-posix') return false;", 'return false;'),
    removed: 'different',
  },

  // the storage channel
  {
    name: 'rule: the storage channel',
    plant: textPlant('same\n', 'same\n', { storage: ['store.get', 'store.batch 1'] }, { storage: ['store.get', 'store.get', 'store.batch 1'] }),
    real: 'different',
    removal: oneLine(SOURCE, 'the storage channel', "storage: call.storage === null ? '<not covered>' : call.storage.join('\\n'),", "storage: '<not covered>',"),
    removed: 'clean',
  },
  {
    // the data helper names the drawer's own resolver and the sandbox as its root, so its calls are
    // covered like a plain call's: a planted extra store.get on one of them reads red, while the
    // two excluded edges, a call naming a resolver and one naming a root of another kind, carry no
    // storage line on either side and add no difference
    name: 'rule: the storage channel compares a data-helper call\'s lines',
    plant: plant(
      [
        worker([
          { args: ['unit', 'list', '--data'], env: DATA_HELPER_ENV, stdout: 'same\n', storage: ['store.get', 'store.batch 1'] },
          { args: ['unit', 'list', '--own'], env: { CTX_STORE_RESOLVER: '<sandbox>/own-resolver' }, stdout: 'left alone\n', storage: null },
          { args: ['unit', 'list', '--root'], env: { CTX_STORE_ROOT: '<sandbox>/elsewhere' }, stdout: 'left alone\n', storage: null },
        ]),
      ],
      [
        worker([
          { args: ['unit', 'list', '--data'], env: DATA_HELPER_ENV, stdout: 'same\n', storage: ['store.get', 'store.get', 'store.batch 1'] },
          { args: ['unit', 'list', '--own'], env: { CTX_STORE_RESOLVER: '<sandbox>/own-resolver' }, stdout: 'left alone\n', storage: null },
          { args: ['unit', 'list', '--root'], env: { CTX_STORE_ROOT: '<sandbox>/elsewhere' }, stdout: 'left alone\n', storage: null },
        ]),
      ],
    ),
    real: 'different',
    removal: oneLine(SOURCE, 'the storage channel', "storage: call.storage === null ? '<not covered>' : call.storage.join('\\n'),", "storage: '<not covered>',"),
    removed: 'clean',
  },
  {
    // an exact storage row names the whole after sequence with \n escapes: it claims only the
    // equal sequence, and taking the exact branch out leaves the raw `exact:` cell unmatched
    name: 'rule: an exact storage row claims its exact after sequence',
    plant: plant(
      [worker([{ stdout: 'same\n', storage: ['store.get', 'store.get', 'store.list', 'store.get', 'store.get'] }])],
      [worker([{ stdout: 'same\n', storage: ['store.get', 'store.get', 'store.list', 'store.get'] }])],
      { list: '*\tstorage\texact:store.get\\nstore.get\\nstore.list\\nstore.get\tan exact sequence\tplant-task\n' },
    ),
    real: 'on-list',
    removal: oneLine(
      SOURCE,
      'the exact storage sequence',
      "    if (channel === 'storage' && row.expected.startsWith('exact:')) return value === decodeStorageSequence(row.expected.slice('exact:'.length));",
      '',
    ),
    removed: 'different',
  },
  {
    // the exact row's sequence is shorter than the after channel: a substring row would claim
    // store.list in it, but the exact row refuses the extra store.get and the difference stays read
    name: 'rule: an exact storage row refuses a changed sequence a substring row would claim',
    plant: plant(
      [worker([{ stdout: 'same\n', storage: ['store.get', 'store.list'] }])],
      [worker([{ stdout: 'same\n', storage: ['store.get', 'store.list', 'store.get'] }])],
      { list: '*\tstorage\texact:store.get\\nstore.list\ta changed sequence\tplant-task\n' },
    ),
    real: 'different',
    removal: oneLine(
      SOURCE,
      'the exact storage sequence',
      "if (channel === 'storage' && row.expected.startsWith('exact:')) return value === decodeStorageSequence(row.expected.slice('exact:'.length));",
      "if (channel === 'storage' && row.expected.startsWith('exact:')) return value.includes(decodeStorageSequence(row.expected.slice('exact:'.length)));",
    ),
    removed: 'on-list',
  },
  {
    // a plain storage row still claims by substring: store.list in the longer after channel
    // matches, and taking the includes out for equality leaves it unexplained
    name: 'rule: a plain storage row still claims by substring',
    plant: plant(
      [worker([{ stdout: 'same\n', storage: ['store.list'] }])],
      [worker([{ stdout: 'same\n', storage: ['store.get', 'store.list'] }])],
      { list: '*\tstorage\tstore.list\ta substring row\tplant-task\n' },
    ),
    real: 'on-list',
    removal: oneLine(SOURCE, 'the plain storage substring', 'return value.includes(row.expected);', 'return value === row.expected;'),
    removed: 'different',
  },
  {
    // the null check of the excluded edges alone: a call that names a resolver and one that names
    // a root of another kind are left out of the channel, both sides read <not covered>, and the
    // pair is clean; the launch log's own exclusion is counted by the twin, not by this row
    name: 'rule: a call naming a resolver or a root of another kind pairs as not covered',
    plant: plant(
      [
        worker([
          { args: ['unit', 'list', '--own'], env: { CTX_STORE_RESOLVER: '<sandbox>/own-resolver' }, stdout: 'left alone\n', storage: null },
          { args: ['unit', 'list', '--root'], env: { CTX_STORE_ROOT: '<sandbox>/elsewhere' }, stdout: 'left alone\n', storage: null },
        ]),
      ],
      [
        worker([
          { args: ['unit', 'list', '--own'], env: { CTX_STORE_RESOLVER: '<sandbox>/own-resolver' }, stdout: 'left alone\n', storage: null },
          { args: ['unit', 'list', '--root'], env: { CTX_STORE_ROOT: '<sandbox>/elsewhere' }, stdout: 'left alone\n', storage: null },
        ]),
      ],
    ),
    real: 'clean',
  },

  // the pairing
  {
    name: 'pairing: the set identity carries the folder',
    plant: textPlant('same\n', 'same\n', { folder: 'work/a' }, { folder: 'work/b' }),
    real: 'different',
    removal: oneLine(SOURCE, 'the set identity folder', 'const identity = [fixtureKey(call.fixture), call.folder, maskText(call.cmd, run.side, MASKS), maskedArgs];', 'const identity = [fixtureKey(call.fixture), maskText(call.cmd, run.side, MASKS), maskedArgs];'),
    removed: 'clean',
  },
  {
    name: 'pairing: the bucket multiset settles a swapped race',
    plant: plant(
      [worker([{ args: ['unit', 'list', '--a'], stdout: 'X\n' }, { args: ['unit', 'list', '--b'], stdout: 'Y\n' }])],
      [worker([{ args: ['unit', 'list', '--a'], stdout: 'Y\n' }, { args: ['unit', 'list', '--b'], stdout: 'X\n' }])],
    ),
    real: 'clean',
    removal: oneLine(SOURCE, 'the bucket race', 'if (!sameMultiset(bucket)) continue;', 'if (true) continue;'),
    removed: 'different',
  },
  {
    name: 'pairing: the input permutation pairs a swapped writer',
    plant: plant(
      [worker([{ args: ['unit', 'list', '--x'], stdin: 'AAAA', stdout: 'X\n' }, { args: ['unit', 'list', '--x'], stdin: 'BBBB', stdout: 'Y\n' }])],
      [worker([{ args: ['unit', 'list', '--x'], stdin: 'AAAA', stdout: 'Y\n' }, { args: ['unit', 'list', '--x'], stdin: 'BBBB', stdout: 'X\n' }])],
    ),
    real: 'clean',
    removal: oneLine(SOURCE, 'the input permutation', 'permuted.add(args);', 'void args;'),
    removed: 'different',
  },
  {
    name: 'pairing: the stored bytes compare per fixture, not per call',
    plant: plant(
      [
        worker([
          { args: ['unit', 'list', '--a'], stdout: 'same\n', trees: { after: { 'work/x.txt': 'X\n' } } },
          { args: ['unit', 'list', '--b'], stdout: 'same\n' },
        ]),
      ],
      [
        worker([
          { args: ['unit', 'list', '--a'], stdout: 'same\n' },
          { args: ['unit', 'list', '--b'], stdout: 'same\n', trees: { after: { 'work/x.txt': 'X\n' } } },
        ]),
      ],
    ),
    real: 'clean',
    removal: oneLine(
      SOURCE,
      'the tree set per fixture',
      '      let group = map.get(entry.fixture);\n      if (group === undefined) {\n        group = new Map();\n        map.set(entry.fixture, group);\n      }',
      '      let group = map.get(entry.key);\n      if (group === undefined) {\n        group = new Map();\n        map.set(entry.key, group);\n      }',
    ),
    removed: 'different',
  },
  {
    name: 'pairing: a wrapped command\'s line order',
    plant: textPlant('one\ntwo\n', 'two\none\n', { args: ['run', 'find', '.'] }),
    real: 'clean',
    removal: oneLine(SOURCE, 'the wrapped line order', 'sameLines(one.channels[channel], best.channels[channel])', 'false'),
    removed: 'different',
  },

  // the skips and shape rules
  {
    name: 'shape: a fixture\'s own sandbox name in prose',
    plant: textPlant('ran in probe-abc123\n', 'ran in probe-def456\n', { fixture: 'probe' }),
    real: 'clean',
    removal: oneLine(SOURCE, 'the fixture name', "    const masked = maskText(bytes, run.side, MASKS);\n    const namedFixture = fixtureName(masked, call.fixture);", "    const masked = maskText(bytes, run.side, MASKS);\n    const namedFixture = { text: masked, spans: 0 };"),
    removed: 'different',
  },
  {
    name: 'shape: a sandbox name the call\'s own arguments carry',
    plant: textPlant('pkg-abc123\n', 'pkg-def456\n', { args: ['--from=<run>/pkg-abc123'] }, { args: ['--from=<run>/pkg-def456'] }),
    real: 'clean',
    removal: oneLine(SOURCE, 'the named sandboxes', 'const namedSandbox = maskNames(namedFixture.text, names);', 'const namedSandbox = { text: namedFixture.text, spans: 0 };'),
    removed: 'different',
  },
  {
    name: 'shape: a fixture label\'s clone tail',
    plant: plant(
      [worker([{ fixture: 'probe-abc123-clone-target', stdout: 'same\n', trees: { after: { 'work/x.txt': 'same\n' } } }])],
      [worker([{ fixture: 'probe-def456-clone-target', stdout: 'same\n', trees: { after: { 'work/x.txt': 'same\n' } } }])],
    ),
    real: 'clean',
    removal: insertAfter(SOURCE, 'the fixture key', 'function fixtureKey(fixture: string | null): string | null {', '\n  return fixture;'),
    removed: 'different',
  },
  {
    name: 'shape: a nested runner\'s timings',
    plant: textPlant('Tests 10 passed (20ms)\n', 'Tests 10 passed (35ms)\n', { cmd: 'vitest', args: ['run'] }),
    real: 'clean',
    removal: insertAfter(SOURCE, 'the runner timings', 'function runnerTimings(text: string): string {', '\n  return text;'),
    removed: 'different',
  },
  {
    name: 'skip: a test\'s own git state',
    plant: plant(
      [worker([{ stdout: 'same\n', trees: { after: { 'work/.git/index': 'one' } } }])],
      [worker([{ stdout: 'same\n', trees: { after: { 'work/.git/index': 'two' } } }])],
    ),
    real: 'clean',
    removal: oneLine(SOURCE, 'the git state skip', 'const skip = (p: string): boolean => gitState(p) || (nestedRunner(call) && runnerState(p)) || testArtifact(p);', 'const skip = (p: string): boolean => (nestedRunner(call) && runnerState(p)) || testArtifact(p);'),
    removed: 'different',
  },
  {
    name: 'skip: a nested runner\'s own cache and report',
    plant: plant(
      [worker([{ cmd: 'vitest', args: ['run'], stdout: 'same\n', trees: { after: { 'work/report.json': 'one' } } }])],
      [worker([{ cmd: 'vitest', args: ['run'], stdout: 'same\n', trees: { after: { 'work/report.json': 'two' } } }])],
    ),
    real: 'clean',
    removal: oneLine(SOURCE, 'the runner state skip', 'const skip = (p: string): boolean => gitState(p) || (nestedRunner(call) && runnerState(p)) || testArtifact(p);', 'const skip = (p: string): boolean => gitState(p) || testArtifact(p);'),
    removed: 'different',
  },
  {
    name: 'skip: a fixture\'s own observation file',
    plant: plant(
      [worker([{ stdout: 'same\n', trees: { after: { 'work/marker.log': 'one' } } }])],
      [worker([{ stdout: 'same\n', trees: { after: { 'work/marker.log': 'two' } } }])],
    ),
    real: 'clean',
    removal: oneLine(SOURCE, 'the test artifact skip', 'const skip = (p: string): boolean => gitState(p) || (nestedRunner(call) && runnerState(p)) || testArtifact(p);', 'const skip = (p: string): boolean => gitState(p) || (nestedRunner(call) && runnerState(p));'),
    removed: 'different',
  },
  {
    name: 'shape: the installer\'s numbered stage backup',
    plant: plant(
      [worker([{ stdout: 'same\n', trees: { after: { 'work/.stage.123/backup/bak.1': 'same\n' } } }])],
      [worker([{ stdout: 'same\n', trees: { after: { 'work/.stage.999/backup/bak.2': 'same\n' } } }])],
    ),
    real: 'clean',
    removal: oneLine(SOURCE, 'the stage path', "return stagePath(p) ? masked.replace(/(\\/backup\\/bak\\.)\\d+$/, '$1<n>') : masked;", 'return masked;'),
    removed: 'different',
  },
  {
    name: 'shape: a file whose name holds a process id',
    plant: plant(
      [worker([{ stdout: 'same\n', trees: { after: { [`${RECORD_ROOT}/u1/.lock/pid`]: '123\n' } } }])],
      [worker([{ stdout: 'same\n', trees: { after: { [`${RECORD_ROOT}/u1/.lock/pid`]: '124\n' } } }])],
    ),
    real: 'clean',
    removal: insertAfter(SOURCE, 'the pid file rule', 'const pidFile = (p: string): boolean => {', '\n  return false;'),
    removed: 'different',
  },

  // the header's refusals and the log's own refusals
  {
    // the binary path token: each side's calls carry a different build's real path, and the tool
    // replaces its own side's header path, so a second build of one commit pairs. The header's
    // hash and commit stay compared: the token never hides which product either side ran
    name: 'header: the binary path token pairs a second build of one commit',
    plant: plant(
      [worker([{ cmd: '/builds/one/ctx', args: ['unit', 'list'], stdout: 'same\n' }], { binary: '/builds/one/ctx', hash: BIN_A, commit: 'aaaaaaa' })],
      [worker([{ cmd: '/builds/two/ctx', args: ['unit', 'list'], stdout: 'same\n' }], { binary: '/builds/two/ctx', hash: BIN_A, commit: 'aaaaaaa' })],
    ),
    real: 'clean',
    removal: insertAfter(SOURCE, 'the binary path token', 'function binaryToken(text: string, binary: string): string {', '\n  return text;'),
    removed: 'different',
  },
  {
    name: 'header: the binary path token leaves a changed commit reading',
    plant: plant(
      [worker([{ cmd: '/builds/one/ctx', args: ['unit', 'list'], stdout: 'same\n' }], { binary: '/builds/one/ctx', hash: BIN_A, commit: 'aaaaaaa' })],
      [worker([{ cmd: '/builds/two/ctx', args: ['unit', 'list'], stdout: 'same\n' }], { binary: '/builds/two/ctx', hash: BIN_A, commit: 'bbbbbbb' })],
    ),
    real: 'refused',
    detail: 'two commits',
    removal: oneLine(SOURCE, 'the two-commits header refusal', 'if (pairCommits.size === 2 && pairHashes.size === 1) {', 'if (false) {'),
    removed: 'clean',
  },
  {
    name: 'header: two commits and one binary is refused',
    plant: plant([worker([], { hash: 'a'.repeat(64), commit: 'aaaaaaa' })], [worker([], { hash: 'a'.repeat(64), commit: 'bbbbbbb' })]),
    real: 'refused',
    detail: 'two commits',
    removal: oneLine(SOURCE, 'the two-commits header refusal', 'if (pairCommits.size === 2 && pairHashes.size === 1) {', 'if (false) {'),
    removed: 'clean',
  },
  {
    name: 'header: one side runs one product',
    plant: plant(
      [worker([], { binary: 'target/release/one', hash: 'a'.repeat(64), commit: 'aaaaaaa' }), worker([], { binary: 'target/release/two', hash: 'a'.repeat(64), commit: 'aaaaaaa' })],
      [worker([], { binary: 'target/release/ctx', hash: 'b'.repeat(64), commit: 'bbbbbbb' })],
    ),
    real: 'refused',
    detail: 'one side runs one product',
    removal: oneLine(SOURCE, 'the one-product refusal', 'if (binaries.length !== 1) {', 'if (false) {'),
    removed: 'clean',
  },
  {
    name: 'header: a damaged log line is refused',
    plant: plant([worker([{ broken: 'stdout' }])], [worker([{ broken: 'stdout' }])]),
    real: 'refused',
    detail: 'unreadable',
    removal: oneLine(SOURCE, 'the damaged log refusal', 'if (unreadable.length > 0) {', 'if (false) {'),
    removed: 'clean',
  },
  {
    name: 'header: two time zones are refused',
    plant: plant([worker([], { tz: 'UTC' })], [worker([], { tz: 'CET' })]),
    real: 'refused',
    detail: 'different time zones',
    removal: oneLine(SOURCE, 'the one-TZ refusal', 'if (before.side.tz !== after.side.tz) {', 'if (false) {'),
    removed: 'clean',
  },

  // the list's claims and the stale rule
  {
    name: 'list: a row claims its difference',
    plant: plant([worker([{ stdout: 'marker A\n' }])], [worker([{ stdout: 'marker B\n' }])], { list: '*\tstdout\tmarker B\ta claimed difference\tplant-task\n' }),
    real: 'on-list',
    removal: oneLine(SOURCE, 'the list claim', 'if (matched.length > 0) {', 'if (false) {'),
    removed: 'different',
  },
  {
    name: 'list: a row no difference matches is stale',
    plant: plant([worker([{ stdout: 'same\n' }])], [worker([{ stdout: 'same\n' }])], { list: '*\tstdout\tnot there\ta stale row\tplant-task\n' }),
    real: 'stale',
    removal: oneLine(
      SOURCE,
      'the stale rule',
      "const verdict = unexplained.length > 0 ? 'different' : stale.length > 0 ? 'stale rows' : claimedDifferences > 0 ? 'on list' : 'clean';\nprocess.stdout.write(`\\n${verdict}: ${differences.length - unexplained.length} claimed, ${unexplained.length} unexplained, ${stale.length} stale rows, list ${relative(process.cwd(), listPath) || listPath}\\n`);\nprocess.exit(unexplained.length === 0 && stale.length === 0 ? 0 : 1);",
      "const verdict = unexplained.length > 0 ? 'different' : claimedDifferences > 0 ? 'on list' : 'clean';\nprocess.stdout.write(`\\n${verdict}: ${differences.length - unexplained.length} claimed, ${unexplained.length} unexplained, 0 stale rows, list ${relative(process.cwd(), listPath) || listPath}\\n`);\nprocess.exit(unexplained.length === 0 ? 0 : 1);",
    ),
    removed: 'clean',
  },
  {
    name: 'list: a task\'s gate reads only its own rows',
    plant: plant([worker([{ stdout: 'marker A\n' }])], [worker([{ stdout: 'marker B\n' }])], { list: '*\tstdout\tmarker B\tthe other task\'s row\tother-task\n', tasks: 'plant-task' }),
    real: 'different',
    removal: oneLine(SOURCE, 'the list read by task', 'const rows = tasks === null ? allRows : allRows.filter((row) => tasks.has(row.task));', 'const rows = allRows;'),
    removed: 'on-list',
  },
  {
    name: 'list: a call row claims a missing call',
    plant: plant([worker([{ stdout: 'same\n' }])], [worker([])], { list: '*\tcall\t*\ta missing call\tplant-task\n' }),
    real: 'on-list',
    removal: oneLine(SOURCE, 'the list call channel', "if (row.channel === 'call') return difference.kind !== 'differ';", "if (row.channel === 'call') return false;"),
    removed: 'different',
  },
];

const commonPrefix = (one: string, two: string): number => {
  const n = Math.min(one.length, two.length);
  let i = 0;
  while (i < n && one[i] === two[i]) i += 1;
  return i;
};

const commonSuffix = (one: string, two: string, floor: number): number => {
  let n = 0;
  while (one.length - 1 - n >= floor && two.length - 1 - n >= floor && one[one.length - 1 - n] === two[two.length - 1 - n]) n += 1;
  return n;
};

describe('the compare tool\'s own plants', () => {
  for (const one of CASES) {
    it(one.name, () => {
      const run = buildPlant(one.plant);
      expectReading(execute(run), one.real, one.detail);
      if (one.removal !== undefined) {
        const copy = writeCopy(run, one.removal, 'removed');
        expectReading(execute(run, copy), one.removed ?? 'different');
      }
      if (one.widen !== undefined) {
        const copy = writeCopy(run, one.widen, 'widened');
        expectReading(execute(run, copy), 'clean');
      }
    });
  }

  it('every detection-out copy changes one source region, and that region is its detection', () => {
    let checked = 0;
    for (const one of CASES) {
      for (const edit of [one.removal, one.widen]) {
        if (edit === undefined) continue;
        const copy = applyEdit(SOURCE, edit);
        const prefix = commonPrefix(SOURCE, copy);
        const suffix = commonSuffix(SOURCE, copy, 0);
        expect(prefix, `${one.name}: a changed byte precedes the detection region`).toBeGreaterThanOrEqual(edit.start);
        expect(suffix, `${one.name}: a changed byte follows the detection region`).toBeGreaterThanOrEqual(SOURCE.length - edit.end);
        expect(edit.key.length).toBeGreaterThan(0);
        const at = proof(SOURCE, edit);
        expect(at.line).toBeGreaterThan(0);
        if (edit.key.startsWith('mask ')) {
          const span = maskSpan(SOURCE, edit.key.slice('mask '.length));
          expect(edit.start, `${one.name}: the edit starts inside its mask`).toBeGreaterThanOrEqual(span.start);
          expect(edit.end, `${one.name}: the edit ends inside its mask`).toBeLessThanOrEqual(span.end);
        } else {
          expect(at.region.length + edit.replacement.length).toBeGreaterThan(0);
        }
        checked += 1;
      }
    }
    expect(checked).toBeGreaterThanOrEqual(30);
  });

  it('a detection renamed away is refused, never skipped', () => {
    const mask = 'the-law-layer-source-checksum';
    const renamedMask = SOURCE.replace(`name: '${mask}'`, `name: '${mask}-renamed'`);
    expect(renamedMask).not.toBe(SOURCE);
    expect(() => maskRemoval(renamedMask, mask)).toThrow(/renamed or moved away/);
    const rule = 'termState(diff.before) && termState(diff.after)';
    const renamedRule = SOURCE.replaceAll('termState', 'termStateTwo');
    expect(renamedRule).not.toBe(SOURCE);
    expect(() => oneLine(renamedRule, 'the TERM window', rule, 'false')).toThrow(/renamed or moved away/);
  });

  it('a decoy copy with no detection removed reads as the real tool', () => {
    const clean = buildPlant(textPlant('same\n', 'same\n'));
    const cleanReal = execute(clean);
    const cleanDecoy = execute(clean, writeDecoy(clean));
    expect(cleanDecoy.code).toBe(cleanReal.code);
    expect(cleanDecoy.stdout).toBe(cleanReal.stdout);
    const red = buildPlant(textPlant('marker A\n', 'marker B\n'));
    const redReal = execute(red);
    const redDecoy = execute(red, writeDecoy(red));
    expect(redDecoy.code).toBe(redReal.code);
    expect(redDecoy.stdout).toBe(redReal.stdout);
  });

  it('the binary path token leaves a changed hash printing as its own product', () => {
    // one commit, two builds: a legitimate twin reads clean, and each build's hash and commit stay
    // printed, so a changed product is never hidden behind the tokenized path
    const pair = buildPlant(
      plant(
        [worker([{ cmd: '/builds/one/ctx', args: ['unit', 'list'], stdout: 'same\n' }], { binary: '/builds/one/ctx', hash: BIN_A, commit: 'aaaaaaa' })],
        [worker([{ cmd: '/builds/two/ctx', args: ['unit', 'list'], stdout: 'same\n' }], { binary: '/builds/two/ctx', hash: BIN_B, commit: 'aaaaaaa' })],
      ),
    );
    const r = execute(pair);
    expectReading(r, 'clean');
    expect(r.stdout).toContain(`before binary: /builds/one/ctx sha256 ${BIN_A} commit aaaaaaa`);
    expect(r.stdout).toContain(`after binary: /builds/two/ctx sha256 ${BIN_B} commit aaaaaaa`);
  });

  it('move-freeze\'s holder argument is masked in the call\'s identity and label', () => {
    // the number is a child's pid the test started and let exit, never the product's. The pair's
    // own answer differs, so the two calls are a difference either way; the label carries the
    // masked argument with the rule and the real pid without it, which is the carrier's edge
    const pair = buildPlant(
      plant(
        [worker([{ fixture: 'probe-abc123', args: ['move-freeze', '10739', 'posix'], stdout: 'left\n' }])],
        [worker([{ fixture: 'probe-abc123', args: ['move-freeze', '62679', 'posix'], stdout: 'right\n' }])],
      ),
    );
    const real = execute(pair);
    expectReading(real, 'different');
    expect(real.stdout).toContain('move-freeze <pid> posix');
    expect(real.stdout).not.toContain('10739');
    expect(real.stdout).not.toContain('62679');
    const edit = oneLine(SOURCE, 'the move-freeze holder argument', "const maskedArgs = call.args.map((a, i) => (call.args[0] === 'move-freeze' && i === 1 && /^\\d+$/.test(a) ? maskHolderArg(run.side, a) : named(a)));", 'const maskedArgs = call.args.map(named);');
    const copy = writeCopy(pair, edit, 'holder-removed');
    const without = execute(pair, copy);
    expectReading(without, 'different');
    expect(without.stdout).toContain('move-freeze 10739 posix');
    expect(without.stdout).toContain('move-freeze 62679 posix');
  });
});

// The launch log's coverage rule as the master stated it: a call is covered when its named resolver
// is the drawer's own and its named root is its sandbox, or when it names neither and the drawer's
// resolver stands under its folder; a resolver or a root of another kind stays out. The predicate
// is exported and read here at its edges, so a reversed or widened rule fails this case instead of
// only moving the live count; the live count and the twin still read the integration.
describe('the launch log\'s coverage predicate', () => {
  const sandbox = resolve('/run/sandbox');
  const own = resolve(sandbox, '.contexture', 'storage', 'scripts', 'driver-resolver');
  const other = resolve(sandbox, 'own-resolver');
  const elsewhere = resolve('/run/elsewhere');

  it('covers a plain call only when the drawer resolver stands under its folder', () => {
    expect(coversStorage(undefined, undefined, own, sandbox, own)).toBe(true);
    expect(coversStorage(undefined, undefined, null, sandbox, null)).toBe(false);
  });

  it('covers the data helper\'s pair and its two halves under the drawer', () => {
    expect(coversStorage(sandbox, own, own, sandbox, own)).toBe(true);
    expect(coversStorage(sandbox, undefined, own, sandbox, own)).toBe(true);
    expect(coversStorage(undefined, own, own, sandbox, own)).toBe(true);
  });

  it('leaves another resolver, another root, and a folder outside a sandbox out of the channel', () => {
    expect(coversStorage(elsewhere, own, own, sandbox, own)).toBe(false);
    expect(coversStorage(sandbox, other, own, sandbox, own)).toBe(false);
    expect(coversStorage(undefined, other, own, sandbox, own)).toBe(false);
    expect(coversStorage(sandbox, own, own, undefined, null)).toBe(false);
    expect(coversStorage(sandbox, own, null, sandbox, null)).toBe(false);
  });
});
