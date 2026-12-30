//! The reference check a unit and lane verb asks before its write: each value's retired form
//! suggested as its full address, each value's address shape checked, and, where the verb walks
//! them, each target's existence proven through its owner. The check is the core's decision, run
//! through the shared loop; this module drives it and prints the one renderer's line. The retired
//! forms' table and the owner answer live in the core and the loop.

use ctx_core::contract::Answer;
use ctx_core::job::{Job, RefCheck};
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};

use crate::stream::Output;
use crate::unit_verbs::wire::cat;

/// vb_ref_ok: the app's shape and suggestion check for one value, before the hand-in. The loop
/// answers the core's full-address question and the owner walk it asks; a refusal is today's
/// line and its exit class.
pub fn ok<V: crate::inputs::EdgeValues>(
    values: &V,
    label: &[u8],
    value: &[u8],
    unit: &[u8],
    sink: &mut Output,
) -> Option<i32> {
    check(values, label, unit, &[value.to_vec()], true, false, sink)
}

/// vb_refs_exist: each full address names something that exists, checked before any lock, a ref
/// given twice checked once; the loop's address walk answers the core's question.
pub fn exist<V: crate::inputs::EdgeValues>(
    values: &V,
    label: &[u8],
    refs: &[Vec<u8>],
    sink: &mut Output,
) -> Option<i32> {
    check(values, label, b"<unit>", refs, false, true, sink)
}

/// The full address a retired form is written as, for the migration's rewrites and the forward
/// prefix check: the owner's answer through the loop, then the table's own classes.
pub fn suggest<V: crate::inputs::EdgeValues>(values: &V, t: &[u8], unit: &[u8]) -> Option<Vec<u8>> {
    let token = ctx_core::refs::suggestion_value(t);
    let answer = ctx_loop::reference::full(&values.workspace().root, values.ctx_bin(), token);
    ctx_core::refs::suggest(t, unit, &answer)
}

/// One check job through the shared loop: the check is a read, so it takes no turn; a refusal is
/// the renderer's line, and the loop's own failure keeps its bytes and code.
fn check<V: crate::inputs::EdgeValues>(
    app: &V,
    label: &[u8],
    unit: &[u8],
    values: &[Vec<u8>],
    shape: bool,
    walk: bool,
    sink: &mut Output,
) -> Option<i32> {
    let job = Job::RefCheck(RefCheck {
        label: label.to_vec(),
        unit: unit.to_vec(),
        values: values.to_vec(),
        shape,
        walk,
    });
    let store = Store::open(app.workspace(), app.edge(), b"unit");
    let bin = app.ctx_bin().to_vec();
    match Loop::new(store, 0, bin, ctx_storage::LOCK_WAIT).run(&job) {
        Outcome::Answered { answer, .. } => {
            debug_assert!(matches!(&answer, Answer::RefsChecked));
            None
        }
        Outcome::Refused(r) | Outcome::LandingRefused { refusal: r, .. } => {
            sink.err(&refusal::line(&r, Form::Line));
            Some(refusal::exit_class(&r))
        }
        Outcome::TurnFailed(f) => {
            sink.err(&f.stderr);
            Some(f.rc)
        }
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => {
            sink.err(
                b"ref.check: error: the shared loop left no answer for the reference check (ERR_CAPABILITY_UNSUPPORTED)\n",
            );
            Some(2)
        }
    }
}

/// vb_path_inside: whether a file path lies inside the workspace, in or out.
pub(crate) fn inside(root: &[u8], p: &[u8]) -> bool {
    let rel: &[u8] = if ctx_storage::sys::root_len(p) > 0 {
        let pl = cat(&[p, b"/"]);
        let rl = cat(&[root, b"/"]);
        if !pl.starts_with(&rl) {
            return false;
        }
        p.get(root.len() + 1..).unwrap_or_default()
    } else {
        p
    };
    let mut depth: i64 = 0;
    for s in rel.split(|&c| c == b'/') {
        if s == b".." {
            depth -= 1;
            if depth < 0 {
                return false;
            }
        } else if !s.is_empty() && s != b"." {
            depth += 1;
        }
    }
    true
}
