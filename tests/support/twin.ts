import { cpSync, existsSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { newPkg } from './packages';
import { FIXTURE_PACKAGE } from './stage';
import { put } from './tree';

const FIXTURE_DRIVER = join(FIXTURE_PACKAGE, '.contexture/extensions/storage/drivers/fixture');

export interface TwinOptions {
  name?: string;
  driver?: string;
  version?: string;
  format?: number;
  root?: string;
  hooks?: boolean;
  scanFlip?: string;
  config?: string;
  probe?: string;
}

// SEAMS: files under the sandbox's drawer that steer the twin; the behavior test runs the twin
// from its own scratch workspaces, where only the two behavior seams reach it
export const SEAMS = '.contexture/twin-seams';

// twinPkg: a driver package whose driver is the fixture driver, the suite's thin Rust program
// that runs the product file driver under another driver name at another place. The helper
// copies the built part under another driver name and declares its place, its scan flip, and
// the name its old copy takes in a backup beside the binary; the thin crate reads all three, so
// no shell wrapper stands between the cases and the driver. A driver answers its own name from
// its folder's name, its place from the `place` file, and the seams under the drawer's
// twin-seams: fail-batch refuses every batch, slow-batch
// holds a batch (its pid noted in the drawer's scratch), slow-check holds a scan through the
// twin once the configuration names it (the check's), flip-scan changes the values of a
// namespace's second scan on, and scanFlip names a namespace whose every scan this version
// changes. Its hooks keep that one place and note their environment: prepare refuses through the
// prepare-refuse, slow-prepare, and slow-prepare-child seams, the last holding a child of its
// own; cleanup removes the place (and slow-cleanup holds it); finish moves it into the backup
// folder under the `backup-name` name, deletes it, or refuses through finish-fail.
export function twinPkg(sb: string, o: TwinOptions = {}): string {
  const name = o.name ?? 'twin-pkg';
  const driver = o.driver ?? 'twin';
  const root = o.root ?? 'twin';
  const p = newPkg(sb, name);
  const part = join(p, '.contexture/extensions/storage/drivers', driver);
  cpSync(FIXTURE_DRIVER, part, { recursive: true });
  if (o.hooks === false) rmSync(join(part, 'hooks'), { recursive: true, force: true });
  put(join(part, 'place'), `.contexture/${root}\n`);
  put(join(part, 'backup-name'), 'store\n');
  if (o.scanFlip) put(join(part, 'scan-flip'), `${o.scanFlip}\n`);
  // the fixture's own config schema is not inherited: a twin declares one only when o.config
  // gives it, as the retired shell twin did, so a config-less twin stays expressible
  if (o.config) put(join(part, 'config'), o.config);
  else rmSync(join(part, 'config'), { force: true });
  if (o.probe) put(join(p, 'hooks/probe'), `#!/bin/sh\n${o.probe}\n`, 0o755);
  const parts = [`# part: driver storage/drivers/${driver}`];
  if (o.probe) parts.push('# probe: hooks/probe');
  put(join(p, 'manifest'), [
    `# summary: a posix twin for tests`,
    `# version: ${o.version ?? '1.0.0'}`,
    '# kind: driver',
    `# driver: ${driver}`,
    `# format: ${o.format ?? 1}`,
    ...parts,
    '',
  ].join('\n'));
  return p;
}

export const seam = (sb: string, name: string): string => put(join(sb, SEAMS, name), '');

export function hookEnv(sb: string, file: string): Record<string, string> {
  const path = join(sb, '.contexture/tmp', file);
  if (!existsSync(path)) return {};
  return Object.fromEntries(readFileSync(path, 'utf8').split('\n').filter(Boolean).map((l) => [l.slice(0, l.indexOf('=')), l.slice(l.indexOf('=') + 1)]));
}
