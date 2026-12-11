//! The canonical data model's legacy golden table lives in the pure core crate with the model;
//! the one answer here is the load, whose wire the core's load module assembles, read here
//! through the data program's door over the same core and loop.

#![cfg(test)]

mod support;

/// The load answer of the legacy fixture: the state, backlog, knowledge, board and the
/// referenced units' parts, assembled by the load path that stays in this crate.
#[test]
fn the_legacy_fixture_answers_the_load() {
    let sb = support::root("golden-load");
    support::plant(&sb, "legacy-u", "legacy-u");
    let want = support::fixtures().join("golden/legacy-u/session.load.json");
    let got = support::ok(&sb, "session.load", "legacy-u", &[], &[]);
    assert_eq!(
        got.as_bytes(),
        std::fs::read(&want).expect("the load golden").as_slice(),
        "session.load against the golden"
    );
}
