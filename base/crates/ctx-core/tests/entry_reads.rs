//! The journal's three reads called with data: entry.get, entry.list, and entry.closure decide
//! from a fetched round and answer in the record's data protocol bytes, the entry view's closure
//! fields and the list's item shape included. A fixed journal, no storage and no process.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, Part, ReadCall,
    ReadFailed, Refusal, RefusalKind, TurnSet, Unit,
};
use ctx_core::job::{EntryClosure, EntryList, EntryShow, Job, Mode};
use ctx_core::model::{entry_json, entryitem_json, Art, BlockKind};
use ctx_core::text::q_join;

fn unit() -> Unit {
    Unit::new(b"u").expect("the unit")
}

fn state() -> Vec<u8> {
    b"status: ACTIVE\ncurrent_anchor: A2\nobjective: \"a unit\"\nrepos: []\n".to_vec()
}

const JOURNAL: &str = "@anchor A1 1999-12-01\n\n@entry 1999-12-30-alpha\n  ANCHOR: A1\n  WHAT: \"alpha\"\n  GROUP: g1\n  THREAD: none\n\n@entry 1999-12-30-beta\n  ANCHOR: A1\n  WHAT: \"beta\"\n  THREAD: none\n  CLOSES: 1999-12-30-alpha (done: resolved)\n@anchor A2 1999-12-31\n\n@entry 1999-12-31-gamma\n  ANCHOR: A2\n  WHAT: \"gamma\"\n  GROUP: g1\n  THREAD: none\n";

fn keys() -> Vec<Key> {
    vec![
        Key::unit_part(&unit(), &Part::state()),
        Key::unit_part(&unit(), &Part::journal()),
    ]
}

fn data(journal: &str) -> Data {
    Data::with(vec![Ask::Group {
        keys: keys(),
        answer: GroupAnswer::Keys(vec![Some(state()), Some(journal.as_bytes().to_vec())]),
    }])
}

fn absent() -> Data {
    Data::with(vec![Ask::Group {
        keys: keys(),
        answer: GroupAnswer::Keys(vec![None, None]),
    }])
}

fn journal(journal: &str) -> Art {
    Art::value(true, journal.as_bytes(), Some(BlockKind::Journal))
}

fn show(slug: &[u8]) -> EntryShow {
    EntryShow {
        caller: ctx_core::job::Caller::default(),
        unit: b"u".to_vec(),
        slug: slug.to_vec(),
    }
}

fn list(filters: &[&[u8]]) -> EntryList {
    EntryList {
        caller: ctx_core::job::Caller::default(),
        unit: b"u".to_vec(),
        filters: filters.iter().map(|f| f.to_vec()).collect(),
    }
}

fn closure(slug: &[u8]) -> EntryClosure {
    EntryClosure {
        caller: ctx_core::job::Caller::default(),
        unit: b"u".to_vec(),
        slug: slug.to_vec(),
    }
}

fn refused(d: Decision) -> Refusal {
    match d {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn planned(d: Decision) -> ctx_core::contract::Plan {
    match d {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn lack(d: Decision) -> Lacked {
    match d {
        Decision::Lacked(l) => l,
        other => panic!("expected a lack, got {other:?}"),
    }
}

fn wire(a: Option<Answer>) -> Vec<u8> {
    a.expect("the answer").wire()
}

/// The index of the entry whose slug this is, in the test's fixed journal.
fn at(a: &Art, slug: &[u8]) -> usize {
    a.last_occurrence(slug).expect("the entry")
}

// ---------------------------------------------------------------- the reads' shape

#[test]
fn the_three_reads_are_read_mode_jobs_over_the_unit_they_name() {
    assert_eq!(Job::EntryShow(show(b"x")).mode(), Mode::Read);
    assert_eq!(Job::EntryList(list(&[])).mode(), Mode::Read);
    assert_eq!(Job::EntryClosure(closure(b"x")).mode(), Mode::Read);
    assert_eq!(Job::EntryShow(show(b"x")).function(), Function::EntryGet);
    assert_eq!(Job::EntryList(list(&[])).function(), Function::EntryList);
    assert_eq!(
        Job::EntryClosure(closure(b"x")).function(),
        Function::EntryClosure
    );
    // a read names its unit, so the turn set is the unit; the loop takes nothing for a read
    assert_eq!(
        Job::EntryShow(show(b"x")).turn_set(),
        TurnSet::Units(vec![unit()])
    );
    assert_eq!(
        Job::EntryList(list(&[])).turn_set(),
        TurnSet::Units(vec![unit()])
    );
    assert_eq!(
        Job::EntryClosure(closure(b"x")).turn_set(),
        TurnSet::Units(vec![unit()])
    );
}

// ---------------------------------------------------------------- show

// TC11 [the-record-r20]
// TC12 [the-record-r3, the-record-r4]
// TC57 [the-record-r6]
// E-10b [the-record-r12]
// RF2 [the-record-r14]
// FOLDED-SHOW [the-record-r14, the-record-r4]
// GET-ENTITY-ENTRY [the-record-r-l81i1]
#[test]
fn show_answers_the_entry_with_its_positional_closure() {
    let job = show(b"1999-12-30-alpha");
    let d = data(JOURNAL);
    let p = planned(Job::EntryShow(job.clone()).decide(&d));
    assert!(p.writes.is_empty() && p.hooks.is_empty());
    let a = journal(JOURNAL);
    let want = q_join(&[
        b"{\"unit\":",
        &ctx_core::text::jstr(b"u"),
        b",\"entry\":",
        &entry_json(&a, at(&a, b"1999-12-30-alpha"), true),
        b"}",
    ]);
    let got = wire(Job::EntryShow(job.clone()).answer(&d, &p, &Landing::all()));
    assert_eq!(got, want);
    // one answer, read twice, is the same bytes
    assert_eq!(
        wire(Job::EntryShow(job).answer(&d, &p, &Landing::all())),
        got
    );
}

#[test]
fn show_answers_an_open_entry_with_the_null_closure_fields() {
    let job = show(b"1999-12-31-gamma");
    let d = data(JOURNAL);
    let p = planned(Job::EntryShow(job.clone()).decide(&d));
    let a = journal(JOURNAL);
    let want = q_join(&[
        b"{\"unit\":",
        &ctx_core::text::jstr(b"u"),
        b",\"entry\":",
        &entry_json(&a, at(&a, b"1999-12-31-gamma"), true),
        b"}",
    ]);
    assert_eq!(
        wire(Job::EntryShow(job).answer(&d, &p, &Landing::all())),
        want
    );
    assert!(String::from_utf8_lossy(&want)
        .contains("\"closed\":false,\"closed_by\":null,\"close_reason\":null,\"next\":null"));
}

// TC11 [the-record-r20]
// GET-MISS-ENTRY [the-record-r-l81i1]
// GET-MISS-FINDING [the-record-r-l81i1]
// GET-MISS-LANE-REPORT [the-record-r-l81i1]
// GET-MISS-JOURNAL-ENTRY [the-record-r-l81i1]
// GET-MISS-REPORT-SECTION [the-record-r-l81i1]
// GET-MISS-TASK [the-record-r-l81i1]
// GET-MISS-UNIT [the-record-r-l81i1]
// GET-MISS-SECTION-REPORT-FINDINGS [the-record-r-l81i1]
// GET-MISS-JOURNAL-KL9 [the-record-r-l81i1]
// GET-MISS-JOURNAL-FINDINGS [the-record-r-l81i1]
// GET-MISS-RECIPE-FINDINGS [the-record-r-l81i1]
// GET-MISS-REPORT-ABSENT [the-record-r-l81i1]
// GET-MISS-REPORT-INNER [the-record-r-l81i1]
// GET-MISS-REPORT-NOPE [the-record-r-l81i1]
// GET-MISS-NOSUCH-JOURNAL [the-record-r-l81i1]
// GET-MISS-NOSUCH-JOURNAL-ENTRY [the-record-r-l81i1]
// GET-MISS-NOSUCH-RECIPE [the-record-r-l81i1]
// GET-MISS-NOSUCH-RECIPE-GOAL [the-record-r-l81i1]
// GET-MISS-RLANE-RECIPE [the-record-r-l81i1]
// GET-MISS-RLANE-RECIPE-GOAL [the-record-r-l81i1]
// GET-MISS-RLANE-REPORT-VERDICT [the-record-r-l81i1]
#[test]
fn show_refuses_todays_missing_unit_slug_and_entry() {
    let empty = EntryShow {
        unit: Vec::new(),
        ..show(b"x")
    };
    assert_eq!(
        refused(Job::EntryShow(empty).decide(&Data::new())).kind,
        RefusalKind::MissingUnit
    );
    assert_eq!(
        refused(Job::EntryShow(show(b"")).decide(&Data::new())).kind,
        RefusalKind::MissingEntrySlug
    );
    let bad = EntryShow {
        unit: b"bad unit".to_vec(),
        ..show(b"x")
    };
    assert_eq!(
        refused(Job::EntryShow(bad).decide(&Data::new())).kind,
        RefusalKind::MalformedUnit {
            unit: b"bad unit".to_vec()
        }
    );
    assert_eq!(
        refused(Job::EntryShow(show(b"x")).decide(&absent())).kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
    assert_eq!(
        refused(Job::EntryShow(show(b"1999-12-30-absent")).decide(&data(JOURNAL))).kind,
        RefusalKind::EntryNotFound {
            slug: b"1999-12-30-absent".to_vec(),
            unit: b"u".to_vec()
        }
    );
}

#[test]
fn a_failed_group_read_is_a_refusal_and_the_smaller_asks_are_read() {
    // round one: no answer at all reads as the whole group asked
    assert_eq!(
        lack(Job::EntryShow(show(b"x")).decide(&Data::new())),
        Lacked::Group { keys: keys() }
    );
    // the group failed: the state alone is asked next
    let failed = Ask::Group {
        keys: keys(),
        answer: GroupAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.get: error: gone (ERR_STORAGE_READ)\n".to_vec(),
        }),
    };
    assert_eq!(
        lack(Job::EntryShow(show(b"x")).decide(&Data::with(vec![failed.clone()]))),
        Lacked::Group {
            keys: vec![keys()[0].clone()]
        }
    );
    // the state answered absent: the unit is not found and no part is read
    let absent_state = Data::with(vec![
        failed.clone(),
        Ask::Group {
            keys: vec![keys()[0].clone()],
            answer: GroupAnswer::Keys(vec![None]),
        },
    ]);
    assert_eq!(
        refused(Job::EntryShow(show(b"x")).decide(&absent_state)).kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
    // the state read but the journal's own read failing is a storage refusal carrying its code
    let journal_failed = Data::with(vec![
        failed,
        Ask::Group {
            keys: vec![keys()[0].clone()],
            answer: GroupAnswer::Keys(vec![Some(state())]),
        },
        Ask::Group {
            keys: vec![keys()[1].clone()],
            answer: GroupAnswer::Failed(ReadFailed {
                code: 126,
                line: b"store.get: error: gone (ERR_STORAGE_READ)\n".to_vec(),
            }),
        },
    ]);
    let r = refused(Job::EntryShow(show(b"x")).decide(&journal_failed));
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: 126,
            line: b"store.get: error: gone (ERR_STORAGE_READ)\n".to_vec()
        }
    );
}

// ---------------------------------------------------------------- list

// TC12 [the-record-r3, the-record-r4]
// FOLDED-LIST-CLOSURE [the-record-r4]
// LR-33 [the-record-r-ep8la]
#[test]
fn list_answers_every_occurrence_in_journal_order() {
    let job = list(&[]);
    let d = data(JOURNAL);
    let p = planned(Job::EntryList(job.clone()).decide(&d));
    assert!(p.writes.is_empty() && p.hooks.is_empty());
    let a = journal(JOURNAL);
    let mut rows = vec![b'['];
    for it in a.items.iter() {
        if it.kind() != ctx_core::model::Kind::Entry {
            continue;
        }
        if rows.len() > 1 {
            rows.push(b',');
        }
        rows.extend_from_slice(&entryitem_json(it));
    }
    rows.push(b']');
    let want = q_join(&[
        b"{\"unit\":",
        &ctx_core::text::jstr(b"u"),
        b",\"entries\":",
        &rows,
        b"}",
    ]);
    let got = wire(Job::EntryList(job.clone()).answer(&d, &p, &Landing::all()));
    assert_eq!(got, want);
    assert!(String::from_utf8_lossy(&got).contains(
        "\"slug\":\"1999-12-30-alpha\",\"occurrence\":1,\"anchor\":\"A1\",\"what\":\"alpha\",\"group\":\"g1\",\"rhythm\":null"
    ));
    assert_eq!(
        wire(Job::EntryList(job).answer(&d, &p, &Landing::all())),
        got
    );
    // a stamped entry carries its rhythm after its group; an unstamped one stays null
    let stamped = "@anchor A1 1999-12-01\n\n@entry 1999-12-30-stamped\n  ANCHOR: A1\n  WHAT: \"stamped\"\n  GROUP: g1\n  RHYTHM: probe 2 CLOSE\n  THREAD: none\n\n@entry 1999-12-30-plain\n  ANCHOR: A1\n  WHAT: \"plain\"\n  THREAD: none\n";
    let job = list(&[]);
    let d = data(stamped);
    let p = planned(Job::EntryList(job.clone()).decide(&d));
    let body = wire(Job::EntryList(job).answer(&d, &p, &Landing::all()));
    let text = String::from_utf8_lossy(&body).to_string();
    assert!(
        text.contains(
            "\"slug\":\"1999-12-30-stamped\",\"occurrence\":1,\"anchor\":\"A1\",\"what\":\"stamped\",\"group\":\"g1\",\"rhythm\":\"probe 2 CLOSE\""
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "\"slug\":\"1999-12-30-plain\",\"occurrence\":1,\"anchor\":\"A1\",\"what\":\"plain\",\"group\":null,\"rhythm\":null"
        ),
        "{text}"
    );
}

// TC37 [the-record-r11]
// X-n [the-record-r11]
#[test]
fn list_filters_by_anchor_and_group_and_the_last_filter_wins() {
    let cases: [(&[&[u8]], &[&str]); 4] = [
        (&[b"--group=g1"], &["1999-12-30-alpha", "1999-12-31-gamma"]),
        (&[b"--group=g2"], &[]),
        (&[b"--anchor=A1"], &["1999-12-30-alpha", "1999-12-30-beta"]),
        (
            &[b"--group=g2", b"--group=g1"],
            &["1999-12-30-alpha", "1999-12-31-gamma"],
        ),
    ];
    for (filters, want) in cases {
        let job = list(filters);
        let d = data(JOURNAL);
        let p = planned(Job::EntryList(job.clone()).decide(&d));
        let body = wire(Job::EntryList(job).answer(&d, &p, &Landing::all()));
        let text = String::from_utf8_lossy(&body);
        let mut found: Vec<&str> = Vec::new();
        for slug in ["1999-12-30-alpha", "1999-12-30-beta", "1999-12-31-gamma"] {
            if text.contains(slug) {
                found.push(slug);
            }
        }
        assert_eq!(found, want, "filters {:?}", filters);
    }
}

#[test]
fn list_refuses_todays_filter_tokens_after_the_read() {
    let cases: [(&[u8], RefusalKind); 5] = [
        (
            b"--anchor=",
            RefusalKind::UnknownOption {
                argument: b"--anchor=".to_vec(),
            },
        ),
        (
            b"--anchor=x",
            RefusalKind::UnknownOption {
                argument: b"--anchor=x".to_vec(),
            },
        ),
        (
            b"--json",
            RefusalKind::UnknownOption {
                argument: b"--json".to_vec(),
            },
        ),
        (
            b"stray",
            RefusalKind::UnknownOption {
                argument: b"stray".to_vec(),
            },
        ),
        (
            b"--group=bad group",
            RefusalKind::MalformedGroup {
                argument: b"--group=bad group".to_vec(),
            },
        ),
    ];
    for (filter, kind) in cases {
        let job = list(&[filter]);
        let r = refused(Job::EntryList(job).decide(&data(JOURNAL)));
        assert_eq!(r.function, Function::EntryList);
        assert_eq!(r.kind, kind);
    }
    // the read comes first: an absent unit refuses before any filter is read
    assert_eq!(
        refused(Job::EntryList(list(&[b"--anchor=x"])).decide(&absent())).kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
    // an empty unit is malformed, as the old list read it (no missing-unit check on this verb)
    let empty = EntryList {
        unit: Vec::new(),
        ..list(&[])
    };
    assert_eq!(
        refused(Job::EntryList(empty).decide(&Data::new())).kind,
        RefusalKind::MalformedUnit { unit: Vec::new() }
    );
}

// ---------------------------------------------------------------- closure

// TC68 [the-record-r4]
// N-a [the-record-r4]
// FOLDED-LIST-CLOSURE [the-record-r4]
#[test]
fn closure_answers_the_last_occurrence_and_every_later_closer() {
    let job = closure(b"1999-12-30-alpha");
    let d = data(JOURNAL);
    let p = planned(Job::EntryClosure(job.clone()).decide(&d));
    assert!(p.writes.is_empty() && p.hooks.is_empty());
    let a = journal(JOURNAL);
    let beta = at(&a, b"1999-12-30-beta");
    let want = q_join(&[
        b"{\"unit\":\"u\",\"slug\":\"1999-12-30-alpha\",\"occurrence\":1,\"closed\":true,\"closers\":[{\"by\":\"1999-12-30-beta\",\"by_anchor\":\"A1\",\"closer\":",
        &ctx_core::model::closer_json(&a.items[beta].closers[0]),
        b"}]}",
    ]);
    let got = wire(Job::EntryClosure(job.clone()).answer(&d, &p, &Landing::all()));
    assert_eq!(got, want);
    assert_eq!(
        wire(Job::EntryClosure(job).answer(&d, &p, &Landing::all())),
        got
    );
    // a second later closer of the same target is answered beside the first
    let two = format!(
        "{JOURNAL}\n@entry 1999-12-31-delta\n  ANCHOR: A2\n  WHAT: \"second closer\"\n  THREAD: none\n  CLOSES: 1999-12-30-alpha (folded: again)\n"
    );
    let d2 = data(&two);
    let job = closure(b"1999-12-30-alpha");
    let p2 = planned(Job::EntryClosure(job.clone()).decide(&d2));
    let body = wire(Job::EntryClosure(job).answer(&d2, &p2, &Landing::all()));
    let text = String::from_utf8_lossy(&body).to_string();
    assert_eq!(text.matches("\"by\":").count(), 2, "{text}");
    assert!(text.contains("\"by\":\"1999-12-30-beta\""), "{text}");
    assert!(text.contains("\"by\":\"1999-12-31-delta\""), "{text}");
}

// TC57 [the-record-r6]
// S1-e [the-record-r6]
#[test]
fn show_reads_the_last_occurrence_of_a_legacy_repeated_slug() {
    let journal = "@anchor A1 1999-12-01\n\n@entry 1999-12-30-dup\n  ANCHOR: A1\n  WHAT: \"first\"\n  THREAD: none\n\n@entry 1999-12-30-dup\n  ANCHOR: A1\n  WHAT: \"second\"\n  THREAD: none\n";
    let job = show(b"1999-12-30-dup");
    let d = data(journal);
    let p = planned(Job::EntryShow(job.clone()).decide(&d));
    let body = wire(Job::EntryShow(job).answer(&d, &p, &Landing::all()));
    let text = String::from_utf8_lossy(&body).to_string();
    assert!(
        text.contains("\"slug\":\"1999-12-30-dup\",\"occurrence\":2"),
        "{text}"
    );
    assert!(text.contains("\"what\":\"second\""), "{text}");
    assert!(!text.contains("\"what\":\"first\""), "{text}");
}

// TC68 [the-record-r4]
#[test]
fn closure_answers_an_open_entry_and_refuses_a_missing_one() {
    let job = closure(b"1999-12-31-gamma");
    let d = data(JOURNAL);
    let p = planned(Job::EntryClosure(job.clone()).decide(&d));
    assert_eq!(
        wire(Job::EntryClosure(job).answer(&d, &p, &Landing::all())),
        b"{\"unit\":\"u\",\"slug\":\"1999-12-31-gamma\",\"occurrence\":1,\"closed\":false,\"closers\":[]}".to_vec()
    );
    assert_eq!(
        refused(Job::EntryClosure(closure(b"1999-12-30-absent")).decide(&data(JOURNAL))).kind,
        RefusalKind::EntryNotFound {
            slug: b"1999-12-30-absent".to_vec(),
            unit: b"u".to_vec()
        }
    );
}

#[test]
fn closure_reads_a_closer_without_an_anchor_as_an_empty_one() {
    let legacy = "@anchor A1 1999-12-01\n\n@entry 1999-12-30-plain\n  WHAT: \"plain\"\n  THREAD: none\n\n@entry 1999-12-30-legacy\n  WHAT: \"a legacy closer\"\n  THREAD: none\n  CLOSES: 1999-12-30-plain (bound: no anchor slot)\n";
    let job = closure(b"1999-12-30-plain");
    let d = data(legacy);
    let p = planned(Job::EntryClosure(job.clone()).decide(&d));
    let body = wire(Job::EntryClosure(job).answer(&d, &p, &Landing::all()));
    assert!(
        String::from_utf8_lossy(&body).contains("\"by\":\"1999-12-30-legacy\",\"by_anchor\":\"\"")
    );
}

// ---------------------------------------------------------------- the landing

#[test]
fn a_landing_that_did_not_happen_answers_nothing() {
    let job = show(b"1999-12-30-alpha");
    let d = data(JOURNAL);
    let p = planned(Job::EntryShow(job.clone()).decide(&d));
    let refused_landing = Landing {
        writes: ctx_core::contract::Landed::NotAtAll {
            refusal: Refusal::new(
                Function::EntryGet,
                ctx_core::contract::ERR_STORAGE_WRITE,
                RefusalKind::LandingFailed {
                    line: b"store.batch: error: gone\n".to_vec(),
                },
            ),
        },
        upkeep: None,
        notice: None,
    };
    assert!(Job::EntryShow(job)
        .answer(&d, &p, &refused_landing)
        .is_none());
}
