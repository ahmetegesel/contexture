//! The private door's whole record-write request called directly over data fixtures: the wire
//! parser's refusals, the pinned unit request and store removal, aggregated batches, one clock
//! reading, declaration rules and moves, version conditions, unchanged writes, references, and
//! the answer lines. Pure: no storage, file, process, or clock.

#![cfg(test)]

use ctx_core::contract::RecordWireProblem as P;
use ctx_core::contract::{
    AddressOutcome, Ask, Data, Decision, Expect, Fingerprint, Function, GroupAnswer, Key, Lacked,
    Landing, ListAnswer, ReadFailed, Refusal, RefusalKind, RefusalKind::RecordWire, Write,
    ERR_CONFLICT, ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
    ERR_INVALID_TRANSITION, ERR_STORAGE_READ,
};
use ctx_core::job::Caller;
use ctx_core::record_write::declaration::DeclarationRecord;
use ctx_core::record_write::door::{
    answer_door, answer_lines, decide_door, removed_json, removed_line, RecordDoor,
};
use ctx_core::record_write::mechanical::Change;
use ctx_core::record_write::plan::{removed_answer, VersionCondition};
use ctx_core::record_write::wire::{parse_request, ItemKind};
use ctx_core::store_text::{Decl, Field, StoreTextKind, ERR_SCHEMA_VIOLATION};
use ctx_core::unit_records::declarations::finding_declaration;

const NOW: &[u8] = b"2026-12-25T09:40:03.120544Z";
const DAY: &[u8] = b"2026-12-25";
const OLD_AT: &[u8] = b"2026-12-25T09:00:00.000001Z";

const OLD_ALPHA: &[u8] = b"objective: \"Ship the door\"\nstatus: \"in_hand\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
const OLD_ALPHA_FP: &[u8] = b"c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b";
const NEW_ALPHA_FP: &[u8] = b"1c8b61f03a410257ebb8747ba964f3083b03bb26fdd890a0c3d609fa6dfebe9b";
const PINNED_CREATED: &[u8] = b"objective: \"Ship the private door\"\ncriteria: \"a list of record writes lands whole or not at all\"\nstatus: \"in_hand\"\nref: \"unit#one-wave-records-and-commands/finding/WHAT_IS_BUILT\"\n_born: \"2026-12-25T09:40:03.120544Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
const PINNED_CREATED_FP: &[u8] =
    b"ac709fdf44208470db371c12487057a71e32b0db3d4e3bbde425759a20f4c02a";
const PINNED_UPDATED: &[u8] = b"objective: \"Ship the record wire and its stored form\"\nstatus: \"in_hand\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"changed\"\n_version: \"2\"\n";
const TRACE_ALPHA: &[u8] = b"record: \"unit#alpha/scope/begin-the-work\"\nversion: \"1\"\nat: \"2026-12-25T09:40:03.120544Z\"\nchange: \"changed\"\nwhy: \"the aim named the wrong door\"\npart: \"objective\"\nunit: \"alpha\"\nscope: \"alpha/scope/begin-the-work\"\nfingerprint: \"c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b\"\nwhole ::\n  objective: \"Ship the door\"\n  status: \"in_hand\"\n  _born: \"2026-12-25T09:00:00.000001Z\"\n  _changed: \"2026-12-25T09:00:00.000001Z\"\n  _change: \"not_said\"\n  _version: \"1\"\n";

const OLD_MEMO: &[u8] = b"text ::\n  the old memo text\nsaid_by: \"human\"\n_born: \"2026-12-25T08:30:00.000000Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
const OLD_MEMO_FP: &[u8] = b"9006bca7ae1a90b7b40e3710e323a10604b45897af573cfb1baec4c02418218f";
const TRACE_MEMO: &[u8] = b"record: \"store#memo/m1\"\nversion: \"1\"\nat: \"2026-12-25T09:40:03.120544Z\"\nchange: \"not_said\"\nwhy: \"the memo was let go\"\nfingerprint: \"9006bca7ae1a90b7b40e3710e323a10604b45897af573cfb1baec4c02418218f\"\nwhole ::\n  text ::\n    the old memo text\n  said_by: \"human\"\n  _born: \"2026-12-25T08:30:00.000000Z\"\n  _changed: \"2026-12-25T09:00:00.000001Z\"\n  _change: \"not_said\"\n  _version: \"1\"\n";
const REMOVED_MEMO: &[u8] =
    b"removed: \"true\"\nwhy: \"the memo was let go\"\nat: \"2026-12-25T09:40:03.120544Z\"\n";

const PINNED_UNIT_REQUEST: &[u8] = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/ship-the-door\nif-version=absent\nobjective: \"Ship the private door\"\ncriteria: \"a list of record writes lands whole or not at all\"\nstatus: \"in_hand\"\nref: \"unit#one-wave-records-and-commands/finding/WHAT_IS_BUILT\"\nitem=record\ncontainer=unit/scope\naddress=alpha/scope/begin-the-work\nif-version=1\nhow=changed\nwhy=the aim named the wrong door\npart=objective\nobjective: \"Ship the record wire and its stored form\"\nstatus: \"in_hand\"\n";

const PINNED_REMOVAL_REQUEST: &[u8] =
    b"item=remove\ncontainer=memo\naddress=memo/m1\nif-version=1\nreason=the memo was let go\n";

fn mech(version: &str) -> Vec<Field> {
    vec![
        Field::line(b"_born", vec![OLD_AT.to_vec()]),
        Field::line(b"_changed", vec![OLD_AT.to_vec()]),
        Field::line(b"_change", vec![b"not_said".to_vec()]),
        Field::line(b"_version", vec![version.as_bytes().to_vec()]),
    ]
}

fn decl_bytes(
    module: &str,
    parent: &str,
    name: &str,
    fields: &[&str],
    moves: &[&str],
    remove_never: bool,
) -> Vec<u8> {
    decl_bytes_with_remove(
        module,
        parent,
        name,
        fields,
        moves,
        if remove_never { Some("never") } else { None },
    )
}

fn decl_bytes_with_remove(
    module: &str,
    parent: &str,
    name: &str,
    fields: &[&str],
    moves: &[&str],
    remove: Option<&str>,
) -> Vec<u8> {
    let mut rec = DeclarationRecord::new(
        module.as_bytes(),
        parent.as_bytes(),
        name.as_bytes(),
        b"a test container",
        b"given",
    )
    .with_fields(fields.iter().map(|s| s.as_bytes().to_vec()).collect())
    .with_moves(moves.iter().map(|s| s.as_bytes().to_vec()).collect())
    .with_mechanical(mech("1"));
    match remove {
        Some("never") => rec = rec.with_remove_never(),
        Some("free") => rec = rec.with_remove_free(),
        _ => {}
    }
    rec.emit()
}

fn scope_decl() -> Vec<u8> {
    decl_bytes(
        "unit",
        "unit",
        "scope",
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
        true,
    )
}

fn note_decl() -> Vec<u8> {
    decl_bytes(
        "unit",
        "unit",
        "note",
        &["text: required block", "said_by: optional line"],
        &[],
        true,
    )
}

fn memo_decl() -> Vec<u8> {
    decl_bytes(
        "store",
        "",
        "memo",
        &["text: required block", "said_by: optional line"],
        &[],
        false,
    )
}

fn idea_decl() -> Vec<u8> {
    decl_bytes(
        "ideas",
        "",
        "idea",
        &[
            "what: required block",
            "why: optional block",
            "status: optional line one-of OPEN|PICKED|DROPPED default OPEN",
            "dumped: optional line default today never",
            "picked_by: optional line",
            "reason: optional line",
            "note: optional block",
        ],
        &[
            "add from none to OPEN needs what",
            "pick from OPEN to PICKED needs picked_by",
            "drop from OPEN to DROPPED needs reason",
            "reopen from PICKED|DROPPED to OPEN needs how, why",
        ],
        true,
    )
}

/// A fixture of key answers and reference-address outcomes, plus a switch for a failing read.
struct Fixture {
    values: Vec<(Vec<u8>, Option<Vec<u8>>)>,
    addresses: Vec<(Vec<u8>, AddressOutcome)>,
    listings: Vec<(Vec<u8>, Vec<Vec<u8>>)>,
    fail_read: bool,
}

impl Fixture {
    fn new() -> Fixture {
        Fixture {
            values: Vec::new(),
            addresses: Vec::new(),
            listings: Vec::new(),
            fail_read: false,
        }
    }

    fn put(mut self, key: &[u8], value: Option<&[u8]>) -> Fixture {
        self.values.push((key.to_vec(), value.map(<[u8]>::to_vec)));
        self
    }

    fn listing(mut self, prefix: &[u8], keys: &[&[u8]]) -> Fixture {
        self.listings
            .push((prefix.to_vec(), keys.iter().map(|k| k.to_vec()).collect()));
        self
    }

    fn listed(&self, prefix: &[u8]) -> Vec<Vec<u8>> {
        self.listings
            .iter()
            .find(|(p, _)| p.as_slice() == prefix)
            .map(|(_, keys)| keys.clone())
            .unwrap_or_default()
    }

    fn address(mut self, r: &str, outcome: AddressOutcome) -> Fixture {
        self.addresses.push((r.as_bytes().to_vec(), outcome));
        self
    }

    fn value(&self, key: &[u8]) -> Option<Vec<u8>> {
        self.values
            .iter()
            .find(|(k, _)| k.as_slice() == key)
            .and_then(|(_, v)| v.clone())
    }

    fn outcome(&self, address: &[u8]) -> AddressOutcome {
        self.addresses
            .iter()
            .find(|(a, _)| a.as_slice() == address)
            .map(|(_, o)| *o)
            .unwrap_or(AddressOutcome::Missing)
    }
}

fn drive(door: &RecordDoor<'_>, fx: &Fixture) -> (Data, Decision) {
    let mut data = Data::new();
    loop {
        match decide_door(door, &data) {
            Decision::Lacked(Lacked::Group { keys }) => {
                if fx.fail_read {
                    data.add(Ask::Group {
                        keys,
                        answer: GroupAnswer::Failed(ReadFailed {
                            code: 2,
                            line: b"store.get: error: the storage read failed (ERR_STORAGE_READ)\n"
                                .to_vec(),
                        }),
                    });
                } else {
                    let values: Vec<Option<Vec<u8>>> =
                        keys.iter().map(|k| fx.value(k.as_bytes())).collect();
                    data.add(Ask::Group {
                        keys,
                        answer: GroupAnswer::Keys(values),
                    });
                }
            }
            Decision::Lacked(Lacked::Address { address }) => {
                let out = fx.outcome(address.as_bytes());
                data.add(Ask::Address {
                    address,
                    answer: Ok(out),
                });
            }
            Decision::Lacked(Lacked::Prefix { prefix }) => {
                let keys = fx.listed(prefix.as_bytes());
                data.add(Ask::Prefix {
                    prefix,
                    answer: ListAnswer::Keys(keys),
                });
            }
            other => return (data, other),
        }
    }
}

fn planned(decision: Decision) -> ctx_core::contract::Plan {
    match decision {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn refused(decision: Decision) -> Refusal {
    match decision {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn parse_err(wire: &[u8]) -> (usize, P) {
    match parse_request(wire) {
        Ok(_) => panic!("expected a parse refusal"),
        Err(r) => match r.kind {
            RecordWire { item, problem } => (item, problem),
            other => panic!("expected RecordWire, got {other:?}"),
        },
    }
}

fn wire_case(wire: &[u8]) -> (usize, P) {
    parse_err(wire)
}

#[test]
fn wire_parser_refuses_every_malformed_request_shape_with_its_item() {
    assert_eq!(wire_case(b""), (0, P::EmptyRequest));
    assert_eq!(wire_case(b"\n\n\n"), (0, P::EmptyRequest));
    assert_eq!(
        wire_case(b"item=patch\n"),
        (
            1,
            P::UnknownItem {
                word: b"patch".to_vec()
            }
        )
    );
    assert_eq!(
        wire_case(b"item=record\ncontainer=memo\naddress=memo/m1\n"),
        (1, P::RecordMissingPiece)
    );
    assert_eq!(
        wire_case(b"item=remove\ncontainer=memo\naddress=memo/m1\n"),
        (1, P::RemovalNoReason)
    );
    assert_eq!(
        wire_case(b"item=remove\ncontainer=memo\nreason=why\n"),
        (1, P::RemovalMissingPiece)
    );
    assert_eq!(
        wire_case(
            b"item=record\ncontainer=memo\naddress=memo/m1\nif-version=1\nif-version=1\ntext: \"x\"\n"
        ),
        (
            1,
            P::DuplicateHeader {
                raw: b"if-version=".to_vec()
            }
        )
    );
    assert_eq!(
        wire_case(b"container=memo\nitem=record\ncontainer=memo\naddress=memo/m1\ntext: \"x\"\n"),
        (
            1,
            P::StrayHeader {
                raw: b"container=".to_vec()
            }
        )
    );
    assert_eq!(
        wire_case(b"stray field\nitem=record\n"),
        (
            1,
            P::StrayLine {
                raw: b"stray field".to_vec()
            }
        )
    );
    assert_eq!(
        wire_case(b"item=record\ncontainer=memo\naddress=memo/m1\ntext: \"x\"\nbad\n"),
        (1, P::MalformedField { line: 2 })
    );
    assert_eq!(
        wire_case(b"item=record\ncontainer=memo\naddress=memo/m1\nif-version=two\ntext: \"x\"\n"),
        (
            1,
            P::MalformedCondition {
                value: b"two".to_vec()
            }
        )
    );
    for raw in [b"0".as_slice(), b"-1", b"", b"v1"] {
        let mut wire = b"item=record\ncontainer=memo\naddress=memo/m1\nif-version=".to_vec();
        wire.extend_from_slice(raw);
        wire.extend_from_slice(b"\ntext: \"x\"\n");
        assert_eq!(
            wire_case(&wire),
            (
                1,
                P::MalformedCondition {
                    value: raw.to_vec()
                }
            )
        );
    }
    assert_eq!(
        wire_case(b"item=remove\ncontainer=memo\naddress=memo/m1\nif-version=absent\nreason=r\n"),
        (
            1,
            P::MalformedCondition {
                value: b"absent".to_vec()
            }
        )
    );
    assert_eq!(
        wire_case(b"item=record\ncontainer=memo\naddress=memo/m1\nhow=sometimes\ntext: \"x\"\n"),
        (
            1,
            P::MalformedHow {
                value: b"sometimes".to_vec()
            }
        )
    );
    assert_eq!(
        wire_case(b"item=record\ncontainer=memo\naddress=memo/m1\nreason=r\ntext: \"x\"\n"),
        (
            1,
            P::UnexpectedHeader {
                raw: b"reason=".to_vec(),
                removal: false
            }
        )
    );
    assert_eq!(
        wire_case(b"item=remove\ncontainer=memo\naddress=memo/m1\nreason=r\nhow=changed\n"),
        (
            1,
            P::UnexpectedHeader {
                raw: b"how=".to_vec(),
                removal: true
            }
        )
    );
    assert_eq!(
        wire_case(b"item=remove\ncontainer=memo\naddress=memo/m1\nreason=r\ntext: \"x\"\n"),
        (
            1,
            P::UnexpectedLine {
                raw: b"text: \"x\"".to_vec(),
                removal: true
            }
        )
    );
}

#[test]
fn wire_parser_reads_the_whole_request_fields_refs_condition_and_how() {
    let wire = b"\nitem=record\ncontainer=unit/scope\naddress=alpha/scope/ship\ndate=ignored\nhow=wrong\nwhy=two\\twords\npart=objective\nunit=alpha\nscope=alpha/scope/ship\nobjective: \"Ship \\\"it\\\"\"\nstatus: \"in_hand\"\nref: \"unit#u/finding/F\"\nref: \"file#a\"\n\nitem=remove\ncontainer=memo\naddress=memo/m1\nif-version=3\nreason=let\\ngo\n";
    // unknown header line `date=ignored` is not a header and lands as a malformed field line
    assert_eq!(wire_case(wire), (1, P::MalformedField { line: 1 }));
    let wire = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/ship\nhow=wrong\nwhy=two\\twords\npart=objective\nunit=alpha\nscope=alpha/scope/ship\nobjective: \"Ship it\"\nstatus: \"in_hand\"\nref: \"unit#u/finding/F\"\nref: \"file#a\"\n\nitem=remove\ncontainer=memo\naddress=memo/m1\nif-version=3\nreason=let\\ngo\n";
    let req = parse_request(wire).expect("the request parses");
    assert_eq!(req.items.len(), 2);
    let first = &req.items[0];
    assert_eq!(first.kind, ItemKind::Record);
    assert_eq!(first.container, b"unit/scope".to_vec());
    assert_eq!(first.address, b"alpha/scope/ship".to_vec());
    assert_eq!(first.condition, VersionCondition::Omitted);
    assert_eq!(first.how, Some(Change::Wrong));
    assert_eq!(first.why, Some(b"two\twords".to_vec()));
    assert_eq!(first.part, Some(b"objective".to_vec()));
    assert_eq!(first.unit, Some(b"alpha".to_vec()));
    assert_eq!(first.scope, Some(b"alpha/scope/ship".to_vec()));
    assert_eq!(first.fields.value(b"objective"), b"Ship it".to_vec());
    assert_eq!(
        first.fields.values(b"ref"),
        vec![b"unit#u/finding/F".to_vec(), b"file#a".to_vec()]
    );
    let second = &req.items[1];
    assert_eq!(second.kind, ItemKind::Remove);
    assert_eq!(second.condition, VersionCondition::Version(3));
    assert_eq!(second.reason, b"let\ngo".to_vec());
}

#[test]
fn door_pins_the_unit_request_batch_answers_and_trace_bytes() {
    let fx = Fixture::new()
        .put(b"_decl/unit/scope", Some(&scope_decl()))
        .put(b"alpha/scope/ship-the-door", None)
        .put(b"_trace/alpha/scope/ship-the-door/removed", None)
        .put(b"alpha/scope/begin-the-work", Some(OLD_ALPHA))
        .put(b"_trace/alpha/scope/begin-the-work/removed", None)
        .address(
            "unit#one-wave-records-and-commands/finding/WHAT_IS_BUILT",
            AddressOutcome::Seen,
        );
    let door = RecordDoor {
        module: b"unit",
        wire: PINNED_UNIT_REQUEST,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let (data, decision) = drive(&door, &fx);
    let plan = planned(decision);
    assert_eq!(
        plan.writes,
        vec![
            Write::PutIf {
                key: Key::new(b"alpha/scope/ship-the-door".to_vec()),
                value: PINNED_CREATED.to_vec(),
                expect: Expect::Absent,
            },
            Write::PutIf {
                key: Key::new(b"alpha/scope/begin-the-work".to_vec()),
                value: PINNED_UPDATED.to_vec(),
                expect: Expect::Fingerprint(Fingerprint::new(OLD_ALPHA_FP.to_vec())),
            },
            Write::PutIf {
                key: Key::new(b"_trace/alpha/scope/begin-the-work/1".to_vec()),
                value: TRACE_ALPHA.to_vec(),
                expect: Expect::Absent,
            },
        ]
    );
    assert_eq!(ctx_core::sha256::hex(PINNED_CREATED), PINNED_CREATED_FP);
    assert_eq!(ctx_core::sha256::hex(PINNED_UPDATED), NEW_ALPHA_FP);
    assert_eq!(ctx_core::sha256::hex(OLD_ALPHA), OLD_ALPHA_FP);
    let answer = answer_door(&door, &data, &plan, &Landing::all()).expect("the answer lines");
    assert_eq!(
        String::from_utf8(answer).expect("utf8"),
        "{\"key\":\"alpha/scope/ship-the-door\",\"state\":\"created\",\"version\":1,\"fingerprint\":\"ac709fdf44208470db371c12487057a71e32b0db3d4e3bbde425759a20f4c02a\",\"trace\":\"\"}\n{\"key\":\"alpha/scope/begin-the-work\",\"state\":\"updated\",\"version\":2,\"fingerprint\":\"1c8b61f03a410257ebb8747ba964f3083b03bb26fdd890a0c3d609fa6dfebe9b\",\"trace\":\"_trace/alpha/scope/begin-the-work/1\"}\n"
    );
}

#[test]
fn door_carries_the_handed_caller_on_update_and_removal_traces_and_answers_with_it() {
    let fx = Fixture::new()
        .put(b"_decl/unit/scope", Some(&scope_decl()))
        .put(b"alpha/scope/ship-the-door", None)
        .put(b"_trace/alpha/scope/ship-the-door/removed", None)
        .put(b"alpha/scope/begin-the-work", Some(OLD_ALPHA))
        .put(b"_trace/alpha/scope/begin-the-work/removed", None)
        .address(
            "unit#one-wave-records-and-commands/finding/WHAT_IS_BUILT",
            AddressOutcome::Seen,
        );
    let caller = Caller::harness(b"ses_01".to_vec());
    let door = RecordDoor {
        module: b"unit",
        wire: PINNED_UNIT_REQUEST,
        now: NOW,
        date: DAY,
        caller: &caller,
    };
    let (data, decision) = drive(&door, &fx);
    let plan = planned(decision);
    let trace = match &plan.writes[2] {
        Write::PutIf { value, .. } => String::from_utf8(value.clone()).expect("trace utf8"),
        other => panic!("expected the trace put, got {other:?}"),
    };
    assert!(
        trace.starts_with(
            "record: \"unit#alpha/scope/begin-the-work\"\nversion: \"1\"\nat: \"2026-12-25T09:40:03.120544Z\"\nchange: \"changed\"\nwhy: \"the aim named the wrong door\"\npart: \"objective\"\ncaller: \"harness:ses_01\"\nunit: \"alpha\"\nscope: \"alpha/scope/begin-the-work\"\nfingerprint: \""
        ),
        "{trace}"
    );
    let answer = answer_door(&door, &data, &plan, &Landing::all())
        .expect("the answer lines with the handed caller");
    assert!(String::from_utf8(answer)
        .expect("answer utf8")
        .contains("\"key\":\"alpha/scope/begin-the-work\",\"state\":\"updated\""));

    let fx = Fixture::new()
        .put(b"_decl/memo", Some(&memo_decl()))
        .put(b"memo/m1", Some(OLD_MEMO));
    let caller = Caller::harness(b"ses_02".to_vec());
    let door = RecordDoor {
        module: b"store",
        wire: PINNED_REMOVAL_REQUEST,
        now: NOW,
        date: DAY,
        caller: &caller,
    };
    let (data, decision) = drive(&door, &fx);
    let plan = planned(decision);
    let trace = match &plan.writes[1] {
        Write::PutIf { value, .. } => String::from_utf8(value.clone()).expect("trace utf8"),
        other => panic!("expected the version trace put, got {other:?}"),
    };
    assert!(
        trace.starts_with(
            "record: \"store#memo/m1\"\nversion: \"1\"\nat: \"2026-12-25T09:40:03.120544Z\"\nchange: \"not_said\"\nwhy: \"the memo was let go\"\ncaller: \"harness:ses_02\"\nfingerprint: \""
        ),
        "{trace}"
    );
    let fixed = match &plan.writes[2] {
        Write::PutIf { value, .. } => String::from_utf8(value.clone()).expect("removal utf8"),
        other => panic!("expected the fixed removal record put, got {other:?}"),
    };
    assert_eq!(
        fixed,
        String::from_utf8(REMOVED_MEMO.to_vec()).expect("pinned utf8")
    );
    assert!(!fixed.contains("caller"));
    assert!(answer_door(&door, &data, &plan, &Landing::all()).is_some());
}

#[test]
fn door_writes_a_free_name_again_over_its_removal_record_with_the_next_version() {
    let free_decl = decl_bytes_with_remove(
        "store",
        "",
        "free",
        &["text: required block"],
        &[],
        Some("free"),
    );
    let wire = b"item=record\ncontainer=free\naddress=free/f1\nif-version=absent\ntext ::\n  the body again\n";
    let fx = Fixture::new()
        .put(b"_decl/free", Some(&free_decl))
        .put(b"free/f1", None)
        .put(b"_trace/free/f1/removed", Some(REMOVED_MEMO))
        .listing(
            b"_trace/free/f1/",
            &[
                b"_trace/free/f1/1",
                b"_trace/free/f1/2",
                b"_trace/free/f1/removed",
            ],
        );
    let door = RecordDoor {
        module: b"store",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let (data, decision) = drive(&door, &fx);
    let plan = planned(decision);
    assert_eq!(plan.writes.len(), 2);
    let Write::PutIf { key, value, expect } = &plan.writes[0] else {
        panic!("expected the new record's put");
    };
    assert_eq!(key.as_bytes(), b"free/f1");
    assert_eq!(expect, &Expect::Absent);
    let text = String::from_utf8(value.clone()).expect("utf8");
    assert!(text.contains("_version: \"3\"\n"), "{text}");
    assert!(text.contains("text ::\n  the body again\n"), "{text}");
    let Write::DeleteIf { key, expect } = &plan.writes[1] else {
        panic!("expected the fixed removal record's delete");
    };
    assert_eq!(key.as_bytes(), b"_trace/free/f1/removed");
    assert_eq!(
        expect,
        &Expect::Fingerprint(Fingerprint::new(
            ctx_core::record_write::trace::fingerprint(REMOVED_MEMO)
        ))
    );
    let answer = answer_door(&door, &data, &plan, &Landing::all()).expect("the answer line");
    let line = String::from_utf8(answer).expect("utf8");
    assert!(
        line.contains("\"key\":\"free/f1\",\"state\":\"created\",\"version\":3"),
        "{line}"
    );
    assert!(line.contains("\"trace\":\"\"}"), "{line}");
}

#[test]
fn door_pins_the_store_removal_batch_answer_and_removed_json() {
    let fx = Fixture::new()
        .put(b"_decl/memo", Some(&memo_decl()))
        .put(b"memo/m1", Some(OLD_MEMO));
    let door = RecordDoor {
        module: b"store",
        wire: PINNED_REMOVAL_REQUEST,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let (data, decision) = drive(&door, &fx);
    let plan = planned(decision);
    assert_eq!(
        plan.writes,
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
    let answer = answer_door(&door, &data, &plan, &Landing::all()).expect("the answer line");
    assert_eq!(
        String::from_utf8(answer).expect("utf8"),
        "{\"key\":\"memo/m1\",\"state\":\"removed\",\"version\":1,\"fingerprint\":\"9006bca7ae1a90b7b40e3710e323a10604b45897af573cfb1baec4c02418218f\",\"trace\":\"_trace/memo/m1/1\"}\n"
    );
    let removed = removed_answer(Function::RecordWrite, b"memo/m1", Some(REMOVED_MEMO))
        .expect("the fixed removal record parses")
        .expect("a removed answer");
    assert_eq!(
        String::from_utf8(removed_json(b"store", &removed)).expect("utf8"),
        "{\"namespace\":\"store\",\"key\":\"memo/m1\",\"state\":\"removed\",\"why\":\"the memo was let go\",\"at\":\"2026-12-25T09:40:03.120544Z\"}\n"
    );
    assert_eq!(
        removed_line(
            Function::RecordWrite,
            b"store",
            b"memo/m1",
            Some(REMOVED_MEMO)
        )
        .expect("reads"),
        Some(removed_json(b"store", &removed))
    );
    assert_eq!(
        removed_line(Function::RecordWrite, b"store", b"memo/m1", None).expect("absent"),
        None
    );
    let bad = removed_line(
        Function::RecordWrite,
        b"store",
        b"memo/m1",
        Some(b"garbage\n"),
    )
    .expect_err("malformed");
    assert_eq!(bad.code, ERR_ENTITY_EXISTS);
}

#[test]
fn door_refuses_removal_of_a_never_removed_container_and_permits_memo() {
    let note = b"text ::\n  keep me\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let fx = Fixture::new()
        .put(b"_decl/unit/note", Some(&note_decl()))
        .put(b"alpha/note/n1", Some(note));
    let wire = b"item=remove\ncontainer=unit/note\naddress=alpha/note/n1\nreason=let go\n";
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let (_, decision) = drive(&door, &fx);
    let r = refused(decision);
    assert_eq!(r.code, ERR_INVALID_TRANSITION);
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::KindNeverRemoved {
                container: b"unit/note".to_vec()
            },
            line: 0
        }
    );
}

#[test]
fn door_refuses_undeclared_containers_declaration_violations_and_mechanical_fields() {
    let wire = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/new\nobjective: \"x\"\nstatus: \"in_hand\"\n";
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let fx = Fixture::new()
        .put(b"_decl/unit/scope", None)
        .put(b"alpha/scope/new", None)
        .put(b"_trace/alpha/scope/new/removed", None);
    let r = refused(drive(&door, &fx).1);
    assert_eq!(r.code, ERR_SCHEMA_VIOLATION);
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::ContainerNotDeclared {
                container: b"unit/scope".to_vec()
            },
            line: 0
        }
    );

    // an undeclared field refuses against the declaration
    let wire = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/new\nobjective: \"x\"\nstatus: \"in_hand\"\ncolour: \"red\"\n";
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let fx = Fixture::new()
        .put(b"_decl/unit/scope", Some(&scope_decl()))
        .put(b"alpha/scope/new", None)
        .put(b"_trace/alpha/scope/new/removed", None);
    let r = refused(drive(&door, &fx).1);
    assert_eq!(r.code, ERR_SCHEMA_VIOLATION);
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::FieldNotDeclaredInContainer {
                field: b"colour".to_vec(),
                container: b"unit/scope".to_vec()
            },
            line: 0
        }
    );

    // a status value outside its moves refuses
    let wire = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/new\nobjective: \"x\"\nstatus: \"concluded\"\n";
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let fx = Fixture::new()
        .put(b"_decl/unit/scope", Some(&scope_decl()))
        .put(b"alpha/scope/new", None)
        .put(b"_trace/alpha/scope/new/removed", None);
    let r = refused(drive(&door, &fx).1);
    assert_eq!(r.code, ERR_INVALID_TRANSITION);
    assert!(matches!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::MoveRefused { .. },
            ..
        }
    ));

    // a supplied mechanical field refuses before the declaration rules
    let wire = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/new\nobjective: \"x\"\nstatus: \"in_hand\"\n_version: \"1\"\n";
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let fx = Fixture::new()
        .put(b"_decl/unit/scope", Some(&scope_decl()))
        .put(b"alpha/scope/new", None)
        .put(b"_trace/alpha/scope/new/removed", None);
    let r = refused(drive(&door, &fx).1);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::RecordMechanicalField {
            field: b"_version".to_vec()
        }
    );
}

#[test]
fn door_refuses_never_fields_bad_moves_and_a_missing_move_field() {
    let old_open = b"what ::\n  an idea\nstatus: \"OPEN\"\ndumped: \"2026-12-20\"\n_born: \"2026-12-20T08:00:00.000000Z\"\n_changed: \"2026-12-20T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let old_picked = b"what ::\n  an idea\nstatus: \"PICKED\"\ndumped: \"2026-12-20\"\npicked_by: \"u\"\n_born: \"2026-12-20T08:00:00.000000Z\"\n_changed: \"2026-12-20T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let run = |wire: &[u8], old: &[u8]| {
        let fx = Fixture::new()
            .put(b"_decl/idea", Some(&idea_decl()))
            .put(b"2026-12-20-a1b2c", Some(old));
        let door = RecordDoor {
            module: b"ideas",
            wire,
            now: NOW,
            date: DAY,
            caller: &Caller::none(),
        };
        refused(drive(&door, &fx).1)
    };

    let r = run(
        b"item=record\ncontainer=idea\naddress=2026-12-20-a1b2c\nif-version=1\nhow=changed\nwhy=rescheduled\nwhat ::\n  an idea\nstatus: \"OPEN\"\ndumped: \"2026-12-25\"\n",
        old_open,
    );
    assert_eq!(r.code, ERR_SCHEMA_VIOLATION);
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::NeverFieldChanged {
                field: b"dumped".to_vec(),
                container: b"idea".to_vec()
            },
            line: 0
        }
    );

    let r = run(
        b"item=record\ncontainer=idea\naddress=2026-12-20-a1b2c\nif-version=1\nhow=changed\nwhy=drop\nwhat ::\n  an idea\nstatus: \"DROPPED\"\ndumped: \"2026-12-20\"\nreason: \"let go\"\n",
        old_picked,
    );
    assert_eq!(r.code, ERR_INVALID_TRANSITION);
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::MoveRefused {
                from: b"PICKED".to_vec(),
                to: b"DROPPED".to_vec(),
                container: b"idea".to_vec()
            },
            line: 0
        }
    );

    let r = run(
        b"item=record\ncontainer=idea\naddress=2026-12-20-a1b2c\nif-version=1\nhow=changed\nwhy=drop\nwhat ::\n  an idea\nstatus: \"DROPPED\"\ndumped: \"2026-12-20\"\n",
        old_open,
    );
    assert_eq!(r.code, ERR_INVALID_TRANSITION);
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::MoveNeedsField {
                move_name: b"drop".to_vec(),
                field: b"reason".to_vec()
            },
            line: 0
        }
    );
}

#[test]
fn door_refuses_version_conditions_and_removed_name_reuse() {
    let scope = scope_decl();
    let run = |wire: &[u8], fx: Fixture| {
        let door = RecordDoor {
            module: b"unit",
            wire,
            now: NOW,
            date: DAY,
            caller: &Caller::none(),
        };
        refused(drive(&door, &fx).1)
    };
    let base = || {
        Fixture::new()
            .put(b"_decl/unit/scope", Some(&scope))
            .put(b"alpha/scope/begin-the-work", Some(OLD_ALPHA))
            .put(b"_trace/alpha/scope/begin-the-work/removed", None)
    };
    let r = run(
        b"item=record\ncontainer=unit/scope\naddress=alpha/scope/begin-the-work\nif-version=absent\nobjective: \"x\"\nstatus: \"in_hand\"\n",
        base(),
    );
    assert_eq!(r.code, ERR_ENTITY_EXISTS);
    assert_eq!(
        r.kind,
        RefusalKind::RecordAlreadyExists {
            record: b"alpha/scope/begin-the-work".to_vec(),
            version: 1
        }
    );
    let r = run(
        b"item=record\ncontainer=unit/scope\naddress=alpha/scope/begin-the-work\nif-version=2\nobjective: \"x\"\nstatus: \"in_hand\"\n",
        base(),
    );
    assert_eq!(r.code, ERR_CONFLICT);
    assert_eq!(
        r.kind,
        RefusalKind::RecordVersionConflict {
            record: b"alpha/scope/begin-the-work".to_vec(),
            expected: 2,
            found: 1
        }
    );
    let absent = Fixture::new()
        .put(b"_decl/unit/scope", Some(&scope))
        .put(b"alpha/scope/begin-the-work", None)
        .put(b"_trace/alpha/scope/begin-the-work/removed", None);
    let r = run(
        b"item=record\ncontainer=unit/scope\naddress=alpha/scope/begin-the-work\nif-version=1\nobjective: \"x\"\nstatus: \"in_hand\"\n",
        absent,
    );
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::RecordNotFound {
            record: b"alpha/scope/begin-the-work".to_vec()
        }
    );
    let removal_missing = Fixture::new()
        .put(b"_decl/memo", Some(&memo_decl()))
        .put(b"memo/m1", None);
    let removal_door = RecordDoor {
        module: b"store",
        wire: b"item=remove\ncontainer=memo\naddress=memo/m1\nreason=let go\n",
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let r = refused(drive(&removal_door, &removal_missing).1);
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);

    let reused = Fixture::new()
        .put(b"_decl/memo", Some(&memo_decl()))
        .put(b"memo/m1", None)
        .put(b"_trace/memo/m1/removed", Some(REMOVED_MEMO));
    let door = RecordDoor {
        module: b"store",
        wire: b"item=record\ncontainer=memo\naddress=memo/m1\ntext ::\n  a new memo\n",
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let r = refused(drive(&door, &reused).1);
    assert_eq!(r.code, ERR_ENTITY_EXISTS);
    assert_eq!(
        r.kind,
        RefusalKind::RecordRemovedNameReused {
            record: b"memo/m1".to_vec(),
            why: b"the memo was let go".to_vec()
        }
    );
    let malformed = Fixture::new()
        .put(b"_decl/memo", Some(&memo_decl()))
        .put(b"memo/m1", None)
        .put(b"_trace/memo/m1/removed", Some(b"not a removal\n"));
    let r = refused(drive(&door, &malformed).1);
    assert_eq!(r.code, ERR_ENTITY_EXISTS);
    assert_eq!(
        r.kind,
        RefusalKind::RecordRemovedNameReused {
            record: b"memo/m1".to_vec(),
            why: Vec::new()
        }
    );
}

#[test]
fn door_answers_an_equal_write_unchanged_and_honors_an_explicit_how() {
    let fx = Fixture::new()
        .put(b"_decl/unit/scope", Some(&scope_decl()))
        .put(b"alpha/scope/begin-the-work", Some(OLD_ALPHA))
        .put(b"_trace/alpha/scope/begin-the-work/removed", None);
    let wire = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/begin-the-work\nobjective: \"Ship the door\"\nstatus: \"in_hand\"\n";
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let (data, decision) = drive(&door, &fx);
    let plan = planned(decision);
    assert!(plan.writes.is_empty(), "an equal write lands nothing");
    let answer = answer_door(&door, &data, &plan, &Landing::all()).expect("the answer line");
    assert_eq!(
        String::from_utf8(answer).expect("utf8"),
        "{\"key\":\"alpha/scope/begin-the-work\",\"state\":\"unchanged\",\"version\":1,\"fingerprint\":\"c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b\",\"trace\":\"\"}\n"
    );
    assert_eq!(
        answer_lines(&[]),
        Vec::<u8>::new(),
        "no items answer no lines"
    );

    // an explicit `how=not_said` equal to the old record's `_change` is still unchanged
    let wire = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/begin-the-work\nhow=not_said\nobjective: \"Ship the door\"\nstatus: \"in_hand\"\n";
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let plan = planned(drive(&door, &fx).1);
    assert!(plan.writes.is_empty());

    // an explicit `how=changed` differing from `_change` is a change with a trace
    let wire = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/begin-the-work\nhow=changed\nwhy=corrected\nobjective: \"Ship the door\"\nstatus: \"in_hand\"\n";
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let (data, decision) = drive(&door, &fx);
    let plan = planned(decision);
    assert_eq!(plan.writes.len(), 2);
    assert!(matches!(
        plan.writes.first(),
        Some(Write::PutIf {
            key,
            expect: Expect::Fingerprint(fp),
            ..
        }) if key.as_bytes() == b"alpha/scope/begin-the-work" && fp.as_bytes() == OLD_ALPHA_FP
    ));
    assert!(matches!(
        plan.writes.get(1),
        Some(Write::PutIf { key, .. }) if key.as_bytes() == b"_trace/alpha/scope/begin-the-work/1"
    ));
    let answer = answer_door(&door, &data, &plan, &Landing::all()).expect("the answer line");
    assert!(String::from_utf8(answer)
        .expect("utf8")
        .contains("\"state\":\"updated\",\"version\":2"));
}

#[test]
fn door_aggregates_request_order_skips_unchanged_items_and_refuses_whole_on_one_bad_item() {
    let scope = scope_decl();
    let wire = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/begin-the-work\nobjective: \"Ship the door\"\nstatus: \"in_hand\"\nitem=record\ncontainer=unit/scope\naddress=alpha/scope/new\nif-version=absent\nobjective: \"New\"\nstatus: \"waiting\"\n";
    let fx = Fixture::new()
        .put(b"_decl/unit/scope", Some(&scope))
        .put(b"alpha/scope/begin-the-work", Some(OLD_ALPHA))
        .put(b"_trace/alpha/scope/begin-the-work/removed", None)
        .put(b"alpha/scope/new", None)
        .put(b"_trace/alpha/scope/new/removed", None);
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let (data, decision) = drive(&door, &fx);
    let plan = planned(decision);
    assert_eq!(plan.writes.len(), 1, "the unchanged item lands nothing");
    assert_eq!(
        plan.writes.first().map(|w| match w {
            Write::PutIf { key, .. } => key.as_bytes().to_vec(),
            _ => Vec::new(),
        }),
        Some(b"alpha/scope/new".to_vec())
    );
    let answer = answer_door(&door, &data, &plan, &Landing::all()).expect("the answer lines");
    let text = String::from_utf8(answer).expect("utf8");
    let mut lines = text.lines();
    assert!(lines.next().is_some_and(
        |l| l.starts_with("{\"key\":\"alpha/scope/begin-the-work\",\"state\":\"unchanged\"")
    ));
    assert!(lines
        .next()
        .is_some_and(|l| l.starts_with("{\"key\":\"alpha/scope/new\",\"state\":\"created\"")));

    // one bad item refuses the whole request, so no plan carries the first item's writes
    let wire = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/new\nif-version=absent\nobjective: \"New\"\nstatus: \"waiting\"\nitem=record\ncontainer=unit/ghost\naddress=alpha/ghost/g\nx: \"y\"\n";
    let fx = Fixture::new()
        .put(b"_decl/unit/scope", Some(&scope))
        .put(b"alpha/scope/new", None)
        .put(b"_trace/alpha/scope/new/removed", None)
        .put(b"_decl/unit/ghost", None)
        .put(b"alpha/ghost/g", None)
        .put(b"_trace/alpha/ghost/g/removed", None);
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let r = refused(drive(&door, &fx).1);
    assert_eq!(r.code, ERR_SCHEMA_VIOLATION);
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::ContainerNotDeclared {
                container: b"unit/ghost".to_vec()
            },
            line: 0
        }
    );
}

#[test]
fn door_refuses_a_failed_read_as_a_storage_read_refusal() {
    let mut fx = Fixture::new().put(b"_decl/unit/scope", Some(&scope_decl()));
    fx.fail_read = true;
    let door = RecordDoor {
        module: b"unit",
        wire: b"item=record\ncontainer=unit/scope\naddress=alpha/scope/new\nobjective: \"x\"\nstatus: \"in_hand\"\n",
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let r = refused(drive(&door, &fx).1);
    assert_eq!(r.function, Function::RecordWrite);
    assert_eq!(r.code, ERR_STORAGE_READ);
    assert!(matches!(r.kind, RefusalKind::ReadFailed { code: 2, .. }));
}

#[test]
fn door_checks_added_and_changed_references_and_skips_unchanged_old_ones() {
    let scope = scope_decl();
    let create = |ref_line: &str, fx: Fixture| {
        let wire = format!(
            "item=record\ncontainer=unit/scope\naddress=alpha/scope/new\nobjective: \"x\"\nstatus: \"in_hand\"\nref: \"{ref_line}\"\n"
        );
        let door = RecordDoor {
            module: b"unit",
            wire: wire.as_bytes(),
            now: NOW,
            date: DAY,
            caller: &Caller::none(),
        };
        refused(drive(&door, &fx).1)
    };
    let base = || {
        Fixture::new()
            .put(b"_decl/unit/scope", Some(&scope))
            .put(b"alpha/scope/new", None)
            .put(b"_trace/alpha/scope/new/removed", None)
    };
    let r = create("finding#WHAT_IS_BUILT", base());
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert!(matches!(r.kind, RefusalKind::RefShortForm { .. }));
    let r = create("unit#bad ref", base());
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert!(matches!(r.kind, RefusalKind::RefBrokenShape { .. }));
    let fx = base().address("unit#one-wave/finding/NOT_THERE", AddressOutcome::Missing);
    let r = create("unit#one-wave/finding/NOT_THERE", fx);
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert!(matches!(r.kind, RefusalKind::RefTargetMissing { .. }));
    let fx = base().address("notes#x/y/z", AddressOutcome::NoSuchOwner);
    let r = create("notes#x/y/z", fx);
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert!(matches!(r.kind, RefusalKind::RefOwnerNotInstalled { .. }));
    let fx = base().address("rhythm#work", AddressOutcome::NoGetVerb);
    let r = create("rhythm#work", fx);
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert!(matches!(r.kind, RefusalKind::RefOwnerNoGetVerb { .. }));

    // an unchanged old ref is not re-walked: the fixture holds no address answer, and the
    // update still plans
    let old = b"objective: \"Ship the door\"\nstatus: \"in_hand\"\nref: \"unit#ghost/finding/X\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let fx = Fixture::new()
        .put(b"_decl/unit/scope", Some(&scope))
        .put(b"alpha/scope/begin-the-work", Some(old))
        .put(b"_trace/alpha/scope/begin-the-work/removed", None);
    let wire = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/begin-the-work\nobjective: \"Ship the wire\"\nstatus: \"in_hand\"\nref: \"unit#ghost/finding/X\"\n";
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let (_, decision) = drive(&door, &fx);
    let plan = planned(decision);
    assert_eq!(plan.writes.len(), 2);
}

#[test]
fn door_replaces_whole_lists_unsets_omitted_fields_and_keeps_a_block_replace() {
    let decl = decl_bytes(
        "unit",
        "unit",
        "scope",
        &[
            "objective: required line",
            "criteria: optional line",
            "status: required line one-of waiting|in_hand|concluded|dropped",
            "tags: optional line list",
            "note: optional block",
        ],
        &[
            "begin from none to in_hand|waiting needs objective",
            "turn to from waiting to in_hand",
            "park from in_hand to waiting",
            "conclude from in_hand|waiting to concluded needs outcome",
            "drop from waiting|in_hand to dropped needs why",
            "reopen from concluded|dropped to waiting needs how, why",
        ],
        true,
    );
    let old = b"objective: \"Old\"\nstatus: \"in_hand\"\ntags: \"a\"\ntags: \"b\"\nnote ::\n  old body\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let wire = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/new\nif-version=1\nhow=changed\nwhy=edit\nobjective: \"New\"\nstatus: \"in_hand\"\ntags: \"c\"\ntags: \"a\"\nnote ::\n  new body\n";
    let fx = Fixture::new()
        .put(b"_decl/unit/scope", Some(&decl))
        .put(b"alpha/scope/new", Some(old))
        .put(b"_trace/alpha/scope/new/removed", None);
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let plan = planned(drive(&door, &fx).1);
    // the update action holds the whole new record with the list in new order and no old extras
    let Some(Write::PutIf { value, .. }) = plan.writes.first() else {
        panic!("expected an update put");
    };
    let text = String::from_utf8(value.clone()).expect("utf8");
    assert!(text.contains("tags: \"c\"\ntags: \"a\"\n"), "{text}");
    assert!(text.contains("note ::\n  new body\n"), "{text}");
    assert!(!text.contains("\"Old\""));
    assert!(!text.contains("old body"));

    // omitting an optional field unsets it
    let wire = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/new\nif-version=1\nhow=changed\nwhy=edit\nobjective: \"New\"\nstatus: \"in_hand\"\n";
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let plan = planned(drive(&door, &fx).1);
    let Some(Write::PutIf { value, .. }) = plan.writes.first() else {
        panic!("expected an update put");
    };
    let text = String::from_utf8(value.clone()).expect("utf8");
    assert!(!text.contains("tags:"));
    assert!(!text.contains("note"));
}

#[test]
fn door_takes_explicit_unit_and_scope_headers_over_its_context() {
    let scope = scope_decl();
    let wire = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/begin-the-work\nif-version=1\nhow=changed\nwhy=fixed\nunit=beta\nscope=beta/scope/other\nobjective: \"Ship the wire\"\nstatus: \"in_hand\"\n";
    let fx = Fixture::new()
        .put(b"_decl/unit/scope", Some(&scope))
        .put(b"alpha/scope/begin-the-work", Some(OLD_ALPHA))
        .put(b"_trace/alpha/scope/begin-the-work/removed", None);
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let plan = planned(drive(&door, &fx).1);
    let Some(Write::PutIf { key, value, .. }) = plan.writes.get(1) else {
        panic!("expected the trace put");
    };
    assert_eq!(key.as_bytes(), b"_trace/alpha/scope/begin-the-work/1");
    let text = String::from_utf8(value.clone()).expect("utf8");
    assert!(
        text.contains("unit: \"beta\"\nscope: \"beta/scope/other\"\n"),
        "{text}"
    );
}

#[test]
fn door_answers_only_after_the_landing_and_only_for_the_matching_plan() {
    let fx = Fixture::new()
        .put(b"_decl/memo", Some(&memo_decl()))
        .put(b"memo/m1", Some(OLD_MEMO));
    let door = RecordDoor {
        module: b"store",
        wire: PINNED_REMOVAL_REQUEST,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let (data, decision) = drive(&door, &fx);
    let plan = planned(decision);
    assert!(answer_door(&door, &data, &plan, &Landing::all()).is_some());
    let not_landed = Landing {
        writes: ctx_core::contract::Landed::NotAtAll {
            refusal: Refusal::new(
                Function::RecordWrite,
                ERR_CONFLICT,
                RefusalKind::RecordNotFound {
                    record: b"x".to_vec(),
                },
            ),
        },
        upkeep: None,
        notice: None,
    };
    assert!(answer_door(&door, &data, &plan, &not_landed).is_none());
    let mut wrong = plan.clone();
    wrong.writes.clear();
    assert!(answer_door(&door, &data, &wrong, &Landing::all()).is_none());
}

#[test]
fn door_refuses_a_declaration_whose_identity_does_not_match_the_namespace() {
    // the declaration key exists but its module field is `unit`, read in the `store` namespace
    let fx = Fixture::new()
        .put(b"_decl/memo", Some(&scope_decl()))
        .put(b"memo/m1", Some(OLD_MEMO));
    let door = RecordDoor {
        module: b"store",
        wire: PINNED_REMOVAL_REQUEST,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let r = refused(drive(&door, &fx).1);
    assert_eq!(r.code, ERR_SCHEMA_VIOLATION);
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::DeclarationModuleShape {
                module: b"unit".to_vec()
            },
            line: 0
        }
    );
}

#[test]
fn door_unit_scope_decl_parses_through_the_shared_declaration_reader() {
    // the fixture's declaration bytes are the real declaration record grammar
    let bytes = scope_decl();
    let rec = DeclarationRecord::parse_at(b"unit", b"_decl/unit/scope", &bytes)
        .expect("the fixture declaration parses at its key");
    let decl: Decl = rec.decl().expect("the typed declaration");
    assert_eq!(decl.container, b"unit/scope".to_vec());
    assert!(decl.remove_never());
}

#[test]
fn wire_parser_refuses_a_supplied_mechanical_field_at_item_shape() {
    for field in [b"_born".as_slice(), b"_changed", b"_change", b"_version"] {
        let mut wire = b"item=record\ncontainer=memo\naddress=memo/m1\ntext: \"x\"\n".to_vec();
        wire.extend_from_slice(field);
        wire.extend_from_slice(b": \"1\"\n");
        let r = parse_request(&wire).expect_err("a supplied mechanical field refuses");
        assert_eq!(r.function, Function::RecordWrite);
        assert_eq!(r.code, ERR_INVALID_ARGUMENT);
        assert_eq!(
            r.kind,
            RefusalKind::RecordMechanicalField {
                field: field.to_vec()
            }
        );
    }
}

#[test]
fn door_refuses_a_mechanical_field_before_container_and_version_checks() {
    // an undeclared container beside a mechanical field: the item-shape refusal wins
    let wire = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/new\nobjective: \"x\"\nstatus: \"in_hand\"\n_version: \"1\"\n";
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let fx = Fixture::new()
        .put(b"alpha/scope/new", None)
        .put(b"_trace/alpha/scope/new/removed", None);
    let r = refused(drive(&door, &fx).1);
    assert_eq!(r.function, Function::RecordWrite);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::RecordMechanicalField {
            field: b"_version".to_vec()
        }
    );

    // a version condition miss beside a mechanical field: the item-shape refusal wins
    let wire = b"item=record\ncontainer=unit/scope\naddress=alpha/scope/begin-the-work\nif-version=2\nobjective: \"x\"\nstatus: \"in_hand\"\n_version: \"2\"\n";
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let fx = Fixture::new()
        .put(b"_decl/unit/scope", Some(&scope_decl()))
        .put(b"alpha/scope/begin-the-work", Some(OLD_ALPHA))
        .put(b"_trace/alpha/scope/begin-the-work/removed", None);
    let r = refused(drive(&door, &fx).1);
    assert_eq!(r.function, Function::RecordWrite);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::RecordMechanicalField {
            field: b"_version".to_vec()
        }
    );
}

#[test]
fn door_checks_declared_reference_valued_fields_on_create_and_changed_value() {
    let wait = decl_bytes(
        "unit",
        "unit",
        "wait",
        &[
            "on: required line",
            "for: optional line",
            "about: optional line list",
            "finding: optional line",
            "description: optional line",
        ],
        &[],
        true,
    );
    let base = || {
        Fixture::new()
            .put(b"_decl/unit/wait", Some(&wait))
            .put(b"alpha/wait/w1", None)
            .put(b"_trace/alpha/wait/w1/removed", None)
    };
    let create = |fields: &str, fx: Fixture| {
        let wire = format!(
            "item=record\ncontainer=unit/wait\naddress=alpha/wait/w1\non: \"human\"\nfor: \"the copy review\"\n{fields}"
        );
        let door = RecordDoor {
            module: b"unit",
            wire: wire.as_bytes(),
            now: NOW,
            date: DAY,
            caller: &Caller::none(),
        };
        refused(drive(&door, &fx).1)
    };

    // a broken shape on a declared reference field refuses on create
    let r = create("finding: \"unit#bad ref\"\n", base());
    assert_eq!(r.function, Function::RecordWrite);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::RefBrokenShape {
            reference: b"unit#bad ref".to_vec()
        }
    );
    // a retired short form inside a declared list field refuses on create
    let r = create("about: \"finding#OLD\"\n", base());
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::RefShortForm {
            reference: b"finding#OLD".to_vec()
        }
    );
    // a missing target on a declared line field refuses on create
    let r = create(
        "finding: \"unit#alpha/finding/NOPE\"\n",
        base().address("unit#alpha/finding/NOPE", AddressOutcome::Missing),
    );
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::RefTargetMissing {
            reference: b"unit#alpha/finding/NOPE".to_vec()
        }
    );
    // a missing target on one item of a declared list field refuses on create
    let r = create(
        "about: \"unit#alpha/scope/gone\"\n",
        base().address("unit#alpha/scope/gone", AddressOutcome::Missing),
    );
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::RefTargetMissing {
            reference: b"unit#alpha/scope/gone".to_vec()
        }
    );
    // a declared field outside the reference-valued names is not walked
    let wire = b"item=record\ncontainer=unit/wait\naddress=alpha/wait/w1\non: \"human\"\nfor: \"the copy review\"\ndescription: \"not an address\"\n";
    let door = RecordDoor {
        module: b"unit",
        wire,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let plan = planned(drive(&door, &base()).1);
    assert_eq!(plan.writes.len(), 1);

    // a changed declared reference value refuses on update
    let old = b"on: \"human\"\nfor: \"the copy review\"\nfinding: \"unit#ghost/finding/G\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let old_fx = || {
        Fixture::new()
            .put(b"_decl/unit/wait", Some(&wait))
            .put(b"alpha/wait/w1", Some(old))
            .put(b"_trace/alpha/wait/w1/removed", None)
    };
    let changed = b"item=record\ncontainer=unit/wait\naddress=alpha/wait/w1\nif-version=1\nhow=changed\nwhy=a correction\non: \"human\"\nfor: \"the copy review\"\nfinding: \"unit#alpha/finding/NEW\"\n";
    let door = RecordDoor {
        module: b"unit",
        wire: changed,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let r = refused(
        drive(
            &door,
            &old_fx().address("unit#alpha/finding/NEW", AddressOutcome::Missing),
        )
        .1,
    );
    assert_eq!(r.function, Function::RecordWrite);
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::RefTargetMissing {
            reference: b"unit#alpha/finding/NEW".to_vec()
        }
    );

    // an unchanged old declared reference is not re-walked: the fixture holds no address
    // answer for the old ghost target and the update still plans
    let unchanged = b"item=record\ncontainer=unit/wait\naddress=alpha/wait/w1\nif-version=1\nhow=changed\nwhy=a correction\non: \"human\"\nfor: \"the copy review\"\nfinding: \"unit#ghost/finding/G\"\n";
    let door = RecordDoor {
        module: b"unit",
        wire: unchanged,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let plan = planned(drive(&door, &old_fx()).1);
    assert_eq!(plan.writes.len(), 2);
}

#[test]
fn door_checks_ref_units_and_handed_from_as_references() {
    let lane = decl_bytes(
        "unit",
        "unit",
        "lane",
        &[
            "brief: required line",
            "ref_units: optional line list",
            "handed_from: optional line",
        ],
        &[],
        true,
    );
    let base = || {
        Fixture::new()
            .put(b"_decl/unit/lane", Some(&lane))
            .put(b"alpha/lane/l1", None)
            .put(b"_trace/alpha/lane/l1/removed", None)
    };
    let run = |wire: &str, target: &str| {
        let door = RecordDoor {
            module: b"unit",
            wire: wire.as_bytes(),
            now: NOW,
            date: DAY,
            caller: &Caller::none(),
        };
        refused(drive(&door, &base().address(target, AddressOutcome::Missing)).1)
    };
    let r = run(
        "item=record\ncontainer=unit/lane\naddress=alpha/lane/l1\nbrief: \"b\"\nref_units: \"unit#ghost\"\n",
        "unit#ghost",
    );
    assert_eq!(r.function, Function::RecordWrite);
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::RefTargetMissing {
            reference: b"unit#ghost".to_vec()
        }
    );
    let r = run(
        "item=record\ncontainer=unit/lane\naddress=alpha/lane/l1\nbrief: \"b\"\nhanded_from: \"unit#alpha/scope/gone\"\n",
        "unit#alpha/scope/gone",
    );
    assert_eq!(r.function, Function::RecordWrite);
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::RefTargetMissing {
            reference: b"unit#alpha/scope/gone".to_vec()
        }
    );
}

#[test]
fn door_actual_finding_declaration_refuses_a_successor_change_and_replace_sets_it() {
    let decl = finding_declaration(NOW).emit();
    let old = b"statement: \"Stands\"\nstatus: \"stands\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let base = || {
        Fixture::new()
            .put(b"_decl/unit/finding", Some(&decl))
            .put(b"alpha/finding/F", Some(old))
            .put(b"_trace/alpha/finding/F/1", None)
    };
    let direct = b"item=record\ncontainer=unit/finding\naddress=alpha/finding/F\nif-version=1\nhow=changed\nwhy=a correction\nstatement: \"Stands\"\nstatus: \"stands\"\nsuccessor: \"unit#alpha/finding/NEXT\"\n";
    let door = RecordDoor {
        module: b"unit",
        wire: direct,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let r = refused(drive(&door, &base()).1);
    assert_eq!(r.function, Function::RecordWrite);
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
    let replace = b"item=record\ncontainer=unit/finding\naddress=alpha/finding/F\nif-version=1\nhow=changed\nwhy=replaced\nstatement: \"Stands\"\nstatus: \"replaced\"\nsuccessor: \"unit#alpha/finding/NEXT\"\n";
    let door = RecordDoor {
        module: b"unit",
        wire: replace,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let plan = planned(
        drive(
            &door,
            &base().address("unit#alpha/finding/NEXT", AddressOutcome::Seen),
        )
        .1,
    );
    assert_eq!(plan.writes.len(), 2);
}

#[test]
fn wire_parser_refuses_a_repeated_address_across_items() {
    let two = b"item=record\ncontainer=memo\naddress=memo/m1\nif-version=1\ntext: \"a\"\nitem=record\ncontainer=memo\naddress=memo/m1\nif-version=1\ntext: \"b\"\n";
    assert_eq!(
        parse_err(two),
        (
            2,
            P::RepeatedAddress {
                address: b"memo/m1".to_vec(),
                first_item: 1
            }
        )
    );
    let mixed = b"item=record\ncontainer=memo\naddress=memo/m1\nif-version=1\ntext: \"a\"\nitem=remove\ncontainer=memo\naddress=memo/m1\nreason=let go\n";
    assert_eq!(
        parse_err(mixed),
        (
            2,
            P::RepeatedAddress {
                address: b"memo/m1".to_vec(),
                first_item: 1
            }
        )
    );
    let later = b"item=record\ncontainer=memo\naddress=memo/a\ntext: \"a\"\nitem=record\ncontainer=memo\naddress=memo/b\ntext: \"b\"\nitem=remove\ncontainer=memo\naddress=memo/a\nreason=let go\n";
    assert_eq!(
        parse_err(later),
        (
            3,
            P::RepeatedAddress {
                address: b"memo/a".to_vec(),
                first_item: 1
            }
        )
    );
    // the address alone names the record: a second item under another container header still
    // targets the same stored key
    let other_container = b"item=record\ncontainer=memo\naddress=memo/m1\ntext: \"a\"\nitem=record\ncontainer=other\naddress=memo/m1\ntext: \"b\"\n";
    assert_eq!(
        parse_err(other_container),
        (
            2,
            P::RepeatedAddress {
                address: b"memo/m1".to_vec(),
                first_item: 1
            }
        )
    );
}

#[test]
fn door_refuses_a_repeated_address_whole_with_no_plan_so_nothing_lands_or_traces() {
    let fx = Fixture::new()
        .put(b"_decl/memo", Some(&memo_decl()))
        .put(b"memo/m1", Some(OLD_MEMO));
    let two = b"item=record\ncontainer=memo\naddress=memo/m1\nif-version=1\nwhy=first\ntext ::\n  first value\nitem=record\ncontainer=memo\naddress=memo/m1\nif-version=1\nwhy=second\ntext ::\n  second value\n";
    let door = RecordDoor {
        module: b"store",
        wire: two,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let (_, decision) = drive(&door, &fx);
    let r = refused(decision);
    assert_eq!(r.function, Function::RecordWrite);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RecordWire {
            item: 2,
            problem: P::RepeatedAddress {
                address: b"memo/m1".to_vec(),
                first_item: 1
            }
        }
    );
    let mixed = b"item=record\ncontainer=memo\naddress=memo/m1\nif-version=1\ntext ::\n  first value\nitem=remove\ncontainer=memo\naddress=memo/m1\nreason=let go\n";
    let door = RecordDoor {
        module: b"store",
        wire: mixed,
        now: NOW,
        date: DAY,
        caller: &Caller::none(),
    };
    let (_, decision) = drive(&door, &fx);
    let r = refused(decision);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RecordWire {
            item: 2,
            problem: P::RepeatedAddress {
                address: b"memo/m1".to_vec(),
                first_item: 1
            }
        }
    );
}
