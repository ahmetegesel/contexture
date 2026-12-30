import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { ALLOW, jobCases, JOB, rule, SRC, scan, type Allow } from './loop-job';

// The loop-job census (finding AMENDED_AFTER_THE_GROUND_PASS, the job): the loop matches on no
// operation; a job tells it through its own functions. Here are the tree's zero, the plants of
// every case read from the core's own enum, the decoys that read silent, and the null checks that
// the census cannot scan for nothing.

const CASES = jobCases(ROOT);

// the loop's run copied into a sandbox tree at its own path, the planted lines put first
function planted(lines: readonly string[], rel = `${SRC}/run.rs`): { root: string; file: string } {
  const root = sandbox('loop-job-plant');
  const file = join(root, rel);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, `${lines.join('\n')}\n${readFileSync(join(ROOT, rel), 'utf8')}`);
  return { root, file };
}

const red = (line: string): string[] => scan(planted([line]).root, CASES).remainder;

describe('the loop-job census: the shared loop names no case of the job', () => {
  it('reads zero over the loop\'s sources outside its tests, with only the address walk\'s probes allowed', () => {
    const r = scan(ROOT, CASES);
    expect(r.scanned.length).toBeGreaterThanOrEqual(10);
    expect(r.scanned).toEqual(
      expect.arrayContaining([`${SRC}/run.rs`, `${SRC}/turn.rs`, `${SRC}/land.rs`, `${SRC}/fetch.rs`]),
    );
    expect(r.remainder.join('\n')).toBe('');
    expect(r.dead).toEqual([]);
    expect(r.hits.map((h) => `${h.file}: ${h.text}`).sort()).toEqual(
      ALLOW.map((a) => `${a.file}: ${a.text}`).sort(),
    );
  });

  it('allows only the address walk\'s six local read probes, each exact and reasoned', () => {
    expect([...new Set(ALLOW.map((a) => a.file))]).toEqual([`${SRC}/address.rs`]);
    expect(ALLOW.map((a) => a.case).sort()).toEqual([
      'EntryShow',
      'FindingShow',
      'LaneGet',
      'RecordGet',
      'Show',
      'StoreGet',
    ]);
    for (const a of ALLOW) {
      expect(CASES).toContain(a.case);
      expect(rule([a.case]).test(a.text), a.text).toBe(true);
      expect(a.why.length, a.text).toBeGreaterThan(20);
    }
  });

  it('a new Job case in address.rs reads red while the six allowed probes stay green', () => {
    const p = planted(['if let Job::StoreGet(_) = job {}'], `${SRC}/address.rs`);
    const r = scan(p.root, CASES);
    expect(r.remainder).toHaveLength(1);
    expect(r.remainder[0]!.startsWith(`${SRC}/address.rs:1: `)).toBe(true);
    expect(r.dead).toEqual([]);
  });

  it('a copied allowed probe line in another loop source reads red', () => {
    const line = ALLOW.find((a) => a.case === 'StoreGet')!.text;
    const rest = red(line);
    expect(rest).toHaveLength(1);
    expect(rest[0]!.startsWith(`${SRC}/run.rs:1: `)).toBe(true);
  });

  it('a row no line holds reads dead, so an allow cannot outlive the probe it named', () => {
    const extra: Allow = {
      file: `${SRC}/address.rs`,
      case: 'StoreGet',
      text: 'let job = Job::StoreGet(StoreGet {',
      why: 'a second row for an already allowed site must read dead',
    };
    const r = scan(ROOT, CASES, SRC, [...ALLOW, extra]);
    expect(r.remainder).toEqual([]);
    expect(r.dead).toEqual([`DEAD StoreGet ${SRC}/address.rs: ${extra.text}`]);
  });

  it('the walk is the census: an absent folder scans nothing, so the floor above reads red', () => {
    expect(scan(sandbox('loop-job-empty'), CASES).scanned).toEqual([]);
  });

  it('the cases are the core\'s own: the one hundred the job carries today', () => {
    expect(CASES).toEqual([
      'Bootstrap',
      'Stamp',
      'Objective',
      'Refs',
      'Close',
      'UnitReopen',
      'Load',
      'LoadRefs',
      'Board',
      'Audit',
      'Units',
      'Record',
      'EntryShow',
      'EntryList',
      'EntryClosure',
      'FindingAdd',
      'FindingUpdate',
      'FindingSupersede',
      'FindingDrop',
      'FindingShow',
      'FindingList',
      'Add',
      'Update',
      'Start',
      'Complete',
      'Reopen',
      'Drop',
      'List',
      'Show',
      'LaneCreate',
      'LaneRecord',
      'LaneGet',
      'LaneWriteReport',
      'RhythmList',
      'RhythmCurrent',
      'RhythmShow',
      'Search',
      'RefsTo',
      'Diagnose',
      'ConfigLoad',
      'ConfigGet',
      'ConfigSchema',
      'ConfigWrite',
      'Transfer',
      'StoreCheck',
      'StoreCheckContainer',
      'StoreGet',
      'StoreList',
      'StoreSearch',
      'StorePut',
      'StoreSet',
      'StoreDelete',
      'StoreDeclare',
      'StoreChange',
      'StoreOwn',
      'StoreDrop',
      'StoreCount',
      'SweepPlan',
      'SweepCall',
      'SweepGuard',
      'RefCheck',
      'Data',
      'RecordWrite',
      'RecordUnitBegin',
      'RecordUnitClose',
      'RecordUnitReopen',
      'RecordUnitUpdate',
      'RecordScopeBegin',
      'RecordScopeTurnTo',
      'RecordScopePark',
      'RecordScopeConclude',
      'RecordScopeDrop',
      'RecordScopeReopen',
      'RecordScopeUpdate',
      'RecordScopeJoin',
      'RecordPlanAdd',
      'RecordPlanTick',
      'RecordNoteAdd',
      'RecordNoteLetGo',
      'RecordNoteUpdate',
      'RecordWaitOn',
      'RecordWaitArrived',
      'RecordWaitLetGo',
      'RecordWaitUpdate',
      'RecordFindingSettle',
      'RecordFindingReplace',
      'RecordFindingWithdraw',
      'RecordFindingUpdate',
      'RecordFindingUpdateJoin',
      'RecordLaneDelegate',
      'RecordLaneRecord',
      'RecordLaneReport',
      'RecordLoad',
      'RecordGet',
      'RecordHistory',
      'RecordRefers',
      'RecordEvents',
      'RecordSearch',
      'RecordCheck',
      'RecordRhythmWrite',
      'RecordRhythmRemove',
    ]);
  });

  it.each(CASES)('a planted Job::%s in the loop\'s run reads one remainder naming its file and line', (name) => {
    const line = `if let Job::${name}(_) = job {}`;
    const rest = red(line);
    expect(rest).toHaveLength(1);
    expect(rest[0]!.startsWith(`${SRC}/run.rs:1: `)).toBe(true);
    expect(rest[0]).toContain(line);
  });

  it.each([
    ['a comment', '// if let Job::Add(_) = job {}'],
    ['a trailing comment', 'let ok = true; // Job::Add'],
    ['a string', 'let s = "Job::Add";'],
    ['a raw string', 'let s = r#"Job::Add"#;'],
  ] as const)('a decoy in %s adds no remainder', (_name, line) => {
    expect(red(line)).toEqual([]);
  });

  it('a decoy in a unit test module adds no remainder', () => {
    const p = planted([]);
    appendFileSync(
      p.file,
      '#[cfg(test)]\nmod more {\n    fn plant(job: &Job) { if let Job::Add(_) = job {} }\n}\n',
    );
    expect(scan(p.root, CASES).remainder).toEqual([]);
  });

  it('a renamed Job enum throws, so the census cannot scan for a name the code no longer has', () => {
    const root = sandbox('loop-job-renamed');
    const file = join(root, JOB);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(
      file,
      readFileSync(join(ROOT, JOB), 'utf8').replace('pub enum Job {', 'pub enum Work {'),
    );
    expect(() => jobCases(root)).toThrow(/holds no 'pub enum Job \{'/);
  });
});
