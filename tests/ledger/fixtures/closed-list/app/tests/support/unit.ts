// A helper wrapper over the product doorway: a case calling helperWrap starts the program
// transitively through unit, which calls launch.
import { launch } from './exec';

export function unit(sb: string, ...args: string[]): Promise<unknown> {
  return launch('ctx', ['unit', ...args], { cwd: sb });
}

export function helperWrap(sb: string): Promise<unknown> {
  return unit(sb, 'list');
}
