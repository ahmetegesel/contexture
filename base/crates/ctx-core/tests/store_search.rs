//! The exact search engine, its document schema, answer wire, and refusal kinds called directly
//! over validated declarations and scan values. No storage, no file, no process.

#![cfg(test)]

use ctx_core::store_rule::{
    check_registered_mode, check_search_limit, check_search_mode, exact_search, parse_declaration,
    query_from_lines, search_answer, SearchHit, SearchRefusal, SearchResult, SearchSchema,
};

fn decl_schema(src: &str) -> SearchSchema {
    let d = parse_declaration(src.as_bytes(), b"data", b"searchdoc", false).unwrap();
    SearchSchema::from_declaration(&d)
}

fn values(pairs: &[(&str, &str)]) -> Vec<(Vec<u8>, Vec<u8>)> {
    pairs
        .iter()
        .map(|(k, v)| (k.as_bytes().to_vec(), v.as_bytes().to_vec()))
        .collect()
}

fn searchdoc_schema() -> SearchSchema {
    decl_schema(
        "root: sd-root\nsuffix: .txt\nkey: <unit>/<path...>\nsearch: documents\n\
         document: <unit>/state state session -\n\
         document: <unit>/backlog backlog session -\n\
         document: <unit>/backlog backlog task @task\n\
         document: <unit>/journal journal session -\n\
         document: <unit>/journal journal entry @entry\n\
         document: <unit>/journal journal session @anchor\n\
         document: <unit>/lanes/<lane>/recipe lane_recipe lane -\n\
         document: <unit>/lanes/<lane>/journal lane_journal lane -\n\
         document: <unit>/lanes/<lane>/journal lane_journal lane_entry @entry\n\
         document: <unit>/lanes/<lane>/report lane_report lane -\n",
    )
}

fn searchdoc_values() -> Vec<(Vec<u8>, Vec<u8>)> {
    values(&[
        (
            "u1/backlog",
            "# period note\n\n@task alpha\n  STATUS: TODO\n  OBJECTIVE: \"First thing\"\n\n@task beta\n  STATUS: TODO\n  OBJECTIVE: \"Second needle\"\n",
        ),
        (
            "u1/journal",
            "@anchor A1 2026-11-02\n\n@entry 2026-11-02-event-1\n  ANCHOR: A1\n  WHAT: \"needle in the journal\"\n  THREAD: none\n",
        ),
        (
            "u1/lanes/l1/report",
            "Report about a needle\nsecond line\n",
        ),
        (
            "u1/state",
            "status: ACTIVE\ncurrent_anchor: A1\nnext_action: \"work\"\nobjective: \"test\"\nrepos: []\n",
        ),
    ])
}

fn row(key: &str, etype: &str, id: &str, section: &str, snippet: &str) -> String {
    format!(
        "{{\"key\":\"{key}\",\"entity_type\":\"{etype}\",\"entity_id\":\"{id}\",\"section\":\"{section}\",\"snippet\":\"{snippet}\",\"score\":0}}"
    )
}

// SRCH-01 [the-engine-r27, modules-r10]
#[test]
fn document_set_answers_one_row_per_entity_and_section_in_bytewise_order() {
    let schema = searchdoc_schema();
    let result = exact_search(&schema, &searchdoc_values(), b"needle", 20).unwrap();
    assert_eq!(result.total_matches, 3);
    assert_eq!(
        result.hits,
        vec![
            SearchHit {
                key: b"u1/backlog".to_vec(),
                entity_type: b"task".to_vec(),
                entity_id: b"beta".to_vec(),
                section: b"backlog".to_vec(),
                snippet: b"Second needle".to_vec(),
                score: 0,
            },
            SearchHit {
                key: b"u1/journal".to_vec(),
                entity_type: b"entry".to_vec(),
                entity_id: b"2026-11-02-event-1".to_vec(),
                section: b"journal".to_vec(),
                snippet: b"needle in the journal".to_vec(),
                score: 0,
            },
            SearchHit {
                key: b"u1/lanes/l1/report".to_vec(),
                entity_type: b"lane".to_vec(),
                entity_id: b"u1/lanes/l1/report".to_vec(),
                section: b"lane_report".to_vec(),
                snippet: b"Report about a needle".to_vec(),
                score: 0,
            },
        ]
    );
    let answer = search_answer(b"searchdoc", b"needle", &result);
    let expected = format!(
        "{{\"namespace\":\"searchdoc\",\"query\":\"needle\",\"mode\":\"exact\",\"total_matches\":3,\"results\":[{},{},{}]}}\n",
        row("u1/backlog", "task", "beta", "backlog", "Second needle"),
        row("u1/journal", "entry", "2026-11-02-event-1", "journal", "needle in the journal"),
        row("u1/lanes/l1/report", "lane", "u1/lanes/l1/report", "lane_report", "Report about a needle"),
    );
    assert_eq!(String::from_utf8(answer).unwrap(), expected);
}

// SRCH-02 [the-engine-r27]
#[test]
fn limit_applies_after_the_walk_and_zero_answers_every_result() {
    let schema = searchdoc_schema();
    let vals = searchdoc_values();
    let one = exact_search(&schema, &vals, b"needle", 1).unwrap();
    assert_eq!(one.total_matches, 3);
    assert_eq!(one.hits.len(), 1);
    assert_eq!(one.hits[0].key, b"u1/backlog");
    let two = exact_search(&schema, &vals, b"needle", 2).unwrap();
    assert_eq!((two.total_matches, two.hits.len()), (3, 2));
    let all = exact_search(&schema, &vals, b"needle", 0).unwrap();
    assert_eq!((all.total_matches, all.hits.len()), (3, 3));
    let past = exact_search(&schema, &vals, b"needle", 99).unwrap();
    assert_eq!((past.total_matches, past.hits.len()), (3, 3));
    let order = exact_search(&schema, &vals, b"needle", 20).unwrap();
    let reversed: Vec<(Vec<u8>, Vec<u8>)> = vals.iter().rev().cloned().collect();
    let from_reversed = exact_search(&schema, &reversed, b"needle", 20).unwrap();
    assert_eq!(order, from_reversed);
}

// SRCH-03 [the-engine-r27, modules-r10]
#[test]
fn two_entities_of_one_key_and_section_and_the_state_row() {
    let schema = searchdoc_schema();
    let vals = searchdoc_values();
    let alpha = exact_search(&schema, &vals, b"alpha", 20).unwrap();
    assert_eq!(alpha.total_matches, 1);
    assert_eq!(
        (
            &alpha.hits[0].entity_type[..],
            &alpha.hits[0].entity_id[..],
            &alpha.hits[0].section[..],
            &alpha.hits[0].snippet[..]
        ),
        (
            &b"task"[..],
            &b"alpha"[..],
            &b"backlog"[..],
            &b"@task alpha"[..]
        )
    );
    let status = exact_search(&schema, &vals, b"status", 20).unwrap();
    assert_eq!(status.total_matches, 3);
    assert_eq!(
        status
            .hits
            .iter()
            .map(|h| (
                h.key.clone(),
                h.entity_type.clone(),
                h.entity_id.clone(),
                h.section.clone(),
                h.snippet.clone()
            ))
            .collect::<Vec<_>>(),
        vec![
            (
                b"u1/backlog".to_vec(),
                b"task".to_vec(),
                b"alpha".to_vec(),
                b"backlog".to_vec(),
                b"TODO".to_vec()
            ),
            (
                b"u1/backlog".to_vec(),
                b"task".to_vec(),
                b"beta".to_vec(),
                b"backlog".to_vec(),
                b"TODO".to_vec()
            ),
            (
                b"u1/state".to_vec(),
                b"session".to_vec(),
                b"u1/state".to_vec(),
                b"state".to_vec(),
                b"status: ACTIVE".to_vec()
            ),
        ]
    );
}

// SRCH-04 [the-engine-r27]
#[test]
fn folds_ascii_case_and_never_matches_a_column_zero_hash_line() {
    let schema = searchdoc_schema();
    let vals = searchdoc_values();
    let folded = exact_search(&schema, &vals, b"NEEDLE IN", 20).unwrap();
    assert_eq!(folded.total_matches, 1);
    assert_eq!(folded.hits[0].snippet, b"needle in the journal");
    let answer = search_answer(b"searchdoc", b"NEEDLE IN", &folded);
    assert!(String::from_utf8(answer)
        .unwrap()
        .contains("\"query\":\"NEEDLE IN\""));
    let period = exact_search(&schema, &vals, b"period", 20).unwrap();
    assert_eq!((period.total_matches, period.hits.len()), (0, 0));
    let flat = decl_schema("key: <a>/<b>\nsearch: flat\nformat: text\n");
    let indented = exact_search(
        &flat,
        &values(&[("k/one", "  # needle"), ("k/two", "a NEEDLE here")]),
        b"needle",
        20,
    )
    .unwrap();
    assert_eq!(indented.total_matches, 2);
    assert_eq!(indented.hits[0].snippet, b"# needle");
    assert_eq!(indented.hits[1].snippet, b"a NEEDLE here");
}

// SRCH-05 [the-engine-r27]
#[test]
fn snippet_trim_removes_label_and_quotes_with_blank_runs() {
    let flat = decl_schema("key: <a>/<b>\nsearch: flat\nformat: text\n");
    let r = exact_search(
        &flat,
        &[
            (b"k/one".to_vec(), b"  WHAT: \"  a needle  \"  ".to_vec()),
            (b"k/two".to_vec(), b"OBJECTIVE:needle".to_vec()),
        ],
        b"needle",
        20,
    )
    .unwrap();
    assert_eq!(r.hits.len(), 2);
    assert_eq!(r.hits[0].snippet, b"a needle");
    assert_eq!(r.hits[1].snippet, b"needle");
}

// SRCH-06 [the-engine-r27, modules-r10]
#[test]
fn document_default_reuse_keeps_one_entity_id_per_key() {
    let s = decl_schema(
        "key: <a>/<rest...>\nsuffix: .md\nsearch: documents\n\
         document: <a>/<rest...> sec session -\n\
         document: <a>/<rest...> sec session @anchor\n",
    );
    let vals = values(&[(
        "u/doc",
        "@anchor A1\n  WHAT: \"before needle\"\n@anchor A2\n  OBJECTIVE: \"second needle\"\n",
    )]);
    let r = exact_search(&s, &vals, b"needle", 20).unwrap();
    assert_eq!(r.total_matches, 1);
    assert_eq!(
        (
            &r.hits[0].entity_type[..],
            &r.hits[0].entity_id[..],
            &r.hits[0].section[..],
            &r.hits[0].snippet[..]
        ),
        (
            &b"session"[..],
            &b"u/doc"[..],
            &b"sec"[..],
            &b"before needle"[..]
        )
    );
    let plain = exact_search(&s, &values(&[("u/doc", "plain needle\n")]), b"needle", 20).unwrap();
    assert_eq!(plain.total_matches, 1);
    assert_eq!(plain.hits[0].entity_id, b"u/doc");
    assert_eq!(plain.hits[0].section, b"sec");
    assert_eq!(plain.hits[0].snippet, b"plain needle");
}

// SRCH-07 [the-engine-r27, modules-r10]
#[test]
fn flat_generic_and_json_forms_search_one_body_document() {
    let flat = decl_schema("key: <a>/<b>\nsearch: flat\nformat: text\n");
    assert_eq!(flat.form, b"flat");
    assert!(flat.rules.is_empty());
    let r = exact_search(
        &flat,
        &values(&[("f1/x", "flat needle value\n")]),
        b"needle",
        20,
    )
    .unwrap();
    assert_eq!(r.total_matches, 1);
    assert_eq!(
        (
            &r.hits[0].key[..],
            &r.hits[0].entity_type[..],
            &r.hits[0].entity_id[..],
            &r.hits[0].section[..],
            &r.hits[0].snippet[..]
        ),
        (
            &b"f1/x"[..],
            &b"document"[..],
            &b"f1/x"[..],
            &b"body"[..],
            &b"flat needle value"[..]
        )
    );
    let generic = decl_schema("key: <a>/<b>\n");
    assert_eq!(generic.form, b"");
    let g = exact_search(
        &generic,
        &values(&[("g1/x", "generic needle value\n")]),
        b"needle",
        20,
    )
    .unwrap();
    assert_eq!(g.hits[0].entity_type, b"document");
    assert_eq!(g.hits[0].entity_id, b"g1/x");
    assert_eq!(g.hits[0].section, b"body");
    assert_eq!(g.hits[0].snippet, b"generic needle value");
    let json = decl_schema(
        "key: <a>/<b>\nsearch: flat\nformat: json\nfields: title, body\ntitle: title\n",
    );
    let j = exact_search(
        &json,
        &values(&[(
            "j1/x",
            "{\"title\":\"Needle title\",\"body\":\"body needle\"}\n",
        )]),
        b"needle",
        20,
    )
    .unwrap();
    assert_eq!(j.total_matches, 1);
    assert_eq!(
        j.hits[0].snippet,
        b"{\"title\":\"Needle title\",\"body\":\"body needle\"}"
    );
}

// SRCH-08 [the-engine-r27]
#[test]
fn section_clash_refuses_as_a_kind() {
    let s = decl_schema(
        "key: <a>/<b>\nsuffix: .md\n\
         document: <a>/<b> one doc -\n\
         document: x/<b> two doc @h\n",
    );
    let r = exact_search(&s, &values(&[("x/y", "value\n")]), b"value", 20);
    assert_eq!(
        r,
        Err(SearchRefusal::SectionClash {
            key: b"x/y".to_vec()
        })
    );
    let ok = decl_schema("key: <a>/<b>\nsuffix: .md\ndocument: <a>/<b> one doc -\n");
    assert!(exact_search(&ok, &values(&[("x/y", "value\n")]), b"value", 20).is_ok());
    assert!(exact_search(&s, &Vec::new(), b"value", 20).is_ok());
}

// SRCH-09 [the-engine-r27]
#[test]
fn wire_helpers_return_refusal_kinds() {
    assert_eq!(check_search_mode(b"exact"), Ok(()));
    assert_eq!(check_search_mode(b"ranked-2_a"), Ok(()));
    for bad in [&b""[..], b"Exact", b"_x", b"a b"] {
        assert_eq!(
            check_search_mode(bad),
            Err(SearchRefusal::MalformedMode { mode: bad.to_vec() })
        );
    }
    assert_eq!(check_search_limit(None), Ok(20));
    assert_eq!(check_search_limit(Some(b"")), Ok(20));
    assert_eq!(check_search_limit(Some(b"0")), Ok(0));
    assert_eq!(check_search_limit(Some(b"1")), Ok(1));
    assert_eq!(check_search_limit(Some(b"007")), Ok(7));
    for bad in [&b"x"[..], b"-1", b" 1", b"1.5"] {
        assert_eq!(
            check_search_limit(Some(bad)),
            Err(SearchRefusal::MalformedLimit {
                limit: bad.to_vec()
            })
        );
    }
    assert_eq!(
        check_registered_mode(b"exact", &[b"exact".as_slice()]),
        Ok(())
    );
    assert_eq!(
        check_registered_mode(b"docs", &[b"exact".as_slice()]),
        Err(SearchRefusal::ModeNotRegistered {
            mode: b"docs".to_vec()
        })
    );
    assert_eq!(
        query_from_lines(&[b"query=needle".to_vec()]),
        Ok(b"needle".to_vec())
    );
    assert_eq!(
        query_from_lines(&[b"query=needle\r".to_vec(), Vec::new()]),
        Ok(b"needle".to_vec())
    );
    assert_eq!(
        query_from_lines(&[b"query=a\\nb".to_vec()]),
        Ok(b"a\nb".to_vec())
    );
    assert_eq!(
        query_from_lines(&[b"query=a".to_vec(), b"query=b".to_vec()]),
        Err(SearchRefusal::DuplicateQuery)
    );
    assert_eq!(
        query_from_lines(&[b"query=a".to_vec(), b"noise".to_vec()]),
        Err(SearchRefusal::UnknownPayloadLine {
            line: b"noise".to_vec()
        })
    );
    assert_eq!(query_from_lines(&[]), Err(SearchRefusal::MissingQuery));
    for blank in [&b"query="[..], b"query=   ", b"query=\\t"] {
        assert_eq!(
            query_from_lines(&[blank.to_vec()]),
            Err(SearchRefusal::EmptyQuery)
        );
    }
    let answer = search_answer(
        b"ns",
        b"q",
        &SearchResult {
            total_matches: 0,
            hits: Vec::new(),
        },
    );
    assert_eq!(answer, b"{\"namespace\":\"ns\",\"query\":\"q\",\"mode\":\"exact\",\"total_matches\":0,\"results\":[]}\n");
}
