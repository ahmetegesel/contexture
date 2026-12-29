//! Direct tests of the step-five foundation: the pinned stored forms of a plan, a rhythm stamp,
//! a lane brief and report, the eight unit containers' declarations and the rhythm declaration,
//! the shared write helper and declaration read, and the migrated mechanical path.

#![cfg(test)]

use ctx_core::contract::{
    Ask, Data, Decision, Function, GroupAnswer, Key, RefusalKind, ERR_INVALID_ARGUMENT,
};
use ctx_core::record_write::mechanical::{emit, fill_birth};
use ctx_core::record_write::plan::{
    plan_migrated, Outcome, Proposal, RecordState, RecordWrite, VersionCondition,
};
use ctx_core::store_text::{Field, Record};
use ctx_core::unit_records::declarations::{
    entry_declaration, finding_declaration, journal_declaration, lane_declaration,
    note_declaration, rhythm_declaration, scope_declaration, unit_declaration, unit_declarations,
    wait_declaration,
};
use ctx_core::unit_records::{
    command_refusal, decl_key, emit_brief, emit_plan, emit_report, emit_stamp, max_generated,
    parse_address, parse_brief, parse_plan, parse_report, parse_stamp, planned_decision, read_decl,
    record_name, write_record, BriefLine, DeclGap, FormatError, PlanLine, ReportSection,
    RhythmStamp,
};

const NOW: &[u8] = b"2026-12-25T08:00:00.000000Z";
const BORN_AT: &[u8] = b"2026-12-25T09:00:00.000001Z";

fn group(keys: Vec<Key>, answer: GroupAnswer) -> Data {
    Data::with(vec![Ask::Group { keys, answer }])
}

#[test]
fn scope_record_with_a_plan_is_stored_in_declaration_order() {
    let decl = scope_declaration(BORN_AT)
        .decl()
        .expect("scope declaration");
    let plan = emit_plan(&[
        PlanLine {
            text: b"Validate email".to_vec(),
            ticked: true,
        },
        PlanLine {
            text: b"Validate phone".to_vec(),
            ticked: false,
        },
    ]);
    assert_eq!(plan, b"[x] Validate email\n[ ] Validate phone");
    let rec = Record {
        fields: vec![
            Field::line(b"title", vec![b"Form fields".to_vec()]),
            Field::line(
                b"objective",
                vec![b"Check every signup field before submit".to_vec()],
            ),
            Field::line(
                b"criteria",
                vec![b"Each field rejects its bad cases".to_vec()],
            ),
            Field::block(b"plan", plan),
            Field::line(b"status", vec![b"in_hand".to_vec()]),
            Field::line(b"part_of", vec![b"unit#signup-form".to_vec()]),
            Field::line(b"ref", vec![b"file#web/src/signup.ts".to_vec()]),
        ],
    };
    let mut stored = rec;
    fill_birth(&mut stored, BORN_AT);
    assert_eq!(
        emit(&stored, &decl.names()),
        b"objective: \"Check every signup field before submit\"\ncriteria: \"Each field rejects its bad cases\"\nplan ::\n  [x] Validate email\n  [ ] Validate phone\nstatus: \"in_hand\"\npart_of: \"unit#signup-form\"\ntitle: \"Form fields\"\nref: \"file#web/src/signup.ts\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
}

#[test]
fn unit_record_with_a_rhythm_stamp_is_stored_with_the_pinned_block() {
    let decl = unit_declaration(BORN_AT).decl().expect("unit declaration");
    let stamp = emit_stamp(&RhythmStamp {
        name: b"work".to_vec(),
        step: 6,
        gate: b"EXECUTE".to_vec(),
    });
    assert_eq!(stamp, b"name: \"work\"\nstep: \"6\"\ngate: \"EXECUTE\"");
    let rec = Record {
        fields: vec![
            Field::line(b"title", vec![b"Signup form".to_vec()]),
            Field::line(
                b"objective",
                vec![b"Ship the signup form's field checks".to_vec()],
            ),
            Field::line(b"status", vec![b"active".to_vec()]),
            Field::line(b"repos", vec![b"web".to_vec()]),
            Field::block(b"rhythm_stamp", stamp),
            Field::line(b"ref", vec![b"file#web/src/signup.ts".to_vec()]),
        ],
    };
    let mut stored = rec;
    fill_birth(&mut stored, BORN_AT);
    assert_eq!(
        emit(&stored, &decl.names()),
        b"title: \"Signup form\"\nobjective: \"Ship the signup form's field checks\"\nstatus: \"active\"\nrepos: \"web\"\nrhythm_stamp ::\n  name: \"work\"\n  step: \"6\"\n  gate: \"EXECUTE\"\nref: \"file#web/src/signup.ts\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    assert_eq!(
        parse_stamp(b"name: \"work\"\nstep: \"6\"\ngate: \"EXECUTE\""),
        Ok(RhythmStamp {
            name: b"work".to_vec(),
            step: 6,
            gate: b"EXECUTE".to_vec()
        })
    );
    assert_eq!(parse_stamp(b"steps: \"6\""), Err(FormatError::Stamp));
    assert_eq!(
        parse_plan(b"[ ] only"),
        Ok(vec![PlanLine {
            text: b"only".to_vec(),
            ticked: false,
        }])
    );
    assert_eq!(parse_plan(b"nope"), Err(FormatError::PlanLine { line: 1 }));
}

#[test]
fn lane_brief_and_report_blocks_are_stored_as_pinned_sub_lines_and_parts() {
    let brief = vec![
        BriefLine {
            key: b"goal".to_vec(),
            value: b"Check invoice numbering against the ledger".to_vec(),
        },
        BriefLine {
            key: b"branch".to_vec(),
            value: b".worktrees/signup-form on branch unit/signup-form at 8dc45b2c".to_vec(),
        },
        BriefLine {
            key: b"scope".to_vec(),
            value: b"file#web/src/invoice.ts".to_vec(),
        },
        BriefLine {
            key: b"report".to_vec(),
            value: b"VERDICT :: what it carries".to_vec(),
        },
        BriefLine {
            key: b"report".to_vec(),
            value: b"FINDINGS :: what it carries".to_vec(),
        },
        BriefLine {
            key: b"boundary".to_vec(),
            value: b"never use /tmp or any path outside the workspace".to_vec(),
        },
    ];
    let brief_body = emit_brief(&brief);
    assert_eq!(
        brief_body,
        b"goal: Check invoice numbering against the ledger\nbranch: .worktrees/signup-form on branch unit/signup-form at 8dc45b2c\nscope: file#web/src/invoice.ts\nreport: VERDICT :: what it carries\nreport: FINDINGS :: what it carries\nboundary: never use /tmp or any path outside the workspace"
    );
    assert_eq!(parse_brief(&brief_body), Ok(brief.clone()));
    assert_eq!(
        parse_brief(b"no colon"),
        Err(FormatError::BriefLine { line: 1 })
    );

    let report = vec![
        ReportSection {
            name: b"VERDICT".to_vec(),
            text: b"done: invoice ids match the ledger".to_vec(),
        },
        ReportSection {
            name: b"FINDINGS".to_vec(),
            text: b"none".to_vec(),
        },
    ];
    let report_body = emit_report(&report);
    assert_eq!(
        report_body,
        b"VERDICT ::\n  done: invoice ids match the ledger\nFINDINGS ::\n  none"
    );
    assert_eq!(parse_report(&report_body), Ok(report.clone()));
    assert_eq!(
        parse_report(b"  orphan"),
        Err(FormatError::Report { line: 1 })
    );

    let decl = lane_declaration(BORN_AT).decl().expect("lane declaration");
    let rec = Record {
        fields: vec![
            Field::block(b"brief", brief_body),
            Field::block(b"report", report_body),
            Field::line(
                b"handed_from",
                vec![b"unit#signup-form/scope/form-fields".to_vec()],
            ),
        ],
    };
    let mut stored = rec;
    fill_birth(&mut stored, BORN_AT);
    assert_eq!(
        emit(&stored, &decl.names()),
        b"brief ::\n  goal: Check invoice numbering against the ledger\n  branch: .worktrees/signup-form on branch unit/signup-form at 8dc45b2c\n  scope: file#web/src/invoice.ts\n  report: VERDICT :: what it carries\n  report: FINDINGS :: what it carries\n  boundary: never use /tmp or any path outside the workspace\nreport ::\n  VERDICT ::\n    done: invoice ids match the ledger\n  FINDINGS ::\n    none\nhanded_from: \"unit#signup-form/scope/form-fields\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
}

#[test]
fn every_unit_declaration_and_the_rhythm_declaration_round_trips_its_exact_bytes() {
    let scope = scope_declaration(NOW);
    let expected_scope = b"module: \"unit\"\nparent: \"unit\"\nname: \"scope\"\ndescription: \"a scope of work inside a unit\"\nminting: \"given\"\nfields: \"objective: required line\"\nfields: \"criteria: optional line\"\nfields: \"plan: optional block\"\nfields: \"status: required line one-of waiting|in_hand|concluded|dropped\"\nfields: \"part_of: required line\"\nfields: \"outcome: optional line\"\nfields: \"dropped_why: optional line\"\nfields: \"title: optional line\"\nfields: \"description: optional line\"\nfields: \"details: optional line\"\nfields: \"original: optional block never\"\nmoves: \"begin from none to in_hand|waiting needs objective\"\nmoves: \"turn to from waiting to in_hand\"\nmoves: \"park from in_hand to waiting\"\nmoves: \"conclude from in_hand|waiting to concluded needs outcome\"\nmoves: \"drop from waiting|in_hand to dropped needs why\"\nmoves: \"reopen from concluded|dropped to waiting needs how, why\"\nremove: \"never\"\n_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    assert_eq!(scope.emit(), expected_scope);
    assert_eq!(
        ctx_core::record_write::declaration::DeclarationRecord::parse_at(
            b"unit",
            b"_decl/unit/scope",
            expected_scope
        )
        .expect("parse scope declaration")
        .emit(),
        expected_scope
    );

    let unit = unit_declaration(NOW);
    let expected_unit = b"module: \"unit\"\nparent: \"\"\nname: \"unit\"\ndescription: \"one unit of work, its state, objective, outcome, and the rhythm stamp it carries\"\nminting: \"given\"\nfields: \"title: optional line\"\nfields: \"objective: required line\"\nfields: \"status: required line one-of active|closed\"\nfields: \"outcome: optional line\"\nfields: \"part_of: optional line\"\nfields: \"repos: optional line list\"\nfields: \"ref_units: optional line list\"\nfields: \"rhythm_stamp: optional block\"\nfields: \"original: optional block never\"\nmoves: \"begin from none to active needs objective\"\nmoves: \"close from active to closed needs outcome\"\nmoves: \"reopen from closed to active needs how, why\"\nremove: \"never\"\n_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    assert_eq!(unit.emit(), expected_unit);
    assert_eq!(
        ctx_core::record_write::declaration::DeclarationRecord::parse_at(
            b"unit",
            b"_decl/unit",
            expected_unit
        )
        .expect("parse unit declaration")
        .emit(),
        expected_unit
    );

    let finding = finding_declaration(NOW);
    let expected_finding = b"module: \"unit\"\nparent: \"unit\"\nname: \"finding\"\ndescription: \"a finding that stands, is replaced, or is withdrawn\"\nminting: \"given\"\nfields: \"statement: required line\"\nfields: \"said_by: optional line never\"\nfields: \"reason: optional line\"\nfields: \"ruled_out: optional line\"\nfields: \"settled_in: optional line\"\nfields: \"digests: optional line list\"\nfields: \"status: required line one-of stands|replaced|withdrawn\"\nfields: \"successor: optional line never\"\nfields: \"withdrawn_why: optional line\"\nfields: \"details: optional block\"\nfields: \"original: optional block never\"\nmoves: \"settle from none to stands needs statement\"\nmoves: \"replace from stands to replaced needs successor\"\nmoves: \"withdraw from stands to withdrawn needs why\"\nremove: \"never\"\n_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    assert_eq!(finding.emit(), expected_finding);
    assert_eq!(
        ctx_core::record_write::declaration::DeclarationRecord::parse_at(
            b"unit",
            b"_decl/unit/finding",
            expected_finding
        )
        .expect("parse finding declaration")
        .emit(),
        expected_finding
    );

    let rhythm = rhythm_declaration(NOW);
    let expected_rhythm = b"module: \"rhythm\"\nparent: \"\"\nname: \"rhythm\"\ndescription: \"one rhythm kept by the rhythm module, one record for each copy, the workspace's above an extension's above the builtin\"\nminting: \"given\"\nfields: \"name: required line never\"\nfields: \"use_when: required line\"\nfields: \"activation: required line one-of propose|auto\"\nfields: \"steps: required block\"\nfields: \"lines: optional block\"\nfields: \"status: optional line one-of in_use|out_of_use default in_use\"\nmoves: \"write from none to in_use needs name, use_when, activation, steps\"\nmoves: \"remove from in_use to out_of_use\"\nmoves: \"write from out_of_use to in_use needs name, use_when, activation, steps\"\nremove: \"never\"\n_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    assert_eq!(rhythm.emit(), expected_rhythm);

    let all = unit_declarations(NOW);
    assert_eq!(all.len(), 8);
    let keys: Vec<Vec<u8>> = all
        .iter()
        .map(|d| d.key().expect("declaration key"))
        .collect();
    assert_eq!(
        keys,
        vec![
            b"_decl/unit".to_vec(),
            b"_decl/unit/scope".to_vec(),
            b"_decl/unit/note".to_vec(),
            b"_decl/unit/wait".to_vec(),
            b"_decl/unit/finding".to_vec(),
            b"_decl/unit/entry".to_vec(),
            b"_decl/unit/lane".to_vec(),
            b"_decl/unit/lane/journal".to_vec(),
        ]
    );
    let mut declared = vec![
        unit_declaration(NOW),
        scope_declaration(NOW),
        note_declaration(NOW),
        wait_declaration(NOW),
        finding_declaration(NOW),
        entry_declaration(NOW),
        lane_declaration(NOW),
        journal_declaration(NOW),
    ];
    declared.push(rhythm_declaration(NOW));
    assert!(
        !String::from_utf8_lossy(&finding_declaration(NOW).emit()).contains("title"),
        "finding declaration has no title field"
    );
    for d in declared {
        let key = d.key().expect("key");
        let module = d.module.clone();
        let bytes = d.emit();
        let parsed =
            ctx_core::record_write::declaration::DeclarationRecord::parse_at(&module, &key, &bytes)
                .expect("declaration round-trip");
        assert_eq!(parsed, d);
        assert_eq!(parsed.remove.as_deref(), Some(&b"never"[..]));
        parsed.decl().expect("typed declaration");
    }
    assert_eq!(
        rhythm_declaration(NOW).key().expect("rhythm key"),
        b"_decl/rhythm"
    );
    assert_eq!(
        ctx_core::record_write::declaration::DeclarationRecord::parse_at(
            b"rhythm",
            b"_decl/rhythm",
            expected_rhythm
        )
        .expect("parse rhythm declaration")
        .emit(),
        expected_rhythm
    );
}

#[test]
fn read_decl_asks_its_group_then_parses_the_declaration_at_its_key() {
    let raw = scope_declaration(NOW).emit();
    let key = decl_key(&[b"unit", b"scope"]);
    let k = Key::new(key.clone());
    let empty = Data::new();
    match read_decl(&empty, b"unit", &key) {
        Err(DeclGap::Lacked(Decision::Lacked(_))) => {}
        other => panic!("expected lack, got {other:?}"),
    }
    let d = group(vec![k.clone()], GroupAnswer::Keys(vec![Some(raw.clone())]));
    let decl = read_decl(&d, b"unit", &key).expect("declaration");
    assert_eq!(decl.container, b"unit/scope".to_vec());
    assert!(decl.field(b"plan").is_some());
    let absent = group(vec![k.clone()], GroupAnswer::Keys(vec![None]));
    assert_eq!(read_decl(&absent, b"unit", &key), Err(DeclGap::Absent));
    let wrong_key = Key::new(b"_decl/unit/note".to_vec());
    let bad = group(vec![wrong_key], GroupAnswer::Keys(vec![Some(raw)]));
    assert!(matches!(
        read_decl(&bad, b"unit", b"_decl/unit/note"),
        Err(DeclGap::Malformed(_))
    ));
}

#[test]
fn write_record_threads_the_command_function_into_its_refusal() {
    let decl = unit_declaration(BORN_AT).decl().expect("unit declaration");
    let data = Data::new();
    let w = RecordWrite {
        module: b"unit",
        record_name: b"signup-form",
        decl: &decl,
        ref_fields: &decl.reference_fields(),
        old: None,
        removal: None,
        proposal: Proposal::Fields {
            actions: &[],
            refs: Vec::new(),
        },
        how: None,
        why: None,
        part: None,
        caller: None,
        unit: Some(b"signup-form"),
        scope: None,
        now: BORN_AT,
        today: b"2026-12-25",
        condition: VersionCondition::Absent,
    };
    match write_record(&data, Function::RecordUnitBegin, &w) {
        Err(Decision::Refused(r)) => {
            assert_eq!(r.function, Function::RecordUnitBegin);
            assert_eq!(r.code, ctx_core::store_text::ERR_SCHEMA_VIOLATION);
            assert!(matches!(r.kind, RefusalKind::StoreGrammar { .. }));
        }
        other => panic!("expected refusal, got {other:?}"),
    }
}

#[test]
fn the_migrated_plan_omits_unknown_times_and_leaves_no_trace() {
    let decl = entry_declaration(BORN_AT)
        .decl()
        .expect("entry declaration");
    let content = Record {
        fields: vec![
            Field::line(b"what", vec![b"The human's word".to_vec()]),
            Field::line(b"date", vec![b"2026-12-19".to_vec()]),
            Field::line(b"period", vec![b"A35".to_vec()]),
            Field::line(b"status", vec![b"in_front".to_vec()]),
        ],
    };
    let outcome = plan_migrated(b"signup-form/entry/2026-12-19-event-1", &decl, &content);
    let Outcome::Planned(plan) = outcome else {
        panic!("migrated plan refused");
    };
    assert_eq!(plan.answer.state, RecordState::Created);
    assert_eq!(plan.answer.version, 1);
    assert!(plan.answer.trace.is_empty());
    assert_eq!(plan.actions.len(), 1);
    match &plan.actions[0] {
        ctx_core::contract::Write::PutIf { key, value, expect } => {
            assert_eq!(key.as_bytes(), b"signup-form/entry/2026-12-19-event-1");
            assert_eq!(expect, &ctx_core::contract::Expect::Absent);
            assert_eq!(
                value,
                &b"what: \"The human's word\"\ndate: \"2026-12-19\"\nperiod: \"A35\"\nstatus: \"in_front\"\n_change: \"not_said\"\n_version: \"1\"\n".to_vec()
            );
        }
        other => panic!("expected one put-if, got {other:?}"),
    }
}

#[test]
fn the_refusal_and_answer_helpers_carry_the_printable_bytes() {
    let r = command_refusal(
        Function::RecordUnitBegin,
        ERR_INVALID_ARGUMENT,
        b"begin",
        b"objective is required",
        b"say what the unit is for (--objective=\"...\")",
    );
    assert_eq!(r.function, Function::RecordUnitBegin);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    match &r.kind {
        RefusalKind::RecordCommand { act, why, next } => {
            assert_eq!(act, b"begin");
            assert_eq!(why, b"objective is required");
            assert_eq!(next, b"say what the unit is for (--objective=\"...\")");
        }
        other => panic!("expected record command kind, got {other:?}"),
    }
    let a = ctx_core::unit_records::record_answer(
        Function::RecordUnitBegin,
        b"began the unit\n".to_vec(),
        Vec::new(),
    );
    match a {
        ctx_core::contract::Answer::RecordVerb { function, out, err } => {
            assert_eq!(function, Function::RecordUnitBegin);
            assert_eq!(out, b"began the unit\n".to_vec());
            assert!(err.is_empty());
        }
        other => panic!("expected record verb answer, got {other:?}"),
    }
}

#[test]
fn address_helpers_split_full_addresses_and_build_names_and_keys() {
    assert_eq!(
        parse_address(b"unit#signup-form/note/n2"),
        Some(ctx_core::unit_records::Address {
            owner: b"unit".to_vec(),
            path: b"signup-form/note/n2".to_vec()
        })
    );
    assert_eq!(parse_address(b"signup-form/note/n2"), None);
    assert_eq!(
        record_name(&[b"signup-form", b"scope", b"form-fields"]),
        b"signup-form/scope/form-fields".to_vec()
    );
    assert_eq!(
        decl_key(&[b"unit", b"lane", b"journal"]),
        b"_decl/unit/lane/journal".to_vec()
    );
}

#[test]
fn the_shared_plan_helper_produces_one_plan_with_its_actions() {
    let decl = note_declaration(BORN_AT).decl().expect("note declaration");
    let data = Data::new();
    let actions = vec![
        ctx_core::store_text::Action::Set(b"text".to_vec(), b"hello".to_vec()),
        ctx_core::store_text::Action::Set(b"status".to_vec(), b"in_front".to_vec()),
    ];
    let w = RecordWrite {
        module: b"unit",
        record_name: b"signup-form/note/n1",
        decl: &decl,
        ref_fields: &decl.reference_fields(),
        old: None,
        removal: None,
        proposal: Proposal::Fields {
            actions: &actions,
            refs: Vec::new(),
        },
        how: None,
        why: None,
        part: None,
        caller: None,
        unit: Some(b"signup-form"),
        scope: Some(b"signup-form/note/n1"),
        now: BORN_AT,
        today: b"2026-12-25",
        condition: VersionCondition::Absent,
    };
    let plan = write_record(&data, Function::RecordNoteAdd, &w).expect("planned");
    assert_eq!(plan.actions.len(), 1);
    let d = planned_decision(plan, Vec::new());
    assert!(matches!(d, Decision::Planned(ref p) if p.writes.len() == 1));
    assert_eq!(parse_plan(b""), Ok(Vec::new()));
    assert_eq!(emit_plan(&[]), Vec::<u8>::new());
    assert_eq!(parse_report(b""), Ok(Vec::new()));
}

#[test]
fn parse_report_accepts_inline_head_text_and_round_trips_indented_text() {
    let inline = b"VERDICT :: done: invoice ids match the ledger\n  and the counter restarts\nFINDINGS ::\n  none";
    assert_eq!(
        parse_report(inline),
        Ok(vec![
            ReportSection {
                name: b"VERDICT".to_vec(),
                text: b"done: invoice ids match the ledger\nand the counter restarts".to_vec(),
            },
            ReportSection {
                name: b"FINDINGS".to_vec(),
                text: b"none".to_vec(),
            },
        ])
    );
    let bare = b"VERDICT ::\n  done: invoice ids match the ledger\nFINDINGS :: none";
    assert_eq!(
        parse_report(bare),
        Ok(vec![
            ReportSection {
                name: b"VERDICT".to_vec(),
                text: b"done: invoice ids match the ledger".to_vec(),
            },
            ReportSection {
                name: b"FINDINGS".to_vec(),
                text: b"none".to_vec(),
            },
        ])
    );
    let sections = parse_report(inline).expect("inline sections");
    let emitted = emit_report(&sections);
    assert_eq!(
        emitted,
        b"VERDICT ::\n  done: invoice ids match the ledger\n  and the counter restarts\nFINDINGS ::\n  none"
    );
    assert_eq!(parse_report(&emitted), Ok(sections));
    assert!(parse_report(b"VERDICT :: done\n  more\nVERDICT :: again").is_err());
}

#[test]
fn max_generated_does_not_overflow_on_the_highest_u64_suffix() {
    let keys = vec![b"u/note/n18446744073709551615".to_vec()];
    assert_eq!(max_generated(&keys, b'n'), 1);
    let both = vec![
        b"u/note/n18446744073709551615".to_vec(),
        b"u/note/n1".to_vec(),
    ];
    assert_eq!(max_generated(&both, b'n'), 2);
    assert_eq!(
        max_generated(&[b"u/note/n2".to_vec(), b"u/note/n5".to_vec()], b'n'),
        6
    );
}
