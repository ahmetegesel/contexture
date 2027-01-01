//! Direct tests of family four's rhythm module writes: `ctx rhythm write` and
//! `ctx rhythm remove`, pinning stored record bytes, versions, traces, answers, refusals, and the
//! out-of-use return and no-removal-record rules.

#![cfg(test)]

use std::collections::HashMap;

use ctx_core::contract::{
    Answer, Ask, Code, Data, Decision, GroupAnswer, Lacked, Landing, Plan, RefusalKind, Write,
};
use ctx_core::job::{Caller, Job, RecordJob};
use ctx_core::record_write::mechanical::Change;
use ctx_core::rhythm_records::{
    emit_rhythm_record, parse_rhythm_record, parse_rhythm_text, RhythmOrigin, RhythmRecord,
    RhythmStatus,
};

const NOW: &str = "2026-12-25T10:00:00.000001Z";
const OLD: &str = "2026-12-25T09:00:00.000001Z";
const TODAY: &str = "2026-12-25";

const WORK_TEXT: &str = "@rhythm work\n  use when: a work request arrives\n  activation: propose\n  1. OPEN: open it\n  2. CLOSE: close it\n  ground: the rules\nstamp: pass --rhythm=\"work <N> <GATE>\" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)\n\n";
const WORK_CHANGED: &str = "@rhythm work\n  use when: a work request arrives changed\n  activation: auto\n  1. OPEN: open it again\n  2. CLOSE: close it again\n  ground: the rules\n";

struct Fake {
    keys: HashMap<Vec<u8>, Vec<u8>>,
}

impl Fake {
    fn new() -> Fake {
        Fake {
            keys: HashMap::new(),
        }
    }
    fn put(&mut self, key: &str, value: &[u8]) {
        self.keys.insert(key.as_bytes().to_vec(), value.to_vec());
    }
    fn answer(&self, lack: &Lacked) -> Ask {
        match lack {
            Lacked::Group { keys } => Ask::Group {
                keys: keys.clone(),
                answer: GroupAnswer::Keys(
                    keys.iter()
                        .map(|k| self.keys.get(k.as_bytes()).cloned())
                        .collect(),
                ),
            },
            other => panic!("unsupported lack {other:?}"),
        }
    }
}

fn rj(operands: &[&str], stdin: &str) -> RecordJob {
    RecordJob {
        caller: Caller::module(b"test".to_vec()),
        operands: operands.iter().map(|s| s.as_bytes().to_vec()).collect(),
        flags: Vec::new(),
        stdin: stdin.as_bytes().to_vec(),
        now: NOW.as_bytes().to_vec(),
        today: TODAY.as_bytes().to_vec(),
        lane: None,
        json: false,
    }
}

fn run(fake: &Fake, job: Job) -> (Decision, Data) {
    let mut data = Data::new();
    loop {
        match job.decide(&data) {
            Decision::Lacked(lack) => data.add(fake.answer(&lack)),
            d => return (d, data),
        }
    }
}

fn planned(fake: &Fake, job: Job) -> (Plan, Data, Job) {
    let (d, data) = run(fake, job.clone());
    match d {
        Decision::Planned(p) => (p, data, job),
        other => panic!("expected planned, got {}", describe(&other)),
    }
}

fn describe(d: &Decision) -> String {
    match d {
        Decision::Refused(r) => refusal_line(r),
        other => format!("{other:?}"),
    }
}

fn refusal_line(r: &ctx_core::contract::Refusal) -> String {
    match &r.kind {
        RefusalKind::RecordCommand { act, why, next } => {
            let mut s = String::from("refused: ");
            if !act.is_empty() {
                s.push_str(&String::from_utf8_lossy(act));
                s.push_str(": ");
            }
            s.push_str(&String::from_utf8_lossy(why));
            if !next.is_empty() {
                s.push_str("; ");
                s.push_str(&String::from_utf8_lossy(next));
            }
            s
        }
        other => format!("{other:?}"),
    }
}

fn refused(fake: &Fake, job: Job) -> (String, Code) {
    let (d, _) = run(fake, job);
    match d {
        Decision::Refused(r) => {
            let code = r.code;
            (refusal_line(&r), code)
        }
        other => panic!("expected refusal, got {}", describe(&other)),
    }
}

fn put_value(plan: &Plan, key: &str) -> Option<String> {
    for w in &plan.writes {
        if let Write::PutIf { key: k, value, .. } = w {
            if k.as_bytes() == key.as_bytes() {
                return Some(String::from_utf8(value.clone()).expect("utf8"));
            }
        }
    }
    None
}

fn trace_value(plan: &Plan, key: &str) -> Option<String> {
    put_value(plan, key)
}

fn answer_text(job: &Job, data: &Data, plan: &Plan) -> String {
    match job.answer(data, plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).expect("utf8"),
        other => panic!("{other:?}"),
    }
}

fn record_bytes(version: u64, standing: RhythmStatus, lines: bool) -> Vec<u8> {
    let mut draft = parse_rhythm_text(WORK_TEXT.as_bytes(), b"work").expect("draft");
    if !lines {
        draft.lines.clear();
    }
    let rec = RhythmRecord::from_draft(draft, RhythmOrigin::Workspace, None)
        .with_mechanical(
            Some(OLD.as_bytes().to_vec()),
            Some(OLD.as_bytes().to_vec()),
            Change::NotSaid,
            version,
        )
        .with_status(standing);
    emit_rhythm_record(&rec).expect("bytes")
}

#[test]
fn write_creates_the_workspace_record_version_one_with_the_pinned_bytes() {
    let fake = Fake::new();
    let job = Job::RecordRhythmWrite(rj(&["work"], WORK_TEXT));
    let (plan, data, job) = planned(&fake, job);
    let stored = put_value(&plan, "work").expect("record written");
    assert_eq!(
        stored,
        format!(
            "name: \"work\"\nuse_when: \"a work request arrives\"\nactivation: \"propose\"\nsteps ::\n  1. OPEN: open it\n  2. CLOSE: close it\nlines ::\n  ground: the rules\nstatus: \"in_use\"\n_born: \"{NOW}\"\n_changed: \"{NOW}\"\n_change: \"not_said\"\n_version: \"1\"\n"
        )
    );
    assert_eq!(plan.writes.len(), 1, "a create has one write and no trace");
    assert_eq!(
        answer_text(&job, &data, &plan),
        "wrote rhythm work (workspace), version 1: 2 steps\nnext: ctx rhythm show work reads it; stamp it on an act that writes into the unit (--rhythm=\"work <N> <GATE>\")\n"
    );
}

#[test]
fn write_replaces_with_version_plus_one_and_one_trace_holding_the_old_bytes() {
    let mut fake = Fake::new();
    let old = record_bytes(1, RhythmStatus::InUse, true);
    fake.put("work", &old);
    let job = Job::RecordRhythmWrite(rj(&["work"], WORK_CHANGED));
    let (plan, data, job) = planned(&fake, job);
    let stored = put_value(&plan, "work").expect("record replaced");
    assert!(stored.contains("use_when: \"a work request arrives changed\"\n"));
    assert!(stored.contains("activation: \"auto\"\n"));
    assert!(stored.contains("_version: \"2\"\n"));
    assert!(
        stored.contains("_born: \"2026-12-25T09:00:00.000001Z\"\n"),
        "{stored}"
    );
    assert!(
        stored.contains(&format!("_changed: \"{NOW}\"\n")),
        "{stored}"
    );
    let trace = trace_value(&plan, "_trace/work/1").expect("one trace");
    assert!(trace.contains("record: \"rhythm#work\"\n"), "{trace}");
    assert!(trace.contains("version: \"1\"\n"), "{trace}");
    assert!(trace.contains("change: \"not_said\"\n"), "{trace}");
    assert!(
        trace.contains("\nchange: \"not_said\"\ncaller: \"module:test\"\nfingerprint: "),
        "{trace}"
    );
    assert!(!trace.contains("\nwhy: "), "{trace}");
    assert!(!trace.contains("\nunit: "), "{trace}");
    assert!(!trace.contains("\nscope: "), "{trace}");
    assert!(trace.contains("whole ::\n"), "{trace}");
    assert_eq!(
        answer_text(&job, &data, &plan),
        "wrote rhythm work (workspace), version 2: 2 steps\nnext: ctx rhythm show work reads it; stamp it on an act that writes into the unit (--rhythm=\"work <N> <GATE>\")\n"
    );
}

#[test]
fn write_onto_an_out_of_use_record_brings_the_same_record_back_in_use() {
    let mut fake = Fake::new();
    let old = record_bytes(3, RhythmStatus::OutOfUse, true);
    fake.put("work", &old);
    let job = Job::RecordRhythmWrite(rj(&["work"], WORK_TEXT));
    let (plan, data, job) = planned(&fake, job);
    let stored = put_value(&plan, "work").expect("record brought back");
    assert!(stored.contains("status: \"in_use\"\n"), "{stored}");
    assert!(stored.contains("_version: \"4\"\n"), "{stored}");
    let trace = trace_value(&plan, "_trace/work/3").expect("trace of version 3");
    assert!(trace.contains("status: \"out_of_use\"\n"), "{trace}");
    assert_eq!(
        answer_text(&job, &data, &plan),
        "wrote rhythm work (workspace), version 4: 2 steps\nit is back in use\nnext: ctx rhythm show work reads it; stamp it on an act that writes into the unit (--rhythm=\"work <N> <GATE>\")\n"
    );
}

#[test]
fn write_without_standing_lines_omits_the_optional_lines_block_and_clears_an_old_one() {
    let text = "@rhythm work\n  use when: a work request arrives\n  activation: propose\n  1. OPEN: open it\n";
    let fake = Fake::new();
    let job = Job::RecordRhythmWrite(rj(&["work"], text));
    let (plan, _data, _job) = planned(&fake, job);
    let stored = put_value(&plan, "work").unwrap();
    assert!(!stored.contains("lines ::"), "{stored}");
    let parsed = parse_rhythm_record(b"work", stored.as_bytes()).expect("parses without lines");
    assert!(parsed.lines.is_empty());

    let mut fake = Fake::new();
    fake.put("work", &record_bytes(1, RhythmStatus::InUse, true));
    let job = Job::RecordRhythmWrite(rj(&["work"], text));
    let (plan, _data, _job) = planned(&fake, job);
    let stored = put_value(&plan, "work").unwrap();
    assert!(!stored.contains("lines ::"), "{stored}");
    assert!(parse_rhythm_record(b"work", stored.as_bytes())
        .unwrap()
        .lines
        .is_empty());
}

#[test]
fn remove_marks_out_of_use_with_one_trace_keeps_the_record_and_writes_no_removal_record() {
    let mut fake = Fake::new();
    let old = record_bytes(1, RhythmStatus::InUse, true);
    fake.put("work", &old);
    let job = Job::RecordRhythmRemove(rj(&["work"], ""));
    let (plan, data, job) = planned(&fake, job);
    let stored = put_value(&plan, "work").expect("the record is kept and changed");
    assert!(stored.contains("status: \"out_of_use\"\n"), "{stored}");
    assert!(stored.contains("_version: \"2\"\n"), "{stored}");
    assert_eq!(
        parse_rhythm_record(b"work", stored.as_bytes())
            .unwrap()
            .status,
        RhythmStatus::OutOfUse
    );
    let trace = trace_value(&plan, "_trace/work/1").expect("one trace holding version 1");
    assert!(trace.contains("record: \"rhythm#work\"\n"), "{trace}");
    assert!(
        trace.contains("\nchange: \"not_said\"\ncaller: \"module:test\"\nfingerprint: "),
        "{trace}"
    );
    assert!(trace.contains("whole ::\n"), "{trace}");
    assert!(plan
        .writes
        .iter()
        .all(|w| !matches!(w, Write::DeleteIf { .. })));
    assert!(put_value(&plan, "_trace/work/removed").is_none());
    assert_eq!(plan.writes.len(), 2, "the record put and its one trace");
    assert_eq!(
        answer_text(&job, &data, &plan),
        "took rhythm work out of use; a copy under it, if one exists, shows again\nnext: carry on; ctx rhythm write work brings it back\n"
    );
}

#[test]
fn remove_of_an_already_out_of_use_copy_answers_rc0_with_nothing_changing() {
    let mut fake = Fake::new();
    fake.put("work", &record_bytes(2, RhythmStatus::OutOfUse, true));
    let job = Job::RecordRhythmRemove(rj(&["work"], ""));
    let (plan, data, job) = planned(&fake, job);
    assert!(plan.writes.is_empty(), "already out of use writes nothing");
    assert_eq!(
        answer_text(&job, &data, &plan),
        "rhythm work is out of use already; nothing changes\n"
    );
}

#[test]
fn remove_without_a_workspace_copy_refuses_even_when_an_extension_copy_stands() {
    let fake = Fake::new();
    let (line, code) = refused(&fake, Job::RecordRhythmRemove(rj(&["work"], "")));
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: rhythm remove: work names no workspace rhythm; only the workspace's own copy is taken out of use (ctx rhythm list shows the copies), write one with ctx rhythm write work < rhythm.txt, and ctx rhythm show work reads any copy"
    );
    let (line, code) = refused(&fake, Job::RecordRhythmRemove(rj(&["authoring"], "")));
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: rhythm remove: authoring names no workspace rhythm; only the workspace's own copy is taken out of use (ctx rhythm list shows the copies), write one with ctx rhythm write authoring < rhythm.txt, and ctx rhythm show authoring reads any copy"
    );

    let mut fake = Fake::new();
    let mut draft = parse_rhythm_text(WORK_TEXT.as_bytes(), b"work").unwrap();
    draft.name = b"work".to_vec();
    let ext = RhythmRecord::from_draft(
        draft,
        RhythmOrigin::Extension,
        Some(b"docs-discipline".to_vec()),
    );
    fake.put(
        "docs-discipline/work",
        &emit_rhythm_record(&ext).expect("extension bytes"),
    );
    let (line, code) = refused(&fake, Job::RecordRhythmRemove(rj(&["work"], "")));
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: rhythm remove: work names no workspace rhythm; only the workspace's own copy is taken out of use (ctx rhythm list shows the copies), write one with ctx rhythm write work < rhythm.txt, and ctx rhythm show work reads any copy"
    );
}

#[test]
fn write_refuses_text_that_is_no_rhythm_a_foreign_header_and_a_bad_name() {
    let fake = Fake::new();
    let (line, code) = refused(
        &fake,
        Job::RecordRhythmWrite(rj(&["work"], "not a rhythm\n")),
    );
    assert_eq!(
        line,
        "refused: rhythm write: the text is no rhythm, line 1: the first line is not @rhythm <name>; write @rhythm work at column 0 with use when, activation, and numbered steps (stdin)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let (line, code) = refused(
        &fake,
        Job::RecordRhythmWrite(rj(
            &["work"],
            "@rhythm other\n  use when: x\n  activation: propose\n  1. GO: go\n",
        )),
    );
    assert_eq!(
        line,
        "refused: rhythm write: the header names other, not work; write one rhythm under its own name (stdin)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let (line, code) = refused(&fake, Job::RecordRhythmWrite(rj(&["docs/work"], WORK_TEXT)));
    assert_eq!(
        line,
        "refused: rhythm write: docs/work is not a rhythm name; a letter or digit, then letters, digits, underscore, or dash"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    // A rhythm text's refusal names its line and the defect, and a missing piece names what is
    // missing: the stamp line reads not as the generated hint for this name.
    for (text, want) in [
        (
            "@rhythm work\n  use when: a work request arrives\n  activation: propose\n  1. GO: go\nstamp: pass --rhythm=\"other <N> <GATE>\" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)\n",
            "refused: rhythm write: the text is no rhythm, line 5: the stamp line reads not as the generated hint for work; write @rhythm work at column 0 with use when, activation, and numbered steps (stdin)",
        ),
        (
            "@rhythm work\n  activation: propose\n  1. GO: go\n",
            "refused: rhythm write: the text is no rhythm, no use when line; write @rhythm work at column 0 with use when, activation, and numbered steps (stdin)",
        ),
        (
            "@rhythm work\n  use when: a work request arrives\n  1. GO: go\n",
            "refused: rhythm write: the text is no rhythm, no activation line; write @rhythm work at column 0 with use when, activation, and numbered steps (stdin)",
        ),
        (
            "@rhythm work\n  use when: a work request arrives\n  activation: propose\n",
            "refused: rhythm write: the text is no rhythm, no numbered steps; write @rhythm work at column 0 with use when, activation, and numbered steps (stdin)",
        ),
        (
            "@rhythm work\n  use when: a work request arrives\n  activation: propose\n  1. GO: one\n  3. END: three\n",
            "refused: rhythm write: the text is no rhythm, line 5: step 3 is out of order; write @rhythm work at column 0 with use when, activation, and numbered steps (stdin)",
        ),
        (
            "@rhythm work\n  use when: a work request arrives\n  activation: propose\n  1. GO: one\n  2. go: two\n",
            "refused: rhythm write: the text is no rhythm, line 5: the gate go is not an upper case gate name; write @rhythm work at column 0 with use when, activation, and numbered steps (stdin)",
        ),
    ] {
        let (line, code) = refused(&fake, Job::RecordRhythmWrite(rj(&["work"], text)));
        assert_eq!(line, want, "text: {text:?}");
        assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
    }
}

#[test]
fn write_repairs_a_malformed_workspace_record_with_one_trace_keeping_the_old_bytes() {
    let mut fake = Fake::new();
    let malformed = b"not a rhythm record\n";
    fake.put("work", malformed);
    let job = Job::RecordRhythmWrite(rj(&["work"], WORK_TEXT));
    let (plan, data, job) = planned(&fake, job);
    let stored = put_value(&plan, "work").expect("repaired record written");
    assert_eq!(
        stored,
        format!(
            "name: \"work\"\nuse_when: \"a work request arrives\"\nactivation: \"propose\"\nsteps ::\n  1. OPEN: open it\n  2. CLOSE: close it\nlines ::\n  ground: the rules\nstatus: \"in_use\"\n_born: \"{NOW}\"\n_changed: \"{NOW}\"\n_change: \"not_said\"\n_version: \"1\"\n"
        )
    );
    let trace = trace_value(&plan, "_trace/work/1").expect("one trace holding the raw old bytes");
    assert!(trace.contains("record: \"rhythm#work\"\n"), "{trace}");
    assert!(trace.contains("version: \"1\"\n"), "{trace}");
    assert!(
        trace.contains("\nchange: \"not_said\"\ncaller: \"module:test\"\nfingerprint: "),
        "{trace}"
    );
    assert!(
        trace.contains("whole ::\n  not a rhythm record\n"),
        "{trace}"
    );
    assert_eq!(
        answer_text(&job, &data, &plan),
        "wrote rhythm work (workspace), version 1: 2 steps\nnext: ctx rhythm show work reads it; stamp it on an act that writes into the unit (--rhythm=\"work <N> <GATE>\")\n"
    );
}

#[test]
fn remove_of_a_malformed_workspace_record_refuses_naming_the_write_repair_path() {
    let mut fake = Fake::new();
    fake.put("work", b"not a rhythm record\n");
    let (line, code) = refused(&fake, Job::RecordRhythmRemove(rj(&["work"], "")));
    assert_eq!(
        line,
        "refused: rhythm remove: the workspace rhythm work is malformed; write the workspace copy again to repair it (ctx rhythm write work < rhythm.txt)"
    );
    assert_eq!(code, ctx_core::contract::ERR_STORAGE_CORRUPT);
}
