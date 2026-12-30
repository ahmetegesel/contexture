//! ctx rhythm show: the effective copy of one rhythm printed from its fields in today's show
//! layout with the generated stamp hint line. The shared loop's rhythm reader resolves the
//! workspace copy above an extension copy above the compiled builtin authoring copy.

use ctx_core::contract::{Function, Refusal, RhythmText};
use ctx_loop::store::Store;
use ctx_record::refusal::{self, Form};

use crate::stream::Output;
use crate::unit_verbs::wire::{line, out};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let [name] = args else {
        line(b"Usage: ctx rhythm show <name>", sink);
        line(b"help: ctx rhythm help", sink);
        return 1;
    };
    let store = Store::open(
        &inputs.opened,
        &inputs.edge,
        ctx_core::rhythm_records::RHYTHM_NS,
    );
    match ctx_loop::rhythm::text(&store, name) {
        Ok(RhythmText::Text(body)) => {
            out(&body, sink);
            0
        }
        Ok(RhythmText::Missing) => super::show_missing(name, sink),
        Ok(RhythmText::Unreadable) => 2,
        Err(f) => {
            let r = Refusal::unreadable(Function::RhythmShow, f.call, f.failed);
            sink.err(&refusal::line(&r, Form::Line));
            refusal::exit_class(&r)
        }
    }
}
