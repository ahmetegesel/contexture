//! The text views over the compliance answers: every view the shell renderer printed the same
//! bytes in process, the load's write scope trailer included.

// clippy reads the file as test code, so the test allowances cover its helper functions
#![cfg(test)]

use std::path::PathBuf;

use ctx_engine::views::{render, Inputs};

type Answer = (Vec<u8>, Vec<u8>, i32);
type Fail = (Vec<u8>, i32);

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/compliance")
}

fn answer(name: &str) -> Vec<u8> {
    std::fs::read(dir().join("golden/verb-u").join(name)).unwrap()
}

fn expected(name: &str) -> Vec<u8> {
    std::fs::read(dir().join("views").join(name)).unwrap()
}

fn view(view: &str, inp: Inputs, flat: &[u8]) -> Result<Answer, Fail> {
    let mut inp = inp;
    inp.view = view.as_bytes().to_vec();
    let flat = ctx_storage::json::flatten(flat).map_err(|e| (e, 2))?;
    match render(&flat, &inp) {
        Ok(r) => Ok((r.out, r.err, r.rc)),
        Err(f) => Err((f.stderr, f.rc)),
    }
}

fn same(golden: &str, viewname: &str, txt: &str, inp: Inputs) {
    let (out, err, rc) = view(viewname, inp, &answer(golden)).unwrap();
    assert_eq!(err, b"");
    assert_eq!(rc, 0);
    assert_eq!(
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&expected(txt))
    );
}

/// The load fixture's selection, the core's answer over the same parts: one finished task loads
/// as its one line, one finding is superseded and left out, and the one live receipt stays whole.
fn load_selection() -> ctx_core::load::Selection {
    use ctx_core::model::{Art, BlockKind};
    let state = Art::value(
        true,
        b"status: ACTIVE\ncurrent_anchor: A2\nobjective: \"The verb fixture unit\"\nrepos: [alpha, beta]\nref_sessions: [verb-ref]\n",
        None,
    );
    let backlog = Art::value(
        true,
        b"@task canon-task\n  STATUS: TODO\n  OBJECTIVE: \"Every section filled\"\n\n@task plain-task\n  STATUS: TODO\n  OBJECTIVE: \"Only an objective\"\n\n@task done-task\n  STATUS: DONE\n  OBJECTIVE: \"Completed in the walk\"\n\n@task active-task\n  STATUS: IN_PROGRESS\n  OBJECTIVE: \"Started in the walk\"\n",
        Some(BlockKind::Backlog),
    );
    let knowledge = Art::value(
        true,
        b"@finding VERB_CANON\n  SUMMARY ::\n    a canonical finding\n\n@finding VERB_OLD\n  SUMMARY ::\n    the older reading\n\n@finding VERB_NEW\n  SUPERSEDES: VERB_OLD (replaced by the walk)\n  SUMMARY ::\n    the newer reading\n",
        Some(BlockKind::Knowledge),
    );
    let journal = Art::value(
        true,
        b"@entry 2026-09-27-done-task-completed\n  ANCHOR: A1\n  WHAT: \"backlog/done-task: DONE (the walk verified it)\"\n  THREAD: none\n\n@entry 2026-09-27-verb-one\n  ANCHOR: A1\n  WHAT: \"the first verb entry\"\n\n@entry 2026-09-27-verb-four\n  ANCHOR: A2\n  WHAT: \"folds the second and the third\"\n",
        Some(BlockKind::Journal),
    );
    let refs = vec![ctx_core::load::RefArts {
        unit: b"verb-ref".to_vec(),
        present: true,
        backlog: Art::value(true, b"", Some(BlockKind::Backlog)),
        knowledge: Art::value(true, b"", Some(BlockKind::Knowledge)),
        journal: Art::value(true, b"", Some(BlockKind::Journal)),
    }];
    ctx_core::load::select(
        &ctx_core::load::Arts {
            state,
            backlog,
            knowledge,
            journal,
        },
        &refs,
    )
}

#[test]
fn the_record_views_print_the_shell_renderer_bytes() {
    same(
        "session.board.json",
        "board",
        "board.txt",
        Inputs::default(),
    );
    same(
        "session.board.json",
        "board",
        "board_compressed.txt",
        Inputs {
            compress: true,
            ..Inputs::default()
        },
    );
    same(
        "task.get.canon-task.json",
        "task_show",
        "task_show.txt",
        Inputs::default(),
    );
    same(
        "task.list.all.json",
        "task_list",
        "task_list.txt",
        Inputs::default(),
    );
    same(
        "entry.get.2026-09-27-verb-one.json",
        "entry_show",
        "entry_show.txt",
        Inputs::default(),
    );
    same(
        "entry.list.json",
        "entry_list",
        "entry_list.txt",
        Inputs::default(),
    );
    same(
        "entry.closure.2026-09-27-verb-two.json",
        "closure",
        "closure.txt",
        Inputs::default(),
    );
    same(
        "finding.get.VERB_NEW.json",
        "finding_show",
        "finding_show.txt",
        Inputs::default(),
    );
    same(
        "finding.list.all.json",
        "finding_list",
        "finding_list.txt",
        Inputs::default(),
    );
    same(
        "lane.get.verb-lane.journal.json",
        "lane_journal",
        "lane_journal.txt",
        Inputs::default(),
    );
    same(
        "lane.get.verb-lane.report.json",
        "lane_doc",
        "lane_doc.txt",
        Inputs::default(),
    );
    same(
        "session.load.json",
        "load",
        "load.txt",
        Inputs {
            compress: true,
            selection: Some(load_selection()),
            ..Inputs::default()
        },
    );
}

#[test]
fn the_active_listings_print_the_four_surviving_views() {
    // the compliance fixture's session.active answer, the retired renderer matrix's input for
    // these four views, kept as the canonical answer the views render over
    let answer = br#"{"store":"present","units":[{"unit":"verb-ref","status":"ACTIVE","current_anchor":"A1","objective":"compliance unit verb-ref","repos":[],"ref_sessions":null,"extra_fields":[],"extra_lines":[],"next_task":null,"task_count":0,"backlog_present":true},{"unit":"verb-u","status":"ACTIVE","current_anchor":"A2","objective":"The verb fixture unit","repos":["alpha","beta"],"ref_sessions":["verb-ref"],"extra_fields":[],"extra_lines":[],"next_task":{"slug":"active-task","status":"IN_PROGRESS"},"task_count":4,"backlog_present":true}]}"#;
    let (out, err, rc) = view("active", Inputs::default(), answer).unwrap();
    assert_eq!((err, rc), (Vec::new(), 0));
    assert_eq!(
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&expected("active.txt"))
    );
    let (out, err, rc) = view("list_all", Inputs::default(), answer).unwrap();
    assert_eq!((err, rc), (Vec::new(), 0));
    assert_eq!(
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&expected("list_all.txt"))
    );
    let (out, err, rc) = view(
        "active",
        Inputs {
            has_repo: true,
            repo: b"alpha".to_vec(),
            ..Inputs::default()
        },
        answer,
    )
    .unwrap();
    assert_eq!((err, rc), (Vec::new(), 0));
    assert_eq!(
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&expected("active-repo.txt"))
    );
    let (out, err, rc) = view(
        "list_all",
        Inputs {
            has_repo: true,
            repo: b"alpha".to_vec(),
            ..Inputs::default()
        },
        answer,
    )
    .unwrap();
    assert_eq!((err, rc), (Vec::new(), 0));
    assert_eq!(
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&expected("list_all-repo.txt"))
    );

    let mut planted = answer.to_vec();
    let at = planted.windows(4).position(|w| w == b"\"A1\"").unwrap();
    planted[at + 2] = b'9';
    let (out, _, _) = view("active", Inputs::default(), &planted).unwrap();
    assert_ne!(
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&expected("active.txt"))
    );
}

#[test]
fn the_views_read_their_inline_answers() {
    let refs = br#"{"unit":"tc67-c","referrers":["tc67-a","tc67-b"],"rows":[{"unit":"tc67-d","kind":"entry","id":"2026-11-14-d1","ref":"unit#tc67-c/task/t1"}]}"#;
    let (out, err, rc) = view("refs_to", Inputs::default(), refs).unwrap();
    assert_eq!((err, rc), (Vec::new(), 0));
    assert_eq!(
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&expected("refs_to.txt"))
    );

    let clean = br#"{"unit":"tc63-clean","clean":true,"findings":[],"open_threads":[{"slug":"2026-09-20-open","thread":"lane review report","line":11}]}"#;
    let (out, err, rc) = view("audit", Inputs::default(), clean).unwrap();
    assert_eq!((err, rc), (Vec::new(), 0));
    assert_eq!(
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&expected("audit-clean.txt"))
    );

    let dirty = br#"{"unit":"tc64-u","clean":false,"findings":[{"code":"DATELESS_SLUG","severity":"error","slug":"legacy-dateless","line":3,"detail":null,"first_line":null,"occurrence":null},{"code":"INLINE_MARKER","severity":"error","slug":"2026-09-20-inline","line":7,"detail":null,"first_line":null,"occurrence":null},{"code":"BRACKETED_FIELD","severity":"error","slug":"2026-09-20-bracketed","line":14,"detail":"[THREAD: none]","first_line":null,"occurrence":null},{"code":"SLUGLESS_CLOSER","severity":"error","slug":"2026-09-20-slugless","line":19,"detail":null,"first_line":null,"occurrence":null}],"open_threads":[]}"#;
    let (out, err, rc) = view("audit", Inputs::default(), dirty).unwrap();
    assert_eq!((err, rc), (Vec::new(), 1));
    assert_eq!(
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&expected("audit-dirty.txt"))
    );

    let closed = br#"{"unit":"tc65-c","status":"CLOSED","open_tasks":[],"audit":{"unit":"tc65-c","clean":true,"findings":[],"open_threads":[]}}"#;
    let (out, err, rc) = view("close", Inputs::default(), closed).unwrap();
    assert_eq!((err, rc), (b"".to_vec(), 0));
    assert_eq!(out, b"CLOSED: tc65-c\n".to_vec());

    let warned = br#"{"unit":"tc65-w","status":"CLOSED","open_tasks":["t1","t2"],"audit":{"unit":"tc65-w","clean":false,"findings":[],"open_threads":[]}}"#;
    let (out, err, rc) = view("close", Inputs::default(), warned).unwrap();
    assert_eq!(rc, 0);
    assert_eq!(
        String::from_utf8_lossy(&err),
        "WARNING: audit failed rc=1 (run: ctx unit audit tc65-w)\nWARNING: open tasks: t1, t2\n"
    );
    assert_eq!(out, b"CLOSED: tc65-w\n".to_vec());

    let search = br#"{"query":"architectural","mode":"exact","total":3,"rows":[{"module":"unit","container":"compliance-tasks/knowledge","type":"finding","id":"FINDING_ALPHA","address":"unit#compliance-tasks/finding/FINDING_ALPHA","snippet":"Alpha architectural decision summary","read":"ctx unit get compliance-tasks/finding/FINDING_ALPHA"},{"module":"unit","container":"compliance-old/journal","type":"session","id":"compliance-old","snippet":"@anchor A1 (architectural)","read":"ctx unit load compliance-old","label":"closed"}]}"#;
    let (out, err, rc) = view(
        "search",
        Inputs {
            query: b"architectural".to_vec(),
            ..Inputs::default()
        },
        search,
    )
    .unwrap();
    assert_eq!((err, rc), (Vec::new(), 0));
    assert_eq!(
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&expected("search.txt"))
    );
}

#[test]
fn a_changed_answer_changes_the_board() {
    let mut golden = answer("session.board.json");
    let find = b"the first verb entry";
    let at = golden.windows(find.len()).position(|w| w == find).unwrap();
    golden[at] = b'a';
    let (out, _, _) = view("board", Inputs::default(), &golden).unwrap();
    assert_ne!(
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&expected("board.txt"))
    );
}

fn flat_json(text: &str) -> Vec<u8> {
    ctx_storage::json::flatten(text.as_bytes()).expect("a well-formed flat answer")
}

#[test]
fn leftovers_kinds_prints_fixed_order_lines_and_root_states() {
    let walked = flat_json(
        r#"{"root":{"state":"walked","documents":2,"entries":3,"kinds":{"newline_names":{"count":1,"bytes":3},"stray_files":{"count":1,"bytes":5},"empty_folders":{"count":1,"bytes":0},"remnants":{"count":2,"bytes":7},"nonkey_folders":{"count":1,"bytes":3},"links":{"count":1,"bytes":0},"special_files":{"count":1,"bytes":0},"unreadable_folders":{"count":1,"bytes":0},"shadowed_keys":{"count":1,"bytes":4},"outside_keys":{"count":1,"bytes":6},"refused_keys":{"count":1,"bytes":8}}},"fallback":{"state":"walked","documents":1,"entries":1,"kinds":{"stray_files":{"count":2,"bytes":9}}}}"#,
    );
    let got = ctx_engine::views::leftovers_kinds(&walked);
    assert_eq!(
        String::from_utf8_lossy(&got),
        "root: stray files: 1 (5 bytes)\nroot: folders outside the key shape: 1 (3 bytes)\nroot: empty folders: 1 (0 bytes)\nroot: symbolic links: 1 (0 bytes)\nroot: special files: 1 (0 bytes)\nroot: unreadable folders: 1 (0 bytes)\nroot: lock or write remnants: 2 (7 bytes)\nroot: keys the root shadows: 1 (4 bytes)\nroot: keys outside the document rules: 1 (6 bytes)\nroot: keys the key rule refuses: 1 (8 bytes)\nroot: names holding a newline: 1 (3 bytes)\nfallback root: stray files: 2 (9 bytes)\n"
    );
    let states = flat_json(r#"{"root":{"state":"unreadable"},"fallback":{"state":"link"}}"#);
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::leftovers_kinds(&states)),
        "root: unreadable, so its content cannot be walked\nfallback root: a symbolic link, which the storage layer does not walk\n"
    );
    for quiet in [
        r#"{"root":{"state":"walked"},"fallback":{"state":"walked"}}"#,
        r#"{"root":{"state":"absent"},"fallback":{"state":"none"}}"#,
    ] {
        assert!(
            ctx_engine::views::leftovers_kinds(&flat_json(quiet)).is_empty(),
            "quiet leftovers printed a line"
        );
    }
}

#[test]
fn sweep_kinds_prints_kinds_emptied_left_and_root_states() {
    let walked = flat_json(
        r#"{"root":{"state":"walked","kinds":{"nonkey_folders":{"count":1,"bytes":3},"stray_files":{"count":1,"bytes":5}},"emptied":2,"left":1},"fallback":{"state":"unreadable"}}"#,
    );
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_kinds(&walked)),
        "root: stray files: 1 (5 bytes)\nroot: folders outside the key shape: 1 (3 bytes)\nroot: folders emptied: 2\nroot: unreadable folders left: 1\nfallback root: unreadable, so its content cannot be swept\n"
    );
    let linked = flat_json(r#"{"root":{"state":"link"},"fallback":{"state":"walked"}}"#);
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_kinds(&linked)),
        "root: a symbolic link, which the storage layer does not walk\n"
    );
    assert!(ctx_engine::views::sweep_kinds(&flat_json(
        r#"{"root":{"state":"absent"},"fallback":{"state":"none"}}"#
    ))
    .is_empty());
}

#[test]
fn sweep_close_prints_the_closing_line_for_each_form_and_totals_flats() {
    let close = |text: &str| {
        String::from_utf8_lossy(&ctx_engine::views::sweep_close(&[&flat_json(text)])).into_owned()
    };
    assert_eq!(
        close(r#"{"mode":"move","root":{"state":"walked"}}"#),
        "swept: nothing beyond the documents; nothing moved\n"
    );
    assert_eq!(
        close(r#"{"mode":"move","dry_run":true,"root":{"state":"walked"}}"#),
        "dry run: nothing beyond the documents; nothing to sweep\n"
    );
    assert_eq!(
        close(r#"{"mode":"move","root":{"state":"walked","left":1}}"#),
        "swept: nothing moved, leaving 1 unreadable folder untouched (its rights need fixing)\n"
    );
    assert_eq!(
        close(r#"{"mode":"move","dry_run":true,"root":{"state":"walked","left":1}}"#),
        "dry run: nothing to sweep, leaving 1 unreadable folder untouched (its rights need fixing); nothing written\n"
    );
    let two_roots = r#"{"mode":"move","dry_run":true,"root":{"state":"walked","kinds":{"stray_files":{"count":3,"bytes":8}},"emptied":1,"left":2},"fallback":{"state":"walked","kinds":{"nonkey_folders":{"count":1,"bytes":3}}}}"#;
    assert_eq!(
        close(two_roots),
        "dry run: would move 4 items (11 bytes) and empty 1 folder, leaving 2 unreadable folders untouched (their rights need fixing); nothing written\n"
    );
    let delete = two_roots
        .replace("\"dry_run\":true,", "")
        .replace("\"mode\":\"move\"", "\"mode\":\"delete\"");
    assert_eq!(
        close(&delete),
        "swept: deleted 4 items (11 bytes) with no backup kept and emptied 1 folder, leaving 2 unreadable folders untouched (their rights need fixing)\n"
    );
    assert_eq!(
        close(r#"{"mode":"move","root":{"state":"walked","kinds":{"stray_files":{"count":3,"bytes":8}},"emptied":0,"left":0},"stamp":"20260927-000000-42"}"#),
        "swept: moved 3 items (8 bytes) into the backup stamped 20260927-000000-42 and emptied 0 folders\n"
    );
    let first = flat_json(
        r#"{"mode":"move","root":{"state":"walked","kinds":{"stray_files":{"count":1,"bytes":5}},"emptied":0,"left":0},"stamp":"20260927-000000-42"}"#,
    );
    let second = flat_json(
        r#"{"mode":"move","root":{"state":"walked","kinds":{"stray_files":{"count":1,"bytes":5}},"emptied":1,"left":0}}"#,
    );
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_close(&[&first, &second])),
        "swept: moved 2 items (10 bytes) into the backup stamped 20260927-000000-42 and emptied 1 folder\n"
    );
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_close(&[
            &flat_json(r#"{"root":{"state":"walked"}}"#),
            &flat_json(
                r#"{"mode":"delete","root":{"state":"walked","kinds":{"stray_files":{"count":1,"bytes":5}}}}"#
            ),
        ])),
        "swept: deleted 1 item (5 bytes) with no backup kept and emptied 0 folders\n"
    );
}

#[test]
fn sweep_summary_and_items_name_kinds_emptied_left_and_skip_notes() {
    let walked = flat_json(
        r#"{"mode":"move","root":{"state":"walked","kinds":{"stray_files":{"count":1,"bytes":5},"nonkey_folders":{"count":1,"bytes":3}},"emptied":1,"left":0}}"#,
    );
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_summary(&walked)),
        "stray files 1 (5 bytes), folders outside the key shape 1 (3 bytes); 1 folder emptied\n"
    );
    assert_eq!(ctx_engine::views::sweep_items(&walked), 2);
    let empty = flat_json(r#"{"mode":"move","root":{"state":"walked"}}"#);
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_summary(&empty)),
        "nothing beyond the documents\n"
    );
    assert_eq!(ctx_engine::views::sweep_items(&empty), 0);
    let left = flat_json(r#"{"mode":"move","root":{"state":"walked","left":1}}"#);
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_summary(&left)),
        "nothing swept, leaving 1 unreadable folder untouched (its rights need fixing)\n"
    );
    let skipped = flat_json(
        r#"{"mode":"delete","root":{"state":"unreadable"},"fallback":{"state":"walked","kinds":{"stray_files":{"count":2,"bytes":4}},"emptied":0,"left":0}}"#,
    );
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_summary(&skipped)),
        "stray files 2 (4 bytes); 0 folders emptied; root: unreadable, so its content cannot be swept\n"
    );
    assert_eq!(ctx_engine::views::sweep_items(&skipped), 2);
    let linked =
        flat_json(r#"{"mode":"move","root":{"state":"link"},"fallback":{"state":"absent"}}"#);
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_summary(&linked)),
        "nothing beyond the documents; root: a symbolic link, which the storage layer does not walk\n"
    );
    assert_eq!(ctx_engine::views::sweep_items(&linked), 0);
}

#[test]
fn the_record_sweep_views_name_records_of_no_declared_container_and_say_records() {
    let walked = flat_json(
        r#"{"mode":"move","dry_run":true,"root":{"state":"walked","kinds":{"stray_files":{"count":1,"bytes":5},"nonkey_folders":{"count":1,"bytes":2},"record_leftovers":{"count":0,"bytes":0}},"emptied":0,"left":0},"fallback":{"state":"absent"}}"#,
    );
    let merged = ctx_engine::views::with_record_leftovers(&walked, 2, 3, 1, None);
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_summary_records(&merged)),
        "stray files 1 (5 bytes), folders outside the key shape 1 (2 bytes), records of no declared container 2 (3 bytes); 1 folder emptied\n"
    );
    assert_eq!(ctx_engine::views::sweep_items(&merged), 4);
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_close_records(&[&merged])),
        "dry run: would move 4 items (10 bytes) and empty 1 folder; nothing written\n"
    );
    let written_flat = flat_json(
        r#"{"mode":"move","stamp":null,"root":{"state":"walked","kinds":{"stray_files":{"count":1,"bytes":5},"nonkey_folders":{"count":1,"bytes":2},"record_leftovers":{"count":0,"bytes":0}},"emptied":0,"left":0},"fallback":{"state":"absent"}}"#,
    );
    let written = ctx_engine::views::with_record_leftovers(
        &written_flat,
        2,
        3,
        1,
        Some(b"20261228-000001-7"),
    );
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_close_records(&[&written])),
        "swept: moved 4 items (10 bytes) into the backup stamped 20261228-000001-7 and emptied 1 folder\n"
    );
    let empty = flat_json(r#"{"mode":"move","root":{"state":"walked"}}"#);
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_summary_records(&empty)),
        "nothing beyond the records\n"
    );
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_close_records(&[&empty])),
        "swept: nothing beyond the records; nothing moved\n"
    );
    // the older drawer wordings keep saying documents
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_summary(&empty)),
        "nothing beyond the documents\n"
    );
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_close(&[&empty])),
        "swept: nothing beyond the documents; nothing moved\n"
    );
}

#[test]
fn the_probe_measure_and_summary_name_records_and_the_records_of_no_declared_container() {
    let probe = flat_json(
        r#"{"driver":"posix","namespace":"unit","root":{"state":"walked","entries":40,"keys":3,"documents":3,"kinds":{"stray_files":{"count":1,"bytes":6},"empty_folders":{"count":1,"bytes":0},"refused_keys":{"count":1,"bytes":7}}},"fallback":{"state":"absent"}}"#,
    );
    let merged = ctx_engine::views::with_extra_leftovers(
        &probe,
        &[(b"record_leftovers", 1, 22)],
        0,
        None,
        1,
    );
    assert_eq!(ctx_engine::views::leftovers_items(&merged), Some((4, 35)));
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::leftovers_summary(&merged)),
        "root: 3 records in 40 entries; beyond them: stray files 1 (6 bytes), empty folders 1 (0 bytes), keys the key rule refuses 1 (7 bytes), records of no declared container 1 (22 bytes)\nfallback root: absent (not made yet)\n"
    );
    assert_eq!(
        ctx_engine::views::leftovers_items(&flat_json(
            r#"{"root":{"state":"absorbed"},"fallback":{"state":"absent"}}"#
        )),
        None
    );
}

#[test]
fn the_probe_json_carries_the_records_of_no_declared_container_in_its_root_kinds() {
    let raw = br#"{"driver":"posix","namespace":"unit","root":{"state":"walked","entries":40,"keys":3,"documents":3,"kinds":{"stray_files":{"count":1,"bytes":6}}},"fallback":{"state":"absent"}}"#;
    let merged = ctx_engine::views::with_record_leftovers_json(raw, 1, 22);
    assert_eq!(
        String::from_utf8_lossy(&merged),
        "{\"driver\":\"posix\",\"namespace\":\"unit\",\"root\":{\"state\":\"walked\",\"entries\":40,\"keys\":3,\"documents\":3,\"kinds\":{\"stray_files\":{\"count\":1,\"bytes\":6},\"record_leftovers\":{\"count\":1,\"bytes\":22}}},\"fallback\":{\"state\":\"absent\"}}"
    );
    assert_eq!(
        ctx_engine::views::with_record_leftovers_json(raw, 0, 0),
        raw,
        "no records beyond the declarations leaves the answer unchanged"
    );
}

#[test]
fn store_leftovers_views_name_the_two_declared_container_kinds_after_the_storage_kinds() {
    let walked = flat_json(
        r#"{"mode":"move","dry_run":true,"root":{"state":"walked"},"fallback":{"state":"absent"}}"#,
    );
    let merged = ctx_engine::views::with_extra_leftovers(
        &walked,
        &[(b"record_leftovers", 1, 22), (b"declared_strays", 1, 6)],
        0,
        None,
        2,
    );
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::leftovers_kinds(&merged)),
        "root: records of no declared container: 1 (22 bytes)\nroot: stray files under a declared container: 1 (6 bytes)\n"
    );
    assert_eq!(
        String::from_utf8_lossy(&ctx_engine::views::sweep_close_records(&[&merged])),
        "dry run: would move 2 items (28 bytes) and empty 0 folders; nothing written\n"
    );
}

#[test]
fn the_record_listing_views_print_status_next_move_and_objective() {
    let answer = br#"{"store":"present","record":true,"units":[{"unit":"alpha","status":"active","objective":"First unit","repos":["alpha-repo"],"next_move":"the unit > s1"},{"unit":"beta","status":"active","objective":"Second unit","repos":["beta-repo"],"next_move":null},{"unit":"delta","status":"closed","objective":"Closed unit","repos":[],"next_move":null}]}"#;
    let (out, err, rc) = view("active", Inputs::default(), answer).unwrap();
    assert_eq!((err, rc), (Vec::new(), 0));
    assert_eq!(
        String::from_utf8_lossy(&out),
        "alpha\n  status: active\n  next: the unit > s1\n  objective: First unit\n\nbeta\n  status: active\n  next: no open scope\n  objective: Second unit\nclosed: 1\n"
    );
    let (out, err, rc) = view("list_all", Inputs::default(), answer).unwrap();
    assert_eq!((err, rc), (Vec::new(), 0));
    assert_eq!(
        String::from_utf8_lossy(&out),
        "alpha [active] the unit > s1\nbeta [active] no open scope\ndelta [closed] no open scope\n"
    );
    let (out, err, rc) = view(
        "active",
        Inputs {
            has_repo: true,
            repo: b"alpha-repo".to_vec(),
            ..Inputs::default()
        },
        answer,
    )
    .unwrap();
    assert_eq!((err, rc), (Vec::new(), 0));
    assert_eq!(
        String::from_utf8_lossy(&out),
        "alpha\n  status: active\n  next: the unit > s1\n  objective: First unit\nclosed: 0\n"
    );
    let (out, err, rc) = view(
        "active",
        Inputs {
            has_repo: true,
            repo: b"zzz".to_vec(),
            ..Inputs::default()
        },
        answer,
    )
    .unwrap();
    assert_eq!(out, Vec::new());
    assert_eq!(
        String::from_utf8_lossy(&err),
        "ERROR: no unit touches repo: zzz (known: alpha-repo, beta-repo)\n"
    );
    assert_eq!(rc, 1);
}
