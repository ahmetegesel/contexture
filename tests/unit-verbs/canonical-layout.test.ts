import { readFileSync } from 'node:fs';
import { beforeAll, describe, expect, it } from 'vitest';
import { artifactPath } from '../support/record';
import { fresh, seed } from '../support/snapshot';
import { stage } from '../support/stage';
import { createLane, lane, must, plantArtifact, run, seedUnit, unit } from '../support/unit';

const D = '2026-09-27';
const WS = 'kept line\n   \n\t';
const chomp = (s: string): string => s.replace(/\n+$/, '');
const LEGACY: Record<string, string> = {
  state: 'status: ACTIVE\ncurrent_anchor: A2\nnext_action: "plan the legacy unit"\nobjective: Legacy objective;\n  continued on a second line\nrepos: [cl]\n',
  backlog: '# backlog grammar\n\n@task cl-task\n  OBJECTIVE: "legacy task"\n  STATUS: TODO\n  REFS: a#b c#d\n  DESCRIPTION ::\n    legacy body\n\n\n@task cl-other\n  STATUS: TODO\n  OBJECTIVE: "other task"\n',
  knowledge: '@finding CL_FIND\n  SUMMARY ::\n    a legacy summary\n  REF: "journal#2026-09-20-cl-zero"\n',
  journal: '@anchor A1 ("unit birth", attention: legacy)\n\n@entry 2026-09-20-cl-zero\n  ANCHOR: A1\n  WHAT: "the closed target"\n  THREAD: none\n\n@entry 2026-09-20-cl-one\n  ANCHOR: A1\n  GROUP: cl\n  STATUS: DONE\n  WHAT: unquoted legacy what\n  NOTE: an unknown field\n  CLOSES: 2026-09-20-cl-zero (done: a (nested) reason, kept)\n  THREAD: none\n@anchor A2 ("continues A1", attention: second)\n',
  'lane/cl-lane/recipe': '# recipe\n',
  'lane/cl-lane/journal': '@anchor A0 ("lane boot, no parent anchor")\n\n@entry 2026-09-20-cl-lane\n  ANCHOR: A2\n  GROUP: cl\n  WHAT :: a head line with text\n    and a body line\n  RESULT: kept\n',
};
const files = (sb: string): string => Object.keys(LEGACY).map((k) => readFileSync(artifactPath(sb, 'cl-unit', k), 'utf8')).join('\0');

describe.concurrent('every item reads in the one canonical layout, every value kept', () => {
  let sb0: string;
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      await seedUnit(sb, 'cl-verbs', 'a unit written by the verbs');
      await must(unit(sb, 'task', 'add', 'cl-verbs', 'cl-v', '--objective=a verb task', '--desc=a body'));
      await must(unit(sb, 'record', 'cl-verbs', '--what=a verb entry', `--slug=${D}-cl-v`));
      await must(unit(sb, 'finding', 'add', 'cl-verbs', 'CL_V', '--summary=a verb finding'));
      await must(createLane(sb, 'cl-verbs', 'cl-vl'));
      await must(lane(sb, 'record', 'cl-verbs', 'cl-vl', '--what=a lane entry'));
    }, 'posix', 'canonical');
  });

  describe('CL-b: legacy items read canonical with every value kept and the files untouched (posix plants)', () => {
    let legacy: string;
    beforeAll(() => {
      legacy = stage('posix', 'canonical-legacy');
      for (const [artifact, text] of Object.entries(LEGACY)) plantArtifact(legacy, 'cl-unit', artifact, text);
    });

    it('CL-b [the-record-r5, the-record-r20]: a legacy entry shows canonical: extra fields first, the legacy STATUS, the WHAT quoted, the nested reason whole', async () => {
      const sb = fresh(legacy);
      expect(chomp((await unit(sb, 'entry', 'show', 'cl-unit', '2026-09-20-cl-one')).stdout)).toBe('@entry 2026-09-20-cl-one\n  NOTE: an unknown field\n  ANCHOR: A1\n  STATUS: DONE\n  WHAT: "unquoted legacy what"\n  GROUP: cl\n  THREAD: none\n  CLOSES: 2026-09-20-cl-zero (done: a (nested) reason, kept)');
      const json = (await unit(sb, 'entry', 'show', 'cl-unit', '2026-09-20-cl-one', '--json')).stdout;
      expect(json).not.toContain('"verbatim"');
      expect(json).toContain('"legacy_status":"DONE","refs":[],"closers":[{"kind":"CLOSES","targets":["2026-09-20-cl-zero"],"verdict":"done","reason":"a (nested) reason, kept","extra_text":null}],"extra_fields":[{"key":"NOTE","value":"an unknown field"}]');
      expect((await unit(sb, 'get', 'cl-unit/entry/2026-09-20-cl-zero')).stdout).toBe('@entry 2026-09-20-cl-zero\n  ANCHOR: A1\n  WHAT: "the closed target"\n  THREAD: none\n\n');
      expect(files(sb)).toBe(Object.values(LEGACY).join('\0'));
    });

  });
});
