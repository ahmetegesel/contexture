//! The wire the unit module's verbs share: one job run through the pure core and the shared loop,
//! its stderr held until the answer is out (the shell's relay), the record's text views rendered
//! over the answer, and the refusal lines the verbs print. This module holds the one place that
//! turns the loop's outcome into the app's facts, and the one renderer's line for a refusal.

use ctx_core::contract::{Answer as CoreAnswer, Notice, Refusal};
use ctx_core::job::Job;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};
use ctx_record::store::{Fail, Store};

use crate::stream::Output;
use crate::views::{self, Inputs};

/// One answered record function: its stderr is the warning the verb relays after its answer.
pub struct Answer {
    pub rc: i32,
    pub out: Vec<u8>,
    pub err: Vec<u8>,
}

pub(crate) const DEPRECATED_WARNING: &[u8] = b"WARNING: the record was read from its deprecated root; each unit moves at its next write, and ctx migrate moves the rest when the human chooses\n";

/// What one job through the shared loop left, before the app's text: the core's answer and the
/// storage's notice after a success, the core's refusal, or the loop's own failure.
pub enum Ran {
    Answered {
        answer: Box<CoreAnswer>,
        notice: Option<Notice>,
    },
    Refused(Refusal),
    Failed {
        rc: i32,
        err: Vec<u8>,
    },
}

/// One job through the pure core and the shared loop, under the command line's policy: every
/// address walked through its owner and the hooks told. The signal cleanup is armed for the run,
/// as the record engine's Work armed it for the old path, unless the caller owns the signals and
/// arms its own; the turn's failure takes the job's function name, as today's line did.
pub fn job(inputs: &crate::inputs::Inputs, job: &Job) -> Ran {
    job_with(inputs, job, true)
}

/// [`job`] with the caller choosing whether the shared signal cleanup is armed.
pub fn job_with(inputs: &crate::inputs::Inputs, job: &Job, arm_signals: bool) -> Ran {
    if arm_signals {
        crate::signals::arm();
    }
    let store = Store::open(&inputs.root, b"unit");
    let bin = ctx_storage::drawer::engine_bin(&inputs.drawer);
    match Loop::new(store, inputs.who, bin, ctx_storage::LOCK_WAIT).run(job) {
        Outcome::Answered {
            answer, landing, ..
        } => Ran::Answered {
            answer: Box::new(answer),
            notice: landing.notice,
        },
        Outcome::Refused(r) => Ran::Refused(r),
        Outcome::LandingRefused { refusal, .. } => Ran::Refused(refusal),
        Outcome::TurnFailed(f) => {
            let label = job.function().name().to_vec();
            let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
            Ran::Failed {
                rc: f.rc,
                err: cat(&[&label, b": error: ", msg]),
            }
        }
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => Ran::Failed {
            rc: 2,
            err: cat(&[
                job.function().name(),
                b": error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)\n",
            ]),
        },
    }
}

/// A refused run through the one renderer's command line line and exit class.
pub fn refused(r: &Refusal, sink: &mut Output) -> i32 {
    sink.err(&refusal::line(r, Form::Line));
    refusal::exit_class(r)
}

/// The board's and the audit's own line for a unit the record lacks or a unit whose journal is
/// absent, today's `ERROR: missing journal: unit <unit>`, rc 1; `None` for every other kind,
/// which the one renderer prints.
pub fn missing_journal(r: &Refusal, sink: &mut Output) -> Option<i32> {
    let unit = match &r.kind {
        ctx_core::contract::RefusalKind::UnitNotFound { unit }
        | ctx_core::contract::RefusalKind::JournalMissing { unit } => unit,
        _ => return None,
    };
    line(&cat(&[b"ERROR: missing journal: unit ", unit]), sink);
    Some(1)
}

/// The storage's deprecated root warning a success relays, as today's held stderr printed it.
pub fn warning(notice: Option<Notice>) -> Vec<u8> {
    match notice {
        Some(Notice::DeprecatedRoot) => DEPRECATED_WARNING.to_vec(),
        None => Vec::new(),
    }
}

/// Bytes on stdout; a broken pipe ends the run by SIGPIPE unless the caller ignored or blocked it.
pub fn out(b: &[u8], sink: &mut Output) {
    sink.out(b);
}

/// Byte strings joined without a separator.
pub fn cat(parts: &[&[u8]]) -> Vec<u8> {
    let mut v = Vec::new();
    for p in parts {
        v.extend_from_slice(p);
    }
    v
}

/// One stderr line.
pub fn line(b: &[u8], sink: &mut Output) {
    sink.err(&cat(&[b, b"\n"]));
}

/// A refused run: its lines on stderr, rc 1.
pub fn usage(lines: &[&[u8]], sink: &mut Output) -> i32 {
    for l in lines {
        line(l, sink);
    }
    1
}

/// The shared unknown-flag refusal (vb_unknown).
pub fn unknown(label: &[u8], arg: &[u8], sink: &mut Output) -> i32 {
    if arg.first() == Some(&b'-') {
        line(
            &cat(&[
                label,
                b": error: unknown option '",
                arg,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        );
    } else {
        line(
            &cat(&[
                label,
                b": error: unexpected argument '",
                arg,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        );
    }
    1
}

/// vb_slug_ok: a letter or digit, then letters, digits, underscore, and dash, the core's one
/// address rule.
pub fn slug_ok(v: &[u8]) -> bool {
    ctx_core::contract::ident_valid(v)
}

/// vb_unit: the unit's slug shape refused with the caller's label.
pub fn unit_ok(label: &[u8], u: &[u8], sink: &mut Output) -> i32 {
    if slug_ok(u) {
        return 0;
    }
    line(
        &cat(&[
            label,
            b": error: malformed unit '",
            u,
            b"' (ERR_INVALID_ARGUMENT)",
        ]),
        sink,
    );
    1
}

/// The storage library's UTF-8 check (RFC 3629): no overlong form, no surrogate, nothing past
/// U+10FFFF.
pub fn utf8_ok(s: &[u8]) -> bool {
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        let n = match c {
            0x00..=0x7f => 1,
            0xc2..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf4 => 4,
            _ => return false,
        };
        if i + n > s.len() {
            return false;
        }
        let cp = match n {
            1 => c as u32,
            2 => ((c as u32 & 0x1f) << 6) | (s[i + 1] as u32 & 0x3f),
            3 => {
                ((c as u32 & 0x0f) << 12)
                    | ((s[i + 1] as u32 & 0x3f) << 6)
                    | (s[i + 2] as u32 & 0x3f)
            }
            _ => {
                ((c as u32 & 0x07) << 18)
                    | ((s[i + 1] as u32 & 0x3f) << 12)
                    | ((s[i + 2] as u32 & 0x3f) << 6)
                    | (s[i + 3] as u32 & 0x3f)
            }
        };
        if n > 1 && (!(0x80..=0x10ffff).contains(&cp) || (0xd800..=0xdfff).contains(&cp)) {
            return false;
        }
        for k in 1..n {
            if s[i + k] & 0xc0 != 0x80 {
                return false;
            }
        }
        i += n;
    }
    true
}

/// The record's error marker in a refusal's stderr.
pub fn err_has(a: &Answer, text: &[u8]) -> bool {
    a.err.windows(text.len()).any(|w| w == text)
}

/// vb_through: a refused call's stderr passes out and the verb exits with its rc.
pub fn through(a: &Answer, sink: &mut Output) -> i32 {
    sink.err(&a.err);
    a.rc
}

/// vb_ok: the call's answer is out; its held warning follows, and a refusal passes through.
pub fn ok(a: &Answer, body: &[u8], sink: &mut Output) -> i32 {
    if a.rc != 0 {
        return through(a, sink);
    }
    out(body, sink);
    sink.err(&a.err);
    0
}

/// The rendered view over an answer, its refusal already written when the view refuses.
///
/// # Errors
///
/// The refusal's exit code, its line already written: the answer is not valid JSON, or the view
/// refuses the flattened answer.
pub fn view(answer: &[u8], inp: &Inputs, sink: &mut Output) -> Result<views::Rendered, i32> {
    let flat = match ctx_storage::json::flatten(answer) {
        Ok(v) => v,
        Err(e) => {
            sink.err(&cat(&[b"json.awk: error: ", &e, b"\n"]));
            return Err(2);
        }
    };
    match views::render(&flat, inp) {
        Ok(r) => Ok(r),
        Err(f) => {
            sink.err(&f.stderr);
            Err(f.rc)
        }
    }
}

/// A JSON string body: the quote and the backslash escaped, every control character a \u
/// escape, the get JSON's mode (0x0d as `\u000d`, unlike the search row's `\r`).
pub fn jesc(v: &[u8]) -> Vec<u8> {
    ctx_storage::text::jesc_body(v, ctx_storage::text::GET_JSON)
}

/// The search row encoder: the shell's search-rows.awk jesc, which escapes a carriage return
/// as \r and leaves a DEL byte raw, the record.awk mode beside the get JSON's one jesc.
pub fn jesc_rows(v: &[u8]) -> Vec<u8> {
    ctx_storage::text::jesc_body(v, ctx_storage::text::RECORD_AWK)
}

/// The first stderr line's message, the `<function>: error: ` prefix stripped, for a verb's
/// own refusal over the record's.
pub fn message(f: &Fail) -> Vec<u8> {
    let first = f.stderr.split(|&c| c == b'\n').next().unwrap_or_default();
    match first.windows(9).position(|w| w == b": error: ") {
        Some(p) => first[p + 9..].to_vec(),
        None => first.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::{jesc, jesc_rows, slug_ok};

    #[test]
    fn the_shared_rules_read_the_shells() {
        assert!(slug_ok(b"a-b_c9") && !slug_ok(b"-a") && !slug_ok(b"a b") && !slug_ok(b""));
        assert_eq!(jesc(b"a\"b\\c\n"), b"a\\\"b\\\\c\\n".to_vec());
        assert_eq!(jesc(b"a\x7fb"), b"a\x7fb".to_vec());
        assert_eq!(jesc_rows(b"a\rb\x7fc"), b"a\\rb\x7fc".to_vec());
    }
}
