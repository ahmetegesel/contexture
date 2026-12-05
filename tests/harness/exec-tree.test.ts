import { expect } from 'vitest';
import { posixOnly } from '../support/posix';
import { launch } from '../support/exec';
import { alive, HUNG_TREE, treePids } from '../support/procs';
import { sandbox } from '../support/sandbox';
import { waitFor } from '../support/unit';

const { describe: posixDescribe, it: posixIt } = posixOnly('sh', 'signals');

// the tree kill is POSIX here: the harness's own tests of a hung call's process group, the same
// facilities the Windows taskkill tree replaces on win32
posixDescribe.concurrent('exec bounds a hung call', () => {
  posixIt('a call past its own timeout rejects naming the timeout and kills its whole process group', async () => {
    const dir = sandbox('hung');
    const { result } = launch('sh', ['-c', HUNG_TREE], { cwd: dir, timeout: 5_000 });
    expect(await waitFor(() => treePids(dir).length === 2, 4_500)).toBe(true);
    const tree = treePids(dir);
    await expect(result).rejects.toThrow('timed out after 5000 ms; its process group was killed');
    expect(await waitFor(() => !tree.some(alive), 5_000)).toBe(true);
  });

  posixIt('null check: killing the leader alone leaves its tree alive, which the same instrument sees', async () => {
    const dir = sandbox('orphans');
    const { child, result } = launch('sh', ['-c', HUNG_TREE], { cwd: dir });
    expect(await waitFor(() => treePids(dir).length === 2, 10_000)).toBe(true);
    const tree = treePids(dir);
    child.kill('SIGKILL');
    expect(await waitFor(() => !alive(child.pid!), 5_000)).toBe(true);
    expect(tree.filter(alive)).toEqual(tree);
    process.kill(-child.pid!, 'SIGKILL');
    await result;
    expect(await waitFor(() => !tree.some(alive), 5_000)).toBe(true);
  });
});
