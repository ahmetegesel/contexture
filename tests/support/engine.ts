import type { Run } from './exec';
import { data } from './data';

// The record's operations through the module data script's entry, the one path the unit verbs
// and these tests share.
export function engineCall(sb: string, fn: string, argv: readonly string[], input = ''): Promise<Run> {
  return data(sb, fn, argv, input);
}
