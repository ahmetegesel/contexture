//! Direct table test of the core rule that turns any given finding spelling into its stored
//! name: ASCII letters upper-cased, every other run of bytes one underscore, edge underscores
//! dropped, and `None` when nothing remains; and the core's finding bad-name refusal text.

#![cfg(test)]

use ctx_core::unit_records::stored_finding_name;
use ctx_core::wire::unit_text::{
    finding_bad_name, ACT_FINDING_REPLACE, ACT_FINDING_SETTLE, ACT_FINDING_UPDATE,
    ACT_FINDING_WITHDRAW,
};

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

#[test]
fn finding_bad_name_text_keeps_the_spelling_and_asks_for_a_letter_or_digit() {
    for (act, label) in [
        (ACT_FINDING_SETTLE, "finding settle"),
        (ACT_FINDING_REPLACE, "finding replace"),
        (ACT_FINDING_WITHDRAW, "finding withdraw"),
        (ACT_FINDING_UPDATE, "finding update"),
    ] {
        let t = finding_bad_name(act, b"!!!");
        assert_eq!(String::from_utf8(t.act).expect("utf8"), label);
        assert_eq!(
            String::from_utf8(t.why).expect("utf8"),
            "!!! is not a finding name"
        );
        assert_eq!(
            String::from_utf8(t.next).expect("utf8"),
            "give a name with at least one letter or digit"
        );
    }
    for spelling in ["", "   ", "___", "---", "\t\n"] {
        let t = finding_bad_name(ACT_FINDING_SETTLE, spelling.as_bytes());
        assert_eq!(
            String::from_utf8(t.why).expect("utf8"),
            format!("{spelling} is not a finding name")
        );
        assert_eq!(
            String::from_utf8(t.next).expect("utf8"),
            "give a name with at least one letter or digit"
        );
    }
}
