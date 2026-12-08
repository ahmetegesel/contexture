//! The computed help's bounded child, the part of ctx `<module>` help `<verb>` run once a verb's
//! help file or header declares 'help-from: code': the declared program run once in help mode
//! as a bounded child of a process group of its own (CTX_HELP=1 with the module, verb, and sub
//! names, no argument, stdin from the null device, the workspace root, the dispatch exports, its
//! own scratch root), bounded at 20 s of wall clock (5 s crossed on the loaded x64 runner, run
//! 48039190048, with the census fan-out already serialized); exit 0 appends one empty line and its stdout
//! to the stream the table went to, any other end keeps the header table alone with one stderr
//! line; its stderr is discarded and its folders removed. A hangup, interrupt, or termination
//! stops it with its group and removes its folders before the engine exits 129, 130, or 143.

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

use ctx_storage::sys::{mkdir_p, path_of, q, remove_scratch};

use crate::children::{bounded, End};
use crate::listing::Drawer;

fn warn(m: &[u8], v: &[u8], what: &[u8]) {
    let _ = std::io::stderr().write_all(&q(&[
        b"ctx: ",
        m,
        b" ",
        v,
        b": ",
        what,
        b"; the header table stands\n",
    ]));
}

/// A declared command's help mode: its program with its fixed arguments, expanded.
pub fn run_decl(
    d: &Drawer,
    m: &[u8],
    md: &[u8],
    v: &[u8],
    sub: &[u8],
    to_err: bool,
    decl: &crate::discovery::Command,
) {
    let built = crate::program::command(md, &decl.program, &decl.args);
    launch(d, m, md, v, sub, to_err, built);
}

fn launch(
    d: &Drawer,
    m: &[u8],
    md: &[u8],
    v: &[u8],
    sub: &[u8],
    to_err: bool,
    built: Result<Command, Vec<u8>>,
) {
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
    let end = match built {
        Err(line) => {
            warn(m, v, &line);
            None
        }
        Ok(mut c) => match (
            std::fs::File::create(path_of(&o)),
            std::fs::File::create(path_of(&e)),
        ) {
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
                Some(match bounded(&mut c, &io, Some(Duration::from_secs(20))) {
                    Ok(end) => end,
                    Err(x) => End::Rc(if x.kind() == std::io::ErrorKind::NotFound {
                        127
                    } else {
                        126
                    }),
                })
            }
            _ => {
                warn(m, v, b"the help hook has no scratch file");
                None
            }
        },
    };
    match end {
        Some(End::Rc(0)) => {
            let b = std::fs::read(path_of(&o)).unwrap_or_default();
            if !b.is_empty() {
                crate::emit::put(
                    if to_err {
                        crate::emit::To::Err
                    } else {
                        crate::emit::To::Out
                    },
                    &q(&[b"\n", &b]),
                );
            }
        }
        Some(End::Over) => warn(m, v, b"the help hook passed its 20 s bound"),
        Some(End::Rc(rc)) => warn(
            m,
            v,
            &q(&[b"the help hook exited ", rc.to_string().as_bytes()]),
        ),
        None => {}
    }
    remove_scratch(&io);
    remove_scratch(&scratch);
    crate::children::release(&io);
    crate::children::release(&scratch);
}
