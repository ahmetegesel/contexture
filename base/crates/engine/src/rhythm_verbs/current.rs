//! ctx rhythm current: one line read from the unit record's `rhythm_stamp` field and the rhythm
//! copy in effect, printed in the pinned in-force, completed, stale, or no-stamp form. The
//! unit record lives at key `<unit>` in the unit namespace; the effective copy comes from the
//! rhythm records and the compiled builtin.

use ctx_core::contract::{Function, ReadCall, ReadFailed, Refusal};
use ctx_core::rhythm_records::current_line;
use ctx_core::store_text::{parse as parse_record, Shape};
use ctx_core::unit_records::parse_stamp;
use ctx_loop::store::Store;
use ctx_record::refusal::{self, Form};

use crate::stream::Output;
use crate::unit_verbs::wire::{self, line, out};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let [unit] = args else {
        line(b"Usage: ctx rhythm current <unit>", sink);
        line(b"help: ctx rhythm help", sink);
        return 1;
    };
    if !wire::slug_ok(unit) {
        return super::current_missing(unit, sink);
    }
    let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
    let raw = match store.record_get(unit) {
        Ok(Some(v)) => v,
        Ok(None) => return super::current_missing(unit, sink),
        Err(f) => {
            let r = Refusal::unreadable(
                Function::RhythmCurrent,
                ReadCall::Get,
                ReadFailed {
                    code: f.rc,
                    line: f.stderr,
                },
            );
            sink.err(&refusal::line(&r, Form::Line));
            return refusal::exit_class(&r);
        }
    };
    let notice = store.notice.borrow().clone();
    let stamp = parse_record(&raw).ok().and_then(|rec| {
        rec.field(b"rhythm_stamp")
            .filter(|f| f.shape == Shape::Block)
            .and_then(|f| parse_stamp(&f.body).ok())
    });
    let rhythm_store = Store::open(
        &inputs.opened,
        &inputs.edge,
        ctx_core::rhythm_records::RHYTHM_NS,
    );
    let rec = match stamp.as_ref() {
        Some(s) => match ctx_loop::rhythm::effective(&rhythm_store, &s.name) {
            Ok(r) => r,
            Err(f) => {
                let r = Refusal::unreadable(Function::RhythmCurrent, f.call, f.failed);
                sink.err(&refusal::line(&r, Form::Line));
                return refusal::exit_class(&r);
            }
        },
        None => None,
    };
    let mut answer = current_line(unit, stamp.as_ref(), rec.as_ref());
    answer.push(b'\n');
    out(&answer, sink);
    if !notice.is_empty() {
        if notice
            .windows(b"was read from its deprecated fallback root".len())
            .any(|w| w == b"was read from its deprecated fallback root")
        {
            sink.err(wire::DEPRECATED_WARNING);
        } else {
            sink.err(&notice);
        }
    }
    0
}
