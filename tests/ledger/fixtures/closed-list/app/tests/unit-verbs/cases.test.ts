import { spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { expect } from 'vitest';
import { launch } from '../support/exec';
import { CASE_SKIP_REASONS, caseSkip, describe, fixtureOnly, it, posixOnly } from '../support/posix';
import { helperWrap, unit } from '../support/unit';

const seed = async (fn: (sb: string) => Promise<void>): Promise<void> => {
  await fn('sb');
};

const { it: fixtureIt } = fixtureOnly(true, 'the fixture driver is absent');
const { describe: posixDescribe, it: posixIt } = posixOnly('modes');

describe('the fixture suite', () => {
  it('starts through launch directly', async () => {
    await launch('ctx', ['unit', 'list'], {});
  });

  it('starts through a support wrapper', async () => {
    await helperWrap('sb');
  });

  it('starts through a unit helper', async () => {
    await unit('sb', 'list');
  });

  it('starts inside a callback passed to a helper', async () => {
    await seed(async (sb) => {
      await launch('ctx', [], { cwd: sb });
    });
  });

  it.each([['alpha'], ['beta']])('a table case for %s starts', async (_name) => {
    await launch('ctx', [], {});
  });

  it.for(['one', 'two'])('a for loop case for %s starts', async (_name) => {
    await launch('ctx', [], {});
  });

  it('a static case that starts nothing', () => {
    expect(1).toBe(1);
  });

  it('a host only spawn starts nothing', () => {
    spawnSync('git', ['status']);
    spawnSync('date', []);
  });

  it('spawns the built ctx directly', () => {
    spawnSync(join('base', '.contexture', 'ctx'), ['--version']);
  });

  it('spawns a placed storage script directly', () => {
    spawnSync(join('sb', '.contexture', 'storage', 'scripts', 'driver-resolver'), ['store.get', 'unit', 'k']);
  });

  describe('nested describe', () => {
    it('starts in a nested describe', async () => {
      await launch('ctx', [], {});
    });
  });
});

posixDescribe('a posix only suite', () => {
  posixIt('starts under the posix wrapper', async () => {
    await launch('ctx', [], {});
  });
});

fixtureIt('starts under the fixture only wrapper', async () => {
  await launch('ctx', [], {});
});

const skipped = caseSkip(CASE_SKIP_REASONS.modes);
skipped.it('starts under the case skip wrapper', async () => {
  await launch('ctx', [], {});
});
