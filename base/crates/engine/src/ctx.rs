//! The native ctx, one binary per machine: a sole --version answered first, before any drawer
//! read, with the Cargo workspace version; then the format gate and the top level case in the
//! shell engine's order (no argument or a sole --help or -h, help [--all], the builtins run,
//! compose, package, search, and config, the private commands, every other first word a module
//! target), then a module target's dispatch: discovery with its warnings on every attempt, the
//! retired session target, the workspace root entered, the module's help forms, --diagnose, the
//! retired unit verbs, the verb checked engine side with its sole help flags and its declared
//! subcommand slot, and the verb run in process when the binary carries its implementation,
//! else its script exec'd from the workspace root with the dispatch exports (CTX_ROOT,
//! CTX_MODULE_DIR, CTX_MODULE the installed name, CTX_BIN, LC_ALL=C) and its own scratch root,
//! a dead run's root swept first. The drawer is the shared lookup's answer above the logical
//! working folder; its workspace root is that drawer's parent, never the binary's folder.

use std::ffi::OsString;
use std::process::Command;

use ctx_record::store::Store;
use ctx_storage::flags;
use ctx_storage::sys::{env_bytes, os_bytes, path_of, q};

use crate::help::{Help, UsageError};
use crate::listing::{builtin_at, module_dir, Drawer};
use crate::stream::{Output, To};

fn emit_err(text: &[u8], sink: &mut Output) {
    sink.err(&q(&[b"ctx: ", text, b"\n"]));
}

/// `--help` or `-h`, the top layer's one help form.
fn is_help(a: &[u8]) -> bool {
    matches!(
        flags::classify(a),
        flags::Kind::Flag {
            name: b"help",
            value: None
        } | flags::Kind::Short(b"-h")
    )
}

/// cd to the workspace root, the leaf's one definition.
pub use crate::root::enter_root;

/// retired_replacement: a retired record verb's replacement.
fn retired(v: &[u8]) -> Option<&'static [u8]> {
    let r: &'static [u8] = match v {
        b"append" => b"use record, task add, finding add",
        b"amend" => b"use task update",
        b"query" => b"use entry show, entry list, entry closure, finding show, get, search, list, refs-to, lane show",
        b"flip" => b"use task start, complete, reopen",
        b"drop" => b"use task drop",
        b"next" => b"use list (the next task is derived from the backlog)",
        b"resolve" => b"use get <unit>/<kind>/<id>, the path everything after unit# in an address",
        _ => return None,
    };
    Some(r)
}

const COMPOSE_HELP: &[u8] = b"usage: ctx compose [--check]
composes the generated law layer from the core law source and the laws of the effective modules, or verifies it current; --check writes nothing and reads a stale layer as rc 1
exit codes: 0 current or composed; 1 stale under --check, or a content refusal; 2 an I/O refusal
";

/// The engine's entry: the ctx binary's argv0 and arguments. It answers --version, ctx init
/// before a drawer exists, then runs the command over the located drawer through [`run_in`].
/// Returns the process exit code.
pub fn main(argv0: &OsString, args: &[OsString], sink: &mut Output) -> i32 {
    if let [one] = args {
        if one == "--version" {
            sink.put(
                To::Out,
                concat!("ctx ", env!("CARGO_PKG_VERSION"), "\n").as_bytes(),
            );
            return 0;
        }
    }
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    // init sets a workspace up before one exists: it answers without a drawer, from its --dir
    // or the working folder, never from the entry's own location.
    if a.first().map(Vec::as_slice) == Some(b"init") {
        return crate::init::main(argv0, a.get(1..).unwrap_or_default(), sink);
    }
    let (d, format) = match Drawer::locate() {
        Ok(found) => found,
        Err(ctx_storage::drawer::LookupError::NoDrawer { .. }) => return no_drawer(args, &a, sink),
        Err(e) => {
            emit_err(&e.line(), sink);
            return e.rc();
        }
    };
    run_in(&d, format, argv0, args, sink)
}

/// The pinned refusal of the format 1 admission gate, without the `ctx: ` label or newline.
pub const FORMAT_ONE_REFUSAL: &[u8] = b"this workspace is at record format 1; run ctx migrate to move it to format 2 first (ERR_INVALID_TRANSITION)";

fn is_help_flag(word: &[u8]) -> bool {
    word == b"--help" || word == b"-h"
}

/// Whether an invocation is a help form: bare, top `--help`/`-h`, `help [--all]`, or a module's
/// `help ...`, `--help`, `-h`, verb help, or subcommand help. A private `_` target is no module.
fn is_help_form(words: &[Vec<u8>]) -> bool {
    let Some((first, rest)) = words.split_first() else {
        return true;
    };
    if is_help_flag(first) {
        return rest.is_empty();
    }
    if first.as_slice() == b"help" {
        return rest.is_empty() || (rest.len() == 1 && rest[0].as_slice() == b"--all");
    }
    if first.is_empty() || first[0] == b'-' || first[0] == b'_' || first.as_slice() == b"init" {
        return false;
    }
    match rest {
        [second, ..] if second.as_slice() == b"help" || is_help_flag(second) => true,
        [verb, third] if !verb.starts_with(b"-") && is_help_flag(third) => true,
        [verb, sub, fourth]
            if !verb.starts_with(b"-") && !sub.starts_with(b"-") && is_help_flag(fourth) =>
        {
            true
        }
        _ => false,
    }
}

fn format_one_private_read(words: &[Vec<u8>]) -> Option<&[u8]> {
    if words.first().map(Vec::as_slice) != Some(b"_data") {
        return None;
    }
    let op = words.get(1)?.as_slice();
    matches!(op, b"root" | b"get" | b"list" | b"scan" | b"search").then_some(op)
}

/// The pure format 1 admission predicate: migrate, extension install/update/list and catalog
/// add/update/list, the version and help forms, a sole listed module word printing its module
/// help, and only the private `_data` reads a hook point admits with the freeze held. Every other
/// invocation is refused by the gate.
/// The caller reads `hook_point` from `CTX_HOOK_POINT`, `freeze_held` from the move state once the
/// candidate is an upgrade read, and `modules` from the drawer's listed modules.
pub fn format_one_admits(
    words: &[Vec<u8>],
    hook_point: &[u8],
    freeze_held: bool,
    modules: &[Vec<u8>],
) -> bool {
    let Some(first) = words.first().map(Vec::as_slice) else {
        return true;
    };
    if words.len() == 1 && first == b"--version" {
        return true;
    }
    if is_help_form(words) {
        return true;
    }
    if words.len() == 1 && modules.iter().any(|module| module.as_slice() == first) {
        return true;
    }
    match first {
        b"migrate" => true,
        b"extension" => match words.get(1).map(Vec::as_slice) {
            Some(b"install") => true,
            Some(b"update") => words.len() >= 3,
            Some(b"list") => true,
            Some(b"catalog") => matches!(
                words.get(2).map(Vec::as_slice),
                Some(b"add") | Some(b"update") | Some(b"list")
            ),
            _ => false,
        },
        b"_data" => {
            let Some(op) = format_one_private_read(words) else {
                return false;
            };
            if hook_point == b"install" {
                op == b"root"
            } else if hook_point == b"upgrade" {
                freeze_held
            } else {
                false
            }
        }
        _ => false,
    }
}

fn format_one_freeze_held(app: &crate::inputs::App, words: &[Vec<u8>], hook_point: &[u8]) -> bool {
    if hook_point != b"upgrade" || format_one_private_read(words).is_none() {
        return false;
    }
    let answer = Store::open(&app.opened, &app.edge, b"unit").move_state();
    answer.code == 0 && answer.out.starts_with(b"held")
}

/// The command over a located drawer and its record format: the format gate and the top level
/// case in the shell engine's order, the private entries, and a module target's dispatch. The
/// process edge calls it with the located drawer; an engine test calls it in process.
pub fn run_in(
    d: &Drawer,
    format: u64,
    _argv0: &OsString,
    args: &[OsString],
    sink: &mut Output,
) -> i32 {
    let app = crate::inputs::app(d);
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    if format == 0 && a.first().map(Vec::as_slice) != Some(b"migrate") {
        emit_err(b"this workspace is a shell-era drawer (record format 0); run ctx migrate to move it to the machine install (ERR_INVALID_TRANSITION)", sink);
        return 1;
    }
    if format == 1 {
        let hook_point = env_bytes("CTX_HOOK_POINT");
        let held = format_one_freeze_held(&app, &a, &hook_point);
        let modules = if a.len() == 1 {
            crate::listing::modules(d, &d.reserved()).0
        } else {
            Vec::new()
        };
        if !format_one_admits(&a, &hook_point, held, &modules) {
            emit_err(FORMAT_ONE_REFUSAL, sink);
            return 1;
        }
    }
    let r = std::cell::OnceCell::new();
    let rest = args.get(1..).unwrap_or_default();
    let words = a.get(1..).unwrap_or_default();
    match a.first().map(Vec::as_slice) {
        None => {
            Help::new(d, r.get_or_init(|| d.reserved())).top(To::Out, sink);
            0
        }
        Some(f) if is_help(f) => {
            if let Some(extra) = a.get(1) {
                emit_err(
                    &q(&[
                        b"unexpected argument '",
                        extra,
                        b"' after ",
                        f,
                        b" (ctx --help prints the summary)",
                    ]),
                    sink,
                );
                return 1;
            }
            Help::new(d, r.get_or_init(|| d.reserved())).top(To::Out, sink);
            0
        }
        Some(b"help") => match words {
            [] => {
                Help::new(d, r.get_or_init(|| d.reserved())).top(To::Out, sink);
                0
            }
            [all]
                if matches!(
                    flags::classify(all),
                    flags::Kind::Flag {
                        name: b"all",
                        value: None
                    }
                ) =>
            {
                let h = Help::new(d, r.get_or_init(|| d.reserved()));
                h.top(To::Out, sink);
                i32::from(!h.blocks(sink))
            }
            _ => {
                emit_err(b"help accepts only --all as an extra argument", sink);
                1
            }
        },
        Some(b"run") => crate::run::main(Some(d), Some(&app), rest, sink),
        Some(b"compose") => compose(d, rest, sink),
        Some(b"extension") => crate::package::verbs::main(d, &app, words, sink),
        Some(b"package") => {
            sink.put(To::Err, b"ctx package retired: use ctx extension\n");
            1
        }
        Some(b"migrate") => crate::migrate::main(d, &app, format, rest, sink),
        Some(b"search") => crate::search::main(d, &app, rest, sink),
        Some(b"config") => {
            let inputs = crate::inputs::gather(&app);
            crate::config::assembly::verb(&inputs, words, sink)
        }
        Some(b"_hooks") => crate::hooks::main(d, rest, sink),
        Some(b"_data") => crate::data::main(d, &app, rest, sink),
        Some(b"_module") => crate::private::module(rest, sink),
        Some(b"_reserved") => crate::private::reserved(rest, sink),
        Some(b"_builtin") => crate::private::builtin(rest, sink),
        Some(b"_owner") => crate::private::owner(d, rest, sink),
        Some(b"_package") => crate::package::manifest::reader(rest, sink),
        Some(b"_store") => {
            let inputs = crate::inputs::gather(&app);
            crate::store_verbs::declaration::reader(&inputs, rest, sink)
        }
        Some(target) => dispatch(
            Help::new(d, r.get_or_init(|| d.reserved())),
            target,
            words,
            &app,
            sink,
        ),
    }
}

/// The verbs that answer without a drawer: --version and init above, then help, bare ctx,
/// help --all, run, and the private readers that take their input as an argument. Every other
/// public verb and the private _hooks, _data, _owner, and _store entries refuse one line naming
/// the working folder, the ceiling, and ctx init.
fn no_drawer(args: &[OsString], a: &[Vec<u8>], sink: &mut Output) -> i32 {
    let no = ctx_storage::drawer::LookupError::NoDrawer {
        cwd: ctx_storage::sys::shell_pwd(),
        ceilings: ctx_storage::drawer::ceilings(),
    };
    let line = no.line();
    let words = a.get(1..).unwrap_or_default();
    match a.first().map(Vec::as_slice) {
        None => {
            crate::help::top_none(To::Out, sink);
            0
        }
        Some(f) if is_help(f) => {
            if let Some(extra) = a.get(1) {
                emit_err(
                    &q(&[
                        b"unexpected argument '",
                        extra,
                        b"' after ",
                        f,
                        b" (ctx --help prints the summary)",
                    ]),
                    sink,
                );
                return 1;
            }
            crate::help::top_none(To::Out, sink);
            0
        }
        Some(b"help") => match words {
            [] => {
                crate::help::top_none(To::Out, sink);
                0
            }
            [all]
                if matches!(
                    flags::classify(all),
                    flags::Kind::Flag {
                        name: b"all",
                        value: None
                    }
                ) =>
            {
                crate::help::top_none(To::Out, sink);
                0
            }
            _ => {
                emit_err(b"help accepts only --all as an extra argument", sink);
                1
            }
        },
        Some(b"run") => {
            if words.first().is_some_and(|f| f == b"config") {
                emit_err(&line, sink);
                return 1;
            }
            crate::run::main(None, None, args.get(1..).unwrap_or_default(), sink)
        }
        Some(b"_module") => crate::private::module(args.get(1..).unwrap_or_default(), sink),
        Some(b"_package") => {
            crate::package::manifest::reader(args.get(1..).unwrap_or_default(), sink)
        }
        Some(b"_reserved") => crate::private::reserved(args.get(1..).unwrap_or_default(), sink),
        Some(b"_builtin") => crate::private::builtin(args.get(1..).unwrap_or_default(), sink),
        _ => {
            emit_err(&line, sink);
            1
        }
    }
}

/// compose_builtin: a sole --help or -h answered here, else the core's composer run in process
/// over the drawer's laws folder; after a successful composition the drawer's runtime is
/// repaired from the running binary when it is not ready, and only --check is left write-free.
fn compose(d: &Drawer, args: &[OsString], sink: &mut Output) -> i32 {
    if let [one] = args {
        if one == "--help" || one == "-h" {
            sink.put(To::Out, COMPOSE_HELP);
            return 0;
        }
    }
    let check = matches!(args, [one] if one == "--check");
    let rc = crate::compose::main(&q(&[&d.dir, b"/laws"]), args, sink);
    if rc != 0 || check || crate::anchor::runtime_ready(&d.dir) {
        return rc;
    }
    match crate::anchor::write_running(&d.dir) {
        Ok(()) => rc,
        Err(_) => {
            emit_err(b"the runtime anchor could not be written from the running binary; check that the workspace and the drawer's runtime paths are writable and the running ctx is executable, then run ctx compose again", sink);
            2
        }
    }
}

/// The program takes the process over in the caller's entry signal state; a file of no
/// executable format runs by the system shell, as the shell's exec ran it (the C library's
/// execvp reads it as a script). Returns only when it cannot start, with the shell's status:
/// 127 not found, else 126.
fn exec(mut c: Command, file: &[u8], sink: &mut Output) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        ctx_storage::entry::child(&mut c);
        let e = c.exec();
        let why = if e.kind() == std::io::ErrorKind::NotFound {
            "not found"
        } else {
            "Permission denied"
        };
        emit_err(&q(&[file, b": ", why.as_bytes()]), sink);
        if e.kind() == std::io::ErrorKind::NotFound {
            127
        } else {
            126
        }
    }
    #[cfg(not(unix))]
    {
        ctx_storage::entry::child(&mut c);
        match c.status() {
            Ok(s) => crate::children::status_rc(s),
            Err(e) => {
                emit_err(&q(&[file, b": ", e.to_string().as_bytes()]), sink);
                if e.kind() == std::io::ErrorKind::NotFound {
                    127
                } else {
                    126
                }
            }
        }
    }
}

/// A module target: discovery's warnings on every attempt, then its help forms, --diagnose, or
/// a verb.
fn dispatch(
    mut h: Help<'_>,
    target: &[u8],
    args: &[Vec<u8>],
    app: &crate::inputs::App,
    sink: &mut Output,
) -> i32 {
    let mods = h.listed(sink);
    if target == b"session" {
        sink.put(To::Err, b"ctx session retired: use ctx unit\n");
        return 1;
    }
    let d = h.d;
    if !enter_root(&d.root) {
        emit_err(&q(&[b"cannot enter workspace root: ", &d.root]), sink);
        return 1;
    }
    // A config verb the manifest declares answers for a module the commandless listing rule
    // leaves unlisted, so the config verb and its help bypass the listing while every other
    // target still needs a listed module.
    let config_word = match args {
        [first, ..] if first.as_slice() == b"config" => true,
        [help, verb, ..]
            if (help.as_slice() == b"help" || is_help(help.as_slice()))
                && verb.as_slice() == b"config" =>
        {
            true
        }
        _ => false,
    };
    let md = if mods.iter().any(|m| m == target) {
        module_dir(d, target)
    } else if config_word {
        crate::listing::config_module(d, h.r, target)
    } else {
        None
    };
    let Some(md) = md else {
        emit_err(&q(&[b"unknown command: ", target]), sink);
        return 1;
    };
    let Some((first, rest)) = args.split_first() else {
        h.module(target, To::Out, sink);
        return 0;
    };
    if first.as_slice() == b"config" && crate::listing::config_declared(&md) {
        let help_flag = rest.first().is_some_and(|f| is_help(f));
        if !help_flag {
            if let Some(rc) = sub_first(&mut h, target, &md, b"config", rest, sink) {
                return rc;
            }
            let inputs = crate::inputs::gather(app);
            return crate::config::assembly::owner_at(
                &inputs,
                target,
                &q(&[b"ctx ", target, b" config"]),
                b"",
                rest,
                sink,
            );
        }
    }
    match first.as_slice() {
        f if f == b"help" || is_help(f) => {
            if f == b"help" && rest.first().is_some_and(|a| a.as_slice() == b"--usage") {
                let more = rest.get(1..).unwrap_or_default();
                match h.usage(target, &md, more, sink) {
                    Ok(()) => return 0,
                    Err(UsageError::Empty) => return 1,
                    Err(UsageError::Unknown(v)) => {
                        if more.len() == 1 && target == b"unit" {
                            if let Some(repl) = retired(&v) {
                                sink.put(
                                    To::Err,
                                    &q(&[b"ctx unit ", &v, b" retired: ", repl, b"\n"]),
                                );
                                return 1;
                            }
                        }
                        emit_err(&q(&[b"unknown verb: ", &v]), sink);
                        h.module(target, To::Err, sink);
                        return 1;
                    }
                }
            }
            let Some((v, more)) = rest.split_first() else {
                h.module(target, To::Out, sink);
                return 0;
            };
            if h.verb_exists(&md, v) {
                if more.is_empty() {
                    h.verb(target, v, To::Out, sink);
                    return 0;
                }
                return help_sub(&mut h, target, &md, v, more, sink);
            }
            if more.is_empty() && target == b"unit" {
                if let Some(repl) = retired(v) {
                    sink.put(To::Err, &q(&[b"ctx unit ", v, b" retired: ", repl, b"\n"]));
                    return 1;
                }
            }
            emit_err(&q(&[b"unknown verb: ", v]), sink);
            h.module(target, To::Err, sink);
            1
        }
        b"--diagnose" => {
            if !h.verb_exists(&md, b"diagnose") {
                emit_err(&q(&[target, b" does not support --diagnose"]), sink);
                return 1;
            }
            if let Some(rc) = help_first(&mut h, target, b"diagnose", rest, sink)
                .or_else(|| sub_first(&mut h, target, &md, b"diagnose", rest, sink))
            {
                return rc;
            }
            run(d, app, target, &md, b"diagnose", rest, None, sink)
        }
        verb => {
            if target == b"unit" {
                if let Some(repl) = retired(verb) {
                    sink.put(
                        To::Err,
                        &q(&[b"ctx unit ", verb, b" retired: ", repl, b"\n"]),
                    );
                    return 1;
                }
            }
            if !h.verb_exists(&md, verb) {
                emit_err(&q(&[b"unknown verb: ", verb]), sink);
                h.module(target, To::Err, sink);
                return 1;
            }
            if let Some(rc) = help_first(&mut h, target, verb, rest, sink)
                .or_else(|| sub_first(&mut h, target, &md, verb, rest, sink))
            {
                return rc;
            }
            let scratch = crate::children::scratch_root(&d.tmp(), sink);
            run(d, app, target, &md, verb, rest, scratch, sink)
        }
    }
}

/// The dispatch exports every verb, hook, and declared program receives.
fn dispatch_env(c: &mut Command, d: &Drawer, app: &crate::inputs::App, m: &[u8], md: &[u8]) {
    c.current_dir(path_of(&d.root))
        .env("PWD", path_of(&d.root))
        .env("CTX_ROOT", path_of(&d.root))
        .env("CTX_MODULE_DIR", path_of(md))
        .env("CTX_MODULE", path_of(m))
        .env("CTX_BIN", path_of(&app.ctx_bin))
        .env("LC_ALL", "C");
}

/// The verb's declared program exec'd from the workspace root with the dispatch exports; a
/// scratch root exported when the dispatch named one (--diagnose names none, an inherited one
/// passing). A manifest command runs its declared program with its fixed arguments first.
#[expect(
    clippy::too_many_arguments,
    reason = "the dispatch carries the drawer, app values, module, folder, verb, arguments, scratch and sink"
)]
fn run(
    d: &Drawer,
    app: &crate::inputs::App,
    m: &[u8],
    md: &[u8],
    verb: &[u8],
    args: &[Vec<u8>],
    scratch: Option<Vec<u8>>,
    sink: &mut Output,
) -> i32 {
    if builtin_at(d, md).is_some_and(|b| b.verb(verb).is_some()) {
        if let Some(f) = crate::native::verb(m, verb) {
            let inputs = crate::inputs::gather(app);
            return f(&inputs, args, sink);
        }
    }
    let Some(cmd) = crate::discovery::manifest(&q(&[md, b"/module"]))
        .ok()
        .and_then(|man| man.commands.into_iter().find(|c| c.name == verb))
    else {
        emit_err(&q(&[b"unknown verb: ", verb]), sink);
        return 1;
    };
    let (mut c, label) = match crate::program::command(md, &cmd.program, &cmd.args) {
        Ok(c) => (c, cmd.program),
        Err(line) => {
            emit_err(&line, sink);
            return 127;
        }
    };
    c.args(args.iter().map(|x| path_of(x)));
    dispatch_env(&mut c, d, app, m, md);
    if let Some(s) = scratch {
        c.env("CTX_SCRATCH_ROOT", path_of(&s));
    }
    exec(c, &label, sink)
}

/// verb_help_first: a sole -h or --help after the verb prints its table rc 0; followed by
/// anything it refuses rc 1.
fn help_first(
    h: &mut Help<'_>,
    m: &[u8],
    v: &[u8],
    args: &[Vec<u8>],
    sink: &mut Output,
) -> Option<i32> {
    let f = args.first().filter(|f| is_help(f))?;
    if args.len() == 1 {
        h.verb(m, v, To::Out, sink);
        return Some(0);
    }
    emit_err(
        &q(&[
            m,
            b" ",
            v,
            b": ",
            f,
            b" takes no further argument; help is ctx ",
            m,
            b" ",
            v,
            b" ",
            f,
            b" alone",
        ]),
        sink,
    );
    Some(1)
}

/// verb_sub_first: for a verb declaring subcommands, a first argument not starting with a dash
/// is its subcommand slot: an unknown word refuses rc 1 with the verb's table on stderr; after
/// a declared one a sole -h or --help prints the section's table rc 0, followed by anything it
/// refuses rc 1.
fn sub_first(
    h: &mut Help<'_>,
    m: &[u8],
    md: &[u8],
    v: &[u8],
    args: &[Vec<u8>],
    sink: &mut Output,
) -> Option<i32> {
    let s = args.first().filter(|s| s.first() != Some(&b'-'))?;
    let names = h.subs(m, md, v, sink);
    if names.is_empty() {
        return None;
    }
    if !names.contains(s) {
        emit_err(&q(&[m, b" ", v, b": unknown subcommand: ", s]), sink);
        h.verb(m, v, To::Err, sink);
        return Some(1);
    }
    let f = args.get(1).filter(|f| is_help(f))?;
    if args.len() == 2 {
        h.sub(m, v, s, To::Out, sink);
        return Some(0);
    }
    emit_err(
        &q(&[
            m,
            b" ",
            v,
            b" ",
            s,
            b": ",
            f,
            b" takes no further argument; help is ctx ",
            m,
            b" ",
            v,
            b" ",
            s,
            b" ",
            f,
            b" alone",
        ]),
        sink,
    );
    Some(1)
}

/// verb_help_sub: ctx <module> help <verb> <sub> prints the section's table rc 0; a name no
/// section declares refuses rc 1 with the verb's table on stderr; a further argument refuses.
fn help_sub(
    h: &mut Help<'_>,
    m: &[u8],
    md: &[u8],
    v: &[u8],
    args: &[Vec<u8>],
    sink: &mut Output,
) -> i32 {
    let names = h.subs(m, md, v, sink);
    let Some(s) = args.first() else { return 1 };
    if !names.contains(s) {
        emit_err(&q(&[m, b" ", v, b": unknown subcommand: ", s]), sink);
        h.verb(m, v, To::Err, sink);
        return 1;
    }
    if args.len() > 1 {
        emit_err(
            &q(&[
                m,
                b" ",
                v,
                b" ",
                s,
                b": help takes no further argument; help is ctx ",
                m,
                b" help ",
                v,
                b" ",
                s,
            ]),
            sink,
        );
        return 1;
    }
    h.sub(m, v, s, To::Out, sink);
    0
}

#[cfg(test)]
mod tests {
    use super::{format_one_admits, FORMAT_ONE_REFUSAL};

    fn words(parts: &[&str]) -> Vec<Vec<u8>> {
        parts.iter().map(|p| p.as_bytes().to_vec()).collect()
    }

    #[test]
    fn the_format_one_predicate_admits_the_narrow_set_and_refuses_the_rest() {
        let modules = vec![
            b"unit".to_vec(),
            b"lane".to_vec(),
            b"rhythm".to_vec(),
            b"store".to_vec(),
            b"docs".to_vec(),
        ];
        for admitted in [
            vec!["migrate", "--dry-run"],
            vec!["extension", "install"],
            vec!["extension", "update", "docs"],
            vec!["extension", "list"],
            vec![
                "extension",
                "catalog",
                "add",
                "official",
                "ahmetegesel/contexture/extensions@v1.0.0",
            ],
            vec!["extension", "catalog", "update", "official"],
            vec!["extension", "catalog", "list"],
            vec!["--version"],
            vec![],
            vec!["--help"],
            vec!["-h"],
            vec!["help"],
            vec!["help", "--all"],
            vec!["unit"],
            vec!["docs"],
            vec!["unit", "help"],
            vec!["unit", "--help"],
            vec!["unit", "help", "load"],
            vec!["unit", "load", "--help"],
            vec!["unit", "scope", "begin", "--help"],
        ] {
            assert!(
                format_one_admits(&words(&admitted), b"", false, &modules),
                "{admitted:?} must be admitted"
            );
        }
        for refused in [
            vec!["unit", "list"],
            vec!["rhythm", "list"],
            vec!["store", "list"],
            vec!["docs", "audit"],
            vec!["ideas", "list"],
            vec!["config", "get"],
            vec!["compose"],
            vec!["run", "true"],
            vec!["extension", "uninstall", "x"],
            vec!["extension", "info", "x"],
            vec!["extension", "search"],
            vec!["extension", "catalog"],
            vec!["extension", "catalog", "remove", "official"],
            vec!["extension", "catalog", "info"],
            vec!["_hooks", "load-pre"],
            vec!["_data", "root"],
            vec!["_data", "record-write"],
            vec!["frobnicate"],
        ] {
            assert!(
                !format_one_admits(&words(&refused), b"", false, &modules),
                "{refused:?} must be refused"
            );
        }
        assert!(!format_one_admits(
            &words(&["docs"]),
            b"",
            false,
            &modules[..4]
        ));
        assert_eq!(
            FORMAT_ONE_REFUSAL,
            b"this workspace is at record format 1; run ctx migrate to move it to format 2 first (ERR_INVALID_TRANSITION)"
        );
    }

    #[test]
    fn the_format_one_predicate_admits_private_reads_only_by_hook_and_freeze() {
        let root = words(&["_data", "root"]);
        let get = words(&["_data", "get", "k"]);
        let write = words(&["_data", "record-write"]);
        assert!(format_one_admits(&root, b"install", false, &[]));
        assert!(!format_one_admits(&get, b"install", false, &[]));
        assert!(!format_one_admits(&root, b"upgrade", false, &[]));
        for read in [
            root,
            get,
            words(&["_data", "list"]),
            words(&["_data", "scan"]),
            words(&["_data", "search", "x"]),
        ] {
            assert!(format_one_admits(&read, b"upgrade", true, &[]), "{read:?}");
            assert!(!format_one_admits(&read, b"other", true, &[]), "{read:?}");
        }
        assert!(!format_one_admits(&write, b"upgrade", true, &[]));
        assert!(!format_one_admits(&write, b"install", true, &[]));
        assert!(!format_one_admits(
            &words(&["_data", "--help"]),
            b"upgrade",
            true,
            &[]
        ));
    }
}
