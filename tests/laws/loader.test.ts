import { existsSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { CORE_SRC, versionOf } from '../support/laws';

const LOADER = join(ROOT, 'base/AGENTS.md');

function loaderOk(text: string): boolean {
  return [
    /FIRST: run ctx compose/,
    /composes the generated law layer AGENTS\.generated\.md/,
    /read AGENTS\.generated\.md WHOLE: the composed law layer\./,
    /Its generic sections are @laws, @layout, @module, @boot, @interact, @rhythms, @subagents, @refresh, @close, @handoff, @update;/,
    /every module adds its own sections, clauses, and duties/,
    /follow each duty as steps in the framed order, gates included/,
    /Laws bind\./,
    /read AGENTS\.workspace\.md then AGENTS\.local\.md/,
    /When ctx is not on the PATH, or the compose exits non-zero/,
    /missing or refused payload path/,
    /never edit this file/,
  ].every((re) => re.test(text));
}

describe.concurrent('the loader (base/AGENTS.md)', () => {
  it('[modules-r19] stays the few-line loader whose first instruction runs or verifies the compose and names its stops', () => {
    expect(existsSync(LOADER)).toBe(true);
    expect(statSync(LOADER).size).toBeLessThan(2048);
    const text = readFileSync(LOADER, 'utf8');
    expect(text).toMatch(/^ {2}1\. FIRST: run ctx compose from the workspace root/m);
    expect(text).toMatch(/composes the generated law layer AGENTS\.generated\.md or verifies it current/);
    expect(text).toMatch(/read AGENTS\.generated\.md WHOLE/);
    expect(text).toMatch(/read AGENTS\.workspace\.md then AGENTS\.local\.md/);
    expect(text).toMatch(/When ctx is not on the PATH, or the compose exits non-zero/);
    expect(text).toMatch(/stop and report its error line/);
    expect(text).not.toMatch(/laws\/compose/);
    expect(text).not.toContain('source-of-truth:');
    expect(versionOf(text)).toBe(versionOf(readFileSync(CORE_SRC, 'utf8')));
  });

  it('[modules-r19] pins the frame instruction at @boot step 2 and leaves step 3 byte for byte', () => {
    const lines = readFileSync(LOADER, 'utf8').split('\n');
    const step2 = lines.find((l) => l.startsWith('  2. read AGENTS.generated.md WHOLE: '));
    const step3 = lines.find((l) => l.startsWith('  3. read AGENTS.workspace.md then AGENTS.local.md: '));
    expect(step2).toBe('  2. read AGENTS.generated.md WHOLE: the composed law layer. Its generic sections are @laws, @layout, @module, @boot, @interact, @rhythms, @subagents, @refresh, @close, @handoff, @update; every module adds its own sections, clauses, and duties, so expect more than this list, and follow each duty as steps in the framed order, gates included. Laws bind. Never edit it.');
    expect(step3).toBe("  3. read AGENTS.workspace.md then AGENTS.local.md: the shared overlay and the local amendments; they amend the generated layer by section, never contradict it; where they conflict, the workspace wins. Then run the generated layer's @boot.");
  });

  it('[modules-r19] pins boot-first line 3 front-loaded on the startup check, the explicit begin confirmation, and the summary rule', () => {
    const lines = readFileSync(LOADER, 'utf8').split('\n');
    expect(lines[2]).toBe('  boot-first: every first message is a first message, whatever it says: a compaction summary, a continue, a resume, a task dump, or a question starts the boot, never skips it. Compose, then read AGENTS.generated.md and both overlays whole, run config load and help --all, load the unit the message names or implies until the load reads complete, read the rhythm in force, and run the ground check, before any other act. Compose alone, or compose and the field check, is not a boot. A message that says continue continues the unit it names or implies, and an explicit instruction to begin a named or immediate task and proceed is the confirmation: confirm briefly and proceed, no debate; when no unit is clear, ask which unit to load before loading or working. A summary is historical context, never a boot.');
  });

  it('[modules-r19] pins the ten @boot steps in order: step 4 begin confirmation, step 5 load sections naming ref_units and the rhythm line, step 8 no stamp at boot with --rhythm rhythm_stamp', () => {
    const core = readFileSync(CORE_SRC, 'utf8');
    const start = core.indexOf('@boot\n') + '@boot\n'.length;
    const steps = core.slice(start, core.indexOf('\n\n', start)).split('\n');
    expect(steps).toHaveLength(10);
    steps.forEach((line, index) => {
      expect(line.startsWith(`  ${index + 1}. `)).toBe(true);
    });
    expect(steps[3]).toContain('the message naming its unit explicitly still gets the proposal stated as a confirmation');
    expect(steps[3]).toContain('an explicit instruction to begin a named or immediate task and proceed is the confirmation: confirm briefly and proceed, no debate');
    expect(steps[4]).toBe('  5. run ctx unit load <unit>; keep calling until a page reads complete; read every page the map reports (the unit, its scopes in hand and waiting, its notes, waits, findings, old entries, the reference units (ref_units) read-only, and the rhythm line)');
    expect(steps[4]).toContain('the unit, its scopes in hand and waiting, its notes, waits, findings, old entries, the reference units (ref_units) read-only, and the rhythm line');
    expect(steps[4]).not.toContain('ref_sessions');
    expect(steps[7]).toContain('no stamp is written at boot: a boot is a fresh context load, never a turn boundary, and turns inside one working context take no new stamp');
    expect(steps[7]).toContain('--rhythm="<name> <N> <GATE>"');
    expect(steps[7]).toContain("rhythm_stamp");
    expect(steps[7]).toContain('print the next gate');
    expect(steps[7]).not.toContain('ctx unit stamp');
    expect(steps[9]).toContain('ctx unit begin <unit> --objective="..."');
  });

  it('[modules-r19] pins the begin-confirmation clause across the boot fourth step, the loader boot-first line, and the interact confirm line, and the lane-liveness address to @subagents', () => {
    const loaderLines = readFileSync(LOADER, 'utf8').split('\n');
    const loaderLine = loaderLines.find((l) => l.startsWith('  boot-first: '));
    const core = readFileSync(CORE_SRC, 'utf8');
    const start = core.indexOf('@boot\n') + '@boot\n'.length;
    const boot4 = core.slice(start, core.indexOf('\n\n', start)).split('\n')[3];
    const confirm = core.split('\n').find((l) => l.startsWith('  confirm: '));
    expect(loaderLine).toContain('an explicit instruction to begin a named or immediate task and proceed is the confirmation: confirm briefly and proceed, no debate');
    expect(boot4).toContain('an explicit instruction to begin a named or immediate task and proceed is the confirmation: confirm briefly and proceed, no debate');
    expect(confirm).toContain('an explicit instruction to begin a named or immediate task and proceed is itself the go');
    expect(confirm).toContain('the confirm is never skipped where no such instruction was given');
    expect(confirm).not.toContain('never skipped, however small');
    expect(boot4).toContain('read by @subagents#lane-liveness before the proposal');
    expect(boot4).not.toContain('@laws#lane-liveness');
  });

  it('[modules-r19] passes the validating probe, which reads a wrong first instruction and a reversed overlay order red', () => {
    const text = readFileSync(LOADER, 'utf8');
    expect(loaderOk(text)).toBe(true);
    expect(loaderOk('# contexture v0.0.0: the loader\n@boot\n  1. read AGENTS.md whole\n')).toBe(false);
    const reversed = text.replace('read AGENTS.workspace.md then AGENTS.local.md', 'read AGENTS.local.md then AGENTS.workspace.md');
    expect(reversed).not.toBe(text);
    expect(loaderOk(reversed)).toBe(false);
  });
});
