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
