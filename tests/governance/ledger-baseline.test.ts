import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { FAMILIES, checkLedgerOwnership, parseLedger } from '../support/check-ledger';
import { baselineConsistencyErrors, checkWithoutRawLogs } from '../support/ledger-baseline';

const baseline = (): string => readFileSync(join(ROOT, 'tests/ledger/baseline.tsv'), 'utf8');
const ledgers = (): Map<string, string> =>
  new Map(FAMILIES.map((family) => [family, readFileSync(join(ROOT, 'tests/ledger', `${family}.tsv`), 'utf8')]));
const scratchWorkspace = (mutate?: (baselinePath: string) => void): string => {
  mkdirSync(join(ROOT, '.contexture/tmp'), { recursive: true });
  const dir = mkdtempSync(join(ROOT, '.contexture/tmp/ledger-baseline-fallback-'));
  mkdirSync(join(dir, 'tests/ledger'), { recursive: true });
  for (const file of ['baseline.tsv', ...FAMILIES.map((family) => `${family}.tsv`)]) {
    copyFileSync(join(ROOT, 'tests/ledger', file), join(dir, 'tests/ledger', file));
  }
  mutate?.(join(dir, 'tests/ledger/baseline.tsv'));
  return dir;
};

describe.concurrent('the outside-case ledger baseline: tracked counts agree with the eight ledgers and the raw inputs are named', () => {
  it('the tracked baseline agrees with every ledger file, family row, project wall, and project sum', () => {
    const errors = baselineConsistencyErrors(baseline(), ledgers());
    expect(errors).toEqual([]);
  });

  it('the planted deleted file row reads red, naming the missing family file row', () => {
    const lines = baseline().split('\n');
    const target = lines.findIndex((line) => line.startsWith('file\t\tunit-writing-verbs\ttests/unit-verbs/unit-lifecycle.test.ts\t'));
    expect(target).toBeGreaterThan(0);
    const without = [...lines.slice(0, target), ...lines.slice(target + 1)].join('\n');
    expect(without).not.toBe(baseline());
    const errors = baselineConsistencyErrors(without, ledgers());
    expect(errors.some((e) => e.startsWith('missing file row for unit-writing-verbs tests/unit-verbs/unit-lifecycle.test.ts'))).toBe(true);
  });

  it('a planted wrong remainder reads red against the distinct report cases', () => {
    const broken = baseline().replace(
      /^(sum\t\t\t\tunit-verbs\t[^\n]*?\t)96(\t)/m,
      '$195$2',
    );
    expect(broken).not.toBe(baseline());
    const errors = baselineConsistencyErrors(broken, ledgers());
    expect(errors.some((e) => e.startsWith('sum unit-verbs: remainder 95 is not report_distinct 720 minus ledger_distinct 624'))).toBe(true);
  });

  it('a planted short raw-log digest reads red', () => {
    const broken = baseline().replace(/(fast-after-end\t[^\n]*?\t)[0-9a-f]{64}/, '$1abc');
    expect(broken).not.toBe(baseline());
    const errors = baselineConsistencyErrors(broken, ledgers());
    expect(errors.some((e) => e.startsWith('raw row fast-after-end: sha256 must be 64 lowercase hex digits'))).toBe(true);
  });

  it('the fallback consistency check reads the tracked baseline and eight ledgers clean', () => {
    const dir = scratchWorkspace();
    try {
      expect(checkWithoutRawLogs(dir)).toEqual([]);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it('the fallback consistency check reads red on a planted changed family count', () => {
    const dir = scratchWorkspace((path) => {
      const text = readFileSync(path, 'utf8');
      const broken = text.replace(/^(family\t\tstore-verbs-and-configuration\t\t\t)208(\t210\t)/m, '$1207$2');
      expect(broken).not.toBe(text);
      writeFileSync(path, broken);
    });
    try {
      expect(checkWithoutRawLogs(dir)).toContain('family store-verbs-and-configuration: outside_cases 207 does not match ledger distinct cases 208');
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it('the fallback consistency check reads red on a planted changed file count', () => {
    const dir = scratchWorkspace((path) => {
      const text = readFileSync(path, 'utf8');
      const broken = text.replace(
        /^(file\t\tstore-verbs-and-configuration\ttests\/engine\/config-owner-native\.test\.ts\tengine\t)15(\t15\t)/m,
        '$114$2',
      );
      expect(broken).not.toBe(text);
      writeFileSync(path, broken);
    });
    try {
      expect(checkWithoutRawLogs(dir)).toContain(
        'file row store-verbs-and-configuration tests/engine/config-owner-native.test.ts: outside_cases 14 does not match ledger distinct cases 15',
      );
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it('the eight ledgers give every case one owning family and no shared row remains', () => {
    expect(checkLedgerOwnership(ledgers())).toEqual([]);
    for (const [family, text] of ledgers()) {
      const parsed = parseLedger(text, family);
      expect(parsed.errors).toEqual([]);
      expect(parsed.rows.filter((r) => r.kind === 'shared')).toEqual([]);
    }
  });

  it('a planted case listed in two family ledgers reads red naming one owning family', () => {
    const header = 'family\tfile\tfull_title\tkind\tdoor\tdisposition\towner_family\tstaying_tests\tplants';
    const row = 'tests/unit-verbs/demo.test.ts\tthe demo shared case\tlogic\tcommand-line\tkept\t-\t-\t-';
    const planted = new Map([
      ['task-verbs', `${header}\ntask-verbs\t${row}\n`],
      ['reading-verbs', `${header}\nreading-verbs\t${row}\n`],
    ]);
    const errors = checkLedgerOwnership(planted);
    expect(errors.some((e) => e.includes('appears in 2 family ledgers (reading-verbs, task-verbs): one case has one owning family'))).toBe(true);
  });

  it('a planted shared row that remains after its owner family is taken reads red', () => {
    const header = 'family\tfile\tfull_title\tkind\tdoor\tdisposition\towner_family\tstaying_tests\tplants';
    const row = 'tests/unit-verbs/demo.test.ts\tthe demo shared case\tshared\tcommand-line\tkept\treading-verbs\t-\t-';
    const planted = new Map([['task-verbs', `${header}\ntask-verbs\t${row}\n`]]);
    const errors = checkLedgerOwnership(planted);
    expect(errors.some((e) => e.includes('shared row') && e.includes('remains although all eight families are taken'))).toBe(true);
  });

  it('the data-door door-wide cases chosen once are the only kept door data-program rows and are named in the ledger README', () => {
    const kept: string[] = [];
    for (const family of FAMILIES) {
      const text = readFileSync(join(ROOT, 'tests/ledger', `${family}.tsv`), 'utf8');
      const ledger = parseLedger(text, family);
      expect(ledger.errors).toEqual([]);
      for (const row of ledger.rows) {
        if (row.kind === 'door' && row.door === 'data-program' && row.disposition === 'kept') {
          kept.push(`${row.file} :: ${row.fullTitle}`);
        }
      }
    }
    expect(kept).toEqual([
      'tests/unit-record/module-data.test.ts :: the unit module\'s own data cases UD-3 [the-record-r18]: the data level takes every full address shape as written; the target check is the verbs\', through each owner\'s get, before the call',
      'tests/unit-record/refusals.test.ts :: the refusals through the unit data script TC75 [the-record-r9, the-engine-r21]: refusals print one fixed stderr line and nothing on stdout',
      'tests/unit-record/wire-refusals.test.ts :: the record data wire keeps the shell\'s extra-argument refusal at the process boundary task.get refuses an argument it does not take through the placed program',
    ]);
    const readme = readFileSync(join(ROOT, 'tests/ledger/README.md'), 'utf8').replace(/\s+/g, ' ').replace(/`/g, '');
    for (const entry of kept) expect(readme).toContain(entry);
  });
});
