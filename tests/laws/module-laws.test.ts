import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { leaks } from '../support/drawer';
import { ROOT } from '../support/root';
import { CORE_SRC, count, DOCS_MOD } from '../support/laws';

const DOCS_LAWS = join(DOCS_MOD, 'laws');
const LANE_LAWS = join(ROOT, 'base/.contexture/modules/lane/laws');
const UNIT_LAWS = join(ROOT, 'base/.contexture/modules/unit/laws');

function lawSlugs(text: string): string[] {
  const out: string[] = [];
  let on = false;
  for (const line of text.split('\n')) {
    if (line.startsWith('@')) {
      on = line === '@laws' || line === '@append @laws';
      continue;
    }
    const m = /^ {2}([A-Za-z0-9][A-Za-z0-9_-]*):/.exec(line);
    if (on && m) out.push(m[1]!);
  }
  return out;
}

describe.concurrent('the module law fragments', () => {
  it('[modules-r12, plugins-r2] keeps the eleven docs laws and the layout, boot, and close clauses in the docs module, the conventions read as the workspace\'s own rules when it keeps one, the new laws path free', () => {
    expect(existsSync(DOCS_LAWS)).toBe(true);
    const text = readFileSync(DOCS_LAWS, 'utf8');
    expect(lawSlugs(text)).toEqual(['docs-first', 'docs-are-code', 'git-dependency', 'corpus-untracked', 'corpus-reconcile', 'gap', 'harness-free', 'docs-audience-separation', 'greppable-evidence', 'fixed-pitfalls', 'section-refs']);
    expect(count(text, /^@append @/)).toBe(4);
    expect(text).toMatch(/^@append @layout$/m);
    expect(text).toContain("the workspace's own rules when it keeps one, read through ctx docs query workspace conventions");
    expect(text).toContain("the general-level docs (the workspace's own conventions when it keeps one, the repo's overview");
    expect(text).toContain("then the general-level docs: the workspace's own conventions when it keeps one and the entering repo's");
    expect(text).not.toContain('(workspace conventions, the repo');
    expect(text).not.toContain('the workspace conventions and the entering');
    expect(text).not.toContain('extensions/modules/docs/README.md');
    expect(text).toMatch(/^@append @boot$/m);
    expect(text).toContain('ctx docs query --index');
    expect(text).toMatch(/^@append @close$/m);
    expect(text).toContain('ctx docs gate');
    expect(text).toContain('a guide edit reconciles the corpus docs that claim it in the same change');
    for (const slug of ['greppable-evidence', 'fixed-pitfalls', 'section-refs']) {
      const law = text.split('\n').filter((l) => l.startsWith(`  ${slug}: `));
      expect(law).toHaveLength(1);
      expect(leaks(law[0]!), `${slug} names no record storage path`).toBe(false);
      expect(law[0]).not.toMatch(/ - |—|–|\.contexture\/|docs\/workspace/);
    }
  });

  it('[modules-r12] keeps the lane subagent clauses in the lane module', () => {
    const text = readFileSync(LANE_LAWS, 'utf8');
    expect(text).toMatch(/^@append @subagents$/m);
    for (const clause of ['branch/worktree', 'landing', 'boundary-warning', 'drift']) expect(text).toMatch(new RegExp(`^ {2}${clause}: `, 'm'));
    expect(text).not.toMatch(/^@append @git$/m);
  });

  it('[modules-r12, plugins-r2] moves the worktree removal from the landing to the unit\'s close: the dispatcher reviews and merges, the closer removes the clean worktree by git with no force, keeps the branch, and the git close hook is a voice and no veto', () => {
    const lane = readFileSync(LANE_LAWS, 'utf8').split('\n').find((l) => l.startsWith('  landing: '));
    expect(lane).toBeDefined();
    expect(lane).toContain('the dispatcher owns it: review the branch (or its PR) and merge');
    expect(lane).toContain("the worktree's removal belongs to whoever closes the unit at the unit's close, never to the landing");
    expect(lane).toContain('a subagent never merges, removes a worktree, or prunes');
    expect(lane).not.toContain('remove the worktree, delete the branch');
    const unit = readFileSync(UNIT_LAWS, 'utf8');
    const close = unit.split('\n').find((l) => l.startsWith("  worktree at a unit's close: "));
    expect(close).toBeDefined();
    expect(close).toContain('whoever closes the unit removes a clean worktree in the same act by git worktree remove .worktrees/<unit> with no force and keeps the branch');
    expect(close).toContain('a merged branch then deleted by git branch -d unit/<slug>');
    expect(close).toContain("the removal of a clean worktree at its unit's close is the human's word in advance and needs none at the act");
    expect(close).toContain("the git extension's close hook is a voice and no veto, listing the worktrees and removing nothing");
    expect(close).not.toMatch(/ - |—|–/);
  });

  it('[modules-r12] names the lane scratch under its unit in the lane boundary-warning and the standing unit scratch in the unit close clause', () => {
    const lane = readFileSync(LANE_LAWS, 'utf8').split('\n').find((l) => l.startsWith('  boundary-warning: '));
    expect(lane).toBeDefined();
    expect(lane).toContain('scratch only under .contexture/tmp/<unit>/<lane>/;');
    expect(lane).not.toContain('scratch only under .contexture/tmp/<lane>/;');
    const unit = readFileSync(UNIT_LAWS, 'utf8').split('\n').find((l) => l.startsWith("  scratch at a unit's close: "));
    expect(unit).toBeDefined();
    expect(unit).toContain("names the unit's standing scratch folder .contexture/tmp/<unit> in one line when it exists as a directory and prints nothing when absent");
    expect(unit).toContain('the close reads the folder and removes nothing');
    expect(unit).not.toMatch(/ - |—|–/);
  });

  it('[modules-r12, the-record-r-nudge] keeps the sweep consent law in the unit module: its one @laws slug binding every sweep that writes, both forms with or without --delete, to the human\'s word in the session, naming the dry run as the one form run without it, and on the leftovers nudge the dry run shown and the move or the delete asked, naming no storage path and no dash as punctuation', () => {
    const text = readFileSync(UNIT_LAWS, 'utf8');
    expect(lawSlugs(text)).toEqual(['sweep-consent']);
    const law = text.split('\n').filter((l) => l.startsWith('  sweep-consent: '));
    expect(law).toHaveLength(1);
    for (const part of [
      'the agent never runs a sweep that writes (ctx unit migrate --sweep or ctx store check --leftovers --sweep, with or without --delete) without the human\'s word in the session',
      'the dry run (--dry-run), which writes nothing, is the one form it runs without that word',
      'on the leftovers nudge of ctx unit list it tells the human what was found, runs the dry run (ctx unit migrate --sweep --dry-run --all), shows it, and asks whether to move the leftovers into a backup or delete them',
      'the nudge, a plan, or a word from an earlier session is never that word',
    ]) expect(law[0]).toContain(part);
    expect(leaks(law[0]!), 'the law names no record storage path').toBe(false);
    expect(law[0]).not.toMatch(/ - |—|–|\.contexture\//);
  });

  it('teaches a finding details out of the load and marked there, the truth in front whole, and nothing binding in the details alone', () => {
    const text = readFileSync(UNIT_LAWS, 'utf8');
    const findings = text.split('\n').find((l) => l.startsWith('  findings: settled knowledge: '));
    expect(findings).toBeDefined();
    expect(findings).toContain('the statement, the reason, and what was ruled out are the truth in front whole');
    expect(findings).toContain('an optional details block holds what is behind them, how it came, its cases, and the words of the day, stays out of the load and prints whole by ctx unit get, and the load marks that it is present');
    expect(findings).toContain('nothing that binds an act stands in the details alone, and a statement says when its details are to be read');
    expect(findings).toContain('a replaced finding keeping its own details and its successor inheriting none unless --details is passed');
    expect(findings).toContain('ctx unit finding update takes one labelled part among statement, reason, ruled_out, details, settled_in, digests, refs, and withdrawn_why');
  });

  it('teaches a scope description and details at begin and that what is left to do is the plans and neither field tells where a scope stands', () => {
    const text = readFileSync(UNIT_LAWS, 'utf8');
    const scopes = text.split('\n').find((l) => l.startsWith('  scopes: '));
    expect(scopes).toBeDefined();
    expect(scopes).toContain('description is the context and the reach of the scope and details its specification and how it lands');
    expect(scopes).toContain("what is left to do is the plan's and neither field tells where a scope stands");
    expect(scopes).toContain('ctx unit scope begin starts a scope in hand, or waiting with --later; --later requires --part-of saying what it is part of: this for one scope in hand, none, or a scope address;');
    const begin = text.split('\n').find((l) => l.startsWith('  begin: '));
    expect(begin).toBeDefined();
    expect(begin).toContain('ctx unit scope begin starts a scope in hand with --objective, optional --criteria, --description, --details, --plan lines, --part-of, and --ref; --later begins it waiting and needs --part-of saying what it is part of: this for one scope in hand, none, or a scope address;');
    expect(begin).toContain("what is left to do is the plan's and neither field tells where a scope stands");
  });

  it('names the met flag and when it is needed, the parent a scope for later names, and the plan tick line flag', () => {
    const text = readFileSync(UNIT_LAWS, 'utf8');
    const scopes = text.split('\n').find((l) => l.startsWith('  scopes: '));
    expect(scopes).toBeDefined();
    expect(scopes).toContain('--later requires --part-of saying what it is part of: this for one scope in hand, none, or a scope address');
    expect(scopes).toContain('ctx unit scope conclude takes --outcome and, when the scope carries criteria, --met="<what shows them met>", which prints as criteria shown met and is never stored, and ticks nothing');
    const begin = text.split('\n').find((l) => l.startsWith('  begin: '));
    expect(begin).toBeDefined();
    expect(begin).toContain('--later begins it waiting and needs --part-of saying what it is part of: this for one scope in hand, none, or a scope address');
    const plan = text.split('\n').find((l) => l.startsWith('  plan: '));
    expect(plan).toBeDefined();
    expect(plan).toContain('ctx unit plan tick takes --line=<N>[,<N>...] and ticks those lines');
    const conclude = text.split('\n').find((l) => l.startsWith('  conclude and drop: '));
    expect(conclude).toBeDefined();
    expect(conclude).toContain('ctx unit scope conclude needs --outcome and, when the scope carries criteria, --met="<what shows them met>", which prints as criteria shown met and is never stored');
  });

  it('narrows the unit references line to no rhythm address and the declared required ref split', () => {
    const refs = readFileSync(UNIT_LAWS, 'utf8').split('\n').filter((l) => l.startsWith('  references: '));
    expect(refs).toHaveLength(1);
    expect(refs[0]).not.toContain('rhythm#');
    expect(refs[0]).not.toContain('never a declared field');
    expect(refs[0]).toContain('a rhythm is not a reference address, being named by its name in the stamp flag and read and written through the rhythm verbs');
    expect(refs[0]).toContain('references are stored as built-in ref lines on the record, and a declaration may declare its own required ref field whose first ref value is the declared field and whose later ref lines are built-in references, while declaring ref optional or as a list is refused');
  });

  it('names the REFERENCED heading for a referenced unit in the load law as the binary prints it', () => {
    const load = readFileSync(UNIT_LAWS, 'utf8').split('\n').filter((l) => l.startsWith('  load: ctx unit load <unit> '));
    expect(load).toHaveLength(1);
    expect(load[0]).toContain("sections in order: the unit's objective and status, next:, NEW FROM OUTSIDE shown until you act there, REFERENCED <unit> (read only) for a referenced unit (its scopes' lines and the first line of each standing finding, full addresses, no references, appending ; details: present after the statement when the finding carries details), IN HAND");
    expect(load[0]).toContain("FINDINGS all and whole (each standing finding's references as one refs: line after its said by line when any, never what it digested, and one short mark details: present on a finding that carries details, never the details text)");
    expect(load[0]).toContain("every page's map block ends with the legend line legend: ~/ stands for unit#<unit>/ (ctx unit get prints the full address)");
    expect(load[0]).toContain("the record text load (main and lane) prints the viewed unit's own unit#<unit>/ addresses as ~/ under it");
    expect(load[0]).not.toContain('PART OF for a referenced unit');
    const loadFindings = readFileSync(UNIT_LAWS, 'utf8').split('\n').filter((l) => l.startsWith('  findings: a lane load prints the same details: present mark as the load;'));
    expect(loadFindings).toHaveLength(1);
    expect(load[0]).toContain('one short mark details: present on a finding that carries details, never the details text');
    expect(load[0]).toContain("for a referenced unit (its scopes' lines and the first line of each standing finding, full addresses, no references, appending ; details: present after the statement when the finding carries details)");
    expect(loadFindings[0]).toContain("the load's machine form carries has_details true when details are non-empty and false when empty, never the details text");
    expect(loadFindings[0]).toContain("search reads the details as a finding's other text, the row being the finding");
  });

  it('teaches the one joined form wait arrived with finding settle as it parses and tells plan tick and scope conclude as two commands', () => {
    const text = readFileSync(UNIT_LAWS, 'utf8');
    const waits = text.split('\n').find((l) => l.startsWith('  waits: '));
    expect(waits).toBeDefined();
    expect(waits).toContain('the one joined form is ctx unit wait arrived <unit> <wait> [--what="..."] [--read-at=<address>] + finding settle <unit> <NAME> --statement="..." ..., where the wait arrival and the finding settle land as one write or nothing lands');
    expect(waits).not.toContain('settles a finding in the same command with +');
    expect(waits).not.toContain('+ ctx unit finding settle');
    const write = text.split('\n').find((l) => l.startsWith('  the write is one: '));
    expect(write).toBeDefined();
    expect(write).toContain('the one joined form is ctx unit wait arrived <unit> <wait> ... + finding settle <unit> <NAME> ..., which lands the arrival and the finding settle as one write or nothing lands');
    expect(write).toContain('ctx unit plan tick and ctx unit scope conclude are two commands, each its own write, run one after the other');
    expect(write).not.toContain('ctx unit plan tick + ctx unit scope conclude');
    expect(write).not.toContain('ctx unit wait arrived + ctx unit finding settle');
    expect(write).not.toContain('+ ctx unit finding settle');
  });

  it('[the-record-r-lst33] names the unit listing among the unit laws\' named looks by a form the verb runs, ctx unit list --repo=<repo>', () => {
    const queries = readFileSync(UNIT_LAWS, 'utf8').split('\n').filter((l) => l.startsWith('  queries: named looks: '));
    expect(queries).toHaveLength(1);
    expect(queries[0]).toContain('named looks: ctx unit list --repo=<repo>');
    expect(queries[0]).toContain('ctx unit refers');
    expect(queries[0]).toContain('ctx unit check');
    expect(queries[0]).not.toMatch(/ctx unit list --repo(?!=<repo>)/);
    expect(queries[0]).not.toMatch(/ctx unit (entry|refs-to|stamp|refresh|audit|bootstrap|task)\b/);
  });

  it('[the-record-r-lst33] carries clarifications one and two in the core laws: read-whole keeps raw logs and dumps searched and read around hits, compact-streams wraps raw shell and runs ctx verbs unwrapped', () => {
    const core = readFileSync(CORE_SRC, 'utf8');
    const readWhole = core.split('\n').filter((l) => l.startsWith('  read-whole: '));
    expect(readWhole).toHaveLength(1);
    expect(readWhole[0]).toContain('an artifact is read whole unless you already know its content and need a specific part for a reason you are sure of');
    expect(readWhole[0]).toContain('raw large logs and dumps are not read whole: search or grep locates, bounded reads around hits answer');
    expect(readWhole[0]).not.toMatch(/ - |—|–/);
    const streams = core.split('\n').filter((l) => l.startsWith('  compact-streams: '));
    expect(streams).toHaveLength(1);
    expect(streams[0]).toContain('raw shell commands execute through the ctx runner (runner mode prefix: ctx run <cmd>)');
    expect(streams[0]).toContain('ctx verbs need no ctx run wrapping');
    expect(streams[0]).toContain('never run raw shell commands without compaction when the runner is present');
    expect(streams[0]).not.toMatch(/ - |—|–/);
  });

  it('[modules-r12] names the lane brief, not the recipe, where the lane brief is meant in the subagent clauses and the lane module', () => {
    const core = readFileSync(CORE_SRC, 'utf8');
    const journal = core.split('\n').filter((l) => l.startsWith('    4. journal: '));
    expect(journal).toHaveLength(1);
    expect(journal[0]).not.toContain('receipts batch');
    expect(journal[0]).toContain("an entry awaiting an act outside the subagent (the dispatcher's read, the human, another subagent) carries --thread");
    const report = core.split('\n').filter((l) => l.startsWith('    5. report: '));
    expect(report).toHaveLength(1);
    expect(report[0]).toContain('its sections the brief names, every claim grounded');
    expect(report[0]).not.toContain('its sections the recipe names');
    const delegation = core.split('\n').filter((l) => l.startsWith('  - search delegation: '));
    expect(delegation).toHaveLength(1);
    expect(delegation[0]).toContain('an earlier brief read to learn a lane) runs in a lane');
    expect(delegation[0]).not.toContain('an earlier recipe read to learn a brief');
    const lane = readFileSync(LANE_LAWS, 'utf8').split('\n').filter((l) => l.startsWith('  branch/worktree: '));
    expect(lane).toHaveLength(1);
    expect(lane[0]).toContain('the brief names the branch/worktree the subagent works on');
    expect(lane[0]).not.toContain('the recipe names the branch/worktree');
    const drift = readFileSync(LANE_LAWS, 'utf8').split('\n').filter((l) => l.startsWith('  drift: '));
    expect(drift).toHaveLength(1);
    expect(drift[0]).toContain('a raw shell command run without ctx run, or a ctx verb wrapped in ctx run, is drift');
  });

  it('pins the subagent clauses of step 1 optional parameters, step 2 the lane load and brief, and the dispatch journal bullet', () => {
    const core = readFileSync(CORE_SRC, 'utf8');
    const step1 = core.split('\n').find((l) => l.startsWith('    1. brief: '));
    expect(step1).toContain('ctx unit help lane names each');
    expect(step1).toContain('and the optional scope handed from, refs, task, decisions, rhythm, facts, substrate, and replace');
    const step2 = core.split('\n').find((l) => l.startsWith('    2. boot: '));
    expect(step2).toContain("the lane load (ctx unit load <unit> --lane=<lane>: the lane brief, the scope it was handed from, and the unit's findings), the lane brief at its address");
    expect(step2).not.toContain("the unit's state and scopes");
    const bullet = core.split('\n').find((l) => l.startsWith('  - journal the dispatch: '));
    expect(bullet).toBeDefined();
    expect(bullet).toContain("ctx unit lane delegate writes the lane record, the brief, and the parent's wait on the child; the child's first lane journal entry is its load receipt");
    expect(core.split('\n').filter((l) => l.startsWith('  - journal every dispatch: '))).toEqual([]);
  });

  it('pins the waiting-scope conclusion, the open-wait close clause, the check before a context ends without the retired sweep, and the installed close gates', () => {
    const unit = readFileSync(UNIT_LAWS, 'utf8');
    const scopes = unit.split('\n').find((l) => l.startsWith('  scopes: '));
    expect(scopes).toContain('a waiting scope concluded directly tells scope-concluded alone and does not turn in hand.');
    expect(scopes).not.toContain('concluded directly stays waiting');
    const theUnit = unit.split('\n').find((l) => l.startsWith('  the unit: '));
    expect(theUnit).toContain('refuses an open scope or an open wait about no scope');
    expect(theUnit).not.toContain('refuses an open scope or an open wait, and');
    const refresh = unit.split('\n').filter((l) => l.startsWith("  no refresh sweep: the artifact sweep is retired, a scope's conclusion answer being the last look and the plan tidied before a context ends;"));
    expect(refresh).toHaveLength(1);
    const closeStart = unit.indexOf('@append @close\n');
    expect(closeStart).toBeGreaterThanOrEqual(0);
    const close = unit.slice(closeStart);
    const beforeEnd = close.slice(0, close.indexOf('  unit close'));
    expect(beforeEnd).toContain('before a context ends (a turn, phase, or intermediate milestone ends; the unit continues active):');
    expect(beforeEnd).toContain('check the open waits and the record: ctx unit check <unit> reads clean');
    expect(beforeEnd).toContain("no sweep runs before a context ends: a scope's conclusion answer is the last look and the plan is tidied before a context ends");
    expect(beforeEnd).toContain('the unit stays active');
    expect(beforeEnd).toContain('no end of a context is a stored entry and no stamp is written');
    expect(beforeEnd).not.toMatch(/\bperiod\b/);
    expect(beforeEnd).not.toContain('settle: land findings the period taught');
    expect(beforeEnd).not.toContain('keep the scopes true');
    expect(close).toContain('run every installed close gate');
    expect(close).toContain('ctx docs gate, chaining ctx docs audit and ctx docs check');
    expect(close).toContain('names the installed close gates in one line (or none when none is installed)');
    const handoff = unit.slice(unit.indexOf('@append @handoff\n'));
    expect(handoff).toContain('compaction or clearing near (any moment, before a context ends):');
    expect(handoff).toContain('1. run the check above, before a context ends, if not done');
    expect(handoff).not.toContain('run the period-end writes');
    expect(handoff).not.toMatch(/\bperiod\b/);
  });

  it('[the-record-r-9rk9q] pins the unit close act and the note natural leave that names the unit close, derived at load and never stored', () => {
    const unit = readFileSync(UNIT_LAWS, 'utf8');
    const notes = unit.split('\n').filter((l) => l.startsWith('  notes: '));
    expect(notes).toHaveLength(1);
    expect(notes[0]).toContain('a note leaves the front naturally when the last scope it is about concludes or is dropped, or the unit closes; derived at load and never stored');
    expect(notes[0]).not.toContain('concludes or is dropped, derived at load');
    const closeStart = unit.indexOf('@append @close\n');
    expect(closeStart).toBeGreaterThanOrEqual(0);
    const close = unit.slice(closeStart);
    expect(close).toContain('unit close (the whole unit objective and backlog complete, or the human ends the unit)');
    expect(close).toContain('every scope is concluded or dropped and every wait about no scope has arrived or been let go');
    expect(close).toContain('close with its outcome: ctx unit close <unit> --outcome="...", which sets status closed');
    expect(close).toContain('a unit is never removed; a closed unit stays readable and answers its addresses');
  });

  it('[modules-r12, the-record-r-9rk9q] requires --remove and --reason on the docs fixed-pitfalls removal command', () => {
    const text = readFileSync(DOCS_LAWS, 'utf8');
    const fixed = text.split('\n').filter((l) => l.startsWith('  fixed-pitfalls: '));
    expect(fixed).toHaveLength(1);
    expect(fixed[0]).toContain('a fixed pitfall is removed through ctx docs pitfall <repo> <slug> <id> --remove --reason=<text>, since a doc describes current truth');
    expect(fixed[0]).not.toMatch(/ctx docs pitfall <repo> <slug> <id> --reason=<text>/);
    expect(fixed[0]).toContain('its id retires and is never recycled');
  });

  it('[the-record-r-9rk9q, the-record-r-xfer1] states the record liveness rule of the new model: every change in place takes a new version and one trace, old entries and lane journal entries are never rewritten, nothing in a unit is removed, and each leaving act names its why', () => {
    const unit = readFileSync(UNIT_LAWS, 'utf8');
    const liveness = unit.split('\n').filter((l) => l.startsWith('  liveness :: '));
    expect(liveness).toHaveLength(1);
    for (const part of [
      'no change is made without its trace',
      'every change in place takes a new version and leaves one trace holding the whole record as it stood',
      'old entries and lane journal entries are never rewritten',
      'nothing in a unit is removed',
      'a note or a wait leaves the front by its own act',
      'a finding stops standing by replace or withdraw with its why',
      'a scope leaves the open work by conclude or drop with its why',
      'every one of them still answers at its address',
    ]) expect(liveness[0]).toContain(part);
    expect(liveness[0]).not.toContain('never edited in place');
    expect(liveness[0]).not.toMatch(/ - |—|–|\.contexture\//);
    const record = unit.split('\n').find((l) => l.startsWith('  unit of work = the unit; '));
    expect(record).toBeDefined();
    expect(record).toContain('every change in place leaves one trace named by the record and the version it replaced holding the whole record as it stood');
  });

  it('describes a scope by the declared fields and statuses the reads print, not an @scope block, keeping the writer holds the volume and the plan a short checklist', () => {
    const shape = readFileSync(UNIT_LAWS, 'utf8').split('\n').filter((l) => l.startsWith('  the shape: '));
    expect(shape).toHaveLength(1);
    expect(shape[0]).toContain('a scope is one record with objective, criteria, plan (a short checklist of numbered lines, [ ] unticked and [x] ticked), status (waiting | in_hand | concluded | dropped), part_of, outcome, dropped_why, title, description, details, its reference lines, and original');
    expect(shape[0]).toContain('the writer holds the volume');
    expect(shape[0]).toContain('the plan is a short checklist and is tidied as it changes');
    expect(shape[0]).not.toContain('@scope');
    expect(shape[0]).not.toMatch(/\b(?:OBJECTIVE|CRITERIA|DESCRIPTION|DETAILS|PLAN|STATUS|OUTCOME|DROPPED_WHY|TITLE)\b/);
  });

  it('names no period in the live laws: the core boot and artifacts and the unit record, unit, close, and handoff clauses speak of a context ending, while the old entry carried field name stays', () => {
    const core = readFileSync(CORE_SRC, 'utf8');
    const unit = readFileSync(UNIT_LAWS, 'utf8');
    expect(core).not.toContain('period');
    const boot8 = core.split('\n').find((l) => l.startsWith('  8. '));
    expect(boot8).toBeDefined();
    expect(boot8).toContain('no stamp is written at boot: a boot is a fresh context load, never a turn boundary, and turns inside one working context take no new stamp');
    expect(boot8).not.toContain('period');
    const artifacts = core.split('\n').find((l) => l.startsWith('  artifacts: '));
    expect(artifacts).toBeDefined();
    expect(artifacts).toContain('nothing waits for a context to end');
    const unitRecord = unit.split('\n').find((l) => l.startsWith('  unit of work = the unit; '));
    expect(unitRecord).toContain('outlives working contexts');
    const theUnit = unit.split('\n').find((l) => l.startsWith('  the unit: '));
    expect(theUnit).toContain('no boundary of a context is stored on the unit');
    const closeStart = unit.indexOf('@append @close\n');
    const handoffStart = unit.indexOf('@append @handoff\n');
    expect(closeStart).toBeGreaterThanOrEqual(0);
    expect(handoffStart).toBeGreaterThan(closeStart);
    const close = unit.slice(closeStart, handoffStart);
    expect(close).toContain('before a context ends (a turn, phase, or intermediate milestone ends; the unit continues active):');
    const handoff = unit.slice(handoffStart);
    expect(handoff).toContain('compaction or clearing near (any moment, before a context ends):');
    const withPeriod = unit.split('\n').filter((l) => l.includes('period'));
    expect(withPeriod).toHaveLength(1);
    expect(withPeriod[0]).toContain('their carried fields (period, group, thread, knowledge, rhythm, closes, supersedes, and original) stay as carried data');
  });

  it('asks the handoff load only what the load shows: the open wait on the lane names it, the report reads at its address, and the journal time from its journal', () => {
    const unit = readFileSync(UNIT_LAWS, 'utf8');
    const handoff = unit.slice(unit.indexOf('@append @handoff\n'));
    expect(handoff).toContain(
      "every lane left in flight is named by the load's open wait on its lane with the wait it awaits; its report is read at its address and the time since its last journal entry is read from its journal; a lane without a report is unknown, never dead.",
    );
    expect(handoff).not.toContain("where its report is read, the report's address");
  });
});
