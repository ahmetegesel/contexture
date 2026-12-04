import { exec, type Run } from './exec';
import { NATIVE_BINARY } from './native';

// the machine runtime: the built binary, run with the drawer's working folder
export const CTX = NATIVE_BINARY;

export function ctx(sb: string, ...args: string[]): Promise<Run> {
  return exec(CTX, args, { cwd: sb });
}

export function ctxIn(sb: string, input: string, ...args: string[]): Promise<Run> {
  return exec(CTX, args, { cwd: sb, input });
}
