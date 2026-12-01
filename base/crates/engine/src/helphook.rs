//! The computed help's bounded child, the part of ctx <module> help <verb> run once a verb's
//! header declares '# help-from: code': the verb file run once in help mode as a bounded child
//! of a process group of its own (CTX_HELP=1 with the module, verb, and sub names, no argument,
//! stdin from the null device, the workspace root, the dispatch exports, its own scratch root),
//! bounded at 5 s of wall clock; exit 0 appends one empty line and its stdout to the stream the
//! table went to, any other end keeps the header table alone with one stderr line; its stderr
//! is discarded and its folders removed. A hangup, interrupt, or termination stops it with its
//! group and removes its folders before the engine exits 129, 130, or 143.

use std::io::Write;
use std::process::Stdio;
use std::time::Duration;

use ctx_storage::sys::{mkdir_p, path_of, q, remove_scratch};

use crate::children::{bounded, End};
use crate::listing::Drawer;

fn warn(m: &[u8], v: &[u8], what: &[u8]) {
    let _ = std::io::stderr().write_all(&q(&[b"ctx: ", m, b" ", v, b": ", what, b"; the header table stands\n"]));
}

pub fn run(d: &Drawer, m: &[u8], md: &[u8], v: &[u8], sub: &[u8], to_err: bool) {
    let pid = std::process::id().to_string();
    let io = q(&[&d.tmp(), b"/verb.", pid.as_bytes(), b".help.io"]);
    let scratch = q(&[&d.tmp(), b"/verb.", pid.as_bytes(), b".help"]);
    remove_scratch(&io);
    remove_scratch(&scratch);
    if !mkdir_p(&io) || !mkdir_p(&scratch) {
        warn(m, v, b"the help hook has no scratch root");
        return;
    }
    crate::children::hold(&io);
    crate::children::hold(&scratch);
    crate::children::arm();
    let (o, e) = (q(&[&io, b"/out"]), q(&[&io, b"/err"]));
    let file = q(&[md, b"/scripts/", v]);
    let mut c = match ctx_storage::sys::program(&file) {
        Ok(c) => c,
        Err(name) => {
            warn(m, v, &ctx_storage::sys::missing_interpreter(&file, &name));
            remove_scratch(&io);
            remove_scratch(&scratch);
            crate::children::release(&io);
            crate::children::release(&scratch);
            return;
        }
    };
    let end = match (std::fs::File::create(path_of(&o)), std::fs::File::create(path_of(&e))) {
        (Ok(of), Ok(ef)) => {
            c.current_dir(path_of(&d.root))
                .env("PWD", path_of(&d.root))
                .env("CTX_ROOT", path_of(&d.root))
                .env("CTX_MODULE_DIR", path_of(md))
                .env("CTX_MODULE", path_of(m))
                .env("CTX_BIN", path_of(&d.ctx_bin()))
                .env("CTX_SCRATCH_ROOT", path_of(&scratch))
                .env("LC_ALL", "C")
                .env("CTX_HELP", "1")
                .env("CTX_HELP_MODULE", path_of(m))
                .env("CTX_HELP_VERB", path_of(v))
                .env("CTX_HELP_SUB", path_of(sub))
                .stdin(Stdio::null())
                .stdout(Stdio::from(of))
                .stderr(Stdio::from(ef));
            match bounded(&mut c, &io, Some(Duration::from_secs(5))) {
                Ok(end) => Some(end),
                Err(x) => Some(End::Rc(if x.kind() == std::io::ErrorKind::NotFound { 127 } else { 126 })),
            }
        }
        _ => None,
    };
    match end {
        Some(End::Rc(0)) => {
            let b = std::fs::read(path_of(&o)).unwrap_or_default();
            if !b.is_empty() {
                crate::help::put(if to_err { crate::help::To::Err } else { crate::help::To::Out }, &q(&[b"\n", &b]));
            }
        }
        Some(End::Over) => warn(m, v, b"the help hook passed its 5 s bound"),
        Some(End::Rc(rc)) => warn(m, v, &q(&[b"the help hook exited ", rc.to_string().as_bytes()])),
        None => warn(m, v, b"the help hook gave no exit status"),
    }
    remove_scratch(&io);
    remove_scratch(&scratch);
    crate::children::release(&io);
    crate::children::release(&scratch);
}

