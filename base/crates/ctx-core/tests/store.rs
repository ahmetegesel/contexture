//! The store get, list, and search jobs called with data: each decides from the declaration the
//! app handed and the loop's answers, and answers raw records or typed rows. A fixed declaration,
//! no storage and no process.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, ListAnswer, Plan,
    ReadCall, ReadFailed, Refusal, RefusalKind, SearchAnswer, StoreRow, TurnSet,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_STORAGE_READ,
};
use ctx_core::job::{Caller, Job, Mode, StoreGet, StoreList, StoreSearch};
use ctx_core::store_text::{effective, parse as parse_record, Decl};

fn declaration() -> Vec<u8> {
    b"description: \"ideas\"\nminting: \"given\"\nfields: \"what: required block\"\nfields: \"status: optional line one-of OPEN|PICKED|DROPPED default OPEN\"\nfields: \"tags: optional line list\"\nfields: \"owner: optional line\"\nretired: \"gone\"\n".to_vec()
}

fn containers_decl() -> Vec<u8> {
    b"description: \"ideas\"\nminting: \"given\"\nfields: \"what: required block\"\n".to_vec()
}

fn get(container: &[u8], id: &[u8], declaration: Option<Vec<u8>>) -> StoreGet {
    StoreGet {
        caller: Caller::default(),
        container: container.to_vec(),
        id: id.to_vec(),
        declaration,
    }
}

fn list(container: &[u8], declaration: Option<Vec<u8>>, filters: &[(&[u8], &[u8])]) -> StoreList {
    StoreList {
        caller: Caller::default(),
        container: container.to_vec(),
        declaration,
        filters: filters
            .iter()
            .map(|(f, v)| (f.to_vec(), v.to_vec()))
            .collect(),
    }
}

fn search(container: &[u8], etype: &[u8], mode: &[u8], fanout: bool) -> StoreSearch {
    StoreSearch {
        caller: Caller::default(),
        query: b"needle".to_vec(),
        container: container.to_vec(),
        etype: etype.to_vec(),
        mode: mode.to_vec(),
        fanout,
        migrated_live: Vec::new(),
    }
}

fn planned(d: Decision) -> Plan {
    match d {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn lacked(d: Decision) -> Lacked {
    match d {
        Decision::Lacked(l) => l,
        other => panic!("expected a lack, got {other:?}"),
    }
}

fn refused(d: Decision) -> Refusal {
    match d {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn landed() -> Landing {
    Landing {
        writes: ctx_core::contract::Landed::All,
        upkeep: None,
        notice: None,
    }
}

fn key(container: &[u8], id: &[u8]) -> Key {
    Key::new([container, b"/", id].concat())
}

fn group(keys: Vec<Key>, values: Vec<Option<Vec<u8>>>) -> Ask {
    Ask::Group {
        keys,
        answer: GroupAnswer::Keys(values),
    }
}

fn prefix(prefix: Key, keys: Vec<Vec<u8>>) -> Ask {
    Ask::PrefixChecked {
        prefix,
        answer: ListAnswer::Keys(keys),
    }
}

fn modes() -> Ask {
    Ask::StoreModes {
        answer: Ok(b"exact\tan exact match\n".to_vec()),
    }
}

fn searched(lines: &[u8]) -> Ask {
    Ask::Search {
        mode: b"exact".to_vec(),
        limit: Some(b"0".to_vec()),
        query: b"needle".to_vec(),
        answer: SearchAnswer::Lines(lines.to_vec()),
    }
}

fn answer_of(job: &Job, data: &Data) -> Answer {
    job.answer(data, &Plan::read(), &landed())
        .expect("the job answers")
}

// ---------------------------------------------------------------- get

// SC-79 [store-r2, store-r1]
// SC-134 [store-r4, store-r6]
#[test]
fn the_get_asks_the_record_after_the_declarations_state() {
    let j = get(b"ideas", b"one", Some(declaration()));
    assert_eq!(
        lacked(ctx_core::store::decide_store_get(&j, &Data::new())),
        Lacked::Group {
            keys: vec![key(b"ideas", b"one")]
        }
    );
    let mut d = Data::new();
    d.add(group(
        vec![key(b"ideas", b"one")],
        vec![Some(b"what: \"one\"\n".to_vec())],
    ));
    planned(ctx_core::store::decide_store_get(&j, &d));
    match answer_of(&Job::StoreGet(j), &d) {
        Answer::StoreGot {
            container,
            id,
            record,
        } => {
            assert_eq!(container, b"ideas");
            assert_eq!(id, b"one");
            assert_eq!(record, b"what: \"one\"\n");
        }
        other => panic!("expected the record, got {other:?}"),
    }
}

// SC-57 [store-r1]
// SC-60 [store-r1]
// SC-61 [store-r1]
#[test]
fn the_get_refuses_an_absent_or_dropped_container_and_a_malformed_id() {
    let absent = refused(ctx_core::store::decide_store_get(
        &get(b"nope", b"x", None),
        &Data::new(),
    ));
    assert_eq!(
        absent.kind,
        RefusalKind::StoreContainerAbsent {
            container: b"nope".to_vec()
        }
    );
    assert_eq!(absent.code, ERR_ENTITY_NOT_FOUND);
    let dropped = refused(ctx_core::store::decide_store_get(
        &get(b"gone", b"x", Some(b"state: \"dropped\"\n".to_vec())),
        &Data::new(),
    ));
    assert_eq!(
        dropped.kind,
        RefusalKind::StoreContainerDropped {
            container: b"gone".to_vec()
        }
    );
    let malformed = refused(ctx_core::store::decide_store_get(
        &get(b"ideas", b"-bad", Some(declaration())),
        &Data::new(),
    ));
    assert_eq!(
        malformed.kind,
        RefusalKind::StoreMalformedId {
            id: b"-bad".to_vec()
        }
    );
    assert_eq!(malformed.code, ERR_INVALID_ARGUMENT);
}

// SC-80 [store-r2]
#[test]
fn the_get_reads_missing_and_retired_records_and_a_failed_read_as_refusals() {
    let j = get(b"ideas", b"gone", Some(declaration()));
    let mut d = Data::new();
    d.add(group(vec![key(b"ideas", b"gone")], vec![None]));
    let retired = refused(ctx_core::store::decide_store_get(&j, &d));
    assert_eq!(
        retired.kind,
        RefusalKind::StoreRecordRetired {
            container: b"ideas".to_vec(),
            id: b"gone".to_vec()
        }
    );
    let miss = refused(ctx_core::store::decide_store_get(
        &get(b"ideas", b"nope", Some(declaration())),
        &{
            let mut d = Data::new();
            d.add(group(vec![key(b"ideas", b"nope")], vec![None]));
            d
        },
    ));
    assert_eq!(
        miss.kind,
        RefusalKind::StoreRecordMissing {
            container: b"ideas".to_vec(),
            id: b"nope".to_vec()
        }
    );
    assert_eq!(miss.code, ERR_ENTITY_NOT_FOUND);
    let mut failed = Data::new();
    failed.add(Ask::Group {
        keys: vec![key(b"ideas", b"one")],
        answer: GroupAnswer::Failed(ReadFailed {
            code: 127,
            line: b"store.get: error: gone\n".to_vec(),
        }),
    });
    let read = refused(ctx_core::store::decide_store_get(
        &get(b"ideas", b"one", Some(declaration())),
        &failed,
    ));
    assert_eq!(
        read.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::StoreGet,
            code: 127,
            line: b"store.get: error: gone\n".to_vec()
        }
    );
}

// SC-56 [store-r1]
// SC-59 [store-r1]
#[test]
fn the_containers_get_reads_the_declaration_itself() {
    let j = get(b"containers", b"ideas", Some(containers_decl()));
    planned(ctx_core::store::decide_store_get(&j, &Data::new()));
    match answer_of(&Job::StoreGet(j), &Data::new()) {
        Answer::StoreGot {
            container,
            id,
            record,
        } => {
            assert_eq!(container, b"containers");
            assert_eq!(id, b"ideas");
            assert_eq!(record, containers_decl());
        }
        other => panic!("expected the declaration, got {other:?}"),
    }
    let absent = refused(ctx_core::store::decide_store_get(
        &get(b"containers", b"nope", None),
        &Data::new(),
    ));
    assert_eq!(
        absent.kind,
        RefusalKind::StoreContainerAbsent {
            container: b"nope".to_vec()
        }
    );
}

// ---------------------------------------------------------------- list

// SC-70 [store-r5]
// SC-71 [store-r5]
// SC-72 [store-r5]
// SC-73 [store-r5]
// SC-74 [store-r5]
// SC-75 [store-r5]
#[test]
fn the_list_checks_the_filter_shape_before_its_listing() {
    let cases: [(&[u8], &[u8], RefusalKind); 4] = [
        (
            b"owner",
            b"",
            RefusalKind::StoreFilterEmpty {
                field: b"owner".to_vec(),
            },
        ),
        (
            b"colour",
            b"red",
            RefusalKind::StoreFilterUndeclared {
                field: b"colour".to_vec(),
                container: b"ideas".to_vec(),
            },
        ),
        (
            b"what",
            b"one",
            RefusalKind::StoreFilterBlock {
                field: b"what".to_vec(),
            },
        ),
        (
            b"status",
            b"MAYBE",
            RefusalKind::StoreFilterSet {
                field: b"status".to_vec(),
                value: b"MAYBE".to_vec(),
                set: b"OPEN|PICKED|DROPPED".to_vec(),
            },
        ),
    ];
    for (field, value, kind) in cases {
        let j = list(b"ideas", Some(declaration()), &[(field, value)]);
        let r = refused(ctx_core::store::decide_store_list(&j, &Data::new()));
        assert_eq!(r.kind, kind);
        assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    }
    // a field name holding a tab is named whole as undeclared, never an empty answer
    let tab = list(b"ideas", Some(declaration()), &[(b"co\tlour", b"x")]);
    let r = refused(ctx_core::store::decide_store_list(&tab, &Data::new()));
    assert_eq!(
        r.kind,
        RefusalKind::StoreFilterUndeclared {
            field: b"co\tlour".to_vec(),
            container: b"ideas".to_vec(),
        }
    );
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    // a value holding a newline is refused on one line, never an empty answer
    let newline = list(b"ideas", Some(declaration()), &[(b"status", b"OP\nEN")]);
    let r = refused(ctx_core::store::decide_store_list(&newline, &Data::new()));
    assert_eq!(
        r.kind,
        RefusalKind::StoreFilterSet {
            field: b"status".to_vec(),
            value: b"OP\nEN".to_vec(),
            set: b"OPEN|PICKED|DROPPED".to_vec(),
        }
    );
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    // the ref filter passes its shape check and asks the listing
    let j = list(b"ideas", Some(declaration()), &[(b"ref", b"unit#u/task/t")]);
    assert_eq!(
        lacked(ctx_core::store::decide_store_list(&j, &Data::new())),
        Lacked::PrefixChecked {
            prefix: Key::new(b"ideas/".to_vec())
        }
    );
}

// SC-65 [store-r5]
#[test]
fn the_list_asks_the_whole_listing_and_one_group_and_answers_the_raw_rows() {
    let j = list(b"ideas", Some(declaration()), &[]);
    let first = Key::new(b"ideas/".to_vec());
    let mut d = Data::new();
    d.add(prefix(
        first.clone(),
        vec![b"ideas/one".to_vec(), b"ideas/two".to_vec()],
    ));
    let keys = vec![key(b"ideas", b"one"), key(b"ideas", b"two")];
    assert_eq!(
        lacked(ctx_core::store::decide_store_list(&j, &d)),
        Lacked::Group { keys: keys.clone() }
    );
    d.add(group(keys, vec![Some(b"what: \"one\"\n".to_vec()), None]));
    planned(ctx_core::store::decide_store_list(&j, &d));
    match answer_of(&Job::StoreList(j), &d) {
        Answer::StoreListed {
            container,
            keys,
            values,
        } => {
            assert_eq!(container, b"ideas");
            assert_eq!(keys, vec![b"ideas/one".to_vec(), b"ideas/two".to_vec()]);
            assert_eq!(values, vec![Some(b"what: \"one\"\n".to_vec()), None]);
        }
        other => panic!("expected the raw rows, got {other:?}"),
    }
}

#[test]
fn the_containers_list_asks_the_declarations_and_answers_them() {
    let j = list(b"containers", None, &[]);
    let first = Key::new(b"containers/".to_vec());
    let mut d = Data::new();
    d.add(prefix(first.clone(), vec![b"containers/ideas".to_vec()]));
    assert_eq!(
        lacked(ctx_core::store::decide_store_list(&j, &d)),
        Lacked::Group {
            keys: vec![Key::new(b"containers/ideas".to_vec())]
        }
    );
    d.add(group(
        vec![Key::new(b"containers/ideas".to_vec())],
        vec![Some(containers_decl())],
    ));
    match answer_of(&Job::StoreList(j), &d) {
        Answer::StoreContainers { keys, values } => {
            assert_eq!(keys, vec![b"containers/ideas".to_vec()]);
            assert_eq!(values, vec![Some(containers_decl())]);
        }
        other => panic!("expected the declarations, got {other:?}"),
    }
}

// SC-58 [store-r1]
#[test]
fn the_containers_list_on_an_empty_store_answers_no_rows() {
    let j = list(b"containers", None, &[]);
    let first = Key::new(b"containers/".to_vec());
    let mut d = Data::new();
    d.add(prefix(first.clone(), Vec::new()));
    assert_eq!(
        lacked(ctx_core::store::decide_store_list(&j, &d)),
        Lacked::Group { keys: Vec::new() }
    );
    d.add(group(Vec::new(), Vec::new()));
    planned(ctx_core::store::decide_store_list(&j, &d));
    match answer_of(&Job::StoreList(j), &d) {
        Answer::StoreContainers { keys, values } => {
            assert!(keys.is_empty());
            assert!(values.is_empty());
        }
        other => panic!("expected the empty declarations, got {other:?}"),
    }
}

// SC-69 [store-r5]
// SC-137 [store-r4, store-r6]
#[test]
fn a_failed_listing_or_group_is_the_refusal_with_its_call() {
    let j = list(b"ideas", Some(declaration()), &[]);
    let mut d = Data::new();
    d.add(Ask::PrefixChecked {
        prefix: Key::new(b"ideas/".to_vec()),
        answer: ListAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.list: error: cut\n".to_vec(),
        }),
    });
    let r = refused(ctx_core::store::decide_store_list(&j, &d));
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::StoreList,
            code: 2,
            line: b"store.list: error: cut\n".to_vec()
        }
    );
    let d = Data::new();
    let empty = refused(ctx_core::store::decide_store_list(
        &list(b"nope", None, &[]),
        &d,
    ));
    assert_eq!(
        empty.kind,
        RefusalKind::StoreContainerAbsent {
            container: b"nope".to_vec()
        }
    );
    // a batched get answer that arrives cut refuses under the list with the storage's call
    let mut d = Data::new();
    d.add(prefix(
        Key::new(b"ideas/".to_vec()),
        vec![b"ideas/one".to_vec()],
    ));
    d.add(Ask::Group {
        keys: vec![key(b"ideas", b"one")],
        answer: GroupAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.get: error: answer cut\n".to_vec(),
        }),
    });
    let r = refused(ctx_core::store::decide_store_list(&j, &d));
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::StoreGet,
            code: 2,
            line: b"store.get: error: answer cut\n".to_vec()
        }
    );
    assert_eq!(r.code, ERR_STORAGE_READ);
}

// ---------------------------------------------------------------- search

// SC-142 [store-r9]
#[test]
fn the_search_asks_the_stores_own_modes_first_and_refuses_a_mode_it_cannot_answer() {
    let j = search(b"", b"", b"hybrid", false);
    assert_eq!(
        lacked(ctx_core::store::decide_store_search(&j, &Data::new())),
        Lacked::StoreModes
    );
    let mut d = Data::new();
    d.add(modes());
    let r = refused(ctx_core::store::decide_store_search(&j, &d));
    assert_eq!(
        r.kind,
        RefusalKind::StoreModeCannot {
            mode: b"hybrid".to_vec(),
            names: vec![b"exact".to_vec()]
        }
    );
    let fanout = search(b"", b"", b"hybrid", true);
    assert_eq!(
        lacked(ctx_core::store::decide_store_search(&fanout, &d)),
        Lacked::PrefixChecked {
            prefix: Key::new(b"containers/".to_vec())
        }
    );
}

// SC-139 [store-r9, the-engine-r-ha7uc]
// SC-140 [store-r9]
#[test]
fn the_search_reads_the_live_names_and_narrows_then_asks_the_one_search() {
    let j = search(b"ideas", b"", b"exact", false);
    let mut d = Data::new();
    d.add(modes());
    let first = Key::new(b"containers/".to_vec());
    assert_eq!(
        lacked(ctx_core::store::decide_store_search(&j, &d)),
        Lacked::PrefixChecked {
            prefix: first.clone()
        }
    );
    d.add(prefix(
        first,
        vec![b"containers/ideas".to_vec(), b"containers/gone".to_vec()],
    ));
    let keys = vec![
        Key::new(b"containers/ideas".to_vec()),
        Key::new(b"containers/gone".to_vec()),
    ];
    assert_eq!(
        lacked(ctx_core::store::decide_store_search(&j, &d)),
        Lacked::Group { keys: keys.clone() }
    );
    d.add(group(
        keys,
        vec![
            Some(containers_decl()),
            Some(b"state: \"dropped\"\n".to_vec()),
        ],
    ));
    assert_eq!(
        lacked(ctx_core::store::decide_store_search(&j, &d)),
        Lacked::Search {
            mode: b"exact".to_vec(),
            limit: Some(b"0".to_vec()),
            query: b"needle".to_vec()
        }
    );
    d.add(searched(
        b"results.1.key=ideas/one\nresults.1.snippet= a needle\nresults.2.key=gone/x\nresults.2.snippet= dropped\n",
    ));
    planned(ctx_core::store::decide_store_search(&j, &d));
    match answer_of(&Job::StoreSearch(j), &d) {
        Answer::StoreSearched { rows } => {
            assert_eq!(
                rows,
                vec![StoreRow {
                    container: b"ideas".to_vec(),
                    id: b"one".to_vec(),
                    snippet: b"a needle".to_vec()
                }]
            );
        }
        other => panic!("expected the rows, got {other:?}"),
    }
}

// SC-141 [store-r9]
// SC-143 [store-r9]
#[test]
fn the_search_refuses_a_narrowing_word_no_live_container_names() {
    let j = search(b"nope", b"", b"exact", false);
    let mut d = Data::new();
    d.add(modes());
    d.add(prefix(
        Key::new(b"containers/".to_vec()),
        vec![b"containers/ideas".to_vec()],
    ));
    d.add(group(
        vec![Key::new(b"containers/ideas".to_vec())],
        vec![Some(containers_decl())],
    ));
    let r = refused(ctx_core::store::decide_store_search(&j, &d));
    assert_eq!(
        r.kind,
        RefusalKind::StoreNoLiveContainer {
            container: b"nope".to_vec(),
            live: vec![b"ideas".to_vec()]
        }
    );
    let t = search(b"", b"gone", b"exact", false);
    let r = refused(ctx_core::store::decide_store_search(&t, &d));
    assert_eq!(
        r.kind,
        RefusalKind::StoreNoLiveType {
            etype: b"gone".to_vec(),
            live: vec![b"ideas".to_vec()]
        }
    );
}

// SC-144 [store-r9]
#[test]
fn the_search_with_no_live_container_asks_no_search_and_answers_no_rows() {
    let j = search(b"nope", b"", b"exact", true);
    let mut d = Data::new();
    d.add(modes());
    d.add(prefix(
        Key::new(b"containers/".to_vec()),
        vec![b"containers/ideas".to_vec()],
    ));
    d.add(group(
        vec![Key::new(b"containers/ideas".to_vec())],
        vec![Some(containers_decl())],
    ));
    planned(ctx_core::store::decide_store_search(&j, &d));
    match answer_of(&Job::StoreSearch(j), &d) {
        Answer::StoreSearched { rows } => assert!(rows.is_empty()),
        other => panic!("expected no rows, got {other:?}"),
    }
}

// SC-144 [store-r9]
#[test]
fn the_search_zero_hits_answers_no_rows() {
    let j = search(b"ideas", b"", b"exact", false);
    let mut d = Data::new();
    d.add(modes());
    let first = Key::new(b"containers/".to_vec());
    d.add(prefix(first, vec![b"containers/ideas".to_vec()]));
    d.add(group(
        vec![Key::new(b"containers/ideas".to_vec())],
        vec![Some(containers_decl())],
    ));
    assert_eq!(
        lacked(ctx_core::store::decide_store_search(&j, &d)),
        Lacked::Search {
            mode: b"exact".to_vec(),
            limit: Some(b"0".to_vec()),
            query: b"needle".to_vec()
        }
    );
    d.add(searched(b""));
    planned(ctx_core::store::decide_store_search(&j, &d));
    match answer_of(&Job::StoreSearch(j), &d) {
        Answer::StoreSearched { rows } => assert!(rows.is_empty(), "zero hits answer no rows"),
        other => panic!("expected the zero-hit answer, got {other:?}"),
    }
}

#[test]
fn the_search_refuses_a_malformed_answer_and_carries_a_failed_call() {
    let j = search(b"", b"", b"exact", false);
    let mut d = Data::new();
    d.add(modes());
    d.add(prefix(
        Key::new(b"containers/".to_vec()),
        vec![b"containers/ideas".to_vec()],
    ));
    d.add(group(
        vec![Key::new(b"containers/ideas".to_vec())],
        vec![Some(containers_decl())],
    ));
    d.add(Ask::Search {
        mode: b"exact".to_vec(),
        limit: Some(b"0".to_vec()),
        query: b"needle".to_vec(),
        answer: SearchAnswer::Malformed,
    });
    let r = refused(ctx_core::store::decide_store_search(&j, &d));
    assert_eq!(r.kind, RefusalKind::StoreSearchMalformed);
    assert_eq!(r.code, ERR_STORAGE_READ);
    let mut failed = d.clone();
    failed.add(Ask::Search {
        mode: b"exact".to_vec(),
        limit: Some(b"0".to_vec()),
        query: b"needle".to_vec(),
        answer: SearchAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.search: error: no\n".to_vec(),
        }),
    });
    let r = refused(ctx_core::store::decide_store_search(&j, &failed));
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::StoreSearch,
            code: 2,
            line: b"store.search: error: no\n".to_vec()
        }
    );
}

// ---------------------------------------------------------------- the job

#[test]
fn the_three_are_reads_with_their_own_functions_and_no_turn() {
    for (job, function) in [
        (
            Job::StoreGet(get(b"ideas", b"one", None)),
            Function::StoreGet,
        ),
        (
            Job::StoreList(list(b"ideas", None, &[])),
            Function::StoreList,
        ),
        (
            Job::StoreSearch(search(b"", b"", b"exact", false)),
            Function::StoreSearch,
        ),
    ] {
        assert_eq!(job.mode(), Mode::Read);
        assert_eq!(job.function(), function);
        assert_eq!(job.turn_set(), TurnSet::none());
    }
}

fn matches_filters(decl_lines: &[&[u8]], rec: &[u8], filters: &[(&[u8], &[u8])]) -> bool {
    let decl = Decl::parse(decl_lines).expect("the declaration");
    let eff = effective(&decl, rec).expect("the effective record");
    let parsed = parse_record(&eff).expect("the record");
    let wanted: Vec<(Vec<u8>, Vec<u8>)> = filters
        .iter()
        .map(|(f, v)| (f.to_vec(), v.to_vec()))
        .collect();
    parsed.matches(&wanted)
}

fn filter_decl() -> Vec<&'static [u8]> {
    vec![
        b"what: required line",
        b"status: optional line one-of OPEN|DONE default OPEN",
        b"tags: optional line list",
        b"owner: optional line",
    ]
}

// SC-66 [store-r5]
// SC-67 [store-r5]
#[test]
fn filters_match_exact_equality_any_list_item_and_combine_with_and() {
    let rec = b"what: \"one\"\nstatus: \"OPEN\"\ntags: \"a\"\ntags: \"b\"\nref: \"unit#u/task/t\"\nowner: \"me\"\n";
    let decl = filter_decl();
    // exact equality on a line field, in case
    assert!(matches_filters(&decl, rec, &[(b"what", b"one")]));
    assert!(matches_filters(&decl, rec, &[(b"status", b"OPEN")]));
    assert!(!matches_filters(&decl, rec, &[(b"status", b"open")]));
    assert!(!matches_filters(&decl, rec, &[(b"what", b"on")]));
    // a list field matches when any item equals the value, ref included
    assert!(matches_filters(&decl, rec, &[(b"tags", b"b")]));
    assert!(matches_filters(&decl, rec, &[(b"tags", b"a")]));
    assert!(!matches_filters(&decl, rec, &[(b"tags", b"c")]));
    assert!(matches_filters(&decl, rec, &[(b"ref", b"unit#u/task/t")]));
    assert!(!matches_filters(&decl, rec, &[(b"ref", b"unit#u/task/z")]));
    // several filters combine with AND
    assert!(matches_filters(
        &decl,
        rec,
        &[(b"status", b"OPEN"), (b"tags", b"b")]
    ));
    assert!(!matches_filters(
        &decl,
        rec,
        &[(b"status", b"OPEN"), (b"tags", b"c")]
    ));
    assert!(!matches_filters(
        &decl,
        rec,
        &[(b"status", b"DONE"), (b"tags", b"b")]
    ));
    assert!(matches_filters(
        &decl,
        rec,
        &[(b"owner", b"me"), (b"status", b"OPEN")]
    ));
    assert!(!matches_filters(
        &decl,
        rec,
        &[(b"owner", b"she"), (b"status", b"OPEN")]
    ));
}

// SC-68 [store-r5, store-r2]
// SC-30 [store-r7, store-r2, store-r5]
#[test]
fn a_record_without_its_default_matches_the_default_never_stored() {
    let decl = filter_decl();
    let raw = b"what: \"one\"\n";
    let before = raw.to_vec();
    let eff = effective(&Decl::parse(&decl).expect("the declaration"), raw).expect("effective");
    assert_eq!(eff, b"what: \"one\"\nstatus: \"OPEN\"\n");
    // the stored bytes are unchanged and do not carry the default; the effective form matches it
    assert_eq!(raw, before.as_slice());
    assert!(!parse_record(raw)
        .expect("the stored record")
        .matches(&[(b"status".to_vec(), b"OPEN".to_vec())]));
    assert!(matches_filters(&decl, raw, &[(b"status", b"OPEN")]));
    assert!(!matches_filters(&decl, raw, &[(b"status", b"DONE")]));
    assert!(matches_filters(
        &decl,
        raw,
        &[(b"what", b"one"), (b"status", b"OPEN")]
    ));
}
