//! The shared command-line wire of the step-five record commands in the unit module: the flag
//! reader over the core's declared flags, the record job built from the command's operands and
//! timestamp, the run through the shared loop in the unit namespace, and the printed answer or
//! refused form. The record drawer is the one whose unit namespace holds a top-level unit record;
//! the old document-shaped drawer keeps the retired verbs' path until the alias family retires it.

use ctx_core::contract::{Answer as CoreAnswer, Ask, HookTell, Notice, Refusal};
use ctx_core::job::{Caller, Job, RecordFlag, RecordJob};
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};
use ctx_storage::flags::{self, Flag, Item, Reader};

use crate::stream::Output;

use super::wire::{self, cat, line};

/// One record command's parsed arguments: its positional operands in order and its declared
/// flags in the order given.
pub struct Parsed {
    pub operands: Vec<Vec<u8>>,
    pub flags: Vec<RecordFlag>,
}

/// Parse a record command's arguments against the long flags it declares. Positional words are
/// operands; declared flags are kept in order for the core's `RecordJob`.
///
/// # Errors
///
/// Returns rc 1 after printing the refused line for an undeclared or malformed option.
pub fn parse(
    args: &[Vec<u8>],
    declared: &[Flag],
    act: &[u8],
    help: &[u8],
    sink: &mut Output,
) -> Result<Parsed, i32> {
    let mut rd = Reader::new(declared, args);
    let mut operands = Vec::new();
    let mut flags = Vec::new();
    while let Some(item) = rd.next_item() {
        match item {
            Ok(Item::Word(w)) => operands.push(w.to_vec()),
            Ok(Item::Flag { name, value, .. }) => flags.push(RecordFlag {
                name: name.to_vec(),
                value: value.map(<[u8]>::to_vec),
            }),
            Ok(Item::Short(raw)) => return Err(unknown(act, help, raw, sink)),
            Err(raw) => return Err(unknown(act, help, raw, sink)),
        }
    }
    Ok(Parsed { operands, flags })
}

/// Refuse an option the act does not declare in the record commands' refused form, rc 1.
fn unknown(act: &[u8], help: &[u8], raw: &[u8], sink: &mut Output) -> i32 {
    let mut out = b"refused: ".to_vec();
    out.extend_from_slice(act);
    out.extend_from_slice(b": unknown option '");
    out.extend_from_slice(raw);
    out.extend_from_slice(b"'; check the flags (ctx unit help ");
    out.extend_from_slice(help);
    out.extend_from_slice(b")\n");
    sink.err(&out);
    1
}

/// Normalize the operands of a unit or scope act: one `unit#<unit>` becomes the bare slug and
/// one full `unit#<unit>/scope/<scope>` address becomes the unit and scope operands the unit's
/// turn set reads. Operands of two or more words, and every word without the `unit#` prefix,
/// pass through unchanged.
fn normalize_operands(mut operands: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    if operands.len() == 1 {
        if let Some(rest) = operands[0].strip_prefix(b"unit#") {
            if let Some(at) = rest.windows(7).position(|w| w == b"/scope/") {
                let unit = rest[..at].to_vec();
                let scope = rest[at + 7..].to_vec();
                if !unit.is_empty() && !scope.is_empty() && !scope.contains(&b'/') {
                    operands = vec![unit, scope];
                }
            } else if !rest.contains(&b'/') && !rest.is_empty() {
                operands[0] = rest.to_vec();
            }
        }
    }
    operands
}

/// Build one record job for a unit, scope, or plan act: the parsed operands normalized to the
/// unit and optional scope pair, the flags, the one clock reading and local day, and the load's
/// lane and JSON switches when the act carries them.
pub fn job(
    inputs: &crate::inputs::Inputs,
    p: Parsed,
    lane: Option<Vec<u8>>,
    json: bool,
) -> RecordJob {
    build_job(inputs, normalize_operands(p.operands), p.flags, lane, json)
}

/// Build one record job for an address read (history, events, check): the single operand is a
/// whole address, query, or unit and container pair, so it passes through verbatim and is never
/// split into unit and scope operands.
pub fn address_job(
    inputs: &crate::inputs::Inputs,
    p: Parsed,
    lane: Option<Vec<u8>>,
    json: bool,
) -> RecordJob {
    build_job(inputs, p.operands, p.flags, lane, json)
}

fn build_job(
    inputs: &crate::inputs::Inputs,
    operands: Vec<Vec<u8>>,
    flags: Vec<RecordFlag>,
    lane: Option<Vec<u8>>,
    json: bool,
) -> RecordJob {
    RecordJob {
        caller: Caller::default(),
        operands,
        flags,
        stdin: Vec::new(),
        now: inputs.now.clone(),
        today: inputs.date.clone(),
        lane,
        json,
    }
}

/// What one record job through the shared loop left, before the runner prints it.
pub enum Run {
    Answered {
        out: Vec<u8>,
        err: Vec<u8>,
        notice: Option<Notice>,
        tells: Vec<HookTell>,
    },
    Refused(Refusal),
    Failed {
        rc: i32,
        err: Vec<u8>,
    },
}

/// Run one record job through the shared loop in the unit namespace with the command line's
/// policy: every address walked through its owner, the hooks told after the answer.
pub fn run(inputs: &crate::inputs::Inputs, job: &Job) -> Run {
    run_seeded(inputs, job, Vec::new())
}

/// Run one record job over asks the app already answered: the seed asks enter the loop's data
/// before the first decision, so an app-read value answers the job without another storage call.
pub fn run_seeded(inputs: &crate::inputs::Inputs, job: &Job, seed: Vec<Ask>) -> Run {
    crate::signals::arm();
    let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
    let bin = inputs.ctx_bin.clone();
    match Loop::new(store, inputs.who, bin, ctx_storage::LOCK_WAIT).run_seeded(job, seed) {
        Outcome::Answered {
            answer,
            landing,
            tells,
        } => match answer {
            CoreAnswer::RecordVerb { out, err, .. } => Run::Answered {
                out,
                err,
                notice: landing.notice,
                tells,
            },
            _ => Run::Failed {
                rc: 2,
                err: cat(&[
                    job.function().name(),
                    b": error: the shared loop answered another verb (ERR_CAPABILITY_UNSUPPORTED)\n",
                ]),
            },
        },
        Outcome::Refused(r) => Run::Refused(r),
        Outcome::LandingRefused { refusal, .. } => Run::Refused(refusal),
        Outcome::TurnFailed(f) => {
            let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
            Run::Failed {
                rc: f.rc,
                err: cat(&[job.function().name(), b": error: ", msg]),
            }
        }
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => Run::Failed {
            rc: 2,
            err: cat(&[
                job.function().name(),
                b": error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)\n",
            ]),
        },
    }
}

/// Print one record job's run: the answer bytes and any held stderr, the plan's hooks after the
/// answer, the storage's deprecated-root warning last; a refusal through the refused form and
/// its exit class; the loop's own failure as it stands.
pub fn finish(run: Run, inputs: &crate::inputs::Inputs, sink: &mut Output) -> i32 {
    finish_with(run, inputs, sink, None, false)
}

/// The joined command's refusal line: `refused, nothing landed: <why>; <next>`, the act's own
/// label dropped, rc 1, nothing landed. A non-record refusal keeps its rendered body under the
/// joined prefix.
fn joined_refusal_line(r: &Refusal) -> Vec<u8> {
    if let ctx_core::contract::RefusalKind::RecordCommand { why, next, .. } = &r.kind {
        let mut out = b"refused, nothing landed: ".to_vec();
        out.extend_from_slice(why);
        if !next.is_empty() {
            out.extend_from_slice(b"; ");
            out.extend_from_slice(next);
        }
        out.push(b'\n');
        return out;
    }
    let rendered = refusal::line(r, Form::Refused);
    let body = rendered.strip_suffix(b"\n").unwrap_or(&rendered);
    let body = body.strip_prefix(b"refused: ").unwrap_or(body);
    let mut out = b"refused, nothing landed: ".to_vec();
    out.extend_from_slice(body);
    out.push(b'\n');
    out
}

/// Print one record job's run with an optional replacement answer body (the alias's today JSON
/// shape) and the joined refusal form when `joined`.
pub fn finish_with(
    run: Run,
    inputs: &crate::inputs::Inputs,
    sink: &mut Output,
    body: Option<Vec<u8>>,
    joined: bool,
) -> i32 {
    match run {
        Run::Answered {
            out,
            err,
            notice,
            tells,
        } => {
            let out = body.unwrap_or(out);
            sink.out(&out);
            if !err.is_empty() {
                sink.err(&err);
            }
            if !tells.is_empty() {
                let d = crate::listing::Drawer {
                    dir: inputs.drawer.clone(),
                    root: inputs.root.clone(),
                };
                let told = crate::hooks::tell_in_process(&d, &tells, sink);
                if let Some(failed) = told.iter().find(|h| !h.told) {
                    let msg = cat(&[
                        b"ERROR: ",
                        failed.point.name(),
                        b" point failed (block hook)",
                    ]);
                    line(&msg, sink);
                    return 1;
                }
            }
            if notice.is_some() {
                sink.err(&wire::warning(notice));
            }
            // A record answer carrying stderr is the check's break answer, rc 1 with the
            // breaks on standard error; every other record answer prints clean with err empty.
            if err.is_empty() {
                0
            } else {
                1
            }
        }
        Run::Refused(r) => {
            if joined {
                sink.err(&joined_refusal_line(&r));
            } else {
                sink.err(&refusal::line(&r, Form::Refused));
            }
            refusal::exit_class(&r)
        }
        Run::Failed { rc, err } => {
            sink.err(&err);
            rc
        }
    }
}

/// Whether the drawer is record-shaped: the unit namespace holds at least one top-level unit
/// record (a key with no slash), as every drawer the new commands write does.
pub fn record_world(inputs: &crate::inputs::Inputs) -> bool {
    let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
    if store
        .record_list(b"_decl/unit/")
        .map(|keys| keys.iter().any(|k| k.starts_with(b"_decl/unit/")))
        .unwrap_or(false)
    {
        return true;
    }
    match store.list(b"") {
        Ok(keys) => keys.iter().any(|k| !k.contains(&b'/')),
        Err(_) => false,
    }
}

/// One unit's raw record bytes, read once for the load page and the board: none when the name
/// cannot be a unit or the namespace holds no record at that key, or the read's refusal.
///
/// # Errors
///
/// Returns the storage read's refusal when the read fails for any reason but absence.
pub fn read_unit_record(
    inputs: &crate::inputs::Inputs,
    unit: &[u8],
) -> Result<Option<Vec<u8>>, ctx_loop::store::Fail> {
    if unit.is_empty() || unit.contains(&b'/') || unit.first() == Some(&b'-') {
        return Ok(None);
    }
    let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
    store.record_get(unit)
}

/// Whether the unit's record exists in the unit namespace.
pub fn unit_record_exists(inputs: &crate::inputs::Inputs, unit: &[u8]) -> bool {
    if unit.is_empty() || unit.contains(&b'/') || unit.first() == Some(&b'-') {
        return false;
    }
    let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
    matches!(store.record_get(unit), Ok(Some(_)))
}

/// Whether the drawer holds the unit's old document-shaped state artifact.
pub fn old_state_exists(inputs: &crate::inputs::Inputs, unit: &[u8]) -> bool {
    if unit.is_empty() || unit.contains(&b'/') || unit.first() == Some(&b'-') {
        return false;
    }
    let key = cat(&[unit, b"/state"]);
    let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
    matches!(store.record_get(&key), Ok(Some(_)))
}

/// Whether an act on this unit takes the record path: the unit's own record exists, or it has
/// neither a record nor an old state document and the drawer already holds another unit's record
/// (a missing unit in a record-shaped drawer refuses in the new words). A unit that has not been
/// begun anywhere keeps the retired path in an old document-shaped drawer until the alias family
/// retires it.
pub fn unit_takes_records(inputs: &crate::inputs::Inputs, unit: &[u8]) -> bool {
    unit_record_exists(inputs, unit) || (!old_state_exists(inputs, unit) && record_world(inputs))
}

/// The first positional word of an argument list: the token before any declared flag form,
/// skipping the separate value a value-taking long option carries (`--outcome Done`).
pub fn first_word(args: &[Vec<u8>]) -> Option<&[u8]> {
    const WORD_FLAGS: &[&[u8]] = &[b"--json"];
    let mut i = 0;
    while i < args.len() {
        let item = &args[i];
        if item == b"--" {
            return args.get(i + 1).map(Vec::as_slice);
        }
        if item.first() == Some(&b'-') {
            if item.starts_with(b"--")
                && !item.contains(&b'=')
                && !WORD_FLAGS.contains(&item.as_slice())
            {
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        return Some(item.as_slice());
    }
    None
}

/// The long flag a value-taking option declares.
pub const fn value(name: &'static [u8]) -> Flag {
    flags::value(name)
}

/// The long flag a word option declares.
pub const fn word(name: &'static [u8]) -> Flag {
    flags::word(name)
}

#[cfg(test)]
mod tests {
    use super::{first_word, normalize_operands};

    fn v(items: &[&[u8]]) -> Vec<Vec<u8>> {
        items.iter().map(|s| s.to_vec()).collect()
    }

    #[test]
    fn a_single_scope_address_splits_into_unit_and_scope_operands() {
        assert_eq!(
            normalize_operands(v(&[b"unit#signup-city/scope/find-the-drop"])),
            v(&[b"signup-city", b"find-the-drop"])
        );
        assert_eq!(
            normalize_operands(v(&[b"unit#signup-city"])),
            v(&[b"signup-city"])
        );
    }

    #[test]
    fn unit_only_and_multi_operand_forms_pass_through() {
        assert_eq!(
            normalize_operands(v(&[b"signup-city"])),
            v(&[b"signup-city"])
        );
        assert_eq!(
            normalize_operands(v(&[b"signup-city", b"find-the-drop"])),
            v(&[b"signup-city", b"find-the-drop"])
        );
        assert_eq!(
            normalize_operands(v(&[b"unit#signup-city/scope/a/b"])),
            v(&[b"unit#signup-city/scope/a/b"])
        );
        assert_eq!(
            normalize_operands(v(&[b"signup-city/note/n1"])),
            v(&[b"signup-city/note/n1"])
        );
    }

    #[test]
    fn first_word_skips_values_of_value_taking_flags() {
        assert_eq!(
            first_word(&v(&[b"--outcome", b"Done", b"signup-city"])),
            Some(&b"signup-city"[..])
        );
        assert_eq!(
            first_word(&v(&[b"--changed", b"why", b"signup-city"])),
            Some(&b"signup-city"[..])
        );
        assert_eq!(
            first_word(&v(&[b"--wrong=why", b"signup-city"])),
            Some(&b"signup-city"[..])
        );
        assert_eq!(
            first_word(&v(&[b"--json", b"signup-city"])),
            Some(&b"signup-city"[..])
        );
        assert_eq!(
            first_word(&v(&[
                b"--outcome",
                b"Done",
                b"--rhythm",
                b"work 1 EXECUTE",
                b"u"
            ])),
            Some(&b"u"[..])
        );
        assert_eq!(first_word(&v(&[b"signup-city"])), Some(&b"signup-city"[..]));
    }
}
