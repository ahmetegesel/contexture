//! The mechanical fields every record carries, the clock reading they take, equality before the
//! mechanical fill, the stored order, and omitted unknown times, called directly with no storage,
//! file, process, or clock.

#![cfg(test)]

use ctx_core::record_write::mechanical::{
    changed, content_equal, current_change, emit, fill_birth, fill_change, is_mechanical,
    stored_order, version_of, Change, BORN, CHANGE, CHANGED, MECHANICAL, REF, VERSION,
};
use ctx_core::store_text::{parse, Record};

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
fn equality_is_judged_before_the_mechanical_fill_and_honors_explicit_how() {
    let old = parse(
        b"status: \"OPEN\"\nref: \"unit#a/note/n1\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"changed\"\n_version: \"2\"\n",
    )
    .expect("old");
    let same = parse(b"status: \"OPEN\"\nref: \"unit#a/note/n1\"\n").expect("same");
    assert!(content_equal(&old, &same, None));
    assert!(content_equal(&old, &same, Some(Change::Changed)));
    assert!(!content_equal(&old, &same, Some(Change::Wrong)));
    assert!(!content_equal(&old, &same, Some(Change::NotSaid)));
    let field_differs = parse(b"status: \"DONE\"\nref: \"unit#a/note/n1\"\n").expect("diff");
    assert!(!content_equal(&old, &field_differs, None));
    let ref_differs = parse(b"status: \"OPEN\"\nref: \"unit#a/note/n2\"\n").expect("diff");
    assert!(!content_equal(&old, &ref_differs, None));
    let ref_absent = parse(b"status: \"OPEN\"\n").expect("diff");
    assert!(!content_equal(&old, &ref_absent, None));

    // unchanged: the old bytes stand, the version stays, and no change result exists
    assert!(changed(&old, &same, None, CHANGED_AT).is_none());
    assert_eq!(
        emit(&old, &declared()),
        b"status: \"OPEN\"\nref: \"unit#a/note/n1\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"changed\"\n_version: \"2\"\n"
    );
    // explicit how differing is a change even with equal fields
    let wrong = changed(&old, &same, Some(Change::Wrong), CHANGED_AT).expect("a change");
    assert_eq!(wrong.value(CHANGE), b"wrong".to_vec());
    assert_eq!(version_of(&wrong), 3);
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
