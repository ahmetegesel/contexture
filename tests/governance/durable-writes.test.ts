import { appendFileSync, copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec } from '../support/exec';
import { fileKey } from '../support/keys';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { kids, walk } from './walk';


// The durable write census: every write primitive of the shipped core, the packages, the
// installer, and the worked package lands in scratch or stands on the table's allow list under
// its class (durable-writes.awk holds the rules, durable-writes.txt the names and the list).
// The census runs the system awk, which the hosted Windows leg carries through Git for Windows;
// no POSIX-only facility is named here, so the file is unmarked and runs on every host.
// A prebuilt extension's installed binary is a payload, not a script: the manifest's
// '# binary:' lines name the installed paths the census never reads as text.
const CENSUS = join(ROOT, 'tests/governance/durable-writes.awk');
const TABLE = join(ROOT, 'tests/governance/durable-writes.txt');
const CLASSES = ['store', 'config', 'laws', 'overlay', 'backups', 'graph', 'payload', 'tmp-fallback'];
const DECLARATION = /\/(data|laws|module|manifest|config|schema\.sql|doc\.grammar)$/;

const one = (path: string): string[] => (existsSync(path) && statSync(path).isFile() ? [path] : []);
// a Windows host hands paths with backslashes; the table keys and the patterns below are written
// with forward slashes, so the checks read the normalized key and the file reads the real path
const shipped = (path: string): boolean =>
  !fileKey(path).endsWith('.md') && !fileKey(path).includes('/help/') && !(DECLARATION.test(fileKey(path)) && !readFileSync(path, 'utf8').startsWith('#!'));

const SCAN_ROOTS: readonly [name: string, files: (root: string) => string[], floor: number][] = [
  // the base drawer's shell files all retired (the storage library and its four tools are gone,
  // the native binary serves the rest), the three port branches retired every plugin shell, and
  // the new no-shell census proves it; the plugin drawer trees stand at the five toolchain filter
  // rule files the binary reads, and the shipped shell writes left live in the hooks, the
  // installer, and the worked package
  ['the plugin drawer trees', (root) => kids(join(root, 'extensions')).flatMap((p) => walk(join(p, '.contexture'))), 5],
  // the two plugin probes, the docs module's and the code graph's, retired with their binaries;
  // the row stays so a hook that ships again is scanned
  ['the plugin hooks', (root) => kids(join(root, 'extensions')).flatMap((p) => walk(join(p, 'hooks'))), 0],
  ['the installer', (root) => one(join(root, 'install.sh')), 1],
  ['the worked package', (root) => walk(join(root, 'tests/fixtures/worked-package'), (p) => fileKey(p).endsWith('/tests')), 5],
];

type Census = { code: number; stdout: string; stderr: string; remainder: string[]; dead: string[]; unproven: string[]; classes: Record<string, number>; summary: number[] };

async function census(root: string, files: readonly string[], table = TABLE): Promise<Census> {
  const r = await exec('awk', ['-f', CENSUS, ...files], { cwd: sandbox('durable-writes'), input: '', env: { CENSUS_TABLE: table, CENSUS_ROOT: fileKey(root) } });
  const lines = r.stdout.split('\n');
  const classes: Record<string, number> = {};
  for (const l of lines) {
    const m = /^class (\S+) (\d+)$/.exec(l);
    if (m) classes[m[1]!] = Number(m[2]);
  }
  const s = /^census: files (\d+) flagged (\d+) = scratch (\d+) \+ listed (\d+) \+ remainder (\d+)$/m.exec(r.stdout);
  return {
    code: r.code,
    stdout: r.stdout,
    stderr: r.stderr,
    remainder: lines.filter((l) => l.startsWith('REMAINDER ')),
    dead: lines.filter((l) => l.startsWith('DEAD ')),
    unproven: lines.filter((l) => l.startsWith('UNPROVEN ')),
    classes,
    summary: s ? s.slice(1).map(Number) : [],
  };
}

// the installed paths a package's '# binary:' lines declare, keyed under the extension drawer;
// the Windows placed name carries its .exe suffix even where the line names the bare path
function binaries(root: string): Set<string> {
  const out = new Set<string>();
  const dir = join(root, 'extensions');
  if (!existsSync(dir)) return out;
  for (const pkg of readdirSync(dir)) {
    const manifest = join(dir, pkg, 'manifest');
    if (!existsSync(manifest) || !statSync(manifest).isFile()) continue;
    for (const line of readFileSync(manifest, 'utf8').split('\n')) {
      const m = /^# binary: (\S+) \S+ \S+/.exec(line);
      if (!m) continue;
      const path = join(dir, pkg, '.contexture/extensions', m[1]!);
      out.add(fileKey(path));
      out.add(fileKey(`${path}.exe`));
    }
  }
  return out;
}

function scope(root: string) {
  const counts: Record<string, number> = {};
  const files: string[] = [];
  const payload = binaries(root);
  for (const [name, list] of SCAN_ROOTS) {
    const scanned = list(root).filter((p) => !payload.has(fileKey(p))).filter(shipped);
    counts[name] = scanned.length;
    files.push(...scanned);
  }
  return { counts, files: [...new Set(files)] };
}

// planted: one shipped file copied into a sandbox tree at its own path, the plant appended
function planted(rel: string, lines: readonly string[]): { root: string; file: string } {
  const root = sandbox('durable-plant');
  const file = join(root, rel);
  mkdirSync(dirname(file), { recursive: true });
  copyFileSync(join(ROOT, rel), file);
  appendFileSync(file, `${lines.join('\n')}\n`);
  return { root, file };
}

const LIB = 'tests/fixtures/storage-fixture/.contexture/extensions/storage/drivers/fixture/scripts/library';
const JSON = 'tests/fixtures/storage-fixture/.contexture/extensions/storage/drivers/fixture/scripts/store-fields.awk';
const FIXTURE_TABLE = join(ROOT, 'tests/governance/durable-writes-fixture.txt');
const GRAPH_TS = 'tests/governance/durable-writes-plant.ts';
const GRAPH_INDEX = 'install.sh';
const INSTALL = 'install.sh';

async function plantedRemainder(rel: string, lines: readonly string[]): Promise<string[]> {
  const p = planted(rel, lines);
  const table = rel.startsWith('tests/fixtures/storage-fixture') ? FIXTURE_TABLE : TABLE;
  return (await census(p.root, [p.file], table)).remainder;
}

describe.concurrent('the durable write census: every write outside the store lands in scratch or stands on the allow list', () => {
  it('[the-record-r10, modules-r-xdxq4] every write primitive of the shipped core, the packages, the installer, and the worked package is scratch or listed, the flagged count equal to scratch plus listed plus remainder, no entry dead or unproven', async () => {
    const s = scope(ROOT);
    for (const [name, , floor] of SCAN_ROOTS) expect(s.counts[name], `${name} scanned too few files`).toBeGreaterThanOrEqual(floor);
    const r = await census(ROOT, s.files);
    expect(r.stderr).toBe('');
    expect(r.remainder.join('\n')).toBe('');
    expect(r.dead.join('\n')).toBe('');
    expect(r.unproven.join('\n')).toBe('');
    const [files, flagged, scratch, listed, remainder] = r.summary;
    expect(files).toBe(s.files.length);
    expect(remainder).toBe(0);
    expect(flagged).toBe(scratch! + listed! + remainder!);
    // the floor drops with the storage library's five files (their scratch writes, the fields
    // engine's and the codec's among them), the record's native layers before them, the
    // machine installer's staging scratch, which left when the old drawer install retired, the
    // docs shell's twenty scratch names retired with the native docs binary, and the code
    // graph's shell engine, which left with the 1.8.0 cutover; the live scratch writes are the
    // installer and the worked package, and they stand at 3
    expect(scratch).toBeGreaterThan(2);
    // the store class (a driver's own writes into its namespace roots), the config class (the
    // configuration's locked writer), the laws class (the generated law layer), the overlay
    // class (the package overlay), the backups class (the sweep, the move, and a driver hook's
    // backup folder), the graph class (the code graph's store and cache, now the native
    // binary's writes, held in native-census.txt), and the tmp-fallback class (the docs shell's
    // one system temp fallback) list no shell line: the posix driver, the configuration owner,
    // the composer, the move engine, the package installer and uninstaller, and the docs binary
    // are native, outside this shell census (native-census.txt holds their writes), and the
    // classes stay for a shell writer that ships again and for the table's vocabulary
    expect(Object.keys(r.classes).sort()).toEqual(CLASSES.filter((c) => !['store', 'config', 'laws', 'overlay', 'backups', 'graph', 'tmp-fallback'].includes(c)).sort());
    expect(Object.values(r.classes).reduce((a, b) => a + b, 0)).toBe(listed);
    expect(r.code).toBe(0);
  });

  it('[the-record-r10, plugins-r2] a prebuilt extension binary is a payload, never read as script text: its installed path stands out of the census', async () => {
    const root = sandbox('durable-binary');
    mkdirSync(join(root, 'extensions/demo/.contexture/extensions/modules/m/bin'), { recursive: true });
    mkdirSync(join(root, 'extensions/demo/.contexture/extensions/modules/m/scripts'), { recursive: true });
    writeFileSync(
      join(root, 'extensions/demo/manifest'),
      '# summary: demo\n# version: 1.0.0\n# kind: feature\n# part: module modules/m\n# binary: modules/m/bin/tool aarch64-apple-darwin rust/dist/aarch64-apple-darwin/tool\n',
    );
    writeFileSync(join(root, 'extensions/demo/.contexture/extensions/modules/m/module'), '# summary: m\n');
    writeFileSync(join(root, 'extensions/demo/.contexture/extensions/modules/m/scripts/x'), 'mkdir -p "$CTX_SCRATCH_ROOT/x"\n');
    writeFileSync(join(root, 'extensions/demo/.contexture/extensions/modules/m/bin/tool'), 'rm -rf "$CTX_ROOT/x"\n');
    const s = scope(root);
    // the walk hands native paths on Windows, so both sides read the shared key: run 48079723296's
    // two shard 2 rows read this case red on the raw backslashed path alone
    expect(fileKey(s.files.find((p) => fileKey(p).endsWith('/bin/tool')) ?? '')).toBe('');
    expect(s.files.some((p) => fileKey(p).endsWith('/scripts/x'))).toBe(true);
    // the plant holds one scratch write and no listed line, so an empty table keeps the
    // census's dead entries out of this case
    const table = join(root, 'empty-table.txt');
    writeFileSync(table, '');
    const r = await census(root, s.files, table);
    expect(r.remainder).toEqual([]);
    expect(r.code).toBe(0);
    expect(r.summary[1]).toBe(1);
  });

  it('[the-record-r10] a dead allow list line, a dead scratch name, and a dead bound name each read red', async () => {
    const s = scope(ROOT);
    const table = join(sandbox('durable-dead'), 'table.txt');
    cpSync(TABLE, table);
    appendFileSync(table, ['store\tbase/.contexture/ctx\ta line no file holds\t  rm -rf "$CTX_ROOT/gone"', 'scratch\tbase/.contexture/ctx\tNO_SUCH_SCRATCH\ta name no line uses', 'bound\tinstall.sh\tNO_SUCH_BOUND\ta name no line uses', ''].join('\n'));
    const r = await census(ROOT, s.files, table);
    expect(r.code).toBe(1);
    expect(r.remainder).toEqual([]);
    expect(r.dead.sort()).toEqual(['DEAD bound install.sh: NO_SUCH_BOUND', 'DEAD listed base/.contexture/ctx:   rm -rf "$CTX_ROOT/gone"', 'DEAD scratch base/.contexture/ctx: NO_SUCH_SCRATCH']);
  });

  it('[the-record-r10] each allow list line allows one line: a second entry for a text one line holds reads dead, and a copied listed line reads one remainder', async () => {
    const s = scope(ROOT);
    const table = join(sandbox('durable-twice'), 'table.txt');
    cpSync(TABLE, table);
    const line = `mv -f "$tmp_asset" "$dest" || die 2 "cannot place ctx at $dest (check the bin folder's permissions, then retry)"`;
    const entry = `payload\tinstall.sh\tthe machine installer places ctx in the caller's bin folder, its staged asset and sums in the same folder, and the final rename\t${line}`;
    expect(readFileSync(table, 'utf8').split('\n')).toContain(entry);
    appendFileSync(table, `${entry}\n`);
    const r = await census(ROOT, s.files, table);
    expect(r.code).toBe(1);
    expect(r.remainder).toEqual([]);
    expect(r.dead).toEqual([`DEAD listed install.sh: ${line}`]);
    const copied = await plantedRemainder(INSTALL, [line]);
    expect(copied).toHaveLength(1);
    expect(copied[0]).toContain('already holds another line');
  });

  it('[the-record-r10] an empty census reads red: no file, no flagged line', async () => {
    const r = await census(ROOT, []);
    expect(r.code).toBe(1);
    expect(r.summary[1]).toBe(0);
  });

  it.each([
    ['a module verb redirect into the drawer outside scratch', LIB, ['printf \'x\\n\' > "$CTX_DIR/notes"']],
    ['a TypeScript writeFileSync into the workspace root', GRAPH_TS, ["fs.writeFileSync(path.join(repoRoot, 'notes.json'), '');"]],
    ['an awk print into a path built from ENVIRON', JSON, ['END { print "x" > (ENVIRON["CTX_ROOT"] "/notes") }']],
    ['a scratch variable reassigned to a durable path', LIB, ['fa_tmp="$CTX_ROOT/.contexture/notes"']],
    ['a store_get_into into a durable path', LIB, ['store_get_into "$CTX_ROOT/notes.targets"']],
  ])('[the-record-r10, modules-r-xdxq4] %s planted reads red with exactly one remainder', async (_name, rel, lines) => {
    const rest = await plantedRemainder(rel, lines);
    expect(rest).toHaveLength(1);
    expect(rest[0]).toContain(lines[lines.length - 1]!);
  });

  it.each([
    ['an append redirect', 'printf x >> "$CTX_ROOT/notes"'],
    ['a clobber redirect', 'printf x >| "$CTX_ROOT/notes"'],
    ['a stderr redirect into a file', 'printf x 2> "$CTX_ROOT/notes"'],
    ['a mkdir', 'mkdir -p "$CTX_ROOT/notes"'],
    ['a mv', 'mv "$fa_tmp/a" "$CTX_ROOT/notes"'],
    ['a cp', 'cp "$fa_tmp/a" "$CTX_ROOT/notes"'],
    ['a ln', 'ln -s "$fa_tmp/a" "$CTX_ROOT/notes"'],
    ['a tee', 'printf x | tee "$CTX_ROOT/notes"'],
    ['a touch', 'touch "$CTX_ROOT/notes"'],
    ['an install', 'install -m 644 "$fa_tmp/a" "$CTX_ROOT/notes"'],
    ['a dd', 'dd if="$fa_tmp/a" of="$CTX_ROOT/notes"'],
    ['a mktemp outside scratch', 'n=$(mktemp "$CTX_ROOT/notes.XXXXXX")'],
    ['a mktemp in the system temp', 'n=$(mktemp)'],
    ['a rm', 'rm -f "$CTX_ROOT/notes"'],
    ['a rmdir', 'rmdir "$CTX_ROOT/notes"'],
    ['a chmod', 'chmod' + ' 600 "$CTX_ROOT/notes"'],
    ['a sed -i', 'sed -i \'s/a/b/\' "$CTX_ROOT/notes"'],
    ['a tar extraction', 'tar -xzf "$fa_tmp/a.tgz" -C "$CTX_ROOT/notes"'],
    ['a gzip', 'gzip "$CTX_ROOT/notes"'],
    ['a curl -o', 'curl -fsSL -o "$CTX_ROOT/notes" https://example.invalid/x'],
    ['a wget', 'wget https://example.invalid/x'],
    ['a sqlite3 on a database file', 'sqlite3 "$CTX_ROOT/notes.db" "SELECT 1;"'],
    ['a sqlite binary variable on a database file', '"$SQLITE_BIN" "$CTX_ROOT/notes.db" "SELECT 1;"'],
    ['an awk print redirect inside a shell script', 'awk \'{ print > "notes" }\' "$fa_tmp/a"'],
    ['an awk system() that writes', 'awk \'BEGIN { system("rm -f notes") }\''],
    ['an awk pipe into a command that writes', 'awk \'{ print | "cat > notes" }\' "$fa_tmp/a"'],
    ['a fields_apply into a durable path', 'fields_apply "$fa_tmp/d" "$fa_tmp/o" "$fa_tmp/a" "$CTX_ROOT/notes"'],
    ['a fields_own into a durable path', 'fields_own "$CTX_ROOT/notes"'],
    ['a fields_put into a durable path', 'fields_put k "$fa_tmp/a" "$CTX_ROOT/notes"'],
    ['a fields_set into a durable path', 'fields_set k "$fa_tmp/a" "$CTX_ROOT/notes"'],
    ['a fields_get into a durable path', 'fields_get k "$CTX_ROOT/notes"'],
    ['a scratch helper handed a durable path', 'fields_clean "$CTX_ROOT/notes"'],
    ['a new reach into the system temp', 'printf x > "${TMPDIR:-/tmp}/notes"'],
    ['a write after an assignment word and env', 'LC_ALL=C env rm -f "$CTX_ROOT/notes"'],
    ['a write in a case arm', 'case "$x" in a) rm -f "$CTX_ROOT/notes" ;; esac'],
    ['a write inside a substitution', 'v=$(printf x > "$CTX_ROOT/notes")'],
    ['a dot dot segment under a scratch variable', 'printf x > "$fa_tmp/../../units/notes"'],
    ['a dot dot segment under the drawer scratch folder', 'rm -rf ".contexture/tmp/../units"'],
    ['a dot dot segment under the per verb scratch root', 'rm -rf "$CTX_SCRATCH_ROOT/../.."'],
    ['a cd and pwd form climbing out of scratch', 'printf x > "$(cd "$fa_tmp/../.." && pwd)/notes"'],
    ['a scratch variable reassigned above its root', 'fa_tmp="$CTX_SCRATCH_ROOT/.."'],
    ['the first segment of a scratch path', 'rm -rf "${fa_tmp%%/*}"'],
    ['an rm whose operands xargs reads', 'printf "%s\\n" "$CTX_ROOT/notes" | xargs rm -f'],
    ['an rm after command -p', 'command -p rm -f "$CTX_ROOT/notes"'],
    ['an rm after env -u', 'env -u LANG rm -f "$CTX_ROOT/notes"'],
    ['a curl -o closing an option cluster', 'curl -fsSLo "$CTX_ROOT/notes" https://example.invalid/x'],
    ['a curl --output=', 'curl --output="$CTX_ROOT/notes" https://example.invalid/x'],
    ['a curl -o with its path attached', 'curl -o"$CTX_ROOT/notes" https://example.invalid/x'],
    ['an awk print redirect in a double quoted program', 'awk "BEGIN { print \\"x\\" > \\"$CTX_ROOT/notes\\" }"'],
    ['a scratch variable reassigned by a for without in', 'for fa_tmp do printf x > "$fa_tmp/notes"; done'],
    ['a sort -o', 'sort -o "$CTX_ROOT/notes" "$fa_tmp/a"'],
    ['a sort -o closing an option cluster', 'sort -uo "$CTX_ROOT/notes" "$fa_tmp/a"'],
  ])('[the-record-r10] the census flags %s planted in a module', async (_name, line) => {
    const rest = await plantedRemainder(LIB, [line]);
    expect(rest).toHaveLength(1);
    expect(rest[0]).toContain(line);
  });

  it.each([
    ['an awk printf redirect', 'END { printf "%s", x > ("notes" ".txt") }'],
    ['an awk print pipe into a writing command', 'END { print x | ("sort > " ENVIRON["CTX_ROOT"] "/notes") }'],
    ['an awk system() through a variable assigned a writing command', 'END { notes_cmd = "rm -f " ENVIRON["CTX_ROOT"] "/notes"; system(notes_cmd) }'],
  ])('[the-record-r10] the census flags %s planted in an awk file', async (_name, line) => {
    const rest = await plantedRemainder(JSON, [line]);
    expect(rest).toHaveLength(1);
    expect(rest[0]).toContain(line);
  });

  it.each([
    ['a renameSync', "fs.renameSync(tmp, path.join(repoRoot, 'notes.json'));"],
    ['a rmSync', "fs.rmSync(path.join(repoRoot, 'notes'), { recursive: true });"],
    ['a database open', "const notes = new DatabaseSync(path.join(repoRoot, 'notes.db'));"],
    ['a sqlite3 run', "execFileSync(sqliteBin, ['-bail', path.join(repoRoot, 'notes.db')]);"],
  ])('[the-record-r10] the census flags %s planted in a TypeScript file', async (_name, line) => {
    const rest = await plantedRemainder(GRAPH_TS, [line]);
    expect(rest).toHaveLength(1);
    expect(rest[0]).toContain(line);
  });

  it.each([
    ['a write after a here-document whose delimiter is no identifier', LIB, ["cat <<'END-X' > /dev/null", 'body', 'END-X', 'printf x > "$CTX_ROOT/notes"']],
    ['a write after a here-document whose delimiter is backslash quoted', LIB, ['cat <<\\EOF > /dev/null', "don't", 'EOF', 'rm -f "$CTX_ROOT/notes"']],
    ['a write after a shift in a bash arithmetic command, which opens no here-document', GRAPH_INDEX, ['(( n = 1 << 2 ))', 'printf x > "$REPO_ROOT/notes"']],
    ['a bash >& redirect into a file', GRAPH_INDEX, ['echo x >& "$REPO_ROOT/notes"']],
    ['a scratch variable reassigned by declare', GRAPH_INDEX, ['declare df_out="$REPO_ROOT/keep"']],
    ['an fs write through a namespace import of another name', GRAPH_TS, ["import * as nodeFs from 'node:fs';", "nodeFs.writeFileSync(path.join(repoRoot, 'notes.json'), '');"]],
    ['an fs write through a default import of another name', GRAPH_TS, ["import fsx from 'fs';", "fsx.rmSync(path.join(repoRoot, 'notes'), { recursive: true });"]],
    ['an fs write through a renamed named import of fs/promises', GRAPH_TS, ["import { writeFile as save } from 'node:fs/promises';", "await save(path.join(repoRoot, 'notes'), '');"]],
    ['an fs open for writing', GRAPH_TS, ["fs.openSync(path.join(repoRoot, 'notes'), 'w');"]],
  ])('[the-record-r10] the census flags %s', async (_name, rel, lines) => {
    const rest = await plantedRemainder(rel, lines);
    expect(rest).toHaveLength(1);
    expect(rest[0]).toContain(lines[lines.length - 1]!);
  });

  it.each([
    ['a command -v lookup', LIB, ['command -v rm >/dev/null 2>&1']],
    ['a double quoted awk program writing scratch', LIB, ['awk "BEGIN { print \\"x\\" > \\"$fa_tmp/notes\\" }"']],
    ['an awk program held in a variable beside a -v', LIB, ['awk -v x="$fa_tmp/a" "$PROG" "$fa_tmp/b"']],
    ['a descriptor close', LIB, ['printf x >&-']],
    ['a quoted here-document with a quote in its body before a scratch write', LIB, ["cat <<'EOF' > \"$fa_tmp/notes\"", "it's", 'EOF', 'printf x > "$fa_tmp/more"']],
    ['a sort -o into scratch and a sort that only reads', LIB, ['sort -u -o "$fa_tmp/a" "$fa_tmp/a"', 'sort -t, -k1,1 "$fa_tmp/a" > "$fa_tmp/b"']],
    ['an xargs that only reads', LIB, ['printf "%s\\n" "$fa_tmp/a" | xargs cat > "$fa_tmp/b"']],
    ['a curl writing out its effective address with -o into the null device', LIB, ['curl -fsSL -w "%{url_effective}" -o /dev/null https://example.invalid/x']],
    ['a dot dot path read, never written', LIB, ['cat "$fa_tmp/../x" > "$fa_tmp/y"']],
    ['an fs open for reading', GRAPH_TS, ["fs.openSync(path.join(repoRoot, 'notes'), 'r');", "const fd = fs.openSync(path.join(repoRoot, 'notes'));"]],
  ])('[the-record-r10] a planted shape that writes nothing outside scratch adds no remainder: %s', async (_name, rel, lines) => {
    expect(await plantedRemainder(rel, lines)).toEqual([]);
  });

  it.each([
    ['a redirect into the null device', 'printf x > /dev/null'],
    ['a descriptor dup', 'printf x >&2'],
    ['a write under the per verb scratch root', 'mkdir -p "$CTX_SCRATCH_ROOT/notes"'],
    ['a write under the drawer scratch folder', 'printf x > "$CTX_ROOT/.contexture/tmp/notes"'],
    ['a mktemp of a drawer scratch template', 'n=$(mktemp "$CTX_DIR/tmp/notes.XXXXXX")'],
    ['a write through a proven scratch variable', 'printf x > "$fa_tmp/notes"'],
    ['a sqlite3 on the memory database', 'sqlite3 :memory: "SELECT 1;"'],
    ['an awk print into stderr', 'awk \'{ print > "/dev/stderr" }\' "$fa_tmp/a"'],
    ['an awk pipe into a command that writes nothing', 'awk \'{ print | "sort" }\' "$fa_tmp/a"'],
    ['a sed without -i', 'sed -n \'1p\' "$CTX_ROOT/notes"'],
    ['a curl to stdout', 'curl -fsSL https://example.invalid/x'],
    ['a wget to stdout', 'wget -O - https://example.invalid/x'],
    ['a comment line', '# rm -rf "$CTX_ROOT/notes"'],
    ['a write word in help text', 'printf \'usage: rm, mv, or mkdir > a file\\n\''],
    ['a scratch helper handed a scratch file', 'fields_clean "$fa_tmp/notes"'],
  ])('[the-record-r10] a planted line that writes nothing outside scratch adds no remainder: %s', async (_name, line) => {
    expect(await plantedRemainder(LIB, [line])).toEqual([]);
  });
});
