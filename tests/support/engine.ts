import { join } from 'node:path';
import { data } from './data';
import { exec, type Run } from './exec';
import { ROOT } from './root';

export const UNIT_LIB = join(ROOT, 'base/.contexture/modules/unit/lib');
export const CORE_JSON = join(ROOT, 'base/.contexture/storage/scripts/json.awk');

// The record's operations through the module data script's entry, the one path the unit verbs
// and these tests share.
export function engineCall(sb: string, fn: string, argv: readonly string[], input = ''): Promise<Run> {
  return data(sb, fn, argv, input);
}

export async function renderView(cwd: string, view: string, answer: string, env: Record<string, string> = {}): Promise<Run> {
  const flat = await exec('awk', ['-f', CORE_JSON], { cwd, input: answer });
  if (flat.code !== 0) return flat;
  return exec('awk', ['-f', join(UNIT_LIB, 'render.awk')], { cwd, input: flat.stdout, env: { RV_VIEW: view, ...env } });
}
