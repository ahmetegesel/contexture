import { describe, expect, it } from 'vitest';
import { data as rawData } from '../support/data';
import { DATE, mk, ok, rec } from '../support/record';
import { stage } from '../support/stage';
import { payload, refused } from '../support/wire';

// the x64 Windows runner's process cost runs the 90 s default child timeout out on this file's
// six-call seed (four cases at 90 s in run 47678723599); the file carries its own bound, 180 s on
// Windows, while the POSIX default stays 90 s
const WIRE_TIMEOUT_MS = process.platform === 'win32' ? 180_000 : undefined;
const data = (sb: string, fn: string, args: readonly string[] = [], body = ''): ReturnType<typeof rawData> =>
  rawData(sb, fn, args, body, {}, WIRE_TIMEOUT_MS);

// The data function's wire is the frozen shell's wire (v0.86.0): the same refusals for the same
// arguments. The shell checked each function's argument count (u_extra), the words it takes
// (task.list's status, search.query's flags), and entry.list's options before any read; a lane
// that drops those checks answers what the shell refused.
const U = 'wr';

async function seed(label: string, unit = U): Promise<string> {
  const sb = stage('posix', `wire-${label}`);
  await mk(sb, unit);
  await ok(sb, 'task.add', [unit, 't1'], payload().kv('objective', 'one'));
  await ok(sb, 'task.add', [unit, 't2'], payload().kv('objective', 'two'));
  await ok(sb, 'finding.add', [unit, 'F1'], payload().kv('summary', 'a fact'));
  await rec(sb, unit, 1, 'a first entry');
  await rec(sb, unit, 2, 'a second entry', { thread: 'waiting' });
  return sb;
}

describe('the record data wire keeps the shell\'s argument refusals', () => {
    it('task.list takes the four words it took, never any other', async () => {
    const sb = await seed('words');
    refused(await data(sb, 'task.list', [U, 'bogus']), 'task.list', 1, 'ERR_INVALID_ARGUMENT', "task.list takes TODO, IN_PROGRESS, DONE, or all: 'bogus'");
    refused(await data(sb, 'task.list', [U, 'in_progress']), 'task.list', 1, 'ERR_INVALID_ARGUMENT', "task.list takes TODO, IN_PROGRESS, DONE, or all: 'in_progress'");
    expect((await data(sb, 'task.list', [U, 'TODO'])).code).toBe(0);
    refused(await data(sb, 'finding.list', [U, 'bogus']), 'finding.list', 1, 'ERR_INVALID_ARGUMENT', "finding.list takes active or all: 'bogus'");
    refused(await data(sb, 'session.units', ['/repo']), 'session.units', 1, 'ERR_INVALID_ARGUMENT', "malformed repo '/repo'");
  });

  it('entry.list takes --anchor=A<N> and --group=<name> alone, and reads them', async () => {
    const sb = await seed('options');
    refused(await data(sb, 'entry.list', [U, '--bogus']), 'entry.list', 1, 'ERR_INVALID_ARGUMENT', "unknown option '--bogus'");
    refused(await data(sb, 'entry.list', [U, '--anchor=AX']), 'entry.list', 1, 'ERR_INVALID_ARGUMENT', "unknown option '--anchor=AX'");
    refused(await data(sb, 'entry.list', [U, '--group=a.b']), 'entry.list', 1, 'ERR_INVALID_ARGUMENT', "malformed group in '--group=a.b'");
    expect(JSON.parse((await data(sb, 'entry.list', [U, '--anchor=A1'])).stdout).entries).toHaveLength(2);
    expect(JSON.parse((await data(sb, 'entry.list', [U, '--group=g'])).stdout).entries).toEqual([]);
  });

  it.each([
    ['task.get', [U, 't1', 'extra']],
    ['task.add', [U, 't3', 'extra']],
    ['task.list', [U, 'all', 'extra']],
    ['entry.get', [U, `${DATE}-event-1`, 'extra']],
    ['entry.record', [U, 'extra']],
    ['finding.get', [U, 'F1', 'extra']],
    ['finding.list', [U, 'all', 'extra']],
    ['session.load', [U, 'extra']],
    ['session.audit', [U, 'extra']],
    ['session.board', [U, 'extra']],
    ['session.stamp', [U, 'extra']],
  ])('%s refuses an argument it does not take', async (fn, args) => {
    const sb = await seed(`extra-${fn.replace(/\./g, '-')}`);
    refused(await data(sb, fn, args, payload().kv('what', 'x').kv('objective', 'x').kv('date', DATE).toString()), fn, 1, 'ERR_INVALID_ARGUMENT', "unexpected argument 'extra'");
  });

  it('search.query takes the flags it took, a number for --limit, a listed entity, a lowercase mode', async () => {
    const sb = await seed('search');
    refused(await data(sb, 'search.query', [U, '--limit=x'], payload().kv('query', 'entry').toString()), 'search.query', 1, 'ERR_INVALID_ARGUMENT', "--limit takes a number, 0 for every result: 'x'");
    refused(
      await data(sb, 'search.query', [U, '--entity=bogus'], payload().kv('query', 'entry').toString()),
      'search.query',
      1,
      'ERR_INVALID_ARGUMENT',
      "unknown entity type 'bogus' (session, task, entry, finding, lane, lane_entry, all)",
    );
    refused(await data(sb, 'search.query', [U, '--mode=Fuzzy'], payload().kv('query', 'entry').toString()), 'search.query', 1, 'ERR_INVALID_ARGUMENT', "malformed mode 'Fuzzy'");
    refused(await data(sb, 'search.query', [U, '--bogus'], payload().kv('query', 'entry').toString()), 'search.query', 1, 'ERR_INVALID_ARGUMENT', "unknown option '--bogus'");
    const limited = JSON.parse((await data(sb, 'search.query', [U, '--limit=1'], payload().kv('query', 'entry').toString())).stdout);
    expect([limited.total_matches, limited.results.length]).toEqual([2, 1]);
  });

  it('names the closer index in a target refusal, as the shell did', async () => {
    const sb = await seed('closer');
    const body = payload().kv('what', 'closing').kv('date', DATE).kv('epoch', '3').kv('closers.count', '1').kcl(1, 'CLOSES', 'done', 'closes it', 't1').toString();
    refused(await data(sb, 'entry.record', [U], body), 'entry.record', 1, 'ERR_INVALID_ARGUMENT', "closers.1 target 't1' is not a date-slug");
  });

  it('answers no state.refs wire, which the shell refused as an unknown function', async () => {
    const sb = await seed('staterefs');
    const r = await data(sb, 'state.refs', [U]);
    expect(r.code).toBe(2);
    expect(r.stderr).toBe("state.refs: error: unknown function 'state.refs' (ERR_CAPABILITY_UNSUPPORTED)\n");
  });

  it('keeps the shell\'s own lines for the arguments around a target, a ref, and a refload', async () => {
    const sb = await seed('targets');
    refused(await data(sb, 'session.refs_to', []), 'session.refs_to', 1, 'ERR_INVALID_ARGUMENT', 'session.refs_to takes the target and an optional all');
    refused(await data(sb, 'session.refs_to', [U, 'all', 'extra']), 'session.refs_to', 1, 'ERR_INVALID_ARGUMENT', 'session.refs_to takes the target and an optional all');
    refused(await data(sb, 'session.refs_to', [U, 'every']), 'session.refs_to', 1, 'ERR_INVALID_ARGUMENT', "session.refs_to takes all or nothing after the target: 'every'");
    expect(JSON.parse((await data(sb, 'session.refs_to', [U, 'all'])).stdout).unit).toBe(U);
    refused(await data(sb, 'session.refs', [U, 'a.b'], payload().kv('date', DATE).toString()), 'session.refs', 1, 'ERR_INVALID_ARGUMENT', "malformed unit 'a.b'");
    refused(await data(sb, 'session.refload', []), 'session.refload', 1, 'ERR_INVALID_ARGUMENT', 'missing the unit');
    refused(await data(sb, 'task.get', []), 'task.get', 1, 'ERR_INVALID_ARGUMENT', 'missing the unit');
    refused(await data(sb, 'task.get', [U]), 'task.get', 1, 'ERR_INVALID_ARGUMENT', 'missing the task slug');
    refused(await data(sb, 'finding.get', [U]), 'finding.get', 1, 'ERR_INVALID_ARGUMENT', 'missing the finding NAME');
    refused(await data(sb, 'lane.get', [U]), 'lane.get', 1, 'ERR_INVALID_ARGUMENT', 'missing the lane');
    refused(await data(sb, 'finding.supersede', [U, 'F1']), 'finding.supersede', 1, 'ERR_INVALID_ARGUMENT', 'finding.supersede takes the unit, OLD, and NEW');
    refused(await data(sb, 'session.units', []), 'session.units', 1, 'ERR_INVALID_ARGUMENT', 'missing the repo');
  });

  it('keeps the shell\'s answer for an empty search mode, which is no mode at all', async () => {
    const sb = await seed('mode');
    refused(await data(sb, 'search.query', [U, '--mode='], payload().kv('query', 'entry').toString()), 'search.query', 1, 'ERR_CAPABILITY_UNSUPPORTED', "mode '' is not supported; answerable modes: exact");
  });
});
