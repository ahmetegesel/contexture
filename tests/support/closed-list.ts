// The whole-suite closed list: every case of the suite that starts the built program is named in
// tests/ledger/closed-list.tsv with its kind and its reason, and a case that starts the program
// and is not named reads red. This module carries the static scanner (TypeScript and Rust), the
// ledger parser, the checker and the command line:
//
//   bun tests/support/closed-list.ts [--report=<json>] [--root=<dir>] [--ledger=<path>]
//
// The ledger's header is exact, tab-separated:
//   project  file  full_title  kind  reason
// Every field escapes backslash, tab, newline, and carriage return as \\, \t, \n, and \r.
// Rows sort by project, file, full_title, ties broken by kind. The project is one of the 17
// vitest project names or one of the four cargo-* project names; the kind is one of the six
// retire-rule kinds imported from check-ledger.ts; the reason is a non-empty one-line sentence
// saying why the case needs a real run, with placeholders refused.
//
// full_title is the vitest JSON reporter's assertionResult.fullName for a vitest case (ancestor
// titles and the case title joined by one space, which is also how the census title's " > "
// separator normalizes), hook:<name> for a hook start (the suite path space-joined, or the file
// path for a file-level hook), and the function name for a cargo #[test] function.
//
// A starting declaration is a case (or hook) whose body reaches one of the shared product
// doorways (launch, exec, ctx, ctxIn, unit, lane, data, engineCall, store, driverOp, awk,
// shFunction, moduleCall, compose, install, installPkg, uninstall, shellEra), transitively through
// functions in the test file and its support modules, through callbacks passed to helpers, or by
// a direct child_process call that spawns a built or placed product program. Host tools (git, sh
// without a product script, awk, date, ps, mkfifo, sleep, true, cargo, bun) start nothing.
//
// Errors are one per line on stderr and exit 1: UNNAMED, STALE, UNKNOWN kind, EMPTY reason,
// DUPLICATE, UNSORTED, UNKNOWN project, ABSENT rust fn, a hook start without a row and a cargo
// start without a row. Success prints one line on stdout and exits 0; usage and read failures
// exit 2.
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { basename, dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import ts from 'typescript';
import { KINDS, escapeField, parseReport, unescapeField } from './check-ledger';

export const ROOT = fileURLToPath(new URL('../..', import.meta.url)).replace(/\/$/, '');

export const CORE_VITEST_PROJECTS = [
  'harness',
  'drivers',
  'unit-record',
  'unit-verbs',
  'governance',
  'filters',
  'engine',
  'hooks',
  'laws',
  'packages',
  'base',
  'store-module',
  'integration',
  'driver-smoke',
] as const;
export const EXTENSION_PROJECTS = ['ast-doc-graph', 'docs-discipline', 'toolchain-filters'] as const;
export const VITEST_PROJECTS = [...CORE_VITEST_PROJECTS, ...EXTENSION_PROJECTS] as const;
export const CARGO_PROJECTS = ['cargo-base', 'cargo-ast-doc-graph', 'cargo-docs-discipline', 'cargo-toolchain-filters'] as const;
export const PROJECTS = [...VITEST_PROJECTS, ...CARGO_PROJECTS] as const;
export const HEADER = ['project', 'file', 'full_title', 'kind', 'reason'] as const;

export { KINDS, escapeField, unescapeField };

const VITEST_SET = new Set<string>(VITEST_PROJECTS);
const EXTENSION_SET = new Set<string>(EXTENSION_PROJECTS);
const CARGO_SET = new Set<string>(CARGO_PROJECTS);
const PROJECT_SET = new Set<string>(PROJECTS);
const KIND_SET = new Set<string>(KINDS);

const ROOT_NAMES = new Set([
  'launch',
  'exec',
  'ctx',
  'ctxIn',
  'unit',
  'lane',
  'data',
  'engineCall',
  'store',
  'driverOp',
  'awk',
  'shFunction',
  'moduleCall',
  'compose',
  'install',
  'installPkg',
  'uninstall',
  'shellEra',
]);

const CHILD_FUNCS = new Set(['spawn', 'spawnSync', 'execFileSync', 'execFile', 'execSync', 'fork']);

// host tools the suite starts for its own setup or checks: none is the built product
const HOST_TOOLS = new Set([
  'git',
  'sh',
  '/bin/sh',
  'bash',
  '/bin/bash',
  'awk',
  'date',
  'ps',
  'mkfifo',
  'sleep',
  'true',
  'cargo',
  'bun',
  'tar',
  'curl',
  'perl',
  'sqlite3',
  'sqlite',
  'env',
  'getconf',
  'cp',
  'ping',
  'cmd',
  'taskkill',
  'subst',
  'icacls',
  'find',
  'grep',
]);

const PRODUCT_LITERAL_NAMES = new Set(['ctx', 'docs', 'ast-doc-graph', 'toolchain-filter', 'store-data', 'store-clear', 'driver-resolver', 'driver-behavior']);

const cmp = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);

export interface ClosedListRow {
  readonly line: number;
  readonly project: string;
  readonly file: string;
  readonly fullTitle: string;
  readonly kind: string;
  readonly reason: string;
}

export interface ClosedListParse {
  readonly rows: readonly ClosedListRow[];
  readonly errors: readonly string[];
}

export interface StartingCase {
  readonly project: string;
  readonly file: string;
  readonly title: string;
  readonly pattern: string;
  readonly isTable: boolean;
  readonly line: number;
}

export interface HookStart {
  readonly project: string;
  readonly file: string;
  readonly fullTitle: string;
  readonly name: string;
  readonly line: number;
}

export interface CargoStart {
  readonly project: string;
  readonly file: string;
  readonly fnName: string;
  readonly line: number;
}

export interface ClosedListScan {
  readonly startingCases: readonly StartingCase[];
  readonly hookStarts: readonly HookStart[];
  readonly cargoStarts: readonly CargoStart[];
  readonly projects: readonly string[];
  readonly testFiles: readonly string[];
  readonly rustFiles: readonly string[];
}

export interface ClosedListResult {
  readonly ok: boolean;
  readonly errors: readonly string[];
  readonly startingCases: number;
  readonly hookStarts: number;
  readonly cargoStarts: number;
  readonly projects: number;
  readonly rows: number;
}

const isPlaceholderReason = (text: string): boolean => {
  const t = text.trim();
  if (t === '') return true;
  if (/^(?:-+|tbd|t\.b\.d\.?|todo|n\/a|none|similar to\b.*|as above|as appropriate|same as\b.*|\?+|\.{2,})$/i.test(t)) return true;
  if (/\b(?:tbd|todo)\b/i.test(t)) return true;
  return false;
};

const fileShapeError = (project: string, file: string): string | null => {
  if (file === '') return 'file is empty';
  if (CARGO_SET.has(project)) {
    if (!/\.rs$/.test(file)) return `file '${file}' is not a Rust test path`;
    if (project === 'cargo-base') {
      return /^base\/crates\/.+\/tests\/.+\.rs$/.test(file) ? null : `file '${file}' is not a base cargo test path`;
    }
    const ext = project.slice('cargo-'.length);
    return new RegExp(`^extensions/${ext}/rust/(?:.+/)?tests/.+\\.rs$`).test(file) ? null : `file '${file}' is not an ${ext} cargo test path`;
  }
  if (!/\.test\.ts$/.test(file)) return `file '${file}' is not a vitest test path`;
  if (EXTENSION_SET.has(project)) {
    return file.startsWith(`extensions/${project}/tests/`) ? null : `file '${file}' is not under extensions/${project}/tests/`;
  }
  if (project === 'packages' && file.startsWith('tests/fixtures/worked-package/tests/')) return null;
  return file.startsWith(`tests/${project}/`) ? null : `file '${file}' is not under tests/${project}/`;
};

export const parseClosedList = (text: string): ClosedListParse => {
  const rows: ClosedListRow[] = [];
  const errors: string[] = [];
  const lines = text.split('\n');
  while (lines.length > 0 && lines[lines.length - 1] === '') lines.pop();
  if (lines.length === 0) return { rows, errors: [`the ledger is empty (the header row is required)`] };
  const header = lines[0]!.split('\t');
  if (header.length !== HEADER.length || header.some((h, i) => h !== HEADER[i])) {
    return { rows, errors: [`the header row must be exactly: ${HEADER.join('\t')}`] };
  }
  const seen = new Set<string>();
  for (let i = 1; i < lines.length; i += 1) {
    const raw = lines[i]!;
    const line = i + 1;
    if (raw === '') {
      errors.push(`line ${line}: blank row`);
      continue;
    }
    const cells = raw.split('\t');
    if (cells.length !== HEADER.length) {
      errors.push(`line ${line}: expected ${HEADER.length} columns, got ${cells.length}`);
      continue;
    }
    let fields: string[];
    try {
      fields = cells.map(unescapeField);
    } catch (err) {
      errors.push(`line ${line}: ${(err as Error).message}`);
      continue;
    }
    const [project, file, fullTitle, kind, reason] = fields as [string, string, string, string, string];
    if (!PROJECT_SET.has(project)) errors.push(`UNKNOWN project '${project}' (line ${line})`);
    const shape = fileShapeError(project, file);
    if (PROJECT_SET.has(project) && shape !== null) errors.push(`line ${line}: ${shape}`);
    if (!KIND_SET.has(kind)) errors.push(`UNKNOWN kind '${kind}' (line ${line})`);
    if (fullTitle.trim() === '' || /[\r\n]/.test(fullTitle)) errors.push(`line ${line}: full_title must be one non-empty line`);
    if (isPlaceholderReason(reason)) {
      const t = reason.trim();
      errors.push(t === '' ? `EMPTY reason (line ${line})` : `EMPTY reason (line ${line}): placeholder '${t}'`);
    } else if (/[\r\n]/.test(reason)) {
      errors.push(`EMPTY reason (line ${line}): the reason must be one line`);
    }
    const row: ClosedListRow = { line, project, file, fullTitle, kind, reason };
    const dupKey = [project, file, fullTitle].join('\u0000');
    if (seen.has(dupKey)) errors.push(`DUPLICATE row ${file} :: ${fullTitle} (line ${line})`);
    seen.add(dupKey);
    rows.push(row);
  }
  for (let i = 1; i < rows.length; i += 1) {
    const p = rows[i - 1]!;
    const r = rows[i]!;
    const order = cmp(p.project, r.project) || cmp(p.file, r.file) || cmp(p.fullTitle, r.fullTitle) || cmp(p.kind, r.kind);
    if (order > 0) {
      errors.push(`UNSORTED rows (line ${r.line}): ${r.file} :: ${r.fullTitle} sorts before ${p.file} :: ${p.fullTitle} (line ${p.line})`);
    }
  }
  return { rows, errors };
};

// ---------------------------------------------------------------------------
// title patterns and matching

const escapeRegExp = (text: string): string => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

const globMatch = (pattern: string, text: string): boolean => {
  const parts = pattern.split('*').map(escapeRegExp);
  return new RegExp(`^${parts.join('.*')}$`).test(text);
};

// a table title's placeholders become wildcards; a non-table title keeps literal percent signs
const normalizeTableTitle = (title: string): string =>
  title
    .replace(/%%/g, '%')
    .replace(/%[sdifjoOc#]/g, '*')
    .replace(/\$[A-Za-z_][A-Za-z0-9_.]*/g, '*');

const declMatchesRow = (decl: StartingCase, rowTitle: string): boolean => {
  if (rowTitle === decl.title) return true;
  const rowWild = rowTitle.includes('*');
  const declWild = decl.pattern.includes('*');
  if (!declWild) return rowWild && globMatch(rowTitle, decl.title);
  if (!rowWild) return globMatch(decl.pattern, rowTitle);
  if (rowTitle === decl.pattern) return true;
  return globMatch(rowTitle, decl.pattern.replace(/\*/g, 'x')) || globMatch(decl.pattern, rowTitle.replace(/\*/g, 'x'));
};

const declMatchesExpanded = (decl: StartingCase, title: string): boolean =>
  decl.pattern.includes('*') ? globMatch(decl.pattern, title) : decl.title === title;

const rowMatchesExpanded = (rowTitle: string, title: string): boolean =>
  rowTitle.includes('*') ? globMatch(rowTitle, title) : rowTitle === title;

// ---------------------------------------------------------------------------
// TypeScript scanning

interface ImportBinding {
  readonly abs: string | null;
  readonly exportName: string;
}

interface ModuleInfo {
  readonly abs: string;
  readonly rel: string;
  readonly sf: ts.SourceFile;
  readonly imports: Map<string, ImportBinding>;
  readonly namespaces: Map<string, string | null>;
  readonly localFns: Map<string, ts.FunctionLikeDeclaration[]>;
  readonly topFns: Map<string, ts.FunctionLikeDeclaration>;
  readonly childNames: Set<string>;
  readonly childNamespaces: Set<string>;
  readonly caseRoots: Set<string>;
  readonly describeRoots: Set<string>;
  readonly wrapperAliases: Set<string>;
}

interface ScanContext {
  readonly root: string;
  readonly modules: Map<string, ModuleInfo>;
}

const posixPath = (p: string): string => p.split(sep).join('/').replace(/\\/g, '/');

const resolveImport = (fromAbs: string, spec: string, root: string): string | null => {
  let base: string;
  if (spec.startsWith('@support/')) base = join(root, 'tests', 'support', spec.slice('@support/'.length));
  else if (spec.startsWith('.')) base = resolve(dirname(fromAbs), spec);
  else return null;
  for (const candidate of [base, `${base}.ts`, `${base}.mts`, `${base}.tsx`, join(base, 'index.ts')]) {
    if (existsSync(candidate)) {
      try {
        if (statSync(candidate).isFile()) return candidate;
      } catch {
        // a vanishing path resolves nothing
      }
    }
  }
  return null;
};

const POSIX_WRAPPERS = new Set(['posixOnly', 'fixtureOnly', 'caseSkip']);

function loadModule(ctx: ScanContext, abs: string): ModuleInfo {
  const known = ctx.modules.get(abs);
  if (known !== undefined) return known;
  const text = readFileSync(abs, 'utf8');
  const sf = ts.createSourceFile(abs, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
  const rel = posixPath(relative(ctx.root, abs));
  const info: ModuleInfo = {
    abs,
    rel,
    sf,
    imports: new Map(),
    namespaces: new Map(),
    localFns: new Map(),
    topFns: new Map(),
    childNames: new Set(),
    childNamespaces: new Set(),
    caseRoots: new Set(['it', 'test']),
    describeRoots: new Set(['describe']),
    wrapperAliases: new Set(),
  };
  ctx.modules.set(abs, info);

  const addLocal = (name: string, node: ts.FunctionLikeDeclaration, top: boolean): void => {
    const arr = info.localFns.get(name) ?? [];
    arr.push(node);
    info.localFns.set(name, arr);
    if (top) info.topFns.set(name, node);
  };

  const visit = (node: ts.Node): void => {
    if (ts.isImportDeclaration(node) && ts.isStringLiteral(node.moduleSpecifier)) {
      const spec = node.moduleSpecifier.text;
      const target = resolveImport(abs, spec, ctx.root);
      const clause = node.importClause;
      if (clause && !clause.isTypeOnly) {
        if (clause.name) info.imports.set(clause.name.text, { abs: target, exportName: 'default' });
        const nb = clause.namedBindings;
        if (nb) {
          if (ts.isNamespaceImport(nb)) {
            info.namespaces.set(nb.name.text, target);
          } else {
            for (const el of nb.elements) {
              if (el.isTypeOnly) continue;
              const exportName = el.propertyName ? el.propertyName.text : el.name.text;
              info.imports.set(el.name.text, { abs: target, exportName });
              if (spec === 'node:child_process' || spec === 'child_process') info.childNames.add(el.name.text);
            }
          }
        }
      }
    }
    if (ts.isFunctionDeclaration(node) && node.name) {
      const top = node.parent !== undefined && ts.isSourceFile(node.parent);
      addLocal(node.name.text, node, top);
    }
    if (ts.isVariableDeclaration(node)) {
      const init = node.initializer;
      if (ts.isIdentifier(node.name) && init && (ts.isArrowFunction(init) || ts.isFunctionExpression(init))) {
        const parent = node.parent;
        const statement = parent && ts.isVariableDeclarationList(parent) ? parent.parent : undefined;
        const top = statement !== undefined && ts.isVariableStatement(statement) && statement.parent !== undefined && ts.isSourceFile(statement.parent);
        addLocal(node.name.text, init, top);
      }
      if (ts.isObjectBindingPattern(node.name) && init && ts.isCallExpression(init) && ts.isIdentifier(init.expression) && POSIX_WRAPPERS.has(init.expression.text)) {
        for (const el of node.name.elements) {
          if (!ts.isIdentifier(el.name)) continue;
          const prop = el.propertyName && ts.isIdentifier(el.propertyName) ? el.propertyName.text : el.name.text;
          if (prop === 'it') info.caseRoots.add(el.name.text);
          if (prop === 'describe') info.describeRoots.add(el.name.text);
        }
      }
      if (ts.isIdentifier(node.name) && init && ts.isCallExpression(init) && ts.isIdentifier(init.expression) && POSIX_WRAPPERS.has(init.expression.text)) {
        info.wrapperAliases.add(node.name.text);
      }
    }
    if (ts.isImportEqualsDeclaration(node)) {
      // no import-equals use in the suite; nothing to resolve
    }
    ts.forEachChild(node, visit);
  };
  visit(sf);
  return info;
}

interface ChainInfo {
  readonly root: 'case' | 'describe';
  readonly methods: readonly string[];
}

const allowedMethods = new Set([
  'concurrent',
  'sequential',
  'only',
  'skip',
  'fails',
  'todo',
  'each',
  'for',
  'skipIf',
  'runIf',
]);

function chainInfo(info: ModuleInfo, expr: ts.Expression): ChainInfo | null {
  if (ts.isIdentifier(expr)) {
    if (info.caseRoots.has(expr.text)) return { root: 'case', methods: [] };
    if (info.describeRoots.has(expr.text)) return { root: 'describe', methods: [] };
    return null;
  }
  if (ts.isPropertyAccessExpression(expr)) {
    const prop = expr.name.text;
    if (ts.isIdentifier(expr.expression) && info.wrapperAliases.has(expr.expression.text) && (prop === 'it' || prop === 'describe')) {
      return { root: prop === 'it' ? 'case' : 'describe', methods: [] };
    }
    const inner = chainInfo(info, expr.expression);
    if (inner === null) return null;
    if (!allowedMethods.has(prop)) return null;
    return { root: inner.root, methods: [...inner.methods, prop] };
  }
  return null;
}

interface DeclarationInfo {
  readonly kind: 'case' | 'describe';
  readonly table: boolean;
}

function declarationInfo(info: ModuleInfo, call: ts.CallExpression): DeclarationInfo | null {
  const callee = call.expression;
  if (ts.isIdentifier(callee) || ts.isPropertyAccessExpression(callee)) {
    const chain = chainInfo(info, callee);
    if (chain === null) return null;
    const table = chain.methods.includes('each') || chain.methods.includes('for');
    return { kind: chain.root, table };
  }
  if (ts.isCallExpression(callee)) {
    const innerCallee = callee.expression;
    if (!ts.isIdentifier(innerCallee) && !ts.isPropertyAccessExpression(innerCallee)) return null;
    const chain = chainInfo(info, innerCallee);
    if (chain === null) return null;
    if (!chain.methods.some((m) => m === 'each' || m === 'for' || m === 'skipIf' || m === 'runIf')) return null;
    const table = chain.methods.includes('each') || chain.methods.includes('for');
    return { kind: chain.root, table };
  }
  return null;
}

interface TitlePart {
  readonly raw: string;
  readonly pattern: string;
  readonly isStatic: boolean;
}

function titlePart(node: ts.Expression | undefined, sf: ts.SourceFile, table: boolean): TitlePart {
  if (node === undefined) return { raw: '*', pattern: '*', isStatic: false };
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) {
    const raw = node.text;
    return { raw, pattern: table ? normalizeTableTitle(raw) : raw, isStatic: true };
  }
  if (ts.isTemplateExpression(node)) {
    let raw = node.head.text;
    for (const span of node.templateSpans) raw += `*${span.literal.text}`;
    return { raw, pattern: raw, isStatic: false };
  }
  if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.PlusToken) {
    const left = titlePart(node.left, sf, table);
    const right = titlePart(node.right, sf, table);
    const raw = left.raw + right.raw;
    return { raw, pattern: left.pattern + right.pattern, isStatic: left.isStatic && right.isStatic };
  }
  if (ts.isArrowFunction(node) || ts.isFunctionExpression(node)) {
    return { raw: '*', pattern: '*', isStatic: false };
  }
  return { raw: '*', pattern: '*', isStatic: false };
}

const functionArg = (args: readonly ts.Expression[], from = 0): ts.FunctionLikeDeclaration | null => {
  for (let i = from; i < args.length; i += 1) {
    const a = args[i]!;
    if (ts.isArrowFunction(a) || ts.isFunctionExpression(a)) return a;
  }
  return null;
};

const productCommand = (call: ts.CallExpression, mod: ModuleInfo): boolean => {
  const cmd = call.arguments[0];
  if (cmd === undefined) return false;
  const sf = mod.sf;
  if (ts.isStringLiteral(cmd) || ts.isNoSubstitutionTemplateLiteral(cmd)) {
    const value = cmd.text.replace(/\\/g, '/');
    const base = basename(value);
    if (HOST_TOOLS.has(value) || HOST_TOOLS.has(base)) {
      if (base === 'sh' || base === 'bash') {
        const rest = call.arguments.slice(1).map((a) => a.getText(sf)).join(' ');
        return /\.contexture|install\.sh|\/scripts\/|storage\/scripts|driver-resolver|store-data|store-clear/.test(rest);
      }
      return false;
    }
    if (PRODUCT_LITERAL_NAMES.has(base)) return true;
    if (/\.contexture\//.test(value) || /(?:^|\/)(?:\.contexture\/)?ctx(?:\.exe)?$/.test(value)) return true;
    return false;
  }
  const text = cmd.getText(sf);
  return /(?:\b(?:CTX|NATIVE_BINARY|CTX_FILE|driverPath|resolver|engine|storeData|STORE_DATA|RESOLVER|SCRIPTS|CTX_BIN|ctxBin|engineBin|rootBin|live)\b)|\.contexture|storage\/scripts|storage\/drivers|CARGO_BIN/.test(text);
};

const directSpawn = (call: ts.CallExpression, mod: ModuleInfo): boolean => {
  const callee = call.expression;
  let isSpawn = false;
  if (ts.isIdentifier(callee) && mod.childNames.has(callee.text)) isSpawn = true;
  if (ts.isPropertyAccessExpression(callee) && ts.isIdentifier(callee.expression) && mod.childNamespaces.has(callee.expression.text) && CHILD_FUNCS.has(callee.name.text)) isSpawn = true;
  if (!isSpawn) return false;
  return productCommand(call, mod);
};

function resolveNamedFns(ctx: ScanContext, mod: ModuleInfo, name: string): { mod: ModuleInfo; fn: ts.FunctionLikeDeclaration }[] {
  const out: { mod: ModuleInfo; fn: ts.FunctionLikeDeclaration }[] = [];
  const locals = mod.localFns.get(name);
  if (locals) for (const fn of locals) out.push({ mod, fn });
  if (out.length > 0) return out;
  const imp = mod.imports.get(name);
  if (imp && imp.abs !== null && existsSync(imp.abs)) {
    const target = loadModule(ctx, imp.abs);
    const fn = target.topFns.get(imp.exportName) ?? target.topFns.get(name);
    if (fn) out.push({ mod: target, fn });
  }
  return out;
}

function startsFn(
  ctx: ScanContext,
  mod: ModuleInfo,
  fn: ts.FunctionLikeDeclaration,
  memo: Map<ts.FunctionLikeDeclaration, boolean>,
  visiting: Set<ts.FunctionLikeDeclaration>,
): boolean {
  const known = memo.get(fn);
  if (known !== undefined) return known;
  if (visiting.has(fn)) return false;
  visiting.add(fn);
  let starts = false;
  const body = fn.body;
  if (body !== undefined) starts = nodeStarts(ctx, mod, body, memo, visiting);
  visiting.delete(fn);
  memo.set(fn, starts);
  return starts;
}

function nodeStarts(
  ctx: ScanContext,
  mod: ModuleInfo,
  node: ts.Node,
  memo: Map<ts.FunctionLikeDeclaration, boolean>,
  visiting: Set<ts.FunctionLikeDeclaration>,
): boolean {
  if (ts.isCallExpression(node)) {
    if (directSpawn(node, mod)) return true;
    const callee = node.expression;
    if (ts.isIdentifier(callee)) {
      const name = callee.text;
      if (ROOT_NAMES.has(name)) return true;
      for (const target of resolveNamedFns(ctx, mod, name)) {
        if (startsFn(ctx, target.mod, target.fn, memo, visiting)) return true;
      }
    } else if (ts.isPropertyAccessExpression(callee) && ts.isIdentifier(callee.expression)) {
      const targetAbs = mod.namespaces.get(callee.expression.text);
      if (targetAbs !== null && targetAbs !== undefined && existsSync(targetAbs)) {
        const target = loadModule(ctx, targetAbs);
        const fn = target.topFns.get(callee.name.text);
        if (fn && startsFn(ctx, target, fn, memo, visiting)) return true;
      }
    }
    // a callback passed by reference to a helper reaches whatever it calls
    for (let i = 0; i < node.arguments.length; i += 1) {
      const arg = node.arguments[i]!;
      if (ts.isIdentifier(arg)) {
        const name = arg.text;
        if (ROOT_NAMES.has(name)) return true;
        for (const target of resolveNamedFns(ctx, mod, name)) {
          if (startsFn(ctx, target.mod, target.fn, memo, visiting)) return true;
        }
      }
    }
  }
  let found = false;
  ts.forEachChild(node, (child) => {
    if (found) return;
    if (nodeStarts(ctx, mod, child, memo, visiting)) found = true;
  });
  return found;
}

function scanTsTestFile(
  ctx: ScanContext,
  abs: string,
  rel: string,
  project: string,
): { cases: StartingCase[]; hooks: HookStart[] } {
  const mod = loadModule(ctx, abs);
  const sf = mod.sf;
  const cases: StartingCase[] = [];
  const hooks: HookStart[] = [];
  const memo = new Map<ts.FunctionLikeDeclaration, boolean>();
  const visiting = new Set<ts.FunctionLikeDeclaration>();

  const describePathOf = (node: ts.Node): string[] => {
    const path: string[] = [];
    let at: ts.Node | undefined = node.parent;
    while (at !== undefined) {
      if (ts.isCallExpression(at)) {
        const decl = declarationInfo(mod, at);
        if (decl !== null && decl.kind === 'describe') {
          const title = titlePart(at.arguments[0], sf, decl.table);
          path.unshift(title.pattern === '' ? '*' : title.pattern);
        }
      }
      at = at.parent;
    }
    return path;
  };

  const walk = (node: ts.Node): void => {
    if (ts.isCallExpression(node)) {
      const parent = node.parent;
      const isInnerCollector = parent !== undefined && ts.isCallExpression(parent) && parent.expression === node;
      if (!isInnerCollector) {
        const callee = node.expression;
        if (ts.isIdentifier(callee) && /^(?:beforeAll|beforeEach|afterAll|afterEach)$/.test(callee.text)) {
          const fn = functionArg(node.arguments, 0);
          if (fn !== null && startsFn(ctx, mod, fn, memo, visiting)) {
            const path = describePathOf(node);
            const name = path.length > 0 ? path.join(' ') : rel;
            const fullTitle = `hook:${name}`;
            hooks.push({ project, file: rel, fullTitle, name, line: lineOf(sf, node) });
          }
        } else {
          const decl = declarationInfo(mod, node);
          if (decl !== null && decl.kind === 'case') {
            const title = titlePart(node.arguments[0], sf, decl.table);
            const fn = functionArg(node.arguments, 1);
            if (fn !== null && startsFn(ctx, mod, fn, memo, visiting)) {
              const path = describePathOf(node);
              const pattern = [...path, title.pattern].filter((s) => s !== '').join(' ').trim();
              cases.push({
                project,
                file: rel,
                title: pattern,
                pattern,
                isTable: decl.table,
                line: lineOf(sf, node),
              });
            }
          }
        }
      }
    }
    ts.forEachChild(node, walk);
  };
  walk(sf);
  return { cases, hooks };
}

const lineOf = (sf: ts.SourceFile, node: ts.Node): number => {
  const pos = node.getStart(sf);
  const lc = sf.getLineAndCharacterOfPosition(pos);
  return lc.line + 1;
};

// ---------------------------------------------------------------------------
// Rust scanning

interface RustFn {
  readonly name: string;
  readonly line: number;
  readonly body: string;
  readonly tested: boolean;
}

const stripRustNoise = (text: string): string => {
  // blank line and block comments and string/char contents for brace matching, keeping lengths
  let out = '';
  let i = 0;
  while (i < text.length) {
    const ch = text[i]!;
    const next = text[i + 1];
    if (ch === '/' && next === '/') {
      while (i < text.length && text[i] !== '\n') {
        out += ' ';
        i += 1;
      }
      continue;
    }
    if (ch === '/' && next === '*') {
      let depth = 1;
      out += '  ';
      i += 2;
      while (i < text.length && depth > 0) {
        if (text[i] === '/' && text[i + 1] === '*') {
          depth += 1;
          out += '  ';
          i += 2;
        } else if (text[i] === '*' && text[i + 1] === '/') {
          depth -= 1;
          out += '  ';
          i += 2;
        } else {
          out += text[i] === '\n' ? '\n' : ' ';
          i += 1;
        }
      }
      continue;
    }
    if (ch === '"') {
      // raw strings r#"..."# are rare in test files; a plain string keeps its content length
      out += '"';
      i += 1;
      while (i < text.length) {
        const c = text[i]!;
        if (c === '\\') {
          out += '  ';
          i += 2;
          continue;
        }
        if (c === '"') {
          out += '"';
          i += 1;
          break;
        }
        out += c === '\n' ? '\n' : ' ';
        i += 1;
      }
      continue;
    }
    if (ch === "'" && !/[A-Za-z0-9_]/.test(next ?? '') && next !== '\\') {
      // a char literal like '{' or '}'
      if (text[i + 2] === "'") {
        out += '   ';
        i += 3;
        continue;
      }
    }
    if (ch === "'" && next === '\\') {
      const end = text.indexOf("'", i + 2);
      if (end >= 0 && end - i <= 8) {
        out += ' '.repeat(end - i + 1);
        i = end + 1;
        continue;
      }
    }
    out += ch;
    i += 1;
  }
  return out;
};

const rustFunctions = (text: string): RustFn[] => {
  const clean = stripRustNoise(text);
  const fns: RustFn[] = [];
  const fnRe = /\bfn\s+([A-Za-z_][A-Za-z0-9_]*)\s*(?:<[^>{}]*>)?\s*\(/g;
  let m: RegExpExecArray | null;
  while ((m = fnRe.exec(clean)) !== null) {
    const name = m[1]!;
    // find the opening brace of the function body after the matching parameter list
    let i = fnRe.lastIndex - 1;
    let depth = 0;
    while (i < clean.length) {
      const c = clean[i]!;
      if (c === '(') depth += 1;
      else if (c === ')') {
        depth -= 1;
        if (depth === 0) {
          i += 1;
          break;
        }
      }
      i += 1;
    }
    let brace = clean.indexOf('{', i);
    const semi = clean.indexOf(';', i);
    if (brace < 0 || (semi >= 0 && semi < brace)) continue;
    let d = 0;
    let j = brace;
    while (j < clean.length) {
      if (clean[j] === '{') d += 1;
      else if (clean[j] === '}') {
        d -= 1;
        if (d === 0) {
          j += 1;
          break;
        }
      }
      j += 1;
    }
    const body = text.slice(brace, j);
    const before = text.slice(Math.max(0, m.index - 240), m.index);
    const tested = /#\s*\[\s*test\s*\]/.test(before);
    const line = text.slice(0, m.index).split('\n').length;
    fns.push({ name, line, body, tested });
  }
  return fns;
};

const RUST_STRONG = /CARGO_BIN_EXE_|current_exe|CTX_STORE_RESOLVER|\.contexture\/storage\/scripts|\.contexture\/storage\/drivers/;
const RUST_HOST_LITERAL = /^\s*(?:&)?\s*"(?:git|sh|bash|awk|date|ps|mkfifo|sleep|true|cargo|bun|ping|cmd|icacls|subst|tar|curl|perl|sqlite3|sqlite|env|getconf|cp|find|grep)(?:\.exe)?"\s*$/;
const RUST_PRODUCT_LITERAL = /"(?:ctx|docs|ast-doc-graph|toolchain-filter|store-data|store-clear|driver-resolver|driver-behavior)(?:\.exe)?"/;

const commandArgs = (body: string): string[] => {
  const args: string[] = [];
  const re = /\bCommand::new\s*\(/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(body)) !== null) {
    let i = re.lastIndex;
    let depth = 1;
    const start = i;
    while (i < body.length && depth > 0) {
      if (body[i] === '(') depth += 1;
      else if (body[i] === ')') depth -= 1;
      i += 1;
    }
    args.push(body.slice(start, i - 1).trim());
  }
  return args;
};

function scanRustFile(text: string, rel: string, project: string): CargoStart[] {
  const fns = rustFunctions(text);
  const byName = new Map<string, RustFn[]>();
  for (const fn of fns) {
    const arr = byName.get(fn.name) ?? [];
    arr.push(fn);
    byName.set(fn.name, arr);
  }
  const productPathFns = new Set<string>();
  for (const fn of fns) {
    if (/CTX_STORE_RESOLVER|with_file_name|CARGO_BIN_EXE_|current_exe|\.contexture\/storage/.test(fn.body) && !/\bCommand::new\s*\(/.test(fn.body)) productPathFns.add(fn.name);
  }
  const memo = new Map<string, boolean>();
  const visiting = new Set<string>();
  const localProductVars = (fn: RustFn): Set<string> => {
    const vars = new Set<string>();
    const re = /\blet\s+(?:mut\s+)?([A-Za-z_][A-Za-z0-9_]*)[^=]*=\s*([^;]+);/g;
    let m: RegExpExecArray | null;
    let changed = true;
    while (changed) {
      changed = false;
      re.lastIndex = 0;
      while ((m = re.exec(fn.body)) !== null) {
        const name = m[1]!;
        if (vars.has(name)) continue;
        const rhs = m[2]!;
        if (RUST_STRONG.test(rhs) || /\.contexture/.test(rhs) || RUST_PRODUCT_LITERAL.test(rhs)) {
          vars.add(name);
          changed = true;
          continue;
        }
        for (const v of vars) {
          if (new RegExp(`\\b${v}\\b`).test(rhs)) {
            vars.add(name);
            changed = true;
            break;
          }
        }
      }
    }
    return vars;
  };
  const productCommand = (fn: RustFn): boolean => {
    const args = commandArgs(fn.body);
    if (args.length === 0) return false;
    const vars = localProductVars(fn);
    const strong = RUST_STRONG.test(fn.body);
    for (const arg of args) {
      if (RUST_HOST_LITERAL.test(arg)) continue;
      if (RUST_STRONG.test(arg) || /\.contexture/.test(arg) || RUST_PRODUCT_LITERAL.test(arg)) return true;
      for (const v of vars) if (new RegExp(`\\b${v}\\b`).test(arg)) return true;
      for (const f of productPathFns) if (new RegExp(`\\b${f}\\s*\\(`).test(arg)) return true;
      if (strong) return true;
    }
    return false;
  };
  const starts = (fn: RustFn): boolean => {
    const known = memo.get(fn.name);
    if (known !== undefined) return known;
    if (visiting.has(fn.name)) return false;
    visiting.add(fn.name);
    let result = productCommand(fn);
    if (!result) {
      const identRe = /\b([A-Za-z_][A-Za-z0-9_]*)\s*\(/g;
      let m: RegExpExecArray | null;
      while (!result && (m = identRe.exec(fn.body)) !== null) {
        const callee = m[1]!;
        if (callee === 'Command' || callee === 'new' || callee === 'fn' || callee === 'if' || callee === 'while' || callee === 'for' || callee === 'match' || callee === 'expect' || callee === 'unwrap' || callee === 'join' || callee === 'format' || callee === 'vec') continue;
        const targets = byName.get(callee);
        if (!targets) continue;
        for (const t of targets) {
          if (t !== fn && starts(t)) {
            result = true;
            break;
          }
        }
      }
    }
    visiting.delete(fn.name);
    memo.set(fn.name, result);
    return result;
  };
  const out: CargoStart[] = [];
  for (const fn of fns) {
    if (!fn.tested) continue;
    if (starts(fn)) out.push({ project, file: rel, fnName: fn.name, line: fn.line });
  }
  return out;
}

// ---------------------------------------------------------------------------
// scanning the tree

const listTsFiles = (dir: string, out: string[]): void => {
  if (!existsSync(dir)) return;
  let names: string[];
  try {
    names = readdirSync(dir).sort();
  } catch {
    return;
  }
  for (const name of names) {
    if (name === 'node_modules' || name === '.contexture' || name === '.git') continue;
    const p = join(dir, name);
    let st;
    try {
      st = statSync(p);
    } catch {
      continue;
    }
    if (st.isDirectory()) listTsFiles(p, out);
    else if (st.isFile() && name.endsWith('.test.ts')) out.push(p);
  }
};

const listRustTestFiles = (dir: string, out: string[]): void => {
  if (!existsSync(dir)) return;
  let names: string[];
  try {
    names = readdirSync(dir).sort();
  } catch {
    return;
  }
  for (const name of names) {
    if (name === 'target' || name === 'node_modules' || name === '.contexture' || name === '.git') continue;
    const p = join(dir, name);
    let st;
    try {
      st = statSync(p);
    } catch {
      continue;
    }
    if (st.isDirectory()) {
      listRustTestFiles(p, out);
    } else if (st.isFile() && name.endsWith('.rs') && posixPath(p).includes('/tests/')) {
      out.push(p);
    }
  }
};

export function scanClosedList(root: string = ROOT): ClosedListScan {
  const ctx: ScanContext = { root, modules: new Map() };
  const testFiles: string[] = [];
  for (const project of CORE_VITEST_PROJECTS) {
    listTsFiles(join(root, 'tests', project), testFiles);
  }
  listTsFiles(join(root, 'tests', 'fixtures', 'worked-package', 'tests'), testFiles);
  for (const ext of EXTENSION_PROJECTS) {
    listTsFiles(join(root, 'extensions', ext, 'tests'), testFiles);
  }
  const startingCases: StartingCase[] = [];
  const hookStarts: HookStart[] = [];
  const scannedProjects = new Set<string>();
  const relFiles: string[] = [];
  for (const abs of testFiles) {
    const rel = posixPath(relative(root, abs));
    const project = projectOfRel(rel);
    if (project === null) continue;
    scannedProjects.add(project);
    relFiles.push(rel);
    const scanned = scanTsTestFile(ctx, abs, rel, project);
    startingCases.push(...scanned.cases);
    hookStarts.push(...scanned.hooks);
  }

  const rustFiles: string[] = [];
  listRustTestFiles(join(root, 'base', 'crates'), rustFiles);
  for (const ext of EXTENSION_PROJECTS) listRustTestFiles(join(root, 'extensions', ext, 'rust'), rustFiles);
  const cargoStarts: CargoStart[] = [];
  const relRust: string[] = [];
  for (const abs of rustFiles) {
    const rel = posixPath(relative(root, abs));
    const project = projectOfRel(rel);
    if (project === null || !CARGO_SET.has(project)) continue;
    scannedProjects.add(project);
    relRust.push(rel);
    cargoStarts.push(...scanRustFile(readFileSync(abs, 'utf8'), rel, project));
  }

  const byKey = <T>(items: readonly T[], key: (t: T) => string): T[] => {
    const seen = new Set<string>();
    const out: T[] = [];
    for (const item of items) {
      const k = key(item);
      if (seen.has(k)) continue;
      seen.add(k);
      out.push(item);
    }
    return out.sort((a, b) => {
      const ka = key(a);
      const kb = key(b);
      return cmp(ka, kb);
    });
  };

  return {
    startingCases: byKey(startingCases, (c) => `${c.project}\u0000${c.file}\u0000${c.title}`),
    hookStarts: byKey(hookStarts, (h) => `${h.project}\u0000${h.file}\u0000${h.fullTitle}`),
    cargoStarts: byKey(cargoStarts, (c) => `${c.project}\u0000${c.file}\u0000${c.fnName}`),
    projects: [...scannedProjects].sort(),
    testFiles: relFiles.sort(),
    rustFiles: relRust.sort(),
  };
}

function projectOfRel(rel: string): string | null {
  const p = rel.replace(/\\/g, '/');
  if (p.startsWith('extensions/')) {
    const v = /^extensions\/([^/]+)\/tests\/.+\.test\.ts$/.exec(p);
    if (v && EXTENSION_SET.has(v[1]!)) return v[1]!;
    const c = /^extensions\/([^/]+)\/rust\/(?:.+\/)?tests\/.+\.rs$/.exec(p);
    if (c && EXTENSION_SET.has(c[1]!)) return `cargo-${c[1]!}`;
    return null;
  }
  if (p.startsWith('base/')) {
    if (/^base\/crates\/(?:.+\/)?tests\/.+\.rs$/.test(p)) return 'cargo-base';
    return null;
  }
  if (p.startsWith('tests/fixtures/worked-package/tests/') && p.endsWith('.test.ts')) return 'packages';
  for (const proj of CORE_VITEST_PROJECTS) {
    if (p.startsWith(`tests/${proj}/`) && p.endsWith('.test.ts')) return proj;
  }
  return null;
}

// ---------------------------------------------------------------------------
// checking

export interface CheckClosedListOptions {
  readonly root?: string;
  readonly ledgerText: string;
  readonly report?: string;
}

export function checkClosedList(options: CheckClosedListOptions): ClosedListResult {
  const root = options.root ?? ROOT;
  const parsed = parseClosedList(options.ledgerText);
  const errors: string[] = [...parsed.errors];
  const scan = scanClosedList(root);

  const vitestRows = parsed.rows.filter((r) => VITEST_SET.has(r.project) && !r.fullTitle.startsWith('hook:'));
  const hookRows = parsed.rows.filter((r) => VITEST_SET.has(r.project) && r.fullTitle.startsWith('hook:'));
  const cargoRows = parsed.rows.filter((r) => CARGO_SET.has(r.project));

  const casesByFile = new Map<string, StartingCase[]>();
  for (const c of scan.startingCases) {
    const arr = casesByFile.get(c.file) ?? [];
    arr.push(c);
    casesByFile.set(c.file, arr);
  }
  const unnamedDeclKeys = new Set<string>();
  for (const decl of scan.startingCases) {
    const rows = vitestRows.filter((r) => r.file === decl.file);
    const matched = rows.some((r) => declMatchesRow(decl, r.fullTitle));
    if (!matched) {
      unnamedDeclKeys.add(`${decl.file}\u0000${decl.pattern}`);
      errors.push(`UNNAMED starting case ${decl.file} :: ${decl.title}`);
    }
  }
  for (const row of vitestRows) {
    const decls = casesByFile.get(row.file) ?? [];
    const matched = decls.some((d) => declMatchesRow(d, row.fullTitle));
    if (!matched) errors.push(`STALE row ${row.file} :: ${row.fullTitle} (line ${row.line})`);
  }

  const hookKeys = new Set(scan.hookStarts.map((h) => `${h.file}\u0000${h.fullTitle}`));
  for (const h of scan.hookStarts) {
    const named = hookRows.some((r) => r.file === h.file && r.fullTitle === h.fullTitle);
    if (!named) errors.push(`UNNAMED hook start ${h.file} :: ${h.fullTitle} (no row)`);
  }
  for (const row of hookRows) {
    if (!hookKeys.has(`${row.file}\u0000${row.fullTitle}`)) errors.push(`STALE row ${row.file} :: ${row.fullTitle} (line ${row.line})`);
  }

  const cargoKeys = new Set(scan.cargoStarts.map((c) => `${c.file}\u0000${c.fnName}`));
  for (const c of scan.cargoStarts) {
    const named = cargoRows.some((r) => r.file === c.file && (r.fullTitle === c.fnName || r.fullTitle === `${c.file}::${c.fnName}`));
    if (!named) errors.push(`UNNAMED cargo start ${c.file} :: ${c.fnName} (no row)`);
  }
  for (const row of cargoRows) {
    const fnName = row.fullTitle.startsWith(`${row.file}::`) ? row.fullTitle.slice(row.file.length + 2) : row.fullTitle;
    if (!cargoKeys.has(`${row.file}\u0000${fnName}`)) errors.push(`ABSENT rust fn ${row.file} :: ${fnName} (line ${row.line})`);
  }

  let startingCount = scan.startingCases.length;
  if (options.report !== undefined) {
    let reportTests: ReturnType<typeof parseReport>;
    try {
      reportTests = parseReport(options.report);
    } catch (err) {
      errors.push(`report: ${(err as Error).message}`);
      reportTests = [];
    }
    let expanded = 0;
    const reportUnnamed = new Set<string>();
    for (const t of reportTests) {
      const decls = (casesByFile.get(t.file) ?? []).filter((d) => declMatchesExpanded(d, t.fullTitle));
      if (decls.length === 0) continue;
      expanded += 1;
      const named = vitestRows.some((r) => r.file === t.file && rowMatchesExpanded(r.fullTitle, t.fullTitle));
      if (!named) {
        const allDeclsUnnamed = decls.every((d) => unnamedDeclKeys.has(`${d.file}\u0000${d.pattern}`));
        const key = `${t.file}\u0000${t.fullTitle}`;
        if (!allDeclsUnnamed && !reportUnnamed.has(key)) {
          reportUnnamed.add(key);
          errors.push(`UNNAMED starting case ${t.file} :: ${t.fullTitle} (report)`);
        }
      }
    }
    if (reportTests.length > 0 || expanded > 0) startingCount = expanded;
  }

  return {
    ok: errors.length === 0,
    errors,
    startingCases: startingCount,
    hookStarts: scan.hookStarts.length,
    cargoStarts: scan.cargoStarts.length,
    projects: scan.projects.length,
    rows: parsed.rows.length,
  };
}

export const countLine = (r: Pick<ClosedListResult, 'startingCases' | 'hookStarts' | 'cargoStarts' | 'projects' | 'rows'>): string =>
  `closed list: ok (${r.startingCases} starting cases, ${r.hookStarts} hook starts, ${r.cargoStarts} cargo starts, ${r.projects} projects, ${r.rows} rows)`;

// ---------------------------------------------------------------------------
// command line

const isMain = (): boolean => {
  const argv = process.argv[1];
  return argv !== undefined && pathToFileURL(argv).href === import.meta.url;
};

function usage(message?: string): never {
  if (message !== undefined) process.stderr.write(`closed-list: ${message}\n`);
  process.stderr.write('usage: bun tests/support/closed-list.ts [--report=<json>] [--root=<dir>] [--ledger=<path>]\n');
  process.exit(2);
}

function main(): void {
  const args = process.argv.slice(2);
  let reportPath: string | undefined;
  let root = ROOT;
  let ledgerPath: string | undefined;
  for (const arg of args) {
    if (arg.startsWith('--report=')) reportPath = arg.slice('--report='.length);
    else if (arg.startsWith('--root=')) root = resolve(arg.slice('--root='.length));
    else if (arg.startsWith('--ledger=')) ledgerPath = resolve(arg.slice('--ledger='.length));
    else usage(`unknown argument '${arg}'`);
  }
  const ledger = ledgerPath ?? join(root, 'tests', 'ledger', 'closed-list.tsv');
  let ledgerText: string;
  try {
    ledgerText = readFileSync(ledger, 'utf8');
  } catch (err) {
    process.stderr.write(`closed-list: cannot read ledger ${ledger}: ${(err as Error).message}\n`);
    process.exit(2);
  }
  let reportText: string | undefined;
  if (reportPath !== undefined) {
    try {
      reportText = readFileSync(reportPath, 'utf8');
    } catch (err) {
      process.stderr.write(`closed-list: cannot read report ${reportPath}: ${(err as Error).message}\n`);
      process.exit(2);
    }
    try {
      JSON.parse(reportText);
    } catch (err) {
      process.stderr.write(`closed-list: cannot parse report ${reportPath}: ${(err as Error).message}\n`);
      process.exit(2);
    }
  }
  const result = checkClosedList({ root, ledgerText, report: reportText });
  if (!result.ok) {
    for (const e of result.errors) process.stderr.write(`${e}\n`);
    process.exit(1);
  }
  process.stdout.write(`${countLine(result)}\n`);
}

if (isMain()) main();
