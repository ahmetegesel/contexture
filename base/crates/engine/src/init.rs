//! ctx init: the fresh-workspace initializer. It previews the workspace and pauses before any
//! write, then writes the machine loader (preserving or replacing an existing AGENTS.md by its
//! disposition), the drawer's core law source and builtin modules, the runtime anchor to the
//! machine binary (one absolute link under unix, one copied runtime.exe with hard links under
//! Windows) and the seven storage and unit data entries that follow it, the configuration with the
//! record format and the official catalog, the onboarding text, and the LF block; it composes the
//! law layer and installs the chosen extensions from the catalogs. A failed run leaves no half
//! workspace: the whole workspace is built in a stage under the drawer's scratch and lands only
//! after compose and every selected extension finish; a kill mid-landing is settled by the next
//! init from the landing note the commit writes first.

mod payload;

use std::ffi::OsString;

use ctx_storage::sys::{
    alive_since, copy_tree, enter, is_dir, is_file, is_reparse, long_path_refusal, mkdir_p, names,
    os_bytes, path_of, q, remove_tree, searchable, writable,
};

use crate::anchor;
use crate::console;
#[cfg(test)]
pub(crate) use crate::lf::lf_block;
pub(crate) use crate::lf::seed_lf;
use crate::listing::Drawer;
use crate::refuse;
use crate::stream::{Output, To};

/// The record format a workspace initialized by this binary writes.
pub const RECORD_FORMAT: &[u8] = b"2";

/// The ctx version the configuration's record stamps name as their writer.
pub const RECORD_WRITTEN_BY: &str = env!("CARGO_PKG_VERSION");

pub const HELP: &[u8] = b"usage: ctx init [options]

Sets up a fresh contexture workspace: the loader, the composed law layer, the drawer with
its law source and builtin modules, the configuration with the record format and the official
catalog, the onboarding text, the LF block, and the extensions you choose from the catalogs.

options:
  --dir=<path>           Target workspace directory (default: .)
  --extensions=<list>    Catalog extension names, comma separated, or none
  --plugins=<list>       The old name for --extensions
  --non-interactive      Never prompt; install core plus --extensions only
  --dry-run              Print the plan and write nothing
  --help, -h             Print this usage message and exit

exit codes: 0 initialized or cancelled; 1 a refusal; 2 a write or read failure
";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Disp {
    Install,
    Replace,
    Preserve,
}

struct Opts {
    dir: Vec<u8>,
    extensions: Option<Vec<Vec<u8>>>,
    non_interactive: bool,
    dry_run: bool,
    help: bool,
}

fn emit_err(text: &[u8], sink: &mut Output) {
    sink.err(&q(&[b"ctx: ", text, b"\n"]));
}

fn line(rc: i32, code: &[u8], message: &[u8], sink: &mut Output) -> i32 {
    emit_err(&refuse::line(b"ctx init", Some(code), message), sink);
    rc
}

fn invalid(message: &[u8], sink: &mut Output) -> i32 {
    line(1, b"ERR_INVALID_ARGUMENT", message, sink)
}

fn write_fail(message: &[u8], sink: &mut Output) -> i32 {
    line(2, b"ERR_STORAGE_WRITE", message, sink)
}

/// A workspace-relative path's parent made, then the bytes written.
fn write_at(root: &[u8], rel: &[u8], body: &[u8]) -> bool {
    let at = q(&[root, b"/", rel]);
    let Some(cut) = at.iter().rposition(|&c| c == b'/') else {
        return false;
    };
    let parent = at[..cut].to_vec();
    if !is_dir(&parent) && !mkdir_p(&parent) {
        return false;
    }
    std::fs::write(path_of(&at), body).is_ok()
}

fn present(p: &[u8]) -> bool {
    std::fs::symlink_metadata(path_of(p)).is_ok()
}

fn integer(v: &[u8]) -> Option<u32> {
    std::str::from_utf8(v).ok().and_then(|s| s.parse().ok())
}

/// An extension name as the catalog grammar reads it: letters, digits, dot, underscore, dash,
/// never opening with a dot.
fn name_ok(n: &[u8]) -> bool {
    !n.is_empty()
        && n[0] != b'.'
        && n.iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'.' || c == b'_' || c == b'-')
}

fn parse_list(raw: &[u8], flag: &[u8]) -> Result<Vec<Vec<u8>>, (i32, Vec<u8>)> {
    if raw.is_empty() {
        return Err((1, q(&[flag, b" requires a non-empty value"])));
    }
    if raw == b"none" {
        return Ok(Vec::new());
    }
    if raw == b"all" {
        return Err((
            1,
            q(&[
                flag,
                b"=all is not supported; list the extensions explicitly",
            ]),
        ));
    }
    let mut out: Vec<Vec<u8>> = Vec::new();
    for piece in raw.split(|&c| c == b',' || c == b' ' || c == b'\t') {
        if piece.is_empty() {
            continue;
        }
        if !name_ok(piece) {
            return Err((1, q(&[b"invalid extension name '", piece, b"' in ", flag])));
        }
        if !out.iter().any(|n| n == piece) {
            out.push(piece.to_vec());
        }
    }
    if out.is_empty() {
        return Err((1, q(&[flag, b" requires a non-empty value"])));
    }
    Ok(out)
}

fn parse(args: &[Vec<u8>]) -> Result<Opts, (i32, Vec<u8>)> {
    let mut o = Opts {
        dir: b".".to_vec(),
        extensions: None,
        non_interactive: false,
        dry_run: false,
        help: false,
    };
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_slice();
        let value = |i: &mut usize, flag: &[u8]| -> Result<Vec<u8>, (i32, Vec<u8>)> {
            *i += 1;
            args.get(*i)
                .cloned()
                .filter(|v| !v.is_empty())
                .ok_or_else(|| (1, q(&[flag, b" requires a value"])))
        };
        match a {
            b"--help" | b"-h" => o.help = true,
            b"--non-interactive" => o.non_interactive = true,
            b"--dry-run" => o.dry_run = true,
            b"--dir" => o.dir = value(&mut i, b"--dir")?,
            b"--extensions" => {
                o.extensions = Some(parse_list(
                    &value(&mut i, b"--extensions")?,
                    b"--extensions",
                )?)
            }
            b"--plugins" => {
                o.extensions = Some(parse_list(&value(&mut i, b"--plugins")?, b"--plugins")?)
            }
            other if other.starts_with(b"--dir=") => o.dir = other[6..].to_vec(),
            other if other.starts_with(b"--extensions=") => {
                o.extensions = Some(parse_list(&other[13..], b"--extensions")?)
            }
            other if other.starts_with(b"--plugins=") => {
                o.extensions = Some(parse_list(&other[10..], b"--plugins")?)
            }
            other if other.starts_with(b"-") && other != b"-" => {
                return Err((
                    1,
                    q(&[
                        b"unknown option: ",
                        other,
                        b" (ctx init --help prints the usage)",
                    ]),
                ));
            }
            other => {
                return Err((
                    1,
                    q(&[
                        b"unexpected argument: ",
                        other,
                        b" (ctx init --help prints the usage)",
                    ]),
                ))
            }
        }
        i += 1;
    }
    if o.dir.is_empty() {
        return Err((1, b"--dir requires a non-empty path".to_vec()));
    }
    Ok(o)
}

fn shell_era(target: &[u8], sink: &mut Output) -> i32 {
    line(
        1,
        b"ERR_INVALID_TRANSITION",
        &q(&[
            b"this workspace is a shell-era contexture drawer at ",
            target,
            b"; run ctx migrate to move it to the machine install",
        ]),
        sink,
    )
}

fn already(target: &[u8], format: &[u8], sink: &mut Output) -> i32 {
    line(
        1,
        b"ERR_ENTITY_EXISTS",
        &q(&[
            b"this workspace is already initialized (record format ",
            format,
            b") at ",
            target,
            b"; nothing for ctx init to set up",
        ]),
        sink,
    )
}

/// A drawer with a configuration, no record.format and no shell-era engine entry: the lookup reads
/// it as the current format 2, and the AMEND verdict calls it current, so init says so instead of
/// sending it to ctx migrate.
fn current(target: &[u8], sink: &mut Output) -> i32 {
    line(
        1,
        b"ERR_ENTITY_EXISTS",
        &q(&[
            b"this workspace already holds a current contexture drawer at ",
            target,
            b" (no record.format; a current drawer needs none); nothing for ctx init to set up",
        ]),
        sink,
    )
}

/// A record.format value that is not a number: ctx migrate refuses it as malformed, so the fresh
/// workspace guard does too, rather than reading it as the shell era.
fn malformed(target: &[u8], value: &[u8], sink: &mut Output) -> i32 {
    line(
        1,
        b"ERR_INVALID_ARGUMENT",
        &q(&[
            b"this workspace holds a malformed record.format '",
            value,
            b"' at ",
            target,
            b" (a record format is a number); set it in .contexture/config or initialize a fresh workspace, then retry",
        ]), sink)
}

/// A record.format value beside a shell-era engine entry: the lookup's format gate reads the entry
/// as format 0 whatever the format says, so every verb but ctx migrate refuses the drawer. The guard
/// names the stray entry rather than claiming there is nothing to set up.
fn stray_entry(target: &[u8], format: &[u8], sink: &mut Output) -> i32 {
    line(
        1,
        b"ERR_INVALID_TRANSITION",
        &q(&[
            b"this workspace holds record format ",
            format,
            b" beside a shell-era engine entry at ",
            target,
            b", so the format gate reads it as format 0 and refuses every verb but ctx migrate; remove the engine entry, or move the workspace through ctx migrate, then retry",
        ]), sink)
}

/// Whether the drawer carries the shell-era engine entry, the one marker the lookup's format gate
/// reads as format 0. The machine payload's laws, storage and extensions folders are not markers:
/// every current drawer carries them, so counting them would call a machine drawer whose
/// record.format line went missing the shell era while the lookup reads it as current format 2.
fn engine_entry(dot: &[u8]) -> bool {
    [&b"ctx"[..], &b"ctx.exe"[..]]
        .iter()
        .any(|n| present(&q(&[dot, b"/", n])))
}

/// The nearest ancestor (never the target) holding the drawer's configuration file, below the
/// ceiling, through the shared drawer walk: a target that is itself a ceiling has no enclosing
/// drawer.
fn enclosing(target: &[u8]) -> Option<Vec<u8>> {
    ctx_storage::drawer::enclosing_root(target)
}

/// The target's own state: a fresh folder, an initialized drawer, or a shell-era one whose fix is
/// ctx migrate. Only the harness scratch and a planted catalog may sit under .contexture.
fn own_state(target: &[u8], sink: &mut Output) -> Option<i32> {
    let dot = q(&[target, b"/.contexture"]);
    if is_reparse(&dot) {
        return Some(invalid(
            &q(&[
                b"the .contexture entry at ",
                target,
                b" is a symbolic link or a junction; initialize a folder without one",
            ]),
            sink,
        ));
    }
    if present(&dot) && !is_dir(&dot) {
        return Some(invalid(
            &q(&[
                b"the .contexture entry at ",
                target,
                b" is not a folder; initialize a fresh workspace",
            ]),
            sink,
        ));
    }
    let conf = q(&[&dot, b"/config"]);
    if is_file(&conf) {
        let format = match ctx_storage::conf::get_file(&conf, b"record.format") {
            Ok(v) => v,
            Err(_) => {
                return Some(line(
                    2,
                    b"ERR_STORAGE_READ",
                    &q(&[
                        b"cannot read the workspace configuration at ",
                        &conf,
                        b"; fix its permissions or contents, then retry",
                    ]),
                    sink,
                ))
            }
        };
        return Some(match format {
            Some(v) if engine_entry(&dot) && integer(&v) != Some(0) => {
                stray_entry(target, &v, sink)
            }
            Some(_) if engine_entry(&dot) => shell_era(target, sink),
            Some(v) => match integer(&v) {
                Some(0) => shell_era(target, sink),
                Some(_) => already(target, &v, sink),
                None => malformed(target, &v, sink),
            },
            None if engine_entry(&dot) => shell_era(target, sink),
            None => current(target, sink),
        });
    }
    if engine_entry(&dot) {
        return Some(shell_era(target, sink));
    }
    let tmp = q(&[&dot, b"/tmp"]);
    if present(&tmp) && (is_reparse(&tmp) || !is_dir(&tmp)) {
        return Some(invalid(&q(&[
            b"the .contexture/tmp entry at ",
            target,
            b" is not a directory (a symbolic link, a junction, or a file); replace it with a directory, then retry",
        ]), sink));
    }
    if is_dir(&dot) {
        for n in names(&dot).unwrap_or_default() {
            if n.first() == Some(&b'.') || n == b"tmp" || n == b"catalog" {
                continue;
            }
            return Some(invalid(
                &q(&[
                    b"not a fresh workspace: .contexture holds '",
                    &n,
                    b"' at ",
                    target,
                    b"; move it out or choose another folder, then retry",
                ]),
                sink,
            ));
        }
    }
    if is_dir(&q(&[target, b"/AGENTS.md"])) {
        return Some(invalid(
            &q(&[
                b"AGENTS.md is a directory in ",
                target,
                b"; remove it or initialize another folder",
            ]),
            sink,
        ));
    }
    for shared in [&b".gitattributes"[..], &b"AGENTS.generated.md"[..]] {
        if is_reparse(&q(&[target, b"/", shared])) {
            return Some(invalid(&q(&[
                b"the ",
                target,
                b"/",
                shared,
                b" is a symbolic link or a junction; replace it with a regular file, then retry",
            ]), sink));
        }
    }
    None
}

pub(crate) fn disposition(target: &[u8]) -> Result<Disp, Vec<u8>> {
    let at = q(&[target, b"/AGENTS.md"]);
    if is_reparse(&at) {
        return Ok(Disp::Preserve);
    }
    if !present(&at) {
        return Ok(Disp::Install);
    }
    if !is_file(&at) {
        return Err(q(&[
            b"AGENTS.md exists in ",
            target,
            b" and is not a regular file",
        ]));
    }
    let body = std::fs::read(path_of(&at)).unwrap_or_default();
    let first = body.split(|&c| c == b'\n').next().unwrap_or_default();
    let first = first.strip_suffix(b"\r").unwrap_or(first);
    Ok(if first.starts_with(b"# contexture v") {
        Disp::Replace
    } else {
        Disp::Preserve
    })
}

fn disp_line(disp: Disp, target: &[u8]) -> Vec<u8> {
    match disp {
        Disp::Install => q(&[b"AGENTS.md: create ", target, b"/AGENTS.md\n"]),
        Disp::Replace => q(&[
            b"AGENTS.md: replace the contexture loader at ",
            target,
            b"/AGENTS.md\n",
        ]),
        Disp::Preserve => q(&[
            b"AGENTS.md: preserve ",
            target,
            b"/AGENTS.md; stage the loader at .contexture/tmp/AGENTS.loader.md\n",
        ]),
    }
}

fn ext_line(opts: &Opts) -> Vec<u8> {
    match &opts.extensions {
        Some(v) if v.is_empty() => b"extensions: none\n".to_vec(),
        Some(v) => {
            let mut l = b"extensions: ".to_vec();
            for (i, n) in v.iter().enumerate() {
                if i > 0 {
                    l.extend_from_slice(b", ");
                }
                l.extend_from_slice(n);
            }
            l.push(b'\n');
            l
        }
        None if opts.non_interactive => b"extensions: none (--non-interactive)\n".to_vec(),
        None => {
            b"extensions: interactive prompt (local catalog only; core only without a terminal)\n"
                .to_vec()
        }
    }
}

fn print_plan(
    target: &[u8],
    disp: Disp,
    lf: &Result<Option<Vec<u8>>, u8>,
    opts: &Opts,
    sink: &mut Output,
) {
    let mut b = b"ctx init: dry-run plan\n".to_vec();
    b.extend_from_slice(&q(&[b"  target: ", target, b"\n"]));
    b.extend_from_slice(&q(&[
        b"  record.format: ",
        RECORD_FORMAT,
        b"\n  record.written-by: ",
        RECORD_WRITTEN_BY.as_bytes(),
        b"\n",
    ]));
    b.extend_from_slice(&q(&[
        b"  official catalog: ",
        &crate::config::official_catalog(),
        b"\n",
    ]));
    b.extend_from_slice(b"  ");
    b.extend_from_slice(&disp_line(disp, target));
    b.extend_from_slice(b"  drawer: .contexture/ (law source, builtin modules, the runtime anchor and its storage links, configuration, onboarding)\n");
    b.extend_from_slice(b"  compose: AGENTS.generated.md\n");
    b.extend_from_slice(match lf {
        Ok(None) => &b"  LF block: .gitattributes already holds it\n"[..],
        Ok(Some(_)) => &b"  LF block: .gitattributes seed once, last\n"[..],
        Err(_) => &b"  LF block: .gitattributes is refused (see the error)\n"[..],
    });
    b.extend_from_slice(b"  ");
    b.extend_from_slice(&ext_line(opts));
    sink.put(To::Out, &b);
}

fn yes(v: &[u8]) -> Option<bool> {
    match v {
        b"" | b"y" | b"Y" | b"yes" | b"Yes" | b"YES" => Some(true),
        b"n" | b"N" | b"no" | b"No" | b"NO" => Some(false),
        _ => None,
    }
}

/// The menu's confirmation default: only an explicit yes installs, so the [y/N] prompt's blank
/// answer cancels rather than installs.
fn affirmed(v: &[u8]) -> bool {
    matches!(v, b"y" | b"Y" | b"yes" | b"Yes" | b"YES")
}

fn pause(tty: &mut console::Tty, target: &[u8], disp: Disp, sink: &mut Output) -> Option<bool> {
    let mut b = q(&[b"This will set up contexture in ", target, b".\n"]);
    b.extend_from_slice(&q(&[b"  ", &disp_line(disp, target)]));
    b.extend_from_slice(b"It writes the loader, AGENTS.generated.md, and .contexture/ (law source, builtins, configuration, onboarding, the runtime anchor and its storage links), plus the LF block in .gitattributes; no other project file changes.\n");
    sink.put(To::Out, &b);
    loop {
        sink.put(To::Out, b"Proceed? [Y/n]: ");
        let v = console::read_answer(tty)?;
        match yes(&v) {
            Some(y) => return Some(y),
            None => sink.put(To::Out, b"Please enter y or n.\n"),
        }
    }
}

fn catalog_names(drawer: &[u8]) -> Vec<Vec<u8>> {
    let root = q(&[drawer, b"/catalog"]);
    let mut v: Vec<Vec<u8>> = names(&root)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.first() != Some(&b'.') && is_file(&q(&[&root, b"/", n, b"/manifest"])))
        .collect();
    v.sort();
    v
}

fn kind_of(drawer: &[u8], name: &[u8]) -> Vec<u8> {
    let m = q(&[drawer, b"/catalog/", name, b"/manifest"]);
    let body = std::fs::read(path_of(&m)).unwrap_or_default();
    for raw in body.split(|&c| c == b'\n') {
        if let Some(rest) = raw.strip_prefix(b"# kind:") {
            let rest = rest.strip_suffix(b"\r").unwrap_or(rest);
            return ctx_storage::conf::trim(rest).to_vec();
        }
    }
    Vec::new()
}

fn menu(tty: &mut console::Tty, drawer: &[u8], sink: &mut Output) -> Vec<Vec<u8>> {
    let names = catalog_names(drawer);
    if names.is_empty() {
        sink.put(To::Out, b"\nNo local catalog extensions are staged; after init, ctx extension search lists the catalogs and ctx extension install installs a name.\n");
        if cfg!(windows) {
            sink.put(To::Out, b"On Windows the menu reads the local .contexture/catalog folder only, so a fresh workspace installs core; the shipped shell extensions are out of scope on Windows, and a native or no-code extension is added after init on the human's go.\n");
        }
        return Vec::new();
    }
    sink.put(To::Out, b"\nCore is ready now: unit memory, subagent lanes, workflow rhythms, the store, and command compaction need no install.\nOptional extensions add project capabilities; pick below or press Enter for core only.\n\n");
    for (i, n) in names.iter().enumerate() {
        sink.put(
            To::Out,
            &q(&[b"  ", (i + 1).to_string().as_bytes(), b") ", n, b"\n"]),
        );
    }
    sink.put(To::Out, b"\n");
    loop {
        sink.put(To::Out, b"Select extensions to install (names or numbers separated by commas/spaces, or Enter for core only): ");
        let Some(v) = console::read_answer(tty) else {
            return Vec::new();
        };
        if v.is_empty() || v == b"none" {
            return Vec::new();
        }
        let mut picked: Vec<Vec<u8>> = Vec::new();
        let mut bad: Option<Vec<u8>> = None;
        for tok in v
            .split(|&c| c == b',' || c == b' ' || c == b'\t')
            .filter(|t| !t.is_empty())
        {
            let by_number = std::str::from_utf8(tok)
                .ok()
                .and_then(|s| s.parse::<usize>().ok());
            let name = match by_number {
                Some(n) if n >= 1 && n <= names.len() => names[n - 1].clone(),
                _ if names.iter().any(|n| n == tok) => tok.to_vec(),
                _ => {
                    bad = Some(tok.to_vec());
                    break;
                }
            };
            if !picked.iter().any(|n| n == &name) {
                picked.push(name);
            }
        }
        if let Some(b) = bad {
            sink.put(
                To::Out,
                &q(&[
                    b"Unknown extension selection '",
                    &b,
                    b"'; enter names or numbers from the list above.\n",
                ]),
            );
            continue;
        }
        let mut list = Vec::new();
        for (i, n) in picked.iter().enumerate() {
            if i > 0 {
                list.extend_from_slice(b", ");
            }
            list.extend_from_slice(n);
        }
        sink.put(To::Out, &q(&[b"Install ", &list, b"? [y/N]: "]));
        let Some(a) = console::read_answer(tty) else {
            return Vec::new();
        };
        if affirmed(&a) {
            return picked;
        }
        sink.put(To::Out, b"Selection cancelled.\n");
    }
}

struct Stage {
    root: Vec<u8>,
    drawer: Vec<u8>,
}

fn new_stage(target: &[u8]) -> Option<Stage> {
    let tmp = q(&[target, b"/.contexture/tmp"]);
    if !mkdir_p(&tmp) {
        return None;
    }
    let pid = std::process::id();
    for n in 0..100 {
        let root = q(&[
            &tmp,
            b"/init.",
            pid.to_string().as_bytes(),
            b".",
            n.to_string().as_bytes(),
        ]);
        if std::fs::create_dir(path_of(&root)).is_ok() {
            let drawer = q(&[&root, b"/.contexture"]);
            if mkdir_p(&drawer) && mkdir_p(&q(&[&drawer, b"/tmp"])) {
                return Some(Stage { root, drawer });
            }
            let _ = remove_tree(&root);
            return None;
        }
    }
    None
}

fn machine_bin() -> Option<Vec<u8>> {
    let p = std::env::current_exe().ok()?;
    let b = os_bytes(p.as_os_str());
    searchable(&b).then_some(b)
}

/// The machine loader's bytes, which ctx migrate writes into a shell-era drawer's root loader.
pub(crate) fn machine_loader() -> &'static [u8] {
    payload::LOADER
}

/// The payload texts a drawer carries, relative to the drawer: the core law source, the builtin
/// modules' files, the storage schema, and the onboarding text, with the bytes this binary embeds.
pub(crate) fn payload_texts() -> Vec<(&'static [u8], &'static [u8])> {
    let mut out: Vec<(&'static [u8], &'static [u8])> = payload::DRAWER.to_vec();
    out.push((payload::ONBOARDING_REL, payload::ONBOARDING));
    out
}

/// One payload text by its drawer-relative path, or none when no payload carries that path.
pub(crate) fn payload_text(rel: &[u8]) -> Option<&'static [u8]> {
    payload_texts()
        .into_iter()
        .find(|(path, _)| *path == rel)
        .map(|(_, body)| body)
}

/// Writes the machine payload's texts into a drawer: the core law source, the builtin modules'
/// files, the storage schema, and the onboarding text. A fresh init, the format 0 reseed, and the
/// record migration seed through this one function, so every drawer reads the same release texts.
pub(crate) fn seed_payload(drawer: &[u8]) -> Result<(), i32> {
    for (rel, body) in payload_texts() {
        if !write_at(drawer, rel, body) {
            return Err(2);
        }
    }
    Ok(())
}

/// Seeds the machine payload into an existing drawer through [`seed_payload`], then writes the
/// runtime anchor with the seven storage and data entries that follow it. ctx migrate's format 0
/// step removes the shell era copies first, then reseeds through this one function, so a migrated
/// drawer reads exactly as ctx init writes one.
pub(crate) fn reseed(drawer: &[u8]) -> Result<(), i32> {
    seed_payload(drawer)?;
    anchor::write_running(drawer)
}

/// The fresh drawer's untraced declarations: the eight unit module containers born at the init
/// clock and the rhythm module's one container, at the same clock reading.
fn seed_declarations(drawer: &[u8]) -> Result<(), i32> {
    let now = ctx_storage::sys::universal_now();
    let converted = ctx_core::unit_records::convert::convert_unit_declarations(&now);
    for (key, bytes) in &converted.records {
        let rel = q(&[b"units/", key, b".md"]);
        if !write_at(drawer, &rel, bytes) {
            return Err(2);
        }
    }
    let rhythm = ctx_core::unit_records::declarations::rhythm_declaration(&now);
    let key = rhythm.key().map_err(|_| 2)?;
    let rel = q(&[b"rhythms/", &key, b".md"]);
    if !write_at(drawer, &rel, &rhythm.emit()) {
        return Err(2);
    }
    Ok(())
}

fn build(stage: &Stage, target: &[u8], disp: Disp, bin: &[u8]) -> Result<(), i32> {
    seed_payload(&stage.drawer)?;
    seed_declarations(&stage.drawer)?;
    let conf = q(&[
        b"record.format: ",
        RECORD_FORMAT,
        b"\nrecord.written-by: ",
        RECORD_WRITTEN_BY.as_bytes(),
        b"\ncatalog.official: ",
        &crate::config::official_catalog(),
        b"\n",
    ]);
    if !write_at(&stage.drawer, b"config", &conf) {
        return Err(2);
    }
    anchor::write(&stage.drawer, bin, false)?;
    let stage_ctx = q(&[&stage.drawer, b"/", &ctx_storage::sys::placed(b"ctx")]);
    if !anchor::write_engine(&stage_ctx, bin) {
        return Err(2);
    }
    let target_catalog = q(&[target, b"/.contexture/catalog"]);
    if is_dir(&target_catalog) {
        let stage_catalog = q(&[&stage.drawer, b"/catalog"]);
        if !copy_tree(&target_catalog, &stage_catalog) {
            return Err(2);
        }
    }
    let loader = payload::LOADER;
    let (rel, body): (&[u8], &[u8]) = match disp {
        Disp::Install | Disp::Replace => (b"AGENTS.md", loader),
        Disp::Preserve => (b".contexture/tmp/AGENTS.loader.md", loader),
    };
    if !write_at(&stage.root, rel, body) {
        return Err(2);
    }
    Ok(())
}

fn install_extensions(
    stage: &Stage,
    names: &[Vec<u8>],
    sink: &mut Output,
) -> Result<Vec<Vec<u8>>, i32> {
    let mut drivers = Vec::new();
    let mut features = Vec::new();
    for n in names {
        if kind_of(&stage.drawer, n).as_slice() == b"driver" {
            drivers.push(n.clone());
        } else {
            features.push(n.clone());
        }
    }
    drivers.extend(features);
    let d = Drawer {
        dir: stage.drawer.clone(),
        root: stage.root.clone(),
    };
    let app = crate::inputs::app(&d);
    let mut done = Vec::new();
    for n in drivers {
        let rc = crate::package::verbs::main(&d, &app, &[b"install".to_vec(), n.clone()], sink);
        if rc != 0 {
            emit_err(
                &q(&[
                    b"ctx init: error: extension install failed for '",
                    &n,
                    b"'; the workspace was not written (rc ",
                    rc.to_string().as_bytes(),
                    b")\n",
                ]),
                sink,
            );
            return Err(rc);
        }
        done.push(n);
    }
    Ok(done)
}

fn save(path: &[u8]) -> Option<(Vec<u8>, std::fs::Permissions)> {
    let meta = std::fs::metadata(path_of(path)).ok()?;
    let body = std::fs::read(path_of(path)).ok()?;
    Some((body, meta.permissions()))
}

fn restore(path: &[u8], saved: &Option<(Vec<u8>, std::fs::Permissions)>) {
    match saved {
        Some((body, perms)) => {
            if std::fs::write(path_of(path), body).is_ok() {
                let _ = std::fs::set_permissions(path_of(path), perms.clone());
            }
        }
        None => {
            let _ = std::fs::remove_file(path_of(path));
        }
    }
}

/// The landing note a commit writes before its first rename: the stage that holds the pre-state,
/// the drawer entries the commit moves, and the target files it overwrites. A run killed mid
/// landing leaves the note and the stage; the next init settles the landing from them and sweeps a
/// dead stage.
fn note_at(target: &[u8], pid: u32) -> Vec<u8> {
    q(&[
        target,
        b"/.contexture/tmp/init.",
        pid.to_string().as_bytes(),
        b".landed",
    ])
}

/// The stage's base name, the note's pointer back to it.
fn stage_base(stage: &Stage) -> Vec<u8> {
    match stage.root.iter().rposition(|&c| c == b'/') {
        Some(i) => stage.root[i + 1..].to_vec(),
        None => stage.root.clone(),
    }
}

/// Writes and syncs the landing note, the commit's marker before any move.
fn write_note(stage: &Stage, target: &[u8], moved: &[Vec<u8>], touched: &[&[u8]]) -> bool {
    use std::io::Write;
    let mut b = q(&[b"stage: ", &stage_base(stage), b"\n"]);
    for n in moved {
        b.extend_from_slice(&q(&[b"moved: ", n.as_slice(), b"\n"]));
    }
    for n in touched {
        b.extend_from_slice(&q(&[b"touched: ", n, b"\n"]));
    }
    let Ok(mut f) = std::fs::File::create(path_of(&note_at(target, std::process::id()))) else {
        return false;
    };
    f.write_all(&b).is_ok() && f.sync_all().is_ok()
}

fn digits(v: &[u8]) -> Option<u32> {
    std::str::from_utf8(v).ok().and_then(|s| s.parse().ok())
}

/// The dead run a landing note names, `init.<pid>.landed`.
fn note_pid(name: &[u8]) -> Option<u32> {
    digits(name.strip_prefix(b"init.")?.strip_suffix(b".landed")?)
}

/// The dead run a stage folder names, `init.<pid>.<n>`.
fn stage_pid(name: &[u8]) -> Option<u32> {
    let rest = name.strip_prefix(b"init.")?;
    let cut = rest.iter().position(|&c| c == b'.')?;
    let (pid, tail) = rest.split_at(cut);
    digits(tail.strip_prefix(b".")?)?;
    digits(pid)
}

/// One top-level name a note may name: no separator and no dot segment, so a note cannot reach
/// outside the drawer.
fn segment_ok(name: &[u8]) -> bool {
    !name.is_empty()
        && name != b"."
        && name != b".."
        && !name.contains(&b'/')
        && !name.contains(&b'\\')
}

/// Settles one dead landing: removes the drawer entries the commit moved, restores the touched
/// target files from the stage's pre-state (or removes one that did not exist), then removes the
/// stage and the note.
fn settle_one(target: &[u8], note: &[u8]) -> bool {
    let body = std::fs::read(path_of(note)).unwrap_or_default();
    let mut stage: Option<Vec<u8>> = None;
    let mut moved: Vec<Vec<u8>> = Vec::new();
    let mut touched: Vec<Vec<u8>> = Vec::new();
    for raw in body.split(|&c| c == b'\n') {
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        if let Some(v) = raw.strip_prefix(b"stage: ") {
            if stage_pid(v).is_some() {
                stage = Some(v.to_vec());
            }
        } else if let Some(v) = raw.strip_prefix(b"moved: ") {
            if segment_ok(v) {
                moved.push(v.to_vec());
            }
        } else if let Some(v) = raw.strip_prefix(b"touched: ") {
            if v == b"AGENTS.md" || v == b"AGENTS.generated.md" || v == b".gitattributes" {
                touched.push(v.to_vec());
            }
        }
    }
    let Some(stage) = stage else {
        let _ = std::fs::remove_file(path_of(note));
        return false;
    };
    let stage_root = q(&[target, b"/.contexture/tmp/", &stage]);
    if !is_dir(&stage_root) {
        let _ = std::fs::remove_file(path_of(note));
        return false;
    }
    let dot = q(&[target, b"/.contexture"]);
    for n in &moved {
        let at = q(&[&dot, b"/", n]);
        if present(&at) {
            if is_dir(&at) {
                let _ = remove_tree(&at);
            } else {
                let _ = std::fs::remove_file(path_of(&at));
            }
        }
    }
    let pre = q(&[&stage_root, b"/pre"]);
    for n in &touched {
        let from = q(&[&pre, b"/", n]);
        let to = q(&[target, b"/", n]);
        if is_file(&from) {
            if std::fs::copy(path_of(&from), path_of(&to)).is_err() {
                return false;
            }
        } else if present(&to) {
            let _ = std::fs::remove_file(path_of(&to));
        }
    }
    let _ = remove_tree(&stage_root);
    let _ = std::fs::remove_file(path_of(note));
    true
}

/// Settles every dead init landing and sweeps every dead init stage under the target's scratch
/// before the fresh-workspace guard reads it. A live run's stage is left alone. The liveness reads
/// the note's or the stage's own time, not only the pid, so a retired pid another process took
/// cannot shelter a dead run.
fn settle_dead(target: &[u8]) {
    let dot = q(&[target, b"/.contexture"]);
    if is_reparse(&dot) || !is_dir(&dot) {
        return;
    }
    let tmp = q(&[&dot, b"/tmp"]);
    if is_reparse(&tmp) || !is_dir(&tmp) {
        return;
    }
    let Some(entries) = names(&tmp) else {
        return;
    };
    for n in &entries {
        if let Some(pid) = note_pid(n) {
            let note = q(&[&tmp, b"/", n]);
            if !alive_since(pid.to_string().as_bytes(), &note) {
                let _ = settle_one(target, &note);
            }
        }
    }
    for n in &entries {
        if let Some(pid) = stage_pid(n) {
            let stage = q(&[&tmp, b"/", n]);
            if !alive_since(pid.to_string().as_bytes(), &stage) {
                let _ = remove_tree(&stage);
            }
        }
    }
}

/// Lands the stage on the target. Every moved entry is tracked so a failure puts the target back,
/// and a landing note is written and synced before the first move so a kill mid-landing is settled
/// by the next init.
fn commit(stage: &Stage, target: &[u8], disp: Disp, lf: &Option<Vec<u8>>) -> Result<(), i32> {
    let agents = q(&[target, b"/AGENTS.md"]);
    let generated = q(&[target, b"/AGENTS.generated.md"]);
    let attrs = q(&[target, b"/.gitattributes"]);
    let saved_agents = save(&agents);
    let saved_generated = save(&generated);
    let saved_attrs = save(&attrs);
    let dot = q(&[target, b"/.contexture"]);
    let note = note_at(target, std::process::id());
    let mut moved: Vec<Vec<u8>> = Vec::new();

    let roll = |moved: &Vec<Vec<u8>>| {
        for m in moved {
            let p = q(&[&dot, b"/", m]);
            if is_dir(&p) {
                let _ = remove_tree(&p);
            } else {
                let _ = std::fs::remove_file(path_of(&p));
            }
        }
        restore(&agents, &saved_agents);
        restore(&generated, &saved_generated);
        restore(&attrs, &saved_attrs);
        let _ = std::fs::remove_file(path_of(&note));
    };

    // the stage listing is the landing's whole content: an unreadable or empty one refuses before
    // any move, so a commit never lands a target drawer with no entries and reports success
    let Some(entries) = names(&stage.drawer) else {
        return Err(2);
    };
    for n in entries {
        if n.first() == Some(&b'.')
            || n == b"tmp"
            || n == b"ctx"
            || n == b"ctx.exe"
            || n == b"catalog"
        {
            continue;
        }
        moved.push(n);
    }
    if moved.is_empty() {
        return Err(2);
    }

    // the target files the commit overwrites; the stage's pre folder keeps the ones that stood,
    // so a settle restores the pre-state and removes what did not exist
    let mut touched: Vec<&[u8]> = vec![b"AGENTS.generated.md"];
    if disp != Disp::Preserve {
        touched.push(b"AGENTS.md");
    }
    if lf.is_some() {
        touched.push(b".gitattributes");
    }
    let pre = q(&[&stage.root, b"/pre"]);
    if !mkdir_p(&pre) {
        return Err(2);
    }
    for n in &touched {
        let from = q(&[target, b"/", n]);
        if present(&from) && std::fs::copy(path_of(&from), path_of(&q(&[&pre, b"/", n]))).is_err() {
            return Err(2);
        }
    }
    if !write_note(stage, target, &moved, &touched) {
        let _ = std::fs::remove_file(path_of(&note));
        return Err(2);
    }

    for n in &moved {
        let from = q(&[&stage.drawer, b"/", n]);
        let to = q(&[&dot, b"/", n]);
        if present(&to) || std::fs::rename(path_of(&from), path_of(&to)).is_err() {
            roll(&moved);
            return Err(2);
        }
    }
    if std::fs::rename(
        path_of(&q(&[&stage.root, b"/AGENTS.generated.md"])),
        path_of(&generated),
    )
    .is_err()
    {
        roll(&moved);
        return Err(2);
    }
    match disp {
        Disp::Install | Disp::Replace => {
            if std::fs::rename(path_of(&q(&[&stage.root, b"/AGENTS.md"])), path_of(&agents))
                .is_err()
            {
                roll(&moved);
                return Err(2);
            }
        }
        Disp::Preserve => {
            let tmp = q(&[&dot, b"/tmp"]);
            let _ = mkdir_p(&tmp);
            if std::fs::rename(
                path_of(&q(&[&stage.root, b"/.contexture/tmp/AGENTS.loader.md"])),
                path_of(&q(&[&tmp, b"/AGENTS.loader.md"])),
            )
            .is_err()
            {
                roll(&moved);
                return Err(2);
            }
        }
    }
    if let Some(body) = lf {
        if std::fs::write(path_of(&attrs), body).is_err() {
            let _ = std::fs::remove_file(path_of(&q(&[&dot, b"/tmp/AGENTS.loader.md"])));
            roll(&moved);
            return Err(2);
        }
    }
    // the landing is complete: the note goes before the stage, so a kill between leaves a stage
    // the next init sweeps and no note claiming a landing
    let _ = std::fs::remove_file(path_of(&note));
    Ok(())
}

fn summary(target: &[u8], disp: Disp, installed: &[Vec<u8>], driver: &[u8], sink: &mut Output) {
    let mut b = q(&[
        b"\nContexture ",
        env!("CARGO_PKG_VERSION").as_bytes(),
        b" installed in ",
        target,
        b"\n",
    ]);
    b.extend_from_slice(&q(&[
        b"  catalog: ",
        &crate::config::official_catalog(),
        b" (the default; ctx extension search lists it)\n",
    ]));
    b.extend_from_slice(b"  law layer: AGENTS.generated.md (composed)\n");
    if installed.is_empty() {
        b.extend_from_slice(
            b"  extensions installed: none (core only; ctx extension search lists the catalogs)\n",
        );
    } else {
        b.extend_from_slice(b"  extensions installed: ");
        for (i, n) in installed.iter().enumerate() {
            if i > 0 {
                b.extend_from_slice(b", ");
            }
            b.extend_from_slice(n);
        }
        b.push(b'\n');
    }
    if !driver.is_empty() {
        b.extend_from_slice(&q(&[
            b"  storage driver: ",
            driver,
            b" (its extension install moved the record)\n",
        ]));
    }
    if disp == Disp::Preserve {
        b.extend_from_slice(b"\nNOTICE: existing AGENTS.md was preserved untouched.\n  Contexture loader was staged at .contexture/tmp/AGENTS.loader.md.\n  Onboarding will migrate your existing rules into AGENTS.workspace.md and swap the loader into AGENTS.md;\n  start a fresh agent session once onboarding closes so the new loader boots on turn 1.\n");
    }
    b.extend_from_slice(b"\nNext steps:\n  1. Prompt your AI agent to finish workspace setup:\n     Guided (new to contexture; plain-English walkthrough, one confirmation, closing orientation):\n       \"Read .contexture/ONBOARDING.md and onboard this workspace in guided mode.\"\n     Fast (already familiar; crisp plan, single confirmation, brief receipt):\n       \"Read .contexture/ONBOARDING.md and onboard this workspace in familiar mode.\"\n  2. Once onboarding closes, start a fresh chat so your agent boots from AGENTS.md on turn 1.\n  3. Inspect or add optional extensions anytime with: ctx extension search\n");
    sink.put(To::Out, &b);
}

pub fn main(_argv0: &OsString, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    {
        let opts = match parse(args) {
            Ok(o) => o,
            Err((rc, msg)) => return line(rc, b"ERR_INVALID_ARGUMENT", &msg, sink),
        };
        if opts.help {
            sink.put(To::Out, HELP);
            return 0;
        }
        let Some(target) = enter(&opts.dir) else {
            return invalid(&q(&[b"target directory does not exist: ", &opts.dir]), sink);
        };
        if let Some(out) = long_path_refusal(b"the target", &target) {
            return invalid(&out, sink);
        }
        let drawer = q(&[&target, b"/.contexture"]);
        if let Some(out) = long_path_refusal(b"the runtime anchor", &anchor::anchor_at(&drawer)) {
            return invalid(&out, sink);
        }
        let stage_probe = q(&[
            &target,
            b"/.contexture/tmp/init.",
            std::process::id().to_string().as_bytes(),
            b".0",
        ]);
        if let Some(out) = long_path_refusal(b"the init stage", &stage_probe) {
            return invalid(&out, sink);
        }
        if !writable(&target) {
            return write_fail(&q(&[b"target directory is not writable: ", &target]), sink);
        }
        if let Some(root) = enclosing(&target) {
            return invalid(
                &q(&[
                    b"cannot initialize ",
                    &target,
                    b": it is inside the contexture drawer at ",
                    &root,
                    b"; initialize a workspace outside it, or the drawer's own root",
                ]),
                sink,
            );
        }
        // a dry run writes nothing, so a dead landing waits for the real run that settles it
        if !opts.dry_run {
            settle_dead(&target);
        }
        if let Some(rc) = own_state(&target, sink) {
            return rc;
        }
        let disp = match disposition(&target) {
            Ok(d) => d,
            Err(e) => return invalid(&e, sink),
        };
        let attrs = q(&[&target, b"/.gitattributes"]);
        let lf = match seed_lf(&attrs) {
            Ok(v) => v,
            Err(1) => {
                return invalid(&q(&[
                    b"the ",
                    &attrs,
                    b" holds the LF block's begin line without its end line; add the end line or remove the begin line, then retry",
                ]), sink)
            }
            Err(_) => {
                return write_fail(&q(&[b"cannot read or write the ", &attrs]), sink)
            }
        };
        if opts.dry_run {
            print_plan(&target, disp, &Ok(lf.clone()), &opts, sink);
            return 0;
        }

        let mut tty = None;
        if !opts.non_interactive && opts.extensions.is_none() {
            match console::open() {
                Some(mut t) => {
                    match pause(&mut t, &target, disp, sink) {
                        Some(true) => tty = Some(t),
                        Some(false) | None => {
                            sink.put(To::Out, b"Installation cancelled.\n");
                            return 0;
                        }
                    }
                }
                None => emit_err(b"ctx init: no interactive terminal; installing core only (pass --non-interactive to silence or --extensions=<list> to install extensions)\n", sink),
            }
        }

        let Some(bin) = machine_bin() else {
            return write_fail(
                b"cannot find the running ctx binary to link the storage core",
                sink,
            );
        };
        let dot_existed = present(&q(&[&target, b"/.contexture"]));
        let Some(stage) = new_stage(&target) else {
            return write_fail(
                &q(&[
                    b"cannot create the init stage under ",
                    &target,
                    b"/.contexture/tmp",
                ]),
                sink,
            );
        };
        console::install(&stage.root);
        let cleanup = |stage: &Stage| {
            let _ = remove_tree(&stage.root);
            if !dot_existed {
                let _ = remove_tree(&q(&[&target, b"/.contexture"]));
            }
        };
        let outcome = (|sink: &mut Output| -> Result<Vec<Vec<u8>>, i32> {
            build(&stage, &target, disp, &bin)?;
            if crate::compose::main(&q(&[&stage.drawer, b"/laws"]), &[], sink) != 0 {
                return Err(1);
            }
            let chosen = match &opts.extensions {
                Some(list) => list.clone(),
                None => match tty.as_mut() {
                    Some(t) => menu(t, &stage.drawer, sink),
                    None => Vec::new(),
                },
            };
            install_extensions(&stage, &chosen, sink)
        })(sink);
        let installed = match outcome {
            Ok(v) => v,
            Err(rc) => {
                cleanup(&stage);
                return if rc == 0 { 1 } else { rc };
            }
        };
        if let Err(rc) = commit(&stage, &target, disp, &lf) {
            cleanup(&stage);
            console::disarm();
            return rc;
        }
        console::disarm();
        let _ = remove_tree(&stage.root); // the landed stage
        let dot = q(&[&target, b"/.contexture"]);
        let driver = if installed
            .iter()
            .any(|n| kind_of(&dot, n).as_slice() == b"driver")
        {
            crate::config::effective_driver(&dot)
        } else {
            Vec::new()
        };
        summary(&target, disp, &installed, &driver, sink);
        0
    }
}

#[cfg(test)]
mod tests {
    use super::{kind_of, lf_block, own_state, seed_lf, settle_dead};
    use ctx_storage::sys::{os_bytes, path_of};
    use std::fs;

    fn dir_at(label: &str) -> std::path::PathBuf {
        let root =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/init-tests");
        let dir = root.join(format!("{}-{label}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).ok();
        dir
    }

    fn at(label: &str) -> Vec<u8> {
        os_bytes(dir_at(label).join("gitattributes").as_os_str())
    }

    #[test]
    fn an_absent_file_gets_the_block_lf() {
        let p = at("absent");
        assert_eq!(seed_lf(&p).ok().flatten(), Some(lf_block(b"\n")));
    }

    #[test]
    fn a_whole_block_is_untouched() {
        let p = at("whole");
        fs::write(path_of(&p), lf_block(b"\n")).ok();
        assert_eq!(seed_lf(&p), Ok(None));
    }

    #[test]
    fn a_half_block_refuses() {
        let p = at("half");
        fs::write(path_of(&p), b"x\n# contexture: begin LF line endings\n").ok();
        assert_eq!(seed_lf(&p), Err(1));
    }

    #[test]
    fn a_crlf_file_gets_the_block_crlf_after_a_separating_newline() {
        let p = at("crlf");
        fs::write(path_of(&p), b"*.txt text\r\n*.bin binary\r\n").ok();
        let got = seed_lf(&p).ok().flatten().unwrap_or_default();
        let mut want = b"*.txt text\r\n*.bin binary\r\n".to_vec();
        want.extend_from_slice(&lf_block(b"\r\n"));
        assert_eq!(got, want);
    }

    #[test]
    fn a_crlf_block_is_recognized_whole() {
        let p = at("crlf-whole");
        fs::write(path_of(&p), lf_block(b"\r\n")).ok();
        assert_eq!(seed_lf(&p), Ok(None));
    }

    #[test]
    fn a_file_without_a_trailing_newline_gets_a_separator() {
        let p = at("no-newline");
        fs::write(path_of(&p), b"*.txt text").ok();
        let got = seed_lf(&p).ok().flatten().unwrap_or_default();
        let mut want = b"*.txt text\n".to_vec();
        want.extend_from_slice(&lf_block(b"\n"));
        assert_eq!(got, want);
    }

    #[test]
    fn a_crlf_manifest_reads_its_kind() {
        let dir = dir_at("kind");
        let ext = dir.join("catalog/x");
        fs::create_dir_all(&ext).ok();
        fs::write(ext.join("manifest"), b"# kind: driver\r\n").ok();
        assert_eq!(
            kind_of(&os_bytes(dir.as_os_str()), b"x"),
            b"driver".to_vec()
        );
    }

    #[test]
    fn an_unreadable_configuration_refuses_a_read_failure() {
        let dir = dir_at("unreadable");
        let dot = dir.join(".contexture");
        fs::create_dir_all(&dot).ok();
        fs::write(dot.join("config"), b"record.format: 1\0\n").ok();
        let mut sink = crate::stream::Output::capture();
        assert_eq!(own_state(&os_bytes(dir.as_os_str()), &mut sink), Some(2));
    }

    #[test]
    fn an_initialized_target_keeps_its_own_answer() {
        let dir = dir_at("initialized");
        let dot = dir.join(".contexture");
        fs::create_dir_all(&dot).ok();
        fs::write(dot.join("config"), b"record.format: 2\n").ok();
        let mut sink = crate::stream::Output::capture();
        assert_eq!(own_state(&os_bytes(dir.as_os_str()), &mut sink), Some(1));
        let err = String::from_utf8_lossy(sink.err_text());
        assert!(
            err.contains("is already initialized (record format 2)"),
            "{err}"
        );
        assert!(!err.contains("inside the contexture drawer"), "{err}");
    }

    #[test]
    fn a_landing_note_settles_a_dead_run() {
        let dir = dir_at("settle");
        let dot = dir.join(".contexture");
        let stage = dot.join("tmp/init.4000000000.0");
        fs::create_dir_all(stage.join("pre")).ok();
        fs::write(stage.join("pre/AGENTS.md"), b"# mine\n").ok();
        fs::write(stage.join("pre/.gitattributes"), b"*.txt text\n").ok();
        fs::create_dir_all(dot.join("laws")).ok();
        fs::write(dot.join("laws/core.md"), b"half landed\n").ok();
        fs::write(dot.join("config"), b"record.format: 1\n").ok();
        fs::write(dot.join("extra"), b"x\n").ok();
        fs::write(
            dir.join("AGENTS.md"),
            b"# contexture v0.0.1: the base loader; old\n",
        )
        .ok();
        fs::write(
            dir.join(".gitattributes"),
            b"# contexture: begin LF line endings\n",
        )
        .ok();
        fs::write(
            dot.join("tmp/init.4000000000.landed"),
            b"stage: init.4000000000.0\nmoved: laws\nmoved: config\nmoved: extra\ntouched: AGENTS.md\ntouched: AGENTS.generated.md\ntouched: .gitattributes\n",
        )
        .ok();
        let target = os_bytes(dir.as_os_str());
        settle_dead(&target);
        assert_eq!(
            fs::read(dir.join("AGENTS.md")).ok(),
            Some(b"# mine\n".to_vec()),
            "the pre-state target file comes back"
        );
        assert_eq!(
            fs::read(dir.join(".gitattributes")).ok(),
            Some(b"*.txt text\n".to_vec()),
            "a pre-existing attribute file is restored byte for byte"
        );
        assert!(!dot.join("laws/core.md").exists(), "a moved entry goes");
        assert!(!dot.join("config").exists(), "a moved entry goes");
        assert!(
            !dot.join("extra").exists(),
            "a moved entry the payload never writes is removed"
        );
        assert!(!stage.exists(), "the dead stage is removed");
        assert!(
            !dot.join("tmp/init.4000000000.landed").exists(),
            "the landing note is removed"
        );
        let mut sink = crate::stream::Output::capture();
        assert_eq!(
            own_state(&target, &mut sink),
            None,
            "the drawer reads fresh after the settle"
        );
    }

    /// A commit over an empty or unreadable stage listing must refuse before any move, so a loader
    /// never lands on a target whose drawer entries are missing.
    #[test]
    fn a_commit_refuses_an_empty_stage_listing() {
        let dir = dir_at("empty-stage");
        let stage_root = dir.join("stage");
        let stage_drawer = stage_root.join(".contexture");
        fs::create_dir_all(&stage_drawer).ok();
        fs::write(stage_root.join("AGENTS.generated.md"), b"layer\n").ok();
        fs::write(stage_root.join("AGENTS.md"), b"loader\n").ok();
        let stage = super::Stage {
            root: os_bytes(stage_root.as_os_str()),
            drawer: os_bytes(stage_drawer.as_os_str()),
        };
        let target = os_bytes(dir.as_os_str());
        assert_eq!(
            super::commit(&stage, &target, super::Disp::Install, &None),
            Err(2)
        );
        assert!(
            !dir.join("AGENTS.md").exists(),
            "no loader lands over an empty drawer"
        );
        assert!(
            stage_root.join("AGENTS.generated.md").exists(),
            "the stage is untouched"
        );
    }

    /// A pid another process took after the note was written must read dead: the liveness check
    /// reads the note's own time, so the dead landing is settled even while the reused pid runs.
    #[cfg(windows)]
    #[test]
    fn a_reused_pid_does_not_shelter_a_dead_landing() {
        use std::time::{Duration, SystemTime};

        let dir = dir_at("reused");
        let dot = dir.join(".contexture");
        let mut child = std::process::Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("the liveness child starts");
        let pid = child.id();
        let stage = dot.join(format!("tmp/init.{pid}.0"));
        fs::create_dir_all(stage.join("pre")).ok();
        fs::write(stage.join("pre/AGENTS.md"), b"# mine\n").ok();
        fs::create_dir_all(dot.join("laws")).ok();
        fs::write(dot.join("laws/core.md"), b"half landed\n").ok();
        let note = dot.join(format!("tmp/init.{pid}.landed"));
        fs::write(
            &note,
            format!("stage: init.{pid}.0\nmoved: laws\ntouched: AGENTS.md\n"),
        )
        .ok();
        let old = SystemTime::now() - Duration::from_secs(10);
        let note_file = fs::File::options()
            .write(true)
            .open(&note)
            .expect("the note opens");
        note_file
            .set_times(fs::FileTimes::new().set_modified(old))
            .expect("the note time is set");
        let target = os_bytes(dir.as_os_str());
        settle_dead(&target);
        let settled = !stage.exists() && !note.exists() && !dot.join("laws").exists();
        let restored = fs::read(dir.join("AGENTS.md")).ok() == Some(b"# mine\n".to_vec());
        let _ = child.kill();
        let _ = child.wait();
        assert!(restored, "the pre-state target file comes back");
        assert!(settled, "the reused pid reads dead by the note's time");
    }
}
