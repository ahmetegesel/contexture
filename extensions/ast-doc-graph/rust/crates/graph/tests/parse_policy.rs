//! The parse-error policy: the compiler API extractor parses with recovery and
//! never fails a file, with no diagnostic. The port keeps the non-fatal,
//! silent contract; oxc's own fatal recovery yields an empty program, so the
//! file contributes no rows instead of the compiler API's malformed one.

use std::path::{Path, PathBuf};

use graph::{extract_file, extract_files, with_program};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/parse-errors")
}

#[test]
fn a_syntax_error_never_refuses_the_file() {
    for name in ["bad-open.ts", "mixed.ts"] {
        let file = fixtures().join(name);
        let extracted = extract_file(&file, &fixtures()).expect("a malformed file is not refused");
        assert!(
            extracted.symbols.is_empty(),
            "{name}: oxc's fatal recovery has no statements"
        );
        assert!(extracted.edges.is_empty(), "{name}: no edges");
    }
}

#[test]
fn one_malformed_file_does_not_poison_a_run() {
    let files = ["bad-open.ts", "good.ts", "mixed.ts"].map(|name| fixtures().join(name));
    let extracted = extract_files(&files, &fixtures()).expect("the run is not refused");
    let names = extracted
        .symbols
        .iter()
        .map(|symbol| symbol.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, ["stillIndexed"]);
}

#[test]
fn the_parse_layer_returns_the_recovered_program_instead_of_an_error() {
    let body = with_program(Path::new("bad.ts"), "function ( {", |program| {
        program.body.len()
    })
    .expect("a syntax error is not a refusal");
    assert_eq!(body, 0, "oxc's fatal recovery drops the statements");
}
