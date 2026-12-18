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
// A starting declaration is a case (or hook) whose body reaches a product doorway, transitively
// through functions in the test file and its support modules (local and imported definitions,
// methods of an object returned by a factory, callbacks passed inline or by reference, object
// property callbacks), or by a direct child_process call that spawns a built or placed product
// program. The launch and exec doorways are classified by the command they name: a product
// binary name or path, a CTX/NATIVE_BINARY/CTX_BIN/driverPath/resolver/SCRIPTS variable or
// product-returning helper, or a product script (install.sh, storage scripts, module scripts,
// CARGO_BIN_EXE_*) is a start; host tools (git, awk, tar, date, ps, mkfifo, sleep, true, cargo,
// bun, node, vitest) and a shell wrapper whose arguments name no product start nothing. A local
// wrapper named store or unit that returns an object is not a start by its name, and an
// identifier passed as a call argument is a callback only when it resolves to a starting
// function. Describe and case aliases (const suite = describe.concurrent, hostIt, posixIt, loop
// collectors), template and dynamic titles, table wildcards, and branch reachability under
// literal arguments (docsStore withKeys=false) are tracked. A hook start's wildcard title from a
// describe.each table matches either wildcard or expanded hook rows in the ledger. With a report,
// a report title matching a non-starting declaration in the same file (exact or wildcard pattern)
// is never claimed by a starting wildcard declaration; an exact starting declaration keeps its
// exact title, and every expanded title a starting wildcard claims must be named by a row.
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

const PRODUCT_LITERAL_NAMES = new Set(['ctx', 'docs', 'ast-doc-graph', 'toolchain-filter', 'store-data', 'store-clear', 'store-move', 'driver-resolver', 'driver-behavior']);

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

export interface CaseDeclaration extends StartingCase {
  readonly starts: boolean;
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
  readonly caseDeclarations: readonly CaseDeclaration[];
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

const patternMatchesPattern = (a: string, b: string): boolean => {
  if (a === b) return true;
  const aw = a.includes('*');
  const bw = b.includes('*');
  if (!aw && !bw) return false;
  if (!aw) return bw && globMatch(b, a);
  if (!bw) return globMatch(a, b);
  return globMatch(a, b.replace(/\*/g, 'x')) || globMatch(b, a.replace(/\*/g, 'x'));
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

type CollectorKind = 'case' | 'describe';

interface ModuleInfo {
  readonly abs: string;
  readonly rel: string;
  readonly sf: ts.SourceFile;
  readonly imports: Map<string, ImportBinding>;
  readonly namespaces: Map<string, string | null>;
  readonly topFns: Map<string, ts.FunctionLikeDeclaration>;
  readonly topVars: Map<string, { expr: ts.Expression; site: ts.Node }>;
  readonly assignments: Map<string, ts.Expression[]>;
  readonly aliases: Map<string, CollectorKind>;
  readonly bindingAliases: Map<ts.Identifier, CollectorKind>;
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
    topFns: new Map(),
    topVars: new Map(),
    assignments: new Map(),
    aliases: new Map(),
    bindingAliases: new Map(),
    childNames: new Set(),
    childNamespaces: new Set(),
    caseRoots: new Set(['it', 'test']),
    describeRoots: new Set(['describe']),
    wrapperAliases: new Set(),
  };
  ctx.modules.set(abs, info);

  const addTopFn = (name: string, node: ts.FunctionLikeDeclaration): void => {
    info.topFns.set(name, node);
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
      if (top) addTopFn(node.name.text, node);
    }
    if (ts.isVariableDeclaration(node)) {
      const init = node.initializer;
      if (ts.isIdentifier(node.name) && init !== undefined) {
        const parent = node.parent;
        const statement = parent && ts.isVariableDeclarationList(parent) ? parent.parent : undefined;
        const top = statement !== undefined && ts.isVariableStatement(statement) && statement.parent !== undefined && ts.isSourceFile(statement.parent);
        if (top) info.topVars.set(node.name.text, { expr: init, site: node });
        if (ts.isArrowFunction(init) || ts.isFunctionExpression(init)) {
          if (top) addTopFn(node.name.text, init);
        }
        if (ts.isCallExpression(init) && ts.isIdentifier(init.expression) && POSIX_WRAPPERS.has(init.expression.text)) {
          info.wrapperAliases.add(node.name.text);
        }
      }
      if (ts.isObjectBindingPattern(node.name) && init && ts.isCallExpression(init) && ts.isIdentifier(init.expression) && POSIX_WRAPPERS.has(init.expression.text)) {
        for (const el of node.name.elements) {
          if (!ts.isIdentifier(el.name)) continue;
          const prop = el.propertyName && ts.isIdentifier(el.propertyName) ? el.propertyName.text : el.name.text;
          if (prop === 'it') {
            info.caseRoots.add(el.name.text);
            info.bindingAliases.set(el.name, 'case');
          }
          if (prop === 'describe') {
            info.describeRoots.add(el.name.text);
            info.bindingAliases.set(el.name, 'describe');
          }
        }
      }
    }
    if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.EqualsToken && ts.isIdentifier(node.left)) {
      const arr = info.assignments.get(node.left.text) ?? [];
      arr.push(node.right);
      info.assignments.set(node.left.text, arr);
    }
    ts.forEachChild(node, visit);
  };
  visit(sf);
  // resolve top-level aliases to a case or describe collector in a fixed point
  let changed = true;
  while (changed) {
    changed = false;
    for (const [name, binding] of info.topVars) {
      if (info.aliases.has(name)) continue;
      const kind = resolveCollectorKind(info, binding.expr, binding.site, new Set([name]));
      if (kind !== null) {
        info.aliases.set(name, kind);
        changed = true;
      }
    }
  }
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

function resolveCollectorKind(info: ModuleInfo, expr: ts.Expression, atNode: ts.Node, seen: Set<string>): CollectorKind | null {
  if (ts.isParenthesizedExpression(expr) || ts.isAsExpression(expr) || ts.isNonNullExpression(expr) || ts.isSatisfiesExpression(expr)) {
    return resolveCollectorKind(info, expr.expression, atNode, seen);
  }
  if (ts.isIdentifier(expr)) {
    const name = expr.text;
    const binding = findEnclosingBinding(info, atNode, name);
    if (binding !== null) {
      if (binding.kind === 'var') {
        if (binding.collector !== undefined) return binding.collector;
        if (binding.initializer !== undefined && !seen.has(`v:${name}`)) {
          const next = new Set(seen);
          next.add(`v:${name}`);
          return resolveCollectorKind(info, binding.initializer, binding.site, next);
        }
      }
      if (binding.kind === 'param' || binding.kind === 'forof' || binding.kind === 'fn') return null;
      return null;
    }
    if (info.caseRoots.has(name)) return 'case';
    if (info.describeRoots.has(name)) return 'describe';
    const alias = info.aliases.get(name);
    if (alias !== undefined) return alias;
    return null;
  }
  if (ts.isPropertyAccessExpression(expr)) {
    const prop = expr.name.text;
    if (prop === 'it' || prop === 'describe') {
      const base = expr.expression;
      if (ts.isCallExpression(base) && ts.isIdentifier(base.expression)) {
        if (POSIX_WRAPPERS.has(base.expression.text) || info.wrapperAliases.has(base.expression.text)) return prop === 'it' ? 'case' : 'describe';
      }
      if (ts.isIdentifier(base) && info.wrapperAliases.has(base.text)) return prop === 'it' ? 'case' : 'describe';
    }
    const chain = chainInfo(info, expr, atNode, seen);
    return chain === null ? null : chain.root;
  }
  if (ts.isConditionalExpression(expr)) {
    const a = resolveCollectorKind(info, expr.whenTrue, atNode, seen);
    const b = resolveCollectorKind(info, expr.whenFalse, atNode, seen);
    return a !== null && a === b ? a : null;
  }
  return null;
}

function chainInfo(info: ModuleInfo, expr: ts.Expression, atNode: ts.Node, seen: Set<string> = new Set()): ChainInfo | null {
  if (ts.isParenthesizedExpression(expr) || ts.isAsExpression(expr) || ts.isNonNullExpression(expr) || ts.isSatisfiesExpression(expr)) {
    return chainInfo(info, expr.expression, atNode, seen);
  }
  if (ts.isIdentifier(expr)) {
    const kind = resolveCollectorKind(info, expr, atNode, seen);
    return kind === null ? null : { root: kind, methods: [] };
  }
  if (ts.isPropertyAccessExpression(expr)) {
    const prop = expr.name.text;
    if (ts.isIdentifier(expr.expression) && info.wrapperAliases.has(expr.expression.text) && (prop === 'it' || prop === 'describe')) {
      return { root: prop === 'it' ? 'case' : 'describe', methods: [] };
    }
    if (ts.isCallExpression(expr.expression) && ts.isIdentifier(expr.expression.expression)) {
      const callee = expr.expression.expression.text;
      if ((POSIX_WRAPPERS.has(callee) || info.wrapperAliases.has(callee)) && (prop === 'it' || prop === 'describe')) {
        return { root: prop === 'it' ? 'case' : 'describe', methods: [] };
      }
    }
    const inner = chainInfo(info, expr.expression, atNode, seen);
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
    const chain = chainInfo(info, callee, call);
    if (chain === null) return null;
    const table = chain.methods.includes('each') || chain.methods.includes('for');
    return { kind: chain.root, table };
  }
  if (ts.isCallExpression(callee)) {
    const innerCallee = callee.expression;
    if (!ts.isIdentifier(innerCallee) && !ts.isPropertyAccessExpression(innerCallee)) return null;
    const chain = chainInfo(info, innerCallee, call);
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

function titlePart(node: ts.Expression | undefined, _sf: ts.SourceFile, table: boolean): TitlePart {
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
    const left = titlePart(node.left, _sf, table);
    const right = titlePart(node.right, _sf, table);
    const raw = left.raw + right.raw;
    return { raw, pattern: left.pattern + right.pattern, isStatic: left.isStatic && right.isStatic };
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

// ---------------------------------------------------------------------------
// scopes, bindings and product value analysis

type Binding =
  | {
      readonly kind: 'var';
      readonly name: string;
      readonly decl: ts.Node;
      readonly site: ts.Node;
      readonly initializer?: ts.Expression;
      readonly patternInit?: ts.Expression;
      readonly collector?: CollectorKind;
    }
  | { readonly kind: 'param'; readonly name: string; readonly fn: ts.FunctionLikeDeclaration }
  | { readonly kind: 'forof'; readonly name: string; readonly collection: ts.Expression; readonly site: ts.Node }
  | { readonly kind: 'fn'; readonly name: string; readonly fn: ts.FunctionLikeDeclaration; readonly site: ts.Node };

interface ParamBindings {
  readonly literals: Map<string, string | boolean | number>;
  readonly taint: Set<string>;
  readonly methods: Map<string, { mod: ModuleInfo; fn: ts.FunctionLikeDeclaration }[]>;
}

interface AnalysisState {
  readonly memo: Map<ts.FunctionLikeDeclaration, Map<string, boolean>>;
  readonly visiting: Set<ts.FunctionLikeDeclaration>;
  readonly paramBindings: Map<ts.FunctionLikeDeclaration, ParamBindings>;
  readonly returnsSeen: Set<ts.FunctionLikeDeclaration>;
}

const emptyParamBindings = (): ParamBindings => ({ literals: new Map(), taint: new Set(), methods: new Map() });

function findPatternIdentifier(name: ts.BindingName, target: string): ts.Identifier | null {
  if (ts.isIdentifier(name)) return name.text === target ? name : null;
  for (const el of name.elements) {
    if (ts.isOmittedExpression(el)) continue;
    const found = findPatternIdentifier(el.name, target);
    if (found !== null) return found;
  }
  return null;
}

function bindingFromVarDecl(info: ModuleInfo, decl: ts.VariableDeclaration, target: string, site: ts.Node): Binding | null {
  if (ts.isIdentifier(decl.name)) {
    if (decl.name.text !== target) return null;
    const init = decl.initializer;
    return { kind: 'var', name: target, decl, site, initializer: init, ...(init === undefined ? {} : {}) };
  }
  const id = findPatternIdentifier(decl.name, target);
  if (id === null) return null;
  const collector = info.bindingAliases.get(id);
  return {
    kind: 'var',
    name: target,
    decl,
    site,
    patternInit: decl.initializer,
    ...(collector === undefined ? {} : { collector }),
  };
}

function findEnclosingBinding(info: ModuleInfo, node: ts.Node, name: string): Binding | null {
  let cur: ts.Node | undefined = node;
  while (cur !== undefined) {
    if (ts.isFunctionLike(cur)) {
      const fn = cur as ts.FunctionLikeDeclaration;
      for (const param of fn.parameters) {
        if (findPatternIdentifier(param.name, name) !== null) {
          return { kind: 'param', name, fn };
        }
      }
    }
    if (ts.isBlock(cur) || ts.isCaseClause(cur) || ts.isDefaultClause(cur)) {
      const statements = cur.statements;
      for (const stmt of statements) {
        if (ts.isVariableStatement(stmt)) {
          for (const decl of stmt.declarationList.declarations) {
            const b = bindingFromVarDecl(info, decl, name, decl);
            if (b !== null) return b;
          }
        }
        if (ts.isFunctionDeclaration(stmt) && stmt.name?.text === name) {
          return { kind: 'fn', name, fn: stmt, site: cur };
        }
      }
    }
    if (ts.isForOfStatement(cur) || ts.isForInStatement(cur)) {
      const init = cur.initializer;
      if (ts.isVariableDeclarationList(init)) {
        for (const decl of init.declarations) {
          if (findPatternIdentifier(decl.name, name) !== null) {
            if (ts.isForOfStatement(cur)) return { kind: 'forof', name, collection: cur.expression, site: decl };
          }
        }
      }
    }
    if (ts.isForStatement(cur) && cur.initializer !== undefined && ts.isVariableDeclarationList(cur.initializer)) {
      for (const decl of cur.initializer.declarations) {
        const b = bindingFromVarDecl(info, decl, name, decl);
        if (b !== null) return b;
      }
    }
    if (ts.isSourceFile(cur)) break;
    cur = cur.parent;
  }
  return null;
}

const unwrapExpr = (expr: ts.Expression): ts.Expression => {
  let e = expr;
  while (
    ts.isParenthesizedExpression(e) ||
    ts.isAsExpression(e) ||
    ts.isNonNullExpression(e) ||
    ts.isSatisfiesExpression(e) ||
    ts.isTypeAssertionExpression(e) ||
    ts.isAwaitExpression(e)
  ) {
    e = e.expression;
  }
  return e;
};

const PRODUCT_ARG_NAMES = new Set([...PRODUCT_LITERAL_NAMES].filter((n) => n !== 'ctx' && n !== 'docs'));
const PRODUCT_VAR_RE = /\b(?:CTX|NATIVE_BINARY|CTX_FILE|CTX_BIN|ctxBin|driverPath|resolver|engine|storeData|STORE_DATA|RESOLVER|SCRIPTS|rootBin|INSTALL_SH|shellCtx|moduleScript|execBytes|placeDist|CTX_TEST_BINARY|CARGO_BIN_EXE_[A-Za-z0-9_]+)\b/;
const PRODUCT_TEXT_RE = /(?:^|[/'"`\s])install\.sh\b|\bstorage\/scripts\b|\bstorage\/drivers\b|(?:^|\/)scripts\/|\.contexture\/extensions\/storage|\.contexture\/modules\/[^'"`\s)]*\/scripts|\.contexture\/ctx(?:\.exe)?\b|\b(?:store-data|store-clear|store-move|driver-resolver|driver-behavior|ast-doc-graph|toolchain-filter|placeDist)\b|\b(?:CTX_BIN|CTX_FILE|NATIVE_BINARY|CTX_TEST_BINARY|CARGO_BIN_EXE_[A-Za-z0-9_]+)\b/;

const productText = (text: string): boolean => {
  const trimmed = text.trim();
  if (PRODUCT_ARG_NAMES.has(trimmed)) return true;
  return PRODUCT_TEXT_RE.test(text);
};

const productVarText = (text: string): boolean => productText(text) || PRODUCT_VAR_RE.test(text);

const evalLiteral = (ctx: ScanContext, mod: ModuleInfo, expr: ts.Expression, analysis: AnalysisState, seen: Set<ts.Node>): string | boolean | number | undefined => {
  const e = unwrapExpr(expr);
  if (seen.has(e)) return undefined;
  seen.add(e);
  if (ts.isStringLiteral(e) || ts.isNoSubstitutionTemplateLiteral(e)) return e.text;
  if (ts.isNumericLiteral(e)) return Number(e.text);
  if (e.kind === ts.SyntaxKind.TrueKeyword) return true;
  if (e.kind === ts.SyntaxKind.FalseKeyword) return false;
  if (ts.isPrefixUnaryExpression(e) && e.operator === ts.SyntaxKind.ExclamationToken) {
    const v = evalLiteral(ctx, mod, e.operand, analysis, seen);
    return typeof v === 'boolean' ? !v : undefined;
  }
  if (ts.isBinaryExpression(e)) {
    const op = e.operatorToken.kind;
    if (op === ts.SyntaxKind.EqualsEqualsEqualsToken || op === ts.SyntaxKind.ExclamationEqualsEqualsToken || op === ts.SyntaxKind.EqualsEqualsToken || op === ts.SyntaxKind.ExclamationEqualsToken) {
      const l = evalLiteral(ctx, mod, e.left, analysis, seen);
      const r = evalLiteral(ctx, mod, e.right, analysis, seen);
      if (l === undefined || r === undefined) return undefined;
      const eq = l === r;
      return op === ts.SyntaxKind.EqualsEqualsEqualsToken || op === ts.SyntaxKind.EqualsEqualsToken ? eq : !eq;
    }
    if (op === ts.SyntaxKind.AmpersandAmpersandToken || op === ts.SyntaxKind.BarBarToken) {
      const l = evalLiteral(ctx, mod, e.left, analysis, seen);
      if (op === ts.SyntaxKind.AmpersandAmpersandToken) {
        if (l === false) return false;
        const r = evalLiteral(ctx, mod, e.right, analysis, seen);
        return l === true ? r : undefined;
      }
      if (l === true) return true;
      const r = evalLiteral(ctx, mod, e.right, analysis, seen);
      return l === false ? r : undefined;
    }
  }
  if (ts.isIdentifier(e)) {
    const name = e.text;
    const binding = findEnclosingBinding(mod, e, name);
    if (binding !== null) {
      if (binding.kind === 'param') {
        return analysis.paramBindings.get(binding.fn)?.literals.get(name);
      }
      if (binding.kind === 'var') {
        if (binding.initializer !== undefined) return evalLiteral(ctx, mod, binding.initializer, analysis, seen);
        return undefined;
      }
      return undefined;
    }
    const top = mod.topVars.get(name);
    if (top !== undefined) return evalLiteral(ctx, mod, top.expr, analysis, seen);
    const imp = mod.imports.get(name);
    if (imp !== undefined && imp.abs !== null && existsSync(imp.abs)) {
      const target = loadModule(ctx, imp.abs);
      const tv = target.topVars.get(imp.exportName);
      if (tv !== undefined) return evalLiteral(ctx, target, tv.expr, analysis, seen);
    }
    return undefined;
  }
  return undefined;
};

function collectReturns(fn: ts.FunctionLikeDeclaration, out: ts.Expression[]): void {
  const body = fn.body;
  if (body === undefined) return;
  if (!ts.isBlock(body)) {
    out.push(body);
    return;
  }
  const visit = (node: ts.Node): void => {
    if (node !== body && ts.isFunctionLike(node)) return;
    if (ts.isReturnStatement(node) && node.expression !== undefined) out.push(node.expression);
    ts.forEachChild(node, visit);
  };
  visit(body);
}

const returnsProduct = (
  ctx: ScanContext,
  mod: ModuleInfo,
  fn: ts.FunctionLikeDeclaration,
  analysis: AnalysisState,
  seen: Set<ts.FunctionLikeDeclaration>,
): boolean => {
  if (seen.has(fn)) return false;
  seen.add(fn);
  const returns: ts.Expression[] = [];
  collectReturns(fn, returns);
  let found = false;
  for (const expr of returns) {
    if (productTaint(ctx, mod, expr, expr, analysis, new Set())) {
      found = true;
      break;
    }
  }
  seen.delete(fn);
  return found;
};

function resolveValueExpr(ctx: ScanContext, mod: ModuleInfo, expr: ts.Expression, seen: Set<ts.Node>): ts.Expression {
  const e = unwrapExpr(expr);
  if (seen.has(e)) return e;
  seen.add(e);
  if (ts.isIdentifier(e)) {
    const binding = findEnclosingBinding(mod, e, e.text);
    if (binding !== null) {
      if (binding.kind === 'var') {
        if (binding.initializer !== undefined) return resolveValueExpr(ctx, mod, binding.initializer, seen);
        if (binding.patternInit !== undefined) return resolveValueExpr(ctx, mod, binding.patternInit, seen);
      }
      return e;
    }
    const top = mod.topVars.get(e.text);
    if (top !== undefined) return resolveValueExpr(ctx, mod, top.expr, seen);
    return e;
  }
  if (ts.isConditionalExpression(e)) return e;
  return e;
}

function functionTargetsFromValue(
  ctx: ScanContext,
  mod: ModuleInfo,
  expr: ts.Expression,
  out: { mod: ModuleInfo; fn: ts.FunctionLikeDeclaration }[],
): void {
  const e = unwrapExpr(expr);
  if (ts.isArrowFunction(e) || ts.isFunctionExpression(e)) {
    out.push({ mod, fn: e });
    return;
  }
  if (ts.isIdentifier(e)) {
    out.push(...resolveCallFns(ctx, mod, e.text, e));
    return;
  }
  if (ts.isConditionalExpression(e)) {
    functionTargetsFromValue(ctx, mod, e.whenTrue, out);
    functionTargetsFromValue(ctx, mod, e.whenFalse, out);
  }
}

function forOfFunctionTargets(
  ctx: ScanContext,
  mod: ModuleInfo,
  binding: Extract<Binding, { kind: 'forof' }>,
  name: string,
): { mod: ModuleInfo; fn: ts.FunctionLikeDeclaration }[] {
  const out: { mod: ModuleInfo; fn: ts.FunctionLikeDeclaration }[] = [];
  if (!ts.isVariableDeclaration(binding.site) || !ts.isArrayBindingPattern(binding.site.name)) return out;
  const names = binding.site.name.elements.map((el) => (ts.isOmittedExpression(el) ? null : ts.isIdentifier(el.name) ? el.name.text : null));
  const idx = names.indexOf(name);
  if (idx < 0) return out;
  const collection = resolveValueExpr(ctx, mod, binding.collection, new Set());
  if (!ts.isArrayLiteralExpression(collection)) return out;
  for (const el of collection.elements) {
    if (ts.isSpreadElement(el)) continue;
    const row = unwrapExpr(el);
    if (ts.isArrayLiteralExpression(row)) {
      const value = row.elements[idx];
      if (value === undefined || ts.isOmittedExpression(value) || ts.isSpreadElement(value)) continue;
      functionTargetsFromValue(ctx, mod, value, out);
    } else if (ts.isConditionalExpression(row)) {
      for (const branch of [row.whenTrue, row.whenFalse]) {
        const rowExpr = unwrapExpr(branch);
        if (ts.isArrayLiteralExpression(rowExpr)) {
          const value = rowExpr.elements[idx];
          if (value !== undefined && !ts.isOmittedExpression(value) && !ts.isSpreadElement(value)) functionTargetsFromValue(ctx, mod, value, out);
        }
      }
    }
  }
  return out;
}

function resolveCallFns(ctx: ScanContext, mod: ModuleInfo, name: string, atNode: ts.Node): { mod: ModuleInfo; fn: ts.FunctionLikeDeclaration }[] {
  const binding = findEnclosingBinding(mod, atNode, name);
  if (binding !== null) {
    if (binding.kind === 'fn') return [{ mod, fn: binding.fn }];
    if (binding.kind === 'var' && binding.initializer !== undefined && (ts.isArrowFunction(binding.initializer) || ts.isFunctionExpression(binding.initializer))) {
      return [{ mod, fn: binding.initializer }];
    }
    if (binding.kind === 'forof') return forOfFunctionTargets(ctx, mod, binding, name);
    return [];
  }
  const local = mod.topFns.get(name);
  if (local !== undefined) return [{ mod, fn: local }];
  const imp = mod.imports.get(name);
  if (imp && imp.abs !== null && existsSync(imp.abs)) {
    const target = loadModule(ctx, imp.abs);
    const fn = target.topFns.get(imp.exportName) ?? target.topFns.get(name);
    if (fn !== undefined) return [{ mod: target, fn }];
  }
  return [];
}

function collectPropertyFns(
  ctx: ScanContext,
  mod: ModuleInfo,
  expr: ts.Expression,
  prop: string,
  atNode: ts.Node,
  out: { mod: ModuleInfo; fn: ts.FunctionLikeDeclaration }[],
  seen: Set<ts.Node>,
  analysis: AnalysisState,
): void {
  const e = unwrapExpr(expr);
  if (seen.has(e)) return;
  seen.add(e);
  if (ts.isIdentifier(e)) {
    const binding = findEnclosingBinding(mod, e, e.text);
    if (binding !== null) {
      if (binding.kind === 'param') {
        const pb = analysis.paramBindings.get(binding.fn);
        const methods = pb?.methods.get(`${e.text}.${prop}`);
        if (methods !== undefined) out.push(...methods);
      } else if (binding.kind === 'var') {
        if (binding.initializer !== undefined) collectPropertyFns(ctx, mod, binding.initializer, prop, binding.decl, out, seen, analysis);
        else if (binding.patternInit !== undefined) collectPropertyFns(ctx, mod, binding.patternInit, prop, binding.decl, out, seen, analysis);
      } else if (binding.kind === 'forof') {
        collectPropertyFns(ctx, mod, binding.collection, prop, binding.site, out, seen, analysis);
      }
      return;
    }
    const top = mod.topVars.get(e.text);
    if (top !== undefined) collectPropertyFns(ctx, mod, top.expr, prop, top.site, out, seen, analysis);
    return;
  }
  if (ts.isArrayLiteralExpression(e)) {
    for (const el of e.elements) {
      if (ts.isSpreadElement(el)) collectPropertyFns(ctx, mod, el.expression, prop, atNode, out, seen, analysis);
      else collectPropertyFns(ctx, mod, el, prop, atNode, out, seen, analysis);
    }
    return;
  }
  if (ts.isObjectLiteralExpression(e)) {
    for (const p of e.properties) {
      if (ts.isPropertyAssignment(p)) {
        const pname = ts.isIdentifier(p.name) || ts.isStringLiteral(p.name) ? p.name.text : '';
        if (pname !== prop) continue;
        const value = p.initializer;
        if (ts.isArrowFunction(value) || ts.isFunctionExpression(value)) out.push({ mod, fn: value });
        else if (ts.isIdentifier(value)) out.push(...resolveCallFns(ctx, mod, value.text, value));
        else if (ts.isCallExpression(value)) collectPropertyFns(ctx, mod, value, prop, atNode, out, seen, analysis);
      } else if (ts.isShorthandPropertyAssignment(p) && p.name.text === prop) {
        out.push(...resolveCallFns(ctx, mod, p.name.text, p.name));
      } else if (ts.isSpreadAssignment(p)) {
        // a spread object may carry the property too
        collectPropertyFns(ctx, mod, p.expression, prop, atNode, out, seen, analysis);
      }
    }
    return;
  }
  if (ts.isConditionalExpression(e)) {
    collectPropertyFns(ctx, mod, e.whenTrue, prop, atNode, out, seen, analysis);
    collectPropertyFns(ctx, mod, e.whenFalse, prop, atNode, out, seen, analysis);
    return;
  }
  if (ts.isCallExpression(e)) {
    if (ts.isIdentifier(e.expression)) {
      for (const target of resolveCallFns(ctx, mod, e.expression.text, e)) {
        const returns: ts.Expression[] = [];
        collectReturns(target.fn, returns);
        for (const r of returns) collectPropertyFns(ctx, target.mod, r, prop, target.fn, out, seen, analysis);
      }
    }
    return;
  }
}

function productTaint(
  ctx: ScanContext,
  mod: ModuleInfo,
  expr: ts.Expression,
  atNode: ts.Node,
  analysis: AnalysisState,
  seen: Set<ts.Node>,
): boolean {
  const e = unwrapExpr(expr);
  if (seen.has(e)) return false;
  seen.add(e);
  if (ts.isStringLiteral(e) || ts.isNoSubstitutionTemplateLiteral(e)) {
    return productText(e.text);
  }
  if (ts.isTemplateExpression(e)) {
    if (productText(e.head.text)) return true;
    for (const span of e.templateSpans) {
      if (productTaint(ctx, mod, span.expression, e, analysis, seen)) return true;
      if (productText(span.literal.text)) return true;
    }
    return false;
  }
  if (ts.isIdentifier(e)) {
    const name = e.text;
    const binding = findEnclosingBinding(mod, e, name);
    if (binding !== null) {
      if (binding.kind === 'param') {
        const pb = analysis.paramBindings.get(binding.fn);
        return pb !== undefined && pb.taint.has(name);
      }
      if (binding.kind === 'var') {
        if (binding.initializer !== undefined) return productTaint(ctx, mod, binding.initializer, binding.site, analysis, seen);
        if (binding.patternInit !== undefined) return productTaint(ctx, mod, binding.patternInit, binding.site, analysis, seen);
        return false;
      }
      return false;
    }
    const top = mod.topVars.get(name);
    if (top !== undefined) return productTaint(ctx, mod, top.expr, top.site, analysis, seen);
    const assigned = mod.assignments.get(name);
    if (assigned !== undefined) {
      for (const expr of assigned) {
        if (productTaint(ctx, mod, expr, expr, analysis, seen)) return true;
      }
    }
    const imp = mod.imports.get(name);
    if (imp && imp.abs !== null && existsSync(imp.abs)) {
      const target = loadModule(ctx, imp.abs);
      const tv = target.topVars.get(imp.exportName);
      if (tv !== undefined) return productTaint(ctx, target, tv.expr, tv.site, analysis, seen);
      const tf = target.topFns.get(imp.exportName) ?? target.topFns.get(name);
      if (tf !== undefined) return returnsProduct(ctx, target, tf, analysis, analysis.returnsSeen);
    }
    return PRODUCT_VAR_RE.test(name);
  }
  if (ts.isPropertyAccessExpression(e)) {
    if (PRODUCT_VAR_RE.test(e.name.text)) return true;
    if (productTaint(ctx, mod, e.expression, e, analysis, seen)) return true;
    return productVarText(e.getText(mod.sf));
  }
  if (ts.isCallExpression(e)) {
    if (ts.isIdentifier(e.expression) && (e.expression.text === 'exeName' || e.expression.text === 'placedName')) {
      const first = e.arguments[0];
      if (first !== undefined) {
        const a = unwrapExpr(first);
        if ((ts.isStringLiteral(a) || ts.isNoSubstitutionTemplateLiteral(a)) && PRODUCT_LITERAL_NAMES.has(a.text.trim())) return true;
      }
    }
    const returns: boolean = (() => {
      if (ts.isIdentifier(e.expression)) {
        for (const target of resolveCallFns(ctx, mod, e.expression.text, e)) {
          if (returnsProduct(ctx, target.mod, target.fn, analysis, analysis.returnsSeen)) return true;
        }
      }
      return false;
    })();
    if (returns) return true;
    if (ts.isIdentifier(e.expression) || ts.isPropertyAccessExpression(e.expression)) {
      if (productTaint(ctx, mod, e.expression, e, analysis, seen)) return true;
    }
    for (const arg of e.arguments) {
      if (ts.isSpreadElement(arg)) {
        if (productTaint(ctx, mod, arg.expression, e, analysis, seen)) return true;
      } else if (productTaint(ctx, mod, arg, e, analysis, seen)) return true;
    }
    if (ts.isIdentifier(e.expression) && (e.expression.text === 'join' || e.expression.text === 'resolve')) {
      const parts: string[] = [];
      let allLiteral = true;
      for (const arg of e.arguments) {
        const a = unwrapExpr(arg);
        if (ts.isStringLiteral(a) || ts.isNoSubstitutionTemplateLiteral(a)) parts.push(a.text);
        else {
          allLiteral = false;
          break;
        }
      }
      if (allLiteral && productText(parts.join('/'))) return true;
    }
    return productVarText(e.getText(mod.sf));
  }
  if (ts.isArrayLiteralExpression(e)) {
    for (const el of e.elements) {
      if (ts.isSpreadElement(el)) {
        if (productTaint(ctx, mod, el.expression, e, analysis, seen)) return true;
      } else if (productTaint(ctx, mod, el, e, analysis, seen)) return true;
    }
    return false;
  }
  if (ts.isSpreadElement(e)) return productTaint(ctx, mod, e.expression, atNode, analysis, seen);
  if (ts.isConditionalExpression(e)) {
    return productTaint(ctx, mod, e.whenTrue, e, analysis, seen) || productTaint(ctx, mod, e.whenFalse, e, analysis, seen);
  }
  if (ts.isBinaryExpression(e)) {
    return productTaint(ctx, mod, e.left, e, analysis, seen) || productTaint(ctx, mod, e.right, e, analysis, seen);
  }
  if (ts.isNewExpression(e)) {
    for (const arg of e.arguments ?? []) {
      if (productTaint(ctx, mod, arg, e, analysis, seen)) return true;
    }
    return false;
  }
  return productVarText(e.getText(mod.sf));
}

function collectObjectMethods(
  ctx: ScanContext,
  mod: ModuleInfo,
  expr: ts.Expression,
  paramName: string,
  methods: Map<string, { mod: ModuleInfo; fn: ts.FunctionLikeDeclaration }[]>,
  seen: Set<ts.Node>,
): void {
  const e = unwrapExpr(expr);
  if (seen.has(e)) return;
  seen.add(e);
  const addObject = (obj: ts.ObjectLiteralExpression, targetMod: ModuleInfo): void => {
    for (const p of obj.properties) {
      if (ts.isPropertyAssignment(p)) {
        const pname = ts.isIdentifier(p.name) || ts.isStringLiteral(p.name) ? p.name.text : '';
        if (pname === '') continue;
        const value = p.initializer;
        const key = `${paramName}.${pname}`;
        const arr = methods.get(key) ?? [];
        if (ts.isArrowFunction(value) || ts.isFunctionExpression(value)) arr.push({ mod: targetMod, fn: value });
        else if (ts.isIdentifier(value)) arr.push(...resolveCallFns(ctx, targetMod, value.text, value));
        if (arr.length > 0) methods.set(key, arr);
      } else if (ts.isShorthandPropertyAssignment(p)) {
        const key = `${paramName}.${p.name.text}`;
        const arr = methods.get(key) ?? [];
        arr.push(...resolveCallFns(ctx, targetMod, p.name.text, p.name));
        if (arr.length > 0) methods.set(key, arr);
      }
    }
  };
  if (ts.isIdentifier(e)) {
    const binding = findEnclosingBinding(mod, e, e.text);
    if (binding !== null && binding.kind === 'var' && binding.initializer !== undefined) {
      collectObjectMethods(ctx, mod, binding.initializer, paramName, methods, seen);
      return;
    }
    const top = mod.topVars.get(e.text);
    if (top !== undefined) collectObjectMethods(ctx, mod, top.expr, paramName, methods, seen);
    return;
  }
  if (ts.isCallExpression(e) && ts.isIdentifier(e.expression)) {
    for (const target of resolveCallFns(ctx, mod, e.expression.text, e)) {
      const returns: ts.Expression[] = [];
      collectReturns(target.fn, returns);
      for (const r of returns) {
        const re = unwrapExpr(r);
        if (ts.isObjectLiteralExpression(re)) addObject(re, target.mod);
      }
    }
  }
}

function bindParams(
  ctx: ScanContext,
  targetMod: ModuleInfo,
  targetFn: ts.FunctionLikeDeclaration,
  call: ts.CallExpression,
  callerMod: ModuleInfo,
  callerAnalysis: AnalysisState,
): ParamBindings {
  const literals = new Map<string, string | boolean | number>();
  const taint = new Set<string>();
  const methods = new Map<string, { mod: ModuleInfo; fn: ts.FunctionLikeDeclaration }[]>();
  const params = targetFn.parameters;
  for (let i = 0; i < params.length && i < call.arguments.length; i += 1) {
    const param = params[i]!;
    if (!ts.isIdentifier(param.name)) continue;
    const arg = call.arguments[i]!;
    if (ts.isSpreadElement(arg)) continue;
    const name = param.name.text;
    const lit = evalLiteral(ctx, callerMod, arg, callerAnalysis, new Set());
    if (lit !== undefined) literals.set(name, lit);
    if (productTaint(ctx, callerMod, arg, call, callerAnalysis, new Set())) taint.add(name);
    const value = resolveValueExpr(ctx, callerMod, arg, new Set());
    collectObjectMethods(ctx, callerMod, value, name, methods, new Set());
  }
  return { literals, taint, methods };
}

function wrapperArgsProduct(ctx: ScanContext, mod: ModuleInfo, call: ts.CallExpression, analysis: AnalysisState): boolean {
  for (let i = 1; i < call.arguments.length; i += 1) {
    const arg = call.arguments[i]!;
    if (productTaint(ctx, mod, arg, call, analysis, new Set())) return true;
  }
  return false;
}

function doorwayStarts(ctx: ScanContext, mod: ModuleInfo, call: ts.CallExpression, analysis: AnalysisState): boolean {
  const cmd = call.arguments[0];
  if (cmd === undefined) return false;
  const c = unwrapExpr(cmd);
  if (ts.isStringLiteral(c) || ts.isNoSubstitutionTemplateLiteral(c)) {
    const value = c.text.replace(/\\/g, '/');
    const base = basename(value);
    if (HOST_TOOLS.has(value) || HOST_TOOLS.has(base)) {
      if (base === 'sh' || base === 'bash' || base === '/bin/sh' || base === '/bin/bash' || base === 'perl' || base === 'env') {
        return wrapperArgsProduct(ctx, mod, call, analysis);
      }
      return false;
    }
    if (PRODUCT_LITERAL_NAMES.has(base) || productText(value)) return true;
    return false;
  }
  if (productTaint(ctx, mod, c, call, analysis, new Set())) return true;
  if (wrapperArgsProduct(ctx, mod, call, analysis)) return true;
  return false;
}

function directSpawnStarts(ctx: ScanContext, mod: ModuleInfo, call: ts.CallExpression, analysis: AnalysisState): boolean {
  const callee = call.expression;
  let isSpawn = false;
  if (ts.isIdentifier(callee) && mod.childNames.has(callee.text)) isSpawn = true;
  if (ts.isPropertyAccessExpression(callee) && ts.isIdentifier(callee.expression) && mod.childNamespaces.has(callee.expression.text) && CHILD_FUNCS.has(callee.name.text)) isSpawn = true;
  if (!isSpawn) return false;
  return doorwayStarts(ctx, mod, call, analysis);
}

// ---------------------------------------------------------------------------
// starting analysis

function alwaysReturns(stmt: ts.Statement): boolean {
  if (ts.isReturnStatement(stmt) || ts.isThrowStatement(stmt)) return true;
  if (ts.isBlock(stmt)) return stmt.statements.length > 0 && alwaysReturns(stmt.statements[stmt.statements.length - 1]!);
  if (ts.isIfStatement(stmt)) return stmt.elseStatement !== undefined && alwaysReturns(stmt.thenStatement) && alwaysReturns(stmt.elseStatement);
  return false;
}

function signatureOf(pb: ParamBindings): string {
  const lits = [...pb.literals.entries()].sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0));
  const taints = [...pb.taint].sort();
  const methodKeys = [...pb.methods.keys()].sort().map((k) => `${k}:${(pb.methods.get(k) ?? []).length}`);
  return JSON.stringify([lits, taints, methodKeys]);
}

function startsFn(
  ctx: ScanContext,
  mod: ModuleInfo,
  fn: ts.FunctionLikeDeclaration,
  memo: Map<ts.FunctionLikeDeclaration, Map<string, boolean>>,
  visiting: Set<ts.FunctionLikeDeclaration>,
  pb: ParamBindings,
  parentBindings: Map<ts.FunctionLikeDeclaration, ParamBindings>,
): boolean {
  let bySig = memo.get(fn);
  if (bySig === undefined) {
    bySig = new Map();
    memo.set(fn, bySig);
  }
  const sig = signatureOf(pb);
  const known = bySig.get(sig);
  if (known !== undefined) return known;
  if (visiting.has(fn)) return false;
  visiting.add(fn);
  const bindings = new Map(parentBindings);
  bindings.set(fn, pb);
  const analysis: AnalysisState = { memo, visiting, paramBindings: bindings, returnsSeen: new Set() };
  const body = fn.body;
  const starts = body !== undefined && nodeStarts(ctx, mod, body, analysis);
  visiting.delete(fn);
  bySig.set(sig, starts);
  return starts;
}

function structuredStarts(ctx: ScanContext, mod: ModuleInfo, node: ts.Node, analysis: AnalysisState): boolean {
  if (ts.isIfStatement(node)) {
    const cond = evalLiteral(ctx, mod, node.expression, analysis, new Set());
    if (cond === true) return nodeStarts(ctx, mod, node.thenStatement, analysis);
    if (cond === false) return node.elseStatement !== undefined && nodeStarts(ctx, mod, node.elseStatement, analysis);
    if (nodeStarts(ctx, mod, node.expression, analysis)) return true;
    if (nodeStarts(ctx, mod, node.thenStatement, analysis)) return true;
    return node.elseStatement !== undefined && nodeStarts(ctx, mod, node.elseStatement, analysis);
  }
  return false;
}

function traverseArgument(ctx: ScanContext, mod: ModuleInfo, node: ts.Node, analysis: AnalysisState): boolean {
  if (ts.isArrowFunction(node) || ts.isFunctionExpression(node)) {
    return node.body !== undefined && nodeStarts(ctx, mod, node.body, analysis);
  }
  if (ts.isParenthesizedExpression(node) || ts.isAsExpression(node) || ts.isNonNullExpression(node) || ts.isSatisfiesExpression(node)) {
    return traverseArgument(ctx, mod, node.expression, analysis);
  }
  if (ts.isSpreadElement(node)) return traverseArgument(ctx, mod, node.expression, analysis);
  if (ts.isArrayLiteralExpression(node)) {
    for (const el of node.elements) {
      if (traverseArgument(ctx, mod, el, analysis)) return true;
    }
    return false;
  }
  if (ts.isObjectLiteralExpression(node)) {
    for (const p of node.properties) {
      if (ts.isPropertyAssignment(p)) {
        if (traverseArgument(ctx, mod, p.initializer, analysis)) return true;
      } else if (ts.isShorthandPropertyAssignment(p)) {
        if (traverseArgument(ctx, mod, p.name, analysis)) return true;
      } else if (ts.isSpreadAssignment(p)) {
        if (traverseArgument(ctx, mod, p.expression, analysis)) return true;
      } else if (ts.isMethodDeclaration(p) && p.body !== undefined) {
        if (nodeStarts(ctx, mod, p.body, analysis)) return true;
      }
    }
    return false;
  }
  if (ts.isConditionalExpression(node)) {
    return traverseArgument(ctx, mod, node.whenTrue, analysis) || traverseArgument(ctx, mod, node.whenFalse, analysis);
  }
  if (ts.isIdentifier(node)) {
    for (const target of resolveCallFns(ctx, mod, node.text, node)) {
      if (startsFn(ctx, target.mod, target.fn, analysis.memo, analysis.visiting, emptyParamBindings(), analysis.paramBindings)) return true;
    }
    return false;
  }
  return nodeStarts(ctx, mod, node, analysis);
}

function nodeStarts(ctx: ScanContext, mod: ModuleInfo, node: ts.Node, analysis: AnalysisState): boolean {
  if (ts.isFunctionLike(node)) return false;
  if (ts.isCallExpression(node)) {
    if (directSpawnStarts(ctx, mod, node, analysis)) return true;
    const callee = node.expression;
    if (ts.isIdentifier(callee)) {
      const name = callee.text;
      const shadow = findEnclosingBinding(mod, node, name);
      if ((name === 'exec' || name === 'launch') && shadow === null) {
        if (doorwayStarts(ctx, mod, node, analysis)) return true;
      } else {
        const targets = resolveCallFns(ctx, mod, name, node);
        for (const target of targets) {
          const pb = bindParams(ctx, target.mod, target.fn, node, mod, analysis);
          if (startsFn(ctx, target.mod, target.fn, analysis.memo, analysis.visiting, pb, analysis.paramBindings)) return true;
        }
        if (targets.length === 0 && shadow === null && ROOT_NAMES.has(name) && name !== 'exec' && name !== 'launch') return true;
      }
    } else if (ts.isPropertyAccessExpression(callee)) {
      const targets: { mod: ModuleInfo; fn: ts.FunctionLikeDeclaration }[] = [];
      collectPropertyFns(ctx, mod, callee.expression, callee.name.text, node, targets, new Set(), analysis);
      for (const target of targets) {
        const pb = bindParams(ctx, target.mod, target.fn, node, mod, analysis);
        if (startsFn(ctx, target.mod, target.fn, analysis.memo, analysis.visiting, pb, analysis.paramBindings)) return true;
      }
      if (ts.isCallExpression(callee.expression)) {
        if (nodeStarts(ctx, mod, callee.expression, analysis)) return true;
      } else if (!ts.isIdentifier(callee.expression) && nodeStarts(ctx, mod, callee.expression, analysis)) {
        return true;
      }
    } else if (ts.isArrowFunction(callee) || ts.isFunctionExpression(callee)) {
      if (callee.body !== undefined && nodeStarts(ctx, mod, callee.body, analysis)) return true;
    } else if (nodeStarts(ctx, mod, callee, analysis)) {
      return true;
    }
    for (const arg of node.arguments) {
      if (traverseArgument(ctx, mod, arg, analysis)) return true;
    }
    return false;
  }
  if (ts.isIfStatement(node)) return structuredStarts(ctx, mod, node, analysis);
  if (ts.isBlock(node) || ts.isSourceFile(node) || ts.isModuleBlock(node) || ts.isCaseClause(node) || ts.isDefaultClause(node)) {
    for (const stmt of node.statements) {
      if (ts.isIfStatement(stmt)) {
        const cond = evalLiteral(ctx, mod, stmt.expression, analysis, new Set());
        if (cond === true) {
          if (nodeStarts(ctx, mod, stmt.thenStatement, analysis)) return true;
          if (alwaysReturns(stmt.thenStatement)) return false;
          continue;
        }
        if (cond === false) {
          if (stmt.elseStatement !== undefined) {
            if (nodeStarts(ctx, mod, stmt.elseStatement, analysis)) return true;
            if (alwaysReturns(stmt.elseStatement)) return false;
          }
          continue;
        }
        if (nodeStarts(ctx, mod, stmt, analysis)) return true;
        continue;
      }
      if (nodeStarts(ctx, mod, stmt, analysis)) return true;
      if (alwaysReturns(stmt)) return false;
    }
    return false;
  }
  let found = false;
  ts.forEachChild(node, (child) => {
    if (found) return;
    if (ts.isFunctionLike(child)) return;
    if (nodeStarts(ctx, mod, child, analysis)) found = true;
  });
  return found;
}

function scanTsTestFile(
  ctx: ScanContext,
  abs: string,
  rel: string,
  project: string,
): { cases: StartingCase[]; caseDeclarations: CaseDeclaration[]; hooks: HookStart[] } {
  const mod = loadModule(ctx, abs);
  const sf = mod.sf;
  const cases: StartingCase[] = [];
  const caseDeclarations: CaseDeclaration[] = [];
  const hooks: HookStart[] = [];
  const memo = new Map<ts.FunctionLikeDeclaration, Map<string, boolean>>();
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
          if (fn !== null && startsFn(ctx, mod, fn, memo, visiting, emptyParamBindings(), new Map())) {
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
            const path = describePathOf(node);
            const pattern = [...path, title.pattern].filter((s) => s !== '').join(' ').trim();
            const starts = fn !== null && startsFn(ctx, mod, fn, memo, visiting, emptyParamBindings(), new Map());
            const base: StartingCase = {
              project,
              file: rel,
              title: pattern,
              pattern,
              isTable: decl.table,
              line: lineOf(sf, node),
            };
            caseDeclarations.push({ ...base, starts });
            if (starts) cases.push(base);
          }
        }
      }
    }
    ts.forEachChild(node, walk);
  };
  walk(sf);
  return { cases, caseDeclarations, hooks };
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
  const caseDeclarations: CaseDeclaration[] = [];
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
    caseDeclarations.push(...scanned.caseDeclarations);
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

  const declKey = (c: CaseDeclaration): string => `${c.project}\u0000${c.file}\u0000${c.title}`;

  return {
    startingCases: byKey(startingCases, (c) => `${c.project}\u0000${c.file}\u0000${c.title}`),
    caseDeclarations: [...caseDeclarations].sort((a, b) => cmp(declKey(a), declKey(b)) || cmp(String(a.starts), String(b.starts))),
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
  const nonStartingByFile = new Map<string, CaseDeclaration[]>();
  for (const d of scan.caseDeclarations) {
    if (d.starts) continue;
    const arr = nonStartingByFile.get(d.file) ?? [];
    arr.push(d);
    nonStartingByFile.set(d.file, arr);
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

  for (const h of scan.hookStarts) {
    const named = hookRows.some((r) => r.file === h.file && patternMatchesPattern(h.fullTitle, r.fullTitle));
    if (!named) errors.push(`UNNAMED hook start ${h.file} :: ${h.fullTitle} (no row)`);
  }
  for (const row of hookRows) {
    const matched = scan.hookStarts.some((h) => h.file === row.file && patternMatchesPattern(h.fullTitle, row.fullTitle));
    if (!matched) errors.push(`STALE row ${row.file} :: ${row.fullTitle} (line ${row.line})`);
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
      const shadowedByNonStarting = (nonStartingByFile.get(t.file) ?? []).some((d) => declMatchesExpanded(d, t.fullTitle));
      const claiming = shadowedByNonStarting ? decls.filter((d) => !d.pattern.includes('*')) : decls;
      if (claiming.length === 0) continue;
      expanded += 1;
      const named = vitestRows.some((r) => r.file === t.file && rowMatchesExpanded(r.fullTitle, t.fullTitle));
      if (!named) {
        const allDeclsUnnamed = claiming.every((d) => unnamedDeclKeys.has(`${d.file}\u0000${d.pattern}`));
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
