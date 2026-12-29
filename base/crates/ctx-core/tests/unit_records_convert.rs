//! Direct tests of the step-five family-two conversion core: every old shape maps to the one
//! wave's stored form with renamed names and dropped counts, unknown times are never invented,
//! rhythm files key by owner, malformed rhythm files fail naming the file, and the ideas and
//! unit declarations pin the stored bytes.

#![cfg(test)]

use std::collections::BTreeMap;

use ctx_core::contract::{Data, ERR_ENTITY_EXISTS};
use ctx_core::record_write::declaration::DeclarationRecord;
use ctx_core::record_write::plan::{
    plan_record, removal_read_key, Outcome, Proposal, RecordWrite, VersionCondition,
};
use ctx_core::rhythm_records::{key_matches, parse_rhythm_record};
use ctx_core::store_text::{self, Record, Shape};
use ctx_core::unit_records::convert::{
    assign_unit_names, convert_ideas, convert_rhythms, convert_store, convert_unit,
    convert_unit_declarations, convert_workspace, normalize_old_address, ChildRenames,
    ConvertError, OldArtifact, OldLane, OldRhythmFile, OldUnit, RenameMap, RhythmOwner, TakenNames,
    WorkspaceInput, IDEAS_NS, RHYTHM_NS, STORE_NS, UNIT_NS,
};
use ctx_core::unit_records::emit_stamp;
use ctx_core::unit_records::RhythmStamp;

const NOW: &[u8] = b"2026-12-25T08:00:00.000000Z";

fn record<'a>(bytes_records: &'a [(Vec<u8>, Vec<u8>)], key: &[u8]) -> &'a [u8] {
    bytes_records
        .iter()
        .find(|(k, _)| k.as_slice() == key)
        .map(|(_, b)| b.as_slice())
        .unwrap_or_else(|| panic!("missing key {}", String::from_utf8_lossy(key)))
}

fn parse(bytes: &[u8]) -> Record {
    store_text::parse(bytes).expect("record parse")
}

fn text(rec: &Record, name: &[u8]) -> String {
    String::from_utf8_lossy(&rec.value(name)).to_string()
}

fn assert_no_times(bytes: &[u8]) {
    let s = String::from_utf8_lossy(bytes);
    assert!(!s.contains("_born"), "migrated record invented _born: {s}");
    assert!(
        !s.contains("_changed"),
        "migrated record invented _changed: {s}"
    );
    assert!(s.contains("_change: \"not_said\""), "missing _change: {s}");
    assert!(s.contains("_version: \"1\""), "missing _version: {s}");
}

fn sample_unit() -> OldUnit {
    let state = "status: ACTIVE\ncurrent_anchor: A4\nobjective: \"Ship signup\"\nrepos: [web, api]\nref_sessions: [other-unit]\n";
    let backlog = "@task t1\n  STATUS: TODO\n  OBJECTIVE: \"First\"\n  REFS: [unit#u1/finding/OLD, unit#other/task/x1]\n  DESCRIPTION ::\n    desc line\n  ACCEPTANCE CRITERIA ::\n    crit line\n  IMPLEMENTATION DETAILS ::\n    det line\n\n@task t2\n  STATUS: IN_PROGRESS\n  OBJECTIVE: \"Second\"\n\n@task t3\n  STATUS: DONE\n  OBJECTIVE: \"Third\"\n\n@task t4\n  STATUS: DONE\n  OBJECTIVE: \"Fourth\"\n";
    let knowledge = "@finding ALPHA\n  SUMMARY ::\n    alpha stands\n  REF: \"unit#u1/task/t1\"\n\n@finding BETA\n  SUMMARY ::\n    beta anew\n  SUPERSEDES: ALPHA (better reading)\n  REF: \"unit#u1/task/t1\"\n\n@finding GAMMA\n  SUMMARY ::\n    gamma scope\n  SCOPE: t2\n";
    let journal = "@anchor A1\n\n@entry 2026-12-19-a\n  WHAT: \"did a\"\n  ANCHOR: A2\n  GROUP: build\n  RHYTHM: work 6 EXECUTE\n  THREAD: none\n  KNOWLEDGE: true\n  REF: \"unit#u1/task/t1\"\n\n@entry 2026-12-19-b\n  WHAT: \"did b\"\n  ANCHOR: A2\n  CLOSES: 2026-12-19-a (done: finished a)\n\n@entry 2026-12-19-c\n  WHAT: \"backlog/t3: DONE (shipped third)\"\n  ANCHOR: A2\n\n@entry 2026-12-19-d\n  WHAT: \"backlog/t4: DROPPED (not needed)\"\n  ANCHOR: A2\n";
    let recipe = "@recipe lane-one\n  UNIT: u1\n  LANE: lane-one\n  BRANCH: main\n  RHYTHM: work 1 GATHER\n  TASKS: unit#u1/task/t1\n  DECISIONS: store#detail/x\n\nGOAL ::\n  the goal line\n\nREFS ::\n  file#a.ts\n\nSCOPE ::\n  1. do a thing\n\nFACTS ::\n  fact one\n\nBOUNDARY (hard rules) ::\n  1. first rule\n\nBOOT (read only) ::\n  fixed boot\n\nREPORT ::\n  @report lane-one\n  VERDICT :: done, partial\n  FINDINGS :: each answer\n";
    let report = "@report lane-one\nVERDICT :: done, aim met\nFINDINGS ::\n  one finding\n";
    let lane_journal = "@anchor A1\n\n@entry 2026-12-19-le1\n  WHAT: \"lane did one\"\n  ANCHOR: A2\n  GROUP: build\n  RHYTHM: work 2 GATHER\n  KNOWLEDGE: true\n  REF: \"unit#u1/task/t1\"\n\n@entry 2026-12-19-le2\n  WHAT: \"lane did two\"\n  CLOSES: 2026-12-19-le1 (done: ok)\n";
    OldUnit {
        state: state.as_bytes().to_vec(),
        backlog: backlog.as_bytes().to_vec(),
        knowledge: knowledge.as_bytes().to_vec(),
        journal: journal.as_bytes().to_vec(),
        lanes: vec![OldLane {
            name: b"lane-one".to_vec(),
            recipe: Some(recipe.as_bytes().to_vec()),
            report: Some(report.as_bytes().to_vec()),
            journal: Some(lane_journal.as_bytes().to_vec()),
        }],
    }
}

#[test]
fn unit_state_and_tasks_map_to_unit_and_scope_records() {
    let old = sample_unit();
    let c = convert_unit(b"u1", &old, &TakenNames::default(), &BTreeMap::new()).expect("convert");
    assert_eq!(c.namespace, UNIT_NS);
    assert_eq!(c.counts.units, 1);
    assert_eq!(c.counts.units_active, 1);
    assert_eq!(c.counts.tasks, 4);
    assert_eq!(c.counts.tasks_todo, 1);
    assert_eq!(c.counts.tasks_in_progress, 1);
    assert_eq!(c.counts.tasks_done, 2);
    assert_eq!(c.counts.scopes_concluded, 1);
    assert_eq!(c.counts.scopes_dropped, 1);
    assert_eq!(c.counts.stamps_carried, 1);
    assert_eq!(c.dropped.unit_current_anchors, 1);
    assert!(c.renames.is_empty());

    let unit_bytes = record(&c.records, b"u1");
    assert_no_times(unit_bytes);
    let unit = parse(unit_bytes);
    assert_eq!(text(&unit, b"title"), "u1");
    assert_eq!(text(&unit, b"objective"), "Ship signup");
    assert_eq!(text(&unit, b"status"), "active");
    assert_eq!(text(&unit, b"repos"), "web");
    assert_eq!(
        unit.values(b"repos"),
        vec![b"web".to_vec(), b"api".to_vec()]
    );
    assert_eq!(unit.values(b"ref_units"), vec![b"unit#other-unit".to_vec()]);
    assert_eq!(
        unit.field(b"rhythm_stamp").expect("stamp").body,
        emit_stamp(&RhythmStamp {
            name: b"work".to_vec(),
            step: 6,
            gate: b"EXECUTE".to_vec(),
        })
    );
    assert!(unit.field(b"outcome").is_none());

    let s1 = parse(record(&c.records, b"u1/scope/t1"));
    assert_no_times(record(&c.records, b"u1/scope/t1"));
    assert_eq!(text(&s1, b"objective"), "First");
    assert_eq!(text(&s1, b"status"), "waiting");
    assert_eq!(text(&s1, b"part_of"), "unit#u1");
    assert_eq!(text(&s1, b"criteria"), "crit line");
    assert_eq!(text(&s1, b"description"), "desc line");
    assert_eq!(text(&s1, b"details"), "det line");
    assert_eq!(text(&s1, b"title"), "t1");
    assert_eq!(
        s1.values(b"ref"),
        vec![
            b"unit#u1/finding/OLD".to_vec(),
            b"unit#other/task/x1".to_vec()
        ]
    );

    let s2 = parse(record(&c.records, b"u1/scope/t2"));
    assert_eq!(text(&s2, b"status"), "in_hand");

    let s3 = parse(record(&c.records, b"u1/scope/t3"));
    assert_eq!(text(&s3, b"status"), "concluded");
    assert_eq!(text(&s3, b"outcome"), "shipped third");
    assert!(s3.field(b"dropped_why").is_none());

    let s4 = parse(record(&c.records, b"u1/scope/t4"));
    assert_eq!(text(&s4, b"status"), "dropped");
    assert_eq!(text(&s4, b"dropped_why"), "not needed");
    assert!(s4.field(b"outcome").is_none());
    assert_eq!(c.counts.records, c.records.len() as u64);
    assert!(c.records.iter().all(|(k, _)| !k.starts_with(b"_trace")));
}

#[test]
fn unit_closed_status_and_outcome_extra_and_stamp_parse_failure() {
    let old = OldUnit {
        state: b"status: CLOSED\ncurrent_anchor: A2\nobjective: \"done\"\nrepos: []\noutcome: \"shipped\"\n".to_vec(),
        journal: b"@entry 2026-12-19-a\n  WHAT: \"x\"\n  RHYTHM: bad x GATE\n".to_vec(),
        ..OldUnit::default()
    };
    let c = convert_unit(b"u2", &old, &TakenNames::default(), &BTreeMap::new()).expect("convert");
    assert_eq!(c.counts.units_closed, 1);
    assert_eq!(c.counts.stamps_failed, 1);
    assert_eq!(c.counts.stamps_carried, 0);
    let unit = parse(record(&c.records, b"u2"));
    assert_eq!(text(&unit, b"status"), "closed");
    assert_eq!(text(&unit, b"outcome"), "shipped");
    assert!(unit.field(b"rhythm_stamp").is_none());
}

#[test]
fn finding_title_is_gone_and_old_title_text_lands_in_original() {
    let old = OldUnit {
        state: OLD_STATE_FOR_TEST.as_bytes().to_vec(),
        knowledge:
            b"@finding TITLED A heading line\n  TITLE: \"The old title\"\n  SUMMARY ::\n    s\n"
                .to_vec(),
        ..OldUnit::default()
    };
    let c = convert_unit(b"u1", &old, &TakenNames::default(), &BTreeMap::new()).expect("convert");
    let f = parse(record(&c.records, b"u1/finding/TITLED"));
    assert!(
        f.field(b"title").is_none(),
        "no title field on a converted finding"
    );
    let original = text(&f, b"original");
    assert!(original.contains("head: A heading line"), "{original}");
    assert!(original.contains("TITLE: \"The old title\""), "{original}");
}

#[test]
fn findings_map_status_successor_reason_and_settled_in() {
    let old = sample_unit();
    let c = convert_unit(b"u1", &old, &TakenNames::default(), &BTreeMap::new()).expect("convert");
    assert_eq!(c.counts.findings, 3);
    assert_eq!(c.counts.supersedes_links, 1);

    let alpha = parse(record(&c.records, b"u1/finding/ALPHA"));
    assert_no_times(record(&c.records, b"u1/finding/ALPHA"));
    assert_eq!(text(&alpha, b"statement"), "alpha stands");
    assert_eq!(text(&alpha, b"status"), "replaced");
    assert_eq!(text(&alpha, b"successor"), "unit#u1/finding/BETA");
    assert_eq!(alpha.values(b"ref"), vec![b"unit#u1/task/t1".to_vec()]);
    assert!(alpha.field(b"reason").is_none());
    assert!(alpha.field(b"said_by").is_none());

    let beta = parse(record(&c.records, b"u1/finding/BETA"));
    assert_eq!(text(&beta, b"status"), "stands");
    assert_eq!(text(&beta, b"reason"), "better reading");
    assert!(beta.field(b"successor").is_none());

    let gamma = parse(record(&c.records, b"u1/finding/GAMMA"));
    assert_eq!(text(&gamma, b"status"), "stands");
    assert_eq!(text(&gamma, b"settled_in"), "t2");
    assert!(gamma.field(b"digests").is_none());
    assert!(gamma.field(b"withdrawn_why").is_none());
}

#[test]
fn journal_entries_carry_marks_closers_and_standing_and_anchors_drop() {
    let old = sample_unit();
    let c = convert_unit(b"u1", &old, &TakenNames::default(), &BTreeMap::new()).expect("convert");
    assert_eq!(c.counts.entries, 4);
    assert_eq!(c.counts.entries_live, 3);
    assert_eq!(c.counts.entries_closed, 1);
    assert_eq!(c.counts.period_markers_unit_journal, 1);
    assert_eq!(c.dropped.period_markers_unit_journal, 1);

    let a = parse(record(&c.records, b"u1/entry/2026-12-19-a"));
    assert_no_times(record(&c.records, b"u1/entry/2026-12-19-a"));
    assert_eq!(text(&a, b"what"), "did a");
    assert_eq!(text(&a, b"date"), "2026-12-19");
    assert_eq!(text(&a, b"period"), "A2");
    assert_eq!(text(&a, b"group"), "build");
    assert_eq!(text(&a, b"knowledge"), "true");
    assert_eq!(text(&a, b"rhythm"), "work 6 EXECUTE");
    assert_eq!(text(&a, b"status"), "digested");
    assert_eq!(text(&a, b"left_why"), "closed by 2026-12-19-b");
    assert!(a.field(b"thread").is_none());
    assert_eq!(a.values(b"ref"), vec![b"unit#u1/task/t1".to_vec()]);
    assert!(a.field(b"closes").is_none());

    let b = parse(record(&c.records, b"u1/entry/2026-12-19-b"));
    assert_eq!(text(&b, b"status"), "in_front");
    assert!(b.field(b"left_why").is_none());
    assert_eq!(text(&b, b"knowledge"), "false");
    assert_eq!(
        b.values(b"closes"),
        vec![b"2026-12-19-a (done: finished a)".to_vec()]
    );

    let c_entry = parse(record(&c.records, b"u1/entry/2026-12-19-c"));
    assert_eq!(text(&c_entry, b"what"), "backlog/t3: DONE (shipped third)");
}

#[test]
fn lanes_convert_brief_report_and_journal_entries() {
    let old = sample_unit();
    let c = convert_unit(b"u1", &old, &TakenNames::default(), &BTreeMap::new()).expect("convert");
    assert_eq!(c.counts.lanes, 1);
    assert_eq!(c.counts.lane_recipes, 1);
    assert_eq!(c.counts.lane_journals, 1);
    assert_eq!(c.counts.lane_reports, 1);
    assert_eq!(c.counts.lane_entries, 2);
    assert_eq!(c.counts.lane_entries_live, 1);
    assert_eq!(c.counts.lane_entries_closed, 1);
    assert_eq!(c.counts.lane_anchors, 1);
    assert_eq!(c.counts.period_markers_lane_journal, 1);
    assert_eq!(c.dropped.period_markers_lane_journal, 1);

    let lane_bytes = record(&c.records, b"u1/lane/lane-one");
    assert_no_times(lane_bytes);
    let lane = parse(lane_bytes);
    assert_eq!(text(&lane, b"handed_from"), "unit#u1");
    let lane_original = String::from_utf8_lossy(
        &lane
            .field(b"original")
            .map(|f| f.body.clone())
            .unwrap_or_default(),
    )
    .to_string();
    assert!(
        lane_original.contains("RHYTHM: work 1 GATHER"),
        "{lane_original}"
    );
    assert!(
        lane_original.contains("BOOT (read only) ::"),
        "{lane_original}"
    );
    assert!(lane_original.contains("fixed boot"), "{lane_original}");
    let brief = lane.field(b"brief").expect("brief").body.clone();
    let brief_text = String::from_utf8_lossy(&brief).to_string();
    assert!(brief_text.contains("goal: the goal line"));
    assert!(brief_text.contains("branch: main"));
    assert!(brief_text.contains("task: unit#u1/task/t1"));
    assert!(brief_text.contains("decision: store#detail/x"));
    assert!(brief_text.contains("ref: file#a.ts"));
    assert!(brief_text.contains("scope: do a thing"));
    assert!(brief_text.contains("fact: fact one"));
    assert!(brief_text.contains("boundary: 1. first rule"));
    assert!(brief_text.contains("report: VERDICT :: done, partial"));
    assert!(brief_text.contains("report: FINDINGS :: each answer"));
    assert!(!brief_text.contains("work 1 GATHER"));
    let report = lane.field(b"report").expect("report").body.clone();
    assert_eq!(
        String::from_utf8_lossy(&report),
        "VERDICT ::\n  done, aim met\nFINDINGS ::\n  one finding"
    );

    let le1 = parse(record(
        &c.records,
        b"u1/lane/lane-one/journal/2026-12-19-le1",
    ));
    assert_no_times(record(
        &c.records,
        b"u1/lane/lane-one/journal/2026-12-19-le1",
    ));
    assert_eq!(text(&le1, b"what"), "lane did one");
    assert_eq!(text(&le1, b"date"), "2026-12-19");
    assert_eq!(text(&le1, b"period"), "A2");
    assert_eq!(text(&le1, b"group"), "build");
    assert_eq!(le1.values(b"ref"), vec![b"unit#u1/task/t1".to_vec()]);
    assert!(le1.field(b"status").is_none());
    assert!(le1.field(b"knowledge").is_none());
    assert!(le1.field(b"rhythm").is_none());
    let le1_original = text(&le1, b"original");
    assert!(
        le1_original.contains("RHYTHM: work 2 GATHER"),
        "{le1_original}"
    );
    assert!(le1_original.contains("KNOWLEDGE: true"), "{le1_original}");
    let le2 = parse(record(
        &c.records,
        b"u1/lane/lane-one/journal/2026-12-19-le2",
    ));
    assert_eq!(text(&le2, b"what"), "lane did two");
    assert!(le2.field(b"period").is_none());
    let le2_original = text(&le2, b"original");
    assert!(
        le2_original.contains("CLOSES: 2026-12-19-le1 (done: ok)"),
        "{le2_original}"
    );
    // journal entries sit inside the lane journal container, never in the unit entry container
    assert!(c
        .records
        .iter()
        .all(|(k, _)| !k.ends_with(b"/entry/2026-12-19-le1")));
}

#[test]
fn store_declarations_and_records_and_details_convert() {
    let decls = vec![OldArtifact {
        key: b"containers/detail".to_vec(),
        bytes: b"description: \"a detail record\"\nminting: \"given\"\nfields: \"objective: required line\"\nfields: \"note: optional block\"\nretired: \"old\"\nowner: \"pkg\"\n".to_vec(),
    }];
    let records = vec![OldArtifact {
        key: b"detail/d1".to_vec(),
        bytes: b"note ::\n  body\nobjective: \"one\"\nref: \"unit#u1/task/t1\"\n".to_vec(),
    }];
    let c = convert_store(&decls, &records, NOW, &RenameMap::default()).expect("store convert");
    assert_eq!(c.namespace, STORE_NS);
    assert_eq!(c.counts.store_declarations, 1);
    assert_eq!(c.counts.store_records, 1);
    assert_eq!(c.counts.details, 1);
    assert_eq!(c.counts.original.store_declaration_lines, 1);
    assert_eq!(c.counts.original.store_retired_ids, 1);
    assert_eq!(
        c.counts
            .store_records_by_container
            .get(b"detail".as_slice()),
        Some(&1)
    );
    assert!(c.records.iter().all(|(k, _)| k != b"_decl/containers"));
    assert_eq!(
        c.records.first().map(|(k, _)| k.as_slice()),
        Some(b"_decl/detail".as_slice())
    );
    assert_eq!(
        c.records.get(1).map(|(k, _)| k.as_slice()),
        Some(b"detail/d1".as_slice())
    );
    let removal = record(&c.records, b"_trace/detail/old/removed");
    let parsed_removal =
        ctx_core::record_write::trace::parse_removal_record(removal).expect("removal record");
    assert_eq!(parsed_removal.why, b"retired before the migration");
    assert_eq!(parsed_removal.at, NOW);

    let decl_bytes = record(&c.records, b"_decl/detail");
    let decl = DeclarationRecord::parse_at(b"store", b"_decl/detail", decl_bytes).expect("decl");
    assert_eq!(decl.module, b"store");
    assert_eq!(decl.parent, b"");
    assert_eq!(decl.name, b"detail");
    assert_eq!(decl.description, b"a detail record");
    assert_eq!(decl.minting, b"given");
    assert_eq!(
        decl.fields,
        vec![
            b"objective: required line".to_vec(),
            b"note: optional block".to_vec()
        ]
    );
    assert!(decl.moves.is_empty());
    assert_eq!(decl.remove, None);
    let ds = String::from_utf8_lossy(decl_bytes);
    assert!(ds.contains("_born: \"2026-12-25T08:00:00.000000Z\""));
    assert!(ds.contains("_changed: \"2026-12-25T08:00:00.000000Z\""));
    assert!(ds.contains("_change: \"not_said\""));
    assert!(ds.contains("_version: \"1\""));
    assert!(!ds.contains("retired"));
    assert!(ds.contains("owner: \"pkg\""));

    let rec_bytes = record(&c.records, b"detail/d1");
    assert_no_times(rec_bytes);
    let rec = parse(rec_bytes);
    assert_eq!(
        String::from_utf8_lossy(rec_bytes),
        "objective: \"one\"\nnote ::\n  body\nref: \"unit#u1/task/t1\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    assert_eq!(rec.field(b"note").map(|f| f.shape), Some(Shape::Block));
}

#[test]
fn store_undeclared_container_warns_and_keeps_fields() {
    let records = vec![OldArtifact {
        key: b"memo/m1".to_vec(),
        bytes: b"text: \"hello\"\n".to_vec(),
    }];
    let c = convert_store(&[], &records, NOW, &RenameMap::default()).expect("store convert");
    assert_eq!(c.counts.store_records, 1);
    assert!(c.warnings.iter().any(|w| w.key == b"memo/m1"
        && w.kind == ctx_core::unit_records::convert::WarningKind::UndeclaredContainer));
    let bytes = record(&c.records, b"memo/m1");
    assert_no_times(bytes);
    assert_eq!(parse(bytes).value(b"text"), b"hello");
}

#[test]
fn ideas_declaration_pins_table_example_and_records_gain_migrated_mechanics() {
    let records = vec![OldArtifact {
        key: b"2026-12-20-a1b2c".to_vec(),
        bytes: b"what ::\n  an idea\nstatus: \"PICKED\"\ndumped: \"2026-12-20\"\npicked_by: \"u1\"\n_born: \"2026-12-20T11:02:09.314159Z\"\n_changed: \"2026-12-25T10:05:44.006117Z\"\n_change: \"not_said\"\n_version: \"2\"\n".to_vec(),
    }];
    let now = b"2026-12-20T08:00:00.000000Z";
    let c = convert_ideas(&records, now, &RenameMap::default()).expect("ideas convert");
    assert_eq!(c.namespace, IDEAS_NS);
    assert_eq!(c.counts.ideas, 1);
    assert_eq!(c.counts.idea_declarations, 1);
    assert_eq!(c.counts.ideas_by_status.get(b"PICKED".as_slice()), Some(&1));
    assert_eq!(
        c.records.first().map(|(k, _)| k.as_slice()),
        Some(b"_decl/idea".as_slice())
    );
    let expected_decl = "module: \"ideas\"\nparent: \"\"\nname: \"idea\"\ndescription: \"one idea in the dump, kept until a unit picks it up or the human drops it\"\nminting: \"given\"\nfields: \"what: required block\"\nfields: \"why: optional block\"\nfields: \"status: optional line one-of OPEN|PICKED|DROPPED default OPEN\"\nfields: \"dumped: optional line default today\"\nfields: \"picked_by: optional line\"\nfields: \"reason: optional line\"\nfields: \"note: optional block\"\nremove: \"never\"\n_born: \"2026-12-20T08:00:00.000000Z\"\n_changed: \"2026-12-20T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    assert_eq!(
        String::from_utf8_lossy(record(&c.records, b"_decl/idea")),
        expected_decl
    );
    let decl =
        DeclarationRecord::parse_at(b"ideas", b"_decl/idea", record(&c.records, b"_decl/idea"))
            .expect("idea decl");
    assert_eq!(decl.remove, Some(b"never".to_vec()));
    assert!(decl.moves.is_empty(), "the free set is not bound by moves");
    let typed = decl.decl().expect("typed idea declaration");
    assert_eq!(typed.moves.len(), 0);
    assert!(!typed.field(b"dumped").expect("dumped").never);
    let idea_bytes = record(&c.records, b"2026-12-20-a1b2c");
    assert_no_times(idea_bytes);
    assert_eq!(
        String::from_utf8_lossy(idea_bytes),
        "what ::\n  an idea\nstatus: \"PICKED\"\ndumped: \"2026-12-20\"\npicked_by: \"u1\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    // missing status defaults to OPEN in the census shape
    let open_record = vec![OldArtifact {
        key: b"2026-12-20-open".to_vec(),
        bytes: b"what ::\n  x\n".to_vec(),
    }];
    let c2 = convert_ideas(&open_record, now, &RenameMap::default()).expect("ideas convert");
    assert_eq!(c2.counts.ideas_by_status.get(b"OPEN".as_slice()), Some(&1));
}

#[test]
fn rhythm_files_key_by_owner_and_malformed_fails_naming_file() {
    let files = vec![
        OldRhythmFile {
            path: b"rhythms/work.md".to_vec(),
            text: b"@rhythm work\n  use when: a work request arrives\n  activation: propose\n  1. GATHER: the request read whole\n  2. EXECUTE: the work lands\n  ground: the rules live here\n".to_vec(),
            owner: RhythmOwner::Workspace,
        },
        OldRhythmFile {
            path: b"extensions/rhythms/work.md".to_vec(),
            text: b"@rhythm work\n  use when: docs work arrives\n  activation: auto\n  1. LOAD: load docs\n".to_vec(),
            owner: RhythmOwner::Extension(b"docs-discipline".to_vec()),
        },
        OldRhythmFile {
            path: b"extensions/rhythms/orphan.md".to_vec(),
            text: b"@rhythm orphan\n  use when: x\n  activation: propose\n  1. A: done\n".to_vec(),
            owner: RhythmOwner::Unowned,
        },
        OldRhythmFile {
            path: b"rhythms/plain.md".to_vec(),
            text: b"just prose\n".to_vec(),
            owner: RhythmOwner::Workspace,
        },
    ];
    let c = convert_rhythms(&files, NOW).expect("rhythm convert");
    assert_eq!(c.namespace, RHYTHM_NS);
    assert_eq!(c.counts.rhythm_declarations, 1);
    assert_eq!(c.counts.rhythm_files_total, 4);
    assert_eq!(c.counts.rhythm_files_converted, 2);
    assert_eq!(c.counts.rhythm_files_no_rhythm, 1);
    assert_eq!(c.dropped.rhythm_files_unowned, 1);
    assert_eq!(
        c.records.first().map(|(k, _)| k.as_slice()),
        Some(b"_decl/rhythm".as_slice())
    );
    let rdecl = DeclarationRecord::parse_at(
        b"rhythm",
        b"_decl/rhythm",
        record(&c.records, b"_decl/rhythm"),
    )
    .expect("rhythm decl");
    assert_eq!(rdecl.remove, Some(b"never".to_vec()));
    assert_eq!(
        c.records.get(1).map(|(k, _)| k.as_slice()),
        Some(b"docs-discipline/work".as_slice())
    );
    assert_eq!(
        c.records.get(2).map(|(k, _)| k.as_slice()),
        Some(b"work".as_slice())
    );

    let ws_bytes = record(&c.records, b"work");
    let ws = parse_rhythm_record(b"work", ws_bytes).expect("workspace rhythm record");
    assert!(key_matches(b"work", &ws));
    assert_eq!(ws.name, b"work");
    assert_eq!(ws.origin, ctx_core::rhythm_records::RhythmOrigin::Workspace);
    assert!(ws.extension.is_none());
    assert_eq!(ws.status, ctx_core::rhythm_records::RhythmStatus::InUse);
    assert_eq!(ws.steps.len(), 2);
    assert_eq!(ws.lines.len(), 1);
    assert!(ws.born.is_none() && ws.changed.is_none());
    assert_eq!(ws.version, 1);
    let ws_text = String::from_utf8_lossy(ws_bytes);
    assert!(!ws_text.contains("_born"));
    assert!(!ws_text.contains("_changed"));
    assert!(ws_text.contains("status: \"in_use\"\n"), "{ws_text}");
    assert!(!ws_text.contains("origin:"), "{ws_text}");
    assert!(!ws_text.contains("extension:"), "{ws_text}");

    let ext_bytes = record(&c.records, b"docs-discipline/work");
    let ext =
        parse_rhythm_record(b"docs-discipline/work", ext_bytes).expect("extension rhythm record");
    assert!(key_matches(b"docs-discipline/work", &ext));
    assert_eq!(
        ext.origin,
        ctx_core::rhythm_records::RhythmOrigin::Extension
    );
    assert_eq!(ext.extension, Some(b"docs-discipline".to_vec()));
    assert_eq!(
        ext.activation,
        ctx_core::rhythm_records::RhythmActivation::Auto
    );
    assert!(ext.born.is_none() && ext.changed.is_none());

    let bad = vec![OldRhythmFile {
        path: b"rhythms/bad.md".to_vec(),
        text: b"@rhythm bad\n  use when: x\n  activation: sometimes\n  1. STEP: outcome\n".to_vec(),
        owner: RhythmOwner::Workspace,
    }];
    let err = convert_rhythms(&bad, NOW).expect_err("malformed rhythm");
    assert_eq!(
        err,
        ConvertError::MalformedRhythmFile {
            path: b"rhythms/bad.md".to_vec()
        }
    );
    assert!(format!("{err}").contains("rhythms/bad.md"));
}

#[test]
fn unit_container_declarations_all_say_remove_never() {
    let c = convert_unit_declarations(NOW);
    assert_eq!(c.namespace, UNIT_NS);
    assert_eq!(c.counts.unit_declarations, 8);
    let keys: Vec<&[u8]> = c.records.iter().map(|(k, _)| k.as_slice()).collect();
    assert_eq!(
        keys,
        vec![
            b"_decl/unit".as_slice(),
            b"_decl/unit/scope".as_slice(),
            b"_decl/unit/note".as_slice(),
            b"_decl/unit/wait".as_slice(),
            b"_decl/unit/finding".as_slice(),
            b"_decl/unit/entry".as_slice(),
            b"_decl/unit/lane".as_slice(),
            b"_decl/unit/lane/journal".as_slice(),
        ]
    );
    for (key, bytes) in &c.records {
        let s = String::from_utf8_lossy(bytes);
        assert!(
            s.contains("remove: \"never\""),
            "missing remove never at {key:?}\n{s}"
        );
        let decl = DeclarationRecord::parse_at(b"unit", key, bytes).expect("declaration parses");
        assert_eq!(decl.remove, Some(b"never".to_vec()));
        assert!(s.contains("_born: \"2026-12-25T08:00:00.000000Z\""));
    }
}

#[test]
fn converted_finding_declaration_carries_the_details_block_field() {
    let c = convert_unit_declarations(NOW);
    let (_, bytes) = c
        .records
        .iter()
        .find(|(k, _)| k.as_slice() == b"_decl/unit/finding")
        .expect("finding declaration");
    let s = String::from_utf8_lossy(bytes);
    assert!(
        s.contains(
            "fields: \"withdrawn_why: optional line\"\nfields: \"details: optional block\"\nfields: \"original: optional block never\"\n"
        ),
        "{s}"
    );
}

#[test]
fn renamed_names_are_listed_and_old_addresses_resolve() {
    let old = OldUnit {
        state: b"status: ACTIVE\ncurrent_anchor: A1\nobjective: \"o\"\nrepos: []\n".to_vec(),
        backlog: b"@task task:one\n  STATUS: TODO\n  OBJECTIVE: \"a\"\n  REFS: [unit#bad:unit/task/task:one, unit#bad:unit/finding/GOOD:1, unit#bad:unit/entry/e:1, unit#bad:unit/lane/lane:bad/journal/s:1]\n\n@task Same\n  STATUS: TODO\n  OBJECTIVE: \"b\"\n\n@task same\n  STATUS: TODO\n  OBJECTIVE: \"c\"\n".to_vec(),
        knowledge: b"@finding GOOD:1\n  SUMMARY ::\n    g\n".to_vec(),
        journal: b"@entry e:1\n  WHAT: \"x\"\n\n@entry e:1\n  WHAT: \"y\"\n".to_vec(),
        lanes: vec![OldLane {
            name: b"lane:bad".to_vec(),
            recipe: Some(b"@recipe x\n  BRANCH: main\n\nGOAL ::\n  g\n".to_vec()),
            report: None,
            journal: Some(b"@entry s:1\n  WHAT: \"one\"\n\n@entry s:1\n  WHAT: \"two\"\n".to_vec()),
        }],
    };
    let taken = TakenNames::default();
    let unit_names = assign_unit_names(&[b"bad:unit".to_vec()], &taken.units);
    assert_eq!(
        unit_names.get(b"bad:unit".as_slice()),
        Some(&b"bad-unit".to_vec())
    );
    let c = convert_unit(b"bad:unit", &old, &taken, &unit_names).expect("convert");

    let keys: Vec<&[u8]> = c.records.iter().map(|(k, _)| k.as_slice()).collect();
    assert!(keys.contains(&b"bad-unit".as_slice()));
    assert!(keys.contains(&b"bad-unit/scope/task-one".as_slice()));
    assert!(keys.contains(&b"bad-unit/scope/Same".as_slice()));
    assert!(keys.contains(&b"bad-unit/scope/same-2".as_slice()));
    assert!(keys.contains(&b"bad-unit/finding/GOOD-1".as_slice()));
    assert!(keys.contains(&b"bad-unit/entry/e-1".as_slice()));
    assert!(keys.contains(&b"bad-unit/entry/e-1-2".as_slice()));
    assert!(keys.contains(&b"bad-unit/lane/lane-bad".as_slice()));
    assert!(keys.contains(&b"bad-unit/lane/lane-bad/journal/s-1".as_slice()));
    assert!(keys.contains(&b"bad-unit/lane/lane-bad/journal/s-1-2".as_slice()));

    let s = parse(record(&c.records, b"bad-unit/scope/task-one"));
    assert_eq!(
        s.values(b"ref"),
        vec![
            b"unit#bad:unit/task/task:one".to_vec(),
            b"unit#bad:unit/finding/GOOD:1".to_vec(),
            b"unit#bad:unit/entry/e:1".to_vec(),
            b"unit#bad:unit/lane/lane:bad/journal/s:1".to_vec(),
        ]
    );
    assert!(c
        .renames
        .iter()
        .any(|r| r.kind == b"unit" && r.old == b"bad:unit" && r.new == b"bad-unit"));
    assert!(c
        .renames
        .iter()
        .any(|r| r.kind == b"scope" && r.old == b"task:one" && r.new == b"task-one"));
    assert!(c
        .renames
        .iter()
        .any(|r| r.kind == b"scope" && r.old == b"same" && r.new == b"same-2"));
    assert!(c
        .renames
        .iter()
        .any(|r| r.kind == b"finding" && r.old == b"GOOD:1" && r.new == b"GOOD-1"));
    assert!(c
        .renames
        .iter()
        .any(|r| r.kind == b"entry" && r.old == b"e:1" && r.new == b"e-1-2"));
    assert!(c
        .renames
        .iter()
        .any(|r| r.kind == b"lane" && r.old == b"lane:bad" && r.new == b"lane-bad"));
    assert!(c
        .renames
        .iter()
        .any(|r| r.kind == b"lane/lane-bad/journal" && r.old == b"s:1" && r.new == b"s-1-2"));

    let mut children = BTreeMap::new();
    let mut journals = BTreeMap::new();
    journals.insert(
        b"old-lane".to_vec(),
        BTreeMap::from([(b"old-e".to_vec(), b"new-e".to_vec())]),
    );
    children.insert(
        b"u1".to_vec(),
        ChildRenames {
            scopes: BTreeMap::from([(b"old".to_vec(), b"new".to_vec())]),
            findings: BTreeMap::from([(b"OLD".to_vec(), b"NEW".to_vec())]),
            entries: BTreeMap::from([(b"e1".to_vec(), b"e2".to_vec())]),
            lanes: BTreeMap::from([(b"old-lane".to_vec(), b"lane-new".to_vec())]),
            journals,
        },
    );
    let map = RenameMap {
        unit_names: BTreeMap::from([(b"u1".to_vec(), b"u-one".to_vec())]),
        unit_children: children,
    };
    assert_eq!(
        normalize_old_address(b"unit#u1/task/old", &map),
        b"unit#u-one/scope/new"
    );
    assert_eq!(
        normalize_old_address(b"unit#u1/finding/OLD", &map),
        b"unit#u-one/finding/NEW"
    );
    assert_eq!(
        normalize_old_address(b"unit#u1/entry/e1", &map),
        b"unit#u-one/entry/e2"
    );
    assert_eq!(
        normalize_old_address(b"unit#u1/lane/old-lane/journal/old-e", &map),
        b"unit#u-one/lane/lane-new/journal/new-e"
    );
    assert_eq!(
        normalize_old_address(b"unit#u1/lane/old-lane/report/VERDICT", &map),
        b"unit#u-one/lane/lane-new/report/VERDICT"
    );
    assert_eq!(normalize_old_address(b"unit#u1", &map), b"unit#u-one");
    assert_eq!(
        normalize_old_address(b"store#containers/detail", &map),
        b"store#_decl/detail"
    );
    assert_eq!(normalize_old_address(b"file#a.ts", &map), b"file#a.ts");
}

#[test]
fn old_fields_land_as_original_text_and_only_period_markers_drop() {
    let old = OldUnit {
        state: b"status: ACTIVE\ncurrent_anchor: A1\nobjective: \"o\"\nrepos: []\nlooked: \"x\"\ngate: \"g1\"\nword: \"w\"\nrhythm: \"r\"\nfoo: \"bar\"\nstray line\n".to_vec(),
        backlog: b"@task t1\n  STATUS: TODO\n  OBJECTIVE: \"a\"\n  RHYTHM: work 1 GATHER\n".to_vec(),
        knowledge: Vec::new(),
        journal: b"@anchor A1\n\n@entry 2026-12-19-a\n  WHAT: \"x\"\n  LOOKED: \"y\"\n  GATE: \"g1\"\n  WORD: \"w\"\n".to_vec(),
        lanes: vec![OldLane {
            name: b"l1".to_vec(),
            recipe: Some(b"@recipe l1\n  BRANCH: main\n  RHYTHM: work 1 GATHER\n\nGOAL ::\n  g\n\nUNKNOWN THING ::\n  x\n".to_vec()),
            report: None,
            journal: Some(b"@anchor A1\n\n@entry 2026-12-19-e1\n  WHAT: \"x\"\n  RHYTHM: work 2 GATHER\n  KNOWLEDGE: true\n  CLOSES: 2026-12-19-e2 (done: ok)\n\n@entry 2026-12-19-e2\n  WHAT: \"y\"\n".to_vec()),
        }],
    };
    let c = convert_unit(b"u1", &old, &TakenNames::default(), &BTreeMap::new()).expect("convert");
    assert_eq!(c.dropped.unit_current_anchors, 1);
    assert_eq!(c.dropped.period_markers_unit_journal, 1);
    assert_eq!(c.dropped.period_markers_lane_journal, 1);
    assert_eq!(c.dropped.total(), 3);

    let unit = parse(record(&c.records, b"u1"));
    let unit_original = text(&unit, b"original");
    for line in [
        "looked: \"x\"",
        "gate: \"g1\"",
        "word: \"w\"",
        "rhythm: \"r\"",
        "foo: \"bar\"",
        "stray line",
    ] {
        assert!(
            unit_original.contains(line),
            "unit original missing {line}: {unit_original}"
        );
    }
    assert!(!unit_original.contains("current_anchor"));

    let scope = parse(record(&c.records, b"u1/scope/t1"));
    assert_eq!(text(&scope, b"original"), "RHYTHM: work 1 GATHER");

    let entry = parse(record(&c.records, b"u1/entry/2026-12-19-a"));
    let entry_original = text(&entry, b"original");
    assert!(entry_original.contains("LOOKED: \"y\""), "{entry_original}");
    assert!(entry_original.contains("GATE: \"g1\""), "{entry_original}");
    assert!(entry_original.contains("WORD: \"w\""), "{entry_original}");

    let lane = parse(record(&c.records, b"u1/lane/l1"));
    let lane_original = text(&lane, b"original");
    assert!(
        lane_original.contains("RHYTHM: work 1 GATHER"),
        "{lane_original}"
    );
    assert!(
        lane_original.contains("UNKNOWN THING ::"),
        "{lane_original}"
    );
    assert!(lane_original.contains("x"), "{lane_original}");

    let le1 = parse(record(&c.records, b"u1/lane/l1/journal/2026-12-19-e1"));
    let le1_original = text(&le1, b"original");
    assert!(
        le1_original.contains("RHYTHM: work 2 GATHER"),
        "{le1_original}"
    );
    assert!(le1_original.contains("KNOWLEDGE: true"), "{le1_original}");
    assert!(
        le1_original.contains("CLOSES: 2026-12-19-e2 (done: ok)"),
        "{le1_original}"
    );

    // unit 6 + scope 1 + entry 3 + lane 4 + lane journal 3 = 17 lines in 5 records
    assert_eq!(c.counts.original.pieces, 17);
    assert_eq!(c.counts.original.records, 5);
    assert_eq!(c.counts.original.by_kind.get(b"unit".as_slice()), Some(&6));
    assert_eq!(c.counts.original.by_kind.get(b"scope".as_slice()), Some(&1));
    assert_eq!(c.counts.original.by_kind.get(b"entry".as_slice()), Some(&3));
    assert_eq!(c.counts.original.by_kind.get(b"lane".as_slice()), Some(&4));
    assert_eq!(
        c.counts.original.by_kind.get(b"journal".as_slice()),
        Some(&3)
    );
    let tally = c
        .counts
        .original
        .by_unit
        .get(b"u1".as_slice())
        .expect("unit tally");
    assert_eq!(tally.pieces, 17);
    assert_eq!(tally.records, 5);
}

#[test]
fn workspace_conversion_counts_and_order_are_deterministic() {
    let old = sample_unit();
    let mut taken = TakenNames::default();
    taken.units.push(b"taken".to_vec());
    let input = WorkspaceInput {
        now: NOW.to_vec(),
        units: vec![(b"u1".to_vec(), old), (b"u2".to_vec(), OldUnit::default())],
        store_declarations: vec![OldArtifact {
            key: b"containers/detail".to_vec(),
            bytes:
                b"description: \"d\"\nminting: \"given\"\nfields: \"objective: required line\"\n"
                    .to_vec(),
        }],
        store_records: vec![OldArtifact {
            key: b"detail/d1".to_vec(),
            bytes: b"objective: \"one\"\n".to_vec(),
        }],
        ideas: vec![OldArtifact {
            key: b"i1".to_vec(),
            bytes: b"what ::\n  x\n".to_vec(),
        }],
        ideas_present: true,
        rhythms: vec![OldRhythmFile {
            path: b"rhythms/work.md".to_vec(),
            text: b"@rhythm work\n  use when: x\n  activation: propose\n  1. A: done\n".to_vec(),
            owner: RhythmOwner::Workspace,
        }],
        taken,
    };
    let a = convert_workspace(&input).expect("workspace convert");
    let b = convert_workspace(&input).expect("workspace convert again");
    assert_eq!(a, b);
    assert_eq!(a.counts.records, a.records.len() as u64);
    assert_eq!(a.counts.units, 2);
    assert_eq!(a.counts.unit_declarations, 8);
    assert_eq!(a.counts.store_declarations, 1);
    assert_eq!(a.counts.details, 1);
    assert_eq!(a.counts.ideas, 1);
    assert_eq!(a.counts.rhythm_files_total, 1);
    assert_eq!(a.counts.rhythm_files_converted, 1);
    assert_eq!(a.counts.rhythm_declarations, 1);
    assert_eq!(a.counts.idea_declarations, 1);
    assert_eq!(a.counts.entries, 4);
    assert_eq!(a.counts.lanes, 1);
    assert_eq!(a.counts.period_markers(), 2);
    assert_eq!(a.counts.entries_live_and_closed(), (4, 2));
    assert!(a.records.iter().all(|r| !r.key.starts_with(b"_trace")));
    // declarations first in each namespace
    assert_eq!(
        a.records.first().map(|r| r.key.as_slice()),
        Some(b"_decl/unit".as_slice())
    );
    let store_first = a
        .records
        .iter()
        .find(|r| r.namespace == STORE_NS)
        .map(|r| r.key.as_slice());
    assert_eq!(store_first, Some(b"_decl/detail".as_slice()));
    let ideas_first = a
        .records
        .iter()
        .find(|r| r.namespace == IDEAS_NS)
        .map(|r| r.key.as_slice());
    assert_eq!(ideas_first, Some(b"_decl/idea".as_slice()));
    let rhythm_first = a
        .records
        .iter()
        .find(|r| r.namespace == RHYTHM_NS)
        .map(|r| r.key.as_slice());
    assert_eq!(rhythm_first, Some(b"_decl/rhythm".as_slice()));
    // data records are sorted by key within each unit conversion
    let u1_keys: Vec<&[u8]> = a
        .records
        .iter()
        .filter(|r| r.namespace == UNIT_NS && (r.key == b"u1" || r.key.starts_with(b"u1/")))
        .map(|r| r.key.as_slice())
        .collect();
    let mut sorted = u1_keys.clone();
    sorted.sort();
    assert_eq!(u1_keys, sorted);
}

#[test]
fn legacy_recipe_shapes_map_goal_refs_writes_facts_tasks_and_report() {
    let context_recipe = "@context: \"docs for unit active-recency, lane last-event-docs: sync\"\n\nMISSION\n  GOAL: \"Land every guide statement and the CHANGELOG section.\"\n  TASKS:\n    1. guides: update README and docs\n       exit: \"every statement matches\"\n    2. corpus: verify the claimant\n\nGROUND_AND_REFS\n  SOURCE_OF_TRUTH: unit#active-recency/task/last-event-docs\n  BRANCH: main\n  UNIT: active-recency\n  LANE: last-event-docs\n  REFS: [unit#active-recency/task/last-event-docs, file#./README.md]\n  FACTS ::\n    the implementation is complete\n    the counts are 74 posix and 68 other\n  WRITE_SCOPE: [./README.md, docs/the-record.md]\n  drift: stop + report\n\nOUTPUTS\n  JOURNAL: ctx lane record active-recency last-event-docs\n  REPORT: ctx lane report active-recency last-event-docs\n  RETURN: summary only\n";
    let grammar_recipe = "# recipe grammar: plan-ground\n\n@context: \"ground lane\"\n\nMISSION\n  GOAL: \"A per-task correction list\"\n  TASKS:\n    1. convention-check: verify compliance\n    2. corrections: consolidate the list\n\nGROUND_AND_REFS\n  REFS: [\n    AGENTS.md#@rhythms,\n    unit#automated-test-learning/entry/2026-09-12-shape-settled\n  ]\n  FACTS ::\n    the target workspace is read-only\n  WRITE_SCOPE: [.contexture/sessions/automated-test-learning/lanes/plan-ground/]\n\nOUTPUTS\n  REPORT: report.md\n";
    let brief_recipe = "# recipe: docs-ground-rhythms\n\nBRIEF ::\n  Ground the docs page before it is written.\n\nSCOPE ::\n  The process layer: the rhythm grammar.\n\nTASKS ::\n  1. Sweep each source for material in scope\n  2. Assemble the candidate page outline\n\nSOURCES ::\n  README.md\n\nOUTPUTS ::\n  journal.md: load receipt first\n";
    let lane_recipe = "# lane recipe: verify-restructure\n\nbranch/worktree: main; READ-ONLY\n\n## FACTS\n\n- FACTS: the spec under test: unit#hook-system/task/restructure-modules\n- FACTS: the model: engine assembles; modules declare\n\n## QUESTIONS\n\n- G1 coverage: enumerate every file\n";
    let old = OldUnit {
        state: OLD_STATE_FOR_TEST.as_bytes().to_vec(),
        lanes: vec![
            OldLane {
                name: b"l1".to_vec(),
                recipe: Some(context_recipe.as_bytes().to_vec()),
                report: None,
                journal: None,
            },
            OldLane {
                name: b"l2".to_vec(),
                recipe: Some(grammar_recipe.as_bytes().to_vec()),
                report: None,
                journal: None,
            },
            OldLane {
                name: b"l3".to_vec(),
                recipe: Some(brief_recipe.as_bytes().to_vec()),
                report: None,
                journal: None,
            },
            OldLane {
                name: b"l4".to_vec(),
                recipe: Some(lane_recipe.as_bytes().to_vec()),
                report: None,
                journal: None,
            },
            OldLane {
                name: b"l5".to_vec(),
                recipe: Some(
                    b"# lane recipe: unknown shape\narbitrary prose line\nanother line\n".to_vec(),
                ),
                report: None,
                journal: None,
            },
        ],
        ..OldUnit::default()
    };
    let c = convert_unit(b"u1", &old, &TakenNames::default(), &BTreeMap::new()).expect("convert");
    let brief_of = |lane: &[u8]| -> String {
        let key = format!("u1/lane/{}", String::from_utf8_lossy(lane));
        let rec = parse(record(&c.records, key.as_bytes()));
        String::from_utf8_lossy(&rec.field(b"brief").expect("brief").body).to_string()
    };
    let l1 = brief_of(b"l1");
    assert!(
        l1.contains("goal: Land every guide statement and the CHANGELOG section."),
        "{l1}"
    );
    assert!(l1.contains("branch: main"), "{l1}");
    assert!(
        l1.contains("task: guides: update README and docs exit: \"every statement matches\""),
        "{l1}"
    );
    assert!(l1.contains("task: corpus: verify the claimant"), "{l1}");
    assert!(
        l1.contains("ref: unit#active-recency/task/last-event-docs"),
        "{l1}"
    );
    assert!(l1.contains("ref: file#./README.md"), "{l1}");
    assert!(l1.contains("fact: the implementation is complete"), "{l1}");
    assert!(
        l1.contains("writes: ./README.md, docs/the-record.md"),
        "{l1}"
    );
    assert!(
        l1.contains("report: ctx lane report active-recency last-event-docs"),
        "{l1}"
    );
    let l2 = brief_of(b"l2");
    assert!(l2.contains("goal: A per-task correction list"), "{l2}");
    assert!(
        l2.contains("task: convention-check: verify compliance"),
        "{l2}"
    );
    assert!(l2.contains("ref: AGENTS.md#@rhythms"), "{l2}");
    assert!(
        l2.contains("ref: unit#automated-test-learning/entry/2026-09-12-shape-settled"),
        "{l2}"
    );
    assert!(
        l2.contains("fact: the target workspace is read-only"),
        "{l2}"
    );
    assert!(
        l2.contains("writes: .contexture/sessions/automated-test-learning/lanes/plan-ground/"),
        "{l2}"
    );
    let l3 = brief_of(b"l3");
    assert!(
        l3.contains("goal: Ground the docs page before it is written."),
        "{l3}"
    );
    assert!(
        l3.contains("scope: The process layer: the rhythm grammar."),
        "{l3}"
    );
    assert!(
        l3.contains("task: Sweep each source for material in scope"),
        "{l3}"
    );
    let l4 = brief_of(b"l4");
    assert!(
        l4.contains("fact: the spec under test: unit#hook-system/task/restructure-modules"),
        "{l4}"
    );
    assert!(
        l4.contains("goal: # lane recipe: verify-restructure"),
        "{l4}"
    );
    let l5 = brief_of(b"l5");
    assert!(
        l5.contains("goal: # lane recipe: unknown shape arbitrary prose line another line"),
        "{l5}"
    );
    for lane in [&l1, &l2, &l3, &l4, &l5] {
        assert!(
            !lane.contains("goal: \\n") && !lane.starts_with("goal: \\n"),
            "empty goal: {lane}"
        );
    }
}

const OLD_STATE_FOR_TEST: &str =
    "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"o\"\nrepos: []\n";

#[test]
fn old_reports_outside_sections_keep_whole_text() {
    let orientation = "@orientation\n  STATUS: COMPLETE\n  VERDICT: EXECUTE-READY\n\n@claim coverage\n  VERDICT: \"every surface maps\"\n  DETAILS ::\n    1 PASS first line\n";
    let markdown = "# review-arc report: independent review\n\n## VERDICT\nAll good\n\n- item one\n- item two\n";
    let preamble =
        "  UNIT: drawer-layout. LANE: exec-units-root.\n\nVERDICT :: done\n  the verdict body\n";
    let section = "@report lane-one\nVERDICT :: done, aim met\nFINDINGS ::\n  one finding\n";
    let old = OldUnit {
        state: OLD_STATE_FOR_TEST.as_bytes().to_vec(),
        lanes: vec![
            OldLane {
                name: b"a".to_vec(),
                recipe: Some(b"@recipe a\n  BRANCH: main\n\nGOAL ::\n  g\n".to_vec()),
                report: Some(orientation.as_bytes().to_vec()),
                journal: None,
            },
            OldLane {
                name: b"b".to_vec(),
                recipe: Some(b"@recipe b\n  BRANCH: main\n\nGOAL ::\n  g\n".to_vec()),
                report: Some(markdown.as_bytes().to_vec()),
                journal: None,
            },
            OldLane {
                name: b"c".to_vec(),
                recipe: Some(b"@recipe c\n  BRANCH: main\n\nGOAL ::\n  g\n".to_vec()),
                report: Some(preamble.as_bytes().to_vec()),
                journal: None,
            },
            OldLane {
                name: b"d".to_vec(),
                recipe: Some(b"@recipe d\n  BRANCH: main\n\nGOAL ::\n  g\n".to_vec()),
                report: Some(section.as_bytes().to_vec()),
                journal: None,
            },
        ],
        ..OldUnit::default()
    };
    let c = convert_unit(b"u1", &old, &TakenNames::default(), &BTreeMap::new()).expect("convert");
    let report_of = |lane: &[u8]| -> String {
        let key = format!("u1/lane/{}", String::from_utf8_lossy(lane));
        let rec = parse(record(&c.records, key.as_bytes()));
        String::from_utf8_lossy(&rec.field(b"report").expect("report").body).to_string()
    };
    let a = report_of(b"a");
    assert!(a.contains("REPORT ::"), "{a}");
    assert!(a.contains("@orientation"), "{a}");
    assert!(a.contains("STATUS: COMPLETE"), "{a}");
    assert!(a.contains("every surface maps"), "{a}");
    let b = report_of(b"b");
    assert!(b.contains("# review-arc report: independent review"), "{b}");
    assert!(b.contains("## VERDICT"), "{b}");
    assert!(b.contains("- item two"), "{b}");
    let cp = report_of(b"c");
    assert!(cp.contains("REPORT ::"), "{cp}");
    assert!(
        cp.contains("UNIT: drawer-layout. LANE: exec-units-root."),
        "{cp}"
    );
    assert!(cp.contains("VERDICT ::"), "{cp}");
    assert!(cp.contains("the verdict body"), "{cp}");
    let d = report_of(b"d");
    assert_eq!(d, "VERDICT ::\n  done, aim met\nFINDINGS ::\n  one finding");
}

#[test]
fn stored_pointers_stay_as_written_in_briefs_store_details_and_ideas() {
    let old = OldUnit {
        state: OLD_STATE_FOR_TEST.as_bytes().to_vec(),
        backlog: b"@task open:task\n  STATUS: TODO\n  OBJECTIVE: \"a\"\n  REFS: [unit#u1/lane/old-lane/recipe, unit#u1/lane/old-lane/recipe/GOAL]\n".to_vec(),
        lanes: vec![OldLane {
            name: b"old-lane".to_vec(),
            recipe: Some(b"@recipe old-lane\n  BRANCH: main\n  TASKS: unit#u1/task/open:task (this lane maps it), unit#u1/task/open:task\n  REFS: [unit#u1/task/open:task, unit#u1/lane/old-lane/recipe, unit#u1/lane/old-lane/recipe/FACTS]\n\nGOAL ::\n  g\n".to_vec()),
            report: None,
            journal: None,
        }],
        ..OldUnit::default()
    };
    let decls = vec![OldArtifact {
        key: b"containers/detail".to_vec(),
        bytes: b"description: \"a detail record\"\nminting: \"given\"\nfields: \"of: required line\"\nfields: \"ref: required line\"\n".to_vec(),
    }];
    let records = vec![OldArtifact {
        key: b"detail/d1".to_vec(),
        bytes: b"of: \"unit#u1/task/open:task\"\nref: \"unit#u1/lane/old-lane/recipe\"\nref: \"file#./README.md\"\n".to_vec(),
    }];
    let input = WorkspaceInput {
        now: NOW.to_vec(),
        units: vec![(b"u1".to_vec(), old)],
        store_declarations: decls,
        store_records: records,
        ideas: vec![OldArtifact {
            key: b"i1".to_vec(),
            bytes: b"what ::\n  idea\nref: \"unit#u1/task/open:task\"\nref: \"unit#u1/lane/old-lane/recipe\"\n".to_vec(),
        }],
        ideas_present: true,
        rhythms: Vec::new(),
        taken: TakenNames::default(),
    };
    let migrated = convert_workspace(&input).expect("workspace convert");
    let find = |ns: &[u8], key: &[u8]| -> &[u8] {
        migrated
            .records
            .iter()
            .find(|r| r.namespace == ns && r.key == key)
            .map(|r| r.bytes.as_slice())
            .expect("migrated record")
    };
    let detail = parse(find(STORE_NS, b"detail/d1"));
    assert_eq!(detail.value(b"of"), b"unit#u1/task/open:task");
    assert_eq!(
        detail.values(b"ref"),
        vec![
            b"unit#u1/lane/old-lane/recipe".to_vec(),
            b"file#./README.md".to_vec()
        ]
    );
    let idea = parse(find(IDEAS_NS, b"i1"));
    assert_eq!(
        idea.values(b"ref"),
        vec![
            b"unit#u1/task/open:task".to_vec(),
            b"unit#u1/lane/old-lane/recipe".to_vec()
        ]
    );
    let scope = parse(find(UNIT_NS, b"u1/scope/open-task"));
    assert_eq!(
        scope.values(b"ref"),
        vec![
            b"unit#u1/lane/old-lane/recipe".to_vec(),
            b"unit#u1/lane/old-lane/recipe/GOAL".to_vec()
        ]
    );
    let lane = parse(find(UNIT_NS, b"u1/lane/old-lane"));
    let brief = String::from_utf8_lossy(&lane.field(b"brief").expect("brief").body).to_string();
    assert!(
        brief.contains("ref: unit#u1/lane/old-lane/recipe"),
        "{brief}"
    );
    assert!(
        brief.contains("task: unit#u1/task/open:task (this lane maps it)"),
        "{brief}"
    );
    assert!(brief.contains("task: unit#u1/task/open:task\n"), "{brief}");
    // The conversion-made scope part_of is the one new-form address.
    let part_of = String::from_utf8_lossy(&scope.value(b"part_of")).to_string();
    assert_eq!(part_of, "unit#u1");
    // The rename map still resolves old addresses at the read, unchanged.
    let mut empty_map = RenameMap::default();
    assert_eq!(
        normalize_old_address(b"unit#u1/lane/old-lane/recipe", &empty_map),
        b"unit#u1/lane/old-lane/brief"
    );
    assert_eq!(
        normalize_old_address(b"unit#u1/lane/old-lane/recipe/GOAL", &empty_map),
        b"unit#u1/lane/old-lane/brief"
    );
    assert_eq!(
        normalize_old_address(b"unit#u1/task/t1", &empty_map),
        b"unit#u1/scope/t1"
    );
    empty_map
        .unit_names
        .insert(b"u1".to_vec(), b"u-one".to_vec());
    assert_eq!(
        normalize_old_address(b"unit#u1/lane/old-lane/recipe", &empty_map),
        b"unit#u-one/lane/old-lane/brief"
    );
    assert_eq!(
        normalize_old_address(b"unit#u1/lane/old-lane/recipe/FACTS", &empty_map),
        b"unit#u-one/lane/old-lane/brief"
    );
}

#[test]
fn absent_ideas_module_emits_no_idea_declaration_and_next_action_counts_dropped() {
    let old = OldUnit {
        state: b"status: ACTIVE\ncurrent_anchor: A1\nobjective: \"o\"\nrepos: []\nnext_action: \"plan the work\"\n".to_vec(),
        ..OldUnit::default()
    };
    let input = WorkspaceInput {
        now: NOW.to_vec(),
        units: vec![(b"u1".to_vec(), old)],
        store_declarations: Vec::new(),
        store_records: Vec::new(),
        ideas: Vec::new(),
        ideas_present: false,
        rhythms: Vec::new(),
        taken: TakenNames::default(),
    };
    let migrated = convert_workspace(&input).expect("workspace convert");
    assert_eq!(migrated.counts.idea_declarations, 0);
    assert_eq!(migrated.counts.ideas, 0);
    assert!(migrated.records.iter().all(|r| r.namespace != IDEAS_NS));
    let unit = parse(
        migrated
            .records
            .iter()
            .find(|r| r.namespace == UNIT_NS && r.key == b"u1")
            .map(|r| r.bytes.as_slice())
            .expect("unit record"),
    );
    assert_eq!(text(&unit, b"original"), "next_action: \"plan the work\"");
    assert_eq!(migrated.dropped.total(), 1);
}

#[test]
fn retired_id_lands_as_fixed_removal_record_and_refuses_create() {
    let decls = vec![OldArtifact {
        key: b"containers/detail".to_vec(),
        bytes: b"description: \"d\"\nminting: \"given\"\nfields: \"note: optional line\"\nretired: \"old\"\nstate: \"dropped\"\n".to_vec(),
    }];
    let c = convert_store(&decls, &[], NOW, &RenameMap::default()).expect("store convert");
    assert_eq!(c.counts.original.store_declaration_lines, 1);
    assert_eq!(c.counts.original.store_retired_ids, 1);
    let decl_bytes = record(&c.records, b"_decl/detail");
    let parsed = DeclarationRecord::parse_at(b"store", b"_decl/detail", decl_bytes).expect("decl");
    assert_eq!(parsed.state.as_deref(), Some(&b"dropped"[..]));
    let typed = parsed.decl().expect("typed declaration");
    let removal = record(&c.records, b"_trace/detail/old/removed");
    assert_eq!(
        removal_read_key(b"detail/old"),
        b"_trace/detail/old/removed"
    );
    let actions: Vec<store_text::Action> = Vec::new();
    let write = RecordWrite {
        module: b"store",
        record_name: b"detail/old",
        decl: &typed,
        ref_fields: &[],
        old: None,
        removal: Some(removal),
        proposal: Proposal::Fields {
            actions: &actions,
            refs: Vec::new(),
        },
        how: None,
        why: None,
        part: None,
        caller: None,
        unit: None,
        scope: None,
        now: NOW,
        today: b"2026-12-25",
        condition: VersionCondition::Absent,
    };
    match plan_record(&Data::new(), &write) {
        Outcome::Refused(r) => assert_eq!(r.code, ERR_ENTITY_EXISTS),
        other => panic!("expected a retired-id refusal, got {other:?}"),
    }
}

#[test]
fn old_journal_preambles_duplicate_report_sections_and_odd_items_keep_original_text() {
    let old = OldUnit {
        state: OLD_STATE_FOR_TEST.as_bytes().to_vec(),
        backlog:
            b"# backlog notes\nnot a task line\n\n@task t1\n  STATUS: TODO\n  OBJECTIVE: \"a\"\n"
                .to_vec(),
        knowledge: b"@finding F\n  SUMMARY ::\n    s\n\n@stray item\n  kept line\n".to_vec(),
        journal: b"# journal header\nnote before entries\n\n@entry 2026-12-19-a\n  WHAT: \"x\"\n"
            .to_vec(),
        lanes: vec![OldLane {
            name: b"l1".to_vec(),
            recipe: Some(b"@recipe l1\n  BRANCH: main\n\nGOAL ::\n  g\n".to_vec()),
            report: Some(b"VERDICT :: first\n  old body\nVERDICT :: second\n  new body\n".to_vec()),
            journal: Some(b"# lane journal markdown\n- receipt line\n".to_vec()),
        }],
    };
    let c = convert_unit(b"u1", &old, &TakenNames::default(), &BTreeMap::new()).expect("convert");
    let unit = parse(record(&c.records, b"u1"));
    let uo = text(&unit, b"original");
    for needle in [
        "# journal header",
        "note before entries",
        "not a task line",
        "@stray item",
        "kept line",
    ] {
        assert!(uo.contains(needle), "unit original missing {needle}: {uo}");
    }
    let lane = parse(record(&c.records, b"u1/lane/l1"));
    let lo = text(&lane, b"original");
    for needle in [
        "VERDICT ::",
        "first",
        "old body",
        "# lane journal markdown",
        "- receipt line",
    ] {
        assert!(lo.contains(needle), "lane original missing {needle}: {lo}");
    }
    let report = text(&lane, b"report");
    assert!(report.contains("new body"), "{report}");
    // the lane journal preamble is non-item text on the lane record, never a journal record
    assert!(c
        .records
        .iter()
        .all(|(k, _)| !k.starts_with(b"u1/lane/l1/journal/")));
    let le1 = parse(record(&c.records, b"u1/entry/2026-12-19-a"));
    assert_eq!(text(&le1, b"what"), "x");
}

#[test]
fn anchor_following_blocks_land_as_lane_journal_records_and_anchor_text_lands_on_its_record() {
    let old = OldUnit {
        state: OLD_STATE_FOR_TEST.as_bytes().to_vec(),
        journal: "@anchor A1 (\"continues A0\", attention: fresh unit; objective: keep it)\n@anchor A2 2026-12-26\n\ntrailing unit line under the anchor\n\n@entry 2026-12-26-a\n  WHAT: \"entry a\"\n  THREAD: none\n".as_bytes().to_vec(),
        lanes: vec![
            OldLane {
                name: b"l1".to_vec(),
                recipe: Some(b"@recipe l1\n\nGOAL ::\n  g\n".to_vec()),
                report: None,
                journal: Some(b"@anchor A1 2026-12-26\n\n@entry 2026-12-26-le1\n  WHAT: \"lane entry\"\n  THREAD: none\n\n@anchor A2 2026-12-27\norphan block line one\norphan block line two\n  indented block line\n".to_vec()),
            },
            OldLane {
                name: b"l2".to_vec(),
                recipe: Some(b"@recipe l2\n\nGOAL ::\n  g\n".to_vec()),
                report: None,
                journal: Some(b"@anchor A1 (\"continues A0\", attention: lane boot receipt)\n\n@entry 2026-12-26-le2\n  WHAT: \"lane two entry\"\n  THREAD: none\n".to_vec()),
            },
        ],
        ..OldUnit::default()
    };
    let c = convert_unit(b"u1", &old, &TakenNames::default(), &BTreeMap::new()).expect("convert");

    // Bare marker lines drop; anchor lines carrying text land as original text on their record.
    assert_eq!(c.counts.anchor_text_unit, 1);
    assert_eq!(c.counts.period_markers_unit_journal, 1);
    assert_eq!(c.dropped.period_markers_unit_journal, 1);
    assert_eq!(c.counts.anchor_text_lane, 1);
    assert_eq!(c.counts.lane_anchors, 2);
    assert_eq!(c.dropped.period_markers_lane_journal, 2);
    assert_eq!(c.counts.anchor_blocks_lane, 1);

    let unit = parse(record(&c.records, b"u1"));
    let uo = text(&unit, b"original");
    assert!(
        uo.contains("@anchor A1 (\"continues A0\", attention: fresh unit; objective: keep it)"),
        "{uo}"
    );
    assert!(uo.contains("trailing unit line under the anchor"), "{uo}");
    assert!(!uo.contains("@anchor A2"), "{uo}");

    let lane1 = parse(record(&c.records, b"u1/lane/l1"));
    let l1o = text(&lane1, b"original");
    assert!(l1o.contains("GOAL ::"), "{l1o}");
    assert!(!l1o.contains("@anchor A1"), "{l1o}");

    let lane2 = parse(record(&c.records, b"u1/lane/l2"));
    let l2o = text(&lane2, b"original");
    assert!(
        l2o.contains("@anchor A1 (\"continues A0\", attention: lane boot receipt)"),
        "{l2o}"
    );

    let block_text = b"orphan block line one\norphan block line two\n  indented block line";
    let hex = ctx_core::sha256::hex(block_text);
    let mut slug = b"opaque-".to_vec();
    slug.extend_from_slice(&hex[..12]);
    let mut key = b"u1/lane/l1/journal/".to_vec();
    key.extend_from_slice(&slug);
    let block = parse(record(&c.records, &key));
    assert_eq!(text(&block, b"what"), "orphan block line one");
    let bo = text(&block, b"original");
    assert!(bo.contains("orphan block line one"), "{bo}");
    assert!(bo.contains("orphan block line two"), "{bo}");
    assert!(bo.contains("  indented block line"), "{bo}");
    assert!(
        block.field(b"date").is_none(),
        "an opaque block record carries no date nobody knew"
    );
    assert_no_times(record(&c.records, &key));
    assert!(c.renames.iter().any(|r| r.new == slug
        && r.old == b"orphan block line one"
        && r.kind == b"lane/l1/journal"));
}

#[test]
fn recipe_headers_hash_lines_and_unit_lane_values_land_in_lane_original() {
    let old = OldUnit {
        state: OLD_STATE_FOR_TEST.as_bytes().to_vec(),
        lanes: vec![
            OldLane {
                name: b"lane-one".to_vec(),
                recipe: Some(b"# recipe grammar: lane-one\n# recipe\n@recipe lane-one\n  UNIT: storage (ACTIVE, A24)\n  LANE: lane-one (carried note)\n  BRANCH: main\n\nGOAL ::\n  the goal line\n\nREPORT (ctx lane report u l, the body on stdin; self-sufficient: the dispatcher reads only the report) ::\n  VERDICT :: done\n\nBOUNDARY (hard rules) ::\n  1. rule one\n".to_vec()),
                report: None,
                journal: None,
            },
            OldLane {
                name: b"lane-two".to_vec(),
                recipe: Some(b"MISSION\n  GOAL: \"a legacy goal\"\n  BOUNDARY: hard rules line\n  REPORT: ctx lane report u l\n  UNIT: u1 extra\n  LANE: lane-two extra\n".to_vec()),
                report: None,
                journal: None,
            },
        ],
        ..OldUnit::default()
    };
    let c = convert_unit(b"u1", &old, &TakenNames::default(), &BTreeMap::new()).expect("convert");

    let lane1 = parse(record(&c.records, b"u1/lane/lane-one"));
    let lo = text(&lane1, b"original");
    for line in [
        "# recipe grammar: lane-one",
        "# recipe",
        "UNIT: storage (ACTIVE, A24)",
        "LANE: lane-one (carried note)",
        "GOAL ::",
        "REPORT (ctx lane report u l, the body on stdin; self-sufficient: the dispatcher reads only the report) ::",
        "BOUNDARY (hard rules) ::",
    ] {
        assert!(lo.contains(line), "lane original missing {line}: {lo}");
    }
    let brief = text(&lane1, b"brief");
    assert!(brief.contains("branch: main"), "{brief}");
    assert!(brief.contains("goal: the goal line"), "{brief}");
    assert!(brief.contains("boundary: 1. rule one"), "{brief}");
    assert!(brief.contains("report: VERDICT :: done"), "{brief}");

    let lane2 = parse(record(&c.records, b"u1/lane/lane-two"));
    let lo2 = text(&lane2, b"original");
    for line in [
        "MISSION",
        "GOAL: \"a legacy goal\"",
        "BOUNDARY: hard rules line",
        "REPORT: ctx lane report u l",
        "UNIT: u1 extra",
        "LANE: lane-two extra",
    ] {
        assert!(
            lo2.contains(line),
            "lane two original missing {line}: {lo2}"
        );
    }
    let brief2 = text(&lane2, b"brief");
    assert!(brief2.contains("goal: a legacy goal"), "{brief2}");
    assert!(brief2.contains("boundary: hard rules line"), "{brief2}");
    assert!(brief2.contains("report: ctx lane report u l"), "{brief2}");
}

#[test]
fn unknown_status_words_are_kept_as_original_text_and_warned() {
    let old = OldUnit {
        state: b"status: PAUSED\ncurrent_anchor: A1\nobjective: \"o\"\nrepos: []\n".to_vec(),
        backlog: b"@task t-wait\n  STATUS: BLOCKED\n  OBJECTIVE: \"a\"\n\n@task t-ok\n  STATUS: TODO\n  OBJECTIVE: \"b\"\n\n@task t-done\n  STATUS: DONE\n  OBJECTIVE: \"c\"\n".to_vec(),
        journal: b"@entry 2026-12-26-receipt\n  WHAT: \"backlog/t-done: DONE (ok)\"\n  THREAD: none\n".to_vec(),
        ..OldUnit::default()
    };
    let c = convert_unit(b"u1", &old, &TakenNames::default(), &BTreeMap::new()).expect("convert");
    let unit = parse(record(&c.records, b"u1"));
    assert!(text(&unit, b"original").contains("status: PAUSED"));
    let scope = parse(record(&c.records, b"u1/scope/t-wait"));
    assert_eq!(text(&scope, b"status"), "waiting");
    assert_eq!(text(&scope, b"original"), "STATUS: BLOCKED");
    let ok = parse(record(&c.records, b"u1/scope/t-ok"));
    assert!(ok.field(b"original").is_none());
    assert!(c.warnings.iter().any(|w| w.namespace == UNIT_NS
        && w.key == b"u1"
        && w.kind
            == ctx_core::unit_records::convert::WarningKind::UnknownStatus {
                word: b"PAUSED".to_vec()
            }));
    assert!(c.warnings.iter().any(|w| w.namespace == UNIT_NS
        && w.key == b"u1/scope/t-wait"
        && w.kind
            == ctx_core::unit_records::convert::WarningKind::UnknownStatus {
                word: b"BLOCKED".to_vec()
            }));
    assert!(!c
        .warnings
        .iter()
        .any(|w| w.key == b"t-ok" || w.key == b"t-done"));
    assert_eq!(
        unit_known_status_warnings(b"CLOSED"),
        0,
        "known CLOSED status emits no warning"
    );
}

fn unit_known_status_warnings(status: &[u8]) -> usize {
    let old = OldUnit {
        state: [
            b"status: ",
            status,
            b"\ncurrent_anchor: A1\nobjective: \"o\"\nrepos: []\n",
        ]
        .concat(),
        ..OldUnit::default()
    };
    convert_unit(b"u2", &old, &TakenNames::default(), &BTreeMap::new())
        .expect("convert")
        .warnings
        .len()
}

#[test]
fn conversion_warnings_carry_kind_names_keys_and_unknown_status_words() {
    let old = OldUnit {
        state: b"status: PAUSED\ncurrent_anchor: A1\nobjective: \"o\"\nrepos: []\n".to_vec(),
        backlog: b"@task done-task\n  STATUS: DONE\n  OBJECTIVE: \"d\"\n\n@task wait-task\n  STATUS: WAITING\n  OBJECTIVE: \"w\"\n".to_vec(),
        lanes: vec![OldLane {
            name: b"l1".to_vec(),
            recipe: Some(Vec::new()),
            report: None,
            journal: None,
        }],
        ..OldUnit::default()
    };
    let input = WorkspaceInput {
        now: NOW.to_vec(),
        units: vec![(b"u1".to_vec(), old)],
        store_declarations: Vec::new(),
        store_records: Vec::new(),
        ideas: Vec::new(),
        ideas_present: false,
        rhythms: Vec::new(),
        taken: TakenNames::default(),
    };
    let m = convert_workspace(&input).expect("workspace convert");
    let texts: Vec<String> = m
        .warnings
        .iter()
        .map(|w| String::from_utf8_lossy(&w.text()).to_string())
        .collect();
    for want in [
        "unknown status unit u1: PAUSED",
        "missing receipt u1/scope/done-task",
        "unknown status u1/scope/wait-task: WAITING",
        "missing recipe unit u1/lane/l1",
    ] {
        assert!(
            texts.iter().any(|t| t == want),
            "missing {want} in {texts:?}"
        );
    }
    let kinds: Vec<String> = m
        .warnings
        .iter()
        .map(|w| String::from_utf8_lossy(w.kind_name()).to_string())
        .collect();
    assert!(kinds.contains(&"unknown status".to_string()));
    assert!(kinds.contains(&"missing receipt".to_string()));
    assert!(kinds.contains(&"missing recipe".to_string()));
}

#[test]
fn scope_warnings_name_the_owning_unit_and_scope_address_even_when_a_slug_repeats() {
    let unit = |status: &str| OldUnit {
        state: b"status: ACTIVE\ncurrent_anchor: A1\nobjective: \"o\"\nrepos: []\n".to_vec(),
        backlog: format!("@task bios-map\n  STATUS: {status}\n  OBJECTIVE: \"repeat\"\n")
            .into_bytes(),
        ..OldUnit::default()
    };
    let input = WorkspaceInput {
        now: NOW.to_vec(),
        units: vec![
            (b"alpha".to_vec(), unit("DONE")),
            (b"beta".to_vec(), unit("WAITING")),
            (b"gamma".to_vec(), unit("DONE")),
        ],
        store_declarations: Vec::new(),
        store_records: Vec::new(),
        ideas: Vec::new(),
        ideas_present: false,
        rhythms: Vec::new(),
        taken: TakenNames::default(),
    };
    let m = convert_workspace(&input).expect("workspace convert");
    let texts: Vec<String> = m
        .warnings
        .iter()
        .map(|w| String::from_utf8_lossy(&w.text()).to_string())
        .collect();
    for want in [
        "missing receipt alpha/scope/bios-map",
        "unknown status beta/scope/bios-map: WAITING",
        "missing receipt gamma/scope/bios-map",
    ] {
        assert!(
            texts.iter().any(|t| t == want),
            "missing {want} in {texts:?}"
        );
    }
}
