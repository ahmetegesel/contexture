//! ctx init: the fresh-workspace initializer. It previews the workspace and pauses before any
//! write, then writes the machine loader (preserving or replacing an existing AGENTS.md by its
//! disposition), the drawer's core law source and builtin modules, the one absolute runtime link
//! to the machine binary and the seven storage and unit data entries that follow it through
//! relative links, the configuration with the record format and the official catalog, the
//! onboarding text, and the LF block; it composes the law layer and installs the chosen
//! extensions from the catalogs. A failed run leaves no half workspace: the whole workspace is
//! built in a stage under the drawer's scratch and lands only after compose and every selected
//! extension finish.

mod payload;

use std::ffi::OsString;
use std::io::{BufRead, BufReader};

use ctx_storage::sys::{
    copy_tree, dirname, enter, env_bytes, is_dir, is_file, mkdir_p, names, os_bytes, path_of, q,
    remove_tree, searchable, writable,
};

use crate::emit::{err, put, To};
#[cfg(test)]
pub(crate) use crate::lf::lf_block;
pub(crate) use crate::lf::seed_lf;
use crate::listing::Drawer;
use crate::refuse;

/// The record format a workspace initialized by this binary writes.
pub const RECORD_FORMAT: &[u8] = b"1";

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
enum Disp {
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

fn line(rc: i32, code: &[u8], message: &[u8]) -> i32 {
    err(&refuse::line(b"ctx init", Some(code), message));
    rc
}

fn invalid(message: &[u8]) -> i32 {
    line(1, b"ERR_INVALID_ARGUMENT", message)
}

fn write_fail(message: &[u8]) -> i32 {
    line(2, b"ERR_STORAGE_WRITE", message)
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

fn is_symlink(p: &[u8]) -> bool {
    std::fs::symlink_metadata(path_of(p)).is_ok_and(|m| m.file_type().is_symlink())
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

fn shell_era(target: &[u8]) -> i32 {
    line(
        1,
        b"ERR_INVALID_TRANSITION",
        &q(&[
            b"this workspace is a shell-era contexture drawer at ",
            target,
            b"; run ctx migrate to move it to the machine install",
        ]),
    )
}

fn already(target: &[u8], format: &[u8]) -> i32 {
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
    )
}

/// The nearest ancestor (never the target) holding the drawer's configuration file, below the
/// ceiling, through the shared drawer walk.
fn enclosing(target: &[u8]) -> Option<Vec<u8>> {
    let dir = ctx_storage::drawer::locate(&dirname(target))?;
    Some(ctx_storage::drawer::workspace_root(&dir))
}

/// The target's own state: a fresh folder, an initialized drawer, or a shell-era one whose fix is
/// ctx migrate. Only the harness scratch and a planted catalog may sit under .contexture.
fn own_state(target: &[u8]) -> Option<i32> {
    let dot = q(&[target, b"/.contexture"]);
    if is_symlink(&dot) {
        return Some(invalid(&q(&[
            b"the .contexture entry at ",
            target,
            b" is a symbolic link; initialize a folder without one",
        ])));
    }
    if present(&dot) && !is_dir(&dot) {
        return Some(invalid(&q(&[
            b"the .contexture entry at ",
            target,
            b" is not a folder; initialize a fresh workspace",
        ])));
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
                ))
            }
        };
        return Some(match format {
            Some(v) => match integer(&v) {
                Some(0) | None => shell_era(target),
                Some(_) => already(target, &v),
            },
            None => shell_era(target),
        });
    }
    for placed in [&b"/ctx"[..], &b"/ctx.exe"[..]] {
        if present(&q(&[&dot, placed])) {
            return Some(shell_era(target));
        }
    }
    for entry in [&b"laws"[..], &b"storage"[..], &b"extensions"[..]] {
        if present(&q(&[&dot, b"/", entry])) {
            return Some(shell_era(target));
        }
    }
    let tmp = q(&[&dot, b"/tmp"]);
    if present(&tmp) && (is_symlink(&tmp) || !is_dir(&tmp)) {
        return Some(invalid(&q(&[
            b"the .contexture/tmp entry at ",
            target,
            b" is not a directory (a symbolic link or a file); replace it with a directory, then retry",
        ])));
    }
    if is_dir(&dot) {
        for n in names(&dot).unwrap_or_default() {
            if n.first() == Some(&b'.') || n == b"tmp" || n == b"catalog" {
                continue;
            }
            return Some(invalid(&q(&[
                b"not a fresh workspace: .contexture holds '",
                &n,
                b"' at ",
                target,
                b"; move it out or choose another folder, then retry",
            ])));
        }
    }
    if is_dir(&q(&[target, b"/AGENTS.md"])) {
        return Some(invalid(&q(&[
            b"AGENTS.md is a directory in ",
            target,
            b"; remove it or initialize another folder",
        ])));
    }
    for shared in [&b".gitattributes"[..], &b"AGENTS.generated.md"[..]] {
        if is_symlink(&q(&[target, b"/", shared])) {
            return Some(invalid(&q(&[
                b"the ",
                target,
                b"/",
                shared,
                b" is a symbolic link; replace it with a regular file, then retry",
            ])));
        }
    }
    None
}

fn disposition(target: &[u8]) -> Result<Disp, Vec<u8>> {
    let at = q(&[target, b"/AGENTS.md"]);
    if is_symlink(&at) {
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
        None => b"extensions: interactive prompt (core only without a terminal)\n".to_vec(),
    }
}

fn print_plan(target: &[u8], disp: Disp, lf: &Result<Option<Vec<u8>>, u8>, opts: &Opts) {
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
    put(To::Out, &b);
}

struct Tty {
    reader: BufReader<std::fs::File>,
}

fn open_tty() -> Option<Tty> {
    let p = env_bytes("CTX_INSTALL_TTY");
    let p = if p.is_empty() {
        b"/dev/tty".to_vec()
    } else {
        p
    };
    std::fs::File::open(path_of(&p)).ok().map(|f| Tty {
        reader: BufReader::new(f),
    })
}

fn read_answer(tty: &mut Tty) -> Option<Vec<u8>> {
    let mut raw = String::new();
    match tty.reader.read_line(&mut raw) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(
            raw.trim_matches(|c: char| c == ' ' || c == '\t' || c == '\r' || c == '\n')
                .as_bytes()
                .to_vec(),
        ),
    }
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

fn pause(tty: &mut Tty, target: &[u8], disp: Disp) -> Option<bool> {
    let mut b = q(&[b"This will set up contexture in ", target, b".\n"]);
    b.extend_from_slice(&q(&[b"  ", &disp_line(disp, target)]));
    b.extend_from_slice(b"It writes the loader, AGENTS.generated.md, and .contexture/ (law source, builtins, configuration, onboarding, the runtime anchor and its storage links), plus the LF block in .gitattributes; no other project file changes.\n");
    put(To::Out, &b);
    loop {
        put(To::Out, b"Proceed? [Y/n]: ");
        let v = read_answer(tty)?;
        match yes(&v) {
            Some(y) => return Some(y),
            None => put(To::Out, b"Please enter y or n.\n"),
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

fn menu(tty: &mut Tty, drawer: &[u8]) -> Vec<Vec<u8>> {
    let names = catalog_names(drawer);
    if names.is_empty() {
        put(To::Out, b"\nNo local catalog extensions are staged; after init, ctx extension search lists the catalogs and ctx extension install installs a name.\n");
        return Vec::new();
    }
    put(To::Out, b"\nCore is ready now: unit memory, subagent lanes, workflow rhythms, the store, and command compaction need no install.\nOptional extensions add project capabilities; pick below or press Enter for core only.\n\n");
    for (i, n) in names.iter().enumerate() {
        put(
            To::Out,
            &q(&[b"  ", (i + 1).to_string().as_bytes(), b") ", n, b"\n"]),
        );
    }
    put(To::Out, b"\n");
    loop {
        put(To::Out, b"Select extensions to install (names or numbers separated by commas/spaces, or Enter for core only): ");
        let Some(v) = read_answer(tty) else {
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
            put(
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
        put(To::Out, &q(&[b"Install ", &list, b"? [y/N]: "]));
        let Some(a) = read_answer(tty) else {
            return Vec::new();
        };
        if affirmed(&a) {
            return picked;
        }
        put(To::Out, b"Selection cancelled.\n");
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

#[cfg(unix)]
fn link_bin(at: &[u8], target: &[u8]) -> bool {
    std::os::unix::fs::symlink(path_of(target), path_of(at)).is_ok()
}

#[cfg(not(unix))]
fn link_bin(_at: &[u8], _target: &[u8]) -> bool {
    false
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

/// Seeds the machine payload into an existing drawer: the core law source, the builtin modules'
/// files, the storage schema and the onboarding text, and the one absolute runtime anchor with
/// the seven storage and data entries whose relative links follow it. ctx migrate's format 0 step
/// removes the shell era copies first, then reseeds through this one function, so a migrated
/// drawer reads exactly as ctx init writes one.
pub(crate) fn reseed(drawer: &[u8]) -> Result<(), i32> {
    for &(rel, body) in payload::DRAWER {
        if !write_at(drawer, rel, body) {
            return Err(2);
        }
    }
    if !write_at(drawer, b"ONBOARDING.md", payload::ONBOARDING) {
        return Err(2);
    }
    anchor_payload(drawer)
}

/// Writes the drawer's runtime anchor, the one absolute link to the running machine binary, and
/// the seven storage and data entries as links relative to it; a replace run removes an old
/// absolute link or a shell era copy first, so ctx migrate normalizes an existing drawer with the
/// same function ctx init writes a fresh one.
pub(crate) fn anchor_payload(drawer: &[u8]) -> Result<(), i32> {
    let Some(bin) = machine_bin() else {
        return Err(2);
    };
    link_payload(drawer, &bin, true)
}

/// Whether the drawer's runtime is the anchor shape: `.contexture/runtime` an absolute link, and
/// each of the seven entries a link whose target is that entry's own relative path to the anchor.
/// A drawer built before the anchor holds absolute links of its own and reads false, so ctx
/// migrate plans one runtime-anchor step to normalize it.
pub(crate) fn anchored(drawer: &[u8]) -> bool {
    let Ok(anchor) = std::fs::read_link(path_of(&q(&[drawer, b"/", payload::ANCHOR]))) else {
        return false;
    };
    if !anchor.is_absolute() {
        return false;
    }
    payload::LINKS.iter().all(|&(rel, _, target)| {
        std::fs::read_link(path_of(&q(&[drawer, b"/", rel])))
            .is_ok_and(|t| os_bytes(t.as_os_str()) == target)
    })
}

/// Whether the drawer carries a link layout at all: its anchor or one of the seven entries is a
/// symbolic link. A runtime of plain files (a copied binary the build or a hand copy placed) runs
/// as it stands and is left alone; only a link layout that is not the anchor shape normalizes.
pub(crate) fn link_shaped(drawer: &[u8]) -> bool {
    let is_link = |at: &[u8]| {
        std::fs::symlink_metadata(path_of(at)).is_ok_and(|m| m.file_type().is_symlink())
    };
    is_link(&q(&[drawer, b"/", payload::ANCHOR]))
        || payload::LINKS
            .iter()
            .any(|&(rel, _, _)| is_link(&q(&[drawer, b"/", rel])))
}

/// The refusal line `ctx migrate` prints when a current drawer's runtime anchor names no runnable
/// binary while the seven entries are the product's own relative links: only the anchor is wrong,
/// so the one re-point is the whole fix. None in every other state (a copied runtime, a working
/// anchor, or entries that are not the product's links): those are not the anchor's fault.
pub(crate) fn anchor_repair_line(drawer: &[u8]) -> Option<Vec<u8>> {
    let links_ok = payload::LINKS.iter().all(|&(rel, _, target)| {
        std::fs::read_link(path_of(&q(&[drawer, b"/", rel])))
            .is_ok_and(|t| os_bytes(t.as_os_str()) == target)
    });
    if !links_ok {
        return None;
    }
    let anchor = q(&[drawer, b"/", payload::ANCHOR]);
    let usable = std::fs::read_link(path_of(&anchor))
        .ok()
        .map(|t| os_bytes(t.as_os_str()))
        .is_some_and(|t| !t.is_empty() && searchable(&t));
    if usable {
        return None;
    }
    Some(b"the drawer's runtime anchor names no runnable binary, and the seven storage and data entries are links through it, so nothing reads the drawer until it names one: re-point it at this ctx (ln -sfn \"$(command -v ctx)\" .contexture/runtime), then retry".to_vec())
}

/// The anchor and the seven storage and data links under a drawer or a stage: the anchor is the
/// one absolute link to the machine binary, each entry a relative link to it; a replace run
/// removes an entry the shell era payload had there first.
fn link_payload(drawer: &[u8], bin: &[u8], replace: bool) -> Result<(), i32> {
    let anchor = q(&[drawer, b"/", payload::ANCHOR]);
    if replace {
        let _ = remove_tree(&anchor);
    }
    if std::fs::symlink_metadata(path_of(&anchor)).is_ok() || !link_bin(&anchor, bin) {
        return Err(2);
    }
    for &(rel, _, target) in payload::LINKS {
        let at = q(&[drawer, b"/", rel]);
        let Some(parent) = at
            .iter()
            .rposition(|&c| c == b'/')
            .map(|i| at[..i].to_vec())
        else {
            return Err(2);
        };
        if !mkdir_p(&parent) && !is_dir(&parent) {
            return Err(2);
        }
        if replace {
            let _ = remove_tree(&at);
            if !link_bin(&at, target) {
                return Err(2);
            }
        } else if std::fs::symlink_metadata(path_of(&at)).is_ok() || !link_bin(&at, target) {
            return Err(2);
        }
    }
    Ok(())
}

fn build(stage: &Stage, target: &[u8], disp: Disp, bin: &[u8]) -> Result<(), i32> {
    for &(rel, body) in payload::DRAWER {
        if !write_at(&stage.drawer, rel, body) {
            return Err(2);
        }
    }
    if !write_at(&stage.drawer, b"ONBOARDING.md", payload::ONBOARDING) {
        return Err(2);
    }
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
    link_payload(&stage.drawer, bin, false)?;
    let stage_ctx = q(&[&stage.drawer, b"/ctx"]);
    if !link_bin(&stage_ctx, bin) {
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

fn install_extensions(stage: &Stage, names: &[Vec<u8>]) -> Result<Vec<Vec<u8>>, i32> {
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
    let mut done = Vec::new();
    for n in drivers {
        let rc = crate::package::verbs::main(&d, &[b"install".to_vec(), n.clone()]);
        if rc != 0 {
            err(&q(&[
                b"ctx init: error: extension install failed for '",
                &n,
                b"'; the workspace was not written (rc ",
                rc.to_string().as_bytes(),
                b")\n",
            ]));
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

/// Lands the stage on the target. Every moved entry is tracked so a failure puts the target back.
fn commit(stage: &Stage, target: &[u8], disp: Disp, lf: &Option<Vec<u8>>) -> Result<(), i32> {
    let agents = q(&[target, b"/AGENTS.md"]);
    let generated = q(&[target, b"/AGENTS.generated.md"]);
    let attrs = q(&[target, b"/.gitattributes"]);
    let saved_agents = save(&agents);
    let saved_generated = save(&generated);
    let saved_attrs = save(&attrs);
    let dot = q(&[target, b"/.contexture"]);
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
    };

    for n in names(&stage.drawer).unwrap_or_default() {
        if n.first() == Some(&b'.') || n == b"tmp" || n == b"ctx" || n == b"catalog" {
            continue;
        }
        let from = q(&[&stage.drawer, b"/", &n]);
        let to = q(&[&dot, b"/", &n]);
        if present(&to) || std::fs::rename(path_of(&from), path_of(&to)).is_err() {
            roll(&moved);
            return Err(2);
        }
        moved.push(n);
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
    Ok(())
}

fn summary(target: &[u8], disp: Disp, installed: &[Vec<u8>], driver: &[u8]) {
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
    put(To::Out, &b);
}

pub fn main(_argv0: &OsString, args: &[Vec<u8>]) -> i32 {
    // Dead under this module's cfg(unix) declaration, kept in step on purpose: if init.rs is ever
    // built on Windows, this arm is the refusal, so it must not resurrect the old promise.
    #[cfg(not(unix))]
    {
        return line(
            1,
            b"ERR_CAPABILITY_UNSUPPORTED",
            b"ctx init on Windows is the Windows workspace follow-up after v0.91.0; v0.91.0 ships the machine installer and the hosted suite",
        );
    }
    #[cfg(unix)]
    {
        let opts = match parse(args) {
            Ok(o) => o,
            Err((rc, msg)) => return line(rc, b"ERR_INVALID_ARGUMENT", &msg),
        };
        if opts.help {
            put(To::Out, HELP);
            return 0;
        }
        let Some(target) = enter(&opts.dir) else {
            return invalid(&q(&[b"target directory does not exist: ", &opts.dir]));
        };
        if !writable(&target) {
            return write_fail(&q(&[b"target directory is not writable: ", &target]));
        }
        if let Some(rc) = own_state(&target) {
            return rc;
        }
        if let Some(root) = enclosing(&target) {
            return invalid(&q(&[
                b"cannot initialize ",
                &target,
                b": it is inside the contexture drawer at ",
                &root,
                b"; initialize a workspace outside it, or the drawer's own root",
            ]));
        }
        let disp = match disposition(&target) {
            Ok(d) => d,
            Err(e) => return invalid(&e),
        };
        let attrs = q(&[&target, b"/.gitattributes"]);
        let lf = match seed_lf(&attrs) {
            Ok(v) => v,
            Err(1) => {
                return invalid(&q(&[
                    b"the ",
                    &attrs,
                    b" holds the LF block's begin line without its end line; add the end line or remove the begin line, then retry",
                ]))
            }
            Err(_) => {
                return write_fail(&q(&[b"cannot read or write the ", &attrs]))
            }
        };
        if opts.dry_run {
            print_plan(&target, disp, &Ok(lf.clone()), &opts);
            return 0;
        }

        let mut tty = None;
        if !opts.non_interactive && opts.extensions.is_none() {
            match open_tty() {
                Some(mut t) => {
                    match pause(&mut t, &target, disp) {
                        Some(true) => tty = Some(t),
                        Some(false) | None => {
                            put(To::Out, b"Installation cancelled.\n");
                            return 0;
                        }
                    }
                }
                None => err(b"ctx init: no interactive terminal; installing core only (pass --non-interactive to silence or --extensions=<list> to install extensions)\n"),
            }
        }

        let Some(bin) = machine_bin() else {
            return write_fail(b"cannot find the running ctx binary to link the storage core");
        };
        let dot_existed = present(&q(&[&target, b"/.contexture"]));
        let Some(stage) = new_stage(&target) else {
            return write_fail(&q(&[
                b"cannot create the init stage under ",
                &target,
                b"/.contexture/tmp",
            ]));
        };
        let cleanup = |stage: &Stage| {
            let _ = remove_tree(&stage.root);
            if !dot_existed {
                let _ = remove_tree(&q(&[&target, b"/.contexture"]));
            }
        };
        let outcome = (|| -> Result<Vec<Vec<u8>>, i32> {
            build(&stage, &target, disp, &bin)?;
            if crate::compose::main(&q(&[&stage.drawer, b"/laws"]), &[]) != 0 {
                return Err(1);
            }
            let chosen = match &opts.extensions {
                Some(list) => list.clone(),
                None => match tty.as_mut() {
                    Some(t) => menu(t, &stage.drawer),
                    None => Vec::new(),
                },
            };
            install_extensions(&stage, &chosen)
        })();
        let installed = match outcome {
            Ok(v) => v,
            Err(rc) => {
                cleanup(&stage);
                return if rc == 0 { 1 } else { rc };
            }
        };
        if let Err(rc) = commit(&stage, &target, disp, &lf) {
            cleanup(&stage);
            return rc;
        }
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
        summary(&target, disp, &installed, &driver);
        0
    }
}

#[cfg(test)]
mod tests {
    use super::{kind_of, lf_block, own_state, seed_lf};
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
        assert_eq!(own_state(&os_bytes(dir.as_os_str())), Some(2));
    }
}
