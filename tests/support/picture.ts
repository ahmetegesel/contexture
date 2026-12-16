import { createHash } from 'node:crypto';
import { existsSync, lstatSync, readdirSync, readFileSync, readlinkSync, type Stats } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { FALLBACK_ROOT, RECORD_ROOT } from './drawer';
import { fresh } from './snapshot';
import { unitChecksum } from './unit';

export interface PictureUnit {
  unit: string;
  lanes?: readonly string[];
}

const WINDOWS = process.platform === 'win32';

function modeOf(st: Stats, isDir: boolean): string {
  return WINDOWS ? (isDir ? 'd' : 'f') : (st.mode & 0o777).toString(8);
}

function configValue(text: string, key: string): string | null | undefined {
  for (const raw of text.split('\n')) {
    const line = raw.replace(/\r$/, '');
    const lead = line.replace(/^[ \t]+/, '');
    if (lead === '' || lead[0] === '#') continue;
    const at = line.search(/[:=]/);
    if (at < 0) continue;
    if (line.slice(0, at).trim() !== key) continue;
    const rest = line.slice(at + 1).replace(/^[ \t]+/, '');
    if (rest === '' || rest[0] === '#') continue;
    const quote = rest[0];
    if (quote === '"' || quote === "'") {
      let value = '';
      let closed = false;
      for (let i = 1; i < rest.length; i++) {
        const c = rest[i] ?? '';
        if (quote === '"' && c === '\\' && i + 1 < rest.length && (rest[i + 1] === '"' || rest[i + 1] === '\\')) {
          value += rest[i + 1] ?? '';
          i++;
          continue;
        }
        if (c === quote) {
          const after = rest.slice(i + 1).replace(/^[ \t]+/, '');
          if (after !== '' && after[0] !== '#') return null;
          closed = true;
          break;
        }
        value += c;
      }
      if (!closed) return null;
      if (value !== '') return value;
      continue;
    }
    const cut = rest.indexOf('#');
    const value = (cut < 0 ? rest : rest.slice(0, cut)).replace(/[ \t]+$/, '');
    if (value !== '') return value;
  }
  return undefined;
}

function configuredDriver(sb: string): string {
  for (const name of ['.contexture/config', '.contexture/storage.conf']) {
    const file = join(sb, name);
    if (!existsSync(file)) continue;
    let text = '';
    try {
      text = readFileSync(file, 'utf8');
    } catch {
      continue;
    }
    for (const key of ['storage.driver', 'session.storage.driver']) {
      const value = configValue(text, key);
      if (typeof value === 'string') return value;
    }
  }
  return 'posix';
}

function isFileBacked(sb: string): boolean {
  return configuredDriver(sb) === 'posix';
}

function contentHash(path: string): string {
  return createHash('sha256').update(readFileSync(path)).digest('hex');
}

function byteLines(sb: string, unitSlug: string): string[] {
  const lines: string[] = [];
  for (const root of [RECORD_ROOT, FALLBACK_ROOT]) {
    const dir = join(sb, root, unitSlug);
    if (!existsSync(dir)) continue;
    lines.push(`${root}/${unitSlug}/ ${modeOf(lstatSync(dir), true)}`);
    const walk = (d: string): void => {
      for (const name of readdirSync(d).sort()) {
        const p = join(d, name);
        const st = lstatSync(p);
        const rel = relative(dir, p).split(sep).join('/');
        const key = `${root}/${unitSlug}/${rel}`;
        if (st.isDirectory()) {
          lines.push(`${key}/ ${modeOf(st, true)}`);
          walk(p);
        } else if (st.isFile()) {
          lines.push(`${key} ${modeOf(st, false)} ${contentHash(p)}`);
        } else if (st.isSymbolicLink()) {
          const target = readlinkSync(p);
          lines.push(`${key} ${modeOf(st, false)} link:${createHash('sha256').update(target).digest('hex')}`);
        } else {
          lines.push(`${key} ${modeOf(st, false)} special`);
        }
      }
    };
    walk(dir);
  }
  return lines;
}

export async function unitsPicture(sb: string, units: readonly PictureUnit[]): Promise<string> {
  if (isFileBacked(sb)) return units.flatMap((u) => byteLines(sb, u.unit)).join('\n');
  const pictures: string[] = [];
  for (const u of units) pictures.push(await unitChecksum(sb, u.unit, u.lanes ?? []));
  return pictures.join('\n');
}

export function unitPicture(sb: string, unitSlug: string, lanes: readonly string[] = []): Promise<string> {
  return unitsPicture(sb, [{ unit: unitSlug, lanes }]);
}

export function pictureBefore(units: readonly PictureUnit[]): (starting: string) => Promise<string> {
  const specs = units.map((u) => ({ unit: u.unit, lanes: [...(u.lanes ?? [])] }));
  const taken = new Map<string, Promise<string>>();
  return (starting: string): Promise<string> => {
    let picture = taken.get(starting);
    if (picture === undefined) {
      picture = unitsPicture(fresh(starting), specs);
      taken.set(starting, picture);
    }
    return picture;
  };
}
