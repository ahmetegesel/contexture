//! ctx rhythm list: one line per effective rhythm with its trigger and activation, the
//! warnings of the files that never list, and the select line.

use std::io::Write;

use crate::rhythm;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    if !args.is_empty() {
        crate::unit_verbs::wire::line(b"Usage: ctx rhythm list");
        crate::unit_verbs::wire::line(b"help: ctx rhythm help");
        return 1;
    }
    let (names, skipped) = rhythm::all(root);
    let mut out = Vec::new();
    let mut err = Vec::new();
    for name in &names {
        let Some((source, origin, shadows)) = rhythm::locate(root, name) else {
            continue;
        };
        let Some(text) = rhythm::read(&source) else {
            continue;
        };
        let p = rhythm::parse(&text, name);
        let shown: &[u8] = match origin {
            rhythm::Origin::Workspace if shadows && rhythm::builtin_present(name) => {
                if rhythm::extension_present(root, name) {
                    b"workspace, shadows the extension and builtin copies"
                } else {
                    b"workspace, shadows the builtin copy"
                }
            }
            rhythm::Origin::Workspace if shadows => b"workspace, shadows the extension copy",
            rhythm::Origin::Extension if shadows => b"extension, shadows the builtin copy",
            other => other.name(),
        };
        let use_when: &[u8] = if p.use_when.is_empty() {
            b"(missing)"
        } else {
            &p.use_when
        };
        let act: &[u8] = if p.activation == b"auto" {
            b"auto"
        } else {
            b"propose"
        };
        out.extend_from_slice(&crate::unit_verbs::wire::cat(&[
            name,
            b" | ",
            shown,
            b" | use when: ",
            use_when,
            b" | activation: ",
            act,
            b"\n",
        ]));
        for d in &p.defects {
            err.extend_from_slice(&crate::unit_verbs::wire::cat(&[
                b"rhythm list: warning: ",
                name,
                b" (",
                origin.name(),
                b"): ",
                d,
                b"\n",
            ]));
        }
    }
    for (kind, name, origin) in skipped {
        if kind == b"badname" {
            err.extend_from_slice(&crate::unit_verbs::wire::cat(&[
                b"rhythm list: warning: ",
                &name,
                b" (",
                origin.name(),
                b"): the file name is not a rhythm name (a letter or digit, then letters, digits, underscore, or dash), so it never lists\n",
            ]));
        } else {
            err.extend_from_slice(&crate::unit_verbs::wire::cat(&[
                b"rhythm list: warning: ",
                &name,
                b" (",
                origin.name(),
                b"): no @rhythm line\n",
            ]));
        }
    }
    out.extend_from_slice(rhythm::SELECT_LINE);
    out.push(b'\n');
    let _ = std::io::stdout().write_all(&out);
    let _ = std::io::stderr().write_all(&err);
    0
}
