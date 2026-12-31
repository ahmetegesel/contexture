//! The mechanical fields every record carries, the clock reading they take, equality before the
//! mechanical fill, the stored order, and omitted unknown times, called directly with no storage,
//! file, process, or clock.

#![cfg(test)]

use ctx_core::contract::{
    AddressOutcome, Ask, Data, Expect, Fingerprint, Function, Key, Lacked, ListAnswer, Ref,
    RefusalKind, Write, ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
    ERR_INVALID_TRANSITION,
};
use ctx_core::job::Caller;
use ctx_core::record_write::declaration::DeclarationRecord;
use ctx_core::record_write::granular::{
    add_at_end, apply_form, replace_stretch, set_part, Form, GranularError,
};
use ctx_core::record_write::mechanical::{
    changed, content_equal, current_change, emit, fill_birth, fill_change, is_mechanical,
    stored_order, version_of, Change, BORN, CHANGE, CHANGED, MECHANICAL, REF, VERSION,
};
use ctx_core::record_write::plan::{
    condition_from_raw, parse_condition, plan_record, plan_record_with, plan_remove,
    removed_answer, GranularForm, Outcome, Proposal, RecordRemove, RecordState, RecordWrite,
    VersionCondition,
};
use ctx_core::record_write::trace::{
    build_removal_record, build_removal_trace, build_trace, parse_removal_record, removal_key,
    trace_key, TraceSpec,
};
use ctx_core::store_text::{
    parse, Action, ChangeFacts, Decl, Record, StoreTextKind, ERR_SCHEMA_VIOLATION,
};

const BORN_AT: &[u8] = b"2026-12-25T09:00:00.000001Z";
const CHANGED_AT: &[u8] = b"2026-12-25T09:40:03.120544Z";

fn declared() -> Vec<Vec<u8>> {
    vec![b"objective".to_vec(), b"status".to_vec()]
}

#[test]
fn birth_fills_born_changed_not_said_and_version_one_from_one_reading() {
    let mut rec = parse(b"status: \"in_hand\"\nobjective: \"Ship the door\"\n").expect("record");
    fill_birth(&mut rec, BORN_AT);
    assert_eq!(
        emit(&rec, &declared()),
        b"objective: \"Ship the door\"\nstatus: \"in_hand\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    assert_eq!(version_of(&rec), 1);
    assert_eq!(current_change(&rec), Some(Change::NotSaid));
}

#[test]
fn change_keeps_born_sets_changed_and_change_and_raises_version() {
    let old = parse(
        b"objective: \"Ship the door\"\nstatus: \"in_hand\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    )
    .expect("old");
    let new = parse(b"objective: \"Ship the door\"\nstatus: \"concluded\"\n").expect("new");
    let out = changed(&old, &new, Some(Change::Changed), CHANGED_AT).expect("a change");
    assert_eq!(
        emit(&out, &declared()),
        b"objective: \"Ship the door\"\nstatus: \"concluded\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"changed\"\n_version: \"2\"\n"
    );
    assert_eq!(version_of(&out), 2);
    assert_eq!(current_change(&out), Some(Change::Changed));

    let mut direct = parse(
        b"status: \"OPEN\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"4\"\n",
    )
    .expect("direct");
    fill_change(&mut direct, CHANGED_AT, Change::Wrong);
    assert_eq!(direct.value(BORN), BORN_AT.to_vec());
    assert_eq!(version_of(&direct), 5);
    assert_eq!(current_change(&direct), Some(Change::Wrong));
}

#[test]
fn version_of_reads_the_decimal_version_and_defaults_to_one() {
    let three = parse(b"_version: \"3\"\n").expect("record");
    assert_eq!(version_of(&three), 3);
    assert_eq!(
        version_of(&parse(b"status: \"OPEN\"\n").expect("record")),
        1
    );
    assert_eq!(
        version_of(&parse(b"_version: \"bogus\"\n").expect("record")),
        1
    );
    assert_eq!(version_of(&parse(b"_version: \"0\"\n").expect("record")), 1);
}

#[test]
fn equality_is_judged_before_the_mechanical_fill_whatever_the_explicit_how() {
    let old = parse(
        b"status: \"OPEN\"\nref: \"unit#a/note/n1\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"changed\"\n_version: \"2\"\n",
    )
    .expect("old");
    let same = parse(b"status: \"OPEN\"\nref: \"unit#a/note/n1\"\n").expect("same");
    assert!(content_equal(&old, &same, None));
    assert!(content_equal(&old, &same, Some(Change::Changed)));
    assert!(content_equal(&old, &same, Some(Change::Wrong)));
    assert!(content_equal(&old, &same, Some(Change::NotSaid)));
    let field_differs = parse(b"status: \"DONE\"\nref: \"unit#a/note/n1\"\n").expect("diff");
    assert!(!content_equal(&old, &field_differs, None));
    let ref_differs = parse(b"status: \"OPEN\"\nref: \"unit#a/note/n2\"\n").expect("diff");
    assert!(!content_equal(&old, &ref_differs, None));
    let ref_absent = parse(b"status: \"OPEN\"\n").expect("diff");
    assert!(!content_equal(&old, &ref_absent, None));

    // unchanged: the old bytes stand, the version stays, and no change result exists
    assert!(changed(&old, &same, None, CHANGED_AT).is_none());
    assert!(changed(&old, &same, Some(Change::Wrong), CHANGED_AT).is_none());
    assert_eq!(
        emit(&old, &declared()),
        b"status: \"OPEN\"\nref: \"unit#a/note/n1\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"changed\"\n_version: \"2\"\n"
    );
}

#[test]
fn unknown_migrated_times_are_omitted_from_stored_text_and_never_invented() {
    let old = parse(b"status: \"OPEN\"\n_change: \"not_said\"\n_version: \"1\"\n").expect("old");
    assert_eq!(
        emit(&old, &declared()),
        b"status: \"OPEN\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    let changed = changed(
        &old,
        &parse(b"status: \"DONE\"\n").expect("new"),
        None,
        CHANGED_AT,
    )
    .expect("a change");
    assert!(changed.field(BORN).is_none());
    assert_eq!(
        emit(&changed, &declared()),
        b"status: \"DONE\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"not_said\"\n_version: \"2\"\n"
    );
}

#[test]
fn stored_order_is_declared_then_ref_then_the_four_mechanical_fields() {
    let rec = parse(
        b"_version: \"1\"\nref: \"unit#a/note/n1\"\n_born: \"2026-12-25T09:00:00.000001Z\"\nstatus: \"OPEN\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\nobjective: \"Ship\"\n",
    )
    .expect("record");
    assert_eq!(
        stored_order(&declared()),
        vec![
            b"objective".to_vec(),
            b"status".to_vec(),
            b"ref".to_vec(),
            b"_born".to_vec(),
            b"_changed".to_vec(),
            b"_change".to_vec(),
            b"_version".to_vec(),
        ]
    );
    assert_eq!(
        emit(&rec, &declared()),
        b"objective: \"Ship\"\nstatus: \"OPEN\"\nref: \"unit#a/note/n1\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
}

#[test]
fn the_mechanical_names_are_the_four_and_nothing_else() {
    for name in MECHANICAL {
        assert!(is_mechanical(name));
    }
    assert!(!is_mechanical(b"_other"));
    assert!(!is_mechanical(b"_bornx"));
    assert!(!is_mechanical(b"born"));
    assert_eq!(MECHANICAL, [BORN, CHANGED, CHANGE, VERSION]);
    assert_eq!(REF, b"ref");
    let rec: Record = parse(b"_born: \"x\"\n").expect("record");
    assert_eq!(rec.value(BORN), b"x".to_vec());
}

#[test]
fn the_core_sha256_is_the_known_vector() {
    assert_eq!(
        ctx_core::sha256::hex(b"abc"),
        b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

// ---------------------------------------------------------------- the trace, the removal record, and the plan

const AT_OLD: &[u8] = b"2026-12-25T09:00:00.000001Z";
const AT_CHANGE: &[u8] = b"2026-12-25T09:40:03.120544Z";

const OLD_ALPHA: &[u8] = b"objective: \"Ship the door\"\nstatus: \"in_hand\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
const NEW_ALPHA: &[u8] = b"objective: \"Ship the record wire and its stored form\"\nstatus: \"in_hand\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"changed\"\n_version: \"2\"\n";
const OLD_ALPHA_FP: &[u8] = b"c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b";
const NEW_ALPHA_FP: &[u8] = b"1c8b61f03a410257ebb8747ba964f3083b03bb26fdd890a0c3d609fa6dfebe9b";
const TRACE_ALPHA: &[u8] = b"record: \"unit#alpha/scope/begin-the-work\"\nversion: \"1\"\nat: \"2026-12-25T09:40:03.120544Z\"\nchange: \"changed\"\nwhy: \"the aim named the wrong door\"\npart: \"objective\"\nunit: \"alpha\"\nscope: \"alpha/scope/begin-the-work\"\nfingerprint: \"c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b\"\nwhole ::\n  objective: \"Ship the door\"\n  status: \"in_hand\"\n  _born: \"2026-12-25T09:00:00.000001Z\"\n  _changed: \"2026-12-25T09:00:00.000001Z\"\n  _change: \"not_said\"\n  _version: \"1\"\n";

const OLD_MEMO: &[u8] = b"text ::\n  the old memo text\nsaid_by: \"human\"\n_born: \"2026-12-25T08:30:00.000000Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
const OLD_MEMO_FP: &[u8] = b"9006bca7ae1a90b7b40e3710e323a10604b45897af573cfb1baec4c02418218f";
const TRACE_MEMO: &[u8] = b"record: \"store#memo/m1\"\nversion: \"1\"\nat: \"2026-12-25T09:40:03.120544Z\"\nchange: \"not_said\"\nwhy: \"the memo was let go\"\nfingerprint: \"9006bca7ae1a90b7b40e3710e323a10604b45897af573cfb1baec4c02418218f\"\nwhole ::\n  text ::\n    the old memo text\n  said_by: \"human\"\n  _born: \"2026-12-25T08:30:00.000000Z\"\n  _changed: \"2026-12-25T09:00:00.000001Z\"\n  _change: \"not_said\"\n  _version: \"1\"\n";
const REMOVED_MEMO: &[u8] =
    b"removed: \"true\"\nwhy: \"the memo was let go\"\nat: \"2026-12-25T09:40:03.120544Z\"\n";

fn scope_decl() -> Decl {
    Decl::parse_declaration(
        &[
            "objective: required line",
            "criteria: optional line",
            "status: required line one-of waiting|in_hand|concluded|dropped",
        ],
        &[
            "begin from none to in_hand|waiting needs objective",
            "turn to from waiting to in_hand",
            "park from in_hand to waiting",
            "conclude from in_hand|waiting to concluded needs outcome",
            "drop from waiting|in_hand to dropped needs why",
            "reopen from concluded|dropped to waiting needs how, why",
        ],
        None,
    )
    .expect("scope declaration")
    .with_container(b"unit/scope")
}

fn idea_decl() -> Decl {
    Decl::parse_declaration(
        &[
            "what: required block",
            "status: optional line one-of OPEN|PICKED|DROPPED default OPEN",
            "dumped: optional line default today never",
            "picked_by: optional line",
            "reason: optional line",
        ],
        &[
            "add from none to OPEN needs what",
            "pick from OPEN to PICKED needs picked_by",
            "drop from OPEN to DROPPED needs reason",
            "reopen from PICKED|DROPPED to OPEN needs how, why",
        ],
        Some(b"never"),
    )
    .expect("idea declaration")
    .with_container(b"idea")
}

fn memo_decl() -> Decl {
    Decl::parse_declaration(
        &["text: required block", "said_by: optional line"],
        &[],
        None,
    )
    .expect("memo declaration")
    .with_container(b"memo")
}

fn free_memo_decl() -> Decl {
    Decl::parse_declaration(
        &["text: required block", "said_by: optional line"],
        &[],
        Some(b"free"),
    )
    .expect("free memo declaration")
    .with_container(b"memo")
}

fn note_decl() -> Decl {
    Decl::parse_declaration(&["text: required block"], &[], Some(b"never"))
        .expect("note declaration")
        .with_container(b"unit/note")
}

fn data_for(refs: &[(&[u8], AddressOutcome)]) -> Data {
    let mut data = Data::new();
    for (value, outcome) in refs {
        if let Ok(r) = Ref::new(value) {
            data.add(Ask::Address {
                address: r,
                answer: Ok(*outcome),
            });
        }
    }
    data
}

fn planned(o: Outcome) -> ctx_core::record_write::plan::RecordPlan {
    match o {
        Outcome::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn refused(o: Outcome) -> ctx_core::contract::Refusal {
    match o {
        Outcome::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn the_trace_holds_the_pinned_bytes_and_its_key_is_the_name_and_version_replaced() {
    assert_eq!(
        trace_key(b"alpha/scope/begin-the-work", 1),
        b"_trace/alpha/scope/begin-the-work/1"
    );
    assert_eq!(removal_key(b"memo/m1"), b"_trace/memo/m1/removed");
    assert_eq!(ctx_core::sha256::hex(OLD_ALPHA), OLD_ALPHA_FP);
    assert_eq!(ctx_core::sha256::hex(OLD_MEMO), OLD_MEMO_FP);
    let spec = TraceSpec {
        module: b"unit",
        record_name: b"alpha/scope/begin-the-work",
        version: 1,
        at: AT_CHANGE,
        change: Change::Changed,
        why: Some(b"the aim named the wrong door"),
        part: Some(b"objective"),
        caller: None,
        unit: Some(b"alpha"),
        scope: Some(b"alpha/scope/begin-the-work"),
        old_bytes: OLD_ALPHA,
    };
    assert_eq!(build_trace(&spec), TRACE_ALPHA);
    assert_eq!(
        build_removal_trace(
            b"store",
            b"memo/m1",
            1,
            AT_CHANGE,
            b"the memo was let go",
            OLD_MEMO,
            None,
            None,
            None
        ),
        TRACE_MEMO
    );
    assert_eq!(
        build_removal_record(b"the memo was let go", AT_CHANGE),
        REMOVED_MEMO
    );
    let removal = parse_removal_record(REMOVED_MEMO).expect("removal record");
    assert_eq!(removal.why, b"the memo was let go".to_vec());
    assert_eq!(removal.at, AT_CHANGE.to_vec());
    assert!(parse_removal_record(b"removed: \"false\"\nwhy: \"x\"\nat: \"t\"\n").is_none());
}

#[test]
fn the_trace_omits_unsaid_optionals_and_keeps_a_caller_when_given() {
    let spec = TraceSpec {
        module: b"ideas",
        record_name: b"2026-12-20-a1b2c",
        version: 1,
        at: b"2026-12-25T10:05:44.006117Z",
        change: Change::NotSaid,
        why: None,
        part: Some(b"status"),
        caller: Some(b"harness:ses_01"),
        unit: None,
        scope: None,
        old_bytes: OLD_ALPHA,
    };
    let out = build_trace(&spec);
    let text = String::from_utf8(out).expect("utf8");
    assert!(text.starts_with("record: \"ideas#2026-12-20-a1b2c\"\nversion: \"1\"\nat: \"2026-12-25T10:05:44.006117Z\"\nchange: \"not_said\"\npart: \"status\"\ncaller: \"harness:ses_01\"\nfingerprint: \""));
    assert!(!text.contains("why:"));
    assert!(!text.contains("unit:"));
    assert!(!text.contains("scope:"));
}

#[test]
fn a_caller_pair_renders_one_kind_id_line_only_when_both_kind_and_id_are_nonempty() {
    assert_eq!(Caller::default(), Caller::none());
    assert_eq!(Caller::none().kind(), b"");
    assert_eq!(Caller::none().id(), b"");
    assert_eq!(Caller::none().line(), None);
    assert_eq!(Caller::new(Vec::new(), b"ses_01".to_vec()).line(), None);
    assert_eq!(Caller::new(b"harness".to_vec(), Vec::new()).line(), None);
    let harness = Caller::harness(b"ses_01".to_vec());
    assert_eq!(harness.kind(), b"harness");
    assert_eq!(harness.id(), b"ses_01");
    assert_eq!(harness.line(), Some(b"harness:ses_01".to_vec()));
    let module = Caller::module(b"notes".to_vec());
    assert_eq!(module.kind(), b"module");
    assert_eq!(module.id(), b"notes");
    assert_eq!(module.line(), Some(b"module:notes".to_vec()));
}

#[test]
fn a_shared_plan_trace_carries_the_caller_after_part_before_unit_and_a_removal_trace_carries_it() {
    let decl = scope_decl();
    let data = data_for(&[]);
    let actions = vec![Action::Set(
        b"objective".to_vec(),
        b"Ship the record wire and its stored form".to_vec(),
    )];
    let w = RecordWrite {
        module: b"unit",
        record_name: b"alpha/scope/begin-the-work",
        decl: &decl,
        ref_fields: &[],
        old: Some(OLD_ALPHA),
        removal: None,
        proposal: Proposal::Fields {
            actions: &actions,
            refs: Vec::new(),
        },
        how: Some(Change::Changed),
        why: Some(b"the aim named the wrong door"),
        part: Some(b"objective"),
        caller: Some(b"harness:ses_01"),
        unit: Some(b"alpha"),
        scope: Some(b"alpha/scope/begin-the-work"),
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Version(1),
    };
    let plan = planned(plan_record_with(Function::RecordWrite, &data, &w));
    let trace = match &plan.actions[1] {
        Write::PutIf { value, .. } => String::from_utf8(value.clone()).expect("trace utf8"),
        other => panic!("expected the trace put, got {other:?}"),
    };
    assert!(
        trace.starts_with(
            "record: \"unit#alpha/scope/begin-the-work\"\nversion: \"1\"\nat: \"2026-12-25T09:40:03.120544Z\"\nchange: \"changed\"\nwhy: \"the aim named the wrong door\"\npart: \"objective\"\ncaller: \"harness:ses_01\"\nunit: \"alpha\"\nscope: \"alpha/scope/begin-the-work\"\nfingerprint: \""
        ),
        "{trace}"
    );

    let decl = memo_decl();
    let w = RecordRemove {
        module: b"store",
        record_name: b"memo/m1",
        decl: &decl,
        old: Some(OLD_MEMO),
        reason: b"the memo was let go",
        caller: Some(b"harness:ses_01"),
        unit: None,
        scope: None,
        now: AT_CHANGE,
        condition: VersionCondition::Version(1),
    };
    let plan = planned(plan_remove(&w));
    let trace = match &plan.actions[1] {
        Write::PutIf { value, .. } => String::from_utf8(value.clone()).expect("trace utf8"),
        other => panic!("expected the version trace put, got {other:?}"),
    };
    assert!(
        trace.starts_with(
            "record: \"store#memo/m1\"\nversion: \"1\"\nat: \"2026-12-25T09:40:03.120544Z\"\nchange: \"not_said\"\nwhy: \"the memo was let go\"\ncaller: \"harness:ses_01\"\nfingerprint: \""
        ),
        "{trace}"
    );
    assert!(!trace.contains("\npart:"), "{trace}");
    let removed = match &plan.actions[2] {
        Write::PutIf { value, .. } => value.clone(),
        other => panic!("expected the fixed removal record put, got {other:?}"),
    };
    assert_eq!(removed, REMOVED_MEMO);
}

#[test]
fn an_update_plan_lands_its_put_if_and_one_trace_with_the_old_bytes() {
    let decl = scope_decl();
    let data = data_for(&[]);
    let actions = vec![Action::Set(
        b"objective".to_vec(),
        b"Ship the record wire and its stored form".to_vec(),
    )];
    let w = RecordWrite {
        module: b"unit",
        record_name: b"alpha/scope/begin-the-work",
        decl: &decl,
        ref_fields: &[],
        old: Some(OLD_ALPHA),
        removal: None,
        proposal: Proposal::Fields {
            actions: &actions,
            refs: Vec::new(),
        },
        how: Some(Change::Changed),
        why: Some(b"the aim named the wrong door"),
        part: Some(b"objective"),
        caller: None,
        unit: Some(b"alpha"),
        scope: Some(b"alpha/scope/begin-the-work"),
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Version(1),
    };
    let plan = planned(plan_record(&data, &w));
    assert_eq!(plan.answer.key, b"alpha/scope/begin-the-work".to_vec());
    assert_eq!(plan.answer.state, RecordState::Updated);
    assert_eq!(plan.answer.version, 2);
    assert_eq!(plan.answer.fingerprint, NEW_ALPHA_FP.to_vec());
    assert_eq!(
        plan.answer.trace,
        b"_trace/alpha/scope/begin-the-work/1".to_vec()
    );
    assert_eq!(plan.actions.len(), 2);
    assert_eq!(
        plan.actions[0],
        Write::PutIf {
            key: Key::new(b"alpha/scope/begin-the-work".to_vec()),
            value: NEW_ALPHA.to_vec(),
            expect: Expect::Fingerprint(Fingerprint::new(OLD_ALPHA_FP.to_vec())),
        }
    );
    assert_eq!(
        plan.actions[1],
        Write::PutIf {
            key: Key::new(b"_trace/alpha/scope/begin-the-work/1".to_vec()),
            value: TRACE_ALPHA.to_vec(),
            expect: Expect::Absent,
        }
    );
}

#[test]
fn a_create_plan_lands_one_put_if_absent_and_leaves_no_trace() {
    let decl = scope_decl();
    let data = data_for(&[(
        b"unit#one-wave-records-and-commands/finding/WHAT_IS_BUILT",
        AddressOutcome::Seen,
    )]);
    let actions = vec![
        Action::Set(b"objective".to_vec(), b"Ship the private door".to_vec()),
        Action::Set(
            b"criteria".to_vec(),
            b"a list of record writes lands whole or not at all".to_vec(),
        ),
        Action::Set(b"status".to_vec(), b"in_hand".to_vec()),
    ];
    let refs = vec![b"unit#one-wave-records-and-commands/finding/WHAT_IS_BUILT".to_vec()];
    let w = RecordWrite {
        module: b"unit",
        record_name: b"alpha/scope/ship-the-door",
        decl: &decl,
        ref_fields: &[],
        old: None,
        removal: None,
        proposal: Proposal::Fields {
            actions: &actions,
            refs,
        },
        how: None,
        why: None,
        part: None,
        caller: None,
        unit: Some(b"alpha"),
        scope: Some(b"alpha/scope/ship-the-door"),
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Absent,
    };
    let plan = planned(plan_record(&data, &w));
    let created = b"objective: \"Ship the private door\"\ncriteria: \"a list of record writes lands whole or not at all\"\nstatus: \"in_hand\"\nref: \"unit#one-wave-records-and-commands/finding/WHAT_IS_BUILT\"\n_born: \"2026-12-25T09:40:03.120544Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    assert_eq!(plan.answer.state, RecordState::Created);
    assert_eq!(plan.answer.version, 1);
    assert_eq!(plan.answer.trace, Vec::<u8>::new());
    assert_eq!(plan.answer.fingerprint, ctx_core::sha256::hex(created));
    assert_eq!(
        plan.actions,
        vec![Write::PutIf {
            key: Key::new(b"alpha/scope/ship-the-door".to_vec()),
            value: created.to_vec(),
            expect: Expect::Absent,
        }]
    );
}

#[test]
fn an_equal_write_answers_unchanged_with_no_trace_and_keeps_the_standing_bytes() {
    let decl = scope_decl();
    let data = data_for(&[]);
    let actions = vec![Action::Set(
        b"objective".to_vec(),
        b"Ship the door".to_vec(),
    )];
    let w = RecordWrite {
        module: b"unit",
        record_name: b"alpha/scope/begin-the-work",
        decl: &decl,
        ref_fields: &[],
        old: Some(OLD_ALPHA),
        removal: None,
        proposal: Proposal::Fields {
            actions: &actions,
            refs: Vec::new(),
        },
        how: None,
        why: None,
        part: Some(b"objective"),
        caller: None,
        unit: Some(b"alpha"),
        scope: Some(b"alpha/scope/begin-the-work"),
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Omitted,
    };
    let plan = planned(plan_record(&data, &w));
    assert_eq!(plan.answer.state, RecordState::Unchanged);
    assert_eq!(plan.answer.version, 1);
    assert_eq!(plan.answer.fingerprint, OLD_ALPHA_FP.to_vec());
    assert_eq!(plan.answer.trace, Vec::<u8>::new());
    assert!(plan.actions.is_empty());
    // an explicit how never moves the mark alone: the equal write still lands nothing
    for how in [Change::Changed, Change::Wrong, Change::NotSaid] {
        let other = RecordWrite {
            module: b"unit",
            record_name: b"alpha/scope/begin-the-work",
            decl: &decl,
            ref_fields: &[],
            old: Some(OLD_ALPHA),
            removal: None,
            proposal: Proposal::Fields {
                actions: &actions,
                refs: Vec::new(),
            },
            how: Some(how),
            why: Some(b"the aim was wrong"),
            part: Some(b"objective"),
            caller: None,
            unit: Some(b"alpha"),
            scope: Some(b"alpha/scope/begin-the-work"),
            now: AT_CHANGE,
            today: b"2026-12-25",
            condition: VersionCondition::Omitted,
        };
        let plan = planned(plan_record(&data, &other));
        assert_eq!(plan.answer.state, RecordState::Unchanged, "{how:?}");
        assert_eq!(plan.answer.version, 1, "{how:?}");
        assert_eq!(plan.answer.fingerprint, OLD_ALPHA_FP.to_vec(), "{how:?}");
        assert_eq!(plan.answer.trace, Vec::<u8>::new(), "{how:?}");
        assert!(plan.actions.is_empty(), "{how:?}");
    }
}

#[test]
fn a_removal_plan_deletes_and_writes_the_version_trace_and_fixed_removal_record() {
    let decl = memo_decl();
    let w = RecordRemove {
        module: b"store",
        record_name: b"memo/m1",
        decl: &decl,
        old: Some(OLD_MEMO),
        reason: b"the memo was let go",
        caller: None,
        unit: None,
        scope: None,
        now: AT_CHANGE,
        condition: VersionCondition::Version(1),
    };
    let plan = planned(plan_remove(&w));
    assert_eq!(plan.answer.state, RecordState::Removed);
    assert_eq!(plan.answer.version, 1);
    assert_eq!(plan.answer.fingerprint, OLD_MEMO_FP.to_vec());
    assert_eq!(plan.answer.trace, b"_trace/memo/m1/1".to_vec());
    assert_eq!(
        plan.actions,
        vec![
            Write::DeleteIf {
                key: Key::new(b"memo/m1".to_vec()),
                expect: Expect::Fingerprint(Fingerprint::new(OLD_MEMO_FP.to_vec())),
            },
            Write::PutIf {
                key: Key::new(b"_trace/memo/m1/1".to_vec()),
                value: TRACE_MEMO.to_vec(),
                expect: Expect::Absent,
            },
            Write::PutIf {
                key: Key::new(b"_trace/memo/m1/removed".to_vec()),
                value: REMOVED_MEMO.to_vec(),
                expect: Expect::Absent,
            },
        ]
    );
    let answer = removed_answer(Function::RecordWrite, b"memo/m1", Some(REMOVED_MEMO))
        .expect("removed answer")
        .expect("a removal record stands");
    assert_eq!(answer.key, b"memo/m1".to_vec());
    assert_eq!(answer.why, b"the memo was let go".to_vec());
    assert_eq!(answer.at, AT_CHANGE.to_vec());
    assert_eq!(
        removed_answer(Function::RecordWrite, b"memo/m1", None),
        Ok(None)
    );
}

#[test]
fn a_unit_container_declaring_remove_never_refuses_removal_and_never_writes_a_removal_record() {
    let decl = note_decl();
    let old = b"text ::\n  a note\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let w = RecordRemove {
        module: b"unit",
        record_name: b"alpha/note/n1",
        decl: &decl,
        old: Some(old),
        reason: b"letting go",
        caller: None,
        unit: Some(b"alpha"),
        scope: None,
        now: AT_CHANGE,
        condition: VersionCondition::Omitted,
    };
    let r = refused(plan_remove(&w));
    assert_eq!(r.code.as_bytes(), b"ERR_INVALID_TRANSITION");
    match r.kind {
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::KindNeverRemoved { container },
            ..
        } => assert_eq!(container, b"unit/note".to_vec()),
        other => panic!("expected kind never removed, got {other:?}"),
    }
}

#[test]
fn a_declaration_records_decl_names_its_full_container_path_in_the_removal_refusal() {
    let bytes = b"module: \"unit\"\nparent: \"unit\"\nname: \"note\"\ndescription: \"one note\"\nminting: \"generated\"\nfields: \"text: required block\"\nremove: \"never\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let rec = DeclarationRecord::parse(bytes).expect("declaration record");
    let decl = rec.decl().expect("declaration");
    assert_eq!(decl.container, b"unit/note".to_vec());
    let old = b"text ::\n  a note\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let w = RecordRemove {
        module: b"unit",
        record_name: b"alpha/note/n1",
        decl: &decl,
        old: Some(old),
        reason: b"letting go",
        caller: None,
        unit: Some(b"alpha"),
        scope: None,
        now: AT_CHANGE,
        condition: VersionCondition::Omitted,
    };
    let r = refused(plan_remove(&w));
    assert_eq!(r.code.as_bytes(), b"ERR_INVALID_TRANSITION");
    match r.kind {
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::KindNeverRemoved { container },
            ..
        } => assert_eq!(container, b"unit/note".to_vec()),
        other => panic!("expected kind never removed, got {other:?}"),
    }
}

#[test]
fn removal_refuses_a_missing_reason_a_bad_condition_a_version_miss_and_an_absent_record() {
    let decl = memo_decl();
    let base = RecordRemove {
        module: b"store",
        record_name: b"memo/m1",
        decl: &decl,
        old: Some(OLD_MEMO),
        reason: b"the memo was let go",
        caller: None,
        unit: None,
        scope: None,
        now: AT_CHANGE,
        condition: VersionCondition::Omitted,
    };
    let no_reason = refused(plan_remove(&RecordRemove {
        reason: b"",
        ..base.clone()
    }));
    assert_eq!(no_reason.code, ERR_INVALID_ARGUMENT);
    assert_eq!(no_reason.kind, RefusalKind::RecordRemovalNoReason);
    let malformed = refused(plan_remove(&RecordRemove {
        condition: VersionCondition::Absent,
        ..base.clone()
    }));
    assert_eq!(
        malformed.kind,
        RefusalKind::RecordMalformedCondition {
            value: b"absent".to_vec()
        }
    );
    let miss = refused(plan_remove(&RecordRemove {
        condition: VersionCondition::Version(2),
        ..base.clone()
    }));
    assert_eq!(miss.code.as_bytes(), b"ERR_CONFLICT");
    assert_eq!(
        miss.kind,
        RefusalKind::RecordVersionConflict {
            record: b"memo/m1".to_vec(),
            expected: 2,
            found: 1
        }
    );
    let absent = refused(plan_remove(&RecordRemove { old: None, ..base }));
    assert_eq!(absent.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        absent.kind,
        RefusalKind::RecordNotFound {
            record: b"memo/m1".to_vec()
        }
    );
}

#[test]
fn a_removed_name_is_never_reused_and_the_refusal_names_the_removal_reason() {
    let decl = scope_decl();
    let data = data_for(&[]);
    let actions = vec![Action::Set(
        b"objective".to_vec(),
        b"Ship the door".to_vec(),
    )];
    let w = RecordWrite {
        module: b"unit",
        record_name: b"alpha/scope/ship-the-door",
        decl: &decl,
        ref_fields: &[],
        old: None,
        removal: Some(REMOVED_MEMO),
        proposal: Proposal::Fields {
            actions: &actions,
            refs: Vec::new(),
        },
        how: None,
        why: None,
        part: None,
        caller: None,
        unit: Some(b"alpha"),
        scope: None,
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Absent,
    };
    let r = refused(plan_record(&data, &w));
    assert_eq!(r.code, ERR_ENTITY_EXISTS);
    assert_eq!(
        r.kind,
        RefusalKind::RecordRemovedNameReused {
            record: b"alpha/scope/ship-the-door".to_vec(),
            why: b"the memo was let go".to_vec()
        }
    );
}

#[test]
fn version_conditions_refuse_a_create_over_present_a_wrong_version_and_an_update_on_none() {
    let decl = scope_decl();
    let data = data_for(&[]);
    let actions = vec![Action::Set(
        b"objective".to_vec(),
        b"Ship the door".to_vec(),
    )];
    let w = RecordWrite {
        module: b"unit",
        record_name: b"alpha/scope/begin-the-work",
        decl: &decl,
        ref_fields: &[],
        old: Some(OLD_ALPHA),
        removal: None,
        proposal: Proposal::Fields {
            actions: &actions,
            refs: Vec::new(),
        },
        how: None,
        why: None,
        part: None,
        caller: None,
        unit: Some(b"alpha"),
        scope: None,
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Absent,
    };
    let exists = refused(plan_record(&data, &w));
    assert_eq!(exists.code, ERR_ENTITY_EXISTS);
    assert_eq!(
        exists.kind,
        RefusalKind::RecordAlreadyExists {
            record: b"alpha/scope/begin-the-work".to_vec(),
            version: 1
        }
    );
    let miss = refused(plan_record(
        &data,
        &RecordWrite {
            condition: VersionCondition::Version(2),
            ..w.clone()
        },
    ));
    assert_eq!(miss.code.as_bytes(), b"ERR_CONFLICT");
    assert_eq!(
        miss.kind,
        RefusalKind::RecordVersionConflict {
            record: b"alpha/scope/begin-the-work".to_vec(),
            expected: 2,
            found: 1
        }
    );
    let not_found = refused(plan_record(
        &data,
        &RecordWrite {
            old: None,
            condition: VersionCondition::Version(1),
            ..w.clone()
        },
    ));
    assert_eq!(not_found.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        not_found.kind,
        RefusalKind::RecordNotFound {
            record: b"alpha/scope/begin-the-work".to_vec()
        }
    );
    assert_eq!(parse_condition(b"absent"), Some(VersionCondition::Absent));
    assert_eq!(parse_condition(b"3"), Some(VersionCondition::Version(3)));
    assert_eq!(parse_condition(b""), None);
    assert_eq!(parse_condition(b"two"), None);
    assert_eq!(parse_condition(b"0"), None);
    assert_eq!(parse_condition(b"-1"), None);
}

#[test]
fn a_supplied_mechanical_field_refuses_and_the_declaration_rules_refuse_their_changes() {
    let decl = scope_decl();
    let data = data_for(&[]);
    let mech = vec![Action::Set(b"_version".to_vec(), b"9".to_vec())];
    let w = RecordWrite {
        module: b"unit",
        record_name: b"alpha/scope/begin-the-work",
        decl: &decl,
        ref_fields: &[],
        old: Some(OLD_ALPHA),
        removal: None,
        proposal: Proposal::Fields {
            actions: &mech,
            refs: Vec::new(),
        },
        how: None,
        why: None,
        part: None,
        caller: None,
        unit: None,
        scope: None,
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Omitted,
    };
    let r = refused(plan_record(&data, &w));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::RecordMechanicalField {
            field: b"_version".to_vec()
        }
    );

    let ideal = idea_decl();
    let old_idea = b"what ::\n  an idea\nstatus: \"OPEN\"\ndumped: \"2026-12-20\"\n_born: \"2026-12-20T08:00:00.000000Z\"\n_changed: \"2026-12-20T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let never = vec![Action::Set(b"dumped".to_vec(), b"2026-12-21".to_vec())];
    let wi = RecordWrite {
        module: b"ideas",
        record_name: b"2026-12-20-a1b2c",
        decl: &ideal,
        ref_fields: &[],
        old: Some(old_idea),
        removal: None,
        proposal: Proposal::Fields {
            actions: &never,
            refs: Vec::new(),
        },
        how: None,
        why: None,
        part: None,
        caller: None,
        unit: None,
        scope: None,
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Omitted,
    };
    let r = refused(plan_record(&data, &wi));
    assert_eq!(r.code, ERR_SCHEMA_VIOLATION);
    match r.kind {
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::NeverFieldChanged { field, container },
            ..
        } => {
            assert_eq!(field, b"dumped".to_vec());
            assert_eq!(container, b"idea".to_vec());
        }
        other => panic!("expected never field changed, got {other:?}"),
    }

    // an unlisted status move refuses
    let old_dropped = b"what ::\n  an idea\nstatus: \"DROPPED\"\nreason: \"no\"\ndumped: \"2026-12-20\"\n_born: \"2026-12-20T08:00:00.000000Z\"\n_changed: \"2026-12-20T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let move_actions = vec![Action::Set(b"status".to_vec(), b"PICKED".to_vec())];
    let wm = RecordWrite {
        old: Some(old_dropped),
        proposal: Proposal::Fields {
            actions: &move_actions,
            refs: Vec::new(),
        },
        ..wi.clone()
    };
    let r = refused(plan_record(&data, &wm));
    assert_eq!(r.code, ERR_INVALID_TRANSITION);
    match r.kind {
        RefusalKind::StoreGrammar {
            kind:
                StoreTextKind::MoveRefused {
                    from,
                    to,
                    container,
                },
            ..
        } => {
            assert_eq!(from, b"DROPPED".to_vec());
            assert_eq!(to, b"PICKED".to_vec());
            assert_eq!(container, b"idea".to_vec());
        }
        other => panic!("expected move refused, got {other:?}"),
    }

    // a listed move missing a needed field refuses
    let needs_actions = vec![Action::Set(b"status".to_vec(), b"PICKED".to_vec())];
    let wn = RecordWrite {
        proposal: Proposal::Fields {
            actions: &needs_actions,
            refs: Vec::new(),
        },
        ..wi.clone()
    };
    let r = refused(plan_record(&data, &wn));
    assert_eq!(r.code, ERR_INVALID_TRANSITION);
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::MoveNeedsField {
                move_name: b"pick".to_vec(),
                field: b"picked_by".to_vec()
            },
            line: 0
        }
    );

    // a listed move with its needed update facts passes and leaves one trace
    let old_picked = b"what ::\n  an idea\nstatus: \"PICKED\"\npicked_by: \"alpha\"\ndumped: \"2026-12-20\"\n_born: \"2026-12-20T08:00:00.000000Z\"\n_changed: \"2026-12-20T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let reopen = vec![Action::Set(b"status".to_vec(), b"OPEN".to_vec())];
    let wr = RecordWrite {
        old: Some(old_picked),
        proposal: Proposal::Fields {
            actions: &reopen,
            refs: Vec::new(),
        },
        how: Some(Change::Changed),
        why: Some(b"reopened for a second look"),
        ..wi
    };
    let plan = planned(plan_record(&data, &wr));
    assert_eq!(plan.answer.state, RecordState::Updated);
    assert_eq!(plan.actions.len(), 2);
}

#[test]
fn references_added_or_changed_are_shape_checked_walked_and_unchanged_old_refs_are_not_rewalked() {
    let decl = scope_decl();
    let actions = vec![Action::Set(
        b"objective".to_vec(),
        b"Ship the door".to_vec(),
    )];
    let base = RecordWrite {
        module: b"unit",
        record_name: b"alpha/scope/begin-the-work",
        decl: &decl,
        ref_fields: &[],
        old: Some(OLD_ALPHA),
        removal: None,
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
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Omitted,
    };
    // short form refused with the record.write function and ERR_INVALID_ARGUMENT
    let short = RecordWrite {
        proposal: Proposal::Fields {
            actions: &actions,
            refs: vec![b"finding#WHAT_IS_BUILT".to_vec()],
        },
        ..base.clone()
    };
    let r = refused(plan_record(&data_for(&[]), &short));
    assert_eq!(r.function, Function::RecordWrite);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::RefShortForm {
            reference: b"finding#WHAT_IS_BUILT".to_vec()
        }
    );
    // broken shape refused
    let broken = RecordWrite {
        proposal: Proposal::Fields {
            actions: &actions,
            refs: vec![b"unit#bad ref".to_vec()],
        },
        ..base.clone()
    };
    let r = refused(plan_record(&data_for(&[]), &broken));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::RefBrokenShape {
            reference: b"unit#bad ref".to_vec()
        }
    );
    // an unanswered address is a lack, never silently passed
    let added_ref = b"unit#a/note/n1".to_vec();
    let with_ref = RecordWrite {
        proposal: Proposal::Fields {
            actions: &actions,
            refs: vec![added_ref.clone()],
        },
        ..base.clone()
    };
    match plan_record(&data_for(&[]), &with_ref) {
        Outcome::Lacked(Lacked::Address { address }) => {
            assert_eq!(address.as_bytes(), added_ref.as_slice());
        }
        other => panic!("expected an address lack, got {other:?}"),
    }
    // a missing target refuses ERR_ENTITY_NOT_FOUND
    let r = refused(plan_record(
        &data_for(&[(&added_ref, AddressOutcome::Missing)]),
        &with_ref,
    ));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::RefTargetMissing {
            reference: added_ref.clone()
        }
    );
    // an installed owner with no get verb refuses
    let r = refused(plan_record(
        &data_for(&[(&added_ref, AddressOutcome::NoGetVerb)]),
        &with_ref,
    ));
    assert_eq!(
        r.kind,
        RefusalKind::RefOwnerNoGetVerb {
            reference: added_ref.clone(),
            owner: b"unit".to_vec()
        }
    );
    // a seen target passes
    let plan = planned(plan_record(
        &data_for(&[(&added_ref, AddressOutcome::Seen)]),
        &with_ref,
    ));
    assert_eq!(plan.answer.state, RecordState::Updated);

    // an old untouched dangling reference is not re-walked: data answers nothing for it
    let old_with_ref = b"objective: \"Ship the door\"\nstatus: \"in_hand\"\nref: \"unit#ghost/note/x\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let unchanged_refs = RecordWrite {
        old: Some(old_with_ref),
        proposal: Proposal::Fields {
            actions: &actions,
            refs: vec![b"unit#ghost/note/x".to_vec()],
        },
        ..base.clone()
    };
    let plan = planned(plan_record(&data_for(&[]), &unchanged_refs));
    assert_eq!(plan.answer.state, RecordState::Unchanged);
    assert!(plan.actions.is_empty());
}

#[test]
fn the_three_granular_forms_work_over_stored_text_and_name_their_part_label() {
    let decl = idea_decl();
    let old_idea = b"what ::\n  an idea\nstatus: \"OPEN\"\ndumped: \"2026-12-20\"\n_born: \"2026-12-20T08:00:00.000000Z\"\n_changed: \"2026-12-20T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let set = set_part(
        old_idea,
        &decl,
        b"what",
        b"a fresh idea",
        ChangeFacts::default(),
    )
    .expect("set");
    assert_eq!(set.part, b"what".to_vec());
    let set_rec = parse(&set.content).expect("record");
    assert_eq!(set_rec.value(b"what"), b"a fresh idea".to_vec());
    assert!(set
        .content
        .starts_with(b"what ::\n  a fresh idea\nstatus: \"OPEN\"\n"));

    let replaced = replace_stretch(
        old_idea,
        &decl,
        b"what",
        b"an idea",
        b"another idea",
        ChangeFacts::default(),
    )
    .expect("replace");
    assert_eq!(replaced.part, b"what (exact stretch)".to_vec());
    let rec = parse(&replaced.content).expect("record");
    assert_eq!(rec.value(b"what"), b"another idea".to_vec());

    let added =
        add_at_end(old_idea, &decl, b"what", b", kept", ChangeFacts::default()).expect("add");
    assert_eq!(added.part, b"what (text added at the end)".to_vec());
    let rec = parse(&added.content).expect("record");
    assert_eq!(rec.value(b"what"), b"an idea, kept".to_vec());

    // a line field set, replaced, and added at the end
    let old = b"objective: \"Ship the door\"\nstatus: \"in_hand\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let sdecl = scope_decl();
    let g = apply_form(
        old,
        &sdecl,
        Form::Replace {
            part: b"objective",
            old: b"the door",
            with: b"the wire",
        },
        ChangeFacts::default(),
    )
    .expect("replace");
    assert_eq!(
        parse(&g.content).expect("record").value(b"objective"),
        b"Ship the wire".to_vec()
    );
    let g = apply_form(
        old,
        &sdecl,
        Form::Add {
            part: b"objective",
            text: b", freelancers included",
        },
        ChangeFacts::default(),
    )
    .expect("add");
    assert_eq!(
        parse(&g.content).expect("record").value(b"objective"),
        b"Ship the door, freelancers included".to_vec()
    );
    // a stretch not in the part refuses
    match replace_stretch(
        old,
        &sdecl,
        b"objective",
        b"not there",
        b"x",
        ChangeFacts::default(),
    ) {
        Err(GranularError::StretchMissing { part, stretch }) => {
            assert_eq!(part, b"objective".to_vec());
            assert_eq!(stretch, b"not there".to_vec());
        }
        other => panic!("expected stretch missing, got {other:?}"),
    }
    // a part not declared refuses
    match set_part(old, &sdecl, b"nope", b"x", ChangeFacts::default()) {
        Err(GranularError::Store(e)) => assert_eq!(e.code, ERR_SCHEMA_VIOLATION),
        other => panic!("expected a store refusal, got {other:?}"),
    }
}

#[test]
fn a_stretch_found_more_than_once_refuses_in_granular_replace_and_plan() {
    let decl = scope_decl();
    let old = b"objective: \"Ship the door\"\nstatus: \"in_hand\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    // a stretch standing once lands byte for byte as today
    let once = replace_stretch(
        old,
        &decl,
        b"objective",
        b"door",
        b"gate",
        ChangeFacts::default(),
    )
    .expect("a stretch standing once replaces");
    assert_eq!(once.part, b"objective (exact stretch)".to_vec());
    assert_eq!(
        once.content,
        b"objective: \"Ship the gate\"\nstatus: \"in_hand\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
            .to_vec()
    );
    // a missing stretch refuses as today
    match replace_stretch(
        old,
        &decl,
        b"objective",
        b"not there",
        b"x",
        ChangeFacts::default(),
    ) {
        Err(GranularError::StretchMissing { part, stretch }) => {
            assert_eq!(part, b"objective".to_vec());
            assert_eq!(stretch, b"not there".to_vec());
        }
        other => panic!("expected stretch missing, got {other:?}"),
    }
    // a part holding the stretch twice refuses, naming the part
    let twice = b"objective: \"Ship a door and another door\"\nstatus: \"in_hand\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    match replace_stretch(
        twice,
        &decl,
        b"objective",
        b"door",
        b"gate",
        ChangeFacts::default(),
    ) {
        Err(GranularError::StretchRepeated { part, stretch }) => {
            assert_eq!(part, b"objective".to_vec());
            assert_eq!(stretch, b"door".to_vec());
        }
        other => panic!("expected stretch repeated, got {other:?}"),
    }
    // the same through apply_form
    match apply_form(
        twice,
        &decl,
        Form::Replace {
            part: b"objective",
            old: b"door",
            with: b"gate",
        },
        ChangeFacts::default(),
    ) {
        Err(GranularError::StretchRepeated { part, stretch }) => {
            assert_eq!(part, b"objective".to_vec());
            assert_eq!(stretch, b"door".to_vec());
        }
        other => panic!("expected stretch repeated, got {other:?}"),
    }
    // two overlapping matches count as two
    let overlap = b"objective: \"aaa\"\nstatus: \"in_hand\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    match replace_stretch(
        overlap,
        &decl,
        b"objective",
        b"aa",
        b"b",
        ChangeFacts::default(),
    ) {
        Err(GranularError::StretchRepeated { part, stretch }) => {
            assert_eq!(part, b"objective".to_vec());
            assert_eq!(stretch, b"aa".to_vec());
        }
        other => panic!("expected overlapping matches to count as two: {other:?}"),
    }
    // the plan refuses with ERR_INVALID_ARGUMENT, nothing planned, no trace, no version rise
    let data = data_for(&[]);
    let w = RecordWrite {
        module: b"unit",
        record_name: b"alpha/scope/begin-the-work",
        decl: &decl,
        ref_fields: &[],
        old: Some(twice),
        removal: None,
        proposal: Proposal::Granular(GranularForm::Replace {
            part: b"objective",
            old: b"door",
            with: b"gate",
        }),
        how: Some(Change::Changed),
        why: Some(b"the door moved"),
        part: None,
        caller: None,
        unit: Some(b"alpha"),
        scope: Some(b"alpha/scope/begin-the-work"),
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Omitted,
    };
    let r = match plan_record(&data, &w) {
        Outcome::Planned(p) => panic!(
            "a repeated stretch must refuse at the plan, not write {} actions",
            p.actions.len()
        ),
        Outcome::Refused(r) => r,
        other => panic!("expected a refusal, got {other:?}"),
    };
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::RecordStretchRepeated {
            part: b"objective".to_vec()
        }
    );
}

#[test]
fn a_granular_plan_carries_the_forms_part_label_and_one_trace() {
    let decl = scope_decl();
    let data = data_for(&[]);
    let w = RecordWrite {
        module: b"unit",
        record_name: b"alpha/scope/begin-the-work",
        decl: &decl,
        ref_fields: &[],
        old: Some(OLD_ALPHA),
        removal: None,
        proposal: Proposal::Granular(GranularForm::Add {
            part: b"objective",
            text: b", freelancers included",
        }),
        how: Some(Change::Changed),
        why: Some(b"the human: freelancers included"),
        part: None,
        caller: None,
        unit: Some(b"alpha"),
        scope: Some(b"alpha/scope/begin-the-work"),
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Omitted,
    };
    let plan = planned(plan_record(&data, &w));
    let expected_record = b"objective: \"Ship the door, freelancers included\"\nstatus: \"in_hand\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"changed\"\n_version: \"2\"\n";
    assert_eq!(
        plan.actions[0],
        Write::PutIf {
            key: Key::new(b"alpha/scope/begin-the-work".to_vec()),
            value: expected_record.to_vec(),
            expect: Expect::Fingerprint(Fingerprint::new(OLD_ALPHA_FP.to_vec())),
        }
    );
    let trace_bytes = match &plan.actions[1] {
        Write::PutIf { key, value, expect } => {
            assert_eq!(key.as_bytes(), b"_trace/alpha/scope/begin-the-work/1");
            assert_eq!(*expect, Expect::Absent);
            value.clone()
        }
        other => panic!("expected the trace put, got {other:?}"),
    };
    let trace_text = String::from_utf8(trace_bytes).expect("trace utf8");
    assert!(trace_text.contains("part: \"objective (text added at the end)\"\n"));
    assert!(trace_text.contains(&format!(
        "fingerprint: \"{}\"\n",
        String::from_utf8_lossy(OLD_ALPHA_FP)
    )));
    // the pinned trace with a real part label passes through build_trace unchanged
    let spec = TraceSpec {
        module: b"unit",
        record_name: b"alpha/scope/begin-the-work",
        version: 1,
        at: AT_CHANGE,
        change: Change::Changed,
        why: Some(b"the aim named the wrong door"),
        part: Some(b"objective"),
        caller: None,
        unit: Some(b"alpha"),
        scope: Some(b"alpha/scope/begin-the-work"),
        old_bytes: OLD_ALPHA,
    };
    assert_eq!(build_trace(&spec), TRACE_ALPHA);
    assert_eq!(
        parse(OLD_ALPHA).expect("old").value(b"status"),
        b"in_hand".to_vec()
    );
    assert_eq!(AT_OLD, b"2026-12-25T09:00:00.000001Z");
}

fn wait_like_decl() -> Decl {
    Decl::parse_declaration(
        &[
            "objective: required line",
            "finding: optional line",
            "about: optional line list",
        ],
        &[],
        None,
    )
    .expect("wait declaration")
    .with_container(b"unit/wait")
}

#[test]
fn reference_valued_declared_fields_are_checked_on_added_or_changed_only() {
    let decl = wait_like_decl();
    let ref_fields = vec![b"finding".to_vec(), b"about".to_vec()];
    let old = b"objective: \"Ship the door\"\nfinding: \"unit#ghost/finding/X\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let actions = vec![Action::Set(
        b"objective".to_vec(),
        b"Ship the wire".to_vec(),
    )];
    let base = RecordWrite {
        module: b"unit",
        record_name: b"alpha/wait/w1",
        decl: &decl,
        ref_fields: &ref_fields,
        old: Some(old),
        removal: None,
        proposal: Proposal::Fields {
            actions: &actions,
            refs: Vec::new(),
        },
        how: None,
        why: None,
        part: None,
        caller: None,
        unit: Some(b"alpha"),
        scope: None,
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Omitted,
    };
    // an unchanged old declared reference is not re-walked even with no data answers
    let plan = planned(plan_record(&data_for(&[]), &base));
    assert_eq!(plan.answer.state, RecordState::Updated);
    assert_eq!(plan.actions.len(), 2);

    // changing the declared reference to a missing target refuses
    let missing_actions = vec![Action::Set(
        b"finding".to_vec(),
        b"unit#a/finding/MISSING".to_vec(),
    )];
    let missing = RecordWrite {
        proposal: Proposal::Fields {
            actions: &missing_actions,
            refs: Vec::new(),
        },
        ..base.clone()
    };
    let r = refused(plan_record(
        &data_for(&[(b"unit#a/finding/MISSING", AddressOutcome::Missing)]),
        &missing,
    ));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::RefTargetMissing {
            reference: b"unit#a/finding/MISSING".to_vec()
        }
    );

    // a broken shape refuses before any walk
    let broken_actions = vec![Action::Set(b"finding".to_vec(), b"unit#bad ref".to_vec())];
    let broken = RecordWrite {
        proposal: Proposal::Fields {
            actions: &broken_actions,
            refs: Vec::new(),
        },
        ..base.clone()
    };
    let r = refused(plan_record(&data_for(&[]), &broken));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::RefBrokenShape {
            reference: b"unit#bad ref".to_vec()
        }
    );

    // a seen target passes
    let seen = RecordWrite {
        proposal: Proposal::Fields {
            actions: &missing_actions,
            refs: Vec::new(),
        },
        ..base.clone()
    };
    let plan = planned(plan_record(
        &data_for(&[(b"unit#a/finding/MISSING", AddressOutcome::Seen)]),
        &seen,
    ));
    assert_eq!(plan.answer.state, RecordState::Updated);

    // a create walks a declared reference field's new value too
    let create_actions = vec![
        Action::Set(b"objective".to_vec(), b"Ship the door".to_vec()),
        Action::Set(b"finding".to_vec(), b"unit#a/finding/MISSING".to_vec()),
    ];
    let create = RecordWrite {
        old: None,
        proposal: Proposal::Fields {
            actions: &create_actions,
            refs: Vec::new(),
        },
        condition: VersionCondition::Absent,
        ..base.clone()
    };
    let r = refused(plan_record(
        &data_for(&[(b"unit#a/finding/MISSING", AddressOutcome::Missing)]),
        &create,
    ));
    assert_eq!(
        r.kind,
        RefusalKind::RefTargetMissing {
            reference: b"unit#a/finding/MISSING".to_vec()
        }
    );

    // a list-valued declared reference field is checked the same way
    let list_actions = vec![
        Action::Set(b"objective".to_vec(), b"Ship the door".to_vec()),
        Action::Add(b"about".to_vec(), b"unit#a/scope/missing".to_vec()),
    ];
    let list_create = RecordWrite {
        old: None,
        proposal: Proposal::Fields {
            actions: &list_actions,
            refs: Vec::new(),
        },
        condition: VersionCondition::Absent,
        ..base.clone()
    };
    let r = refused(plan_record(
        &data_for(&[(b"unit#a/scope/missing", AddressOutcome::Missing)]),
        &list_create,
    ));
    assert_eq!(
        r.kind,
        RefusalKind::RefTargetMissing {
            reference: b"unit#a/scope/missing".to_vec()
        }
    );
}

#[test]
fn a_malformed_standing_removal_record_refuses_create_and_removed_answer() {
    let decl = scope_decl();
    let data = data_for(&[]);
    let actions = vec![Action::Set(
        b"objective".to_vec(),
        b"Ship the door".to_vec(),
    )];
    let malformed =
        b"removed: \"false\"\nwhy: \"the memo was let go\"\nat: \"2026-12-25T09:40:03.120544Z\"\n";
    let w = RecordWrite {
        module: b"unit",
        record_name: b"alpha/scope/ship-the-door",
        decl: &decl,
        ref_fields: &[],
        old: None,
        removal: Some(malformed),
        proposal: Proposal::Fields {
            actions: &actions,
            refs: Vec::new(),
        },
        how: None,
        why: None,
        part: None,
        caller: None,
        unit: Some(b"alpha"),
        scope: None,
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Absent,
    };
    let r = refused(plan_record(&data, &w));
    assert_eq!(r.function, Function::RecordWrite);
    assert_eq!(r.code, ERR_ENTITY_EXISTS);
    assert_eq!(
        r.kind,
        RefusalKind::RecordRemovedNameReused {
            record: b"alpha/scope/ship-the-door".to_vec(),
            why: b"the memo was let go".to_vec()
        }
    );

    // unparseable standing bytes still refuse, never fall through to a create
    let garbage = b"this is not a record\n";
    let r = refused(plan_record(
        &data,
        &RecordWrite {
            removal: Some(garbage),
            ..w.clone()
        },
    ));
    assert_eq!(r.code, ERR_ENTITY_EXISTS);
    assert_eq!(
        r.kind,
        RefusalKind::RecordRemovedNameReused {
            record: b"alpha/scope/ship-the-door".to_vec(),
            why: Vec::new()
        }
    );

    // the removed answer refuses malformed standing bytes instead of answering absent
    let e = removed_answer(Function::RecordWrite, b"memo/m1", Some(malformed)).unwrap_err();
    assert_eq!(e.function, Function::RecordWrite);
    assert_eq!(e.code, ERR_ENTITY_EXISTS);
    assert_eq!(
        e.kind,
        RefusalKind::RecordRemovedNameReused {
            record: b"memo/m1".to_vec(),
            why: b"the memo was let go".to_vec()
        }
    );
    let e = removed_answer(Function::RecordWrite, b"memo/m1", Some(garbage)).unwrap_err();
    assert_eq!(e.code, ERR_ENTITY_EXISTS);
    assert_eq!(
        e.kind,
        RefusalKind::RecordRemovedNameReused {
            record: b"memo/m1".to_vec(),
            why: Vec::new()
        }
    );
    // the record-get path labels the same refusal with its own function
    let e = removed_answer(Function::RecordGet, b"memo/m1", Some(malformed)).unwrap_err();
    assert_eq!(e.function, Function::RecordGet);
    assert_eq!(e.code, ERR_ENTITY_EXISTS);
    assert_eq!(
        e.kind,
        RefusalKind::RecordRemovedNameReused {
            record: b"memo/m1".to_vec(),
            why: b"the memo was let go".to_vec()
        }
    );
    let e = removed_answer(Function::RecordGet, b"memo/m1", Some(garbage)).unwrap_err();
    assert_eq!(e.function, Function::RecordGet);
    assert_eq!(
        e.kind,
        RefusalKind::RecordRemovedNameReused {
            record: b"memo/m1".to_vec(),
            why: Vec::new()
        }
    );
    assert_eq!(
        removed_answer(Function::RecordGet, b"memo/m1", None),
        Ok(None)
    );
}

#[test]
fn a_free_name_is_written_again_born_after_its_last_version_with_the_removal_record_given_way() {
    let decl = free_memo_decl();
    let actions = vec![Action::Block(b"text".to_vec(), b"the memo again".to_vec())];
    let w = RecordWrite {
        module: b"store",
        record_name: b"memo/m1",
        decl: &decl,
        ref_fields: &[],
        old: None,
        removal: Some(REMOVED_MEMO),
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
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Absent,
    };
    // the declaration says names are free, so the plan asks the trace listing for the last version
    let need = plan_record(&data_for(&[]), &w);
    match need {
        Outcome::Lacked(Lacked::Prefix { prefix }) => {
            assert_eq!(prefix.as_bytes(), b"_trace/memo/m1/");
        }
        other => panic!("expected the trace prefix listing, got {other:?}"),
    }
    let mut data = Data::new();
    data.add(Ask::Prefix {
        prefix: Key::new(b"_trace/memo/m1/".to_vec()),
        answer: ListAnswer::Keys(vec![
            b"_trace/memo/m1/1".to_vec(),
            b"_trace/memo/m1/2".to_vec(),
            b"_trace/memo/m1/removed".to_vec(),
        ]),
    });
    let plan = planned(plan_record(&data, &w));
    assert_eq!(plan.answer.state, RecordState::Created);
    assert_eq!(plan.answer.version, 3);
    assert!(plan.answer.trace.is_empty());
    assert_eq!(plan.actions.len(), 2);
    let Write::PutIf { key, value, expect } = &plan.actions[0] else {
        panic!("expected the new record's put");
    };
    assert_eq!(key.as_bytes(), b"memo/m1");
    assert_eq!(expect, &Expect::Absent);
    let new_text = String::from_utf8(value.clone()).expect("utf8");
    assert!(new_text.contains("_version: \"3\"\n"), "{new_text}");
    assert!(new_text.contains("_born: \"2026-12-25T09:40:03.120544Z\"\n"));
    let Write::DeleteIf { key, expect } = &plan.actions[1] else {
        panic!("expected the fixed removal record's delete");
    };
    assert_eq!(key.as_bytes(), b"_trace/memo/m1/removed");
    assert_eq!(
        expect,
        &Expect::Fingerprint(Fingerprint::new(
            ctx_core::record_write::trace::fingerprint(REMOVED_MEMO)
        ))
    );
    // no action touches an older trace: the first life's traces stay
    for action in &plan.actions {
        match action {
            Write::PutIf { key, .. } | Write::DeleteIf { key, .. } => {
                assert_ne!(key.as_bytes(), b"_trace/memo/m1/1");
                assert_ne!(key.as_bytes(), b"_trace/memo/m1/2");
            }
            other => panic!("unexpected action {other:?}"),
        }
    }
    // a retired or never declaration still refuses the removed name's reuse
    let retired = memo_decl();
    let r = refused(plan_record(
        &data_for(&[]),
        &RecordWrite {
            decl: &retired,
            ..w.clone()
        },
    ));
    assert_eq!(r.code, ERR_ENTITY_EXISTS);
    assert!(matches!(
        r.kind,
        RefusalKind::RecordRemovedNameReused { .. }
    ));
    let never = Decl::parse_declaration(
        &["text: required block", "said_by: optional line"],
        &[],
        Some(b"never"),
    )
    .expect("never memo declaration")
    .with_container(b"memo");
    let r = refused(plan_record(
        &data,
        &RecordWrite {
            decl: &never,
            ..w.clone()
        },
    ));
    assert_eq!(r.code, ERR_ENTITY_EXISTS);
    // a free declaration still refuses malformed standing removal bytes
    let r = refused(plan_record(
        &data,
        &RecordWrite {
            removal: Some(b"this is not a record\n"),
            ..w.clone()
        },
    ));
    assert_eq!(r.code, ERR_ENTITY_EXISTS);
    assert!(matches!(
        r.kind,
        RefusalKind::RecordRemovedNameReused { .. }
    ));
    // a free declaration admits removal as retired does
    let remove = RecordRemove {
        module: b"store",
        record_name: b"memo/m1",
        decl: &decl,
        old: Some(OLD_MEMO),
        reason: b"the memo was let go",
        caller: None,
        unit: None,
        scope: None,
        now: AT_CHANGE,
        condition: VersionCondition::Omitted,
    };
    let plan = planned(plan_remove(&remove));
    assert_eq!(plan.answer.state, RecordState::Removed);
}

#[test]
fn the_shared_if_version_helper_refuses_every_malformed_form_and_absent_on_removal() {
    for raw in [
        b"".as_slice(),
        b"two".as_slice(),
        b"0".as_slice(),
        b"-1".as_slice(),
    ] {
        for removal in [false, true] {
            let r = condition_from_raw(raw, removal).unwrap_err();
            assert_eq!(r.function, Function::RecordWrite);
            assert_eq!(r.code, ERR_INVALID_ARGUMENT);
            assert_eq!(
                r.kind,
                RefusalKind::RecordMalformedCondition {
                    value: raw.to_vec()
                }
            );
        }
    }
    assert_eq!(
        condition_from_raw(b"absent", false),
        Ok(VersionCondition::Absent)
    );
    let r = condition_from_raw(b"absent", true).unwrap_err();
    assert_eq!(r.function, Function::RecordWrite);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::RecordMalformedCondition {
            value: b"absent".to_vec()
        }
    );
    assert_eq!(
        condition_from_raw(b"3", false),
        Ok(VersionCondition::Version(3))
    );
    assert_eq!(
        condition_from_raw(b"3", true),
        Ok(VersionCondition::Version(3))
    );
}

#[test]
fn granular_forms_carry_the_writes_how_and_why_into_the_move_check() {
    let decl = scope_decl();
    let old = b"objective: \"Ship the door\"\nstatus: \"concluded\"\noutcome: \"shipped\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    // without the facts the reopen move refuses
    match apply_form(
        old,
        &decl,
        Form::Set {
            part: b"status",
            value: b"waiting",
        },
        ChangeFacts::default(),
    ) {
        Err(GranularError::Store(e)) => {
            assert_eq!(e.code, ERR_INVALID_TRANSITION);
            assert_eq!(
                e.kind,
                StoreTextKind::MoveNeedsField {
                    move_name: b"reopen".to_vec(),
                    field: b"how".to_vec()
                }
            );
        }
        other => panic!("expected a missing fact refusal, got {other:?}"),
    }
    let facts = ChangeFacts {
        how: Some(Change::Changed),
        why: Some(b"reopened for a second look"),
    };
    let g = apply_form(
        old,
        &decl,
        Form::Set {
            part: b"status",
            value: b"waiting",
        },
        facts,
    )
    .expect("with the facts the move passes");
    assert_eq!(
        parse(&g.content).expect("record").value(b"status"),
        b"waiting".to_vec()
    );

    let data = data_for(&[]);
    let w = RecordWrite {
        module: b"unit",
        record_name: b"alpha/scope/begin-the-work",
        decl: &decl,
        ref_fields: &[],
        old: Some(old),
        removal: None,
        proposal: Proposal::Granular(GranularForm::Set {
            part: b"status",
            value: b"waiting",
        }),
        how: None,
        why: None,
        part: None,
        caller: None,
        unit: Some(b"alpha"),
        scope: None,
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Omitted,
    };
    let r = refused(plan_record(&data, &w));
    assert_eq!(r.code, ERR_INVALID_TRANSITION);
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::MoveNeedsField {
                move_name: b"reopen".to_vec(),
                field: b"how".to_vec()
            },
            line: 0
        }
    );
    let with = RecordWrite {
        how: Some(Change::Changed),
        why: Some(b"reopened for a second look"),
        ..w.clone()
    };
    let plan = planned(plan_record(&data, &with));
    assert_eq!(plan.answer.state, RecordState::Updated);
    assert_eq!(plan.answer.version, 2);
    assert_eq!(plan.actions.len(), 2);
    let trace_text = match &plan.actions[1] {
        Write::PutIf { value, .. } => String::from_utf8(value.clone()).expect("trace utf8"),
        other => panic!("expected the trace put, got {other:?}"),
    };
    assert!(trace_text.contains("change: \"changed\"\n"));
    assert!(trace_text.contains("why: \"reopened for a second look\"\n"));
}

#[test]
fn ref_units_and_handed_from_are_shared_reference_fields_checked_by_the_plan() {
    let decl = Decl::parse_declaration(
        &[
            "objective: required line",
            "ref_units: optional line list",
            "handed_from: optional line",
        ],
        &[],
        None,
    )
    .expect("declaration")
    .with_container(b"unit/record");
    assert_eq!(
        decl.reference_fields(),
        vec![b"ref_units".to_vec(), b"handed_from".to_vec()]
    );
    let ref_fields = decl.reference_fields();
    let base = RecordWrite {
        module: b"unit",
        record_name: b"u/lane/l1",
        decl: &decl,
        ref_fields: &ref_fields,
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
        unit: Some(b"u"),
        scope: None,
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Absent,
    };
    let units_action = vec![
        Action::Set(b"objective".to_vec(), b"Ship".to_vec()),
        Action::Add(b"ref_units".to_vec(), b"unit#ghost".to_vec()),
    ];
    let w = RecordWrite {
        proposal: Proposal::Fields {
            actions: &units_action,
            refs: Vec::new(),
        },
        ..base.clone()
    };
    let r = refused(plan_record(
        &data_for(&[(b"unit#ghost", AddressOutcome::Missing)]),
        &w,
    ));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::RefTargetMissing {
            reference: b"unit#ghost".to_vec()
        }
    );

    let handed_action = vec![
        Action::Set(b"objective".to_vec(), b"Ship".to_vec()),
        Action::Set(b"handed_from".to_vec(), b"unit#u/scope/gone".to_vec()),
    ];
    let w = RecordWrite {
        proposal: Proposal::Fields {
            actions: &handed_action,
            refs: Vec::new(),
        },
        ..base
    };
    let r = refused(plan_record(
        &data_for(&[(b"unit#u/scope/gone", AddressOutcome::Missing)]),
        &w,
    ));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::RefTargetMissing {
            reference: b"unit#u/scope/gone".to_vec()
        }
    );
}

#[test]
fn a_never_successor_field_refuses_a_direct_change_and_its_replace_move_sets_it() {
    let decl = Decl::parse_declaration(
        &[
            "statement: required line",
            "status: required line one-of stands|replaced|withdrawn",
            "successor: optional line never",
        ],
        &[
            "settle from none to stands needs statement",
            "replace from stands to replaced needs successor",
            "withdraw from stands to withdrawn needs why",
        ],
        Some(b"never"),
    )
    .expect("finding declaration")
    .with_container(b"unit/finding");
    let old = b"statement: \"Stands\"\nstatus: \"stands\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let direct = vec![Action::Set(
        b"successor".to_vec(),
        b"unit#u/finding/NEXT".to_vec(),
    )];
    let w = RecordWrite {
        module: b"unit",
        record_name: b"u/finding/F",
        decl: &decl,
        ref_fields: &[],
        old: Some(old),
        removal: None,
        proposal: Proposal::Fields {
            actions: &direct,
            refs: Vec::new(),
        },
        how: None,
        why: None,
        part: None,
        caller: None,
        unit: Some(b"u"),
        scope: None,
        now: AT_CHANGE,
        today: b"2026-12-25",
        condition: VersionCondition::Omitted,
    };
    let r = refused(plan_record(&data_for(&[]), &w));
    assert_eq!(r.code, ERR_SCHEMA_VIOLATION);
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::NeverFieldChanged {
                field: b"successor".to_vec(),
                container: b"unit/finding".to_vec()
            },
            line: 0
        }
    );
    let replace = vec![
        Action::Set(b"status".to_vec(), b"replaced".to_vec()),
        Action::Set(b"successor".to_vec(), b"unit#u/finding/NEXT".to_vec()),
    ];
    let w = RecordWrite {
        proposal: Proposal::Fields {
            actions: &replace,
            refs: Vec::new(),
        },
        ..w
    };
    let plan = planned(plan_record(&data_for(&[]), &w));
    assert_eq!(plan.answer.state, RecordState::Updated);
}
