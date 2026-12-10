//! The canonical data model's legacy golden table: every item's JSON, the board and the lanes,
//! read from the committed compliance fixture straight through the model, with each record
//! operation's wrapper rebuilt as the record builds it. The table moved here with the model; the
//! load answer, whose assembly is the record's load path, stays in the record crate's test.

#![cfg(test)]

use std::fs;
use std::path::PathBuf;

use ctx_core::contract::{Answer, Entry, Task, TaskShape, Unit};
use ctx_core::model::{
    anchor_json, board_json, doc_json, entry_json, finding_json, laneentry_json, task_json, Art,
    BlockKind, Kind,
};
use ctx_core::text::{jstr, jstr_opt, q_join};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/compliance")
}

const U: &str = "legacy-u";

/// Every golden name the folder holds, `session.load` apart: its assembly is the record's load
/// path and its case stays in the record crate.
fn goldens() -> Vec<(String, Vec<u8>)> {
    let dir = fixtures().join("golden").join(U);
    let mut files: Vec<_> = fs::read_dir(&dir)
        .expect("the legacy golden folder")
        .map(|e| e.expect("a golden entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            let base = name
                .strip_suffix(".json")
                .expect("a json golden")
                .to_string();
            (base, fs::read(&p).expect("the golden bytes"))
        })
        .collect()
}

fn art(rel: &str, block: Option<BlockKind>) -> Art {
    match fs::read(fixtures().join("units").join(U).join(rel)) {
        Ok(bytes) => Art::value(true, &bytes, block),
        Err(_) => Art::absent(),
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
#[test]
fn the_legacy_fixture_answers_every_item_the_board_and_the_lanes() {
    let all = goldens();
    assert!(
        all.iter().any(|(b, _)| b == "session.load"),
        "the load golden stays with the record's load path"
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
}
