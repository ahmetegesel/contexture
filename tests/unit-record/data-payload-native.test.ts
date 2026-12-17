import { describe, expect, it } from 'vitest';
import { data } from '../support/data';
import { payload } from '../support/wire';
import { stage } from '../support/stage';

// the unit module's data script reads its stdin payload as bytes: the escape carries any content
// exactly, so a payload line holding a byte that is not UTF-8 reaches the field as that byte and
// is never rewritten to the replacement character. The case pins the fix: the before program
// decoded with String::from_utf8_lossy and answered U+FFFD (EF BF BD) for every invalid byte.

const UNIT = 'payload-u';

describe.concurrent('the unit data script: the payload keeps its bytes', () => {
  it('UD-12 [the-record-r13]: a value that is not valid UTF-8 reaches the answer byte for byte', async () => {
    const sb = stage('posix', 'data-payload');
    const created = await data(sb, 'session.create', [UNIT], payload().kv('objective', 'a unit for the payload').kv('attention', 'the payload case').toString());
    expect(created.code).toBe(0);
    const input = Buffer.concat([Buffer.from('query='), Buffer.from([0xff]), Buffer.from('\n')]);
    const r = await data(sb, 'search.query', [UNIT, '--mode=exact'], input);
    expect(r.code).toBe(0);
    const answer = r.bytes.toString('latin1');
    expect(answer).toContain('"query":"\u00ff"');
    expect(r.bytes.includes(Buffer.from([0xef, 0xbf, 0xbd]))).toBe(false);
  });
});
