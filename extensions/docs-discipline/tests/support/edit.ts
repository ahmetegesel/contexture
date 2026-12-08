import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { WRITE } from './corpus';

export const ID_SEED = '20261107';
export const fixture = (name: string): string => join(WRITE, name);
export const golden = (name: string): string => readFileSync(fixture(name), 'utf8');
