import { cpSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import {
  CRATES,
  DEF_TEXT,
  FLOOR,
  HOLD,
  PACKAGE_MOD,
  POSIX_BATCH,
  POSIX_MOD,
  RESOLVER_MOD,
  SELECTORS,
  SOURCE_ROOT,
  STORAGE_LIB,
  STORAGE_SYS,
  STOP_FILE,
  CHILDREN_CHILD_WAIT,
  scan,
  scanLoops,
  scanSites,
  scanSwitches,
} from './stop-hold';

// The stop-hold census: both internal test stops end on the wall clock at one 120 s hold
// constant, wired inside their matched env branches, with no count loop over 12_000, no other
// 10 ms sleep site but the named bounded child wait, no second hold literal or constant, and no
// switch naming or changing the hold beside the two stop selectors. Each plant reads red in a
// copied product source tree and the byte-equal restore reads green; comments and strings are
// decoys and stay green.

function copyProduct(): string {
  const root = sandbox('stop-hold-plant');
  for (const entry of CRATES) {
    cpSync(join(ROOT, SOURCE_ROOT, entry.crate, 'src'), join(root, SOURCE_ROOT, entry.crate, 'src'), {
      recursive: true,
    });
  }
  return root;
}

function withEdit(rel: string, edit: (text: string) => string, check: (root: string) => void): void {
  const root = copyProduct();
  const file = join(root, rel);
  const original = readFileSync(file);
  writeFileSync(file, edit(original.toString('utf8')));
  check(root);
  writeFileSync(file, original);
  expect(readFileSync(file).equals(original)).toBe(true);
  const restored = scan(root);
  expect(restored.ok).toBe(true);
  expect(restored.remainder).toEqual([]);
}

describe('the stop-hold census: the stops hold by the wall clock at one constant', () => {
  it('reads one TEST_STOP_HOLD definition at the storage crate root as 120 s, every crate src above its floor', () => {
    const r = scan(ROOT);
    expect(r.files).toEqual(r.scanned);
    expect(r.floor).toBe(FLOOR);
    expect(FLOOR).toBe(209);
    expect(r.files.length).toBeGreaterThanOrEqual(FLOOR);
    expect(r.short).toEqual([]);
    expect(r.defs.scanned.length).toBeGreaterThanOrEqual(FLOOR);
    expect(r.defs.defs).toHaveLength(1);
    expect(r.defs.defs[0]!.file).toBe(STORAGE_LIB);
    expect(r.defs.defs[0]!.text).toBe(DEF_TEXT);
    expect(r.defs.issues).toEqual([]);
    expect(r.literals.hits).toEqual([]);
    expect(HOLD).toBe('TEST_STOP_HOLD');
    expect(DEF_TEXT).toBe('pub const TEST_STOP_HOLD: Duration = Duration::from_secs(120);');
  });

  it('wires both stop sites to hold_by_clock with the handed hold inside their matched branches', () => {
    const r = scanSites(ROOT);
    expect(r.scanned.length).toBeGreaterThanOrEqual(FLOOR);
    expect(r.defs).toHaveLength(1);
    expect(r.defs[0]!.file).toBe(STORAGE_SYS);
    expect(r.defs[0]!.text).toContain('fn hold_by_clock');
    expect(r.sites).toHaveLength(2);
    expect(r.sites.find((s) => s.fn === 'test_stop')).toEqual({
      fn: 'test_stop',
      file: PACKAGE_MOD,
      at: expect.any(Number),
      arg: 'ctx_storage::TEST_STOP_HOLD',
      ok: true,
    });
    expect(r.sites.find((s) => s.fn === 'stop_hit')).toEqual({
      fn: 'stop_hit',
      file: STOP_FILE,
      at: expect.any(Number),
      arg: 'hold',
      ok: true,
    });
    expect(r.calls).toHaveLength(2);
    expect(r.calls.every((c) => c.allowed)).toBe(true);
    expect(r.calls.map((c) => c.file).sort()).toEqual([STOP_FILE, PACKAGE_MOD].sort());
    expect(r.issues).toEqual([]);
  });

  it('holds no count loop over 12_000 and no 10 ms sleep site but the named bounded child wait', () => {
    const r = scanLoops(ROOT);
    expect(r.scanned.length).toBeGreaterThanOrEqual(FLOOR);
    expect(r.remainder).toEqual([]);
    expect(r.deadAllow).toEqual([]);
    expect(r.hits).toHaveLength(1);
    expect(r.hits[0]).toEqual({
      kind: 'sleep-10ms',
      file: CHILDREN_CHILD_WAIT,
      at: expect.any(Number),
      text: 'std::thread::sleep(Duration::from_millis(10));',
    });
  });

  it('refuses an environment variable, CLI flag or configuration key naming the hold beside the two selectors', () => {
    const r = scanSwitches(ROOT);
    expect(r.scanned.length).toBeGreaterThanOrEqual(FLOOR);
    expect(r.hits).toHaveLength(5);
    expect(r.hits.map((h) => `${h.file}:${h.kind}:${h.literal}`).sort()).toEqual(
      [
        `${PACKAGE_MOD}:env:CTX_PACKAGE_TEST_STOP`,
        `${POSIX_MOD}:env:CTX_BATCH_TEST_STOP`,
        `${RESOLVER_MOD}:env:CTX_BATCH_TEST_STOP`,
        `base/crates/engine/src/inputs.rs:env:CTX_BATCH_TEST_STOP`,
        `base/crates/record/src/lib.rs:env:CTX_BATCH_TEST_STOP`,
      ].sort(),
    );
    expect(r.remainder).toEqual([]);
    expect(r.deadAllow).toEqual([]);
    expect(SELECTORS).toEqual(['CTX_PACKAGE_TEST_STOP', 'CTX_BATCH_TEST_STOP']);
  });

  it('the walk is the census: a missing or empty root reads short and red, without definition or stop sites', () => {
    const missing = sandbox('stop-hold-missing');
    const rm = scan(missing);
    expect(rm.files).toEqual([]);
    expect(rm.scanned).toEqual([]);
    expect(rm.short).toEqual(CRATES.map((entry) => `${SOURCE_ROOT}/${entry.crate}/src`));
    expect(rm.files.length).toBeLessThan(rm.floor);
    expect(rm.ok).toBe(false);
    expect(rm.defs.issues.some((x) => x.includes('definition-missing'))).toBe(true);
    expect(rm.sites.issues.some((x) => x.includes('test-stop-missing'))).toBe(true);
    expect(rm.sites.issues.some((x) => x.includes('batch-stop-missing'))).toBe(true);
    expect(rm.remainder.some((x) => x.includes('root-short'))).toBe(true);

    const empty = sandbox('stop-hold-empty');
    for (const entry of CRATES) {
      mkdirSync(join(empty, `${SOURCE_ROOT}/${entry.crate}/src`), { recursive: true });
    }
    const re = scan(empty);
    expect(re.files).toEqual([]);
    expect(re.scanned).toEqual([]);
    expect(re.short).toEqual(rm.short);
    expect(re.ok).toBe(false);
    expect(re.defs.issues.some((x) => x.includes('definition-missing'))).toBe(true);
  });

  it('a count loop restored in package/mod.rs reads red and the byte-equal restore reads green', () => {
    const loop = 'for _ in 0..12_000 {\n        std::thread::sleep(std::time::Duration::from_millis(10));\n    }';
    withEdit(
      PACKAGE_MOD,
      (text) => text.replace(/ctx_storage::sys::hold_by_clock\([\s\S]*?\);/, loop),
      (root) => {
        const r = scan(root);
        expect(r.ok).toBe(false);
        expect(r.sites.issues.some((x) => x.includes('test-stop-hold-missing'))).toBe(true);
        expect(r.loops.remainder.some((x) => x.includes('count-loop'))).toBe(true);
        expect(r.loops.remainder.some((x) => x.includes('sleep-10ms'))).toBe(true);
      },
    );
  });

  it('a count loop restored at the batch action hit reads red and the byte-equal restore reads green', () => {
    const loop = 'for _ in 0..12_000 {\n                std::thread::sleep(std::time::Duration::from_millis(10));\n            }';
    withEdit(
      POSIX_BATCH,
      (text) =>
        text.replace(
          /d\.stop\s*\.\s*hit\(\s*StopPoint::BatchAction\(s\.n\),\s*d\.waits\.test_stop_hold,?\s*\);/,
          loop,
        ),
      (root) => {
        const r = scan(root);
        expect(r.ok).toBe(false);
        expect(r.sites.issues.some((x) => x.includes('batch-stop-hit'))).toBe(true);
        expect(r.loops.remainder.some((x) => x.includes('count-loop'))).toBe(true);
        expect(r.loops.remainder.some((x) => x.includes('sleep-10ms'))).toBe(true);
      },
    );
  });

  it('a count loop restored in stop.rs reads red and the byte-equal restore reads green', () => {
    const loop = 'for _ in 0..12_000 {\n                        std::thread::sleep(std::time::Duration::from_millis(10));\n                    }';
    withEdit(
      STOP_FILE,
      (text) => text.replace(/crate::sys::hold_by_clock\([\s\S]*?\);/, loop),
      (root) => {
        const r = scan(root);
        expect(r.ok).toBe(false);
        expect(r.sites.issues.some((x) => x.includes('stop-hit-hold-missing'))).toBe(true);
        expect(r.loops.remainder.some((x) => x.includes('count-loop'))).toBe(true);
        expect(r.loops.remainder.some((x) => x.includes('sleep-10ms'))).toBe(true);
      },
    );
  });

  it('a second 121 s literal reads red and the byte-equal restore reads green', () => {
    withEdit(
      STORAGE_LIB,
      (text) => `${text}\npub fn plant_seconds() -> Duration {\n    Duration::from_secs(121)\n}\n`,
      (root) => {
        const r = scan(root);
        expect(r.literals.hits.some((h) => h.kind === 'literal-seconds' && h.file === STORAGE_LIB)).toBe(true);
        expect(r.ok).toBe(false);
      },
    );
  });

  it('a second hold constant reads red and the byte-equal restore reads green', () => {
    withEdit(
      STORAGE_LIB,
      (text) => `${text}\nconst STOP_HOLD_LIKE: Duration = Duration::from_secs(120);\n`,
      (root) => {
        const r = scan(root);
        expect(r.literals.hits.some((h) => h.kind === 'second-constant' && h.text.includes('STOP_HOLD_LIKE'))).toBe(true);
        expect(r.literals.hits.some((h) => h.kind === 'literal-seconds')).toBe(true);
        expect(r.ok).toBe(false);
      },
    );
  });

  it('a second TEST_STOP_HOLD definition in another product source reads red as a definition count and shape', () => {
    withEdit(
      'base/crates/ctx-loop/src/turn.rs',
      (text) => `pub const TEST_STOP_HOLD: Duration = Duration::from_secs(120);\n${text}`,
      (root) => {
        const r = scan(root);
        expect(r.defs.defs).toHaveLength(2);
        expect(r.defs.issues.some((x) => x.includes('definition-count'))).toBe(true);
        expect(r.defs.issues.some((x) => x.includes('definition-shape') && x.includes('turn.rs'))).toBe(true);
        expect(r.ok).toBe(false);
      },
    );
  });

  it('a hold call with a literal duration instead of TEST_STOP_HOLD reads red', () => {
    withEdit(
      PACKAGE_MOD,
      (text) =>
        text.replace(
          /ctx_storage::sys::hold_by_clock\(\s*ctx_storage::TEST_STOP_HOLD,/,
          'ctx_storage::sys::hold_by_clock(\n        std::time::Duration::from_secs(120),',
        ),
      (root) => {
        const r = scan(root);
        expect(r.sites.issues.some((x) => x.includes('test-stop-hold-arg'))).toBe(true);
        expect(r.sites.calls.some((c) => !c.allowed)).toBe(true);
        expect(r.ok).toBe(false);
      },
    );
  });

  it('a hold call moved outside the matched batch action condition reads red', () => {
    withEdit(
      STOP_FILE,
      (text) =>
        text.replace(
          /if point == StopPoint::BatchAction\(\*action\) \{\s*crate::sys::hold_by_clock\([\s\S]*?\);\s*\}/,
          'crate::sys::hold_by_clock(hold, std::time::Instant::now, std::thread::sleep);\n                if point == StopPoint::BatchAction(*action) {}',
        ),
      (root) => {
        const r = scan(root);
        expect(r.sites.issues.some((x) => x.includes('stop-hit-branch'))).toBe(true);
        expect(r.ok).toBe(false);
      },
    );
  });

  it('a stop edge without Stop::from_edge over the selector reads red and the restore reads green', () => {
    withEdit(
      POSIX_MOD,
      (text) => text.replace(/Stop::from_edge\(&env_bytes\("CTX_BATCH_TEST_STOP"\)\)/, 'env_bytes("CTX_BATCH_TEST_STOP")'),
      (root) => {
        const r = scan(root);
        expect(r.sites.issues.some((x) => x.includes('batch-stop-from-edge') && x.includes(POSIX_MOD))).toBe(true);
        expect(r.ok).toBe(false);
      },
    );
  });

  it('a stop selector planted in stop.rs reads red as a selector-home issue and a switch remainder', () => {
    withEdit(
      STOP_FILE,
      (text) => `fn plant_selector() { let _ = crate::sys::env_bytes("CTX_BATCH_TEST_STOP"); }\n${text}`,
      (root) => {
        const r = scan(root);
        expect(r.sites.issues.some((x) => x.includes('batch-stop-selector-home'))).toBe(true);
        expect(r.switches.remainder.some((x) => x.includes(`${STOP_FILE}:1: env: CTX_BATCH_TEST_STOP`))).toBe(true);
        expect(r.ok).toBe(false);
      },
    );
  });

  it.each([
    ['env', 'base/crates/storage/src/posix/mod.rs', 'fn plant_hold() { let _ = crate::sys::env_bytes("CTX_TEST_STOP_HOLD"); }', 'CTX_TEST_STOP_HOLD'],
    ['flag', 'base/crates/engine/src/inputs.rs', 'fn plant_hold() { let _ = ctx_storage::flags::value(b"--hold-seconds"); }', '--hold-seconds'],
    ['config', 'base/crates/storage/src/posix/batch.rs', 'fn plant_hold() { let _ = ctx_storage::conf::get_file(b"x", b"test.hold"); }', 'test.hold'],
  ] as const)('a planted %s switch naming the hold reads red and the restore reads green', (kind, rel, line, literal) => {
    withEdit(
      rel,
      (text) => `${line}\n${text}`,
      (root) => {
        const r = scan(root);
        expect(r.switches.hits).toContainEqual(
          expect.objectContaining({ kind, file: rel, literal }),
        );
        expect(r.switches.remainder).toContainEqual(expect.stringContaining(`${rel}:1: ${kind}: ${literal}`));
        expect(r.ok).toBe(false);
      },
    );
  });

  it('a 10 ms sleep loop planted outside the hold helper reads red and a dead sleep allow row reads red too', () => {
    withEdit(
      'base/crates/storage/src/posix/sweep.rs',
      (text) =>
        `${text}\nfn plant_loop() {\n    for _ in 0..120 {\n        std::thread::sleep(std::time::Duration::from_millis(10));\n    }\n}\n`,
      (root) => {
        const r = scan(root);
        expect(r.loops.remainder.some((x) => x.startsWith('base/crates/storage/src/posix/sweep.rs:') && x.includes('sleep-10ms'))).toBe(true);
        expect(r.ok).toBe(false);
      },
    );
    withEdit(
      CHILDREN_CHILD_WAIT,
      (text) => text.replace('std::thread::sleep(Duration::from_millis(10));', 'std::thread::sleep(Duration::from_millis(20));'),
      (root) => {
        const r = scan(root);
        expect(r.loops.deadAllow.some((x) => x.includes(CHILDREN_CHILD_WAIT))).toBe(true);
        expect(r.ok).toBe(false);
      },
    );
  });

  it('a renamed stop selector reads red as a remainder and leaves its allow row dead', () => {
    withEdit(
      PACKAGE_MOD,
      (text) => text.replace('"CTX_PACKAGE_TEST_STOP"', '"CTX_PACKAGE_TEST_STOP_X"'),
      (root) => {
        const r = scan(root);
        expect(r.switches.remainder.some((x) => x.includes('CTX_PACKAGE_TEST_STOP_X'))).toBe(true);
        expect(r.switches.deadAllow.some((x) => x.includes('CTX_PACKAGE_TEST_STOP'))).toBe(true);
        expect(r.ok).toBe(false);
      },
    );
  });

  it('a comment or a string naming the loop, the hold constant or a hold switch adds no site', () => {
    const decoys = [
      '// for _ in 0..12_000 { std::thread::sleep(std::time::Duration::from_millis(10)); }',
      '// const TEST_STOP_HOLD: Duration = Duration::from_secs(120);',
      "fn decoy_text() -> &'static str {",
      '    "const TEST_STOP_HOLD: Duration = Duration::from_secs(120); for _ in 0..12_000 { sleep(Duration::from_millis(10)); }"',
      '}',
      'fn decoy_hold() -> &\'static str { "CTX_TEST_STOP_HOLD" }',
      'fn decoy_sentence() -> &\'static str { "a stop holds until 120 s on the wall clock" }',
    ];
    withEdit(
      STORAGE_LIB,
      (text) => `${decoys.join('\n')}\n${text}`,
      (root) => {
        const r = scan(root);
        expect(r.ok).toBe(true);
        expect(r.defs.defs).toHaveLength(1);
        expect(r.literals.hits).toEqual([]);
        expect(r.loops.remainder).toEqual([]);
        expect(r.switches.remainder).toEqual([]);
        expect(r.sites.issues).toEqual([]);
      },
    );
  });
});
