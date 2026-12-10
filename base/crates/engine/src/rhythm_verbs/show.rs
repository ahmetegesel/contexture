//! ctx rhythm show: the effective copy of one rhythm byte for byte, then the stamp line that
//! advances it.

use crate::rhythm;
use crate::unit_verbs::wire::{self, line};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let [name] = args else {
        line(b"Usage: ctx rhythm show <name>");
        line(b"help: ctx rhythm help");
        return 1;
    };
    if !rhythm::name_ok(name) {
        line(&wire::cat(&[
            b"rhythm show: error: malformed rhythm name '",
            name,
            b"' (ERR_INVALID_ARGUMENT)",
        ]));
        return 1;
    }
    let Some((source, _, _)) = rhythm::locate(root, name) else {
        line(&wire::cat(&[
            b"rhythm show: error: no such rhythm: ",
            name,
            b" (ctx rhythm list names them) (ERR_ENTITY_NOT_FOUND)",
        ]));
        return 1;
    };
    let Some(body) = rhythm::read(&source) else {
        return 2;
    };
    let mut out = body;
    if out.last() != Some(&b'\n') {
        out.push(b'\n');
    }
    out.extend_from_slice(&wire::cat(&[
        b"stamp: ctx unit record <unit> --rhythm=\"",
        name,
        b" <N> <GATE>\" on each entry that advances this rhythm\n",
    ]));
    wire::out(&out);
    0
}
