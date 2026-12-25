//! ctx rhythm current: one line read from the unit record's `rhythm_stamp` field and the rhythm
//! copy in effect, printed in the pinned stamped, last-step, no-stamp, or no-copy form. The
//! unit record lives at key `<unit>` in the unit namespace; the effective copy comes from the
//! rhythm records and the compiled builtin.

use ctx_core::rhythm_records::current_line;
use ctx_core::store_text::{parse as parse_record, Shape};
use ctx_core::unit_records::parse_stamp;
use ctx_loop::store::Store;

use crate::stream::Output;
use crate::unit_verbs::wire::{self, cat, line, out};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let [unit] = args else {
        line(b"Usage: ctx rhythm current <unit>", sink);
        line(b"help: ctx rhythm help", sink);
        return 1;
    };
    if !wire::slug_ok(unit) {
        line(
            &cat(&[
                b"rhythm current: error: malformed unit '",
                unit,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        );
        return 1;
    }
    let store = Store::open(&inputs.root, b"unit");
    let raw = match store.record_get(unit) {
        Ok(Some(v)) => v,
        Ok(None) => return super::current_missing(unit, sink),
        Err(f) => {
            sink.err(&f.stderr);
            return f.rc;
        }
    };
    let notice = store.notice.borrow().clone();
    let stamp = parse_record(&raw).ok().and_then(|rec| {
        rec.field(b"rhythm_stamp")
            .filter(|f| f.shape == Shape::Block)
            .and_then(|f| parse_stamp(&f.body).ok())
    });
    let rec = stamp
        .as_ref()
        .and_then(|s| ctx_loop::rhythm::effective(&inputs.root, &s.name));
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
