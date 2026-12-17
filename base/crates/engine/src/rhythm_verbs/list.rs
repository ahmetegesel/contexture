//! ctx rhythm list: one line per effective rhythm with its trigger and activation, the warnings of
//! the files that never list, and the select line. The effective names, their origins, and their
//! grammar defects are the pure core's answer over the shared loop's read; this file makes today's
//! bytes, and a failed stdout write is passed over as the shell's list passed over it.

use std::io::Write;

use ctx_core::contract::{Answer, RhythmLine, RhythmOrigin, RhythmSkip};
use ctx_core::job::{Job, RhythmList};

use crate::rhythm;
use crate::unit_verbs::wire::{self, cat, line};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    if !args.is_empty() {
        line(b"Usage: ctx rhythm list");
        line(b"help: ctx rhythm help");
        return 1;
    }
    let job = Job::RhythmList(RhythmList);
    match wire::job(inputs, &job) {
        wire::Ran::Answered { answer, .. } => {
            let Answer::RhythmsListed { catalog } = *answer else {
                line(b"rhythm list: error: the shared loop answered another verb (ERR_CAPABILITY_UNSUPPORTED)");
                return 2;
            };
            let mut out = Vec::new();
            let mut err = Vec::new();
            for r in &catalog.rhythms {
                out.extend_from_slice(&list_line(r));
                for d in &r.defects {
                    err.extend_from_slice(&cat(&[
                        b"rhythm list: warning: ",
                        &r.name,
                        b" (",
                        origin(&r.origin),
                        b"): ",
                        d,
                        b"\n",
                    ]));
                }
            }
            for s in &catalog.skipped {
                err.extend_from_slice(&skip_warning(s));
            }
            out.extend_from_slice(rhythm::SELECT_LINE);
            out.push(b'\n');
            let _ = std::io::stdout().write_all(&out);
            let _ = std::io::stderr().write_all(&err);
            0
        }
        wire::Ran::Refused(r) => wire::refused(&r),
        wire::Ran::Failed { rc, err } => {
            let _ = std::io::stderr().write_all(&err);
            rc
        }
    }
}

/// One listed rhythm's line: its name, the effective copy's origin and what it shadows, its use
/// when with today's `(missing)` fallback, and its activation with today's propose fallback.
fn list_line(r: &RhythmLine) -> Vec<u8> {
    let use_when: &[u8] = if r.use_when.is_empty() {
        b"(missing)"
    } else {
        &r.use_when
    };
    let act: &[u8] = if r.activation == b"auto" {
        b"auto"
    } else {
        b"propose"
    };
    cat(&[
        &r.name,
        b" | ",
        shown(r),
        b" | use when: ",
        use_when,
        b" | activation: ",
        act,
        b"\n",
    ])
}

/// The origin words of a listed rhythm, mirroring the reader's shadow rule: a workspace copy names
/// the lower copies it shadows, an extension copy names the builtin one.
fn shown(r: &RhythmLine) -> &'static [u8] {
    match r.origin {
        RhythmOrigin::Workspace if r.builtin_copy && r.extension_copy => {
            b"workspace, shadows the extension and builtin copies"
        }
        RhythmOrigin::Workspace if r.builtin_copy => b"workspace, shadows the builtin copy",
        RhythmOrigin::Workspace if r.extension_copy => b"workspace, shadows the extension copy",
        RhythmOrigin::Workspace => b"workspace",
        RhythmOrigin::Extension if r.builtin_copy => b"extension, shadows the builtin copy",
        RhythmOrigin::Extension => b"extension",
        RhythmOrigin::Builtin => b"builtin",
    }
}

/// A file the roots hold that never lists: a name the rule refuses though its file holds an
/// `@rhythm` line, or a file holding none.
fn skip_warning(s: &RhythmSkip) -> Vec<u8> {
    if s.holds_rhythm {
        cat(&[
            b"rhythm list: warning: ",
            &s.name,
            b" (",
            origin(&s.origin),
            b"): the file name is not a rhythm name (a letter or digit, then letters, digits, underscore, or dash), so it never lists\n",
        ])
    } else {
        cat(&[
            b"rhythm list: warning: ",
            &s.name,
            b" (",
            origin(&s.origin),
            b"): no @rhythm line\n",
        ])
    }
}

/// A root's own word, as the warnings name it.
fn origin(o: &RhythmOrigin) -> &'static [u8] {
    match o {
        RhythmOrigin::Workspace => b"workspace",
        RhythmOrigin::Extension => b"extension",
        RhythmOrigin::Builtin => b"builtin",
    }
}
