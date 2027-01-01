//! Direct table test of the core rule that turns any given finding spelling into its stored
//! name: ASCII letters upper-cased, every other run of bytes one underscore, edge underscores
//! dropped, and `None` when nothing remains.

#![cfg(test)]

use ctx_core::unit_records::stored_finding_name;

fn stored(given: &str) -> Option<String> {
    stored_finding_name(given.as_bytes()).map(|bytes| String::from_utf8(bytes).expect("utf8"))
}

#[test]
fn stored_finding_name_covers_probe_spellings_runs_digits_non_ascii_and_none() {
    let cases: &[(&str, Option<&str>)] = &[
        ("THE_PROOF2", Some("THE_PROOF2")),
        ("2FAST", Some("2FAST")),
        ("my-finding", Some("MY_FINDING")),
        ("my_finding", Some("MY_FINDING")),
        ("My Finding", Some("MY_FINDING")),
        ("MyFinding", Some("MYFINDING")),
        ("THE-PROOF", Some("THE_PROOF")),
        ("the_proof", Some("THE_PROOF")),
        ("keep_internal_underscore", Some("KEEP_INTERNAL_UNDERSCORE")),
        ("A__B", Some("A_B")),
        ("___EDGE__AND__MIDDLE___", Some("EDGE_AND_MIDDLE")),
        ("_LEADING", Some("LEADING")),
        ("TRAILING_", Some("TRAILING")),
        ("two  spaces", Some("TWO_SPACES")),
        ("commas, dots.and---dashes", Some("COMMAS_DOTS_AND_DASHES")),
        ("lower", Some("LOWER")),
        ("A1b2C3", Some("A1B2C3")),
        ("123", Some("123")),
        ("café", Some("CAF")),
        ("über", Some("BER")),
        ("é", None),
        ("日本語", None),
        ("", None),
        ("   ", None),
        ("___", None),
        ("---", None),
        ("-_-", None),
        ("\t\n", None),
    ];
    for (given, want) in cases {
        let got = stored(given);
        assert_eq!(got.as_deref(), *want, "stored_finding_name({given:?})");
    }
}
