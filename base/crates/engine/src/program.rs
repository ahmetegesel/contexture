//! The declared programs a module manifest names: a program holding a slash is a path relative
//! to the module folder, a bare word comes from the PATH, and {module} in an argument expands to
//! the module folder's absolute path. A dispatch execs the program, a hook and a help hook run
//! it as a child in the caller's streams.

use std::process::{Command, Stdio};

use ctx_storage::sys::{path_of, q};

use crate::stream::Output;

/// An argument with every {module} replaced by the module folder's absolute path.
pub fn expand(md: &[u8], arg: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(arg.len());
    let mut i = 0;
    while i < arg.len() {
        if arg[i..].starts_with(b"{module}") {
            out.extend_from_slice(md);
            i += 8;
        } else {
            out.push(arg[i]);
            i += 1;
        }
    }
    out
}

/// The command a declaration names, its fixed arguments expanded and before the caller's.
///
/// # Errors
///
/// The refusal's message bytes: the program is absent from the PATH, or its interpreter cannot be
/// resolved.
pub fn command(md: &[u8], program: &[u8], args: &[Vec<u8>]) -> Result<Command, Vec<u8>> {
    let mut c = if program.contains(&b'/') {
        let file = q(&[md, b"/", program]);
        ctx_storage::sys::program(&file)
            .map_err(|name| ctx_storage::sys::missing_interpreter(&file, &name))?
    } else {
        match ctx_storage::sys::which(program) {
            Some(f) => {
                let mut c = Command::new(path_of(&f.path));
                if let Some(root) = &f.root {
                    ctx_storage::sys::child_path(&mut c, root);
                }
                c
            }
            None => return Err(q(&[program, b": program not found on the PATH"])),
        }
    };
    for a in args {
        c.arg(path_of(&expand(md, a)));
    }
    Ok(c)
}

/// A module's declared hooks for one lifecycle name, in manifest line order.
pub fn lifecycle(md: &[u8], name: &[u8]) -> Vec<crate::discovery::Hook> {
    crate::discovery::manifest(&q(&[md, b"/module"]))
        .map(|m| m.hooks.into_iter().filter(|h| h.point == name).collect())
        .unwrap_or_default()
}

fn say(line: &[u8], sink: &mut Output) {
    sink.err(&q(&[b"ctx: ", line, b"\n"]));
}

fn spawn_error(program: &[u8], e: &std::io::Error, sink: &mut Output) -> i32 {
    let why = if e.kind() == std::io::ErrorKind::NotFound {
        b"not found".to_vec()
    } else {
        e.to_string()
            .split(" (os error")
            .next()
            .unwrap_or_default()
            .as_bytes()
            .to_vec()
    };
    say(&q(&[program, b": ", &why]), sink);
    if e.kind() == std::io::ErrorKind::NotFound {
        127
    } else {
        126
    }
}

/// Prepare one declared program and start it through the entry child state. Returns the started
/// child, or the exit code when the program is absent or cannot start, after one diagnostic line
/// through the caller's sink.
fn spawn_program(
    md: &[u8],
    program: &[u8],
    args: &[Vec<u8>],
    stdin_null: bool,
    capture: bool,
    setup: &dyn Fn(&mut Command),
    sink: &mut Output,
) -> Result<std::process::Child, i32> {
    let mut c = match command(md, program, args) {
        Ok(c) => c,
        Err(line) => {
            say(&line, sink);
            return Err(127);
        }
    };
    setup(&mut c);
    if stdin_null {
        c.stdin(Stdio::null());
    }
    if capture {
        c.stdout(Stdio::piped()).stderr(Stdio::piped());
    }
    // A declared program starts with the signal state the caller left this process in, as every
    // other child does: entry::child restores the entry mask and an ignored SIGPIPE that std's
    // Command would reset.
    ctx_storage::entry::child(&mut c);
    match c.spawn() {
        Ok(ch) => Ok(ch),
        Err(e) => Err(spawn_error(program, &e, sink)),
    }
}

/// A declared program run in the foreground, its exit code; a missing interpreter or program
/// prints one line through the caller's sink and answers 127.
pub fn run_sink(
    md: &[u8],
    program: &[u8],
    args: &[Vec<u8>],
    stdin_null: bool,
    setup: &dyn Fn(&mut Command),
    sink: &mut Output,
) -> i32 {
    match spawn_program(md, program, args, stdin_null, false, setup, sink) {
        Ok(mut ch) => ch.wait().map(crate::children::status_rc).unwrap_or(2),
        Err(rc) => rc,
    }
}

/// A declared program run in the foreground with both streams piped: its standard error is
/// relayed to the caller's sink byte for byte, and its exit code and standard output bytes come
/// back to the caller. A missing interpreter or program prints one line through the sink and
/// answers 127 with no output.
pub fn run_capture(
    md: &[u8],
    program: &[u8],
    args: &[Vec<u8>],
    stdin_null: bool,
    setup: &dyn Fn(&mut Command),
    sink: &mut Output,
) -> (i32, Vec<u8>) {
    match spawn_program(md, program, args, stdin_null, true, setup, sink) {
        Ok(ch) => match ch.wait_with_output() {
            Ok(out) => {
                if !out.stderr.is_empty() {
                    sink.err(&out.stderr);
                }
                (crate::children::status_rc(out.status), out.stdout)
            }
            Err(e) => (spawn_error(program, &e, sink), Vec::new()),
        },
        Err(rc) => (rc, Vec::new()),
    }
}
