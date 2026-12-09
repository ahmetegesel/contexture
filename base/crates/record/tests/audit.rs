//! The record audit's plant matrix, moved from the outside unit-record suite: each record check
//! a unit can carry yields exactly its finding and line, and the clean cases answer clean. The
//! ctx exit-tier case and the clean engine case stay outside, at the command boundary.

#![cfg(test)]

mod support;

use std::path::Path;

const AUD: &str = "aud-unit";

fn dirty(unit: &str, code: &str, slug: &str, line: &str, detail: &str) -> String {
    format!(
        "{{\"unit\":\"{unit}\",\"clean\":false,\"findings\":[{{\"code\":\"{code}\",\"severity\":\"error\",\"slug\":\"{slug}\",\"line\":{line},\"detail\":{detail},\"first_line\":null,\"occurrence\":null}}],\"open_threads\":[]}}"
    )
}

fn want(sb: &Path, unit: &str, code: &str, slug: &str, line: &str, detail: &str) {
    let got = support::ok(sb, "session.audit", unit, &[], &[]);
    assert_eq!(
        got.trim_end_matches('\n'),
        dirty(unit, code, slug, line, detail)
    );
}

fn fixture(sb: &Path, unit: &str, attention: &str) {
    let objective = format!("the {unit} fixture");
    support::ok(
        sb,
        "session.create",
        unit,
        &[],
        &[("objective", &objective), ("attention", attention)],
    );
}

/// The outside `rec` helper's payload: the record's one entry write with a fixed date and
/// epoch, its optional extras layered over it.
fn rec(
    sb: &Path,
    unit: &str,
    epoch: u64,
    what: &str,
    thread: Option<&str>,
    extra: &[(&str, &str)],
) {
    let date = "2026-09-27";
    let epoch = epoch.to_string();
    let mut p: Vec<(&str, &str)> = vec![("what", what), ("date", date), ("epoch", &epoch)];
    if let Some(t) = thread {
        p.push(("thread", t));
    }
    p.extend_from_slice(extra);
    support::ok(sb, "entry.record", unit, &[], &p);
}

#[derive(Clone, Copy)]
struct Plant {
    id: &'static str,
    artifact: &'static str,
    text: &'static str,
    code: &'static str,
    slug: &'static str,
    line: &'static str,
    detail: &'static str,
}

const PLANTS: &[Plant] = &[
    Plant {
        id: "RA-1 a dangling closer",
        artifact: "journal",
        text: "\n@entry 2026-09-19-plant-dangling\n  ANCHOR: A2\n  WHAT: \"planted dangling closer\"\n  THREAD: none\n  CLOSES: 2026-01-01-nonexistent (done: nothing)\n",
        code: "DANGLING_CLOSER",
        slug: "2026-09-19-plant-dangling",
        line: "7",
        detail: "\"2026-01-01-nonexistent\"",
    },
    Plant {
        id: "RA-2 a slugless closer",
        artifact: "journal",
        text: "\n@entry 2026-09-19-plant-slugless\n  ANCHOR: A2\n  WHAT: \"planted slugless closer\"\n  THREAD: none\n  CLOSES: nothing (done: nothing)\n",
        code: "SLUGLESS_CLOSER",
        slug: "2026-09-19-plant-slugless",
        line: "7",
        detail: "null",
    },
    Plant {
        id: "RA-3 a dateless entry slug",
        artifact: "journal",
        text: "\n@entry plant-dateless\n  ANCHOR: A2\n  WHAT: \"planted dateless slug\"\n  THREAD: none\n",
        code: "DATELESS_SLUG",
        slug: "plant-dateless",
        line: "3",
        detail: "null",
    },
    Plant {
        id: "RA-4 an inline marker on the entry line",
        artifact: "journal",
        text: "\n@entry 2026-09-19-plant-inline [THREAD: x]\n  ANCHOR: A2\n  WHAT: \"planted inline marker\"\n  THREAD: none\n",
        code: "INLINE_MARKER",
        slug: "2026-09-19-plant-inline",
        line: "3",
        detail: "null",
    },
    Plant {
        id: "RA-5 a bracketed field line",
        artifact: "journal",
        text: "\n@entry 2026-09-19-plant-bracket\n  ANCHOR: A2\n  WHAT: \"planted bracketed field\"\n  [THREAD: x]\n  THREAD: none\n",
        code: "BRACKETED_FIELD",
        slug: "2026-09-19-plant-bracket",
        line: "6",
        detail: "\"[THREAD: x]\"",
    },
    Plant {
        id: "RA-6 an unharvested KNOWLEDGE flag",
        artifact: "journal",
        text: "\n@entry 2026-09-19-plant-knowledge\n  ANCHOR: A2\n  WHAT: \"planted unharvested knowledge\"\n  KNOWLEDGE: true\n  THREAD: none\n",
        code: "UNHARVESTED_KNOWLEDGE",
        slug: "2026-09-19-plant-knowledge",
        line: "3",
        detail: "null",
    },
    Plant {
        id: "RA-7 a DONE task without its event",
        artifact: "backlog",
        text: "\n@task zz-plant-done\n  STATUS: DONE\n  OBJECTIVE: \"planted done without event\"\n",
        code: "DONE_WITHOUT_EVENT",
        slug: "zz-plant-done",
        line: "null",
        detail: "null",
    },
    Plant {
        id: "RA-9 a dated entry missing THREAD",
        artifact: "journal",
        text: "\n@entry 2026-09-19-plant-nothread\n  ANCHOR: A2\n  WHAT: \"planted missing thread\"\n",
        code: "MISSING_THREAD",
        slug: "2026-09-19-plant-nothread",
        line: "3",
        detail: "null",
    },
    Plant {
        id: "RA-10 a closer whose target only an entry after it carries",
        artifact: "journal",
        text: "\n@entry 2026-09-19-plant-early-closer\n  ANCHOR: A2\n  WHAT: \"planted closer before its target\"\n  THREAD: none\n  CLOSES: 2026-09-19-plant-minted (done: minted later)\n\n@entry 2026-09-19-plant-minted\n  ANCHOR: A2\n  WHAT: \"an entry minted after the closer\"\n  THREAD: none\n",
        code: "DANGLING_CLOSER",
        slug: "2026-09-19-plant-early-closer",
        line: "7",
        detail: "\"2026-09-19-plant-minted\"",
    },
    Plant {
        id: "RA-11 a closer naming its own entry",
        artifact: "journal",
        text: "\n@entry 2026-09-19-plant-self\n  ANCHOR: A2\n  WHAT: \"planted self closer\"\n  THREAD: none\n  CLOSES: 2026-09-19-plant-self (done: itself)\n",
        code: "DANGLING_CLOSER",
        slug: "2026-09-19-plant-self",
        line: "7",
        detail: "\"2026-09-19-plant-self\"",
    },
];

/// TC63 [the-record-r7, the-record-p4]: each record check a verb-built unit can carry yields
/// exactly its finding; a clean unit answers its open threads.
#[test]
fn tc63_each_record_check_a_verb_built_unit_can_carry_yields_exactly_its_finding() {
    let sb = support::root("audit-tc63");
    fixture(&sb, "tc63-unharvested", "unharvested knowledge fixture");
    rec(
        &sb,
        "tc63-unharvested",
        1790000631,
        "a knowledge flag no closer names",
        Some("none"),
        &[("slug", "2026-09-20-flagged"), ("knowledge", "true")],
    );
    want(
        &sb,
        "tc63-unharvested",
        "UNHARVESTED_KNOWLEDGE",
        "2026-09-20-flagged",
        "3",
        "null",
    );
    fixture(&sb, "tc63-thread", "missing thread fixture");
    let threadless = [
        (
            "what",
            "an entry dated after the thread rule without THREAD",
        ),
        ("slug", "2026-09-20-threadless"),
        ("date", "2026-09-27"),
        ("epoch", "1790000632"),
    ];
    let answer = support::ok(&sb, "entry.record", "tc63-thread", &[], &threadless);
    assert!(answer.contains("\"thread\":null"), "{answer}");
    want(
        &sb,
        "tc63-thread",
        "MISSING_THREAD",
        "2026-09-20-threadless",
        "3",
        "null",
    );
    fixture(&sb, "tc63-clean", "clean fixture");
    rec(
        &sb,
        "tc63-clean",
        1790000633,
        "a question to the human, answered below",
        Some("the human's answer"),
        &[("slug", "2026-09-20-asked")],
    );
    rec(
        &sb,
        "tc63-clean",
        1790000634,
        "a dispatch still awaited",
        Some("lane review report"),
        &[("slug", "2026-09-20-open")],
    );
    rec(
        &sb,
        "tc63-clean",
        1790000635,
        "the human answered",
        Some("none"),
        &[
            ("slug", "2026-09-20-answered"),
            ("closers.count", "1"),
            ("closers.1.kind", "CLOSES"),
            ("closers.1.targets.count", "1"),
            ("closers.1.targets.1", "2026-09-20-asked"),
            ("closers.1.verdict", "done"),
            ("closers.1.reason", "the human answered"),
        ],
    );
    assert_eq!(
        support::ok(&sb, "session.audit", "tc63-clean", &[], &[]).trim_end_matches('\n'),
        "{\"unit\":\"tc63-clean\",\"clean\":true,\"findings\":[],\"open_threads\":[{\"slug\":\"2026-09-20-open\",\"thread\":\"lane review report\",\"line\":11}]}"
    );
}

/// TC77 [the-record-r8, the-record-p1]: the record checks only legacy text carries (a dangling
/// closer, DONE without its event) yield exactly their finding.
#[test]
fn tc77_the_record_checks_only_legacy_text_carries_yield_exactly_their_finding() {
    let sb = support::root("audit-tc77");
    support::plant(&sb, "tc63-dangling", "tc63-dangling");
    want(
        &sb,
        "tc63-dangling",
        "DANGLING_CLOSER",
        "2026-09-20-closer-a",
        "7",
        "\"2026-09-19-absent-target\"",
    );
    support::plant(&sb, "tc63-done", "tc63-done");
    want(
        &sb,
        "tc63-done",
        "DONE_WITHOUT_EVENT",
        "t-done",
        "null",
        "null",
    );
}

#[test]
fn tc64_the_posix_grammar_checks_answer_with_their_lines() {
    let sb = support::root("audit-tc64");
    support::plant(&sb, "tc64-u", "tc64-u");
    assert_eq!(
        support::ok(&sb, "session.audit", "tc64-u", &[], &[]).trim_end_matches('\n'),
        "{\"unit\":\"tc64-u\",\"clean\":false,\"findings\":[{\"code\":\"DATELESS_SLUG\",\"severity\":\"error\",\"slug\":\"legacy-dateless\",\"line\":3,\"detail\":null,\"first_line\":null,\"occurrence\":null},{\"code\":\"INLINE_MARKER\",\"severity\":\"error\",\"slug\":\"2026-09-20-inline\",\"line\":7,\"detail\":null,\"first_line\":null,\"occurrence\":null},{\"code\":\"BRACKETED_FIELD\",\"severity\":\"error\",\"slug\":\"2026-09-20-bracketed\",\"line\":14,\"detail\":\"[THREAD: none]\",\"first_line\":null,\"occurrence\":null},{\"code\":\"SLUGLESS_CLOSER\",\"severity\":\"error\",\"slug\":\"2026-09-20-slugless\",\"line\":19,\"detail\":null,\"first_line\":null,\"occurrence\":null}],\"open_threads\":[]}"
    );
}

macro_rules! plant_case {
    ($name:ident, $plant:expr) => {
        #[test]
        fn $name() {
            let plant = $plant;
            let sb = support::root(plant.id);
            fixture(&sb, AUD, "audit matrix");
            support::append(&sb, AUD, plant.artifact, plant.text);
            let got = support::ok(&sb, "session.audit", AUD, &[], &[]);
            assert_eq!(
                got.trim_end_matches('\n'),
                dirty(AUD, plant.code, plant.slug, plant.line, plant.detail),
                "{}",
                plant.id
            );
        }
    };
}

// RA-1 [the-record-p1]
plant_case!(ra1_a_dangling_closer_names_its_finding_and_line, &PLANTS[0]);
plant_case!(ra2_a_slugless_closer_names_its_finding_and_line, &PLANTS[1]);
plant_case!(ra3_a_dateless_slug_names_its_finding_and_line, &PLANTS[2]);
plant_case!(ra4_an_inline_marker_names_its_finding_and_line, &PLANTS[3]);
plant_case!(ra5_a_bracketed_field_names_its_finding_and_line, &PLANTS[4]);
plant_case!(
    ra6_an_unharvested_knowledge_names_its_finding_and_line,
    &PLANTS[5]
);
// RA-7 [the-record-r8]
plant_case!(
    ra7_a_done_task_without_an_event_names_its_finding_and_line,
    &PLANTS[6]
);
// RA-9 [the-record-r7, the-record-p4]
plant_case!(
    ra9_a_dated_entry_missing_thread_names_its_finding_and_line,
    &PLANTS[7]
);
// RA-10 [the-record-r-ftait, the-record-p1]
plant_case!(
    ra10_a_closer_before_its_target_names_its_finding_and_line,
    &PLANTS[8]
);
// RA-11 [the-record-r-ftait, the-record-p1]
plant_case!(ra11_a_self_closer_names_its_finding_and_line, &PLANTS[9]);

/// RA-12 [the-record-r-ftait, the-record-p1]: a target counts only from the entry that holds it
/// on, one finding per target; the closer after it passes.
#[test]
fn ra12_a_target_counts_only_from_the_entry_that_holds_it_on_one_finding_per_target() {
    let sb = support::root("audit-ra12");
    fixture(&sb, AUD, "audit matrix");
    let entry = |slug: &str, closes: Option<&str>| {
        let mut s =
            format!("\n@entry {slug}\n  ANCHOR: A2\n  WHAT: \"planted {slug}\"\n  THREAD: none\n");
        if let Some(c) = closes {
            s.push_str(&format!("  CLOSES: {c} (done: planted)\n"));
        }
        s
    };
    let text = [
        entry("2026-09-19-plant-a", Some("2026-09-19-plant-t")),
        entry("2026-09-19-plant-b", Some("2026-09-19-plant-t")),
        entry("2026-09-19-plant-t", None),
        entry("2026-09-19-plant-c", Some("2026-09-19-plant-t")),
    ]
    .concat();
    support::append(&sb, AUD, "journal", &text);
    want(
        &sb,
        AUD,
        "DANGLING_CLOSER",
        "2026-09-19-plant-a",
        "7",
        "\"2026-09-19-plant-t\"",
    );
}

/// RA-8 [the-record-r11]: an IN_PROGRESS task audits clean without a state pointer; the retired
/// absence check never fires.
#[test]
fn ra8_an_in_progress_task_audits_clean_without_a_state_pointer() {
    let sb = support::root("audit-ra8");
    fixture(&sb, AUD, "audit matrix");
    support::append(
        &sb,
        AUD,
        "backlog",
        "\n@task zz-plant-inp\n  STATUS: IN_PROGRESS\n  OBJECTIVE: \"planted in progress, no state pointer\"\n",
    );
    assert_eq!(
        support::ok(&sb, "session.audit", AUD, &[], &[]).trim_end_matches('\n'),
        format!("{{\"unit\":\"{AUD}\",\"clean\":true,\"findings\":[],\"open_threads\":[]}}")
    );
}
