//! Direct tests of the rhythm record reader: stored record decode and emit bytes, the show-layout
//! text grammar and its refusals, effective-copy resolution, and the stamp next-gate and current
//! lines.

#![cfg(test)]

use ctx_core::record_write::mechanical::Change;
use ctx_core::rhythm_records::{
    current_line, current_line_from_steps, effective_copies, effective_copy, emit_rhythm_record,
    key_matches, name_ok, next_gate, next_gate_line, next_gate_line_of, next_gate_of,
    parse_rhythm_record, parse_rhythm_text, RhythmActivation, RhythmDefect, RhythmDraft,
    RhythmOrigin, RhythmRecord, RhythmRecordError, RhythmStandingLine, RhythmStatus, RhythmStepDef,
    RhythmTextError, StampMismatch, ACTIVATION, NAME, STATUS, USE_WHEN,
};
use ctx_core::unit_records::RhythmStamp;

const BORN: &[u8] = b"2026-12-25T09:50:00.000022Z";

fn draft(name: &[u8]) -> RhythmDraft {
    RhythmDraft {
        name: name.to_vec(),
        use_when: b"the suite needs it".to_vec(),
        activation: RhythmActivation::Propose,
        steps: vec![
            RhythmStepDef {
                gate: b"OPEN".to_vec(),
                outcome: b"open it".to_vec(),
            },
            RhythmStepDef {
                gate: b"CLOSE".to_vec(),
                outcome: b"close it".to_vec(),
            },
        ],
        lines: vec![RhythmStandingLine {
            name: b"ground".to_vec(),
            text: b"the rules".to_vec(),
        }],
    }
}

fn ws_record() -> RhythmRecord {
    RhythmRecord::from_draft(draft(b"probe"), RhythmOrigin::Workspace, None).with_mechanical(
        Some(BORN.to_vec()),
        Some(BORN.to_vec()),
        Change::NotSaid,
        1,
    )
}

fn ext_record(ext: &[u8], name: &[u8], outcome: &[u8]) -> RhythmRecord {
    let mut d = draft(name);
    d.steps[0].outcome = outcome.to_vec();
    RhythmRecord::from_draft(d, RhythmOrigin::Extension, Some(ext.to_vec()))
}

fn step_record(name: &[u8], gates: &[(&[u8], &[u8])]) -> RhythmRecord {
    let steps = gates
        .iter()
        .map(|(g, o)| RhythmStepDef {
            gate: g.to_vec(),
            outcome: o.to_vec(),
        })
        .collect();
    let d = RhythmDraft {
        name: name.to_vec(),
        use_when: b"a trigger".to_vec(),
        activation: RhythmActivation::Propose,
        steps,
        lines: Vec::new(),
    };
    RhythmRecord::from_draft(d, RhythmOrigin::Workspace, None)
}

fn builtin() -> RhythmRecord {
    let mut d = draft(b"authoring");
    d.activation = RhythmActivation::Auto;
    RhythmRecord::from_draft(d, RhythmOrigin::Builtin, None)
}

#[test]
fn a_workspace_record_emits_its_exact_stored_bytes_and_round_trips() {
    let rec = ws_record();
    let bytes = emit_rhythm_record(&rec).expect("storable");
    assert_eq!(
        bytes,
        b"name: \"probe\"\nuse_when: \"the suite needs it\"\nactivation: \"propose\"\nsteps ::\n  1. OPEN: open it\n  2. CLOSE: close it\nlines ::\n  ground: the rules\nstatus: \"in_use\"\n_born: \"2026-12-25T09:50:00.000022Z\"\n_changed: \"2026-12-25T09:50:00.000022Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    assert_eq!(parse_rhythm_record(b"probe", &bytes), Ok(rec));
    assert!(key_matches(b"probe", &ws_record()));
    assert!(!key_matches(b"docs-discipline/probe", &ws_record()));
}

#[test]
fn an_extension_record_carries_its_extension_name_and_key() {
    let rec = ext_record(b"docs-discipline", b"work", b"installed open");
    let bytes = emit_rhythm_record(&rec).expect("storable");
    let text = String::from_utf8(bytes.clone()).expect("utf8");
    assert!(text.contains("status: \"in_use\"\n"), "{text}");
    assert!(!text.contains("origin:"), "{text}");
    assert!(!text.contains("extension:"), "{text}");
    assert_eq!(
        parse_rhythm_record(b"docs-discipline/work", &bytes),
        Ok(rec.clone())
    );
    assert_eq!(rec.key(), b"docs-discipline/work".to_vec());
    assert!(key_matches(b"docs-discipline/work", &rec));
    assert!(!key_matches(b"work", &rec));
    assert!(!key_matches(b"other/work", &rec));
}

#[test]
fn a_migrated_record_omits_unknown_times_and_round_trips() {
    let rec = ws_record().with_mechanical(None, None, Change::NotSaid, 1);
    let bytes = emit_rhythm_record(&rec).expect("storable");
    let text = String::from_utf8(bytes.clone()).expect("utf8");
    assert!(!text.contains("_born"));
    assert!(!text.contains("_changed"));
    assert!(text.contains("_change: \"not_said\"\n_version: \"1\"\n"));
    assert_eq!(parse_rhythm_record(b"probe", &bytes), Ok(rec));
}

#[test]
fn a_builtin_copy_is_no_record_and_refuses_to_emit() {
    assert_eq!(
        emit_rhythm_record(&builtin()),
        Err(RhythmRecordError::NotStorable)
    );
}

#[test]
fn record_decode_refuses_each_malformed_shape_with_its_named_field() {
    assert_eq!(
        parse_rhythm_record(b"probe", b"not a record\n"),
        Err(RhythmRecordError::MalformedRecord)
    );
    let base = String::from_utf8(emit_rhythm_record(&ws_record()).expect("bytes")).expect("utf8");
    let without = |needle: &str| base.replace(needle, "");
    assert_eq!(
        parse_rhythm_record(b"probe", without("name: \"probe\"\n").as_bytes()),
        Err(RhythmRecordError::MissingField(NAME))
    );
    assert_eq!(
        parse_rhythm_record(
            b"probe",
            base.replace("use_when: \"the suite needs it\"\n", "use_when ::\n  x\n")
                .as_bytes()
        ),
        Err(RhythmRecordError::FieldShape(USE_WHEN))
    );
    assert_eq!(
        parse_rhythm_record(
            b"probe",
            base.replace("activation: \"propose\"", "activation: \"banana\"")
                .as_bytes()
        ),
        Err(RhythmRecordError::FieldValue(ACTIVATION))
    );
    // The key says the origin and extension: a slashless key must equal the stored name and an
    // extension key's extension segment and trailing name must be valid and match.
    assert_eq!(
        parse_rhythm_record(b"other", base.as_bytes()),
        Err(RhythmRecordError::FieldValue(NAME))
    );
    assert_eq!(
        parse_rhythm_record(b"Bad Name/probe", base.as_bytes()),
        Err(RhythmRecordError::FieldValue(NAME))
    );
    assert_eq!(
        parse_rhythm_record(b"docs-discipline/other", base.as_bytes()),
        Err(RhythmRecordError::FieldValue(NAME))
    );
    assert_eq!(
        parse_rhythm_record(
            b"probe",
            base.replace(
                "activation: \"propose\"\n",
                "activation: \"propose\"\nactivation: \"auto\"\n"
            )
            .as_bytes()
        ),
        Err(RhythmRecordError::FieldShape(ACTIVATION))
    );
    assert_eq!(
        parse_rhythm_record(
            b"probe",
            base.replace("_version: \"1\"", "_version: \"zero\"")
                .as_bytes()
        ),
        Err(RhythmRecordError::BadMechanical)
    );
    assert_eq!(
        parse_rhythm_record(
            b"probe",
            base.replace("status: \"in_use\"\n", "status: \"gone\"\n")
                .as_bytes()
        ),
        Err(RhythmRecordError::FieldValue(STATUS))
    );
    assert_eq!(
        parse_rhythm_record(
            b"probe",
            base.replace("status: \"in_use\"\n", "status: \"in_use\"\nextra: \"x\"\n")
                .as_bytes()
        ),
        Err(RhythmRecordError::UnknownField(b"extra".to_vec()))
    );
    assert_eq!(
        parse_rhythm_record(
            b"probe",
            base.replace(
                "status: \"in_use\"\n",
                "origin: \"workspace\"\nstatus: \"in_use\"\n"
            )
            .as_bytes()
        ),
        Err(RhythmRecordError::UnknownField(b"origin".to_vec()))
    );
    assert!(matches!(
        parse_rhythm_record(
            b"probe",
            base.replace("  2. CLOSE: close it", "  2. close: close it")
                .as_bytes()
        ),
        Err(RhythmRecordError::BadStep { .. })
    ));
}

#[test]
fn show_layout_text_parses_with_the_generated_hint_ignored() {
    let text = b"@rhythm work\n  use when: a request arrives\n  activation: auto\n  1. GATHER: the facts\n  2. DISCUSS: the dialogue\n  ground: the rules\nstamp: pass --rhythm=\"work <N> <GATE>\" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)\n\n\n";
    let d = parse_rhythm_text(text, b"work").expect("the show layout");
    assert_eq!(d.name, b"work".to_vec());
    assert_eq!(d.use_when, b"a request arrives".to_vec());
    assert_eq!(d.activation, RhythmActivation::Auto);
    assert_eq!(d.steps.len(), 2);
    assert_eq!(d.steps[0].gate, b"GATHER".to_vec());
    assert_eq!(d.steps[1].outcome, b"the dialogue".to_vec());
    assert_eq!(d.lines[0].name, b"ground".to_vec());
    assert_eq!(d.lines[0].text, b"the rules".to_vec());

    // CRLF endings read alike.
    let crlf = String::from_utf8(text.to_vec())
        .expect("utf8")
        .replace('\n', "\r\n")
        .into_bytes();
    assert_eq!(parse_rhythm_text(&crlf, b"work"), Ok(d));
}

#[test]
fn strict_show_layout_refuses_bad_hints_blanks_true_indentation_and_late_steps() {
    let err = |text: &[u8]| parse_rhythm_text(text, b"probe").expect_err("refused");
    let unexpected = |text: &[u8], line| {
        assert_eq!(
            err(text),
            RhythmTextError::NoRhythm(RhythmDefect::UnexpectedLine { line })
        );
    };
    // A garbage hint line at the end is refused.
    unexpected(
        b"@rhythm probe\n  use when: x\n  activation: propose\n  1. GO: go\nstamp: totally garbage\n",
        5,
    );
    // A hint before the steps is refused.
    unexpected(
        b"@rhythm probe\n  use when: x\n  activation: propose\nstamp: pass --rhythm=\"probe <N> <GATE>\" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)\n  1. GO: go\n",
        4,
    );
    // An exact generated hint for another name is refused.
    unexpected(
        b"@rhythm probe\n  use when: x\n  activation: propose\n  1. GO: go\nstamp: pass --rhythm=\"other <N> <GATE>\" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)\n",
        5,
    );
    // A duplicate hint is refused.
    unexpected(
        b"@rhythm probe\n  use when: x\n  activation: propose\n  1. GO: go\nstamp: pass --rhythm=\"probe <N> <GATE>\" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)\nstamp: pass --rhythm=\"probe <N> <GATE>\" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)\n",
        6,
    );
    // A leading blank line and an interior blank line are refused, not skipped.
    unexpected(
        b"\n@rhythm probe\n  use when: x\n  activation: propose\n  1. GO: go\n",
        1,
    );
    unexpected(
        b"@rhythm probe\n  use when: x\n\n  activation: propose\n  1. GO: go\n",
        3,
    );
    // A step line after a standing line is refused.
    unexpected(
        b"@rhythm probe\n  use when: x\n  activation: propose\n  1. GO: go\n  ground: the rules\n  2. CLOSE: close\n",
        6,
    );
    // The two-space indentation is strict: a third space is refused.
    unexpected(
        b"@rhythm probe\n   use when: x\n  activation: propose\n  1. GO: go\n",
        2,
    );
}

#[test]
fn show_layout_refusals_name_the_one_grammar_defect() {
    let err = |text: &[u8]| parse_rhythm_text(text, b"probe").expect_err("refused");
    assert_eq!(
        err(b"  \n\n"),
        RhythmTextError::NoRhythm(RhythmDefect::Empty)
    );
    assert_eq!(
        err(b"# notes\n  use when: x\n  1. GO: x\n"),
        RhythmTextError::NoRhythm(RhythmDefect::NoHeader)
    );
    assert_eq!(
        err(b"@rhythm bad.name\n  use when: x\n  activation: propose\n  1. GO: x\n"),
        RhythmTextError::NoRhythm(RhythmDefect::BadHeader)
    );
    assert_eq!(
        err(b"@rhythm other\n  use when: x\n  activation: propose\n  1. GO: x\n"),
        RhythmTextError::HeaderOther {
            other: b"other".to_vec()
        }
    );
    assert_eq!(
        err(b"@rhythm probe\n  activation: propose\n  1. GO: x\n"),
        RhythmTextError::NoRhythm(RhythmDefect::MissingUseWhen)
    );
    assert_eq!(
        err(b"@rhythm probe\n  use when:   \n  activation: propose\n  1. GO: x\n"),
        RhythmTextError::NoRhythm(RhythmDefect::EmptyUseWhen)
    );
    assert_eq!(
        err(b"@rhythm probe\n  use when: x\n  use when: y\n  activation: propose\n  1. GO: x\n"),
        RhythmTextError::NoRhythm(RhythmDefect::DuplicateUseWhen)
    );
    assert_eq!(
        err(b"@rhythm probe\n  use when: x\n  1. GO: x\n"),
        RhythmTextError::NoRhythm(RhythmDefect::MissingActivation)
    );
    assert_eq!(
        err(b"@rhythm probe\n  use when: x\n  activation: propose\n  activation: auto\n  1. GO: x\n"),
        RhythmTextError::NoRhythm(RhythmDefect::DuplicateActivation)
    );
    assert_eq!(
        err(b"@rhythm probe\n  use when: x\n  activation: banana\n  1. GO: x\n"),
        RhythmTextError::NoRhythm(RhythmDefect::BadActivation(b"banana".to_vec()))
    );
    assert_eq!(
        err(b"@rhythm probe\n  use when: x\n  activation: propose\n"),
        RhythmTextError::NoRhythm(RhythmDefect::NoSteps)
    );
    assert_eq!(
        err(b"@rhythm probe\n  use when: x\n  activation: propose\n  1. GO\n"),
        RhythmTextError::NoRhythm(RhythmDefect::BadStep { line: 4 })
    );
    assert_eq!(
        err(b"@rhythm probe\n  use when: x\n  activation: propose\n  1. lower: x\n"),
        RhythmTextError::NoRhythm(RhythmDefect::BadGate {
            line: 4,
            gate: b"lower".to_vec()
        })
    );
    assert_eq!(
        err(b"@rhythm probe\n  use when: x\n  activation: propose\n  1. GO: one\n  2. GO: two\n"),
        RhythmTextError::NoRhythm(RhythmDefect::DuplicateGate {
            line: 5,
            gate: b"GO".to_vec()
        })
    );
    assert_eq!(
        err(b"@rhythm probe\n  use when: x\n  activation: propose\n  1. GO:  \n"),
        RhythmTextError::NoRhythm(RhythmDefect::EmptyOutcome { line: 4 })
    );
    assert_eq!(
        err(
            b"@rhythm probe\n  use when: x\n  activation: propose\n  1. GO: one\n  3. END: three\n"
        ),
        RhythmTextError::NoRhythm(RhythmDefect::StepOrder { line: 5, step: 3 })
    );
    assert_eq!(
        err(b"@rhythm probe\n  use when: x\n  activation: propose\n  1. GO: one\n  _ground: no\n"),
        RhythmTextError::NoRhythm(RhythmDefect::BadStandingName { line: 5 })
    );
    assert_eq!(
        err(
            b"@rhythm probe\n  use when: x\n  activation: propose\n  ground: early\n  1. GO: one\n"
        ),
        RhythmTextError::NoRhythm(RhythmDefect::StandingBeforeSteps { line: 4 })
    );
    assert_eq!(
        err(b"@rhythm probe\n  use when: x\n  activation: propose\n  1. GO: one\nplain\n"),
        RhythmTextError::NoRhythm(RhythmDefect::UnexpectedLine { line: 5 })
    );
    assert!(name_ok(b"probe-1") && !name_ok(b"p.b"));
}

#[test]
fn effective_copies_resolve_workspace_then_extension_byte_order_then_builtin() {
    let mut ws_work = ws_record();
    ws_work.name = b"work".to_vec();
    let ext_work = ext_record(b"docs-discipline", b"work", b"installed");
    let ext_alpha = ext_record(b"alpha", b"gone", b"alpha gone open");
    let ext_zeta = ext_record(b"zeta", b"gone", b"zeta gone open");
    let ext_solo_z = ext_record(b"zeta", b"solo", b"zeta solo open");
    let ext_solo_a = ext_record(b"alpha", b"solo", b"alpha solo open");
    let mut gone_ws = ws_record();
    gone_ws.name = b"gone".to_vec();
    gone_ws.status = RhythmStatus::OutOfUse;
    let routes = vec![
        gone_ws,
        ws_work.clone(),
        ext_work.clone(),
        ext_alpha.clone(),
        ext_zeta,
        ext_solo_z,
        ext_solo_a,
    ];
    let b = builtin();
    let copies = effective_copies(&routes, Some(&b));
    let names: Vec<Vec<u8>> = copies.iter().map(|c| c.record.name.clone()).collect();
    assert_eq!(
        names,
        vec![
            b"work".to_vec(),
            b"gone".to_vec(),
            b"solo".to_vec(),
            b"authoring".to_vec()
        ],
        "workspace names, then extension copies in extension and name order, then the builtin"
    );
    assert_eq!(copies[0].record, ws_work, "the workspace in-use copy wins");
    assert!(copies[0].extension_copy);
    assert!(!copies[0].builtin_copy);
    assert_eq!(
        copies[1].record.extension.as_deref(),
        Some(b"alpha".as_slice()),
        "the out-of-use workspace copy is skipped and the extension byte order first wins"
    );
    assert_eq!(
        copies[2].record.extension.as_deref(),
        Some(b"alpha".as_slice())
    );
    assert!(copies[2].extension_copy);
    assert_eq!(copies[3].record.origin, RhythmOrigin::Builtin);
    assert!(!copies[3].extension_copy);
    assert!(copies[3].builtin_copy);

    // single-name resolution follows the same order
    assert_eq!(effective_copy(&routes, Some(&b), b"work"), Some(ws_work));
    assert_eq!(effective_copy(&routes, Some(&b), b"gone"), Some(ext_alpha));
    assert_eq!(
        effective_copy(&routes, Some(&b), b"authoring"),
        Some(b.clone())
    );
    assert_eq!(effective_copy(&routes, Some(&b), b"nosuch"), None);

    // an out-of-use workspace copy of the builtin's name lets the builtin show again
    let mut ws_author = builtin();
    ws_author.origin = RhythmOrigin::Workspace;
    ws_author.status = RhythmStatus::OutOfUse;
    let only_author = effective_copies(&[ws_author.clone()], Some(&b));
    assert_eq!(only_author.len(), 1);
    assert_eq!(only_author[0].record.origin, RhythmOrigin::Builtin);
    assert!(only_author[0].builtin_copy);
    // an in-use workspace copy shadows the builtin and is listed once
    ws_author.status = RhythmStatus::InUse;
    let shadow = effective_copies(&[ws_author], Some(&b));
    assert_eq!(shadow.len(), 1);
    assert_eq!(shadow[0].record.origin, RhythmOrigin::Workspace);
    assert!(shadow[0].builtin_copy);
    assert!(!shadow[0].extension_copy);
}

#[test]
fn the_next_gate_helper_and_line_read_the_stamp_step_and_gate() {
    let rec = step_record(
        b"probe",
        &[
            (b"OPEN", b"open it"),
            (b"CLOSE", b"close it"),
            (b"LAND", b"land it"),
        ],
    );
    assert_eq!(next_gate(&rec, 1, b"OPEN"), Ok(Some(&rec.steps[1])));
    assert_eq!(next_gate(&rec, 2, b"CLOSE"), Ok(Some(&rec.steps[2])));
    assert_eq!(next_gate(&rec, 3, b"LAND"), Ok(None));
    assert_eq!(next_gate(&rec, 0, b"OPEN"), Err(StampMismatch::NoStep));
    assert_eq!(next_gate(&rec, 4, b"LAND"), Err(StampMismatch::NoStep));
    assert_eq!(next_gate(&rec, 2, b"SHUT"), Err(StampMismatch::NoStep));
    assert_eq!(
        next_gate_line(&rec, 2, b"CLOSE"),
        Ok(b"next gate: 3 LAND: land it".to_vec())
    );
    assert_eq!(
        next_gate_line(&rec, 3, b"LAND"),
        Ok(b"next gate: none; probe ends at 3 LAND".to_vec())
    );
    assert_eq!(next_gate_line(&rec, 2, b"SHUT"), Err(StampMismatch::NoStep));
    // the contract-steps helpers the core stamp check reads
    let contract_steps: Vec<ctx_core::contract::RhythmStep> = rec
        .steps
        .iter()
        .enumerate()
        .map(|(i, s)| ctx_core::contract::RhythmStep {
            step: (i + 1) as u64,
            gate: s.gate.clone(),
            outcome: s.outcome.clone(),
        })
        .collect();
    assert_eq!(
        next_gate_of(&contract_steps, 1, b"OPEN"),
        Ok(Some(&contract_steps[1]))
    );
    assert_eq!(
        next_gate_line_of(b"probe", &contract_steps, 2, b"CLOSE"),
        Ok(b"next gate: 3 LAND: land it".to_vec())
    );
    assert_eq!(
        next_gate_line_of(b"probe", &contract_steps, 3, b"LAND"),
        Ok(b"next gate: none; probe ends at 3 LAND".to_vec())
    );
    assert_eq!(
        next_gate_of(&contract_steps, 2, b"SHUT"),
        Err(StampMismatch::NoStep)
    );
}

#[test]
fn the_current_line_prints_the_four_pinned_forms() {
    let rec = step_record(
        b"work",
        &[
            (b"OPEN", b"open it"),
            (b"CLOSE", b"close it"),
            (b"LAND", b"land it"),
        ],
    );
    assert_eq!(
        current_line(b"none-u", None, None),
        b"rhythm none in force in none-u: the design loop runs until the human confirms a rhythm (ctx rhythm list)".to_vec()
    );
    let stamp = RhythmStamp {
        name: b"work".to_vec(),
        step: 2,
        gate: b"CLOSE".to_vec(),
    };
    assert_eq!(
        current_line(b"u", Some(&stamp), Some(&rec)),
        b"rhythm in force: work at 2 CLOSE; next gate: 3 LAND: land it".to_vec()
    );
    let last = RhythmStamp {
        name: b"work".to_vec(),
        step: 3,
        gate: b"LAND".to_vec(),
    };
    assert_eq!(
        current_line(b"u", Some(&last), Some(&rec)),
        b"rhythm completed: work at its last gate 3 LAND".to_vec()
    );
    let gone = RhythmStamp {
        name: b"tidepool-own".to_vec(),
        step: 2,
        gate: b"BUILD".to_vec(),
    };
    assert_eq!(
        current_line(b"u", Some(&gone), None),
        b"rhythm stale: tidepool-own 2 BUILD matches no step of the effective rhythm; no copy of tidepool-own is in effect now: write it again (ctx rhythm write tidepool-own)".to_vec()
    );
    let stale = RhythmStamp {
        name: b"work".to_vec(),
        step: 2,
        gate: b"SHUT".to_vec(),
    };
    assert_eq!(
        current_line(b"u", Some(&stale), Some(&rec)),
        b"rhythm stale: work 2 SHUT matches no step of the effective rhythm; read it: ctx rhythm show work".to_vec()
    );
}

#[test]
fn current_line_from_steps_prints_the_same_four_forms_for_the_load() {
    let steps: Vec<ctx_core::contract::RhythmStep> = [
        (b"OPEN".as_slice(), b"open it".as_slice()),
        (b"CLOSE".as_slice(), b"close it".as_slice()),
        (b"LAND".as_slice(), b"land it".as_slice()),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (gate, outcome))| ctx_core::contract::RhythmStep {
        step: (i + 1) as u64,
        gate: gate.to_vec(),
        outcome: outcome.to_vec(),
    })
    .collect();
    assert_eq!(
        current_line_from_steps(b"none-u", None, None),
        b"rhythm none in force in none-u: the design loop runs until the human confirms a rhythm (ctx rhythm list)".to_vec()
    );
    let mid = RhythmStamp {
        name: b"work".to_vec(),
        step: 2,
        gate: b"CLOSE".to_vec(),
    };
    assert_eq!(
        current_line_from_steps(b"u", Some(&mid), Some(&steps)),
        b"rhythm in force: work at 2 CLOSE; next gate: 3 LAND: land it".to_vec()
    );
    let last = RhythmStamp {
        name: b"work".to_vec(),
        step: 3,
        gate: b"LAND".to_vec(),
    };
    assert_eq!(
        current_line_from_steps(b"u", Some(&last), Some(&steps)),
        b"rhythm completed: work at its last gate 3 LAND".to_vec()
    );
    let stale = RhythmStamp {
        name: b"work".to_vec(),
        step: 2,
        gate: b"SHUT".to_vec(),
    };
    assert_eq!(
        current_line_from_steps(b"u", Some(&stale), Some(&steps)),
        b"rhythm stale: work 2 SHUT matches no step of the effective rhythm; read it: ctx rhythm show work".to_vec()
    );
    assert_eq!(
        current_line_from_steps(b"u", Some(&last), None),
        b"rhythm stale: work 3 LAND matches no step of the effective rhythm; no copy of work is in effect now: write it again (ctx rhythm write work)".to_vec()
    );
}
