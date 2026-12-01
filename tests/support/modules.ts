import { join } from 'node:path';
import { put } from './tree';

export type Root = 'modules' | 'extensions';

export function moduleRoot(sb: string, root: Root): string {
  return join(sb, root === 'modules' ? '.contexture/modules' : '.contexture/extensions/modules');
}

export interface VerbPart {
  name: string;
  command: string;
  help: string;
  script: string;
  files: Record<string, string>;
}

export interface HookPart {
  line: string;
  files: Record<string, string>;
}

export interface FilterPart {
  line: string;
  files: Record<string, string>;
}

export interface ModuleSpec {
  manifest?: string;
  files?: Record<string, string>;
  verbs?: readonly VerbPart[];
  hooks?: readonly HookPart[];
  filters?: readonly FilterPart[];
}

// helpText: a help file's body, today's header grammar minus the hash
export const helpText = (summary: string, detail: readonly string[] = []): string =>
  [`summary: ${summary}`, ...detail.map((d) => d.replace(/^# /, ''))].join('\n') + '\n';

export const scriptText = (body: string): string => ['#!/bin/sh', body, ''].join('\n');

// verb: one declared command, its help file, and its bare script
export const verbWith = (name: string, summary: string, shebang: string, body: string, ...detail: string[]): VerbPart => {
  const help = helpText(summary, detail);
  const script = [shebang, body, ''].join('\n');
  return {
    name,
    command: `# command: ${name} scripts/${name}`,
    help,
    script,
    files: { [`help/${name}`]: help, [`scripts/${name}`]: script },
  };
};

export const verb = (name: string, summary: string, body: string, ...detail: string[]): VerbPart =>
  verbWith(name, summary, '#!/bin/sh', body, ...detail);

// hookFile: one declared hook line and its bare script
export const hookFile = (point: string, file: string, body: string, block = false): HookPart => ({
  line: `# hook: ${point}${block ? ' block' : ''} ${file}`,
  files: { [file]: scriptText(body) },
});

// filterFile: one declared filter line, its bare program, and its rules file
export const filterFile = (name: string, headers: Record<string, string>, program: string): FilterPart => ({
  line: `# filter: ${name} awk -f {module}/filters/${name}.awk`,
  files: {
    [`filters/${name}.awk`]: ['#!/usr/bin/awk -f', program, ''].join('\n'),
    [`filter-rules/${name}`]: Object.entries(headers).map(([k, v]) => `${k}: ${v}`).join('\n') + '\n',
  },
});

const mode = (rel: string): number => (rel.startsWith('help/') || rel.startsWith('filter-rules/') ? 0o644 : 0o755);

export function writeModule(sb: string, root: Root, name: string, { manifest, files = {}, verbs = [], hooks = [], filters = [] }: ModuleSpec): string {
  const dir = join(moduleRoot(sb, root), name);
  const declares = [...verbs.map((v) => v.command), ...hooks.map((h) => h.line), ...filters.map((f) => f.line)];
  if (manifest !== undefined || declares.length > 0) {
    const head = manifest === undefined ? '' : manifest.replace(/\n+$/, '') + '\n';
    const lines = declares.length > 0 ? `${declares.join('\n')}\n` : '';
    const at = /^# description:/m.exec(head)?.index ?? -1;
    const body = at < 0 ? `${head}${lines}` : `${head.slice(0, at)}${lines}${head.slice(at)}`;
    put(join(dir, 'module'), body);
  }
  for (const [rel, text] of Object.entries(files)) put(join(dir, rel), text, 0o755);
  for (const part of [...verbs, ...hooks, ...filters]) for (const [rel, text] of Object.entries(part.files)) put(join(dir, rel), text, mode(rel));
  return dir;
}
