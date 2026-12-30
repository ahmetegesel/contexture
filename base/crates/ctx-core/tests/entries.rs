//! The journal's write called with data: the decision's plan of the whole journal, the refusals
//! of the entry's fields and closers, the rhythm question and its gate, the data door's stored
//! rhythm and given slug, and the answer's wire bytes. A fixed date and seed, no storage and no
//! process.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Field, Function, GroupAnswer, Lacked, Landing, ReadCall,
    ReadFailed, ReadFailure, Refusal, RefusalKind, RhythmAnswer, RhythmStep, TurnSet, Unit,
    ERR_STORAGE_READ,
};
use ctx_core::job::{CloserSpec, Closers, Job, Listed, RawCloser, Record, Refs, Rhythm};
use ctx_core::model::{entry_json, Art, BlockKind, Closer, Kind};
use ctx_core::text::{jstr, q_join};

const DATE: &str = "1999-12-31";

fn unit() -> Unit {
    Unit::new(b"u").expect("the unit")
}

fn state(status: &str, anchor: &str) -> Vec<u8> {
    format!("status: {status}\ncurrent_anchor: {anchor}\nobjective: \"a unit\"\nrepos: []\n")
        .into_bytes()
}

const EMPTY_JOURNAL: &str = "@anchor A1 1999-12-01\n";

const JOURNAL: &str = "@anchor A1 1999-12-01\n\n@entry 1999-12-30-earlier\n  ANCHOR: A1\n  WHAT: \"earlier\"\n  THREAD: none\n\n@entry 1999-12-30-flagged\n  ANCHOR: A1\n  WHAT: \"a flag\"\n  THREAD: none\n  KNOWLEDGE: true\n";

fn group(state: Option<Vec<u8>>, journal: Option<Vec<u8>>) -> Ask {
    Ask::Group {
        keys: vec![
            ctx_core::contract::Key::unit_part(&unit(), &ctx_core::contract::Part::state()),
            ctx_core::contract::Key::unit_part(&unit(), &ctx_core::contract::Part::journal()),
        ],
        answer: GroupAnswer::Keys(vec![state, journal]),
    }
}

fn data(status: &str, anchor: &str, journal: &str) -> Data {
    Data::with(vec![group(
        Some(state(status, anchor)),
        Some(journal.as_bytes().to_vec()),
    )])
}

fn absent() -> Data {
    Data::with(vec![group(None, None)])
}

fn record() -> Record {
    Record {
        caller: ctx_core::job::Caller::default(),
        unit: b"u".to_vec(),
        what: Some(b"the what".to_vec()),
        group: None,
        thread: Some(b"none".to_vec()),
        rhythm: None,
        knowledge: Some(b"false".to_vec()),
        refs: Some(Refs::Handed(Vec::new())),
        closers: Closers::Handed(Vec::new()),
        slug: Some(b"1999-12-31-run".to_vec()),
        date: Some(DATE.as_bytes().to_vec()),
        epoch: Some(b"1790000000".to_vec()),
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

fn journal_of(plan: &ctx_core::contract::Plan) -> Vec<u8> {
    plan.put(&ctx_core::contract::Key::unit_part(
        &unit(),
        &ctx_core::contract::Part::journal(),
    ))
    .expect("the journal's write")
    .to_vec()
}

fn wire(a: Option<Answer>) -> Vec<u8> {
    a.expect("the answer").wire()
}

fn rhythm_data(steps: &[(u64, &str, &str)]) -> Data {
    let mut d = data("ACTIVE", "A2", EMPTY_JOURNAL);
    d.add(Ask::Rhythm {
        name: b"probe".to_vec(),
        answer: Ok(RhythmAnswer::Steps {
            declared: b"probe".to_vec(),
            steps: steps
                .iter()
                .map(|(step, gate, outcome)| RhythmStep {
                    step: *step,
                    gate: gate.as_bytes().to_vec(),
                    outcome: outcome.as_bytes().to_vec(),
                })
                .collect(),
        }),
    });
    d
}

fn closer() -> Closer {
    Closer {
        kind: b"CLOSES".to_vec(),
        targets: vec![b"1999-12-30-earlier".to_vec()],
        verdict: Some(b"done".to_vec()),
        reason: Some(b"resolved".to_vec()),
        ..Default::default()
    }
}

// ---------------------------------------------------------------- the append

// TC10 [the-record-r3]
// TC27 [the-record-r3, the-record-r4, the-record-r5]
// TC61 [the-record-r20]
// E-10 [the-engine-r16]
// E-9 [the-engine-r16]
// STORAGE-FAULT-REFUSAL-LINE [the-engine-r21]
// STORAGE-FAULT-BATCH-NOTHING [the-engine-r21]
// STORAGE-FAULT-BATCH-FOREIGN [the-engine-r21]
#[test]
fn record_decides_one_put_of_the_whole_journal_and_answers_the_entry() {
    let job = record();
    let d = data("ACTIVE", "A2", EMPTY_JOURNAL);
    let p = planned(Job::Record(job.clone()).decide(&d));
    assert_eq!(Job::Record(job.clone()).function(), Function::EntryRecord);
    assert_eq!(
        Job::Record(job.clone()).turn_set(),
        TurnSet::Units(vec![unit()])
    );
    assert_eq!(p.writes.len(), 1);
    assert!(p.hooks.is_empty());
    let want = "@anchor A1 1999-12-01\n\n@entry 1999-12-31-run\n  ANCHOR: A2\n  WHAT: \"the what\"\n  THREAD: none\n";
    assert_eq!(String::from_utf8_lossy(&journal_of(&p)), want);
    let journal = Art::value(true, &journal_of(&p), Some(BlockKind::Journal));
    let at = journal.items.len() - 1;
    let want_wire = q_join(&[
        b"{\"unit\":",
        &jstr(b"u"),
        b",\"entry\":",
        &entry_json(&journal, at, false),
        b"}",
    ]);
    let got = wire(Job::Record(job.clone()).answer(&d, &p, &Landing::all()));
    assert_eq!(got, want_wire);
    let answered = String::from_utf8_lossy(&got);
    assert!(
        answered.contains("\"slug\":\"1999-12-31-run\""),
        "{answered}"
    );
    assert!(answered.contains("\"anchor\":\"A2\""), "{answered}");
    assert!(answered.contains("\"refs\":[]"), "{answered}");
    // one answer, read twice, is the same bytes
    assert_eq!(wire(Job::Record(job).answer(&d, &p, &Landing::all())), got);
}

// UP-f [the-record-r14]
// TC61 [the-record-r20]
// E-10b [the-record-r12]
// RF2 [the-record-r14]
#[test]
fn record_appends_the_fields_in_todays_order() {
    let job = Record {
        what: Some(b"a what".to_vec()),
        group: Some(b"g".to_vec()),
        refs: Some(Refs::Handed(vec![b"file#./README".to_vec()])),
        knowledge: Some(b"true".to_vec()),
        closers: Closers::Handed(vec![CloserSpec {
            kind: b"CLOSES".to_vec(),
            targets: vec![b"1999-12-30-earlier".to_vec()],
            verdict: Some(b"folded".to_vec()),
            reason: Some(b"into the fold".to_vec()),
            ..Default::default()
        }]),
        ..record()
    };
    let d = Data::with(vec![
        group(
            Some(state("ACTIVE", "A2")),
            Some(JOURNAL.as_bytes().to_vec()),
        ),
        Ask::Address {
            address: ctx_core::contract::Ref::new(b"file#./README").expect("the ref"),
            answer: Ok(ctx_core::contract::AddressOutcome::Seen),
        },
    ]);
    let p = planned(Job::Record(job).decide(&d));
    let want = format!(
        "{JOURNAL}\n@entry 1999-12-31-run\n  ANCHOR: A2\n  WHAT: \"a what\"\n  GROUP: g\n  THREAD: none\n  REF: \"file#./README\"\n  CLOSES: 1999-12-30-earlier (folded: into the fold)\n  KNOWLEDGE: true\n"
    );
    assert_eq!(String::from_utf8_lossy(&journal_of(&p)), want);
    let art = Art::value(true, &journal_of(&p), Some(BlockKind::Journal));
    let at = art.last_occurrence(b"1999-12-31-run").expect("the entry");
    let json = String::from_utf8_lossy(&entry_json(&art, at, true)).to_string();
    assert!(
        json.contains("\"thread\":\"none\",\"legacy_status\":null,\"refs\":[\"file#./README\"]"),
        "{json}"
    );
    // a 2000-byte one-line WHAT round-trips byte for byte
    let long = vec![b'x'; 2000];
    let long_job = Record {
        what: Some(long.clone()),
        slug: Some(b"1999-12-31-long".to_vec()),
        ..record()
    };
    let lp = planned(Job::Record(long_job).decide(&data("ACTIVE", "A2", EMPTY_JOURNAL)));
    let long_bytes = journal_of(&lp);
    let long_text = String::from_utf8_lossy(&long_bytes).to_string();
    assert!(
        long_text.contains(&format!("  WHAT: \"{}\"\n", String::from_utf8_lossy(&long))),
        "the long WHAT stays one line"
    );
    let long_art = Art::value(true, &long_bytes, Some(BlockKind::Journal));
    let long_at = long_art
        .last_occurrence(b"1999-12-31-long")
        .expect("the long entry");
    let long_json = String::from_utf8_lossy(&entry_json(&long_art, long_at, true)).to_string();
    assert!(
        long_json.contains(&format!("\"what\":\"{}\"", String::from_utf8_lossy(&long))),
        "the long WHAT reads back byte for byte"
    );
}

// ---------------------------------------------------------------- the rhythm

// RH [the-record-r-ep8la]
// LR-32 [the-record-r-ep8la]
#[test]
fn record_asks_the_rhythm_then_plans_and_answers_the_next_gate() {
    let job = Record {
        rhythm: Some(Rhythm::Stamped(b"probe 1 OPEN".to_vec())),
        ..record()
    };
    let d = data("ACTIVE", "A2", EMPTY_JOURNAL);
    assert_eq!(
        lack(Job::Record(job.clone()).decide(&d)),
        Lacked::Rhythm {
            name: b"probe".to_vec()
        }
    );
    let d = rhythm_data(&[(1, "OPEN", "open it"), (2, "CLOSE", "close it")]);
    let p = planned(Job::Record(job.clone()).decide(&d));
    let Answer::Recorded { rhythm, .. } = Job::Record(job.clone())
        .answer(&d, &p, &Landing::all())
        .expect("the answer")
    else {
        panic!("expected the record's answer");
    };
    let gate = rhythm.expect("the gate");
    assert_eq!(gate.name, b"probe".to_vec());
    assert_eq!(gate.step, b"1".to_vec());
    assert_eq!(gate.gate, b"OPEN".to_vec());
    let next = gate.next.expect("the next gate");
    assert_eq!(
        (next.step, next.gate, next.outcome),
        (2, b"CLOSE".to_vec(), b"close it".to_vec())
    );
    // the last step answers its last gate
    let job = Record {
        rhythm: Some(Rhythm::Stamped(b"probe 2 CLOSE".to_vec())),
        ..record()
    };
    let p = planned(Job::Record(job.clone()).decide(&d));
    let Answer::Recorded { rhythm, .. } = Job::Record(job)
        .answer(&d, &p, &Landing::all())
        .expect("the answer")
    else {
        panic!("expected the record's answer");
    };
    assert!(rhythm.expect("the gate").next.is_none());
}

// RH [the-record-r-ep8la]
// LR-34 [the-record-r-ep8la]
#[test]
fn record_refuses_the_rhythm_values_todays_stamp_check_refused() {
    let cases: [(&[u8], RefusalKind); 4] = [
        (
            b"probe",
            RefusalKind::RhythmMalformed {
                value: b"probe".to_vec(),
            },
        ),
        (
            b"p.b 1 OPEN",
            RefusalKind::RhythmNameMalformed {
                name: b"p.b".to_vec(),
            },
        ),
        (
            b"probe x OPEN",
            RefusalKind::RhythmStepMalformed {
                step: b"x".to_vec(),
            },
        ),
        (
            b"probe 1 open",
            RefusalKind::RhythmGateMalformed {
                gate: b"open".to_vec(),
            },
        ),
    ];
    for (value, kind) in cases {
        let job = Record {
            rhythm: Some(Rhythm::Stamped(value.to_vec())),
            ..record()
        };
        let r = refused(Job::Record(job).decide(&Data::new()));
        assert_eq!(r.kind, kind);
    }
    let job = Record {
        rhythm: Some(Rhythm::Stamped(b"nosuch 1 OPEN".to_vec())),
        ..record()
    };
    let mut d = data("ACTIVE", "A2", EMPTY_JOURNAL);
    d.add(Ask::Rhythm {
        name: b"nosuch".to_vec(),
        answer: Ok(RhythmAnswer::Missing),
    });
    assert_eq!(
        refused(Job::Record(job).decide(&d)).kind,
        RefusalKind::NoSuchRhythm {
            name: b"nosuch".to_vec()
        }
    );
    let job = Record {
        rhythm: Some(Rhythm::Stamped(b"b 1 X".to_vec())),
        ..record()
    };
    let mut d = data("ACTIVE", "A2", EMPTY_JOURNAL);
    d.add(Ask::Rhythm {
        name: b"b".to_vec(),
        answer: Ok(RhythmAnswer::Steps {
            declared: b"beta".to_vec(),
            steps: vec![RhythmStep {
                step: 1,
                gate: b"X".to_vec(),
                outcome: Vec::new(),
            }],
        }),
    });
    assert_eq!(
        refused(Job::Record(job).decide(&d)).kind,
        RefusalKind::RhythmDeclares {
            name: b"b".to_vec(),
            declared: b"beta".to_vec()
        }
    );
    let job = Record {
        rhythm: Some(Rhythm::Stamped(b"probe 9 OPEN".to_vec())),
        ..record()
    };
    let d = rhythm_data(&[(1, "OPEN", "open it")]);
    assert_eq!(
        refused(Job::Record(job).decide(&d)).kind,
        RefusalKind::RhythmStepMissing {
            step: b"9".to_vec(),
            name: b"probe".to_vec()
        }
    );
    let job = Record {
        rhythm: Some(Rhythm::Stamped(b"probe 1 WRONG".to_vec())),
        ..record()
    };
    assert_eq!(
        refused(Job::Record(job).decide(&d)).kind,
        RefusalKind::RhythmStepGate {
            step: b"1".to_vec(),
            name: b"probe".to_vec(),
            reads: b"OPEN".to_vec(),
            gate: b"WRONG".to_vec()
        }
    );
}

// LR-32 [the-record-r-ep8la]
#[test]
fn a_plain_record_answers_no_rhythm_gate_and_stores_no_stamp() {
    let job = record();
    let d = data("ACTIVE", "A2", EMPTY_JOURNAL);
    let p = planned(Job::Record(job.clone()).decide(&d));
    let text = String::from_utf8_lossy(&journal_of(&p)).to_string();
    assert!(text.contains("  WHAT: \"the what\"\n"), "{text}");
    assert!(
        !text.contains("RHYTHM:"),
        "a plain record stores no stamp: {text}"
    );
    let Answer::Recorded { rhythm, .. } = Job::Record(job)
        .answer(&d, &p, &Landing::all())
        .expect("the answer")
    else {
        panic!("expected the record's answer");
    };
    assert!(
        rhythm.is_none(),
        "a record without --rhythm answers no gate"
    );
}

/// The door's rhythm value is stored unchecked: no lack, no gate, the bytes as given.
#[test]
fn a_stored_rhythm_is_not_checked_and_answers_no_gate() {
    let job = Record {
        rhythm: Some(Rhythm::Stored(b"whatever this is".to_vec())),
        ..record()
    };
    let d = data("ACTIVE", "A2", EMPTY_JOURNAL);
    let p = planned(Job::Record(job.clone()).decide(&d));
    assert!(String::from_utf8_lossy(&journal_of(&p)).contains("  RHYTHM: whatever this is\n"));
    let Answer::Recorded { rhythm, .. } = Job::Record(job)
        .answer(&d, &p, &Landing::all())
        .expect("the answer")
    else {
        panic!("expected the record's answer");
    };
    assert!(rhythm.is_none());
}

// ---------------------------------------------------------------- the entry's checks

// TC52 [the-record-r9, the-record-r11]
// TC26 [the-record-r6, the-record-r11]
// TC57 [the-record-r6]
// TC59 [the-record-r6, the-record-r11]
// TC78 [the-engine-r18]
// TC81 [the-record-r-9rk9q]
// TC82 [the-record-r4, the-record-r-9rk9q]
// TC83 [the-record-r-9rk9q]
// TC84 [the-record-r-9rk9q]
// TC86 [the-record-r-9rk9q]
// TC21 [the-record-r5, the-record-r9]
// S1-d [the-record-r6, the-record-r11]
// X-i [the-record-r6, the-record-r11]
// C-E3-5-FLAGGED-DONE [the-record-r-9rk9q]
// C-E3-5-FLAGGED-DROPPED [the-record-r-9rk9q]
// C-E3-5-FLAGGED-SUPERSEDED [the-record-r-9rk9q]
// C-E3-5-FLAGGED-FOLDED [the-record-r-9rk9q]
// C-E3-5-LATER-CLOSER-LINE [the-record-r-9rk9q]
// C-E3-5-HARVEST-ENTRY-REF [the-record-r-9rk9q]
// C-E3-5-HARVEST-NO-REF-UNFLAGGED [the-record-r-9rk9q]
// C-E3-5-HARVEST-NO-REF-FLAGGED [the-record-r-9rk9q]
#[test]
fn record_refuses_todays_entry_and_unit_rules() {
    let job = record();
    let mut empty = job.clone();
    empty.unit = Vec::new();
    assert_eq!(
        refused(Job::Record(empty).decide(&absent())).kind,
        RefusalKind::MissingUnit
    );
    let mut no_unit = job.clone();
    no_unit.unit = b"bad unit".to_vec();
    assert_eq!(
        refused(Job::Record(no_unit).decide(&Data::new())).kind,
        RefusalKind::MalformedUnit {
            unit: b"bad unit".to_vec()
        }
    );
    let missing = Job::Record(job.clone()).decide(&absent());
    assert_eq!(
        refused(missing).kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
    let closed = data("CLOSED", "A2", EMPTY_JOURNAL);
    assert_eq!(
        refused(Job::Record(job.clone()).decide(&closed)).kind,
        RefusalKind::UnitClosed {
            unit: b"u".to_vec()
        }
    );
    let bad_anchor = data("ACTIVE", "Ax", EMPTY_JOURNAL);
    assert_eq!(
        refused(Job::Record(job.clone()).decide(&bad_anchor)).kind,
        RefusalKind::AnchorMalformed {
            anchor: b"Ax".to_vec()
        }
    );
    let mut duplicate = job.clone();
    duplicate.slug = Some(b"1999-12-30-earlier".to_vec());
    let d = data("ACTIVE", "A2", JOURNAL);
    assert_eq!(
        refused(Job::Record(duplicate).decide(&d)).kind,
        RefusalKind::EntryExists {
            slug: b"1999-12-30-earlier".to_vec(),
            unit: b"u".to_vec()
        }
    );
    let mut bad_slug = job.clone();
    bad_slug.slug = Some(b"bad slug".to_vec());
    assert_eq!(
        refused(Job::Record(bad_slug).decide(&d)).kind,
        RefusalKind::MalformedEntrySlug {
            slug: b"bad slug".to_vec()
        }
    );
    let mut bad_knowledge = job.clone();
    bad_knowledge.knowledge = Some(b"yes".to_vec());
    assert_eq!(
        refused(Job::Record(bad_knowledge).decide(&d)).kind,
        RefusalKind::KnowledgeValue
    );
    let mut no_what = job.clone();
    no_what.what = None;
    assert_eq!(
        refused(Job::Record(no_what).decide(&d)).kind,
        RefusalKind::MissingPayloadKey {
            key: b"what".to_vec()
        }
    );
    // a later closer line naming a live flagged target refuses the whole entry
    let mut flagged = closer();
    flagged.targets = vec![b"1999-12-30-flagged".to_vec()];
    let two_lines = Record {
        closers: Closers::Handed(vec![closer(), flagged]),
        ..record()
    };
    assert_eq!(
        refused(Job::Record(two_lines).decide(&d)).kind,
        RefusalKind::CloserFlagged {
            target: b"1999-12-30-flagged".to_vec(),
            verdict: b"done".to_vec(),
        }
    );
}

// TC59 [the-record-r6, the-record-r11]
// E-9 [the-engine-r16]
#[test]
fn record_generates_the_slug_from_the_handed_date_and_epoch() {
    let mut job = record();
    job.slug = None;
    job.date = Some(DATE.as_bytes().to_vec());
    job.epoch = Some(b"1790000000".to_vec());
    let d = data("ACTIVE", "A2", EMPTY_JOURNAL);
    let p = planned(Job::Record(job.clone()).decide(&d));
    let generated = String::from_utf8_lossy(&journal_of(&p)).to_string();
    assert!(generated.contains("@entry 1999-12-31-event-1790000000\n"));
    assert!(generated.contains("  ANCHOR: A2\n"), "{generated}");
    // a held slug takes its -1 suffix
    let d = data(
        "ACTIVE",
        "A2",
        "@anchor A1 1999-12-01\n\n@entry 1999-12-31-event-1790000000\n  ANCHOR: A2\n  WHAT: \"held\"\n  THREAD: none\n",
    );
    let p = planned(Job::Record(job.clone()).decide(&d));
    assert!(
        String::from_utf8_lossy(&journal_of(&p)).contains("@entry 1999-12-31-event-1790000000-1\n")
    );
    let mut no_date = job.clone();
    no_date.date = None;
    assert_eq!(
        refused(Job::Record(no_date).decide(&data("ACTIVE", "A2", EMPTY_JOURNAL))).kind,
        RefusalKind::MissingPayloadKey {
            key: b"date".to_vec()
        }
    );
    let mut bad_date = job.clone();
    bad_date.date = Some(b"31-12-1999".to_vec());
    assert_eq!(
        refused(Job::Record(bad_date).decide(&data("ACTIVE", "A2", EMPTY_JOURNAL))).kind,
        RefusalKind::DateMalformed
    );
    let mut bad_epoch = job;
    bad_epoch.epoch = Some(b"x".to_vec());
    assert_eq!(
        refused(Job::Record(bad_epoch).decide(&data("ACTIVE", "A2", EMPTY_JOURNAL))).kind,
        RefusalKind::EpochMalformed
    );
}

#[test]
fn record_asks_each_refs_address_before_its_checks() {
    // the command line hands its refs already walked: no owner question is asked again
    let handed = Record {
        refs: Some(Refs::Handed(vec![b"file#./README".to_vec()])),
        ..record()
    };
    let p = planned(Job::Record(handed).decide(&data("ACTIVE", "A2", EMPTY_JOURNAL)));
    assert!(String::from_utf8_lossy(&journal_of(&p)).contains("  REF: \"file#./README\"\n"));
    // a door's payload list is read and each address asked
    let job = Record {
        refs: Some(Refs::Listed(Listed {
            count: b"1".to_vec(),
            items: vec![b"file#./README".to_vec()],
        })),
        ..record()
    };
    let d = data("ACTIVE", "A2", EMPTY_JOURNAL);
    let asked = ctx_core::contract::Ref::new(b"file#./README").expect("the ref");
    assert_eq!(
        lack(Job::Record(job.clone()).decide(&d)),
        Lacked::Address {
            address: asked.clone()
        }
    );
    let mut seen = data("ACTIVE", "A2", EMPTY_JOURNAL);
    seen.add(Ask::Address {
        address: asked,
        answer: Ok(ctx_core::contract::AddressOutcome::Seen),
    });
    let plan = planned(Job::Record(job.clone()).decide(&seen));
    assert!(String::from_utf8_lossy(&journal_of(&plan)).contains("  REF: \"file#./README\"\n"));
    // a target the owner answered absent
    let mut gone = data("ACTIVE", "A2", EMPTY_JOURNAL);
    gone.add(Ask::Address {
        address: ctx_core::contract::Ref::new(b"file#./README").expect("the ref"),
        answer: Ok(ctx_core::contract::AddressOutcome::Missing),
    });
    assert_eq!(
        refused(Job::Record(job).decide(&gone)).kind,
        RefusalKind::RefTargetMissing {
            reference: b"file#./README".to_vec()
        }
    );
    // a shape-broken ref never asks an owner
    let broken = Record {
        refs: Some(Refs::Handed(vec![b"a b".to_vec()])),
        ..record()
    };
    assert_eq!(
        refused(Job::Record(broken).decide(&data("ACTIVE", "A2", EMPTY_JOURNAL))).kind,
        RefusalKind::RefBrokenShape {
            reference: b"a b".to_vec()
        }
    );
}

/// A door's refs list is read where today's record read it: after the unit, its status and anchor,
/// the given slug and the fields, and the knowledge value, and before the closers.
// UD-11b [the-record-r18]
#[test]
fn record_reads_a_doors_refs_list_after_the_unit_and_field_checks() {
    let listed = |count: &[u8], items: Vec<Vec<u8>>| Record {
        refs: Some(Refs::Listed(Listed {
            count: count.to_vec(),
            items,
        })),
        ..record()
    };
    // a missing unit refuses before the malformed list is read
    assert_eq!(
        refused(Job::Record(listed(b"abc", Vec::new())).decide(&absent())).kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
    // a CLOSED unit too
    let closed = data("CLOSED", "A2", EMPTY_JOURNAL);
    assert_eq!(
        refused(Job::Record(listed(b"abc", Vec::new())).decide(&closed)).kind,
        RefusalKind::UnitClosed {
            unit: b"u".to_vec()
        }
    );
    // a malformed anchor too
    let bad_anchor = data("ACTIVE", "Ax", EMPTY_JOURNAL);
    assert_eq!(
        refused(Job::Record(listed(b"abc", Vec::new())).decide(&bad_anchor)).kind,
        RefusalKind::AnchorMalformed {
            anchor: b"Ax".to_vec()
        }
    );
    // a broken-shaped ref is not looked at either
    let broken = listed(b"1", vec![b"a b".to_vec()]);
    assert_eq!(
        refused(Job::Record(broken).decide(&absent())).kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
    // a held unit still reads the list at its own point
    let count = listed(b"abc", Vec::new());
    assert_eq!(
        refused(Job::Record(count).decide(&data("ACTIVE", "A2", EMPTY_JOURNAL))).kind,
        RefusalKind::MalformedListCount {
            key: b"refs".to_vec()
        }
    );
}

/// A door's slug and refs elements take one line before their own shape rules, as today's record
/// checked them, so a control byte never reaches the shape line and splits it.
// UD-11b [the-record-r18]
#[test]
fn record_refuses_a_door_slug_and_ref_element_that_is_not_one_line() {
    let d = data("ACTIVE", "A2", EMPTY_JOURNAL);
    let mut newline_slug = record();
    newline_slug.slug = Some(b"a\nb".to_vec());
    assert_eq!(
        refused(Job::Record(newline_slug).decide(&d)).kind,
        RefusalKind::TakesOneLine { field: Field::Slug }
    );
    let mut carriage_slug = record();
    carriage_slug.slug = Some(b"a\rb".to_vec());
    assert_eq!(
        refused(Job::Record(carriage_slug).decide(&d)).kind,
        RefusalKind::HoldsCarriageReturn { field: Field::Slug }
    );
    let refs = |item: &[u8]| Record {
        refs: Some(Refs::Listed(Listed {
            count: b"1".to_vec(),
            items: vec![item.to_vec()],
        })),
        ..record()
    };
    assert_eq!(
        refused(Job::Record(refs(b"a\nb")).decide(&d)).kind,
        RefusalKind::TakesOneLine {
            field: Field::RefsElement
        }
    );
    assert_eq!(
        refused(Job::Record(refs(b"a\rb")).decide(&d)).kind,
        RefusalKind::HoldsCarriageReturn {
            field: Field::RefsElement
        }
    );
}

// ---------------------------------------------------------------- the closers

// TC12 [the-record-r3, the-record-r4]
// TC27 [the-record-r3, the-record-r4, the-record-r5]
// TC58 [the-record-r5]
// TC81 [the-record-r-9rk9q]
// TC82 [the-record-r4, the-record-r-9rk9q]
// TC83 [the-record-r-9rk9q]
// TC84 [the-record-r-9rk9q]
// TC85 [the-record-r4, the-record-r5]
// TC86 [the-record-r-9rk9q]
// N-a [the-record-r4]
// FOLDED-CLOSE [the-record-r5, the-record-r21]
// C-E3-5-HARVEST-DISCARD-LAND [the-record-r4, the-record-r5]
// C-E3-5-EXPLICIT-FORM [the-record-r4, the-record-r5]
// C-E3-5-LATER-VERDICT [the-record-r-9rk9q]
// C-E3-5-FLAGGED-DONE [the-record-r-9rk9q]
// C-E3-5-FLAGGED-DROPPED [the-record-r-9rk9q]
// C-E3-5-FLAGGED-SUPERSEDED [the-record-r-9rk9q]
// C-E3-5-FLAGGED-FOLDED [the-record-r-9rk9q]
// C-E3-5-UNFLAGGED-DISCARDED [the-record-r5]
// C-E3-5-UNFLAGGED-DONE [the-record-r5]
// C-E3-5-UNFLAGGED-DROPPED [the-record-r5]
// C-E3-5-UNFLAGGED-FOLDED [the-record-r5]
// C-E3-5-UNFLAGGED-HARVESTED [the-record-r5]
// C-E3-5-UNFLAGGED-SUPERSEDED [the-record-r5]
#[test]
fn record_applies_todays_closer_rules() {
    let d = data("ACTIVE", "A2", JOURNAL);
    let base = record();
    let with = |c: Closer| Record {
        closers: Closers::Handed(vec![c]),
        ..base.clone()
    };
    let mut missing = closer();
    missing.targets = vec![b"1999-12-30-absent".to_vec()];
    assert_eq!(
        refused(Job::Record(with(missing)).decide(&d)).kind,
        RefusalKind::CloserTargetMissing {
            target: b"1999-12-30-absent".to_vec(),
            unit: b"u".to_vec()
        }
    );
    let mut flagged = closer();
    flagged.targets = vec![b"1999-12-30-flagged".to_vec()];
    assert_eq!(
        refused(Job::Record(with(flagged)).decide(&d)).kind,
        RefusalKind::CloserFlagged {
            target: b"1999-12-30-flagged".to_vec(),
            verdict: b"done".to_vec()
        }
    );
    let mut harvested = closer();
    harvested.verdict = Some(b"harvested".to_vec());
    assert_eq!(
        refused(Job::Record(with(harvested)).decide(&d)).kind,
        RefusalKind::HarvestRefMissing
    );
    let mut no_reason = closer();
    no_reason.reason = None;
    assert_eq!(
        refused(Job::Record(with(no_reason)).decide(&d)).kind,
        RefusalKind::CloserVerdictWithoutReason { index: 1 }
    );
    let mut paren = closer();
    paren.reason = Some(b"a (nested) reason".to_vec());
    assert_eq!(
        refused(Job::Record(with(paren)).decide(&d)).kind,
        RefusalKind::CloserReasonParenthesis
    );
    let mut shape = closer();
    shape.targets = vec![b"not a date slug".to_vec()];
    assert_eq!(
        refused(Job::Record(with(shape)).decide(&d)).kind,
        RefusalKind::CloserTargetShape {
            index: 1,
            target: b"not a date slug".to_vec()
        }
    );
    let mut unknown = closer();
    unknown.verdict = Some(b"finished".to_vec());
    assert_eq!(
        refused(Job::Record(with(unknown)).decide(&d)).kind,
        RefusalKind::CloserVerdict
    );
    let mut kind = closer();
    kind.kind = b"CLOSE".to_vec();
    assert_eq!(
        refused(Job::Record(with(kind)).decide(&d)).kind,
        RefusalKind::CloserKind { index: 1 }
    );
    let mut no_target = closer();
    no_target.targets = Vec::new();
    assert_eq!(
        refused(Job::Record(with(no_target)).decide(&d)).kind,
        RefusalKind::CloserNoTarget { index: 1 }
    );

    let positive = |target: &[u8], verdict: &[u8], reason: &[u8], refs: Option<Refs>| Record {
        refs,
        closers: Closers::Handed(vec![Closer {
            kind: b"CLOSES".to_vec(),
            targets: vec![target.to_vec()],
            verdict: Some(verdict.to_vec()),
            reason: Some(reason.to_vec()),
            ..Default::default()
        }]),
        ..record()
    };
    // a flagged target takes only harvested or discarded
    for verdict in [b"superseded".as_slice(), b"dropped", b"folded"] {
        assert_eq!(
            refused(
                Job::Record(positive(b"1999-12-30-flagged", verdict, b"resolved", None)).decide(&d)
            )
            .kind,
            RefusalKind::CloserFlagged {
                target: b"1999-12-30-flagged".to_vec(),
                verdict: verdict.to_vec()
            }
        );
    }
    // an unflagged target takes each of the six verdicts, and a harvested one takes a finding
    // REF of any unit
    for verdict in [
        b"done".as_slice(),
        b"superseded",
        b"dropped",
        b"folded",
        b"harvested",
        b"discarded",
    ] {
        let refs = (verdict == b"harvested")
            .then(|| Refs::Handed(vec![b"unit#other/finding/LANDED".to_vec()]));
        let p = planned(
            Job::Record(positive(b"1999-12-30-earlier", verdict, b"resolved", refs)).decide(&d),
        );
        let bytes = journal_of(&p);
        let text = String::from_utf8_lossy(&bytes).to_string();
        let want = format!(
            "  CLOSES: 1999-12-30-earlier ({}: resolved)\n",
            String::from_utf8_lossy(verdict)
        );
        assert!(text.contains(&want), "verdict {verdict:?}: {text}");
        let art = Art::value(true, &bytes, Some(BlockKind::Journal));
        let at = art
            .last_occurrence(b"1999-12-30-earlier")
            .expect("the target");
        let json = String::from_utf8_lossy(&entry_json(&art, at, true)).to_string();
        let reason = format!(
            "\"closed\":true,\"closed_by\":\"1999-12-31-run\",\"close_reason\":\"{}: resolved\"",
            String::from_utf8_lossy(verdict)
        );
        assert!(json.contains(&reason), "{json}");
    }
    // harvested and discarded close a flagged target and read back their close_reason
    for (verdict, refs) in [
        (
            b"harvested".as_slice(),
            Some(Refs::Handed(vec![b"unit#any-unit/finding/ANY".to_vec()])),
        ),
        (b"discarded".as_slice(), None),
    ] {
        let p = planned(
            Job::Record(positive(b"1999-12-30-flagged", verdict, b"settled", refs)).decide(&d),
        );
        let bytes = journal_of(&p);
        let text = String::from_utf8_lossy(&bytes).to_string();
        let want = format!(
            "  CLOSES: 1999-12-30-flagged ({}: settled)\n",
            String::from_utf8_lossy(verdict)
        );
        assert!(text.contains(&want), "verdict {verdict:?}: {text}");
        let art = Art::value(true, &bytes, Some(BlockKind::Journal));
        let at = art
            .last_occurrence(b"1999-12-30-flagged")
            .expect("the flagged target");
        let json = String::from_utf8_lossy(&entry_json(&art, at, true)).to_string();
        let reason = format!(
            "\"closed\":true,\"closed_by\":\"1999-12-31-run\",\"close_reason\":\"{}: settled\"",
            String::from_utf8_lossy(verdict)
        );
        assert!(json.contains(&reason), "{json}");
    }
    // a harvested closer needs a unit#<unit>/finding/<NAME> REF; an entry REF or malformed one
    // counts for none
    for refs in [
        vec![b"unit#u/entry/x".to_vec()],
        vec![b"unit#u/finding/a/b".to_vec()],
        vec![b"unit#u/entry/finding/x".to_vec()],
        vec![b"docs#repo/finding/x".to_vec()],
    ] {
        assert_eq!(
            refused(
                Job::Record(positive(
                    b"1999-12-30-earlier",
                    b"harvested",
                    b"landed",
                    Some(Refs::Handed(refs)),
                ))
                .decide(&d)
            )
            .kind,
            RefusalKind::HarvestRefMissing
        );
    }
    assert!(matches!(
        Job::Record(positive(
            b"1999-12-30-flagged",
            b"harvested",
            b"landed",
            Some(Refs::Handed(vec![b"unit#other/finding/LANDED".to_vec()])),
        ))
        .decide(&d),
        Decision::Planned(_)
    ));
    // the closing entry's own KNOWLEDGE flag binds nothing
    let closing_flagged = Record {
        knowledge: Some(b"true".to_vec()),
        ..positive(b"1999-12-30-flagged", b"done", b"resolved", None)
    };
    assert_eq!(
        refused(Job::Record(closing_flagged).decide(&d)).kind,
        RefusalKind::CloserFlagged {
            target: b"1999-12-30-flagged".to_vec(),
            verdict: b"done".to_vec()
        }
    );
    let closing_unflagged = Record {
        knowledge: Some(b"true".to_vec()),
        ..positive(b"1999-12-30-earlier", b"done", b"resolved", None)
    };
    assert!(matches!(
        Job::Record(closing_unflagged).decide(&d),
        Decision::Planned(_)
    ));
    // an occurrence already closed takes any later verdict
    for first in [b"harvested".as_slice(), b"discarded"] {
        let closed_journal = format!(
            "{JOURNAL}\n\n@entry 1999-12-30-closer\n  ANCHOR: A1\n  WHAT: \"closed it\"\n  THREAD: none\n  CLOSES: 1999-12-30-flagged ({}: done)\n",
            String::from_utf8_lossy(first)
        );
        let closed_data = data("ACTIVE", "A2", &closed_journal);
        let p = planned(
            Job::Record(positive(b"1999-12-30-flagged", b"done", b"later", None))
                .decide(&closed_data),
        );
        assert!(String::from_utf8_lossy(&journal_of(&p))
            .contains("  CLOSES: 1999-12-30-flagged (done: later)\n"));
    }
    // a multi-target closer closes every target and keeps its verdict
    let two_targets = format!(
        "{JOURNAL}\n\n@entry 1999-12-30-second\n  ANCHOR: A1\n  WHAT: \"second\"\n  THREAD: none\n"
    );
    let d2 = data("ACTIVE", "A2", &two_targets);
    let multi = Record {
        closers: Closers::Handed(vec![Closer {
            kind: b"CLOSES".to_vec(),
            targets: vec![
                b"1999-12-30-earlier".to_vec(),
                b"1999-12-30-second".to_vec(),
            ],
            verdict: Some(b"folded".to_vec()),
            reason: Some(b"both".to_vec()),
            ..Default::default()
        }]),
        ..record()
    };
    let p = planned(Job::Record(multi).decide(&d2));
    let bytes = journal_of(&p);
    let text = String::from_utf8_lossy(&bytes).to_string();
    assert!(
        text.contains("  CLOSES: 1999-12-30-earlier 1999-12-30-second (folded: both)\n"),
        "{text}"
    );
    let art = Art::value(true, &bytes, Some(BlockKind::Journal));
    for target in [b"1999-12-30-earlier".as_slice(), b"1999-12-30-second"] {
        let at = art.last_occurrence(target).expect("the target");
        let json = String::from_utf8_lossy(&entry_json(&art, at, true)).to_string();
        assert!(
            json.contains(
                "\"closed\":true,\"closed_by\":\"1999-12-31-run\",\"close_reason\":\"folded: both\""
            ),
            "{target:?}: {json}"
        );
    }
    let multi_missing = Record {
        closers: Closers::Handed(vec![Closer {
            kind: b"CLOSES".to_vec(),
            targets: vec![
                b"1999-12-30-earlier".to_vec(),
                b"1999-12-30-absent".to_vec(),
            ],
            verdict: Some(b"done".to_vec()),
            reason: Some(b"both".to_vec()),
            ..Default::default()
        }]),
        ..record()
    };
    assert_eq!(
        refused(Job::Record(multi_missing).decide(&d2)).kind,
        RefusalKind::CloserTargetMissing {
            target: b"1999-12-30-absent".to_vec(),
            unit: b"u".to_vec(),
        }
    );
    // a legacy repeated slug refuses any verdict but harvested/discarded while a live occurrence
    // is flagged, and takes any verdict once the flagged occurrence is closed
    let repeated = "@anchor A1 1999-12-01\n\n@entry 1999-12-30-dup\n  ANCHOR: A1\n  WHAT: \"first\"\n  THREAD: none\n\n@entry 1999-12-30-dup\n  ANCHOR: A1\n  WHAT: \"second flagged\"\n  THREAD: none\n  KNOWLEDGE: true\n";
    let repeated_data = data("ACTIVE", "A2", repeated);
    assert_eq!(
        refused(
            Job::Record(positive(b"1999-12-30-dup", b"done", b"resolved", None))
                .decide(&repeated_data)
        )
        .kind,
        RefusalKind::CloserFlagged {
            target: b"1999-12-30-dup".to_vec(),
            verdict: b"done".to_vec(),
        }
    );
    let closed_repeated = format!(
        "{repeated}\n@entry 1999-12-30-oldcloser\n  ANCHOR: A1\n  WHAT: \"closed\"\n  THREAD: none\n  CLOSES: 1999-12-30-dup (harvested: landed)\n"
    );
    let closed_data = data("ACTIVE", "A2", &closed_repeated);
    let p = planned(
        Job::Record(positive(b"1999-12-30-dup", b"done", b"later", None)).decide(&closed_data),
    );
    assert!(String::from_utf8_lossy(&journal_of(&p))
        .contains("  CLOSES: 1999-12-30-dup (done: later)\n"));
}

/// A SUPERSEDES-kind closer runs the same closer rules as CLOSES through the shared kind and
/// closer checks: a live flagged target refuses a verdict that is not harvested or discarded,
/// and an unflagged target plans the SUPERSEDES line and records its close_reason.
// TC81 [the-record-r-9rk9q]
// TC82 [the-record-r4, the-record-r-9rk9q]
#[test]
fn supersedes_closers_hold_the_flagged_and_unflagged_rules() {
    let d = data("ACTIVE", "A2", JOURNAL);
    let with = |target: &[u8], verdict: &[u8], reason: &[u8], refs: Option<Refs>| Record {
        refs,
        closers: Closers::Handed(vec![Closer {
            kind: b"SUPERSEDES".to_vec(),
            targets: vec![target.to_vec()],
            verdict: Some(verdict.to_vec()),
            reason: Some(reason.to_vec()),
            ..Default::default()
        }]),
        ..record()
    };
    // a live KNOWLEDGE-flagged target refuses a verdict other than harvested or discarded
    assert_eq!(
        refused(Job::Record(with(b"1999-12-30-flagged", b"done", b"resolved", None)).decide(&d))
            .kind,
        RefusalKind::CloserFlagged {
            target: b"1999-12-30-flagged".to_vec(),
            verdict: b"done".to_vec(),
        }
    );
    // a live flagged target takes harvested with its finding REF and reads back its close_reason
    let p = planned(
        Job::Record(with(
            b"1999-12-30-flagged",
            b"harvested",
            b"settled",
            Some(Refs::Handed(vec![b"unit#other/finding/LANDED".to_vec()])),
        ))
        .decide(&d),
    );
    let bytes = journal_of(&p);
    let text = String::from_utf8_lossy(&bytes).to_string();
    assert!(
        text.contains("  SUPERSEDES: 1999-12-30-flagged (harvested: settled)\n"),
        "{text}"
    );
    let art = Art::value(true, &bytes, Some(BlockKind::Journal));
    let at = art
        .last_occurrence(b"1999-12-30-flagged")
        .expect("the flagged target");
    let json = String::from_utf8_lossy(&entry_json(&art, at, true)).to_string();
    assert!(
        json.contains(
            "\"closed\":true,\"closed_by\":\"1999-12-31-run\",\"close_reason\":\"harvested: settled\""
        ),
        "{json}"
    );
    // an unflagged target plans its SUPERSEDES line and reads back its close_reason
    let p = planned(
        Job::Record(with(
            b"1999-12-30-earlier",
            b"superseded",
            b"replaced",
            None,
        ))
        .decide(&d),
    );
    let bytes = journal_of(&p);
    let text = String::from_utf8_lossy(&bytes).to_string();
    assert!(
        text.contains("  SUPERSEDES: 1999-12-30-earlier (superseded: replaced)\n"),
        "{text}"
    );
    let art = Art::value(true, &bytes, Some(BlockKind::Journal));
    let at = art
        .last_occurrence(b"1999-12-30-earlier")
        .expect("the target");
    let json = String::from_utf8_lossy(&entry_json(&art, at, true)).to_string();
    assert!(
        json.contains(
            "\"closed\":true,\"closed_by\":\"1999-12-31-run\",\"close_reason\":\"superseded: replaced\""
        ),
        "{json}"
    );
}

/// A legacy repeated slug reads its last occurrence, closes occurrences before a closer and
/// never one after it, and the audit warns without making the record unclean.
// TC57 [the-record-r6]
// S1-e [the-record-r6]
#[test]
fn legacy_repeated_slug_reads_last_and_audit_warns_only() {
    let journal = "@anchor A1 1999-12-01\n\n@entry 1999-12-30-dup\n  ANCHOR: A1\n  WHAT: \"first\"\n  THREAD: none\n\n@entry 1999-12-30-closer\n  ANCHOR: A1\n  WHAT: \"closes the first\"\n  THREAD: none\n  CLOSES: 1999-12-30-dup (done: resolved)\n\n@entry 1999-12-30-dup\n  ANCHOR: A1\n  WHAT: \"second\"\n  THREAD: none\n";
    let art = Art::value(true, journal.as_bytes(), Some(BlockKind::Journal));
    let last = art
        .last_occurrence(b"1999-12-30-dup")
        .expect("the repeated slug");
    assert_eq!(art.items[last].occurrence, 2);
    assert_eq!(art.items[last].what.as_deref(), Some(&b"second"[..]));
    let first = art
        .items
        .iter()
        .position(|it| it.kind() == Kind::Entry && it.slug() == b"1999-12-30-dup")
        .expect("the first occurrence");
    assert_ne!(
        art.items[first].closed_by, 0,
        "the earlier occurrence closes"
    );
    assert_eq!(
        art.items[last].closed_by, 0,
        "the later occurrence stays open"
    );
    let verdict = ctx_core::audit::audit(b"u", &Art::absent(), &art);
    assert!(verdict.clean);
    let wire = String::from_utf8_lossy(&verdict.wire).to_string();
    assert!(
        wire.contains("\"code\":\"LEGACY_DUPLICATE_SLUG\",\"severity\":\"warning\",\"slug\":\"1999-12-30-dup\""),
        "{wire}"
    );
    assert!(wire.contains("\"occurrence\":2"), "{wire}");
}

/// A door's closers read straight from the payload, malformed count and gap included.
#[test]
fn a_payload_closer_reads_todays_refusals() {
    let base = record();
    let payload = |count: &[u8], closers: Vec<RawCloser>| Closers::Payload {
        count: Some(count.to_vec()),
        closers,
    };
    let job = Record {
        closers: payload(b"x", Vec::new()),
        ..base.clone()
    };
    assert_eq!(
        refused(Job::Record(job).decide(&data("ACTIVE", "A2", JOURNAL))).kind,
        RefusalKind::MalformedClosersCount
    );
    // a closer's own targets count keeps the longer list line
    let job = Record {
        closers: payload(
            b"1",
            vec![RawCloser {
                kind: Some(b"CLOSES".to_vec()),
                targets: Some(Listed {
                    count: b"x".to_vec(),
                    items: Vec::new(),
                }),
                verdict: Some(b"done".to_vec()),
                reason: Some(b"r".to_vec()),
            }],
        ),
        ..base.clone()
    };
    assert_eq!(
        refused(Job::Record(job).decide(&data("ACTIVE", "A2", JOURNAL))).kind,
        RefusalKind::MalformedListCount {
            key: b"closers.1.targets".to_vec()
        }
    );
    let job = Record {
        closers: payload(
            b"1",
            vec![RawCloser {
                kind: Some(b"CLOSES".to_vec()),
                targets: Some(Listed {
                    count: b"2".to_vec(),
                    items: vec![b"1999-12-30-earlier".to_vec()],
                }),
                verdict: Some(b"done".to_vec()),
                reason: Some(b"r".to_vec()),
            }],
        ),
        ..base.clone()
    };
    assert_eq!(
        refused(Job::Record(job).decide(&data("ACTIVE", "A2", JOURNAL))).kind,
        RefusalKind::ListLacksElement {
            key: b"closers.1.targets".to_vec(),
            element: 2
        }
    );
    let job = Record {
        closers: payload(
            b"1",
            vec![RawCloser {
                kind: None,
                ..RawCloser::default()
            }],
        ),
        ..base
    };
    assert_eq!(
        refused(Job::Record(job).decide(&data("ACTIVE", "A2", JOURNAL))).kind,
        RefusalKind::CloserKind { index: 1 }
    );
}

#[test]
fn a_landing_that_did_not_happen_answers_nothing() {
    let job = record();
    let d = data("ACTIVE", "A2", EMPTY_JOURNAL);
    let p = planned(Job::Record(job.clone()).decide(&d));
    let refused_landing = Landing {
        writes: ctx_core::contract::Landed::NotAtAll {
            refusal: Refusal::new(
                Function::EntryRecord,
                ctx_core::contract::ERR_STORAGE_WRITE,
                RefusalKind::LandingFailed {
                    line: b"store.batch: error: gone\n".to_vec(),
                },
            ),
        },
        upkeep: None,
        notice: None,
    };
    assert!(Job::Record(job).answer(&d, &p, &refused_landing).is_none());
}

// ---------------------------------------------------------------- the reference check

const GOOD_REFS: [&[u8]; 11] = [
    b"unit#u/entry/2026-09-27-e3-t",
    b"unit#u/task/e3-task",
    b"unit#u/finding/E3_ONE",
    b"unit#u/lane/e3-lane/recipe",
    b"unit#u/lane/e3-lane/recipe/GOAL",
    b"unit#u/lane/e3-lane/journal",
    b"file#.contexture/config",
    b"file#./.contexture/config#dispatch",
    b"file#/no/such/path/outside/the/workspace",
    b"store#notes/n1",
    b"docs#workspace/the-record/header",
];

// RC-37 [the-record-r14, the-record-r18]
#[test]
fn record_lands_every_full_address_shape_as_its_own_ref_line_as_written() {
    let job = Record {
        refs: Some(Refs::Handed(GOOD_REFS.iter().map(|r| r.to_vec()).collect())),
        ..record()
    };
    let p = planned(Job::Record(job).decide(&data("ACTIVE", "A2", EMPTY_JOURNAL)));
    let journal = String::from_utf8_lossy(&journal_of(&p)).to_string();
    let got: Vec<String> = journal
        .lines()
        .filter(|l| l.starts_with("  REF: "))
        .map(str::to_string)
        .collect();
    let want: Vec<String> = GOOD_REFS
        .iter()
        .map(|r| format!("  REF: \"{}\"", String::from_utf8_lossy(r)))
        .collect();
    assert_eq!(got, want);
}

#[test]
fn a_failed_rhythm_read_is_carried_under_the_entry_record_function() {
    let job = Record {
        rhythm: Some(Rhythm::Stamped(b"probe 1 OPEN".to_vec())),
        ..record()
    };
    let f = ReadFailed {
        code: 2,
        line: b"store.list: error: driver refused (ERR_STORAGE_READ)\n".to_vec(),
    };
    let mut d = data("ACTIVE", "A2", EMPTY_JOURNAL);
    d.add(Ask::Rhythm {
        name: b"probe".to_vec(),
        answer: Err(ReadFailure {
            call: ReadCall::List,
            failed: f.clone(),
        }),
    });
    let r = refused(Job::Record(job).decide(&d));
    assert_eq!(r.function, Function::EntryRecord);
    assert_eq!(r.code, ERR_STORAGE_READ);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::List,
            code: f.code,
            line: f.line.clone(),
        }
    );
}
