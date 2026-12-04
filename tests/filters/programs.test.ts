import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec } from '../support/exec';
import { writeModule } from '../support/modules';
import { stage } from '../support/stage';
import { CTX } from '../support/ctx';

// A filter in a non shell language: node is the program, the .mjs file its fixed argument. It
// records the exit code, the module tag, and the stream it read, so the declared filter contract
// is read back from its own words.
const FILTER = [
  '#!/usr/bin/env node',
  'import { writeFileSync } from "node:fs";',
  'const chunks = [];',
  'process.stdin.on("data", (d) => chunks.push(d));',
  'process.stdin.on("end", () => {',
  '  writeFileSync("node-filter.json", JSON.stringify({',
  '    exit: process.env.COMPACT_EXIT,',
  '    module: process.env.CTX_MODULE ?? null,',
  '    input: Buffer.concat(chunks).toString("utf8"),',
  '  }));',
  '  process.stderr.write("filter stderr is discarded\\n");',
  '  process.stdout.write("R\\n... (short)\\n");',
  '});',
  '',
].join('\n');

const module = (sb: string, rules: string): void => {
  writeModule(sb, 'modules', 'nf', {
    filters: [{ line: '# filter: nodepass node {module}/filters/pass.mjs', files: { 'filters/pass.mjs': FILTER, ...(rules === '' ? {} : { 'filter-rules/nodepass': rules }) } }],
  });
};

const seen = (sb: string): Record<string, string | null> => JSON.parse(readFileSync(join(sb, 'node-filter.json'), 'utf8')) as Record<string, string | null>;

describe.concurrent('a declared filter in a non shell language', () => {
  it('[the-engine-r10, the-engine-r11] a node filter selected by its command rules reads the ANSI stripped merged stream with COMPACT_EXIT, its stderr discarded', async () => {
    const sb = stage('posix', 'filters-node');
    module(sb, 'command: ^sh( |$)\nstream: merged\n');
    const body = "printf '\\033[31mred line\\033[0m\\nout line\\n'; printf 'errline\\n' >&2; exit 3";
    const r = await exec(CTX, ['run', 'sh', '-c', body], { cwd: sb });
    expect(r.code).toBe(3);
    expect(r.stdout).toBe('R\n... (short)\n');
    expect(r.stderr).toBe('');
    expect(seen(sb)).toEqual({ exit: '3', module: null, input: 'red line\nout line\nerrline\n' });
  });

  it('[the-engine-r10] a node filter named explicitly over stdin gets the same contract, its stderr discarded', async () => {
    const sb = stage('posix', 'filters-node-explicit');
    module(sb, '');
    const r = await exec(CTX, ['run', '--filter=nodepass'], { cwd: sb, input: '\u001b[32mgreen line one\u001b[0m\nsecond line\nthird line\n' });
    expect(r.code).toBe(0);
    expect(r.stdout).toBe('R\n... (short)\n');
    expect(r.stderr).toBe('');
    expect(seen(sb)).toEqual({ exit: '0', module: null, input: 'green line one\nsecond line\nthird line\n' });
  });
});
