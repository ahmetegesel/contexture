//! The canonical data model's legacy golden table: every item's JSON, the board and the lanes,
//! read from the committed compliance fixture straight through the model, with each record
//! operation's wrapper rebuilt as the record builds it. The table moved here with the model; the
//! load's wire is the core's load module's, and its golden case stays in the record crate's test,
//! read through the data program's route. The fixture's bytes are embedded at compile time, so
//! the core's tests read no file at run time.

#![cfg(test)]

use ctx_core::contract::{Answer, Entry, Task, TaskShape, Unit};
use ctx_core::model::{
    anchor_json, board_json, doc_json, entry_json, finding_json, laneentry_json, task_json, Art,
    BlockKind, Kind,
};
use ctx_core::text::{jstr, jstr_opt, q_join};

const U: &str = "legacy-u";

/// The fixture's unit parts, each at its path inside the legacy unit.
const UNIT_FILES: &[(&str, &[u8])] = &[
    (
        "backlog.md",
        include_bytes!("../../../../tests/fixtures/compliance/units/legacy-u/backlog.md"),
    ),
    (
        "journal.md",
        include_bytes!("../../../../tests/fixtures/compliance/units/legacy-u/journal.md"),
    ),
    (
        "knowledge.md",
        include_bytes!("../../../../tests/fixtures/compliance/units/legacy-u/knowledge.md"),
    ),
    (
        "state.md",
        include_bytes!("../../../../tests/fixtures/compliance/units/legacy-u/state.md"),
    ),
    (
        "lanes/bare-lane/recipe.md",
        include_bytes!(
            "../../../../tests/fixtures/compliance/units/legacy-u/lanes/bare-lane/recipe.md"
        ),
    ),
    (
        "lanes/legacy-lane/journal.md",
        include_bytes!(
            "../../../../tests/fixtures/compliance/units/legacy-u/lanes/legacy-lane/journal.md"
        ),
    ),
    (
        "lanes/legacy-lane/recipe.md",
        include_bytes!(
            "../../../../tests/fixtures/compliance/units/legacy-u/lanes/legacy-lane/recipe.md"
        ),
    ),
    (
        "lanes/legacy-lane/report.md",
        include_bytes!(
            "../../../../tests/fixtures/compliance/units/legacy-u/lanes/legacy-lane/report.md"
        ),
    ),
];

/// Every golden name the folder holds, embedded at compile time with the table the governance
/// census holds against that folder, `session.load` apart: its wire is the core's load module and
/// its case stays in the record crate's golden, read through the data program's door.
const GOLDENS: &[(&str, &[u8])] = &[
    (
        "entry.get.2026-09-10-no-anchor",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/entry.get.2026-09-10-no-anchor.json"),
    ),
    (
        "entry.get.2026-09-20-double-what",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/entry.get.2026-09-20-double-what.json"),
    ),
    (
        "entry.get.2026-09-20-legacy-one",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/entry.get.2026-09-20-legacy-one.json"),
    ),
    (
        "entry.get.2026-09-20-legacy-status",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/entry.get.2026-09-20-legacy-status.json"),
    ),
    (
        "entry.get.2026-09-20-legacy-two",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/entry.get.2026-09-20-legacy-two.json"),
    ),
    (
        "entry.get.2026-09-21-legacy-three",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/entry.get.2026-09-21-legacy-three.json"),
    ),
    (
        "entry.get.2026-09-21-multi-line",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/entry.get.2026-09-21-multi-line.json"),
    ),
    (
        "finding.get.LEGACY_CANON",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/finding.get.LEGACY_CANON.json"),
    ),
    (
        "finding.get.LEGACY_SUCCESSOR",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/finding.get.LEGACY_SUCCESSOR.json"),
    ),
    (
        "finding.get.SUMMARY_FIRST",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/finding.get.SUMMARY_FIRST.json"),
    ),
    (
        "finding.get.legacy-lowercase-name",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/finding.get.legacy-lowercase-name.json"),
    ),
    (
        "lane.get.bare-lane.journal",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/lane.get.bare-lane.journal.json"),
    ),
    (
        "lane.get.bare-lane.recipe",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/lane.get.bare-lane.recipe.json"),
    ),
    (
        "lane.get.bare-lane.report",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/lane.get.bare-lane.report.json"),
    ),
    (
        "lane.get.legacy-lane.journal",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/lane.get.legacy-lane.journal.json"),
    ),
    (
        "lane.get.legacy-lane.recipe",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/lane.get.legacy-lane.recipe.json"),
    ),
    (
        "lane.get.legacy-lane.report",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/lane.get.legacy-lane.report.json"),
    ),
    (
        "session.board",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/session.board.json"),
    ),
    (
        "session.load",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/session.load.json"),
    ),
    (
        "task.get.bare-refs-task",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/task.get.bare-refs-task.json"),
    ),
    (
        "task.get.canon-task",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/task.get.canon-task.json"),
    ),
    (
        "task.get.four-space-blank",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/task.get.four-space-blank.json"),
    ),
    (
        "task.get.statusless-task",
        include_bytes!("../../../../tests/fixtures/compliance/golden/legacy-u/task.get.statusless-task.json"),
    ),
];

fn goldens() -> Vec<(String, Vec<u8>)> {
    GOLDENS
        .iter()
        .map(|(name, bytes)| ((*name).to_string(), bytes.to_vec()))
        .collect()
}

fn art(rel: &str, block: Option<BlockKind>) -> Art {
    match UNIT_FILES.iter().find(|(name, _)| *name == rel) {
        Some((_, bytes)) => Art::value(true, bytes, block),
        None => Art::absent(),
    }
}

fn wrapped(kind: &str, inner: &[u8]) -> Vec<u8> {
    q_join(&[
        b"{\"unit\":",
        &jstr(U.as_bytes()),
        b",\"",
        kind.as_bytes(),
        b"\":",
        inner,
        b"}",
    ])
}

/// One lane artifact's answer, as `lane.get` assembles it.
fn lane_get(lane: &str, artifact: &str) -> Vec<u8> {
    let rel = format!("lanes/{lane}/{artifact}.md");
    if artifact == "journal" {
        let j = art(&rel, Some(BlockKind::LaneJournal));
        let mut items = vec![b'['];
        for (i, it) in j.items.iter().enumerate() {
            if i > 0 {
                items.push(b',');
            }
            if it.kind() == Kind::Anchor {
                items.extend_from_slice(&anchor_json(&j, i));
            } else {
                items.extend_from_slice(&laneentry_json(&j, i, lane.as_bytes()));
            }
        }
        items.push(b']');
        return q_join(&[
            b"{\"unit\":",
            &jstr(U.as_bytes()),
            b",\"lane\":",
            &jstr(lane.as_bytes()),
            b",\"artifact\":\"journal\",\"preamble\":",
            &jstr_opt(j.preamble.as_deref()),
            b",\"items\":",
            &items,
            b"}",
        ]);
    }
    let j = art(&rel, None);
    q_join(&[
        b"{\"unit\":",
        &jstr(U.as_bytes()),
        b",\"lane\":",
        &jstr(lane.as_bytes()),
        b",\"artifact\":",
        &jstr(artifact.as_bytes()),
        b",\"content\":",
        &doc_json(&j),
        b"}",
    ])
}

/// The answer one golden name stands for, rebuilt from the model.
fn answer(base: &str) -> Option<Vec<u8>> {
    let backlog = art("backlog.md", Some(BlockKind::Backlog));
    let knowledge = art("knowledge.md", Some(BlockKind::Knowledge));
    let journal = art("journal.md", Some(BlockKind::Journal));
    if let Some(slug) = base.strip_prefix("task.get.") {
        let i = backlog.find_task(slug.as_bytes()).ok()?;
        return Some(wrapped("task", &task_json(&backlog, i)));
    }
    if let Some(name) = base.strip_prefix("finding.get.") {
        let i = knowledge.find_finding(name.as_bytes()).ok()?;
        return Some(wrapped("finding", &finding_json(&knowledge, i)));
    }
    if let Some(slug) = base.strip_prefix("entry.get.") {
        let i = journal.last_occurrence(slug.as_bytes())?;
        return Some(wrapped("entry", &entry_json(&journal, i, true)));
    }
    if let Some(rest) = base.strip_prefix("lane.get.") {
        let dot = rest.rfind('.')?;
        return Some(lane_get(&rest[..dot], &rest[dot + 1..]));
    }
    if base == "session.board" {
        return Some(board_json(U.as_bytes(), &backlog, &journal, true));
    }
    None
}

/// TC60 [the-record-r20]: the legacy fixture answers the golden JSON of every item, the board
/// and the lanes, through the model the record re-uses.
// TC76 [the-record-r20]
#[test]
fn the_legacy_fixture_answers_every_item_the_board_and_the_lanes() {
    let all = goldens();
    assert!(
        all.iter().any(|(b, _)| b == "session.load"),
        "the load golden stays in the record crate's door case"
    );
    let set: Vec<_> = all
        .into_iter()
        .filter(|(b, _)| b != "session.load")
        .collect();
    assert_eq!(set.len(), 22, "the legacy golden set of the model");
    for (base, want) in set {
        let mut got = answer(&base).unwrap_or_else(|| panic!("unknown golden {base}"));
        // the data program writes one newline after the answer, as the record always has
        if !got.ends_with(b"\n") {
            got.push(b'\n');
        }
        assert_eq!(
            String::from_utf8_lossy(&got),
            String::from_utf8_lossy(&want),
            "{base} against the golden"
        );
    }
}

/// The answers' wire forms, over every legacy item: the same bytes the model renders, so the
/// contract's typed data never loses or reorders a field a legacy record holds.
#[test]
fn the_answer_wire_equals_the_models_legacy_bytes() {
    let backlog = art("backlog.md", Some(BlockKind::Backlog));
    let journal = art("journal.md", Some(BlockKind::Journal));
    let unit = Unit::new(U.as_bytes()).expect("the fixture unit");
    for (i, it) in backlog.items.iter().enumerate() {
        if it.kind() != Kind::Task {
            continue;
        }
        let ans = Answer::Task {
            unit: unit.clone(),
            task: Task::of(&backlog, i).expect("the task"),
            shape: TaskShape::Full,
        };
        let want = q_join(&[
            b"{\"unit\":",
            &jstr(U.as_bytes()),
            b",\"task\":",
            &task_json(&backlog, i),
            b"}",
        ]);
        assert_eq!(ans.wire(), want, "task {i} of the fixture");
    }
    for (i, it) in journal.items.iter().enumerate() {
        if it.kind() != Kind::Entry {
            continue;
        }
        let entry = Entry::of(&journal, i).expect("the entry");
        assert_eq!(
            entry.wire(),
            entry_json(&journal, i, false),
            "entry {i} of the fixture"
        );
    }
    let knowledge = art("knowledge.md", Some(BlockKind::Knowledge));
    for (i, it) in knowledge.items.iter().enumerate() {
        if it.kind() != Kind::Finding {
            continue;
        }
        let finding = ctx_core::contract::Finding::of(&knowledge, i).expect("the finding");
        assert_eq!(
            finding.wire(),
            finding_json(&knowledge, i),
            "finding {i} of the fixture"
        );
    }
}
