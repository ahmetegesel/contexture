import { describe, expect, it } from 'vitest';
import { stage } from '../support/stage';
import { unit } from '../support/unit';
import { plantUnitDeclarations, plantUnitRecord, readUnitRecord } from '../unit-verbs/records-inputs';

const BORN = '2026-12-25T09:00:00.000000Z';

describe('the round four waiting scope line in the load', () => {
  it('shows the objective, its next open plan line, and its note count', async () => {
    const sb = stage('posix', 'round-four-waiting-line');
    plantUnitDeclarations(sb);
    plantUnitRecord(
      sb,
      'signup-city',
      `title: "signup-city"\nobjective: "Ship the signup form"\nstatus: "active"\n_born: "${BORN}"\n_changed: "${BORN}"\n_change: "not_said"\n_version: "1"\n`,
    );
    plantUnitRecord(
      sb,
      'signup-city/scope/find-the-drop',
      `objective: "Find where the city is lost"\nplan ::\n  [x] find where the city is dropped\n  [ ] copy city into the contact\nstatus: "waiting"\npart_of: "unit#signup-city"\ntitle: "find-the-drop"\n_born: "${BORN}"\n_changed: "${BORN}"\n_change: "not_said"\n_version: "1"\n`,
    );
    plantUnitRecord(
      sb,
      'signup-city/note/n1',
      `text: "The form posts city"\nabout: "unit#signup-city/scope/find-the-drop"\nstatus: "in_front"\n_born: "${BORN}"\n_changed: "${BORN}"\n_change: "not_said"\n_version: "1"\n`,
    );
    plantUnitRecord(
      sb,
      'signup-city/note/n2',
      `text: "The handler copies only name and email"\nabout: "unit#signup-city/scope/find-the-drop"\nstatus: "in_front"\n_born: "${BORN}"\n_changed: "${BORN}"\n_change: "not_said"\n_version: "1"\n`,
    );
    const r = await unit(sb, 'load', 'signup-city');
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain(
      'WAITING (one line each)\n  find-the-drop (part of the unit): Find where the city is lost; next: copy city into the contact; 2 notes\n',
    );
  });
});

describe('the round four scope begin with description and details', () => {
  it('lands description and details with the scope in stored fields', async () => {
    const sb = stage('posix', 'round-four-scope-begin-description-details');
    plantUnitDeclarations(sb);
    plantUnitRecord(
      sb,
      'signup-city',
      `title: "signup-city"\nobjective: "Ship the signup form"\nstatus: "active"\n_born: "${BORN}"\n_changed: "${BORN}"\n_change: "not_said"\n_version: "1"\n`,
    );
    const r = await unit(
      sb,
      'scope',
      'begin',
      'signup-city',
      'extend-validation',
      '--objective=Extend signup validation',
      '--description=The context and the reach of the scope',
      '--details=The specification and how it lands',
    );
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain('begun scope extend-validation, in hand: Extend signup validation\n');
    const stored = readUnitRecord(sb, 'signup-city/scope/extend-validation');
    expect(stored).toContain('description: "The context and the reach of the scope"\n');
    expect(stored).toContain('details: "The specification and how it lands"\n');
    expect(stored).toContain('status: "in_hand"\n');
    expect(stored).toContain('_version: "1"\n');
  });
});

describe('the round four finding details in the load', () => {
  it('prints one short mark for details and never the details text', async () => {
    const sb = stage('posix', 'round-four-finding-details-load');
    plantUnitDeclarations(sb);
    plantUnitRecord(
      sb,
      'signup-city',
      `title: "signup-city"\nobjective: "Ship the signup form"\nstatus: "active"\nref_units: "unit#team-handbook"\n_born: "${BORN}"\n_changed: "${BORN}"\n_change: "not_said"\n_version: "1"\n`,
    );
    plantUnitRecord(
      sb,
      'signup-city/finding/WITH_DETAILS',
      `statement: "The contract fixes the days"\nreason: "the signed contract"\nstatus: "stands"\ndetails ::\n  the contract's clause 4 says 26 days\n  25 was a misread of the 2025 draft\n_born: "2026-12-25T09:01:00.000000Z"\n_changed: "2026-12-25T09:01:00.000000Z"\n_change: "not_said"\n_version: "1"\n`,
    );
    plantUnitRecord(
      sb,
      'signup-city/finding/PLAIN',
      `statement: "A plain finding"\nstatus: "stands"\n_born: "2026-12-25T09:02:00.000000Z"\n_changed: "2026-12-25T09:02:00.000000Z"\n_change: "not_said"\n_version: "1"\n`,
    );
    plantUnitRecord(
      sb,
      'team-handbook',
      `title: "team-handbook"\nobjective: "The house handbook"\nstatus: "active"\n_born: "${BORN}"\n_changed: "${BORN}"\n_change: "not_said"\n_version: "1"\n`,
    );
    plantUnitRecord(
      sb,
      'team-handbook/finding/STYLE',
      `statement: "The style guide is settled"\nstatus: "stands"\ndetails ::\n  the ride hidden body\n_born: "2026-12-25T09:03:00.000000Z"\n_changed: "2026-12-25T09:03:00.000000Z"\n_change: "not_said"\n_version: "1"\n`,
    );
    const r = await unit(sb, 'load', 'signup-city');
    expect([r.code, r.stderr]).toEqual([0, '']);
    const out = r.stdout;
    const mark = '    details: present (ctx unit get ~/finding/WITH_DETAILS)';
    expect(out).toContain(
      `  WITH_DETAILS: The contract fixes the days\n    status: stands\n    why: the signed contract\n    settled in: no scope\n${mark}\n  PLAIN: A plain finding\n    status: stands\n    settled in: no scope\n`,
    );
    expect(out.split(mark).length - 1).toBe(1);
    expect(out).not.toContain("the contract's clause 4 says 26 days");
    expect(out).not.toContain('25 was a misread of the 2025 draft');
    expect(out).not.toContain('the ride hidden body');
    expect(out).toContain(
      '  unit#team-handbook/finding/STYLE: The style guide is settled\n',
    );
    expect(out).not.toContain('details: present (ctx unit get ~/finding/STYLE)');
    expect(out).toContain('details: present (ctx unit get ~/finding/WITH_DETAILS)');
  });
});

describe('the round four load references, legend, and shortening', () => {
  it('prints finding and in-hand scope refs shortened under the legend, keeps digests out, and leaves the ride full and bare', async () => {
    const sb = stage('posix', 'round-four-load-refs');
    plantUnitDeclarations(sb);
    plantUnitRecord(
      sb,
      'signup-city',
      `title: "signup-city"\nobjective: "Ship the signup form"\nstatus: "active"\nref_units: "unit#team-handbook"\n_born: "${BORN}"\n_changed: "${BORN}"\n_change: "not_said"\n_version: "1"\n`,
    );
    plantUnitRecord(
      sb,
      'signup-city/scope/find-the-drop',
      `objective: "Find where the city is lost"\nplan ::\n  [ ] find where the city is dropped\nstatus: "in_hand"\npart_of: "unit#signup-city"\ntitle: "find-the-drop"\nref: "unit#signup-city/entry/2026-12-20-decision"\nref: "file#web/src/signup.ts"\n_born: "${BORN}"\n_changed: "${BORN}"\n_change: "not_said"\n_version: "1"\n`,
    );
    plantUnitRecord(
      sb,
      'signup-city/note/n1',
      `text: "The form posts city"\nabout: "unit#signup-city/scope/find-the-drop"\nstatus: "in_front"\n_born: "${BORN}"\n_changed: "${BORN}"\n_change: "not_said"\n_version: "1"\n`,
    );
    plantUnitRecord(
      sb,
      'signup-city/entry/2026-12-20-old',
      `what: "An old entry kept apart"\nstatus: "in_front"\n_born: "${BORN}"\n_changed: "${BORN}"\n_change: "not_said"\n_version: "1"\n`,
    );
    plantUnitRecord(
      sb,
      'signup-city/finding/PLAIN',
      `statement: "A plain finding"\nsettled_in: "unit#signup-city/scope/find-the-drop"\nstatus: "stands"\n_born: "2026-12-25T09:01:00.000000Z"\n_changed: "2026-12-25T09:01:00.000000Z"\n_change: "not_said"\n_version: "1"\n`,
    );
    plantUnitRecord(
      sb,
      'signup-city/finding/CITY_OPTIONAL',
      `statement: "The city is optional"\nreason: "the form lets a reader leave it empty"\nsettled_in: "unit#signup-city/scope/find-the-drop"\nsaid_by: "human"\ndigests: "unit#signup-city/note/n1"\nstatus: "stands"\nref: "unit#signup-city/finding/CITY_OPTIONAL"\nref: "file#web/src/signup.ts"\n_born: "2026-12-25T09:02:00.000000Z"\n_changed: "2026-12-25T09:02:00.000000Z"\n_change: "not_said"\n_version: "1"\n`,
    );
    plantUnitRecord(
      sb,
      'team-handbook',
      `title: "team-handbook"\nobjective: "The house handbook"\nstatus: "active"\n_born: "${BORN}"\n_changed: "${BORN}"\n_change: "not_said"\n_version: "1"\n`,
    );
    plantUnitRecord(
      sb,
      'team-handbook/finding/STYLE',
      `statement: "The style guide is settled"\nstatus: "stands"\nref: "unit#team-handbook/entry/2026-12-20-style"\n_born: "${BORN}"\n_changed: "${BORN}"\n_change: "not_said"\n_version: "1"\n`,
    );
    const r = await unit(sb, 'load', 'signup-city');
    expect([r.code, r.stderr]).toEqual([0, '']);
    const out = r.stdout;
    const legend = 'legend: ~/ stands for unit#signup-city/ (ctx unit get prints the full address)';
    expect(out).toContain(
      `WRITE SCOPE: unit signup-city + repos: []; referenced units: team-handbook (READ-ONLY)\n${legend}\n\n[load signup-city | state | page 1/1 | from state]\n`,
    );
    expect(out).toContain(
      'IN HAND\n  find-the-drop (part of the unit): Find where the city is lost\n    plan:\n      1. [ ] find where the city is dropped\n    note n1: The form posts city\n    refs: ~/entry/2026-12-20-decision, file#web/src/signup.ts\n',
    );
    const lines = out.split('\n');
    const plainAt = lines.findIndex((l) => l === '  PLAIN: A plain finding');
    const cityAt = lines.findIndex((l) => l === '  CITY_OPTIONAL: The city is optional');
    expect(plainAt).toBeGreaterThan(-1);
    expect(cityAt).toBeGreaterThan(plainAt);
    expect(lines.slice(plainAt, cityAt).join('\n')).not.toContain('refs:');
    expect(lines.slice(cityAt, cityAt + 6).join('\n')).toBe(
      '  CITY_OPTIONAL: The city is optional\n    status: stands\n    why: the form lets a reader leave it empty\n    settled in: find-the-drop\n    said by: human\n    refs: ~/finding/CITY_OPTIONAL, file#web/src/signup.ts',
    );
    expect(out).not.toContain('digests');
    expect(out).not.toContain('unit#signup-city/note/n1');
    expect(out).toContain(
      'REFERENCED team-handbook (read only)\n  unit#team-handbook/finding/STYLE: The style guide is settled\n',
    );
    expect(out).not.toContain('entry/2026-12-20-style');
    expect(out).toContain(
      '  read one of the 1 old entries whole: ctx unit get ~/entry/2026-12-20-old\n',
    );
    expect(out.split('\n').filter((l) => l !== legend).join('\n')).not.toContain(
      'unit#signup-city/',
    );
  });
});
