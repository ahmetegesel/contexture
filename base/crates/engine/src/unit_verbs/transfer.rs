//! ctx unit transfer: the open tasks, findings, and journal entries one unit moves to another.
//! The app parses today's arguments and makes today's refusals, the pure core decides the move
//! and its two units' turns, the shared loop fetches, takes the turn, lands, and gives it back,
//! and this file renders today's transfer view and warning.

use crate::stream::Output;
use crate::views::Inputs as ViewInputs;
use ctx_core::contract::Notice;
use ctx_core::job::{Caller, Job, SelectorList, Transfer};
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};
use ctx_storage::flags;

use super::wire::{self, cat, line, out, unknown};
use super::write_wire;

const USAGE: &[u8] = b"ctx unit transfer <source> <target> [--task=<slug>]... [--finding=<NAME>]... [--entry=<slug>]... [--group=<token>]... [--dry-run]";

/// The record-world refusal: write in the right unit first, then let go, withdraw, or drop the
/// thing in the wrong unit; two commands that parse, never a joined form.
pub(crate) const RETIRED_REFUSAL: &[u8] = b"refused: transfer is retired; write it in the right unit first (ctx unit note add, ctx unit scope begin, ctx unit wait on, ctx unit finding settle), then let go, withdraw, or drop the thing in the wrong unit (ctx unit note let-go, ctx unit wait let-go, ctx unit finding withdraw, ctx unit scope drop); two writes, each its own command";

fn bad(msg: &[u8], sink: &mut Output) -> i32 {
    line(
        &cat(&[b"transfer: error: ", msg, b" (ERR_INVALID_ARGUMENT)"]),
        sink,
    );
    1
}

/// xf_add: a checked selector value appended to its list once, in the order it was given.
fn add(list: &mut Vec<Vec<u8>>, v: &[u8]) {
    if !list.iter().any(|x| x == v) {
        list.push(v.to_vec());
    }
}

fn name_ok(v: &[u8]) -> bool {
    !v.is_empty()
        && (v[0].is_ascii_alphanumeric() || v[0] == b'_')
        && v.iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if super::records_wire::record_world(inputs) {
        line(RETIRED_REFUSAL, sink);
        return 1;
    }
    let root = &inputs.root[..];
    type Selectors = (Vec<Vec<u8>>, Vec<Vec<u8>>, Vec<Vec<u8>>, Vec<Vec<u8>>);
    let (mut src, mut tgt) = (Vec::new(), Vec::new());
    let (mut tasks, mut findings, mut entries, mut groups): Selectors =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut dry = false;
    let mut npos = 0;
    const FLAGS: &[flags::Flag] = &[
        flags::value(b"task"),
        flags::value(b"entry"),
        flags::value(b"group"),
        flags::value(b"finding"),
        flags::word(b"dry-run"),
    ];
    let mut rd = flags::Reader::new(FLAGS, args);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"task",
                value: Some(v),
                ..
            }) => {
                if !wire::slug_ok(v) {
                    return bad(&cat(&[b"malformed task slug '", v, b"'"]), sink);
                }
                add(&mut tasks, v);
            }
            Ok(flags::Item::Flag {
                name: b"entry",
                value: Some(v),
                ..
            }) => {
                if !wire::slug_ok(v) {
                    return bad(&cat(&[b"malformed entry slug '", v, b"'"]), sink);
                }
                add(&mut entries, v);
            }
            Ok(flags::Item::Flag {
                name: b"group",
                value: Some(v),
                ..
            }) => {
                if !wire::slug_ok(v) {
                    return bad(&cat(&[b"malformed group '", v, b"'"]), sink);
                }
                add(&mut groups, v);
            }
            Ok(flags::Item::Flag {
                name: b"finding",
                value: Some(v),
                ..
            }) => {
                if !name_ok(v) {
                    return bad(&cat(&[b"malformed finding NAME '", v, b"'"]), sink);
                }
                add(&mut findings, v);
            }
            Ok(flags::Item::Flag {
                name: b"dry-run",
                value: None,
                ..
            }) => dry = true,
            Ok(flags::Item::Word(w)) => {
                npos += 1;
                match npos {
                    1 => src = w.to_vec(),
                    2 => tgt = w.to_vec(),
                    _ => return unknown(b"transfer", w, sink),
                }
            }
            Ok(flags::Item::Short(s)) => return unknown(b"transfer", s, sink),
            Err(raw) => return unknown(b"transfer", raw, sink),
            Ok(flags::Item::Flag { .. }) => {}
        }
    }
    if npos < 2 {
        return wire::usage(
            &[&cat(&[b"Usage: ", USAGE]), b"help: ctx unit help transfer"],
            sink,
        );
    }
    if wire::unit_ok(b"transfer", &src, sink) != 0 {
        return 1;
    }
    if wire::unit_ok(b"transfer", &tgt, sink) != 0 {
        return 1;
    }
    if src == tgt {
        return bad(
            &cat(&[b"the source and the target are the same unit '", &src, b"'"]),
            sink,
        );
    }
    if tasks.is_empty() && findings.is_empty() && entries.is_empty() && groups.is_empty() {
        return bad(
            &cat(&[
                b"no selector: name at least one --task, --finding, --entry, or --group; usage: ",
                USAGE,
            ]),
            sink,
        );
    }
    if let Some(rc) = write_wire::scratch(root, sink) {
        return rc;
    }
    let job = Job::Transfer(Transfer {
        caller: Caller::default(),
        source: src,
        target: tgt,
        dry,
        tasks: SelectorList::Handed(tasks),
        findings: SelectorList::Handed(findings),
        entries: SelectorList::Handed(entries),
        groups: SelectorList::Handed(groups),
        date: Some(inputs.date.clone()),
        epoch: Some(inputs.epoch.clone()),
        extra: Vec::new(),
    });
    crate::signals::arm();
    let store = Store::open(&inputs.root, b"unit");
    let bin = ctx_storage::drawer::engine_bin(&inputs.drawer);
    match Loop::new(store, inputs.who, bin, ctx_storage::LOCK_WAIT).run(&job) {
        Outcome::Answered {
            answer, landing, ..
        } => {
            let inp = ViewInputs {
                view: b"transfer".to_vec(),
                ..ViewInputs::default()
            };
            match wire::view(&answer.wire(), &inp, sink) {
                Ok(r) => {
                    if r.rc != 0 {
                        sink.err(&r.err);
                        return r.rc;
                    }
                    out(&r.out, sink);
                    if landing.notice == Some(Notice::DeprecatedRoot) {
                        sink.err(wire::DEPRECATED_WARNING);
                    }
                    0
                }
                Err(rc) => rc,
            }
        }
        Outcome::Refused(r) => {
            sink.err(&refusal::line(&r, Form::Line));
            refusal::exit_class(&r)
        }
        Outcome::LandingRefused { refusal: r, .. } => {
            sink.err(&refusal::line(&r, Form::Line));
            refusal::exit_class(&r)
        }
        Outcome::TurnFailed(f) => {
            let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
            sink.err(&cat(&[job.function().name(), b": error: ", msg]));
            f.rc
        }
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => {
            line(
                &cat(&[
                    job.function().name(),
                    b": error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)",
                ]),
                sink);
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RETIRED_REFUSAL;

    fn position(haystack: &[u8], needle: &[u8]) -> usize {
        haystack
            .windows(needle.len())
            .position(|w| w == needle)
            .unwrap_or_else(|| panic!("missing {:?}", String::from_utf8_lossy(needle)))
    }

    #[test]
    fn retired_refusal_names_the_write_first_then_the_let_go_as_two_writes_and_teaches_no_join() {
        assert_eq!(
            String::from_utf8_lossy(RETIRED_REFUSAL),
            "refused: transfer is retired; write it in the right unit first (ctx unit note add, ctx unit scope begin, ctx unit wait on, ctx unit finding settle), then let go, withdraw, or drop the thing in the wrong unit (ctx unit note let-go, ctx unit wait let-go, ctx unit finding withdraw, ctx unit scope drop); two writes, each its own command"
        );
        assert!(!RETIRED_REFUSAL.contains(&b'+'));
        let text: &[u8] = RETIRED_REFUSAL;
        position(text, b"two writes");
        let write_first = position(text, b"write it in the right unit first");
        let let_go_after = position(
            text,
            b"then let go, withdraw, or drop the thing in the wrong unit",
        );
        assert!(
            write_first < let_go_after,
            "the write stands before the let go"
        );
        let wait_on = position(text, b"ctx unit wait on");
        assert!(
            wait_on > write_first && wait_on < let_go_after,
            "the wait on stands in the right-unit list"
        );
        for needle in [
            &b"ctx unit note add"[..],
            &b"ctx unit scope begin"[..],
            &b"ctx unit wait on"[..],
            &b"ctx unit finding settle"[..],
            &b"ctx unit note let-go"[..],
            &b"ctx unit wait let-go"[..],
            &b"ctx unit finding withdraw"[..],
            &b"ctx unit scope drop"[..],
        ] {
            let at = position(text, needle);
            if needle.starts_with(b"ctx unit note let-go")
                || needle.starts_with(b"ctx unit wait let-go")
                || needle.starts_with(b"ctx unit finding withdraw")
                || needle.starts_with(b"ctx unit scope drop")
            {
                assert!(
                    at > write_first,
                    "{:?} follows the write",
                    String::from_utf8_lossy(needle)
                );
            }
        }
    }
}
