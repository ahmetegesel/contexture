//! The computed help's bounded child (engine help-hook <module> <module dir> <verb> <sub>), the
//! part of ctx <module> help <verb> the shell runs once a verb's header declares
//! '# help-from: code': the verb file run once in help mode as a bounded child of a process group
//! of its own (CTX_HELP=1 with the module, verb, and sub names, no argument, stdin from the null
//! device, the workspace root, the dispatch exports, its own scratch root), bounded at 5 s of wall
//! clock; exit 0 appends one empty line and its stdout, any other end keeps the header table
//! alone with one stderr line; its stderr is discarded and its folders removed. A hangup,
//! interrupt, or termination stops it with its group and removes its folders before the run
//! exits 129, 130, or 143.

use std::ffi::OsString;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

use ctx_storage::sys::{mkdir_p, os_bytes, path_of, q, remove_scratch};

use crate::children::{bounded, End};
use crate::listing::Drawer;

fn warn(m: &[u8], v: &[u8], what: &[u8]) {
    let _ = std::io::stderr().write_all(&q(&[b"ctx: ", m, b" ", v, b": ", what, b"; the header table stands\n"]));
}

pub fn main(argv0: &OsString, args: &[OsString]) -> i32 {
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    let [m, md, v, sub] = a.as_slice() else {
        let _ = std::io::stderr().write_all(b"engine: help-hook: usage: engine help-hook <module> <module dir> <verb> <sub>\n");
        return 1;
    };
    let Some(d) = Drawer::of_entry(argv0) else {
        warn(m, v, b"the help hook has no scratch root");
        return 0;
    };
    let pid = std::process::id().to_string();
    let io = q(&[&d.tmp(), b"/verb.", pid.as_bytes(), b".help.io"]);
    let scratch = q(&[&d.tmp(), b"/verb.", pid.as_bytes(), b".help"]);
    remove_scratch(&io);
    remove_scratch(&scratch);
    if !mkdir_p(&io) || !mkdir_p(&scratch) {
        warn(m, v, b"the help hook has no scratch root");
        return 0;
    }
    crate::children::hold(&io);
    crate::children::hold(&scratch);
    crate::children::arm();
    let (o, e) = (q(&[&io, b"/out"]), q(&[&io, b"/err"]));
    let end = match (std::fs::File::create(path_of(&o)), std::fs::File::create(path_of(&e))) {
        (Ok(of), Ok(ef)) => {
            let mut c = Command::new(path_of(&q(&[md, b"/scripts/", v])));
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
                if let Ok(mut w) = ctx_storage::sys::stdout_writer() {
                    let _ = w.write_all(&q(&[b"\n", &b]));
                }
            }
        }
        Some(End::Over) => warn(m, v, b"the help hook passed its 5 s bound"),
        Some(End::Rc(rc)) => warn(m, v, &q(&[b"the help hook exited ", rc.to_string().as_bytes()])),
        None => warn(m, v, b"the help hook gave no exit status"),
    }
    remove_scratch(&io);
    remove_scratch(&scratch);
    0
}

/// engine held <folder>: a dead run's noted group stopped under the guard, for the shell
/// dispatch's dead root sweep.
pub fn held(args: &[OsString]) -> i32 {
    let [folder] = args else {
        let _ = std::io::stderr().write_all(b"engine: held: usage: engine held <folder>\n");
        return 1;
    };
    crate::children::stop_noted(&os_bytes(folder));
    0
}
