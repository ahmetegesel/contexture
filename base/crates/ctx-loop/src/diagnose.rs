//! The diagnose verb's resolver questions, asked of the workspace's own resolver exactly as
//! today's diagnose asked them: the capability handshake, the health probe, the leftovers probe,
//! and the mode registry. The resolver is the drawer's placed one or the base mirror's, never the
//! storage client's variable, so these questions read the same program today's verb read.

use std::process::{Command, Stdio};

use ctx_core::contract::ResolverAnswer;
use ctx_storage::sys::{path_of, placed, q, searchable};

/// The resolver's path under the drawer, or in the base mirror.
fn resolver(root: &[u8]) -> Option<Vec<u8>> {
    [
        placed(&q(&[root, b"/.contexture/storage/scripts/driver-resolver"])),
        placed(&q(&[
            root,
            b"/base/.contexture/storage/scripts/driver-resolver",
        ])),
    ]
    .into_iter()
    .find(|p| searchable(p))
}

/// One resolver command from the workspace root, its answer as values.
pub fn call(root: &[u8], method: &[u8], args: &[&[u8]]) -> ResolverAnswer {
    let Some(prog) = resolver(root) else {
        return ResolverAnswer {
            code: 2,
            out: Vec::new(),
            err: Vec::new(),
        };
    };
    let mut c = Command::new(path_of(&prog));
    c.arg(path_of(method));
    for a in args {
        c.arg(path_of(a));
    }
    c.current_dir(path_of(root))
        .env("CTX_ROOT", path_of(root))
        .env_remove("CTX_DIR")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    ctx_storage::entry::child(&mut c);
    match c.output() {
        Ok(o) => ResolverAnswer {
            code: o.status.code().unwrap_or(2),
            out: o.stdout,
            err: o.stderr,
        },
        Err(e) => ResolverAnswer {
            code: 2,
            out: Vec::new(),
            err: q(&[b"resolve: error: ", e.to_string().as_bytes(), b"\n"]),
        },
    }
}

/// The driver's mode registry, empty when the call does not answer, as the app read it today.
pub fn modes(root: &[u8]) -> Vec<u8> {
    let r = call(root, b"modes", &[]);
    if r.code == 0 {
        r.out
    } else {
        Vec::new()
    }
}
