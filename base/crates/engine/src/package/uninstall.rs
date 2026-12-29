//! extension-uninstall <extension-root|extension-name>: the extension overlay remover behind ctx
//! extension uninstall, run on the human's go at the act. The data answer comes first (keep or
//! delete, given, asked at a terminal, or refused naming both flags); then the stashed extension
//! uninstall hook, each module part hook (its own module's tag and folder), a configured
//! driver's record moved back into posix, the answer acted on, the recorded files removed (a
//! changed one preserved), the record, and the compose. An extension not installed whose data an
//! uninstall kept takes the same answer (docs/modules.md, docs/the-engine.md).

use std::ffi::OsString;
use std::process::Command;

use ctx_storage::drawer::under;
use ctx_storage::sys::{
    dirname, enter, env_bytes, exists, is_dir, is_file, is_root, mkdir_p, os_bytes, path_of,
    placed, q, remove_tree, searchable, writable,
};

use super::driver::{carried, cp_p, first, holding, slurp, Counts, Dl};
use super::rhythm_records;
use super::settle::{self, Act};
use super::{
    check, cksum_of, die, foreground, held, ignore_signals, keys_text, mode_of, part_command,
    rec_file, say, test_stop, Out, Rec, Stop, S,
};
use crate::config::writer::{apply, Mode};
use crate::store_verbs::declaration;
use crate::store_verbs::wire as swire;
use crate::stream::Output;
use ctx_record::store::Store;

const L: &[u8] = b"extension-uninstall";

/// The one line a driver extension's uninstall refuses with while driver extensions are off
/// until the storage move is reworked: at record format 2 and above, before the storage moving
/// freeze is taken; None at format 1 and below, where the format 1 gate refuses uninstall first.
pub(crate) fn driver_uninstall_off(format: u64) -> Option<&'static [u8]> {
    if format >= 2 {
        Some(b"driver extensions are off until the storage move is reworked; no record move back at format 2, nothing removed, no freeze taken (ERR_INVALID_TRANSITION)")
    } else {
        None
    }
}

/// One namespace of the extension's data: its name, its module's original name, whether an
/// installed module or kept data holds it, and its key count.
struct Ns {
    ns: Vec<u8>,
    orig: Vec<u8>,
    kept: bool,
    n: Vec<u8>,
}

/// One live container the extension owns: its installed name, the name its manifest line gives
/// it, and the records it holds (unknown when the count fails).
#[derive(Clone)]
struct Cons {
    name: Vec<u8>,
    orig: Vec<u8>,
    n: Vec<u8>,
}

/// The record count's words for a container line: '1 record', 'N records', 'an unknown
/// number of records'.
fn records_text(n: &[u8]) -> Vec<u8> {
    match n {
        b"unknown" => b"an unknown number of records".to_vec(),
        b"1" => b"1 record".to_vec(),
        _ => q(&[n, b" records"]),
    }
}

#[derive(Default)]
struct Un {
    ws: Vec<u8>,
    ctx_bin: Vec<u8>,
    ext: Vec<u8>,
    state_root: Vec<u8>,
    state_file: Vec<u8>,
    stash: Vec<u8>,
    kept_root: Vec<u8>,
    pkg_root: Vec<u8>,
    pkg: Vec<u8>,
    scratch: Vec<u8>,
    installed: bool,
    record: Vec<Rec>,
    /// the live containers the extension owns, answered for with the data
    cons: Vec<Cons>,
    /// the record's container lines with no live declaration: absent, answered for by the
    /// record's own removal
    absent: Vec<Vec<u8>>,
    /// each namespace's shipped module declaration keys (`_decl/...`), read before the module
    /// folder goes or from the kept manifest for a kept namespace
    decl_keys: Vec<(Vec<u8>, Vec<Vec<u8>>)>,
    version: Vec<u8>,
    driver: Vec<u8>,
    dl: Option<Dl>,
    mode: &'static [u8],
    phase: &'static [u8],
    part: Vec<u8>,
    old_counts: Counts,
    outcome: Vec<u8>,
    stage: Vec<u8>,
    note: Option<settle::Note>,
}

pub fn main(root: &[u8], app: &crate::inputs::App, args: &[OsString], sink: &mut Output) -> i32 {
    super::traps();
    let mut u = Un::default();
    let rc = match u.run(root, app, args, sink) {
        Ok(()) => 0,
        Err(Stop::Exit(rc)) => rc,
        Err(Stop::Sig(c)) => u.on_sig(c, sink),
    };
    super::cleanup();
    rc
}

impl Un {
    fn dl(&mut self) -> &mut Dl {
        self.dl
            .get_or_insert_with(|| Dl::new(b"", L, b"", b"", b"", b"", b""))
    }

    /// The origin record of kept data: the package, the version that kept it, the module's kept
    /// and original names, and the data format the install record held for it, so a later
    /// install restores that number and ctx migrate sees the rise and runs the upgrade hook. An
    /// install record without a format line leaves the origin without one.
    fn kept_origin_text(&self, ns: &[u8], orig: &[u8], format: Option<&[u8]>) -> Vec<u8> {
        let mut origin = q(&[
            b"package ",
            &self.pkg,
            b"\nversion ",
            &self.version,
            b"\nmodule ",
            ns,
            b" ",
            orig,
            b"\n",
        ]);
        if let Some(n) = format {
            origin.extend_from_slice(&q(&[b"data-format ", ns, b" ", n, b"\n"]));
        }
        origin
    }

    /// The extension's kept data: (namespace, original module name) per kept declaration whose
    /// origin names the extension.
    fn own_kept(&self) -> Vec<(Vec<u8>, Vec<u8>)> {
        if !is_dir(&self.kept_root) {
            return Vec::new();
        }
        let mut v = Vec::new();
        for k in ctx_storage::sys::glob_names(&self.kept_root, b"origin") {
            let o = q(&[&self.kept_root, b"/", &k, b"/origin"]);
            if !is_file(&o) {
                continue;
            }
            let (pk, m) = super::origin(&rec_file(&o), &k);
            if pk == self.pkg && !m.is_empty() {
                v.push((k, m));
            }
        }
        v
    }

    fn clear_cmd(&self, verb: &[u8], ns: &[u8]) -> (Command, Command) {
        let bin = placed(&under(&self.ws, b".contexture/storage/scripts/store-clear"));
        let make = || {
            let mut c = Command::new(path_of(&bin));
            c.arg(path_of(verb))
                .arg(path_of(ns))
                .env("CTX_ROOT", path_of(&self.ws));
            c
        };
        (make(), make())
    }

    /// The live container declarations the extension owns: the store's owner line is the key,
    /// so a container whose record line an update dropped is still answered for.
    fn owned_names(&self, app: &crate::inputs::App, sink: &mut Output) -> S<Vec<Vec<u8>>> {
        let store = Store::open(&app.opened, &app.edge, swire::NS);
        declaration::owned_live(&store, &self.pkg, L, sink).map_err(Stop::Exit)
    }

    /// The live owned containers with their record counts and the original name the record's
    /// line gives them (the installed name when no line holds).
    fn cons(&self, app: &crate::inputs::App, owned: &[Vec<u8>], sink: &mut Output) -> S<Vec<Cons>> {
        let store = Store::open(&app.opened, &app.edge, swire::NS);
        let mut v = Vec::new();
        for name in owned {
            let orig = self
                .record
                .iter()
                .rev()
                .find(|r| r.f.len() == 3 && r.f[0] == b"container" && r.f[1] == *name)
                .map(|r| r.f[2].clone())
                .unwrap_or_else(|| name.clone());
            let n = match declaration::count(&store, name, L, sink) {
                Ok(n) => n.to_string().into_bytes(),
                Err(_) => b"unknown".to_vec(),
            };
            v.push(Cons {
                name: name.clone(),
                orig,
                n,
            });
        }
        Ok(v)
    }

    /// The record's container lines with no live owned declaration: absent, so no question and
    /// no act, and the record's own removal answers for the line.
    fn absent_recorded(&self, owned: &[Vec<u8>]) -> S<Vec<Vec<u8>>> {
        let mut v = Vec::new();
        for r in &self.record {
            if r.f.len() != 3 || r.f[0] != b"container" {
                continue;
            }
            if !owned.iter().any(|n| *n == r.f[1]) {
                v.push(q(&[&r.f[1], b" ", &r.f[2]]));
            }
        }
        Ok(v)
    }

    /// Drop one live owned container through the private entry: every record removed, the
    /// declaration kept dropped with its ids retired.
    fn drop_cons(&mut self, name: &[u8], sink: &mut Output) -> S<()> {
        let mut drop_cmd = Command::new(path_of(&self.ctx_bin));
        drop_cmd
            .arg("_store")
            .arg("drop")
            .arg(path_of(name))
            .arg(path_of(&self.pkg))
            .arg(path_of(&swire::cat(&[
                b"--why=",
                declaration::UNINSTALL_DROP_REASON,
            ])))
            .current_dir(path_of(&self.ws))
            .env("CTX_ROOT", path_of(&self.ws))
            .env("CTX_EXTENSION_INSTALL", path_of(&self.pkg))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped());
        let out = match super::spawn(&mut drop_cmd) {
            Ok(child) => child.wait_with_output(),
            Err(_) => {
                return Err(die(
                    L,
                    2,
                    &q(&[b"cannot start dropping the container '", name, b"'"]),
                    sink,
                ))
            }
        };
        let out = match out {
            Ok(o) => o,
            Err(_) => {
                return Err(die(
                    L,
                    2,
                    &q(&[b"cannot read the container drop answer of '", name, b"'"]),
                    sink,
                ))
            }
        };
        if !out.status.success() {
            let first = out
                .stderr
                .split(|&b| b == b'\n')
                .find(|l| !l.is_empty())
                .unwrap_or(b"refused");
            return Err(die(
                L,
                2,
                &q(&[
                    b"the container '",
                    name,
                    b"' cannot be dropped: ",
                    first,
                    b"; run the uninstall again to finish",
                ]),
                sink,
            ));
        }
        Ok(())
    }

    fn scr(&self, name: &[u8]) -> Vec<u8> {
        q(&[&self.scratch, b"/", name])
    }

    fn run(
        &mut self,
        root: &[u8],
        app: &crate::inputs::App,
        args: &[OsString],
        sink: &mut Output,
    ) -> S<()> {
        let [arg] = args else {
            say(
                L,
                b"usage: extension-uninstall <extension-root|extension-name>",
                sink,
            );
            return Err(Stop::Exit(1));
        };
        let arg = os_bytes(arg);
        if is_dir(&arg) {
            self.pkg_root =
                enter(&arg).ok_or_else(|| die(L, 2, &q(&[b"cannot resolve ", &arg]), sink))?;
            self.pkg = self
                .pkg_root
                .rsplit(|&c| c == b'/')
                .next()
                .unwrap_or_default()
                .to_vec();
        } else {
            self.pkg = arg;
        }
        let p = &self.pkg;
        if p.is_empty()
            || p[0] == b'.'
            || !p
                .iter()
                .all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        {
            return Err(die(
                L,
                1,
                &q(&[
                    b"malformed extension name '",
                    p,
                    b"' (letters, digits, dot, underscore, hyphen; not starting with a dot)",
                ]),
                sink,
            ));
        }
        let answer0 = env_bytes("CTX_PACKAGE_DATA");
        if !matches!(answer0.as_slice(), b"" | b"keep" | b"delete") {
            return Err(die(
                L,
                1,
                &q(&[b"malformed data answer '", &answer0, b"' (keep or delete)"]),
                sink,
            ));
        }
        self.ws = enter(root)
            .ok_or_else(|| die(L, 2, &q(&[b"cannot enter workspace root: ", root]), sink))?;
        // the drawer entry when present, else the running binary: a machine workspace keeps no
        // runtime copy in the drawer
        self.ctx_bin = app.ctx_bin.clone();
        self.ext = under(&self.ws, b".contexture/extensions");
        self.state_root = q(&[&self.ext, b"/.state"]);
        self.state_file = q(&[&self.state_root, b"/", &self.pkg, b".files"]);
        self.stash = q(&[&self.state_root, b"/", &self.pkg, b".uninstall"]);
        self.kept_root = q(&[&self.state_root, b"/retained"]);
        settle::settle(
            &self.ws,
            app,
            &self.state_root,
            &self.pkg,
            L,
            b"uninstall",
            sink,
        )?;
        self.installed = is_file(&self.state_file);
        let owned = self.owned_names(app, sink)?;
        if !self.installed {
            if self.own_kept().is_empty() && owned.is_empty() {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"extension '",
                        &self.pkg,
                        b"' is not installed; check the name or install it first",
                    ]),
                    sink,
                ));
            }
        } else {
            if !(writable(&self.state_root) && searchable(&self.state_root)) {
                return Err(die(L, 2, b"the install record area is not writable (nothing removed); make it writable, then retry", sink));
            }
            if !(writable(&self.ext) && searchable(&self.ext)) {
                return Err(die(
                    L,
                    2,
                    b"the extension root is not writable (nothing removed); make it writable, then retry",
                 sink));
            }
        }
        self.scratch = super::install::scratch(&self.ws, b"pkg-uninstall.")
            .ok_or_else(|| die(L, 2, b"cannot create a scratch folder", sink))?;
        super::hold_scratch(&self.scratch);
        self.phase = b"pre";
        if self.installed {
            self.record = rec_file(&self.state_file);
            self.version = self
                .record
                .iter()
                .find(|r| r.f.first().is_some_and(|f| f == b"version"))
                .and_then(|r| r.f.get(1).cloned())
                .unwrap_or_default();
        }
        self.cons = self.cons(app, &owned, sink)?;
        self.absent = self.absent_recorded(&owned)?;
        check()?;
        let counts = self.data(sink)?;
        self.decl_keys = self.collect_decl_keys(&counts);
        let mut held: Vec<Vec<u8>> = counts
            .iter()
            .filter(|c| c.n != b"0" || !self.decl_keys_of(&c.ns).is_empty())
            .map(|c| q(&[&c.ns, b" (", &keys_text(&c.n), b")"]))
            .collect();
        for c in &self.cons {
            held.push(q(&[
                b"container ",
                &c.name,
                b" (",
                &records_text(&c.n),
                b")",
            ]));
        }
        let held_text = held.join(&b", "[..]);
        let mut answer = answer0;
        if answer.is_empty() && !held_text.is_empty() {
            let subject = if self.installed {
                q(&[
                    b"uninstalling '",
                    &self.pkg,
                    b"' leaves its data: ",
                    &held_text,
                ])
            } else {
                q(&[
                    b"'",
                    &self.pkg,
                    b"' is not installed and keeps its data: ",
                    &held_text,
                ])
            };
            answer = crate::config::answer::choose(
                L,
                &subject,
                b"keep",
                b"--keep-data",
                b"delete",
                b"--delete-data",
                sink,
            )
            .map_err(Stop::Exit)?;
        }
        let kind = if self.installed {
            super::first2(&self.record, b"kind")
        } else {
            Vec::new()
        };
        if kind == b"driver" {
            self.driver_pre(sink)?;
        }
        check()?;
        if !self.installed {
            return self.not_installed(app, &answer, &counts, sink);
        }
        if is_file(&self.stash) && !super::migrating() {
            let rc = foreground(
                part_command(&self.stash, false, &|c: &mut Command| {
                    self.hook_env(c, None)
                }),
                true,
                sink,
            );
            check()?;
            if rc != 0 {
                return Err(die(
                    L,
                    2,
                    &q(&[
                        b"the '",
                        &self.pkg,
                        b"' extension's uninstall hook failed (rc ",
                        rc.to_string().as_bytes(),
                        b"); nothing removed",
                    ]),
                    sink,
                ));
            }
        }
        let mut hooks: Vec<Vec<u8>> = self
            .record
            .iter()
            .filter(|r| r.f.first().is_some_and(|w| w == b"module"))
            .filter_map(|r| r.f.get(1).cloned())
            .collect();
        hooks.sort();
        hooks.dedup();
        for m in hooks.into_iter().filter(|m| !m.is_empty()) {
            if super::migrating() {
                // ctx migrate's format 0 step uninstalls an unmet extension without its old
                // module hooks; the data answer and the record move as usual
                continue;
            }
            let md = q(&[&self.ext, b"/modules/", &m]);
            for h in crate::program::lifecycle(&md, b"uninstall") {
                let rc = crate::program::run_sink(
                    &md,
                    &h.program,
                    &h.args,
                    true,
                    &|c: &mut Command| self.hook_env(c, Some(&m)),
                    sink,
                );
                check()?;
                if rc != 0 {
                    return Err(die(
                        L,
                        2,
                        &q(&[
                            b"the '",
                            &m,
                            b"' module's uninstall hook failed (rc ",
                            rc.to_string().as_bytes(),
                            b"); nothing removed",
                        ]),
                        sink,
                    ));
                }
            }
        }
        match self.mode {
            b"out" => {
                self.move_back(sink)?;
                self.finish_out(sink)?;
                self.phase = b"done";
            }
            b"idle" => {
                if holding(&self.old_counts).is_empty() {
                    self.settings_unset(sink);
                } else {
                    self.finish_out(sink)?;
                }
            }
            _ => {}
        }
        check()?;
        self.make_note(&answer, &counts, sink)?;
        let kept_data = self.act(&answer, &counts, sink)?;
        self.remove(app, &kept_data, sink)?;
        Ok(())
    }

    /// The data namespaces: each installed module whose data file the record lists and the
    /// folder holds, then the extension's kept data; each with its key count through the
    /// configured driver, unknown when the count fails.
    fn data(&mut self, sink: &mut Output) -> S<Vec<Ns>> {
        let mut rows: Vec<(Vec<u8>, Vec<u8>, bool)> = Vec::new();
        if self.installed {
            let mut orig: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
            let mut d: Vec<Vec<u8>> = Vec::new();
            for r in &self.record {
                if r.f.len() == 3 && r.f[0] == b"module" {
                    orig.retain(|(k, _)| k != &r.f[1]);
                    orig.push((r.f[1].clone(), r.f[2].clone()));
                } else if r.f.len() >= 4 && r.f[0] == b"file" {
                    let a: Vec<&[u8]> = r.f[3].split(|&c| c == b'/').collect();
                    if a.len() == 5
                        && a[0] == b".contexture"
                        && a[1] == b"extensions"
                        && a[2] == b"modules"
                        && a[4] == b"data"
                    {
                        d.push(a[3].to_vec());
                    }
                }
            }
            d.sort();
            d.dedup();
            for m in d {
                let o = orig
                    .iter()
                    .find(|(k, _)| *k == m)
                    .map(|(_, o)| o.clone())
                    .unwrap_or_else(|| m.clone());
                if is_file(&q(&[&self.ext, b"/modules/", &m, b"/data"])) {
                    rows.push((m, o, false));
                }
            }
        }
        let mut kept: Vec<(Vec<u8>, Vec<u8>)> = self
            .own_kept()
            .into_iter()
            .filter(|(k, _)| !rows.iter().any(|(n, _, _)| n == k))
            .collect();
        kept.sort_by(|a, b| {
            q(&[&a.0, b" ", &a.1, b" kept"]).cmp(&q(&[&b.0, b" ", &b.1, b" kept"]))
        });
        rows.extend(kept.into_iter().map(|(k, m)| (k, m, true)));
        let mut v = Vec::new();
        for (ns, orig, kept) in rows {
            let rc = held(
                self.clear_cmd(b"count", &ns),
                Out::Files(&self.scr(b"count.out"), &self.scr(b"count.err")),
                &self.scratch,
                sink,
            )?;
            let n = slurp(&self.scr(b"count.out"));
            v.push(Ns {
                ns,
                orig,
                kept,
                n: if rc == 0 && !n.is_empty() {
                    n
                } else {
                    b"unknown".to_vec()
                },
            });
        }
        Ok(v)
    }

    /// The declaration keys each namespace's module shipped: from its installed declarations
    /// folder, or from the kept manifest an earlier keep uninstall staged beside the kept data.
    fn collect_decl_keys(&self, counts: &[Ns]) -> Vec<(Vec<u8>, Vec<Vec<u8>>)> {
        let mut out = Vec::new();
        for c in counts {
            let mut keys: Vec<Vec<u8>> = Vec::new();
            if c.kept {
                let man = q(&[&self.kept_root, b"/", &c.ns, b"/declarations"]);
                if let Ok(bytes) = std::fs::read(path_of(&man)) {
                    for raw in bytes.split(|&b| b == b'\n') {
                        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
                        if !line.is_empty() && !keys.iter().any(|k| k == line) {
                            keys.push(line.to_vec());
                        }
                    }
                }
            } else {
                let dir = q(&[&self.ext, b"/modules/", &c.ns]);
                keys = rhythm_records::module_declaration_keys(&dir, &c.ns);
            }
            keys.sort();
            keys.dedup();
            out.push((c.ns.clone(), keys));
        }
        out
    }

    fn decl_keys_of(&self, ns: &[u8]) -> Vec<Vec<u8>> {
        self.decl_keys
            .iter()
            .find(|(n, _)| n == ns)
            .map(|(_, k)| k.clone())
            .unwrap_or_default()
    }

    /// Remove a namespace's shipped declaration records on the record path, untraced, when the
    /// uninstall deletes its data; an absent record is already done.
    fn delete_decls(&self, app: &crate::inputs::App, ns: &[u8], sink: &mut Output) -> S<()> {
        let keys = self.decl_keys_of(ns);
        if keys.is_empty() {
            return Ok(());
        }
        let store = Store::open(&app.opened, &app.edge, ns);
        for key in keys {
            if let Err(f) = rhythm_records::delete_if_present(&store, &key) {
                let first = f
                    .stderr
                    .split(|&b| b == b'\n')
                    .next()
                    .unwrap_or(b"refused")
                    .to_vec();
                return Err(die(
                    L,
                    2,
                    &q(&[
                        b"deleting the data of '",
                        ns,
                        b"' stopped: its declaration record cannot be removed (",
                        &first,
                        b"); run the uninstall again to finish",
                    ]),
                    sink,
                ));
            }
        }
        Ok(())
    }

    fn not_installed(
        &mut self,
        app: &crate::inputs::App,
        answer: &[u8],
        counts: &[Ns],
        sink: &mut Output,
    ) -> S<()> {
        if let Err(f) = rhythm_records::remove_extension_rhythms(app, &self.pkg) {
            let first = f
                .stderr
                .split(|&b| b == b'\n')
                .next()
                .unwrap_or(b"refused")
                .to_vec();
            return Err(die(
                L,
                2,
                &q(&[
                    b"the rhythm records of '",
                    &self.pkg,
                    b"' cannot be removed (",
                    &first,
                    b"); run the uninstall again to finish",
                ]),
                sink,
            ));
        }
        if answer == b"delete" {
            if !(writable(&self.kept_root) && searchable(&self.kept_root)) {
                return Err(die(
                    L,
                    2,
                    b"the kept data declarations are not writable (nothing deleted)",
                    sink,
                ));
            }
            for c in counts {
                self.delete_ns(app, &c.ns, true, false, sink)?;
            }
            let cons = self.cons.clone();
            for c in cons {
                self.drop_cons(&c.name, sink)?;
                self.outcome.extend_from_slice(&q(&[
                    b"extension-uninstall: deleted the container '",
                    &c.orig,
                    b"' (",
                    &records_text(&c.n),
                    b")\n",
                ]));
            }
            let _ = std::fs::remove_dir(path_of(&self.kept_root));
            let _ = std::fs::remove_dir(path_of(&self.state_root));
            super::answer(&self.outcome, sink);
            super::answer(
                &q(&[
                    b"extension-uninstall: deleted the kept data of '",
                    &self.pkg,
                    b"', which is not installed\n",
                ]),
                sink,
            );
            return Ok(());
        }
        for c in counts {
            super::answer(
                &q(&[
                    b"extension-uninstall: kept the data of ",
                    &c.ns,
                    b" (",
                    &keys_text(&c.n),
                    b"); install ",
                    &self.pkg,
                    b" again to use it\n",
                ]),
                sink,
            );
        }
        for c in &self.cons {
            super::answer(
                &q(&[
                    b"extension-uninstall: kept the container '",
                    &c.orig,
                    b"' (",
                    &records_text(&c.n),
                    b"); it stays owned by '",
                    &self.pkg,
                    b"'\n",
                ]),
                sink,
            );
        }
        super::answer(
            &q(&[
                b"extension-uninstall: '",
                &self.pkg,
                b"' is not installed; its kept data stays\n",
            ]),
            sink,
        );
        Ok(())
    }

    /// Every key of a namespace deleted through the configured driver of this workspace, then a
    /// kept declaration's folder; the outcome line staged, a failure stopping rc 2 after the
    /// lines of the namespaces it already emptied.
    fn delete_ns(
        &mut self,
        app: &crate::inputs::App,
        ns: &[u8],
        kept: bool,
        post: bool,
        sink: &mut Output,
    ) -> S<()> {
        let rc = held(
            self.clear_cmd(b"namespace", ns),
            Out::Files(&self.scr(b"clear.out"), &self.scr(b"clear.err")),
            &self.scratch,
            sink,
        )?;
        let dn = slurp(&self.scr(b"clear.out"));
        if rc != 0 {
            super::answer(&self.outcome, sink);
            if kept {
                let ans = ctx_storage::store_data::answer(Some(&self.ws), b"", &[ns]);
                let (src, err) = (ans.rc, ans.stderr);
                if src != 0 {
                    let first = ctx_storage::datafile::records(&err)
                        .into_iter()
                        .next()
                        .unwrap_or_default();
                    let why = first.strip_prefix(&b"store-data: "[..]).unwrap_or_default();
                    return Err(die(L,
                        2,
                        &q(&[
                            b"deleting the kept data of '",
                            ns,
                            b"' cannot list its keys, since its kept declaration cannot be read (",
                            why,
                            b"); install ",
                            &self.pkg,
                            b" again to take it back, which repairs it, then uninstall it with --delete-data",
                        ]),
                     sink));
                }
            }
            let line = crate::discovery::sh_lines(
                &std::fs::read(path_of(&self.scr(b"clear.err"))).unwrap_or_default(),
            )
            .into_iter()
            .next()
            .unwrap_or_default();
            let why = line
                .strip_prefix(&b"store-clear namespace: error: "[..])
                .map(<[u8]>::to_vec)
                .unwrap_or(line);
            if post {
                return Err(die(L,
                    2,
                    &q(&[b"the extension is removed and its record is gone, but deleting the data of '", ns, b"' stopped (", &why, b"); run the uninstall again to finish"]),
                 sink));
            }
            if self.installed {
                return Err(die(L, 2, &q(&[b"deleting the data of '", ns, b"' stopped (", &why, b"); no file and no record removed, so the extension stays installed: run the uninstall again to finish"]), sink));
            }
            return Err(die(
                L,
                2,
                &q(&[
                    b"deleting the kept data of '",
                    ns,
                    b"' stopped (",
                    &why,
                    b"); run the uninstall again to finish",
                ]),
                sink,
            ));
        }
        self.delete_decls(app, ns, sink)?;
        if kept {
            let k = q(&[&self.kept_root, b"/", ns]);
            remove_tree(&k);
            if exists(&k) {
                return Err(die(L, 2, &q(&[b"deleted every key of '", ns, b"', but its kept declaration cannot be removed; run the uninstall again to finish"]), sink));
            }
        }
        self.outcome.extend_from_slice(&q(&[
            b"extension-uninstall: deleted ",
            &keys_text(&dn),
            b" of ",
            ns,
            b"\n",
        ]));
        Ok(())
    }

    /// The uninstall note: every recorded file it will remove backed up, the kept declarations
    /// staged, the plan and its backups on stable storage, all before the first removal.
    fn make_note(&mut self, answer: &[u8], counts: &[Ns], sink: &mut Output) -> S<()> {
        let stage = q(&[
            &self.state_root,
            b"/.stage.",
            std::process::id().to_string().as_bytes(),
        ]);
        if exists(&stage) {
            return Err(die(L,
                2,
                b"the uninstall stage of an earlier run still stands for this extension; no run of it settled the stage, so this one removes nothing over it (remove the stale uninstall stage, then retry)",
             sink));
        }
        if ctx_storage::sys::mkdir_private(&stage).is_err() || !mkdir_p(&q(&[&stage, b"/backup"])) {
            return Err(die(
                L,
                2,
                b"cannot create the uninstall staging folder",
                sink,
            ));
        }
        test_stop(b"stage");
        let mut fail = |msg: &[u8]| -> Stop {
            remove_tree(&stage);
            die(L, 2, msg, sink)
        };
        let kept_data: Vec<Vec<u8>> = if answer == b"keep" {
            counts
                .iter()
                .filter(|c| !c.kept && (c.n != b"0" || !self.decl_keys_of(&c.ns).is_empty()))
                .map(|c| q(&[b".contexture/extensions/modules/", &c.ns, b"/data"]))
                .collect()
        } else {
            Vec::new()
        };
        // a held data file is removed after its namespace's delete whatever its bytes, so the
        // note records it even when it changed
        let held: Vec<Vec<u8>> = if answer == b"delete" {
            counts
                .iter()
                .filter(|c| !c.kept && (c.n != b"0" || !self.decl_keys_of(&c.ns).is_empty()))
                .map(|c| q(&[b".contexture/extensions/modules/", &c.ns, b"/data"]))
                .collect()
        } else {
            Vec::new()
        };
        let mut dels: Vec<Act> = Vec::new();
        let mut delns: Vec<Act> = Vec::new();
        let mut keeps: Vec<Act> = Vec::new();
        let mut backups: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        let mut n = 0usize;
        let bytes = std::fs::read(path_of(&self.state_file)).unwrap_or_default();
        let mut lines = ctx_storage::datafile::records(&bytes);
        if !bytes.is_empty() && !bytes.ends_with(b"\n") {
            lines.pop();
        }
        for raw in lines {
            let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
            let f = read_split(raw, 4);
            if f[0] != b"file" {
                continue;
            }
            let (mode, crc, p) = (&f[1], &f[2], &f[3]);
            if !p.starts_with(b".contexture/extensions/")
                || p.starts_with(b".contexture/extensions/.state/")
            {
                continue;
            }
            let framed = q(&[b"/", p, b"/"]);
            if [&b"/../"[..], b"/./", b"//"]
                .iter()
                .any(|x| ctx_storage::sys::find(&framed, x).is_some())
            {
                continue;
            }
            let t = under(&self.ws, p);
            if !exists(&t) || is_dir(&t) || !is_file(&t) {
                continue;
            }
            let changed = mode_of(&t).as_deref() != Some(mode.as_slice())
                || cksum_of(&t).as_deref() != Some(crc.as_slice());
            if changed && !kept_data.contains(p) && !held.contains(p) {
                continue;
            }
            let (Some(m), Some(c)) = (mode_of(&t), cksum_of(&t)) else {
                return Err(fail(&q(&[b"cannot read ", p])));
            };
            n += 1;
            let name = q(&[b"bak.", n.to_string().as_bytes()]);
            backups.push((t.clone(), q(&[&stage, b"/backup/", &name])));
            dels.push(Act::Del {
                mode: m,
                crc: c,
                bak: Some(name),
                path: p.clone(),
            });
        }
        if answer == b"keep" {
            for c in counts
                .iter()
                .filter(|c| !c.kept && (c.n != b"0" || !self.decl_keys_of(&c.ns).is_empty()))
            {
                let st = q(&[&stage, b"/kept/", &c.ns]);
                if !mkdir_p(&st)
                    || !cp_p(
                        &q(&[&self.ext, b"/modules/", &c.ns, b"/data"]),
                        &q(&[&st, b"/data"]),
                    )
                {
                    return Err(fail(&q(&[
                        b"cannot stage the kept data declaration of '",
                        &c.ns,
                        b"'",
                    ])));
                }
                let format = self.record.iter().find_map(|r| {
                    (r.f.len() == 3 && r.f[0] == b"data-format" && r.f[1] == c.ns)
                        .then(|| r.f[2].clone())
                });
                let origin = self.kept_origin_text(&c.ns, &c.orig, format.as_deref());
                if std::fs::write(path_of(&q(&[&st, b"/origin"])), origin).is_err() {
                    return Err(fail(&q(&[
                        b"cannot write the origin of the kept data of '",
                        &c.ns,
                        b"'",
                    ])));
                }
                let keys = self.decl_keys_of(&c.ns);
                if !keys.is_empty() {
                    let mut body = Vec::new();
                    for k in &keys {
                        body.extend_from_slice(k);
                        body.push(b'\n');
                    }
                    if std::fs::write(path_of(&q(&[&st, b"/declarations"])), &body).is_err() {
                        return Err(fail(&q(&[
                            b"cannot write the kept declarations of '",
                            &c.ns,
                            b"'",
                        ])));
                    }
                }
                keeps.push(Act::Keep {
                    ns: c.ns.clone(),
                    prior: exists(&q(&[&self.kept_root, b"/", &c.ns])),
                });
            }
        } else if answer == b"delete" {
            for c in counts {
                if c.n == b"0" && self.decl_keys_of(&c.ns).is_empty() {
                    continue;
                }
                delns.push(Act::DelNs {
                    ns: c.ns.clone(),
                    kept: c.kept,
                });
            }
            for c in &self.cons {
                delns.push(Act::DropCons {
                    name: c.name.clone(),
                });
            }
        }
        let Some(prior) = cksum_of(&self.state_file) else {
            return Err(fail(b"cannot read the install record's checksum"));
        };
        let mut acts = vec![Act::Stash {
            put: false,
            prior: is_file(&self.stash),
        }];
        acts.extend(delns);
        acts.extend(dels);
        acts.extend(keeps);
        let h = settle::head(b"uninstall", &self.pkg, &self.ws);
        let bytes = settle::note_bytes(&h, &prior, b"-", &acts);
        if !settle::write(&stage, &bytes) {
            return Err(fail(b"cannot write the uninstall note"));
        }
        for (target, b) in &backups {
            if !settle::backup(target, b) {
                return Err(fail(&q(&[b"cannot back up ", target])));
            }
        }
        let mut files = vec![settle::PLAN.to_vec()];
        if answer == b"keep" {
            for c in counts
                .iter()
                .filter(|c| !c.kept && (c.n != b"0" || !self.decl_keys_of(&c.ns).is_empty()))
            {
                files.push(q(&[b"kept/", &c.ns, b"/data"]));
                files.push(q(&[b"kept/", &c.ns, b"/origin"]));
                if !self.decl_keys_of(&c.ns).is_empty() {
                    files.push(q(&[b"kept/", &c.ns, b"/declarations"]));
                }
            }
        }
        if !settle::sync(&stage, &files) {
            return Err(fail(
                b"cannot write the uninstall note and its backups on stable storage",
            ));
        }
        self.stage = stage;
        self.note = Some(settle::Note {
            rec_prior: prior,
            rec_new: b"-".to_vec(),
            acts,
        });
        test_stop(b"plan");
        Ok(())
    }

    /// A failure after the note landed: its own plan rolled back, its stage removed when every
    /// step stood, then the refusal the run would have printed.
    fn fail_note(&mut self, msg: &[u8], rc: i32, sink: &mut Output) -> Stop {
        ignore_signals();
        let ok = match &self.note {
            Some(n) => settle::undo(&self.ws, &self.state_root, &self.pkg, &self.stage, n),
            None => true,
        };
        if ok {
            settle::discard(&self.stage);
        } else {
            say(L, b"warning: the uninstall's rollback stopped; its stage is kept, and the next run of this extension settles it", sink);
        }
        die(L, rc, msg, sink)
    }

    /// The keep answer acts while each module's data file still declares its namespace: each
    /// staged declaration replaces the live one before the record goes; delete waits for the
    /// record's removal.
    fn act(&mut self, answer: &[u8], counts: &[Ns], sink: &mut Output) -> S<Vec<Vec<u8>>> {
        let mut kept_data = Vec::new();
        for a in &self.absent {
            self.outcome.extend_from_slice(&q(&[
                b"extension-uninstall: container '",
                a.split(|&c| c == b' ').next().unwrap_or(a),
                b"' reads absent (no live declaration); nothing to keep or delete\n",
            ]));
        }
        if answer == b"keep" {
            for c in counts
                .iter()
                .filter(|c| !c.kept && (c.n != b"0" || !self.decl_keys_of(&c.ns).is_empty()))
            {
                let ns = &c.ns;
                let live = q(&[&self.kept_root, b"/", ns]);
                if !mkdir_p(&self.kept_root) {
                    return Err(self.fail_note(
                        &q(&[b"cannot keep the data declaration of '", ns, b"'"]),
                        2,
                        sink,
                    ));
                }
                if exists(&live) {
                    let old = q(&[&self.stage, b"/backup/.kept.old"]);
                    if !mkdir_p(&old)
                        || ctx_storage::sys::replace(&live, &q(&[&old, b"/", ns])).is_err()
                    {
                        return Err(self.fail_note(
                            &q(&[
                                b"cannot replace the stale kept data declaration of '",
                                ns,
                                b"'",
                            ]),
                            2,
                            sink,
                        ));
                    }
                }
                if ctx_storage::sys::replace(&q(&[&self.stage, b"/kept/", ns]), &live).is_err() {
                    return Err(self.fail_note(
                        &q(&[b"cannot keep the data declaration of '", ns, b"'"]),
                        2,
                        sink,
                    ));
                }
                kept_data.push(q(&[b".contexture/extensions/modules/", ns, b"/data"]));
            }
            for c in counts {
                if c.n == b"0" && self.decl_keys_of(&c.ns).is_empty() {
                    continue;
                }
                self.outcome.extend_from_slice(&q(&[
                    b"extension-uninstall: kept the data of ",
                    &c.ns,
                    b" (",
                    &keys_text(&c.n),
                    b"); install ",
                    &self.pkg,
                    b" again to use it\n",
                ]));
            }
            for c in &self.cons {
                self.outcome.extend_from_slice(&q(&[
                    b"extension-uninstall: kept the container '",
                    &c.orig,
                    b"' (",
                    &records_text(&c.n),
                    b"); it stays owned by '",
                    &self.pkg,
                    b"'\n",
                ]));
            }
        }
        Ok(kept_data)
    }

    /// The recorded files removed (a changed one preserved and reported, save a kept module's
    /// data file), then the record (the commit point), the deletes after it, the empty folders,
    /// the stash, and the compose.
    fn remove(
        &mut self,
        app: &crate::inputs::App,
        kept_data: &[Vec<u8>],
        sink: &mut Output,
    ) -> S<()> {
        let (mut removed, mut preserved, mut absent) = (0, 0, 0);
        let mut dirs: Vec<Vec<u8>> = Vec::new();
        let mut unignore: Vec<Vec<u8>> = Vec::new();
        let hold: Vec<Vec<u8>> = self
            .note
            .as_ref()
            .map(|n| {
                n.acts
                    .iter()
                    .filter_map(|a| {
                        if let Act::DelNs { ns, kept: false } = a {
                            Some(q(&[b".contexture/extensions/modules/", ns, b"/data"]))
                        } else {
                            None
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let bytes = std::fs::read(path_of(&self.state_file)).unwrap_or_default();
        let mut lines = ctx_storage::datafile::records(&bytes);
        if !bytes.is_empty() && !bytes.ends_with(b"\n") {
            lines.pop();
        }
        for raw in lines {
            let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
            let f = read_split(raw, 4);
            if f[0] != b"file" {
                continue;
            }
            let (mode, crc, p) = (&f[1], &f[2], &f[3]);
            let mut say_pre = |why: &[u8]| {
                super::answer(
                    &q(&[b"extension-uninstall: preserved ", p, b" (", why, b")\n"]),
                    sink,
                )
            };
            if !p.starts_with(b".contexture/extensions/") {
                say_pre(b"outside the extension root; never an extension file");
                preserved += 1;
                continue;
            }
            let framed = q(&[b"/", p, b"/"]);
            if [&b"/../"[..], b"/./", b"//"]
                .iter()
                .any(|n| ctx_storage::sys::find(&framed, n).is_some())
            {
                say_pre(b"a path with an empty or dot segment; never an extension file");
                preserved += 1;
                continue;
            }
            if p.starts_with(b".contexture/extensions/.state/") {
                say_pre(b"the install record area; never an extension file");
                preserved += 1;
                continue;
            }
            if hold.contains(p) {
                continue;
            }
            let t = under(&self.ws, p);
            if !exists(&t) {
                absent += 1;
                unignore.push(p.clone());
                continue;
            }
            if is_dir(&t) || !is_file(&t) {
                say_pre(b"changed since install: no longer a file");
                preserved += 1;
                continue;
            }
            if mode_of(&t).as_deref() != Some(mode.as_slice())
                || cksum_of(&t).as_deref() != Some(crc.as_slice())
            {
                if kept_data.contains(p) {
                    super::answer(
                        &q(&[
                            b"extension-uninstall: removed ",
                            p,
                            b" (changed since install; its bytes are the kept data declaration)\n",
                        ]),
                        sink,
                    );
                } else {
                    say_pre(b"changed since install");
                    preserved += 1;
                    continue;
                }
            }
            if std::fs::remove_file(path_of(&t)).is_err() {
                return Err(self.fail_note(&q(&[b"cannot remove ", p]), 2, sink));
            }
            dirs.push(dirname(&t));
            removed += 1;
            unignore.push(p.clone());
        }
        if exists(&self.state_file) && std::fs::remove_file(path_of(&self.state_file)).is_err() {
            return Err(self.fail_note(b"cannot remove the install record", 2, sink));
        }
        settle::commit(&self.stage);
        self.phase = b"removed";
        if let Err(f) = rhythm_records::remove_extension_rhythms(app, &self.pkg) {
            let first = f
                .stderr
                .split(|&b| b == b'\n')
                .next()
                .unwrap_or(b"refused")
                .to_vec();
            return Err(die(
                L,
                2,
                &q(&[
                    b"the extension is removed and its record is gone, but its rhythm records cannot be removed (",
                    &first,
                    b"); run the uninstall again to finish",
                ]),
                sink,
            ));
        }
        drop_ignore(&self.ext, &unignore);
        let _ = std::fs::remove_file(path_of(&self.stash));
        let delns: Vec<(Vec<u8>, bool)> = self
            .note
            .as_ref()
            .map(|n| {
                n.acts
                    .iter()
                    .filter_map(|a| {
                        if let Act::DelNs { ns, kept } = a {
                            Some((ns.clone(), *kept))
                        } else {
                            None
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        for (ns, kept) in delns {
            self.delete_ns(app, &ns, kept, true, sink)?;
        }
        let drops: Vec<Vec<u8>> = self
            .note
            .as_ref()
            .map(|n| {
                n.acts
                    .iter()
                    .filter_map(|a| {
                        if let Act::DropCons { name } = a {
                            Some(name.clone())
                        } else {
                            None
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        for name in drops {
            let found = self
                .cons
                .iter()
                .find(|c| c.name == name)
                .map(|c| (c.orig.clone(), c.n.clone()))
                .unwrap_or((name.clone(), b"unknown".to_vec()));
            self.drop_cons(&name, sink)?;
            let (orig, n) = found;
            self.outcome.extend_from_slice(&q(&[
                b"extension-uninstall: deleted the container '",
                &orig,
                b"' (",
                &records_text(&n),
                b")\n",
            ]));
        }
        for p in &hold {
            let t = under(&self.ws, p);
            if is_file(&t) {
                if std::fs::remove_file(path_of(&t)).is_err() {
                    return Err(die(
                        L,
                        2,
                        &q(&[
                            b"the extension is removed and its record is gone, but ",
                            p,
                            b" cannot be removed; run the uninstall again to finish",
                        ]),
                        sink,
                    ));
                }
                dirs.push(dirname(&t));
                removed += 1;
            }
        }
        dirs.sort();
        dirs.dedup();
        for d in dirs.iter().rev() {
            let mut dd = d.clone();
            while !dd.is_empty() && !is_root(&dd) && dd != self.ext {
                if is_dir(&dd) && std::fs::remove_dir(path_of(&dd)).is_err() {
                    break;
                }
                dd = dirname(&dd);
            }
        }
        if crate::compose::embedded_in(&under(&self.ws, b".contexture/laws"), sink) != 0 {
            return Err(die(L, 2, b"the law layer did not recompose after the removal; run ctx compose and fix what it names (the extension is removed)", sink));
        }
        settle::discard(&self.stage);
        let _ = std::fs::remove_dir(path_of(&self.state_root));
        check()?;
        let said: &[u8] = if self.mode == b"out" {
            b"; the record reads from posix"
        } else {
            b""
        };
        let n = |x: usize| x.to_string().into_bytes();
        super::answer(
            &q(&[
                b"extension-uninstall: removed ",
                &self.pkg,
                b" from .contexture/extensions (",
                &n(removed),
                b" removed, ",
                &n(preserved),
                b" preserved, ",
                &n(absent),
                b" already absent)",
                said,
                b"\n",
            ]),
            sink,
        );
        super::answer(&self.outcome, sink);
        Ok(())
    }

    /// A hook's environment: the roots, the engine, the extension, the C locale; a module part
    /// hook its own module's tag and folder, the extension hook neither; no variable of another
    /// hook kind or of ctx extension's private answers.
    fn hook_env(&self, c: &mut Command, module: Option<&[u8]>) {
        for v in super::NOT_A_PACKAGE_HOOKS {
            c.env_remove(v);
        }
        c.current_dir(path_of(&self.ws))
            .env("CTX_ROOT", path_of(&self.ws))
            .env("CTX_EXTENSION_ROOT", path_of(&self.pkg_root))
            .env("CTX_BIN", path_of(&self.ctx_bin))
            .env("CTX_EXTENSION_NAME", path_of(&self.pkg))
            .env("CTX_EXTENSION_VERSION", path_of(&self.version))
            .env("LC_ALL", "C");
        match module {
            Some(m) => {
                c.env("CTX_MODULE", path_of(m))
                    .env("CTX_MODULE_DIR", path_of(&q(&[&self.ext, b"/modules/", m])));
            }
            None => {
                c.env_remove("CTX_MODULE").env_remove("CTX_MODULE_DIR");
            }
        }
    }

    fn driver_pre(&mut self, sink: &mut Output) -> S<()> {
        self.driver = super::first2(&self.record, b"driver");
        let format = ctx_storage::drawer::format(&under(&self.ws, b".contexture")).unwrap_or(0);
        if let Some(line) = driver_uninstall_off(format) {
            return Err(die(L, 1, line, sink));
        }
        let old = env_bytes("CTX_PACKAGE_OLD");
        if !matches!(old.as_slice(), b"" | b"backup" | b"delete") {
            return Err(die(
                L,
                1,
                &q(&[
                    b"malformed old copy answer '",
                    &old,
                    b"' (backup or delete)",
                ]),
                sink,
            ));
        }
        self.dl = Some(Dl::new(
            &self.ws,
            L,
            &self.ctx_bin,
            &self.scratch,
            &self.pkg,
            &self.pkg_root,
            &old,
        ));
        self.part = q(&[&self.ext, b"/storage/drivers/", &self.driver]);
        let v = self.dl().env_vars();
        if let Some(line) = super::storage_env_refusal(&v) {
            return Err(die(L, 1, &line, sink));
        }
        if !self.dl().run_make() {
            return Err(die(L, 2, b"the drawer's scratch folder cannot hold the driver run, and a driver run never uses the system temp (nothing removed)", sink));
        }
        self.phase = b"traps";
        let rc = self.dl().recover(sink)?;
        if rc != 0 {
            return Err(Stop::Exit(rc));
        }
        let lead =
            if crate::config::effective_driver(&under(&self.ws, b".contexture")) == self.driver {
                self.mode = b"out";
                q(&[
                    b"uninstalling '",
                    &self.pkg,
                    b"' moves the record back into posix and leaves the '",
                    &self.driver,
                    b"' driver's own storage, the old copy",
                ])
            } else {
                self.mode = b"idle";
                q(&[
                    b"uninstalling '",
                    &self.pkg,
                    b"' leaves the '",
                    &self.driver,
                    b"' driver's own storage, the old copy",
                ])
            };
        let driver = self.driver.clone();
        let Some(counts) = self.dl().count(&driver, sink)? else {
            return Err(die(L, 2, b"the namespaces cannot be listed, so the driver's storage cannot be counted (nothing removed)", sink));
        };
        self.dl().ask(&counts, &lead, sink)?;
        self.old_counts = counts;
        Ok(())
    }

    fn move_back(&mut self, sink: &mut Output) -> S<()> {
        self.phase = b"out";
        let driver = self.driver.clone();
        if self.dl().out(&driver, sink)? != 0 {
            let (step, why) = (self.dl().step.clone(), self.dl().line.clone());
            ignore_signals();
            self.phase = b"unwinding";
            self.dl().out_unwind(sink);
            let u = self.dl().unwound.clone();
            let tail = if u.is_empty() {
                Vec::new()
            } else {
                q(&[b"; unwound: ", &u])
            };
            return Err(die(
                L,
                2,
                &q(&[
                    b"the move back into posix failed at ",
                    &step,
                    b" (",
                    &why,
                    b")",
                    &tail,
                    b"; nothing removed, so ",
                    &self.pkg,
                    b" stays installed and configured",
                ]),
                sink,
            ));
        }
        self.phase = b"out-past";
        let lines = self.dl().out_lines.clone();
        super::answer(&q(&[&lines, b"\n"]), sink);
        if self.dl().release(sink)? != 0 {
            let w = first(&self.dl().scr_file(b"release.err"));
            say(
                L,
                &q(&[b"warning: the move's freeze cannot be released (", &w, b")"]),
                sink,
            );
        }
        Ok(())
    }

    /// The driver's own storage, the old copy, backed up or deleted as answered, then every
    /// setting its config schema declares unset; a failure keeps the extension.
    fn finish_out(&mut self, sink: &mut Output) -> S<()> {
        let mut ans = self.dl().answer.clone();
        if ans.is_empty() {
            let moved = if self.mode == b"out" {
                carried(&self.dl().run_file(b"out"))
            } else {
                0
            };
            ans = if moved == 0 && holding(&self.old_counts).is_empty() {
                b"delete".to_vec()
            } else {
                b"backup".to_vec()
            };
        }
        let (driver, version) = (self.driver.clone(), self.version.clone());
        if self.dl().finish_out(&driver, &version, &ans, sink)? != 0 {
            let line = self.dl().line.clone();
            if self.mode == b"out" {
                return Err(die(L,
                    2,
                    &q(&[
                        b"the record moved back into posix and was verified, but the '",
                        &driver,
                        b"' driver's finish failed (",
                        &line,
                        b"), so nothing was removed: ",
                        &self.pkg,
                        b" stays installed, not configured; uninstall it again with the human's answer to finish",
                    ]),
                 sink));
            }
            return Err(die(
                L,
                2,
                &q(&[
                    b"the '",
                    &driver,
                    b"' driver's finish failed (",
                    &line,
                    b"), so nothing was removed; uninstall ",
                    &self.pkg,
                    b" again with the human's answer to finish",
                ]),
                sink,
            ));
        }
        let done = self.dl().done.clone();
        super::answer(
            &q(&[
                b"extension-uninstall: the '",
                &driver,
                b"' driver's own storage, the old copy, ",
                &done,
                b"\n",
            ]),
            sink,
        );
        self.settings_unset(sink);
        Ok(())
    }

    fn settings_unset(&mut self, sink: &mut Output) {
        let cf = q(&[&self.part, b"/config"]);
        if !is_file(&cf) {
            return;
        }
        let Ok(keys) = crate::config::schema::parse_file(&cf, L) else {
            return;
        };
        let drawer = under(&self.ws, b".contexture");
        for k in keys {
            if apply(
                &drawer,
                &q(&[b"storage.", &k.key]),
                Mode::Unset,
                ctx_storage::LOCK_WAIT,
            )
            .is_err()
            {
                say(
                    L,
                    &q(&[
                        b"warning: the setting storage.",
                        &k.key,
                        b" cannot be unset; unset it with ctx store config unset ",
                        &k.key,
                    ]),
                    sink,
                );
            }
        }
    }

    /// The trap: what a signal does at the phase the run reached; the exit code.
    fn on_sig(&mut self, sig: i32, sink: &mut Output) -> i32 {
        ignore_signals();
        match self.phase {
            b"pre" => {
                say(
                    L,
                    b"stopped by a signal before anything was removed; nothing changed",
                    sink,
                );
                sig
            }
            b"removed" => {
                say(
                    L,
                    &q(&[
                        b"stopped by a signal after the extension was removed: its files and record are gone, and its extension line stays in the workspace configuration, so ctx extension list names it as drift; run ctx extension install ",
                        &self.pkg,
                        b" again to make the declaration true, or remove that line to finish the uninstall",
                    ]),
                 sink);
                sig
            }
            b"out" => {
                self.phase = b"unwinding";
                self.dl().out_unwind(sink);
                let u = self.dl().unwound.clone();
                let tail = if u.is_empty() {
                    Vec::new()
                } else {
                    q(&[b"; unwound: ", &u])
                };
                say(
                    L,
                    &q(&[
                        b"stopped by a signal during the move back into posix",
                        &tail,
                        b"; nothing removed, so ",
                        &self.pkg,
                        b" stays installed and configured",
                    ]),
                    sink,
                );
                sig
            }
            b"out-past" => {
                self.dl().release_now(sink);
                say(
                    L,
                    &q(&[
                        b"stopped by a signal after the move back into posix passed its verify: the record reads from posix and ",
                        &self.pkg,
                        b" stays installed, not configured; uninstall it again to finish",
                    ]),
                 sink);
                sig
            }
            _ => sig,
        }
    }
}

/// Drop the extension root's ignore line of every binary this uninstall removed or found
/// absent; a changed file keeps its line, since it stays.
fn drop_ignore(ext: &[u8], paths: &[Vec<u8>]) {
    if paths.is_empty() {
        return;
    }
    let file = q(&[ext, b"/.gitignore"]);
    if !is_file(&file) {
        return;
    }
    let prior = std::fs::read(path_of(&file)).unwrap_or_default();
    let lines: Vec<Vec<u8>> = ctx_storage::datafile::records(&prior)
        .into_iter()
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l).to_vec())
        .collect();
    let rels: Vec<&[u8]> = paths
        .iter()
        .filter_map(|p| p.strip_prefix(b".contexture/extensions/"))
        .collect();
    let kept: Vec<&Vec<u8>> = lines
        .iter()
        .filter(|l| {
            let l = l.as_slice();
            !rels
                .iter()
                .any(|r| l == *r || (l.len() == r.len() + 1 && l[0] == b'/' && &l[1..] == *r))
        })
        .collect();
    if kept.len() == lines.len() {
        return;
    }
    if kept.iter().all(|l| l.is_empty()) {
        let _ = std::fs::remove_file(path_of(&file));
        return;
    }
    let mut body = Vec::new();
    for l in kept {
        body.extend_from_slice(l);
        body.push(b'\n');
    }
    let tmp = q(&[&file, b".tmp"]);
    if std::fs::write(path_of(&tmp), &body).is_ok() {
        let _ = ctx_storage::sys::replace(&tmp, &file);
    }
}

/// read -r f1 f2 f3 rest: the line's first n - 1 blank separated words and the rest, its edge
/// blanks removed; missing words empty.
fn read_split(line: &[u8], n: usize) -> Vec<Vec<u8>> {
    let blank = |c: &u8| *c == b' ' || *c == b'\t';
    let mut out = Vec::with_capacity(n);
    let mut rest = line;
    for _ in 0..n - 1 {
        let s = rest.iter().position(|c| !blank(c)).unwrap_or(rest.len());
        rest = &rest[s..];
        let e = rest.iter().position(blank).unwrap_or(rest.len());
        out.push(rest[..e].to_vec());
        rest = &rest[e..];
    }
    let s = rest.iter().position(|c| !blank(c)).unwrap_or(rest.len());
    let rest = &rest[s..];
    let e = rest
        .iter()
        .rposition(|c| !blank(c))
        .map(|i| i + 1)
        .unwrap_or(0);
    out.push(rest[..e].to_vec());
    out
}

#[cfg(test)]
mod tests {
    use super::{driver_uninstall_off, Un};

    #[test]
    fn a_driver_extension_uninstall_is_refused_off_at_format_two() {
        assert_eq!(
            driver_uninstall_off(2),
            Some(&b"driver extensions are off until the storage move is reworked; no record move back at format 2, nothing removed, no freeze taken (ERR_INVALID_TRANSITION)"[..])
        );
        assert_eq!(driver_uninstall_off(3), driver_uninstall_off(2));
        assert_eq!(driver_uninstall_off(1), None);
        assert_eq!(driver_uninstall_off(0), None);
    }

    #[test]
    fn kept_origin_carries_the_data_format_the_install_record_held() {
        let un = Un {
            pkg: b"docs-discipline".to_vec(),
            version: b"1.15.1".to_vec(),
            ..Un::default()
        };
        assert_eq!(
            un.kept_origin_text(b"docs", b"docs", Some(b"1")),
            b"package docs-discipline\nversion 1.15.1\nmodule docs docs\ndata-format docs 1\n"
        );
        assert_eq!(
            un.kept_origin_text(b"docs", b"docs", None),
            b"package docs-discipline\nversion 1.15.1\nmodule docs docs\n"
        );
    }
}
