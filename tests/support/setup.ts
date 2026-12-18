import { afterAll, afterEach, beforeEach, expect } from 'vitest';
import { setCensusActiveCase, sweep } from './exec';

interface WorkerState {
  __vitest_worker__?: { current?: { fullTestName?: string } };
}

// the case census records the active case title from vitest's current test state, which is exact
// under the census's one case at a time per file; a suite-level hook has no active case and is
// recorded by exec.ts as a hook row. Nothing is registered when the census is off
if (process.env.CTX_TEST_CASE_CENSUS === '1') {
  beforeEach(() => {
    const state = expect.getState() as { currentTestName?: string };
    const worker = (globalThis as WorkerState).__vitest_worker__;
    setCensusActiveCase(state.currentTestName ?? worker?.current?.fullTestName ?? null);
  });
  afterEach(() => setCensusActiveCase(null));
}

afterAll(sweep);
