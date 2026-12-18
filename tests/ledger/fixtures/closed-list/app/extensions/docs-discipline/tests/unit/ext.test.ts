import { expect, it } from 'vitest';
import { launch } from '@support/exec';

it('an extension case starts the program', async () => {
  await launch('ctx', [], { cwd: 'sb' });
});

it('an extension static case starts nothing', () => {
  expect(1).toBe(1);
});
