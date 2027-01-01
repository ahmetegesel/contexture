//! Direct tests of refusal lines that name their next act: the rhythm address, the turn-to
//! status texts, and the names-nothing address kinds from the scope 1 table.

#![cfg(test)]

use std::collections::{HashMap, HashSet};

use ctx_core::contract::{
    AddressOutcome, Ask, Code, Data, Decision, GroupAnswer, Lacked, ListAnswer, RefusalKind,
    RhythmInForce, RhythmStep, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION,
};
use ctx_core::job::{Caller, Job, RecordFlag, RecordJob};
use ctx_core::unit_records::declarations::unit_declarations;

const NOW: &str = "2026-12-25T10:00:00.000001Z";
const TODAY: &str = "2026-12-25";

struct Fake {
    keys: HashMap<Vec<u8>, Vec<u8>>,
    rhythms: HashMap<Vec<u8>, Vec<RhythmStep>>,
    seen: HashSet<Vec<u8>>,
}

impl Fake {
    fn new() -> Fake {
        let mut f = Fake {
            keys: HashMap::new(),
            rhythms: HashMap::new(),
            seen: HashSet::new(),
        };
        for d in unit_declarations(NOW.as_bytes()) {
            f.keys.insert(d.key().expect("key"), d.emit());
        }
        f
    }

    fn put(&mut self, key: &str, value: &str) {
        self.keys
            .insert(key.as_bytes().to_vec(), value.as_bytes().to_vec());
    }

    fn answer(&self, lack: &Lacked) -> Ask {
        match lack {
            Lacked::Group { keys } => {
                let vals = keys
                    .iter()
                    .map(|k| self.keys.get(k.as_bytes()).cloned())
                    .collect();
                Ask::Group {
                    keys: keys.clone(),
                    answer: GroupAnswer::Keys(vals),
                }
            }
            Lacked::Prefix { prefix } => {
                let mut keys: Vec<Vec<u8>> = self
                    .keys
                    .keys()
                    .filter(|k| {
                        k.starts_with(prefix.as_bytes())
                            && !k.starts_with(b"_decl")
                            && !k.starts_with(b"_trace")
                    })
                    .cloned()
                    .collect();
                keys.sort();
                Ask::Prefix {
                    prefix: prefix.clone(),
                    answer: ListAnswer::Keys(keys),
                }
            }
            Lacked::Address { address } => {
                let a = address.as_bytes();
                let seen = self.seen.contains(a)
                    || match a.strip_prefix(b"unit#") {
                        Some(rest) => self.keys.contains_key(rest),
                        None => self.rhythms.contains_key(a),
                    };
                Ask::Address {
                    address: address.clone(),
                    answer: Ok(if seen {
                        AddressOutcome::Seen
                    } else {
                        AddressOutcome::Missing
                    }),
                }
            }
            Lacked::RhythmInForce { name } => {
                let answer = match name {
                    Some(n) => match self.rhythms.get(n.as_slice()) {
                        Some(steps) => RhythmInForce::Steps {
                            declared: n.clone(),
                            steps: steps.clone(),
                        },
                        None => RhythmInForce::Missing,
                    },
                    None => RhythmInForce::Present,
                };
                Ask::RhythmInForce {
                    name: name.clone(),
                    answer: Ok(answer),
                }
            }
            other => panic!("unsupported lack {other:?}"),
        }
    }
}

fn rj(operands: &[&str], flags: &[(&str, Option<&str>)]) -> RecordJob {
    RecordJob {
        caller: Caller::module(b"test".to_vec()),
        operands: operands.iter().map(|s| s.as_bytes().to_vec()).collect(),
        flags: flags
            .iter()
            .map(|(n, v)| RecordFlag {
                name: n.as_bytes().to_vec(),
                value: v.map(|s| s.as_bytes().to_vec()),
            })
            .collect(),
        stdin: Vec::new(),
        now: NOW.as_bytes().to_vec(),
        today: TODAY.as_bytes().to_vec(),
        lane: None,
        json: false,
    }
}

fn job_of(variant: fn(RecordJob) -> Job, operands: &[&str], flags: &[(&str, Option<&str>)]) -> Job {
    variant(rj(operands, flags))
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
        Decision::Refused(r) => (refusal_line(&r), r.code),
        other => panic!("expected refusal, got {other:?}"),
    }
}

fn unit_record(unit: &str, status: &str) -> String {
    format!(
        "title: \"{unit}\"\nobjective: \"Objective\"\nstatus: \"{status}\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    )
}

fn scope_record(objective: &str, status: &str, part_of: &str) -> String {
    format!(
        "objective: \"{objective}\"\nstatus: \"{status}\"\npart_of: \"{part_of}\"\ntitle: \"Scope\"\n_born: \"2026-12-25T09:01:00.000002Z\"\n_changed: \"2026-12-25T09:01:00.000002Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    )
}

fn note_record(text: &str) -> String {
    format!(
        "text: \"{text}\"\nstatus: \"in_front\"\n_born: \"2026-12-25T09:02:00.000003Z\"\n_changed: \"2026-12-25T09:02:00.000003Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    )
}

fn lane_record(brief_body: &str, handed: &str) -> String {
    format!(
        "brief ::\n{brief_body}\nhanded_from: \"{handed}\"\n_born: \"2026-12-25T09:05:00.000005Z\"\n_changed: \"2026-12-25T09:05:00.000005Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    )
}

// ---------------------------------------------------------------- Part A next acts

#[test]
fn p02_get_rhythm_address_names_rhythm_show_and_list() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active"));
    let (line, code) = refused(&f, job_of(Job::RecordGet, &["rhythm#authoring"], &[]));
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: get: rhythm#authoring names nothing; a rhythm is not a record address, read it by name with ctx rhythm show authoring (ctx rhythm list lists every rhythm)"
    );
}

#[test]
fn p10_sibling_turn_to_concluded_and_dropped_scopes_name_reopen() {
    for (scope, status) in [("done-scope", "concluded"), ("dropped-scope", "dropped")] {
        let mut f = Fake::new();
        f.put("u", &unit_record("u", "active"));
        f.put(
            &format!("u/scope/{scope}"),
            &scope_record("Obj", status, "unit#u"),
        );
        let (line, code) = refused(&f, job_of(Job::RecordScopeTurnTo, &["u", scope], &[]));
        assert_eq!(code, ERR_INVALID_TRANSITION);
        assert_eq!(
            line,
            format!(
                "refused: scope turn-to: {scope} is {status}; only a waiting scope turns to, reopen it first with ctx unit scope reopen u {scope} --changed=\"<why>\" (or --wrong=\"<why>\")"
            )
        );
    }
}

// ---------------------------------------------------------------- Part B kind lines

#[test]
fn b1_get_scope_names_nothing_names_scope_address_and_load() {
    let mut f = Fake::new();
    f.put(
        "hookqueue-retries",
        &unit_record("hookqueue-retries", "active"),
    );
    let (line, code) = refused(
        &f,
        job_of(Job::RecordGet, &["hookqueue-retries/scope/read-docs"], &[]),
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: get: hookqueue-retries/scope/read-docs names nothing; a scope address is unit#hookqueue-retries/scope/<slug>, with ctx unit load hookqueue-retries listing the scopes that exist (in a lane, ctx unit load hookqueue-retries --lane=<lane> shows its brief and handed scope)"
    );
}

#[test]
fn b1_plan_tick_missing_scope_case_13_names_scope_address_and_load() {
    let mut f = Fake::new();
    f.put(
        "release-provenance-fix",
        &unit_record("release-provenance-fix", "active"),
    );
    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordPlanTick,
            &["release-provenance-fix", "release-provenance-fix"],
            &[("line", Some("1,2,3"))],
        ),
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: plan tick: release-provenance-fix names nothing in unit release-provenance-fix; a scope address is unit#release-provenance-fix/scope/<slug>, with ctx unit load release-provenance-fix listing the scopes that exist"
    );
}

#[test]
fn b1_note_add_about_this_case_7_names_scope_address_and_none_option() {
    let mut f = Fake::new();
    f.put("taxcalc-v24", &unit_record("taxcalc-v24", "active"));
    f.put(
        "taxcalc-v24/scope/v24-compliance",
        &scope_record("Compliance", "in_hand", "unit#taxcalc-v24"),
    );
    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordNoteAdd,
            &["taxcalc-v24"],
            &[("what", Some("x")), ("about", Some("this"))],
        ),
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: note add: this names nothing in unit taxcalc-v24; a scope address is unit#taxcalc-v24/scope/<slug>, or none (--about=none), with ctx unit load taxcalc-v24 listing the scopes that exist"
    );
}

#[test]
fn b1_note_add_about_absent_scope_case_9_names_scope_address_and_load() {
    let mut f = Fake::new();
    f.put(
        "ratecard-annual-billing",
        &unit_record("ratecard-annual-billing", "active"),
    );
    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordNoteAdd,
            &["ratecard-annual-billing"],
            &[("what", Some("x")), ("about", Some("cli-region-json"))],
        ),
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: note add: cli-region-json names nothing in unit ratecard-annual-billing; a scope address is unit#ratecard-annual-billing/scope/<slug>, or none (--about=none), with ctx unit load ratecard-annual-billing listing the scopes that exist"
    );
}

#[test]
fn b1_finding_replace_in_missing_scope_case_20_names_scope_address_and_load() {
    let mut f = Fake::new();
    f.put("annual-billing", &unit_record("annual-billing", "active"));
    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordFindingReplace,
            &["annual-billing", "CLI_FOOTER_SIGNOFF"],
            &[
                ("replaces", Some("OLD_FINDING")),
                ("statement", Some("S")),
                ("reason", Some("R")),
                ("in", Some("cli-region-json")),
            ],
        ),
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: finding replace: cli-region-json names nothing in unit annual-billing; a scope address is unit#annual-billing/scope/<slug>, with ctx unit load annual-billing listing the scopes that exist (or drop --in)"
    );
}

#[test]
fn b1_note_add_ref_scope_value_p03_names_scope_address_and_drop_flag() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active"));
    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordNoteAdd,
            &["u"],
            &[
                ("what", Some("note")),
                ("about", Some("none")),
                ("ref", Some("unit#nope/scope/nope")),
            ],
        ),
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: note add: unit#nope/scope/nope names nothing; a scope address is unit#nope/scope/<slug>, with ctx unit load nope listing the scopes that exist, or drop the flag (--ref)"
    );
}

#[test]
fn b2_get_wait_case_1_names_wait_address_and_load() {
    let mut f = Fake::new();
    f.put(
        "settlement-billing-v2-5",
        &unit_record("settlement-billing-v2-5", "active"),
    );
    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordGet,
            &["unit#settlement-billing-v2-5/wait/w2"],
            &[],
        ),
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: get: unit#settlement-billing-v2-5/wait/w2 names nothing; a wait address is unit#settlement-billing-v2-5/wait/<id>, with ctx unit load settlement-billing-v2-5 listing the open waits"
    );
}

#[test]
fn b3_note_add_puts_right_case_12_names_note_address_and_load() {
    let mut f = Fake::new();
    f.put(
        "annual-billing-discount",
        &unit_record("annual-billing-discount", "active"),
    );
    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordNoteAdd,
            &["annual-billing-discount"],
            &[
                ("what", Some("x")),
                ("puts-right", Some("annual-billing-discount/note/n1")),
            ],
        ),
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: note add: annual-billing-discount/note/n1 names nothing; a note address is unit#annual-billing-discount/note/<id>, with ctx unit load annual-billing-discount listing the notes in front with their ids"
    );
}

#[test]
fn b3_scope_conclude_digests_note_id_case_19_names_entry_address_and_drop() {
    let mut f = Fake::new();
    f.put("quote-summary", &unit_record("quote-summary", "active"));
    f.put(
        "quote-summary/scope/implement-quote-summary",
        &scope_record("Implement", "in_hand", "unit#quote-summary"),
    );
    f.put("quote-summary/note/n1", &note_record("a note"));
    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordScopeConclude,
            &["quote-summary", "implement-quote-summary"],
            &[("outcome", Some("Done")), ("digests", Some("n1"))],
        ),
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: scope conclude: n1 is not an entry address of this unit; --digests takes an old entry address of this unit, unit#quote-summary/entry/<slug>, and ctx unit load quote-summary lists the old entries (a note is not digested here; notes about the scope leave the front when it concludes, so drop --digests)"
    );
}

#[test]
fn b3_get_note_names_nothing_names_note_address_and_load() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active"));
    let (line, code) = refused(&f, job_of(Job::RecordGet, &["unit#u/note/n404"], &[]));
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: get: unit#u/note/n404 names nothing; a note address is unit#u/note/<id>, with ctx unit load u listing the notes in front with their ids"
    );
}

#[test]
fn b4_history_bare_unit_case_6_names_unit_address_and_list() {
    let mut f = Fake::new();
    f.put(
        "ledgerkit-v2-5-settlement",
        &unit_record("ledgerkit-v2-5-settlement", "active"),
    );
    let (line, code) = refused(
        &f,
        job_of(Job::RecordHistory, &["ledgerkit-v2-5-settlement"], &[]),
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: history: ledgerkit-v2-5-settlement names nothing; a unit address is unit#ledgerkit-v2-5-settlement, with ctx unit list listing the units that exist (--all includes closed units)"
    );
}

#[test]
fn b5_lane_record_ref_report_section_case_8_names_section_address_and_report_act() {
    let mut f = Fake::new();
    f.put(
        "payledger-verify",
        &unit_record("payledger-verify", "active"),
    );
    f.put(
        "payledger-verify/lane/verify-payouts",
        &lane_record("  goal: Verify payouts", "unit#payledger-verify"),
    );
    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordLaneRecord,
            &["payledger-verify", "verify-payouts"],
            &[
                ("what", Some("found defect")),
                ("slug", Some("found-defect")),
                (
                    "ref",
                    Some("unit#payledger-verify/lane/verify-payouts/report/EVIDENCE"),
                ),
            ],
        ),
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: lane record: unit#payledger-verify/lane/verify-payouts/report/EVIDENCE names nothing; a lane report section address is unit#payledger-verify/lane/verify-payouts/report/<SECTION>, written only after ctx unit lane report payledger-verify verify-payouts (ctx unit get unit#payledger-verify/lane/verify-payouts/brief shows the brief, or drop the flag (--ref))"
    );
}

#[test]
fn b5_get_lane_report_section_names_nothing_names_section_address_and_report_act() {
    let mut f = Fake::new();
    f.put("garden", &unit_record("garden", "active"));
    f.put(
        "garden/lane/read-datasheet",
        "brief ::\n  goal: Read the datasheet\n  report: RESULT :: what it carries\nreport ::\n  RESULT ::\n    3.3 V supply\nhanded_from: \"unit#garden\"\n_born: \"2026-12-25T09:05:01.000005Z\"\n_changed: \"2026-12-25T09:05:01.000005Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordGet,
            &["unit#garden/lane/read-datasheet/report/NO_SUCH"],
            &[],
        ),
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: get: unit#garden/lane/read-datasheet/report/NO_SUCH names nothing; a lane report section address is unit#garden/lane/read-datasheet/report/<SECTION>, a head the written report holds, and ctx unit get unit#garden/lane/read-datasheet shows the brief, journal, and the report's sections (ctx unit lane report garden read-datasheet writes the report)"
    );
}

#[test]
fn f1_scope_conclude_digests_names_entry_address_and_drop_option_by_kind() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active"));
    f.put("u/scope/s", &scope_record("Obj", "in_hand", "unit#u"));
    f.put("u/note/n1", &note_record("a note"));
    f.put(
        "u/wait/w1",
        "on: \"human\"\nfor: \"x\"\nstatus: \"open\"\n_version: \"1\"\n",
    );
    f.put(
        "u/finding/F",
        "statement: \"stands\"\nstatus: \"stands\"\n_version: \"1\"\n",
    );
    f.put("other", &unit_record("other", "active"));
    f.put(
        "other/entry/old",
        "what: \"old\"\ndate: \"2026-12-19\"\nstatus: \"in_front\"\n_version: \"1\"\n",
    );
    let next = "--digests takes an old entry address of this unit, unit#u/entry/<slug>, and ctx unit load u lists the old entries (a note is not digested here; notes about the scope leave the front when it concludes, so drop --digests)";
    for value in [
        "n1",
        "unit#u/note/n1",
        "unit#u/scope/s",
        "unit#u/wait/w1",
        "unit#u/finding/F",
        "unit#other/entry/old",
        "unit#u/entry/",
        "unit#u/entry/a/b",
        "unit#u/entry",
    ] {
        let (line, code) = refused(
            &f,
            job_of(
                Job::RecordScopeConclude,
                &["u", "s"],
                &[("outcome", Some("Done")), ("digests", Some(value))],
            ),
        );
        assert_eq!(code, ERR_ENTITY_NOT_FOUND);
        assert_eq!(
            line,
            format!(
                "refused: scope conclude: {value} is not an entry address of this unit; {next}"
            )
        );
    }
    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordScopeConclude,
            &["u", "s"],
            &[
                ("outcome", Some("Done")),
                ("digests", Some("unit#u/entry/gone")),
            ],
        ),
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        format!("refused: scope conclude: unit#u/entry/gone names nothing; {next}")
    );
    f.put(
        "u/entry/old",
        "what: \"old\"\ndate: \"2026-12-19\"\nstatus: \"in_front\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    let (decision, _) = run(
        &f,
        job_of(
            Job::RecordScopeConclude,
            &["u", "s"],
            &[
                ("outcome", Some("Done")),
                ("digests", Some("unit#u/entry/old")),
            ],
        ),
    );
    assert!(
        matches!(decision, Decision::Planned(_)),
        "an existing entry address of this unit is accepted, got {decision:?}"
    );
}

#[test]
fn f3_get_prefixed_unit_address_miss_names_unit_address_and_list() {
    let f = Fake::new();
    let (line, code) = refused(&f, job_of(Job::RecordGet, &["unit#nosuch-unit"], &[]));
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: get: unit#nosuch-unit names nothing; a unit address is unit#nosuch-unit, with ctx unit list listing the units that exist (--all includes closed units)"
    );
}

#[test]
fn f3_get_bare_unit_name_miss_names_unit_address_and_list() {
    let f = Fake::new();
    let (line, code) = refused(&f, job_of(Job::RecordGet, &["nosuch-unit"], &[]));
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: get: nosuch-unit names nothing; a unit address is unit#nosuch-unit, with ctx unit list listing the units that exist (--all includes closed units)"
    );
}

#[test]
fn f3_history_prefixed_unit_address_miss_names_unit_address_and_list() {
    let f = Fake::new();
    let (line, code) = refused(&f, job_of(Job::RecordHistory, &["unit#nosuch-unit"], &[]));
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: history: unit#nosuch-unit names nothing; a unit address is unit#nosuch-unit, with ctx unit list listing the units that exist (--all includes closed units)"
    );
}

#[test]
fn o1_conclude_open_parts_with_two_parts_names_both_children_and_never_the_parent() {
    let mut f = Fake::new();
    f.put("w", &unit_record("w", "active"));
    f.put(
        "w/scope/parent",
        &scope_record("Parent", "in_hand", "unit#w"),
    );
    f.put(
        "w/scope/child",
        &scope_record("Child", "waiting", "unit#w/scope/parent"),
    );
    f.put(
        "w/scope/child2",
        &scope_record("Child2", "in_hand", "unit#w/scope/parent"),
    );
    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordScopeConclude,
            &["w", "parent"],
            &[("outcome", Some("Done"))],
        ),
    );
    assert_eq!(code, ERR_INVALID_TRANSITION);
    assert_eq!(
        line,
        "refused: scope conclude: scope parent has open parts child, child2; conclude or drop each part first (ctx unit scope conclude unit#w/scope/child --outcome=\"...\", or ctx unit scope drop unit#w/scope/child --why=\"...\"; ctx unit scope conclude unit#w/scope/child2 --outcome=\"...\", or ctx unit scope drop unit#w/scope/child2 --why=\"...\"), or change the part's own part_of with ctx unit scope update unit#w/scope/child --part=part_of --set=none --changed=\"<why>\", ctx unit scope update unit#w/scope/child2 --part=part_of --set=none --changed=\"<why>\""
    );
    assert!(!line.contains("unit#w/scope/parent"), "{line}");
    assert_eq!(line.matches("parent").count(), 1, "{line}");
    for child in ["unit#w/scope/child", "unit#w/scope/child2"] {
        assert!(
            line.contains(&format!(
                "ctx unit scope conclude {child} --outcome=\"...\""
            )),
            "{line}"
        );
        assert!(
            line.contains(&format!("ctx unit scope drop {child} --why=\"...\"")),
            "{line}"
        );
        assert!(
            line.contains(&format!(
                "ctx unit scope update {child} --part=part_of --set=none --changed=\"<why>\""
            )),
            "{line}"
        );
    }
}

#[test]
fn o2_ref_missing_note_arm_names_note_address_and_load() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active"));
    f.put("u/scope/s1", &scope_record("Obj", "in_hand", "unit#u"));
    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordScopeUpdate,
            &["u", "s1"],
            &[
                ("part", Some("refs")),
                ("set", Some("unit#u/note/n1")),
                ("changed", Some("x")),
            ],
        ),
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: scope update: unit#u/note/n1 names nothing; a note address is unit#u/note/<id>, with ctx unit load u listing the notes in front with their ids"
    );
}

#[test]
fn a4_wait_update_unknown_part_p25_names_parts_and_reason_rule() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active"));
    f.put(
        "u/wait/w1",
        "on: \"human\"\nfor: \"x\"\nstatus: \"open\"\n_version: \"1\"\n",
    );
    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordWaitUpdate,
            &["u", "w1"],
            &[
                ("part", Some("bogus")),
                ("set", Some("x")),
                ("changed", Some("y")),
            ],
        ),
    );
    assert_eq!(code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        line,
        "refused: wait update: unknown part bogus; valid wait parts are on, for, about, what, read_at, finding, and why; every update takes --changed=\"<why>\" or --wrong=\"<why>\", with on, about, read_at, and finding taking --set alone and for, what, and why taking one form (--replace/--with, --add, or --set); ctx unit help wait update shows them"
    );
}

#[test]
fn f2_note_add_ref_docs_owner_scope_shaped_token_prints_generic_line() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active"));
    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordNoteAdd,
            &["u"],
            &[
                ("what", Some("x")),
                ("about", Some("none")),
                ("ref", Some("docs#workspace/scope/nosuch")),
            ],
        ),
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: note add: docs#workspace/scope/nosuch names nothing; check the address or drop the flag (--ref)"
    );
}

#[test]
fn f2_get_file_owner_scope_shaped_token_prints_check_the_address() {
    let f = Fake::new();
    let (line, code) = refused(&f, job_of(Job::RecordGet, &["file#docs/scope/x"], &[]));
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        line,
        "refused: get: file#docs/scope/x names nothing; check the address"
    );
}
