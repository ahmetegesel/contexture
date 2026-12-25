//! ctx rhythm show: the effective copy of one rhythm printed from its fields in today's show
//! layout with the generated stamp hint line. The shared loop's rhythm reader resolves the
//! workspace copy above an extension copy above the compiled builtin authoring copy.

use ctx_core::contract::RhythmText;

use crate::stream::Output;
use crate::unit_verbs::wire::{cat, line, out};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let [name] = args else {
        line(b"Usage: ctx rhythm show <name>", sink);
        line(b"help: ctx rhythm help", sink);
        return 1;
    };
    if !ctx_loop::rhythm::name_ok(name) {
        line(
            &cat(&[
                b"rhythm show: error: malformed rhythm name '",
                name,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        );
        return 1;
    }
    match ctx_loop::rhythm::text(&inputs.root, name) {
        RhythmText::Text(body) => {
            out(&body, sink);
            0
        }
        RhythmText::Missing => super::show_missing(name, sink),
        RhythmText::Unreadable => 2,
    }
}
