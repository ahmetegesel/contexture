import { describe, expect, it } from 'vitest';
import { stage } from '../support/stage';
import { unit } from '../support/unit';
import { plantUnitDeclarations, plantUnitRecord } from '../unit-verbs/records-inputs';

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
