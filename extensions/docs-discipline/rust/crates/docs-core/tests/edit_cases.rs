//! The edit engine's behavior cases from the shell suite, re-bound to the Rust engine and
//! checked against `docs-edit.awk` byte for byte: the W1 to W60 goldens and every refusal.
//! The awk engine stays the oracle here only; the product path never starts it.

#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use docs_core::edit::{self, Act, Action, Request};
use docs_core::grammar::Grammar;

const TESTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../tests");
const SCRIPTS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../.contexture/extensions/modules/docs/scripts"
);
const ID_SEED: &str = "20261107";

fn grammar() -> Grammar {
    Grammar::parse(&fs::read_to_string(format!("{SCRIPTS}/doc.grammar")).expect("grammar"))
        .expect("schema")
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(format!("{TESTS}/write/{name}"))
}

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("edit-cases");
    fs::create_dir_all(&dir).expect("scratch");
    dir.join(name)
}

fn read(path: &Path) -> Vec<u8> {
    fs::read(path).expect("doc")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn act(kind: Act, field: &str, value: &str) -> Action {
    Action {
        kind,
        field: field.as_bytes().to_vec(),
        value: value.as_bytes().to_vec(),
    }
}

struct Case {
    label: String,
    verb: String,
    request: Request,
    doc: PathBuf,
    payload: PathBuf,
    seed: String,
}

fn case(label: &str, verb: &str, mut request: Request, doc: &Path) -> Case {
    if request.repo.is_empty() {
        request.repo = "wtest".to_string();
    }
    Case {
        label: label.to_string(),
        verb: verb.to_string(),
        request,
        doc: doc.to_path_buf(),
        payload: PathBuf::from("/dev/null"),
        seed: ID_SEED.to_string(),
    }
}

fn with_payload(mut case: Case, payload: &Path) -> Case {
    case.payload = payload.to_path_buf();
    case
}

fn with_seed(mut case: Case, seed: &str) -> Case {
    case.seed = seed.to_string();
    case
}

fn awk(case: &Case) -> (Vec<u8>, Vec<u8>, i32) {
    let no_eol = read(&case.doc).last().is_some_and(|&b| b != b'\n');
    let mut cmd = Command::new("awk");
    cmd.arg("-f")
        .arg(format!("{SCRIPTS}/docs-edit.awk"))
        .arg("part=1")
        .arg(format!("{SCRIPTS}/doc.grammar"))
        .arg("part=2")
        .arg(&case.doc)
        .arg("part=3")
        .arg(&case.payload)
        .env("LC_ALL", "C")
        .env("EDIT_VERB", format!("ctx docs {}", case.verb))
        .env("EDIT_OP", &case.request.op)
        .env("EDIT_REPO", &case.request.repo)
        .env("EDIT_SLUG", &case.request.slug)
        .env("EDIT_KIND", &case.request.kind)
        .env("EDIT_BLOCK", &case.request.block)
        .env("EDIT_KEY", &case.request.key)
        .env("EDIT_AFTER", &case.request.after)
        .env("EDIT_FIRST", if case.request.first { "1" } else { "0" })
        .env("EDIT_REMOVE", if case.request.remove { "1" } else { "0" })
        .env("EDIT_ID", &case.request.id)
        .env("EDIT_DRY", if case.request.dry { "1" } else { "0" })
        .env("EDIT_NOEOL", if no_eol { "1" } else { "0" })
        .env("EDIT_OLD", text(&case.request.old))
        .env("EDIT_NEW", text(&case.request.new))
        .env("EDIT_NA", case.request.actions.len().to_string())
        .env("EDIT_SEED", &case.seed);
    for (at, action) in case.request.actions.iter().enumerate() {
        let n = at + 1;
        cmd.env(
            format!("EDIT_A_{n}"),
            match action.kind {
                Act::Set => "set",
                Act::Unset => "unset",
                Act::Add => "add",
                Act::Remove => "remove",
            },
        )
        .env(format!("EDIT_F_{n}"), text(&action.field))
        .env(format!("EDIT_V_{n}"), text(&action.value));
    }
    if let Some(stdin) = case.request.stdin_action {
        cmd.env("EDIT_STDIN_N", (stdin + 1).to_string());
    }
    let out = cmd.output().expect("awk");
    (out.stdout, out.stderr, out.status.code().unwrap_or(1))
}

fn rust(case: &Case, grammar: &Grammar) -> (Vec<u8>, Vec<u8>, i32) {
    let mut request = case.request.clone();
    request.no_eol = read(&case.doc).last().is_some_and(|&b| b != b'\n');
    request.seed = Some(case.seed.clone());
    request.payload = read(&case.payload);
    match edit::run(&request, grammar, &read(&case.doc)) {
        Ok(outcome) => {
            let mut stderr = Vec::new();
            if !outcome.note.is_empty() {
                stderr.extend_from_slice(&outcome.note);
                stderr.push(b'\n');
            }
            if let Some(listing) = outcome.listing {
                stderr.extend_from_slice(&listing);
                stderr.push(b'\n');
            }
            if let Some(show) = outcome.show {
                stderr.extend_from_slice(&show);
                stderr.push(b'\n');
            }
            (outcome.stdout, stderr, 0)
        }
        Err(error) => (
            Vec::new(),
            format!("ctx docs {}: {}\n", case.verb, error.message).into_bytes(),
            1,
        ),
    }
}

fn check(case: &Case, grammar: &Grammar) {
    let expected = awk(case);
    let actual = rust(case, grammar);
    assert_eq!(
        text(&actual.0),
        text(&expected.0),
        "{}: stdout differs (rust stderr {:?}, awk stderr {:?})",
        case.label,
        text(&actual.1),
        text(&expected.1)
    );
    assert_eq!(
        text(&actual.1),
        text(&expected.1),
        "{}: stderr differs",
        case.label
    );
    assert_eq!(actual.2, expected.2, "{}: rc differs", case.label);
}

#[test]
fn the_edit_engine_answers_the_w1_to_w60_goldens_and_refusals() {
    let grammar = grammar();
    let unit = fixture("unit.md");
    let conv = fixture("conv.md");
    let map = fixture("map.md");
    let mut cases = Vec::new();

    let written = read(&fixture("written.md"));
    let nonl = scratch("nonl.md");
    fs::write(
        &nonl,
        text(&written)
            .replace("@doc structural written", "@doc structural nonl")
            .trim_end_matches('\n'),
    )
    .expect("nonl");
    let written2 = scratch("written2.md");
    fs::write(
        &written2,
        text(&written).replace("A doc written whole", "A doc written twice"),
    )
    .expect("written2");
    let cr = scratch("cr.md");
    let cr_text = text(&written)
        .replace("@doc structural written", "@doc structural crdoc")
        .replace("Own the", "Own the\r");
    fs::write(&cr, cr_text).expect("cr");

    let mut new = Request {
        op: "new".to_string(),
        slug: "fresh".to_string(),
        kind: "structural".to_string(),
        ..Request::default()
    };
    new.actions = vec![
        act(Act::Set, "description", "A fresh doc"),
        act(Act::Set, "sources", "src/fresh/**"),
        act(Act::Set, "keywords", "fresh"),
    ];
    cases.push(case("W1", "new", new, Path::new("/dev/null")));
    cases.push(case(
        "W2",
        "write",
        Request {
            op: "write".to_string(),
            slug: "written".to_string(),
            ..Request::default()
        },
        &fixture("written.md"),
    ));
    cases.push(case(
        "W3",
        "write",
        Request {
            op: "write".to_string(),
            slug: "written".to_string(),
            ..Request::default()
        },
        &written2,
    ));
    cases.push(case(
        "W5",
        "write",
        Request {
            op: "write".to_string(),
            slug: "nonl".to_string(),
            ..Request::default()
        },
        &nonl,
    ));
    let mut header = Request {
        op: "header".to_string(),
        slug: "unit".to_string(),
        ..Request::default()
    };
    header.actions = vec![
        act(Act::Add, "sources", "src/more/**"),
        act(Act::Remove, "keywords", "unit"),
        act(Act::Set, "upstream", "An upstream note"),
    ];
    cases.push(case("W6", "header", header, &unit));
    let mut map_add = Request {
        op: "header".to_string(),
        slug: "map".to_string(),
        ..Request::default()
    };
    map_add.actions = vec![act(Act::Add, "children", "unit")];
    let map_child = scratch("map-with-child.md");
    let map_first = rust(&case("W7a", "header", map_add.clone(), &map), &grammar);
    cases.push(case("W7-add", "header", map_add, &map));
    fs::write(&map_child, &map_first.0).expect("map child");
    let mut map_remove = Request {
        op: "header".to_string(),
        slug: "map".to_string(),
        ..Request::default()
    };
    map_remove.actions = vec![act(Act::Remove, "children", "unit")];
    cases.push(case("W7", "header", map_remove, &map_child));
    let mut rule_add = Request {
        op: "rule".to_string(),
        slug: "conv".to_string(),
        block: "rule".to_string(),
        key: "docs/third".to_string(),
        after: "docs/first".to_string(),
        ..Request::default()
    };
    rule_add.actions = vec![
        act(Act::Set, "directive", "never"),
        act(Act::Set, "statement", "The third rule"),
        act(Act::Set, "status", "aspirational"),
        act(Act::Set, "prevalence", "rare"),
        act(Act::Set, "layer", "repo"),
        act(Act::Set, "provenance", "ratified"),
        act(Act::Set, "evidence", "thirdSym"),
    ];
    cases.push(case("W8", "rule", rule_add, &conv));
    let mut rule_update = Request {
        op: "rule".to_string(),
        slug: "conv".to_string(),
        block: "rule".to_string(),
        key: "docs/second".to_string(),
        ..Request::default()
    };
    rule_update.actions = vec![
        act(Act::Set, "caution", "Mind it"),
        act(Act::Set, "status", "violated"),
    ];
    cases.push(case("W9", "rule", rule_update, &conv));
    cases.push(case(
        "W10",
        "rule",
        Request {
            op: "rule".to_string(),
            slug: "conv".to_string(),
            block: "rule".to_string(),
            key: "docs/first".to_string(),
            remove: true,
            ..Request::default()
        },
        &conv,
    ));
    let mut pitfall_add = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "pitfalls".to_string(),
        ..Request::default()
    };
    pitfall_add.actions = vec![
        act(Act::Set, "summary", "The second pitfall"),
        act(Act::Set, "class", "gotcha"),
        act(Act::Set, "severity", "low"),
        act(Act::Set, "trigger", "Another trigger"),
        act(Act::Set, "consequence", "Another consequence"),
        act(Act::Set, "evidence", "pitTwo"),
    ];
    cases.push(case("W11", "pitfall", pitfall_add, &unit));
    let mut pitfall_update = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "pitfalls".to_string(),
        key: "unit-p1".to_string(),
        ..Request::default()
    };
    pitfall_update.actions = vec![
        act(Act::Set, "severity", "high"),
        act(Act::Set, "consequence", "Now one line"),
    ];
    cases.push(case("W12", "pitfall", pitfall_update, &unit));
    cases.push(case(
        "W13",
        "pitfall",
        Request {
            op: "entry".to_string(),
            slug: "unit".to_string(),
            block: "pitfalls".to_string(),
            key: "unit-p1".to_string(),
            remove: true,
            ..Request::default()
        },
        &unit,
    ));
    let mut entry_add = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "contract".to_string(),
        after: "#1".to_string(),
        ..Request::default()
    };
    entry_add.actions = vec![
        act(Act::Set, "rule", "The middle invariant"),
        act(Act::Set, "evidence", "midSym"),
    ];
    cases.push(case("W14", "entry", entry_add, &unit));
    let mut legacy = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "contract".to_string(),
        key: "#2".to_string(),
        ..Request::default()
    };
    legacy.actions = vec![act(Act::Set, "evidence", "secondSym2")];
    cases.push(case("W15", "entry", legacy, &unit));
    let mut first = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "responsibilities".to_string(),
        first: true,
        ..Request::default()
    };
    first.actions = vec![act(Act::Set, "text", "Own the first thing")];
    cases.push(case("W16", "entry", first, &unit));
    let mut edge = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "edges".to_string(),
        key: "exposes:GET /unit".to_string(),
        ..Request::default()
    };
    edge.actions = vec![act(Act::Set, "detail", "Serves the unit twice.")];
    cases.push(case("W17", "entry", edge.clone(), &unit));
    edge.key = "exposes:GET%20/unit".to_string();
    cases.push(case("W17b", "entry", edge, &unit));
    cases.push(case(
        "W18",
        "entry",
        Request {
            op: "entry".to_string(),
            slug: "unit".to_string(),
            block: "see_also".to_string(),
            key: "other".to_string(),
            remove: true,
            ..Request::default()
        },
        &unit,
    ));
    let mut flow = Request {
        op: "entry".to_string(),
        slug: "map".to_string(),
        block: "data_flow".to_string(),
        ..Request::default()
    };
    flow.actions = vec![
        act(Act::Set, "from", "beta"),
        act(Act::Set, "to", "gamma"),
        act(Act::Set, "evidence", "flowTwo"),
        act(Act::Set, "detail", "line one\nline two"),
    ];
    cases.push(case("W19", "entry", flow, &map));
    let mut stdin = Request {
        op: "entry".to_string(),
        slug: "map".to_string(),
        block: "dependency_rules".to_string(),
        key: "#1".to_string(),
        ..Request::default()
    };
    stdin.actions = vec![act(Act::Set, "detail", "")];
    stdin.stdin_action = Some(0);
    cases.push(with_payload(
        case("W20", "entry", stdin, &map),
        &fixture("deprule-detail.txt"),
    ));
    let section_replace = Request {
        op: "section".to_string(),
        slug: "unit".to_string(),
        block: "see_also".to_string(),
        ..Request::default()
    };
    cases.push(with_payload(
        case("W22", "section", section_replace, &unit),
        &fixture("see-also.block"),
    ));
    let section_first = Request {
        op: "section".to_string(),
        slug: "conv".to_string(),
        block: "rule".to_string(),
        key: "docs/fourth".to_string(),
        first: true,
        ..Request::default()
    };
    cases.push(with_payload(
        case("W23", "section", section_first, &conv),
        &fixture("rule-fourth.block"),
    ));
    let replace = Request {
        op: "replace".to_string(),
        slug: "unit".to_string(),
        old: b"invariant holds".to_vec(),
        new: b"invariant stands".to_vec(),
        ..Request::default()
    };
    cases.push(case("W24", "replace", replace, &unit));
    cases.push(case(
        "W27",
        "ids",
        Request {
            op: "ids".to_string(),
            slug: "unit".to_string(),
            ..Request::default()
        },
        &unit,
    ));
    cases.push(case(
        "W29",
        "show",
        Request {
            op: "show".to_string(),
            slug: "unit".to_string(),
            block: "pitfalls".to_string(),
            key: "unit-p1".to_string(),
            ..Request::default()
        },
        &unit,
    ));
    cases.push(case(
        "W29b",
        "show",
        Request {
            op: "show".to_string(),
            slug: "unit".to_string(),
            block: "edges".to_string(),
            key: "exposes:GET%20/unit".to_string(),
            ..Request::default()
        },
        &unit,
    ));

    let mut unknown_field = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "pitfalls".to_string(),
        key: "unit-p1".to_string(),
        ..Request::default()
    };
    unknown_field.actions = vec![act(Act::Set, "bogus", "x")];
    cases.push(case("W31", "pitfall", unknown_field, &unit));
    let mut bad_severity = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "pitfalls".to_string(),
        key: "unit-p1".to_string(),
        ..Request::default()
    };
    bad_severity.actions = vec![act(Act::Set, "severity", "urgent")];
    cases.push(case("W32", "pitfall", bad_severity, &unit));
    let mut bad_directive = Request {
        op: "rule".to_string(),
        slug: "conv".to_string(),
        block: "rule".to_string(),
        key: "docs/second".to_string(),
        ..Request::default()
    };
    bad_directive.actions = vec![act(Act::Set, "directive", "maybe")];
    cases.push(case("W33", "rule", bad_directive, &conv));
    let mut missing_evidence = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "pitfalls".to_string(),
        ..Request::default()
    };
    missing_evidence.actions = vec![
        act(Act::Set, "summary", "s"),
        act(Act::Set, "class", "bug"),
        act(Act::Set, "severity", "low"),
        act(Act::Set, "trigger", "t"),
        act(Act::Set, "consequence", "c"),
    ];
    cases.push(case("W34", "pitfall", missing_evidence, &unit));
    let mut missing_statement = Request {
        op: "rule".to_string(),
        slug: "conv".to_string(),
        block: "rule".to_string(),
        key: "docs/fifth".to_string(),
        ..Request::default()
    };
    missing_statement.actions = vec![
        act(Act::Set, "directive", "must"),
        act(Act::Set, "status", "followed"),
        act(Act::Set, "prevalence", "rare"),
        act(Act::Set, "layer", "repo"),
        act(Act::Set, "provenance", "ratified"),
        act(Act::Set, "evidence", "e"),
    ];
    cases.push(case("W35", "rule", missing_statement, &conv));
    let mut duplicate_key = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "see_also".to_string(),
        ..Request::default()
    };
    duplicate_key.actions = vec![act(Act::Set, "ref", "other"), act(Act::Set, "why", "again")];
    cases.push(case("W36", "entry", duplicate_key, &unit));
    let mut duplicate_id = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "pitfalls".to_string(),
        id: "unit-p1".to_string(),
        ..Request::default()
    };
    duplicate_id.actions = vec![
        act(Act::Set, "summary", "s"),
        act(Act::Set, "class", "bug"),
        act(Act::Set, "severity", "low"),
        act(Act::Set, "trigger", "t"),
        act(Act::Set, "consequence", "c"),
        act(Act::Set, "evidence", "e"),
    ];
    cases.push(case("W37", "pitfall", duplicate_id, &unit));
    let twin = scratch("twin.md");
    fs::write(
        &twin,
        "@doc structural twin\n  repo: wtest\n  description: \"Two keys, one spelled as the other's address\"\n  sources: [t/**]\n  keywords: [t]\n\n@see_also\n  - ref: \"x y\"\n    why: \"the blank one\"\n  - ref: \"x%20y\"\n    why: \"the percent one\"\n",
    )
    .expect("twin");
    cases.push(case(
        "W38b-ambiguous",
        "show",
        Request {
            op: "show".to_string(),
            slug: "twin".to_string(),
            block: "see_also".to_string(),
            key: "x%20y".to_string(),
            ..Request::default()
        },
        &twin,
    ));
    cases.push(case(
        "W38b-encoded",
        "show",
        Request {
            op: "show".to_string(),
            slug: "twin".to_string(),
            block: "see_also".to_string(),
            key: "x%2520y".to_string(),
            ..Request::default()
        },
        &twin,
    ));
    let mut missing_entry = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "contract".to_string(),
        key: "unit-r9".to_string(),
        ..Request::default()
    };
    missing_entry.actions = vec![act(Act::Set, "evidence", "x")];
    cases.push(case("W38", "entry", missing_entry, &unit));
    cases.push(case(
        "W39",
        "rule",
        Request {
            op: "rule".to_string(),
            slug: "conv".to_string(),
            block: "rule".to_string(),
            key: "docs/nosuch".to_string(),
            remove: true,
            ..Request::default()
        },
        &conv,
    ));
    let mut newline = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "pitfalls".to_string(),
        key: "unit-p1".to_string(),
        ..Request::default()
    };
    newline.actions = vec![act(Act::Set, "severity", "low\nx")];
    cases.push(case("W44", "pitfall", newline, &unit));
    let mut carriage = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "pitfalls".to_string(),
        key: "unit-p1".to_string(),
        ..Request::default()
    };
    carriage.actions = vec![act(Act::Set, "summary", "a\rb")];
    cases.push(case("W45", "pitfall", carriage, &unit));
    cases.push(case(
        "W46",
        "write",
        Request {
            op: "write".to_string(),
            slug: "crdoc".to_string(),
            ..Request::default()
        },
        &cr,
    ));
    cases.push(case(
        "W47",
        "replace",
        Request {
            op: "replace".to_string(),
            slug: "unit".to_string(),
            old: b"invariant holds".to_vec(),
            new: b"a\rb".to_vec(),
            ..Request::default()
        },
        &unit,
    ));
    cases.push(case(
        "W48",
        "replace",
        Request {
            op: "replace".to_string(),
            slug: "unit".to_string(),
            old: b"holds\r".to_vec(),
            new: b"x".to_vec(),
            ..Request::default()
        },
        &unit,
    ));
    let mut stable = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "pitfalls".to_string(),
        key: "unit-p1".to_string(),
        id: "unit-p3".to_string(),
        ..Request::default()
    };
    stable.actions = vec![act(Act::Set, "summary", "x")];
    cases.push(case("W50", "pitfall", stable, &unit));
    cases.push(case(
        "W54",
        "write",
        Request {
            op: "write".to_string(),
            slug: "other".to_string(),
            ..Request::default()
        },
        &fixture("written.md"),
    ));
    let mut unset_required = Request {
        op: "header".to_string(),
        slug: "unit".to_string(),
        ..Request::default()
    };
    unset_required.actions = vec![act(Act::Unset, "description", "")];
    cases.push(case("W55", "header", unset_required, &unit));
    let mut empty_required = Request {
        op: "header".to_string(),
        slug: "unit".to_string(),
        ..Request::default()
    };
    empty_required.actions = vec![act(Act::Remove, "sources", "src/unit/**")];
    cases.push(case("W56", "header", empty_required, &unit));
    let mut line_number = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "contract".to_string(),
        key: "#1".to_string(),
        ..Request::default()
    };
    line_number.actions = vec![act(Act::Set, "evidence", "file.sh:12")];
    cases.push(case("W57", "entry", line_number, &unit));
    cases.push(with_payload(
        case(
            "W58",
            "section",
            Request {
                op: "section".to_string(),
                slug: "unit".to_string(),
                block: "see_also".to_string(),
                ..Request::default()
            },
            &unit,
        ),
        &fixture("rule-fourth.block"),
    ));
    let mut empty_value = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "pitfalls".to_string(),
        key: "unit-p1".to_string(),
        ..Request::default()
    };
    empty_value.actions = vec![act(Act::Set, "summary", "")];
    cases.push(case("W59", "pitfall", empty_value, &unit));
    let mut block_kind = Request {
        op: "entry".to_string(),
        slug: "conv".to_string(),
        block: "pitfalls".to_string(),
        ..Request::default()
    };
    block_kind.actions = vec![
        act(Act::Set, "summary", "s"),
        act(Act::Set, "class", "bug"),
        act(Act::Set, "severity", "low"),
        act(Act::Set, "trigger", "t"),
        act(Act::Set, "consequence", "c"),
        act(Act::Set, "evidence", "e"),
    ];
    cases.push(case("W60", "pitfall", block_kind, &conv));

    // a bare responsibilities head that opens with a field-shaped word keeps its whole text
    // (docs-edit.awk's unit_value reads the bare head whole, colon included)
    let bare_colon = scratch("bare-colon.md");
    fs::write(
        &bare_colon,
        "@doc structural bare\n  repo: wtest\n  description: \"bare\"\n  sources: [b/**]\n  keywords: [b]\n\n@responsibilities\n  - note: owns the thing\n    id: bare-o-abcde\n",
    )
    .expect("bare colon");
    let mut bare_update = Request {
        op: "entry".to_string(),
        slug: "bare".to_string(),
        block: "responsibilities".to_string(),
        key: "bare-o-abcde".to_string(),
        ..Request::default()
    };
    bare_update.actions = vec![act(Act::Set, "text", "Own it")];
    cases.push(case("bare-colon", "entry", bare_update, &bare_colon));

    // a rule placed first sits before the first rule block, one blank line between
    let mut rule_first = Request {
        op: "rule".to_string(),
        slug: "conv".to_string(),
        block: "rule".to_string(),
        key: "docs/zeroth".to_string(),
        first: true,
        ..Request::default()
    };
    rule_first.actions = vec![
        act(Act::Set, "directive", "must"),
        act(Act::Set, "statement", "Zeroth"),
        act(Act::Set, "status", "followed"),
        act(Act::Set, "prevalence", "rare"),
        act(Act::Set, "layer", "repo"),
        act(Act::Set, "provenance", "extracted"),
        act(Act::Set, "evidence", "zero"),
    ];
    cases.push(case("rule-first", "rule", rule_first, &conv));

    for case in &cases {
        check(case, &grammar);
    }
}

#[test]
fn the_opaque_id_draw_and_address_cases_match() {
    let grammar = grammar();
    let unit = fixture("unit.md");
    let golden = read(&fixture("exp-ids.md"));
    let opaque = scratch("opaque.md");
    fs::write(
        &opaque,
        text(&read(&fixture("unit.md"))).replace("  - id: unit-p1", "  - id: unit-p-kb1uj"),
    )
    .expect("opaque");
    let mut cases = Vec::new();
    let pitfall = |slug: &str, id: &str| {
        let mut request = Request {
            op: "entry".to_string(),
            slug: slug.to_string(),
            block: "pitfalls".to_string(),
            id: id.to_string(),
            ..Request::default()
        };
        request.actions = vec![
            act(Act::Set, "summary", "s"),
            act(Act::Set, "class", "bug"),
            act(Act::Set, "severity", "low"),
            act(Act::Set, "trigger", "t"),
            act(Act::Set, "consequence", "c"),
            act(Act::Set, "evidence", "e"),
        ];
        request
    };
    cases.push(case("opaque-seed", "pitfall", pitfall("unit", ""), &unit));
    cases.push(case(
        "opaque-redraw",
        "pitfall",
        pitfall("unit", ""),
        &opaque,
    ));
    cases.push(with_seed(
        case("opaque-zero", "pitfall", pitfall("unit", ""), &unit),
        "0",
    ));
    for seed in ["-1", "-7", "nan", "inf", "0x10", "1.5", "abc"] {
        cases.push(with_seed(
            case(
                &format!("opaque-seed-{seed}"),
                "pitfall",
                pitfall("unit", ""),
                &unit,
            ),
            seed,
        ));
    }
    let keyed = Request {
        op: "ids".to_string(),
        slug: "unit".to_string(),
        ..Request::default()
    };
    cases.push(with_seed(
        case("ids-zero", "ids", keyed.clone(), &unit),
        "0",
    ));
    cases.push(with_seed(case("ids-negative", "ids", keyed, &unit), "-1"));
    // the id draw names the doc's own @doc slug, not the address slug (the shell's parse_doc)
    let mismatched = scratch("mismatched.md");
    fs::write(
        &mismatched,
        "@doc conventions conv\n  repo: wtest\n  description: \"c\"\n\n@contract\n  - rule: \"A\"\n    evidence: \"a\"\n",
    )
    .expect("mismatched");
    let mismatched_ids = Request {
        op: "ids".to_string(),
        slug: "other".to_string(),
        dry: true,
        ..Request::default()
    };
    cases.push(case(
        "ids-mismatched-doc",
        "ids",
        mismatched_ids,
        &mismatched,
    ));
    for id in ["unit-p7", "unit-p-zz9zz"] {
        cases.push(case(
            &format!("opaque-id-{id}"),
            "pitfall",
            pitfall("unit", id),
            &unit,
        ));
    }
    for id in [
        "unit-p-ZZ9ZZ",
        "unit-p-abcd",
        "unit-p-abcdef",
        "unit-p0",
        "unit-r-abcde",
        "other-p-abcde",
        "unit-p-ab_cd",
    ] {
        cases.push(case(
            &format!("opaque-bad-{id}"),
            "pitfall",
            pitfall("unit", id),
            &unit,
        ));
    }
    cases.push(case(
        "opaque-show",
        "show",
        Request {
            op: "show".to_string(),
            slug: "unit".to_string(),
            block: "pitfalls".to_string(),
            key: "unit-p-kb1uj".to_string(),
            ..Request::default()
        },
        &opaque,
    ));
    let mut update = Request {
        op: "entry".to_string(),
        slug: "unit".to_string(),
        block: "pitfalls".to_string(),
        key: "unit-p-kb1uj".to_string(),
        ..Request::default()
    };
    update.actions = vec![act(Act::Set, "severity", "high")];
    cases.push(case("opaque-update", "pitfall", update, &opaque));
    let mixed = scratch("mixed.md");
    let mixed_text = text(&read(&fixture("unit.md"))).replace(
        "    evidence: \"firstSym\"",
        "    id: unit-r1\n    evidence: \"firstSym\"",
    );
    fs::write(&mixed, mixed_text).expect("mixed");
    cases.push(case(
        "opaque-mixed-ids",
        "ids",
        Request {
            op: "ids".to_string(),
            slug: "unit".to_string(),
            ..Request::default()
        },
        &mixed,
    ));
    // the golden file is the shell's own answer for the ids case; keep the reference in the
    // test so a wrong fixture path cannot pass silently
    assert!(!golden.is_empty());
    for case in &cases {
        check(case, &grammar);
    }
}
