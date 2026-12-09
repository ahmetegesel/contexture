//! The canonical data model's legacy golden table, moved from the outside unit-record suite:
//! every item's JSON, the board, the load, the entry list and the lanes, answered by the record
//! engine in process over the committed compliance fixture.

#![cfg(test)]

mod support;

use std::fs;

/// The 23 golden answers of the legacy fixture, each its function and arguments, as the
/// outside suite's `goldens()` read the file names.
fn goldens(unit: &str) -> Vec<(String, Vec<String>, Vec<u8>)> {
    let dir = support::fixtures().join("golden/legacy-u");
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
            let base = name.strip_suffix(".json").expect("a json golden");
            let after = |prefix: &str| base[prefix.len()..].to_string();
            let (f, args) = if let Some(prefix) = [
                "task.get.",
                "finding.get.",
                "entry.get.",
                "entry.closure.",
                "task.list.",
                "finding.list.",
            ]
            .iter()
            .find(|prefix| base.starts_with(**prefix))
            {
                (
                    prefix.trim_end_matches('.').to_string(),
                    vec![unit.to_string(), after(prefix)],
                )
            } else if let Some(rest) = base.strip_prefix("lane.get.") {
                let dot = rest.rfind('.').expect("a lane artifact suffix");
                (
                    "lane.get".to_string(),
                    vec![
                        unit.to_string(),
                        rest[..dot].to_string(),
                        rest[dot + 1..].to_string(),
                    ],
                )
            } else if ["session.board", "session.load", "entry.list"].contains(&base) {
                (base.to_string(), vec![unit.to_string()])
            } else {
                panic!("unknown golden {name}");
            };
            (f, args, fs::read(&p).expect("the golden bytes"))
        })
        .collect()
}

/// TC60 [the-record-r20]: the legacy fixture answers the golden JSON of every item, the board,
/// the load and the lanes.
#[test]
fn the_legacy_fixture_answers_every_item_the_board_the_load_and_the_lanes() {
    let sb = support::root("golden-legacy");
    support::plant(&sb, "legacy-u", "legacy-u");
    let set = goldens("legacy-u");
    assert_eq!(set.len(), 23, "the legacy golden set");
    for (func, args, want) in set {
        let arg_refs: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
        let got = support::ok(&sb, &func, "legacy-u", &arg_refs, &[]);
        assert_eq!(
            got.as_bytes(),
            want.as_slice(),
            "{func} {} against the golden",
            args.join(" ")
        );
    }
}
