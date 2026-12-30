//! extension-install `<extension-root>`: the extension overlay installer behind ctx extension install,
//! run only on the human's go at the act. It overlays the extension's .contexture/extensions
//! tree, records it in .contexture/extensions/.state/`<extension>`.files, takes back the kept data
//! of a returning module, runs each module part hook (its own module's tag and folder) and the
//! extension install hook, and recomposes the law layer; a driver extension moves the record into
//! its driver. Refusals rc 1, environment and I/O rc 2 with the install rolled back whole,
//! 129, 130, 143 on a signal (docs/modules.md, docs/the-engine.md).

use std::ffi::OsString;
use std::process::Command;

use ctx_core::record_write::declaration::DeclarationRecord;
use ctx_core::store_text::Field;
use ctx_record::store::Store;
use ctx_storage::drawer::under;
use ctx_storage::records;
use ctx_storage::sys::{
    dirname, enter, env_bytes, exists, find, is_dir, is_file, is_root, mkdir_p, os_bytes, path_of,
    placed, q, searchable, status_rc, writable,
};

use crate::store_verbs::wire as swire;

use super::driver::{carried, cp_p, first, first_of, first_raw, last_line, slurp, Dl};
use super::manifest::{parse, Manifest};
use super::needs;
use super::rhythm_records::{self, RecordPlan, Rhythm};
use super::settle::{self, Act};
use super::{
    check, cksum_of, die, foreground, held, ignore_signals, mode_of, part_command, rec_file, say,
    test_stop, Out, Rec, Stop, S,
};
use crate::config::schema::Key;
use crate::discovery::{is_builtin, name_ok, Reserved};
use crate::stream::Output;

const L: &[u8] = b"extension-install";

/// The one line a driver extension's install refuses with while driver extensions are off
/// until the storage move is reworked; None for a feature extension.
pub(crate) fn driver_off_install_msg(kind: &[u8]) -> Option<&'static [u8]> {
    if kind == b"driver" {
        Some(b"driver extensions are off until the storage move is reworked; nothing installed (ERR_INVALID_TRANSITION)")
    } else {
        None
    }
}

/// The refusal when --driver-config names a setting on an extension that is not a driver kind.
fn driver_config_kind_refusal(kind: &[u8], pkg: &[u8], driver_config: &[u8]) -> Option<Vec<u8>> {
    if kind != b"driver" && !driver_config.is_empty() {
        Some(q(&[
            b"--driver-config sets a driver extension's setting, and '",
            pkg,
            b"' is a feature extension",
        ]))
    } else {
        None
    }
}

/// The kept origin's data-format line for a module, when the kept record carries one.
fn kept_origin_format(origin: &[Rec], ns: &[u8]) -> Option<Vec<u8>> {
    origin
        .iter()
        .find(|r| r.f.len() == 3 && r.f[0] == b"data-format" && r.f[1] == ns)
        .map(|r| r.f[2].clone())
}

/// The data format number a module's install record carries. A prior record line wins on an
/// update. A returning module's kept record restores the number it was kept at; a kept record
/// written before formats were carried (no line) belongs to data format 1, so an incoming
/// version that raises above 1 with an upgrade hook restores 1 and ctx migrate sees the rise and
/// runs the hook; without a rise or hook the manifest's number stands.
fn restored_data_format(
    record_line: Option<&[u8]>,
    kept_line: Option<&[u8]>,
    kept_here: bool,
    declared: &[u8],
    has_upgrade: bool,
) -> Vec<u8> {
    if let Some(n) = record_line {
        return n.to_vec();
    }
    if kept_here {
        if let Some(n) = kept_line {
            return n.to_vec();
        }
        let higher = !declared.is_empty()
            && declared.iter().all(u8::is_ascii_digit)
            && std::str::from_utf8(declared)
                .ok()
                .and_then(|s| s.parse::<u64>().ok())
                .is_some_and(|n| n > 1);
        if has_upgrade && higher {
            return b"1".to_vec();
        }
    }
    declared.to_vec()
}

fn pkg_name_ok(n: &[u8]) -> bool {
    !n.is_empty()
        && n[0] != b'.'
        && n.iter()
            .all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

fn segs(p: &[u8]) -> Vec<&[u8]> {
    p.split(|&c| c == b'/').collect()
}

/// A copied binary runs on the host, whatever mode the extension source lost: 0755, or nothing to
/// do where the platform keeps no mode.
#[cfg(unix)]
pub(crate) fn executable(p: &[u8]) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(m) = std::fs::metadata(path_of(p)) {
        let mut perm = m.permissions();
        perm.set_mode(0o755);
        let _ = std::fs::set_permissions(path_of(p), perm);
    }
}

#[cfg(not(unix))]
pub(crate) fn executable(_: &[u8]) {}

/// One container this install declares: the installed name (an alias when a clash asked for
/// one), the name its manifest line carries, and the declaration file relative to the
/// extension folder.
#[derive(Clone)]
struct ConPlan {
    name: Vec<u8>,
    orig: Vec<u8>,
    file: Vec<u8>,
    /// The effective declaration for the installed name is a migrated `_decl/<name>` record:
    /// a live declaration this extension owns or a dropped declaration it takes over. Its write
    /// goes to the declaration record instead of the legacy `containers/<name>` line.
    migrated: bool,
}

/// One container declaration as it already stands: its name, whether it is live, its owner, and
/// whether the effective declaration is the migrated `_decl/<name>` record.
struct ConEx {
    name: Vec<u8>,
    live: bool,
    owner: Vec<u8>,
    migrated: bool,
}

#[derive(Default)]
struct In {
    ws: Vec<u8>,
    ctx_bin: Vec<u8>,
    ext: Vec<u8>,
    state_root: Vec<u8>,
    state_file: Vec<u8>,
    stash: Vec<u8>,
    kept_root: Vec<u8>,
    pkg_root: Vec<u8>,
    pkg: Vec<u8>,
    payload: Vec<u8>,
    scratch: Vec<u8>,
    have_record: bool,
    record: Vec<Rec>,
    m: Manifest,
    files: Vec<Vec<u8>>,
    modules: Vec<Vec<u8>>,
    drivers: Vec<Vec<u8>>,
    inames: Vec<(Vec<u8>, Vec<u8>)>,
    /// the container aliases --as=container:<name>=<alias> gave
    caliases: Vec<(Vec<u8>, Vec<u8>)>,
    /// the containers this run declares: installed name, the line's name, declaration file
    cons: Vec<ConPlan>,
    /// the live containers the new manifest no longer declares: installed name, the line's name,
    /// and the records they hold
    dropped: Vec<(Vec<u8>, Vec<u8>, usize)>,
    /// the human's answer for those containers: keep or delete
    drop_answer: Vec<u8>,
    /// the modules this install renamed automatically: original and installed names
    auto: Vec<(Vec<u8>, Vec<u8>)>,
    /// the extension's parsed rhythms and its modules' shipped declaration records, planned
    /// before any write so a malformed file refuses with nothing landed
    rhythms: Vec<(Vec<u8>, Rhythm)>,
    decls: Vec<RecordPlan>,
    /// declaration keys the previous installed version shipped that this one no longer carries:
    /// (namespace, key), deleted untraced after the new plan lands
    stale_decls: Vec<(Vec<u8>, Vec<u8>)>,
    map: Vec<(Vec<u8>, Vec<u8>)>,
    kept_return: Vec<(Vec<u8>, Vec<u8>)>,
    newpaths: Vec<Vec<u8>>,
    /// the matching '# binary:' lines: the installed path relative to the extension tree (the
    /// module's installed name applied) and the extension-root file
    bins: Vec<(Vec<u8>, Vec<u8>)>,
    /// the extension root's ignore file as it stood before this run wrote it, None when it was
    /// absent; a rollback puts it back
    ignore_prior: Option<Vec<u8>>,
    /// whether this run began writing the ignore file, so a rollback settles it
    ignore_written: bool,
    made: Vec<Vec<u8>>,
    stage: Vec<u8>,
    record_phase: bool,
    uninstall_phase: bool,
    moved: Vec<Vec<u8>>,
    removed: Vec<Vec<u8>>,
    kept_back: Vec<Vec<u8>>,
    plan: Vec<(Vec<u8>, Vec<u8>, Vec<u8>)>,
    baks: Vec<(Vec<u8>, Vec<u8>)>,
    stale_remove: Vec<Vec<u8>>,
    stale_keep: Vec<Vec<u8>>,
    dl: Option<Dl>,
    mode: &'static [u8],
    phase: &'static [u8],
    step: Vec<u8>,
    why: Vec<u8>,
    part: Vec<u8>,
    in_prep: bool,
    in_copy: bool,
    in_switch: bool,
    unwound: Vec<u8>,
    old_format: Vec<u8>,
    old_version: Vec<u8>,
    rows: Vec<Key>,
    dset: Vec<(Vec<u8>, Vec<u8>)>,
    dump_ns: Vec<Vec<u8>>,
}

pub fn main(root: &[u8], app: &crate::inputs::App, args: &[OsString], sink: &mut Output) -> i32 {
    super::traps();
    let mut i = In::default();
    let rc = match i.run(root, app, args, sink) {
        Ok(()) => 0,
        Err(Stop::Exit(rc)) => rc,
        Err(Stop::Sig(c)) => i.on_sig(c, sink),
    };
    super::cleanup();
    rc
}

impl In {
    fn dl(&mut self) -> &mut Dl {
        self.dl
            .get_or_insert_with(|| Dl::new(b"", L, b"", b"", b"", b"", b""))
    }

    fn record_has(&self, p: &[u8]) -> bool {
        self.have_record
            && self
                .record
                .iter()
                .any(|r| r.f.len() >= 4 && r.f[0] == b"file" && r.f[3] == p)
    }

    fn record_has_prefix(&self, p: &[u8]) -> bool {
        self.have_record
            && self
                .record
                .iter()
                .any(|r| r.f.len() >= 4 && r.f[0] == b"file" && r.f[3].starts_with(p))
    }

    fn record_field(&self, p: &[u8], n: usize) -> Vec<u8> {
        if !self.have_record {
            return Vec::new();
        }
        self.record
            .iter()
            .find(|r| r.f.len() >= 4 && r.f[0] == b"file" && r.f[3] == p)
            .and_then(|r| r.f.get(n - 1).cloned())
            .unwrap_or_default()
    }

    /// The extension another install record names for a recorded path (or path prefix).
    fn other(&self, p: &[u8], prefix: bool) -> Option<Vec<u8>> {
        if !is_dir(&self.state_root) {
            return None;
        }
        for f in super::state_records(&self.state_root) {
            if f == self.state_file {
                continue;
            }
            let hit = rec_file(&f).iter().any(|r| {
                r.f.len() >= 4
                    && r.f[0] == b"file"
                    && if prefix {
                        r.f[3].starts_with(p)
                    } else {
                        r.f[3] == p
                    }
            });
            if hit {
                let n = f.rsplit(|&c| c == b'/').next().unwrap_or_default();
                return Some(n.strip_suffix(b".files").unwrap_or(n).to_vec());
            }
        }
        None
    }

    fn alias_of(aliases: &[(Vec<u8>, Vec<u8>)], m: &[u8]) -> Option<Vec<u8>> {
        aliases.iter().find(|(o, _)| o == m).map(|(_, a)| a.clone())
    }

    fn kept_back_refuse(&self, km: &[u8], kn: &[u8], why: &[u8], sink: &mut Output) -> Stop {
        let v = super::first2(
            &rec_file(&q(&[&self.kept_root, b"/", kn, b"/origin"])),
            b"version",
        );
        let v = if v.is_empty() { b"unknown".to_vec() } else { v };
        die(
            L,
            1,
            &q(&[
                b"module '",
                km,
                b"' returns over the data kept under '",
                kn,
                b"', but ",
                why,
                b", so its verbs would not read the kept keys; install the version that kept it (",
                &v,
                b"), or delete the kept data first: ctx extension uninstall ",
                &self.pkg,
                b" --delete-data",
            ]),
            sink,
        )
    }

    /// The configured driver's key count of a namespace, unknown when the count fails.
    fn clear_count(&self, ns: &[u8], sink: &mut Output) -> S<Vec<u8>> {
        let bin = placed(&under(&self.ws, b".contexture/storage/scripts/store-clear"));
        let make = || {
            let mut c = Command::new(path_of(&bin));
            c.arg("count")
                .arg(path_of(ns))
                .env("CTX_ROOT", path_of(&self.ws));
            c
        };
        let (o, e) = (
            q(&[&self.scratch, b"/count.out"]),
            q(&[&self.scratch, b"/count.err"]),
        );
        let rc = held((make(), make()), Out::Files(&o, &e), &self.scratch, sink)?;
        let n = slurp(&o);
        Ok(if rc == 0 && !n.is_empty() {
            n
        } else {
            b"unknown".to_vec()
        })
    }

    fn run(
        &mut self,
        root: &[u8],
        app: &crate::inputs::App,
        args: &[OsString],
        sink: &mut Output,
    ) -> S<()> {
        let [arg] = args else {
            say(L, b"usage: extension-install <extension-root>", sink);
            return Err(Stop::Exit(1));
        };
        let arg = os_bytes(arg);
        if !is_dir(&arg) {
            return Err(die(L, 1, &q(&[b"no extension folder at ", &arg]), sink));
        }
        self.pkg_root =
            enter(&arg).ok_or_else(|| die(L, 2, &q(&[b"cannot resolve ", &arg]), sink))?;
        self.pkg = self
            .pkg_root
            .rsplit(|&c| c == b'/')
            .next()
            .unwrap_or_default()
            .to_vec();
        if !pkg_name_ok(&self.pkg) {
            return Err(die(
                L,
                1,
                &q(&[
                    b"malformed extension name '",
                    &self.pkg,
                    b"' (letters, digits, dot, underscore, hyphen; not starting with a dot)",
                ]),
                sink,
            ));
        }
        self.ws = enter(root)
            .ok_or_else(|| die(L, 2, &q(&[b"cannot enter workspace root: ", root]), sink))?;
        // a machine-installed workspace keeps no runtime copy in the drawer: the drawer entry
        // when present, else the running binary, handed to the install's hooks as CTX_BIN
        self.ctx_bin = app.ctx_bin.clone();
        self.ext = under(&self.ws, b".contexture/extensions");
        self.state_root = q(&[&self.ext, b"/.state"]);
        self.state_file = q(&[&self.state_root, b"/", &self.pkg, b".files"]);
        self.stash = q(&[&self.state_root, b"/", &self.pkg, b".uninstall"]);
        self.kept_root = q(&[&self.state_root, b"/retained"]);
        let pc = under(&self.pkg_root, b".contexture");
        if exists(&pc) && !is_dir(&pc) {
            return Err(die(
                L,
                1,
                b"malformed extension: .contexture is not a directory",
                sink,
            ));
        }
        if is_dir(&pc) {
            for b in super::every_entry(&pc) {
                if b == b"extensions" {
                    continue;
                }
                let core = matches!(
                    b.as_slice(),
                    b"ctx"
                        | b"storage"
                        | b"modules"
                        | b"rhythms"
                        | b"sessions"
                        | b"units"
                        | b"laws"
                        | b"tmp"
                        | b"ONBOARDING.md"
                );
                return Err(die(
                    L,
                    1,
                    &if core {
                        q(&[
                            b"core path refused: '",
                            &b,
                            b"' is part of the workspace (an extension overlays the extension root only)",
                        ])
                    } else {
                        q(&[
                            b"path outside the extension root: '",
                            &b,
                            b"' (an extension overlays the extension root only)",
                        ])
                    },
                    sink,
                ));
            }
        }
        self.payload = q(&[&pc, b"/extensions"]);
        if !is_dir(&self.payload) {
            return Err(die(
                L,
                1,
                &q(&[
                    b"no extension payload in extension '",
                    &self.pkg,
                    b"'; name an extension folder holding an extension tree",
                ]),
                sink,
            ));
        }
        for h in [&b"install"[..], b"uninstall"] {
            let f = q(&[&self.pkg_root, b"/hooks/", h]);
            if exists(&f) && !is_file(&f) {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"malformed extension hook: hooks/",
                        h,
                        b" is not a regular file",
                    ]),
                    sink,
                ));
            }
        }
        if is_dir(&self.ext) {
            if !(writable(&self.ext) && searchable(&self.ext)) {
                return Err(die(
                    L,
                    2,
                    b"the extension root is not writable (nothing written); make it writable, then retry",
                 sink));
            }
        } else {
            let d = under(&self.ws, b".contexture");
            if !is_dir(&d) {
                return Err(die(
                    L,
                    2,
                    &q(&[
                        b"no .contexture drawer at ",
                        &self.ws,
                        b" (adopt the base first)",
                    ]),
                    sink,
                ));
            }
            if !(writable(&d) && searchable(&d)) {
                return Err(die(L, 2, b"the drawer is not writable, so the extension root cannot be created (nothing written)", sink));
            }
        }
        if exists(&self.state_root) {
            if !is_dir(&self.state_root) {
                return Err(die(
                    L,
                    1,
                    b"the install record area is not a directory; restore it as a folder or reinstall the extension",
                 sink));
            }
            if !(writable(&self.state_root) && searchable(&self.state_root)) {
                return Err(die(L, 2, b"the install record area is not writable (nothing written); make it writable, then retry", sink));
            }
        }
        self.read_manifest(sink)?;
        settle::settle(
            &self.ws,
            app,
            &self.state_root,
            &self.pkg,
            L,
            b"install",
            sink,
        )?;
        if exists(&self.state_file) {
            if !is_file(&self.state_file) {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"the install record of '",
                        &self.pkg,
                        b"' is not a regular file; restore it or reinstall the extension",
                    ]),
                    sink,
                ));
            }
            self.have_record = true;
            self.record = rec_file(&self.state_file);
        }
        self.scratch = scratch(&self.ws, b"pkg-install.")
            .ok_or_else(|| die(L, 2, b"cannot create a scratch folder", sink))?;
        super::hold_scratch(&self.scratch);
        check()?;
        self.host_ok(sink)?;
        self.programs_ok(sink)?;
        self.preflight(app, sink)?;
        check()?;
        if self.m.kind != b"driver" {
            self.phase = b"pre";
            self.feature_probe(sink)?;
        }
        if self.m.kind == b"driver" {
            self.driver_pre(sink)?;
        }
        check()?;
        self.land(app, sink)?;
        Ok(())
    }

    fn read_manifest(&mut self, sink: &mut Output) -> S<()> {
        let mf = q(&[&self.pkg_root, b"/manifest"]);
        if !is_file(&mf) {
            return Err(die(
                L,
                1,
                &q(&[
                    b"no extension manifest at ",
                    &mf,
                    b" (an extension declares summary, version, kind, and parts)",
                ]),
                sink,
            ));
        }
        self.m = parse(&mf).map_err(|e| {
            die(
                L,
                1,
                &q(&[b"malformed extension manifest: package-file: error: ", &e]),
                sink,
            )
        })?;
        if let Some(line) = driver_off_install_msg(&self.m.kind) {
            return Err(die(L, 1, line, sink));
        }
        if self.m.parts.is_empty() {
            return Err(die(L, 1, b"the extension manifest declares no parts", sink));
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
        if let Some(line) = driver_config_kind_refusal(
            &self.m.kind,
            &self.pkg,
            &env_bytes("CTX_PACKAGE_DRIVER_CONFIG"),
        ) {
            return Err(die(L, 1, &line, sink));
        }
        if !self.m.probe.is_empty() {
            if self.m.probe.contains(&b'/') {
                let p = q(&[&self.pkg_root, b"/", &self.m.probe]);
                if !is_file(&p) {
                    return Err(die(
                        L,
                        1,
                        &q(&[b"the declared probe is missing: ", &self.m.probe]),
                        sink,
                    ));
                }
            } else if needs::resolve_program(&self.m.probe).is_none() {
                return Err(die(
                    L,
                    1,
                    &q(&[b"the declared probe is not on the PATH: ", &self.m.probe]),
                    sink,
                ));
            }
        }
        if self.m.kind == b"driver" {
            self.dl = Some(Dl::new(
                &self.ws,
                L,
                &self.ctx_bin,
                &self.scratch,
                &self.pkg,
                &self.pkg_root,
                &old,
            ));
        }
        Ok(())
    }

    /// The host checks before any write: the extension's # os: line against this machine and
    /// every declared need, refused naming the need and what the machine has.
    fn host_ok(&mut self, sink: &mut Output) -> S<()> {
        let host = needs::platform();
        if !self.m.os.is_empty() && !self.m.os.iter().any(|t| t == host) {
            let list: Vec<&[u8]> = self.m.os.iter().map(Vec::as_slice).collect();
            return Err(die(
                L,
                1,
                &q(&[
                    b"this host runs ",
                    host,
                    b", and the extension supports ",
                    &list.join(&b", "[..]),
                    b" (its # os: line)",
                ]),
                sink,
            ));
        }
        let answers = needs::resolve(&self.m.needs, &self.scratch);
        if let Some(a) = answers.iter().find(|a| !a.met) {
            // a migration's reinstall reads rc 3 as an unmet need it leaves uninstalled with
            // its data kept; every other caller keeps the refusal's rc 1
            return Err(die(
                L,
                if super::migrating() { 3 } else { 1 },
                &needs::unmet(a),
                sink,
            ));
        }
        Ok(())
    }

    fn probe_part(&self) -> super::Part {
        super::probe_part(&self.pkg_root, &self.m.probe, &|c: &mut Command| {
            self.hook_env(c, None)
        })
    }

    /// Every module part's declared command, hook, and filter lines: a bare program word comes
    /// from the PATH and must be a declared need of its extension, so the install refuses an
    /// undeclared word and a word the PATH lacks before any write.
    fn programs_ok(&mut self, sink: &mut Output) -> S<()> {
        let payload = under(&self.pkg_root, b".contexture/extensions");
        let parts: Vec<Vec<u8>> = self
            .m
            .parts
            .iter()
            .filter(|(t, _)| t == b"module")
            .map(|(_, p)| p.clone())
            .collect();
        for part in parts {
            let md = q(&[&payload, b"/", &part]);
            let mf = q(&[&md, b"/module"]);
            if !is_file(&mf) {
                continue;
            }
            let Ok(m) = crate::discovery::manifest(&mf) else {
                continue;
            };
            let mut lines: Vec<(&[u8], Vec<u8>, Vec<u8>)> = Vec::new();
            for c in m.commands {
                lines.push((b"command", c.name, c.program));
            }
            for h in m.hooks {
                lines.push((b"hook", h.point, h.program));
            }
            for f in m.filters {
                lines.push((b"filter", f.name, f.program));
            }
            for (kind, label, program) in lines {
                if program.contains(&b'/') {
                    continue;
                }
                let declared = self.m.needs.iter().any(|n| n.program == program);
                let line = if needs::resolve_program(&program).is_none() {
                    if declared {
                        q(&[
                            b"the ",
                            kind,
                            b" '",
                            &label,
                            b"' runs '",
                            &program,
                            b"', which is not on the PATH",
                        ])
                    } else {
                        q(&[b"the ", kind, b" '", &label, b"' runs '", &program, b"', which is not on the PATH and the extension's needs do not declare: add '# needs: ", &program, b"'"])
                    }
                } else if !declared {
                    q(&[
                        b"the ",
                        kind,
                        b" '",
                        &label,
                        b"' runs '",
                        &program,
                        b"', which the extension's needs do not declare: add '# needs: ",
                        &program,
                        b"'",
                    ])
                } else {
                    continue;
                };
                return Err(die(L, 1, &line, sink));
            }
        }
        Ok(())
    }

    /// A feature extension's declared probe at install: 1 refuses, 3 installs with a warning
    /// naming the partial line, any other failure refuses rc 2.
    fn feature_probe(&mut self, sink: &mut Output) -> S<()> {
        if self.m.probe.is_empty() {
            return Ok(());
        }
        let out = q(&[&self.scratch, b"/probe"]);
        let rc = held(self.probe_part(), Out::Both(&out), &self.scratch, sink)?;
        let line = first(&out);
        match rc {
            0 => Ok(()),
            1 => Err(die(
                L,
                1,
                &q(&[
                    b"the extension's readiness probe answers that this host cannot run it: ",
                    &line,
                ]),
                sink,
            )),
            3 => {
                say(
                    L,
                    &q(&[
                        b"warning: the extension's readiness probe answers partial: ",
                        &first_raw(&out),
                        b" (installing)",
                    ]),
                    sink,
                );
                Ok(())
            }
            _ => Err(die(
                L,
                2,
                &q(&[
                    b"the extension's readiness probe failed (rc ",
                    rc.to_string().as_bytes(),
                    b"): ",
                    &line,
                ]),
                sink,
            )),
        }
    }

    fn preflight(&mut self, app: &crate::inputs::App, sink: &mut Output) -> S<()> {
        let mut specials = Vec::new();
        let mut files = Vec::new();
        if !walk(&self.payload, b".", &mut specials, &mut files) {
            return Err(die(L, 2, b"cannot read the extension payload", sink));
        }
        if let Some(s) = specials.first() {
            return Err(die(
                L,
                1,
                &q(&[
                    b"the extension carries a non-regular file: ",
                    s,
                    b" (only files and directories install)",
                ]),
                sink,
            ));
        }
        files.sort();
        self.files = files;
        if self.files.is_empty() {
            return Err(die(
                L,
                1,
                b"the extension's extension payload is empty; add an extension tree to the extension",
             sink));
        }
        if let Some(p) = self.files.iter().find(|p| {
            let s = segs(p);
            s[0] == b"modules" && s.len() == 2
        }) {
            return Err(die(
                L,
                1,
                &q(&[b"malformed payload path: ", p, b" (a module is a folder)"]),
                sink,
            ));
        }
        if let Some(p) = self.files.iter().find(|p| {
            let s = segs(p);
            s[0] == b"storage" && s.len() < 3
        }) {
            return Err(die(
                L,
                1,
                &q(&[
                    b"malformed payload path: ",
                    p,
                    b" (a driver sits under storage/drivers/)",
                ]),
                sink,
            ));
        }
        for (t, p) in &self.m.parts {
            if p.is_empty() {
                return Err(die(
                    L,
                    1,
                    b"the extension manifest carries an empty part",
                    sink,
                ));
            }
            let src = q(&[&self.payload, b"/", p]);
            if !exists(&src) {
                return Err(die(
                    L,
                    1,
                    &q(&[b"declared part is missing: ", t, b" ", p]),
                    sink,
                ));
            }
            if t == b"module" && !is_dir(&src) {
                return Err(die(
                    L,
                    1,
                    &q(&[b"the module part is not a folder: ", p]),
                    sink,
                ));
            }
            if t == b"laws" && !is_file(&src) && !is_dir(&src) {
                return Err(die(
                    L,
                    1,
                    &q(&[b"the laws part is neither a file nor a folder: ", p]),
                    sink,
                ));
            }
        }
        for rel in &self.files {
            let covered =
                self.m.parts.iter().any(|(_, p)| {
                    rel == p || (rel.starts_with(p) && rel.get(p.len()) == Some(&b'/'))
                });
            if !covered {
                return Err(die(
                    L,
                    1,
                    &q(&[b"payload path outside the declared parts: ", rel]),
                    sink,
                ));
            }
        }
        let mut modules: Vec<Vec<u8>> = self
            .files
            .iter()
            .filter_map(|p| segs(p).filter_seg(b"modules", 3, 1))
            .collect();
        modules.sort();
        modules.dedup();
        self.modules = modules;
        let mut drivers: Vec<Vec<u8>> = self
            .files
            .iter()
            .filter_map(|p| {
                let s = segs(p);
                (s.len() >= 3 && s[0] == b"storage" && s[1] == b"drivers").then(|| s[2].to_vec())
            })
            .collect();
        drivers.sort();
        drivers.dedup();
        self.drivers = drivers;
        self.names(sink)?;
        self.reinstall_data(sink)?;
        self.containers_plan(app, sink)?;
        self.dropped_answer(sink)?;
        self.map = self
            .files
            .iter()
            .map(|f| {
                let s = segs(f);
                let mut d = f.clone();
                if s[0] == b"modules" && s.len() >= 2 {
                    if let Some((_, inst)) = self.inames.iter().rev().find(|(o, _)| o == s[1]) {
                        d = q(&[b"modules/", inst, &f[8 + s[1].len()..]]);
                    }
                }
                (f.clone(), d)
            })
            .collect();
        if self.m.kind == b"driver" {
            if self.drivers.len() != 1 || self.drivers[0] != self.m.driver {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"the driver part storage/drivers/",
                        &self.m.driver,
                        b" does not match the payload",
                    ]),
                    sink,
                ));
            }
        } else if !self.drivers.is_empty() {
            return Err(die(
                L,
                1,
                b"a feature extension carries no driver part",
                sink,
            ));
        }
        self.module_checks(sink)?;
        self.roots(sink)?;
        self.driver_checks(sink)?;
        self.paths(sink)?;
        self.binaries(sink)?;
        self.records_plan(sink)
    }

    /// Parse the extension's rhythm files and its modules' shipped declaration files before any
    /// write: a malformed file refuses rc 1 naming the file, with nothing landed.
    fn records_plan(&mut self, sink: &mut Output) -> S<()> {
        let mut rhythms: Vec<(Vec<u8>, Rhythm)> = Vec::new();
        let mut decls: Vec<RecordPlan> = Vec::new();
        // the namespaces whose payload ships a module data file: a declaration is a record of a
        // module's own namespace, so a declaration file whose module ships no data file refuses
        // before any write rather than landing a declaration with no container to declare
        let mut data_ns: Vec<Vec<u8>> = self
            .map
            .iter()
            .filter_map(|(_, rel)| {
                let s = segs(rel);
                (s.len() == 3 && s[0] == b"modules" && s[2] == b"data").then(|| s[1].to_vec())
            })
            .collect();
        data_ns.sort();
        data_ns.dedup();
        for (src, rel) in self.map.clone() {
            let s = segs(&rel);
            if s.len() == 2 && s[0] == b"rhythms" && rel.ends_with(b".md") {
                let fname = s[1];
                let stem = fname.strip_suffix(b".md").unwrap_or(fname);
                let shown = q(&[b".contexture/extensions/", &rel]);
                if !rhythm_records::name_ok(stem) {
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"the rhythm file '",
                            &shown,
                            b"' has a file name that is not a rhythm name (a letter or digit, then letters, digits, underscore, or dash)",
                        ]),
                        sink,
                    ));
                }
                let Ok(bytes) = std::fs::read(path_of(&q(&[&self.payload, b"/", &src]))) else {
                    continue;
                };
                match rhythm_records::parse(&bytes, stem) {
                    Ok(Some(r)) => rhythms.push((stem.to_vec(), r)),
                    Ok(None) => continue,
                    Err(defect) => {
                        return Err(die(
                            L,
                            1,
                            &q(&[b"the rhythm file '", &shown, b"' ", &defect]),
                            sink,
                        ))
                    }
                }
                continue;
            }
            if s.len() >= 4 && s[0] == b"modules" && s[2] == b"declarations" {
                let ns = s[1];
                let shown = q(&[b".contexture/extensions/", &rel]);
                if s.len() != 4 {
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"the declaration file '",
                            &shown,
                            b"' is nested below declarations/ (a module's declaration files sit directly in declarations/)",
                        ]),
                        sink,
                    ));
                }
                if !data_ns.iter().any(|n| n.as_slice() == ns) {
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"the declaration file '",
                            &shown,
                            b"' belongs to namespace '",
                            ns,
                            b"', which ships no module data file (modules/",
                            ns,
                            b"/data)",
                        ]),
                        sink,
                    ));
                }
                let fname = s[3];
                let original = self
                    .inames
                    .iter()
                    .find(|(_, inst)| inst == ns)
                    .map(|(orig, _)| orig.clone())
                    .unwrap_or_else(|| ns.to_vec());
                let Ok(bytes) = std::fs::read(path_of(&q(&[&self.payload, b"/", &src]))) else {
                    continue;
                };
                match rhythm_records::declaration_plan(&bytes, ns, &original, fname, &shown) {
                    Ok((key, content)) => decls.push(RecordPlan {
                        ns: ns.to_vec(),
                        key,
                        content,
                    }),
                    Err(msg) => return Err(die(L, 1, &msg, sink)),
                }
            }
        }
        // an update drops the declaration records the previous version shipped that the new plan
        // no longer carries: the installed module folder still holds the prior declaration files
        // before the overlay replaces them
        let mut stale_decls: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        if self.have_record {
            let mut installed_ns: Vec<Vec<u8>> =
                self.inames.iter().map(|(_, inst)| inst.clone()).collect();
            installed_ns.sort();
            installed_ns.dedup();
            for ns in installed_ns {
                let dir = q(&[&self.ext, b"/modules/", &ns]);
                let old = rhythm_records::module_declaration_keys(&dir, &ns);
                for key in old {
                    let wanted = decls.iter().any(|p| p.ns == ns && p.key == key);
                    if !wanted && !stale_decls.iter().any(|(n, k)| *n == ns && *k == key) {
                        stale_decls.push((ns.clone(), key));
                    }
                }
            }
        }
        self.rhythms = rhythms;
        self.decls = decls;
        self.stale_decls = stale_decls;
        Ok(())
    }

    /// The extension's rhythm records and its modules' declaration records, written untraced
    /// after the overlay lands and before the module hooks run, with one clock reading. A rerun
    /// keeps unchanged records' bytes; changed ones replace theirs untraced.
    fn write_records(&mut self, app: &crate::inputs::App, sink: &mut Output) -> S<()> {
        let now = ctx_storage::sys::universal_now();
        let rhythms = self.rhythms.clone();
        let have_record = self.have_record;
        rhythm_records::write_extension_rhythms(app, &self.pkg, &rhythms, have_record, &now)
            .map_err(|f| Stop::Exit(swire::frame(L, &f, sink)))?;
        for plan in self.decls.clone() {
            let store = Store::open(&app.opened, &app.edge, &plan.ns);
            rhythm_records::put_content(&store, &plan.key, &plan.content, &now)
                .map_err(|f| Stop::Exit(swire::frame(L, &f, sink)))?;
        }
        for (ns, key) in self.stale_decls.clone() {
            let store = Store::open(&app.opened, &app.edge, &ns);
            rhythm_records::delete_if_present(&store, &key)
                .map_err(|f| Stop::Exit(swire::frame(L, &f, sink)))?;
        }
        Ok(())
    }

    /// Whether an installed module name is taken: a builtin, a reserved name, a workspace module,
    /// another extension's module or file, or data another extension kept (this extension's own kept
    /// data of the same module aside).
    fn name_taken(&self, n: &[u8], orig: &[u8]) -> bool {
        if is_builtin(n) || Reserved::load().has(n) {
            return true;
        }
        if exists(&q(&[&under(&self.ws, b".contexture/modules/"), n])) {
            return true;
        }
        let kr = q(&[&self.kept_root, b"/", n]);
        if exists(&kr) {
            let (kp, km) = super::origin(&rec_file(&q(&[&kr, b"/origin"])), n);
            if kp != self.pkg || km != orig {
                return true;
            }
        }
        if exists(&q(&[&self.ext, b"/modules/", n])) {
            let pre = q(&[b".contexture/extensions/modules/", n, b"/"]);
            if !self.record_has_prefix(&pre) {
                return true;
            }
        }
        false
    }

    /// The automatic name of a clashing newcomer: <extension>-<module>, when it meets the module
    /// name rule and nothing holds it; else the refusal names --as.
    fn auto_name(
        &mut self,
        m: &[u8],
        aliases: &mut Vec<(Vec<u8>, Vec<u8>)>,
        sink: &mut Output,
    ) -> S<()> {
        let cand = q(&[&self.pkg, b"-", m]);
        let other = q(&[b"--as=", m, b"=<name>"]);
        if !name_ok(&cand) {
            return Err(die(L,
                1,
                &q(&[
                    b"module name '",
                    m,
                    b"' is taken, and '",
                    &cand,
                    b"' breaks the module name rule (lowercase letters, digits, dot, underscore, and dash, starting with a letter or digit); install it under another name: ",
                    &other,
                ]),
             sink));
        }
        if self.name_taken(&cand, m) || self.modules.iter().any(|x| x != m && *x == cand) {
            return Err(die(
                L,
                1,
                &q(&[
                    b"module name '",
                    m,
                    b"' is taken, and so is '",
                    &cand,
                    b"' (install it under another name: ",
                    &other,
                    b")",
                ]),
                sink,
            ));
        }
        aliases.push((m.to_vec(), cand.clone()));
        self.auto.push((m.to_vec(), cand));
        Ok(())
    }

    /// The install names: the --as pairs, the record's aliases, the kept data's names, and the
    /// automatic name of a clashing newcomer.
    fn names(&mut self, sink: &mut Output) -> S<()> {
        let mut aliases: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        let given = env_bytes("CTX_PACKAGE_AS");
        for pair in given
            .split(|&c| c == b' ' || c == b'\t' || c == b'\n')
            .filter(|t| !t.is_empty())
        {
            if let Some(rest) = pair.strip_prefix(b"container:") {
                let shaped = rest
                    .iter()
                    .enumerate()
                    .any(|(i, &c)| c == b'=' && i >= 1 && i + 1 < rest.len());
                if !shaped {
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"malformed --as '",
                            pair,
                            b"' (--as=container:<name>=<alias>)",
                        ]),
                        sink,
                    ));
                }
                let e = rest.iter().position(|&c| c == b'=').unwrap_or(rest.len());
                let (cn, ca) = (&rest[..e], &rest[e + 1..]);
                if !swire::word_ok(cn) || !swire::word_ok(ca) {
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"malformed --as '",
                            pair,
                            b"': a container name is letters, digits, underscore, and dash, starting with a letter or digit",
                        ]),
                     sink));
                }
                if cn == b"containers" || ca == b"containers" {
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"malformed --as '",
                            pair,
                            b"': 'containers' is the store's reserved name",
                        ]),
                        sink,
                    ));
                }
                if self.caliases.iter().any(|(o, _)| o == cn) {
                    return Err(die(
                        L,
                        1,
                        &q(&[b"--as names the container '", cn, b"' twice"]),
                        sink,
                    ));
                }
                if self.caliases.iter().any(|(_, a)| a == ca) {
                    return Err(die(
                        L,
                        1,
                        &q(&[b"--as names the alias '", ca, b"' twice"]),
                        sink,
                    ));
                }
                self.caliases.push((cn.to_vec(), ca.to_vec()));
                continue;
            }
            let ok = pair
                .iter()
                .enumerate()
                .any(|(i, &c)| c == b'=' && i >= 1 && i + 1 < pair.len());
            if !ok {
                return Err(die(
                    L,
                    1,
                    &q(&[b"malformed --as '", pair, b"' (--as=<module>=<alias>)"]),
                    sink,
                ));
            }
            let e = pair.iter().position(|&c| c == b'=').unwrap_or(0);
            let (am, aa) = (&pair[..e], &pair[e + 1..]);
            if !self.modules.iter().any(|m| m == am) {
                return Err(die(
                    L,
                    1,
                    &q(&[b"--as names no module of the extension: '", am, b"'"]),
                    sink,
                ));
            }
            if aliases.iter().any(|(o, _)| o == am) {
                return Err(die(
                    L,
                    1,
                    &q(&[b"--as names the module '", am, b"' twice"]),
                    sink,
                ));
            }
            aliases.push((am.to_vec(), aa.to_vec()));
        }
        if self.have_record {
            for r in &self.record {
                if r.f.len() == 3 && r.f[0] == b"module" {
                    let (inst, orig) = (&r.f[1], &r.f[2]);
                    if self.modules.contains(orig) && !aliases.iter().any(|(o, _)| o == orig) {
                        aliases.push((orig.clone(), inst.clone()));
                    }
                }
            }
        }
        let mut kept_own = Vec::new();
        if is_dir(&self.kept_root) {
            for kn in ctx_storage::sys::glob_names(&self.kept_root, b"origin") {
                let o = q(&[&self.kept_root, b"/", &kn, b"/origin"]);
                if !is_file(&o) {
                    continue;
                }
                let (pk, m) = super::origin(&rec_file(&o), &kn);
                if pk == self.pkg && !m.is_empty() {
                    kept_own.push((m, kn));
                }
            }
        }
        for (km, kn) in kept_own {
            if !self.modules.contains(&km) {
                continue;
            }
            match Self::alias_of(&aliases, &km) {
                None => aliases.push((km.clone(), kn.clone())),
                Some(ka) if ka != kn => {
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"module '",
                            &km,
                            b"' has kept data under the name '",
                            &kn,
                            b"', so it returns under that name: --as=",
                            &km,
                            b"=",
                            &kn,
                            b" (or delete the kept data first: ctx extension uninstall ",
                            &self.pkg,
                            b" --delete-data)",
                        ]),
                        sink,
                    ))
                }
                Some(_) => {}
            }
            if !self.files.contains(&q(&[b"modules/", &km, b"/data"])) {
                return Err(self.kept_back_refuse(
                    &km,
                    &kn,
                    b"this version carries no data file for it",
                    sink,
                ));
            }
            self.kept_return.push((km, kn));
        }
        let modules = self.modules.clone();
        for m in &modules {
            if aliases.iter().any(|(o, _)| o == m) || !name_ok(m) || !self.name_taken(m, m) {
                continue;
            }
            self.auto_name(m, &mut aliases, sink)?;
        }
        self.inames = self
            .modules
            .iter()
            .map(|m| {
                (
                    m.clone(),
                    aliases
                        .iter()
                        .rev()
                        .find(|(o, _)| o == m)
                        .map(|(_, a)| a.clone())
                        .unwrap_or_else(|| m.clone()),
                )
            })
            .collect();
        let mut inst: Vec<&Vec<u8>> = self.inames.iter().map(|(_, i)| i).collect();
        inst.sort();
        if let Some(w) = inst.windows(2).find(|w| w[0] == w[1]) {
            return Err(die(
                L,
                1,
                &q(&[
                    b"two modules of the extension would install as '",
                    w[0],
                    b"' (name each with its own --as=<module>=<name>)",
                ]),
                sink,
            ));
        }
        Ok(())
    }

    /// A re-install never leaves an installed module's data undeclared while it holds a key.
    fn reinstall_data(&mut self, sink: &mut Output) -> S<()> {
        if !self.have_record {
            return Ok(());
        }
        let mut orig: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        let mut d: Vec<Vec<u8>> = Vec::new();
        for r in &self.record {
            if r.f.len() == 3 && r.f[0] == b"module" {
                orig.retain(|(k, _)| k != &r.f[1]);
                orig.push((r.f[1].clone(), r.f[2].clone()));
            } else if r.f.len() >= 4 && r.f[0] == b"file" {
                let a = segs(&r.f[3]);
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
        for dn in d {
            let dor = orig
                .iter()
                .find(|(k, _)| *k == dn)
                .map(|(_, o)| o.clone())
                .unwrap_or_else(|| dn.clone());
            if !is_file(&q(&[&self.ext, b"/modules/", &dn, b"/data"])) {
                continue;
            }
            if let Some((keeps, _)) = self.inames.iter().find(|(_, i)| *i == dn) {
                if self.files.contains(&q(&[b"modules/", keeps, b"/data"])) {
                    continue;
                }
            }
            let dc = self.clear_count(&dn, sink)?;
            if dc == b"0" {
                continue;
            }
            return Err(die(L,
                1,
                &q(&[
                    b"the re-install would leave the data of module '",
                    &dor,
                    b"' (namespace '",
                    &dn,
                    b"', ",
                    &super::keys_text(&dc),
                    b") undeclared; uninstall the extension with --keep-data or --delete-data as the human answers, then install it",
                ]),
             sink));
        }
        Ok(())
    }

    /// The containers a '# container:' line declares: its name and declaration file read and
    /// validated before any write, the installed name its record or --as gives it, and the
    /// clash a live declaration of another name or owner makes, folded ASCII case; a dropped
    /// declaration is free and no name is renamed automatically.
    fn containers_plan(&mut self, app: &crate::inputs::App, sink: &mut Output) -> S<()> {
        for (orig, _) in &self.caliases {
            if !self.m.containers.iter().any(|c| c.name == *orig) {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"--as=container: names no container of the extension: '",
                        orig,
                        b"'",
                    ]),
                    sink,
                ));
            }
        }
        if self.m.containers.is_empty() && !self.have_record {
            return Ok(());
        }
        let store = Store::open(&app.opened, &app.edge, swire::NS);
        let keys = match swire::keys(&store, b"containers/", L, sink) {
            Ok(v) => v,
            Err(rc) => return Err(Stop::Exit(rc)),
        };
        let refs: Vec<&[u8]> = keys.iter().map(|k| k.as_slice()).collect();
        let values = store
            .get_many(&refs)
            .map_err(|f| Stop::Exit(swire::frame(L, &f, sink)))?;
        let mut existing: Vec<ConEx> = Vec::new();
        for (i, k) in keys.iter().enumerate() {
            let raw = values.get(i).cloned().flatten().unwrap_or_default();
            let rec = records::parse(&raw).map_err(|e| {
                die(
                    L,
                    1,
                    &q(&[
                        b"the container declaration '",
                        k.strip_prefix(b"containers/").unwrap_or(k),
                        b"' cannot be read (",
                        &ctx_record::refusal::store_text_body(&e.kind, e.line),
                        b")",
                    ]),
                    sink,
                )
            })?;
            existing.push(ConEx {
                name: k.strip_prefix(b"containers/").unwrap_or(k).to_vec(),
                live: rec.value(b"state") != b"dropped",
                owner: rec.value(b"owner"),
                migrated: false,
            });
        }
        let migrated = match swire::migrated_declarations(&store, L, sink) {
            Ok(v) => v,
            Err(rc) => return Err(Stop::Exit(rc)),
        };
        for (name, raw) in migrated {
            let rec = records::parse(&raw).map_err(|e| {
                die(
                    L,
                    1,
                    &q(&[
                        b"the container declaration '",
                        &name,
                        b"' cannot be read (",
                        &ctx_record::refusal::store_text_body(&e.kind, e.line),
                        b")",
                    ]),
                    sink,
                )
            })?;
            let live = rec.value(b"state") != b"dropped";
            let owner = rec.value(b"owner");
            if let Some(e) = existing.iter_mut().find(|e| e.name == name) {
                e.live = live;
                e.owner = owner;
                e.migrated = true;
            } else {
                existing.push(ConEx {
                    name,
                    live,
                    owner,
                    migrated: true,
                });
            }
        }
        let declared = self.m.containers.clone();
        for r in &self.record {
            if r.f.len() != 3 || r.f[0] != b"container" {
                continue;
            }
            if declared.iter().any(|c| c.name == r.f[2]) {
                continue;
            }
            let live = existing.iter().find(|c| {
                c.live
                    && c.name.as_slice() == r.f[1].as_slice()
                    && c.owner.as_slice() == self.pkg.as_slice()
            });
            if live.is_some() {
                let n = crate::store_verbs::declaration::count(&store, &r.f[1], L, sink)
                    .unwrap_or(usize::MAX);
                self.dropped.push((r.f[1].clone(), r.f[2].clone(), n));
            }
        }
        let mut planned: Vec<Vec<u8>> = Vec::new();
        for c in &declared {
            let file = q(&[&self.pkg_root, b"/", &c.file]);
            if !is_file(&file) {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"the container declaration file '",
                        &c.file,
                        b"' is missing from the extension folder",
                    ]),
                    sink,
                ));
            }
            let bytes = std::fs::read(path_of(&file)).unwrap_or_default();
            if let Err(m) = crate::store_verbs::declaration::declaration(&bytes) {
                return Err(die(
                    L,
                    1,
                    &q(&[b"the container declaration '", &c.file, b"': ", &m]),
                    sink,
                ));
            }
            let recorded = self
                .record
                .iter()
                .rev()
                .find(|r| r.f.len() == 3 && r.f[0] == b"container" && r.f[2] == c.name)
                .map(|r| r.f[1].clone());
            let recorded_live = recorded.as_ref().is_some_and(|r| {
                existing.iter().any(|c| {
                    c.live
                        && c.name.as_slice() == r.as_slice()
                        && c.owner.as_slice() == self.pkg.as_slice()
                })
            });
            let given = self
                .caliases
                .iter()
                .rev()
                .find(|(o, _)| *o == c.name)
                .map(|(_, a)| a.clone());
            if let (Some(g), Some(r)) = (&given, &recorded) {
                if g != r && recorded_live {
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"container '",
                            &c.name,
                            b"' is installed as '",
                            r,
                            b"' (a container name is not changed in place: --as=container:",
                            &c.name,
                            b"=",
                            r,
                            b" keeps it)",
                        ]),
                        sink,
                    ));
                }
            }
            let target = if recorded_live {
                given.clone().or(recorded).unwrap_or_else(|| c.name.clone())
            } else {
                given.clone().unwrap_or_else(|| c.name.clone())
            };
            if !swire::word_ok(&target) {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"malformed container name '",
                        &target,
                        b"' (letters, digits, underscore, and dash, starting with a letter or digit)",
                    ]),
                 sink));
            }
            if target == b"containers" {
                return Err(die(
                    L,
                    1,
                    b"the container name 'containers' is the store's reserved name",
                    sink,
                ));
            }
            let folded = swire::lower(&target);
            if let Some(con) = existing
                .iter()
                .find(|c| c.live && swire::lower(&c.name) == folded)
            {
                if !(con.name.as_slice() == target.as_slice()
                    && con.owner.as_slice() == self.pkg.as_slice())
                {
                    let who = if con.owner.is_empty() {
                        b"as a workspace container".to_vec()
                    } else {
                        q(&[b"by extension '", &con.owner, b"'"])
                    };
                    let ask = if given.is_some() {
                        q(&[
                            b"choose another alias: --as=container:",
                            &c.name,
                            b"=<alias>",
                        ])
                    } else {
                        q(&[
                            b"install it under another name: --as=container:",
                            &c.name,
                            b"=<alias>",
                        ])
                    };
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"container name '",
                            &target,
                            b"' is taken ",
                            &who,
                            b"; ",
                            &ask,
                        ]),
                        sink,
                    ));
                }
            }
            if planned.iter().any(|p| swire::lower(p) == folded) {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"two containers of the extension would install as '",
                        &target,
                        b"' (give one another name: --as=container:",
                        &c.name,
                        b"=<alias>)",
                    ]),
                    sink,
                ));
            }
            planned.push(target.clone());
            let migrated = existing.iter().any(|e| e.name == target && e.migrated);
            self.cons.push(ConPlan {
                name: target,
                orig: c.name.clone(),
                file: c.file.clone(),
                migrated,
            });
        }
        Ok(())
    }

    /// The declaration record bytes for an installed container on a migrated `_decl/<name>`
    /// declaration: a dropped declaration is taken over as a new record born at the version after
    /// its last one with the old traces kept, a live one this extension owns changes in place
    /// keeping its birth and raising its version when its fields or owner change; an unchanged
    /// declaration keeps its stored bytes. Untraced like every installer declaration write.
    fn write_migrated_declaration(
        &self,
        name: &[u8],
        file: &[u8],
        now: &[u8],
        app: &crate::inputs::App,
        sink: &mut Output,
    ) -> S<()> {
        let path = q(&[&self.pkg_root, b"/", file]);
        let bytes = std::fs::read(path_of(&path)).unwrap_or_default();
        let decl = match crate::store_verbs::declaration::declaration(&bytes) {
            Ok(d) => d,
            Err(m) => {
                return Err(die(
                    L,
                    1,
                    &q(&[b"the container declaration '", file, b"': ", &m]),
                    sink,
                ))
            }
        };
        let core = records::parse(&decl).map_err(|e| {
            die(
                L,
                1,
                &q(&[
                    b"the container declaration '",
                    file,
                    b"': ",
                    &ctx_record::refusal::store_text_body(&e.kind, e.line),
                ]),
                sink,
            )
        })?;
        let description = core.value(b"description");
        let minting = core.value(b"minting");
        let fields = core.values(b"fields");
        let key = q(&[b"_decl/", name]);
        let store = Store::open(&app.opened, &app.edge, swire::NS);
        let old_raw = match store.record_get(&key) {
            Ok(v) => v,
            Err(f) => return Err(Stop::Exit(swire::frame(L, &f, sink))),
        };
        let mut new_dr = DeclarationRecord::new(b"store", b"", name, &description, &minting)
            .with_fields(fields)
            .with_owner(self.pkg.clone());
        let (born, version) = match &old_raw {
            Some(raw) => {
                let old_dr = match DeclarationRecord::parse_at(b"store", &key, raw) {
                    Ok(d) => d,
                    Err(e) => {
                        return Err(die(
                            L,
                            1,
                            &q(&[
                                b"the container declaration '",
                                name,
                                b"' cannot be read (",
                                &ctx_record::refusal::store_text_body(&e.kind, e.line),
                                b")",
                            ]),
                            sink,
                        ))
                    }
                };
                if let Some(orig) = &old_dr.original {
                    new_dr = new_dr.with_original(orig.clone());
                }
                let dropped = old_dr.state.as_deref() == Some(b"dropped");
                let old_rec = match records::parse(raw) {
                    Ok(r) => r,
                    Err(e) => {
                        return Err(die(
                            L,
                            1,
                            &q(&[
                                b"the container declaration '",
                                name,
                                b"' cannot be read (",
                                &ctx_record::refusal::store_text_body(&e.kind, e.line),
                                b")",
                            ]),
                            sink,
                        ))
                    }
                };
                if !dropped {
                    let proto = new_dr.clone().emit();
                    let new_rec = records::parse(&proto).map_err(|e| {
                        die(
                            L,
                            1,
                            &q(&[
                                b"the container declaration '",
                                name,
                                b"' cannot be read (",
                                &ctx_record::refusal::store_text_body(&e.kind, e.line),
                                b")",
                            ]),
                            sink,
                        )
                    })?;
                    if ctx_core::record_write::mechanical::content_equal(&old_rec, &new_rec, None) {
                        return Ok(());
                    }
                }
                let old_ver = ctx_core::record_write::mechanical::version_of(&old_rec);
                let old_born = old_rec.value(b"_born");
                let born = if dropped {
                    Some(now.to_vec())
                } else if old_born.is_empty() {
                    None
                } else {
                    Some(old_born)
                };
                (born, old_ver.saturating_add(1))
            }
            None => (Some(now.to_vec()), 1),
        };
        let mut mechanical = Vec::new();
        if let Some(b) = born {
            mechanical.push(Field::line(b"_born", vec![b]));
        }
        mechanical.push(Field::line(b"_changed", vec![now.to_vec()]));
        mechanical.push(Field::line(b"_change", vec![b"not_said".to_vec()]));
        mechanical.push(Field::line(
            b"_version",
            vec![version.to_string().into_bytes()],
        ));
        let new_dr = new_dr.with_mechanical(mechanical);
        let out = new_dr.emit();
        if let Err(e) = DeclarationRecord::parse_at(b"store", &key, &out) {
            return Err(die(
                L,
                1,
                &q(&[
                    b"the container declaration '",
                    name,
                    b"' cannot be read (",
                    &ctx_record::refusal::store_text_body(&e.kind, e.line),
                    b")",
                ]),
                sink,
            ));
        }
        store
            .record_put(&key, &out)
            .map_err(|f| Stop::Exit(swire::frame(L, &f, sink)))
    }

    /// The containers' declarations written with this extension as their owner, through the
    /// store's internal entry: after the overlay's commit, before the module hooks run.
    fn declare_containers(&mut self, app: &crate::inputs::App, sink: &mut Output) -> S<()> {
        let cons = self.cons.clone();
        let now = ctx_storage::sys::universal_now();
        for c in cons {
            if c.migrated {
                self.write_migrated_declaration(&c.name, &c.file, &now, app, sink)?;
                continue;
            }
            let file = q(&[&self.pkg_root, b"/", &c.file]);
            let mut cmd = Command::new(path_of(&self.ctx_bin));
            cmd.arg("_store")
                .arg("own")
                .arg(path_of(&c.name))
                .arg(path_of(&self.pkg))
                .arg(path_of(&file))
                .current_dir(path_of(&self.ws))
                .env("CTX_ROOT", path_of(&self.ws))
                .env("CTX_EXTENSION_INSTALL", path_of(&self.pkg))
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped());
            let out = match super::spawn(&mut cmd) {
                Ok(child) => child.wait_with_output(),
                Err(_) => {
                    return Err(die(
                        L,
                        2,
                        &q(&[
                            b"cannot start the container declaration of '",
                            &c.name,
                            b"'",
                        ]),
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
                        &q(&[
                            b"cannot read the container declaration answer of '",
                            &c.name,
                            b"'",
                        ]),
                        sink,
                    ))
                }
            };
            if !out.status.success() {
                let rc = status_rc(out.status);
                let first = out
                    .stderr
                    .split(|&b| b == b'\n')
                    .find(|l| !l.is_empty())
                    .unwrap_or(b"refused");
                return Err(die(
                    L,
                    if rc >= 2 { 2 } else { 1 },
                    &q(&[
                        b"the container '",
                        &c.orig,
                        b"' was not declared: ",
                        first,
                        b" (the overlay and its record are in place; fix the declaration and run the install again to declare it)",
                    ]),
                 sink));
            }
        }
        Ok(())
    }

    /// The containers the new manifest no longer declares, when the record held them and the
    /// store still has them live: the answer is the human's, asked before any write, never
    /// defaulted. Keep leaves the declaration live and owned; delete removes its records and
    /// drops it.
    fn dropped_answer(&mut self, sink: &mut Output) -> S<()> {
        if self.dropped.is_empty() {
            return Ok(());
        }
        let given = env_bytes("CTX_PACKAGE_DATA");
        let answer = match given.as_slice() {
            b"" => {
                let list = self
                    .dropped
                    .iter()
                    .map(|(n, _, c)| {
                        let count = if *c == usize::MAX {
                            b"an unknown number of records".to_vec()
                        } else if *c == 1 {
                            b"1 record".to_vec()
                        } else {
                            q(&[c.to_string().as_bytes(), b" records"])
                        };
                        q(&[n, b" (", &count, b")"])
                    })
                    .collect::<Vec<_>>()
                    .join(&b", "[..]);
                let subject = q(&[
                    b"the install no longer declares the extension's container(s): ",
                    &list,
                ]);
                crate::config::answer::choose(
                    L,
                    &subject,
                    b"keep",
                    b"--keep-data",
                    b"delete",
                    b"--delete-data",
                    sink,
                )
                .map_err(Stop::Exit)?
            }
            b"keep" => b"keep".to_vec(),
            b"delete" => b"delete".to_vec(),
            other => {
                return Err(die(
                    L,
                    1,
                    &q(&[b"malformed data answer '", other, b"' (keep or delete)"]),
                    sink,
                ))
            }
        };
        self.drop_answer = answer;
        Ok(())
    }

    /// The dropped containers the answer deletes: each cleared and dropped through the private
    /// entry after the overlay's record; keep says so and leaves the declaration live and owned.
    fn drop_deleted(&mut self, sink: &mut Output) -> S<()> {
        for (name, orig, n) in self.dropped.clone() {
            let count = if n == usize::MAX {
                b"an unknown number of records".to_vec()
            } else if n == 1 {
                b"1 record".to_vec()
            } else {
                q(&[n.to_string().as_bytes(), b" records"])
            };
            if self.drop_answer == b"keep" {
                super::answer(
                    &q(&[
                        b"extension-install: kept the container '",
                        &orig,
                        b"' (",
                        &count,
                        b"); it stays owned by '",
                        &self.pkg,
                        b"'\n",
                    ]),
                    sink,
                );
                continue;
            }
            if self.drop_answer != b"delete" {
                continue;
            }
            let mut drop_cmd = Command::new(path_of(&self.ctx_bin));
            drop_cmd
                .arg("_store")
                .arg("drop")
                .arg(path_of(&name))
                .arg(path_of(&self.pkg))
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
                        &q(&[b"cannot start dropping the container '", &orig, b"'"]),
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
                        &q(&[b"cannot read the container drop answer of '", &orig, b"'"]),
                        sink,
                    ))
                }
            };
            if !out.status.success() {
                let rc = status_rc(out.status);
                let first = out
                    .stderr
                    .split(|&b| b == b'\n')
                    .find(|l| !l.is_empty())
                    .unwrap_or(b"refused");
                return Err(die(
                    L,
                    if rc >= 2 { 2 } else { 1 },
                    &q(&[
                        b"the container '",
                        &orig,
                        b"' was not dropped: ",
                        first,
                        b" (the overlay and its record are in place; the container stays live and owned: run ctx extension uninstall ",
                        &self.pkg,
                        b" --delete-data to drop it)",
                    ]),
                 sink));
            }
            super::answer(
                &q(&[
                    b"extension-install: deleted the container '",
                    &orig,
                    b"' (",
                    &count,
                    b")\n",
                ]),
                sink,
            );
        }
        Ok(())
    }

    fn module_checks(&self, sink: &mut Output) -> S<()> {
        let reserved = Reserved::load();
        for (mo, mname) in &self.inames {
            if !name_ok(mname) {
                return Err(die(L,
                    1,
                    &q(&[b"malformed module name '", mname, b"': a module name is lowercase letters, digits, dot, underscore, and dash, starting with a letter or digit"]),
                 sink));
            }
            let other = q(&[b"--as=", mo, b"=<name>"]);
            if is_builtin(mname) {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"module name '",
                        mname,
                        b"' collides with a builtin (install it under another name: ",
                        &other,
                        b")",
                    ]),
                    sink,
                ));
            }
            let mdir = q(&[&self.payload, b"/modules/", mo]);
            if (is_file(&q(&[&mdir, b"/module"])) || is_dir(&q(&[&mdir, b"/scripts"])))
                && !self
                    .m
                    .parts
                    .iter()
                    .any(|(t, p)| t == b"module" && *p == q(&[b"modules/", mo]))
            {
                return Err(die(
                    L,
                    1,
                    &q(&[b"module '", mo, b"' is not declared as a module part"]),
                    sink,
                ));
            }
            if reserved.has(mname) {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"module name '",
                        mname,
                        b"' is a reserved name (install it under another name: ",
                        &other,
                        b")",
                    ]),
                    sink,
                ));
            }
            if exists(&q(&[&under(&self.ws, b".contexture/modules/"), mname])) {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"module name '",
                        mname,
                        b"' collides with a workspace module (install it under another name: ",
                        &other,
                        b")",
                    ]),
                    sink,
                ));
            }
            let kr = q(&[&self.kept_root, b"/", mname]);
            if exists(&kr) {
                let (kp, km) = super::origin(&rec_file(&q(&[&kr, b"/origin"])), mname);
                if kp != self.pkg || km != *mo {
                    let kp = if kp.is_empty() {
                        b"unknown".to_vec()
                    } else {
                        kp
                    };
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"module name '",
                            mname,
                            b"' holds data that extension '",
                            &kp,
                            b"' kept at its uninstall (install it under another name: ",
                            &other,
                            b")",
                        ]),
                        sink,
                    ));
                }
            }
            if exists(&q(&[&self.ext, b"/modules/", mname])) {
                let pre = q(&[b".contexture/extensions/modules/", mname, b"/"]);
                if !self.record_has_prefix(&pre) {
                    if let Some(o) = self.other(&pre, true) {
                        return Err(die(
                            L,
                            1,
                            &q(&[
                                b"another extension's module '",
                                mname,
                                b"' (recorded by ",
                                &o,
                                b"; install it under another name: ",
                                &other,
                                b")",
                            ]),
                            sink,
                        ));
                    }
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"existing non-recorded file 'modules/",
                            mname,
                            b"' in the extension root (uninstall or remove it first)",
                        ]),
                        sink,
                    ));
                }
            }
            if is_file(&q(&[&mdir, b"/module"])) {
                if let Err(e) = crate::discovery::manifest(&q(&[&mdir, b"/module"])) {
                    return Err(die(
                        L,
                        1,
                        &q(&[b"malformed module '", mo, b"': module-file: error: ", &e]),
                        sink,
                    ));
                }
            } else if is_dir(&q(&[&mdir, b"/scripts"])) {
                return Err(die(
                    L,
                    1,
                    &q(&[b"module '", mo, b"' ships scripts/ without a module file"]),
                    sink,
                ));
            }
        }
        Ok(())
    }

    /// The storage roots: a root another installed module resolves to, kept data holds, or two
    /// modules of the extension share refuses naming --as; an unread root cannot be checked.
    fn roots(&mut self, sink: &mut Output) -> S<()> {
        let sd = placed(&under(&self.ws, b".contexture/storage/scripts/store-data"));
        let has_data = self.files.iter().any(|p| {
            let s = segs(p);
            s.len() == 3 && s[0] == b"modules" && s[2] == b"data"
        });
        if !searchable(&sd) || !has_data {
            return Ok(());
        }
        let sw = q(&[&self.scratch, b"/roots"]);
        let mut stage_fail = || die(L, 2, b"cannot stage the storage root check", sink);
        if !mkdir_p(&q(&[&sw, b"/.contexture/modules"]))
            || !mkdir_p(&q(&[&sw, b"/.contexture/extensions/.state"]))
        {
            return Err(stage_fail());
        }
        let mut rec = Vec::new();
        for (mo, mname) in &self.inames {
            let src = q(&[&self.payload, b"/modules/", mo, b"/data"]);
            if !is_file(&src) {
                continue;
            }
            let d = q(&[&sw, b"/.contexture/extensions/modules/", mname]);
            if !mkdir_p(&d) || std::fs::copy(path_of(&src), path_of(&q(&[&d, b"/data"]))).is_err() {
                return Err(stage_fail());
            }
            rec.extend_from_slice(&q(&[b"module ", mname, b" ", mo, b"\n"]));
            if std::fs::write(
                path_of(&q(&[
                    &sw,
                    b"/.contexture/extensions/.state/",
                    &self.pkg,
                    b".files",
                ])),
                &rec,
            )
            .is_err()
            {
                return Err(stage_fail());
            }
        }
        let why = |err: &[u8]| -> Vec<u8> {
            ctx_storage::datafile::records(err)
                .into_iter()
                .find_map(|l| l.strip_prefix(b"store-data: ").map(<[u8]>::to_vec))
                .unwrap_or_default()
        };
        let new = ctx_storage::store_data::list(&sw);
        let (rc, new_rows, new_err) = (new.rc, new.stdout, new.stderr);
        if rc != 0 {
            let rc = if rc == 1 { 1 } else { 2 };
            return Err(die(L, rc, &q(&[b"a module data file of the extension cannot be read, so its storage roots cannot be checked (", &why(&new_err), b")"]), sink));
        }
        let mut own: Vec<Vec<u8>> = Vec::new();
        if self.have_record {
            for r in &self.record {
                if r.f.len() >= 4 && r.f[0] == b"file" {
                    let a = segs(&r.f[3]);
                    if a.len() >= 5
                        && a[0] == b".contexture"
                        && a[1] == b"extensions"
                        && a[2] == b"modules"
                    {
                        own.push(a[3].to_vec());
                    }
                }
            }
        }
        own.extend(self.kept_return.iter().map(|(_, kn)| kn.clone()));
        let kept_rows = ctx_storage::store_data::retained(&self.ws).stdout;
        let kept_pkg = |ns: &[u8]| -> Vec<u8> {
            ctx_storage::datafile::records(&kept_rows)
                .into_iter()
                .map(|l| l.split(|&c| c == b'\t').collect::<Vec<_>>())
                .find(|f| f[0] == ns)
                .and_then(|f| f.get(1).map(|v| v.to_vec()))
                .unwrap_or_default()
        };
        let old = ctx_storage::store_data::list(&self.ws);
        let (rc, old_rows, old_err) = (old.rc, old.stdout, old.stderr);
        if rc != 0 {
            let mut left = Vec::new();
            for l in ctx_storage::datafile::records(&old_err) {
                let Some(m) = l.strip_prefix(b"store-data: ") else {
                    continue;
                };
                if let Some(rest) = m.strip_prefix(b"namespace '") {
                    let ns = &rest[..rest.iter().position(|&c| c == b'\'').unwrap_or(rest.len())];
                    if own.iter().any(|o| o == ns) {
                        continue;
                    }
                }
                left = m.to_vec();
                break;
            }
            let lns = left
                .strip_prefix(b"namespace '")
                .map(|s| s[..s.iter().position(|&c| c == b'\'').unwrap_or(s.len())].to_vec())
                .unwrap_or_default();
            let lkp = if !lns.is_empty() && is_file(&q(&[&self.kept_root, b"/", &lns, b"/data"])) {
                kept_pkg(&lns)
            } else {
                Vec::new()
            };
            let lwhy = find(&left, b"': ")
                .map(|i| left[i + 3..].to_vec())
                .unwrap_or_else(|| left.clone());
            if !lkp.is_empty() {
                return Err(die(
                    L,
                    2,
                    &q(&[
                        b"the data extension '",
                        &lkp,
                        b"' kept under namespace '",
                        &lns,
                        b"' has a declaration the storage core cannot read (",
                        &lwhy,
                        b"), so the storage roots cannot be checked; install ",
                        &lkp,
                        b" again to take it back, which repairs it",
                    ]),
                    sink,
                ));
            }
            if rc != 1 || !left.is_empty() {
                let w = if left.is_empty() { why(&old_err) } else { left };
                return Err(die(L, 2, &q(&[b"a module data file of the workspace cannot be read, so the storage roots cannot be checked (", &w, b"); fix that module's data file first"]), sink));
            }
        }
        let rows = |b: &[u8]| -> Vec<Vec<Vec<u8>>> {
            ctx_storage::datafile::records(b)
                .into_iter()
                .map(|l| l.split(|&c| c == b'\t').map(<[u8]>::to_vec).collect())
                .collect()
        };
        let (old, new) = (rows(&old_rows), rows(&new_rows));
        let row = |rs: &Vec<Vec<Vec<u8>>>, ns: &[u8]| -> Vec<u8> {
            rs.iter()
                .find(|f| f[0] == ns)
                .map(|f| f[1..].join(&b"' and '"[..]))
                .unwrap_or_default()
        };
        for (km, kn) in &self.kept_return {
            let (kr, nr) = (row(&old, kn), row(&new, kn));
            if !kr.is_empty() && kr != nr {
                return Err(self.kept_back_refuse(
                    km,
                    kn,
                    &q(&[
                        b"this version stores it under '",
                        &nr,
                        b"' where the kept data lies under '",
                        &kr,
                        b"'",
                    ]),
                    sink,
                ));
            }
        }
        let mut held_by: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for f in &old {
            if own.contains(&f[0]) {
                continue;
            }
            for r in f.iter().skip(1).filter(|r| !r.is_empty()) {
                held_by.retain(|(k, _)| k != r);
                held_by.push((r.clone(), f[0].clone()));
            }
        }
        let orig_of = |ns: &[u8]| {
            self.inames
                .iter()
                .rev()
                .find(|(_, i)| i == ns)
                .map(|(o, _)| o.clone())
                .unwrap_or_default()
        };
        let mut mine: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        let mut clash: Option<(Vec<u8>, Vec<u8>, Vec<u8>)> = None;
        'rows: for f in &new {
            let o = orig_of(&f[0]);
            for r in f.iter().skip(1).filter(|r| !r.is_empty()) {
                if let Some((_, h)) = held_by.iter().find(|(k, _)| k == r) {
                    clash = Some((o.clone(), r.clone(), h.clone()));
                    break 'rows;
                }
                if let Some((_, m)) = mine.iter().find(|(k, _)| k == r) {
                    clash = Some((o.clone(), r.clone(), q(&[b"@", m])));
                    break 'rows;
                }
            }
            for r in f.iter().skip(1).filter(|r| !r.is_empty()) {
                mine.retain(|(k, _)| k != r);
                mine.push((r.clone(), o.clone()));
            }
        }
        if let Some((cm, cr, co)) = clash {
            let as_ = q(&[b" (install it under another name: --as=", &cm, b"=<name>)"]);
            if let Some(m) = co.strip_prefix(b"@") {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"two modules of the extension would store under the root '",
                        &cr,
                        b"', '",
                        m,
                        b"' and '",
                        &cm,
                        b"' (install one under another name: --as=",
                        &cm,
                        b"=<name>)",
                    ]),
                    sink,
                ));
            }
            let ckp = kept_pkg(&co);
            if !ckp.is_empty() {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"module '",
                        &cm,
                        b"' would store under the root '",
                        &cr,
                        b"', which holds the data of namespace '",
                        &co,
                        b"' that extension '",
                        &ckp,
                        b"' kept at its uninstall",
                        &as_,
                    ]),
                    sink,
                ));
            }
            return Err(die(
                L,
                1,
                &q(&[
                    b"module '",
                    &cm,
                    b"' would store under the root '",
                    &cr,
                    b"', which the installed module '",
                    &co,
                    b"' stores under",
                    &as_,
                ]),
                sink,
            ));
        }
        Ok(())
    }

    fn driver_checks(&self, sink: &mut Output) -> S<()> {
        for d in &self.drivers {
            if d.is_empty() || d[0] == b'.' {
                return Err(die(L, 1, &q(&[b"malformed driver name '", d, b"'"]), sink));
            }
            if !d
                .iter()
                .all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"malformed driver name '",
                        d,
                        b"' (letters, digits, dot, underscore, hyphen)",
                    ]),
                    sink,
                ));
            }
            if d == b"posix" {
                return Err(die(
                    L,
                    1,
                    b"driver name 'posix' collides with the core posix driver",
                    sink,
                ));
            }
            if exists(&q(&[&self.ext, b"/storage/drivers/", d])) {
                let pre = q(&[b".contexture/extensions/storage/drivers/", d, b"/"]);
                if !self.record_has_prefix(&pre) {
                    if let Some(o) = self.other(&pre, true) {
                        return Err(die(
                            L,
                            1,
                            &q(&[
                                b"another extension's driver '",
                                d,
                                b"' (recorded by ",
                                &o,
                                b"); uninstall that extension first",
                            ]),
                            sink,
                        ));
                    }
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"existing non-recorded file 'storage/drivers/",
                            d,
                            b"' in the extension root (uninstall or remove it first)",
                        ]),
                        sink,
                    ));
                }
            }
            let single = q(&[&self.payload, b"/storage/drivers/", d]);
            if is_file(&single) {
                if !searchable(&single) {
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"driver '",
                            d,
                            b"' has no executable at storage/drivers/",
                            d,
                        ]),
                        sink,
                    ));
                }
            } else if !searchable(&placed(&q(&[&single, b"/driver"]))) {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"driver '",
                        d,
                        b"' has no executable at storage/drivers/",
                        d,
                        b"/driver",
                    ]),
                    sink,
                ));
            }
        }
        Ok(())
    }

    fn paths(&mut self, sink: &mut Output) -> S<()> {
        for (src, rel) in &self.map {
            for r in [src, rel] {
                if r.is_empty() || r[0] == b'/' {
                    return Err(die(L, 1, &q(&[b"malformed payload path '", r, b"'"]), sink));
                }
                if r.iter()
                    .any(|&c| c == b' ' || (b'\t'..=b'\r').contains(&c) || c < 32 || c == 127)
                {
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"malformed payload path '",
                            r,
                            b"' (no blanks or control characters)",
                        ]),
                        sink,
                    ));
                }
                let s = segs(r);
                if s.iter().any(|x| *x == b".." || *x == b".") {
                    return Err(die(
                        L,
                        1,
                        &q(&[b"malformed payload path '", r, b"' (no . or .. segment)"]),
                        sink,
                    ));
                }
                if s.iter().any(|x| *x == b".state") {
                    return Err(die(
                        L,
                        1,
                        &q(&[b"the install record area is reserved: ", r]),
                        sink,
                    ));
                }
            }
            let rel_ws = q(&[b".contexture/extensions/", rel]);
            let target = q(&[&self.ext, b"/", rel]);
            let mut p = target.clone();
            loop {
                p = dirname(&p);
                if p == self.ext || p == self.ws || is_root(&p) || p == b"." {
                    break;
                }
                if exists(&p) && !is_dir(&p) {
                    let shown = p
                        .strip_prefix(self.ws.as_slice())
                        .and_then(|r| r.strip_prefix(b"/"))
                        .unwrap_or(&p)
                        .to_vec();
                    return Err(die(
                        L,
                        1,
                        &q(&[b"path conflict: ", &shown, b" is not a directory"]),
                        sink,
                    ));
                }
            }
            if exists(&target) {
                if is_dir(&target) {
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"path conflict: ",
                            &rel_ws,
                            b" is a directory (the extension installs a file there)",
                        ]),
                        sink,
                    ));
                }
                if !self.record_has(&rel_ws) {
                    if let Some(o) = self.other(&rel_ws, false) {
                        return Err(die(
                            L,
                            1,
                            &q(&[
                                b"another extension's file '",
                                rel,
                                b"' in the extension root (recorded by ",
                                &o,
                                b")",
                            ]),
                            sink,
                        ));
                    }
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"existing non-recorded file '",
                            rel,
                            b"' in the extension root (uninstall or remove it first)",
                        ]),
                        sink,
                    ));
                }
            }
            self.newpaths.push(rel_ws);
        }
        Ok(())
    }

    /// The '# binary:' lines this machine matches: no line the host matches refuses naming every
    /// platform the extension ships, before any write; each matching installed path is moved
    /// through the module's installed name, checked against the payload and the tree, and held
    /// for the overlay and the record.
    fn binaries(&mut self, sink: &mut Output) -> S<()> {
        if self.m.binaries.is_empty() {
            return Ok(());
        }
        let asked = env_bytes("CTX_PLATFORM");
        let host = if asked.is_empty() {
            needs::triple().to_vec()
        } else {
            asked
        };
        let picked: Vec<&super::manifest::Binary> = self
            .m
            .binaries
            .iter()
            .filter(|b| b.platform == host)
            .collect();
        if picked.is_empty() {
            let mut platforms: Vec<&[u8]> = Vec::new();
            for b in &self.m.binaries {
                if !platforms.contains(&b.platform.as_slice()) {
                    platforms.push(&b.platform);
                }
            }
            return Err(die(
                L,
                1,
                &q(&[
                    b"the extension ships no binary for ",
                    &host,
                    b" (its # binary: lines name ",
                    &platforms.join(&b", "[..]),
                    b")",
                ]),
                sink,
            ));
        }
        for b in picked {
            let s = segs(&b.installed);
            let rel = if s.len() >= 3 && s[0] == b"modules" {
                match self.inames.iter().rev().find(|(o, _)| o == s[1]) {
                    Some((_, inst)) => q(&[b"modules/", inst, &b.installed[8 + s[1].len()..]]),
                    None => b.installed.clone(),
                }
            } else {
                b.installed.clone()
            };
            let file = q(&[&self.pkg_root, b"/", &b.file]);
            if !is_file(&file) {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"the binary file '",
                        &b.file,
                        b"' is missing from the extension folder",
                    ]),
                    sink,
                ));
            }
            for (_, dest) in &self.map {
                if dest == &rel {
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"the installed binary '",
                            &rel,
                            b"' (from '",
                            &b.file,
                            b"') collides with the payload file '",
                            dest,
                            b"'",
                        ]),
                        sink,
                    ));
                }
                if dest.len() > rel.len() && dest.starts_with(&rel) && dest[rel.len()] == b'/' {
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"the installed binary '",
                            &rel,
                            b"' (from '",
                            &b.file,
                            b"') collides with the payload file '",
                            dest,
                            b"' (the binary needs a file where the payload installs a folder)",
                        ]),
                        sink,
                    ));
                }
                if rel.len() > dest.len() && rel.starts_with(dest) && rel[dest.len()] == b'/' {
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"the installed binary '",
                            &rel,
                            b"' (from '",
                            &b.file,
                            b"') collides with the payload file '",
                            dest,
                            b"' (the payload installs a file where the binary needs a folder)",
                        ]),
                        sink,
                    ));
                }
            }
            let rel_ws = q(&[b".contexture/extensions/", &rel]);
            let target = q(&[&self.ext, b"/", &rel]);
            let mut p = target.clone();
            loop {
                p = dirname(&p);
                if p == self.ext || p == self.ws || is_root(&p) || p == b"." {
                    break;
                }
                if exists(&p) && !is_dir(&p) {
                    let shown = p
                        .strip_prefix(self.ws.as_slice())
                        .and_then(|r| r.strip_prefix(b"/"))
                        .unwrap_or(&p)
                        .to_vec();
                    return Err(die(
                        L,
                        1,
                        &q(&[b"path conflict: ", &shown, b" is not a directory"]),
                        sink,
                    ));
                }
            }
            if exists(&target) {
                if is_dir(&target) {
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"path conflict: ",
                            &rel_ws,
                            b" is a directory (the extension installs a file there)",
                        ]),
                        sink,
                    ));
                }
                if !self.record_has(&rel_ws) {
                    if let Some(o) = self.other(&rel_ws, false) {
                        return Err(die(
                            L,
                            1,
                            &q(&[
                                b"another extension's file '",
                                &rel,
                                b"' in the extension root (recorded by ",
                                &o,
                                b")",
                            ]),
                            sink,
                        ));
                    }
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"existing non-recorded file '",
                            &rel,
                            b"' in the extension root (uninstall or remove it first)",
                        ]),
                        sink,
                    ));
                }
            }
            self.newpaths.push(rel_ws);
            self.bins.push((rel, b.file.clone()));
        }
        Ok(())
    }

    /// mkdir -p, noting every folder it creates so a rollback removes them again (and only them).
    fn make_dir(&mut self, d: &[u8]) -> bool {
        let mut md = d.to_vec();
        while !md.is_empty() && !exists(&md) {
            self.made.push(md.clone());
            md = match md.iter().rposition(|&c| c == b'/') {
                Some(i) => md[..i].to_vec(),
                None => Vec::new(),
            };
        }
        mkdir_p(d)
    }

    fn rollback(&mut self, msg: &[u8], rc: i32, sink: &mut Output) -> Stop {
        ignore_signals();
        if self.dl.as_ref().is_some_and(|d| d.token) {
            self.dl().release_now(sink);
        }
        let feature = self.m.kind != b"driver";
        let mut ok = true;
        let restore = |t: &[u8], b: &[u8]| -> bool {
            if is_file(b) {
                ctx_storage::sys::replace(b, t).is_ok()
            } else {
                true
            }
        };
        if feature {
            for t in self.moved.clone() {
                match self.baks.iter().find(|(target, _)| *target == t) {
                    Some((_, b)) => ok &= restore(&t, b),
                    None => {
                        let _ = std::fs::remove_file(path_of(&t));
                        ok &= !is_file(&t);
                    }
                }
            }
            for t in self.removed.clone() {
                if let Some((_, b)) = self.baks.iter().find(|(target, _)| *target == t) {
                    ok &= restore(&t, b);
                }
            }
        } else {
            let backup = |s: &Self, t: &[u8]| {
                q(&[
                    &s.stage,
                    b"/.backup/",
                    t.strip_prefix(s.ws.as_slice())
                        .and_then(|r| r.strip_prefix(b"/"))
                        .unwrap_or(t),
                ])
            };
            for t in self.moved.clone() {
                let b = backup(self, &t);
                if is_file(&b) {
                    ok &= ctx_storage::sys::replace(&b, &t).is_ok();
                } else {
                    let _ = std::fs::remove_file(path_of(&t));
                }
            }
            for t in self.removed.clone() {
                let b = backup(self, &t);
                if is_file(&b) {
                    ok &= ctx_storage::sys::replace(&b, &t).is_ok();
                }
            }
        }
        let dir = if feature {
            &b"backup"[..]
        } else {
            &b".backup"[..]
        };
        if self.record_phase {
            let b = q(&[&self.stage, b"/", dir, b"/.record"]);
            if is_file(&b) {
                ok &= ctx_storage::sys::replace(&b, &self.state_file).is_ok();
            } else {
                let _ = std::fs::remove_file(path_of(&self.state_file));
            }
        }
        if self.uninstall_phase {
            let b = q(&[&self.stage, b"/", dir, b"/.uninstall"]);
            if is_file(&b) {
                ok &= ctx_storage::sys::replace(&b, &self.stash).is_ok();
            } else {
                let _ = std::fs::remove_file(path_of(&self.stash));
            }
        }
        if !self.kept_back.is_empty() {
            mkdir_p(&self.kept_root);
            for k in &self.kept_back {
                ok &= mkdir_p(&self.kept_root)
                    && ctx_storage::sys::replace(
                        &q(&[&self.stage, b"/", dir, b"/.kept/", k]),
                        &q(&[&self.kept_root, b"/", k]),
                    )
                    .is_ok();
            }
        }
        if self.ignore_written {
            let file = q(&[&self.ext, b"/.gitignore"]);
            let _ = std::fs::remove_file(path_of(&q(&[&file, b".tmp"])));
            match &self.ignore_prior {
                Some(b) => ok &= std::fs::write(path_of(&file), b).is_ok(),
                None => ok &= std::fs::remove_file(path_of(&file)).is_ok() || !exists(&file),
            }
        }
        if !self.stage.is_empty() {
            if feature && !ok {
                say(L, b"warning: the install's rollback stopped; its stage is kept, and the next run of this extension settles it", sink);
            } else {
                ctx_storage::sys::remove_tree(&self.stage);
            }
        }
        let mut made = self.made.clone();
        made.sort();
        made.dedup();
        for d in made.iter().rev() {
            let _ = std::fs::remove_dir(path_of(d));
        }
        die(L, rc, msg, sink)
    }

    /// The overlay, its record, its stash, and the kept data taken back; then the driver run's
    /// steps, the part hooks, the extension hook, and the compose.
    fn land(&mut self, app: &crate::inputs::App, sink: &mut Output) -> S<()> {
        let sr = self.state_root.clone();
        if !self.make_dir(&sr) {
            return Err(self.rollback(b"cannot create .contexture/extensions/.state", 2, sink));
        }
        self.stage = q(&[
            &self.state_root,
            b"/.stage.",
            std::process::id().to_string().as_bytes(),
        ]);
        if exists(&self.stage) {
            return Err(die(L,
                2,
                b"the install stage of an earlier run still stands for this extension; no run of it settled the stage, so this one lands nothing over it (remove the stale install stage, then retry)",
             sink));
        }
        let feature = self.m.kind != b"driver";
        if ctx_storage::sys::mkdir_private(&self.stage).is_err() {
            return Err(self.rollback(b"cannot create the install staging folder", 2, sink));
        }
        test_stop(b"stage");
        let stage_dirs: &[&[u8]] = if feature {
            &[b"files", b"backup"]
        } else {
            &[b".backup"]
        };
        for d in stage_dirs {
            if !mkdir_p(&q(&[&self.stage, b"/", d])) {
                return Err(self.rollback(b"cannot create the install staging folder", 2, sink));
            }
        }
        for (src, rel) in self.map.clone() {
            let st = if feature {
                q(&[&self.stage, b"/files/", &rel])
            } else {
                q(&[&self.stage, b"/", &rel])
            };
            if !mkdir_p(&dirname(&st)) || !cp_p(&q(&[&self.payload, b"/", &src]), &st) {
                return Err(self.rollback(&q(&[b"cannot stage ", &rel]), 2, sink));
            }
            let (Some(m), Some(c)) = (mode_of(&st), cksum_of(&st)) else {
                return Err(self.rollback(
                    &q(&[b"cannot read the mode or checksum of ", &rel]),
                    2,
                    sink,
                ));
            };
            self.plan.push((rel, m, c));
        }
        for (rel, file) in self.bins.clone() {
            let st = q(&[&self.stage, b"/files/", &rel]);
            if !mkdir_p(&dirname(&st)) || !cp_p(&q(&[&self.pkg_root, b"/", &file]), &st) {
                return Err(self.rollback(&q(&[b"cannot stage the binary ", &rel]), 2, sink));
            }
            executable(&st);
            let (Some(m), Some(c)) = (mode_of(&st), cksum_of(&st)) else {
                return Err(self.rollback(
                    &q(&[b"cannot read the mode or checksum of the binary ", &rel]),
                    2,
                    sink,
                ));
            };
            self.plan.push((rel, m, c));
        }
        let hu = q(&[&self.pkg_root, b"/hooks/uninstall"]);
        let hook_at = if feature {
            q(&[&self.stage, b"/uninstall"])
        } else {
            q(&[&self.stage, b"/.uninstall"])
        };
        if is_file(&hu) && !cp_p(&hu, &hook_at) {
            return Err(self.rollback(b"cannot stage hooks/uninstall", 2, sink));
        }
        let mut stale = Vec::new();
        if self.have_record {
            for r in &self.record {
                if r.f.len() >= 4 && r.f[0] == b"file" && !self.newpaths.contains(&r.f[3]) {
                    stale.push(r.f[3].clone());
                }
            }
        }
        for p in stale {
            let t = under(&self.ws, &p);
            if !exists(&t) {
                continue;
            }
            if is_dir(&t) || !is_file(&t) {
                self.stale_keep.push(p);
                continue;
            }
            if mode_of(&t) == Some(self.record_field(&p, 2))
                && cksum_of(&t) == Some(self.record_field(&p, 3))
            {
                self.stale_remove.push(p);
            } else {
                self.stale_keep.push(p);
            }
        }
        let mut laws: Vec<Vec<u8>> = self
            .inames
            .iter()
            .filter(|(o, _)| self.files.contains(&q(&[b"modules/", o, b"/laws"])))
            .map(|(_, i)| q(&[b".contexture/extensions/modules/", i, b"/laws"]))
            .collect();
        for (t, p) in &self.m.parts {
            if t != b"laws" {
                continue;
            }
            for (src, rel) in &self.map {
                if src == p || (src.starts_with(p) && src.get(p.len()) == Some(&b'/')) {
                    laws.push(q(&[b".contexture/extensions/", rel]));
                }
            }
        }
        laws.sort();
        laws.dedup();
        let (mut added, mut updated) = (0, 0);
        for (rel, _, _) in &self.plan {
            if self.record_has(&q(&[b".contexture/extensions/", rel])) {
                updated += 1;
            } else {
                added += 1;
            }
        }
        if feature {
            self.feature_overlay(&laws, sink)?;
        } else {
            self.driver_overlay(&laws, sink)?;
            self.driver_post(sink)?;
        }
        ctx_storage::sys::remove_tree(&self.stage);
        let mut prune: Vec<Vec<u8>> = self
            .stale_remove
            .iter()
            .map(|p| dirname(&under(&self.ws, p)))
            .collect();
        prune.sort();
        prune.dedup();
        for d in prune.iter().rev() {
            let mut dd = d.clone();
            while !dd.is_empty() && !is_root(&dd) && dd != self.ext && dd != self.state_root {
                if is_dir(&dd) && std::fs::remove_dir(path_of(&dd)).is_err() {
                    break;
                }
                dd = dirname(&dd);
            }
        }
        for p in &self.stale_keep {
            super::answer(
                &q(&[
                    b"extension-install: preserved ",
                    p,
                    b" (changed since install; still recorded)\n",
                ]),
                sink,
            );
        }
        check()?;
        if self.m.kind == b"driver" {
            self.driver_past(sink)?;
        }
        self.write_records(app, sink)?;
        self.declare_containers(app, sink)?;
        self.drop_deleted(sink)?;
        check()?;
        for (_, mname) in self.inames.clone() {
            if super::migrating() {
                // ctx migrate's format 0 step reinstalls without the shell era hooks: the
                // extension's files and record move, its old hook code never starts
                continue;
            }
            let md = q(&[&self.ext, b"/modules/", &mname]);
            for h in crate::program::lifecycle(&md, b"install") {
                let rc = crate::program::run_sink(
                    &md,
                    &h.program,
                    &h.args,
                    true,
                    &|c: &mut Command| self.hook_env(c, Some(&mname)),
                    sink,
                );
                check()?;
                if rc != 0 {
                    return Err(die(
                        L,
                        2,
                        &q(&[
                            b"the '",
                            &mname,
                            b"' module's install hook failed (rc ",
                            rc.to_string().as_bytes(),
                            b"); the overlay and its record are in place",
                        ]),
                        sink,
                    ));
                }
            }
        }
        let ph = q(&[&self.pkg_root, b"/hooks/install"]);
        if is_file(&ph) && !super::migrating() {
            let rc = foreground(
                part_command(&ph, false, &|c: &mut Command| self.hook_env(c, None)),
                true,
                sink,
            );
            check()?;
            if rc != 0 {
                let n = rc.to_string();
                if self.m.kind != b"driver" {
                    return Err(die(
                        L,
                        2,
                        &q(&[
                            b"the '",
                            &self.pkg,
                            b"' extension's install hook failed (rc ",
                            n.as_bytes(),
                            b"); the overlay and its record are in place",
                        ]),
                        sink,
                    ));
                }
                say(
                    L,
                    &q(&[
                        b"warning: the '",
                        &self.pkg,
                        b"' extension's install hook failed (rc ",
                        n.as_bytes(),
                        b"); the record already reads from the '",
                        &self.m.driver,
                        b"' driver, so the install stands: install ",
                        &self.pkg,
                        b" again to run the hook",
                    ]),
                    sink,
                );
            }
        }
        if crate::compose::embedded_in(&under(&self.ws, b".contexture/laws"), sink) != 0 {
            if self.m.kind != b"driver" {
                return Err(die(L, 2, b"the law layer did not recompose; run ctx compose and fix what it names (the overlay and its record are in place)", sink));
            }
            say(
                L,
                &q(&[b"warning: the law layer did not recompose; the record already reads from the '", &self.m.driver, b"' driver, so the install stands: run ctx compose and fix what it names"]),
             sink);
        }
        check()?;
        self.filter_clashes(sink);
        for (km, kn) in &self.kept_return {
            let l = if km == kn {
                q(&[b"extension-install: took back the kept data of ", kn, b"\n"])
            } else {
                q(&[
                    b"extension-install: took back the kept data of ",
                    kn,
                    b" (module ",
                    km,
                    b" under its kept name)\n",
                ])
            };
            super::answer(&l, sink);
        }
        let said: Vec<u8> = match self.mode {
            b"in" | b"upgrade" => q(&[
                b"; the record reads from the '",
                &self.m.driver,
                b"' driver",
            ]),
            b"plain" => b"; the record reads as before".to_vec(),
            _ => Vec::new(),
        };
        let n = |x: usize| x.to_string().into_bytes();
        // an update prints its own line after the install, so it asks this run to keep quiet
        if env_bytes("CTX_PACKAGE_QUIET").is_empty() {
            super::answer(
                &q(&[
                    b"extension-install: installed ",
                    &self.pkg,
                    b" (",
                    &self.m.summary,
                    b") into .contexture/extensions (",
                    &n(added + updated),
                    b" files: ",
                    &n(added),
                    b" added, ",
                    &n(updated),
                    b" updated; ",
                    &n(self.stale_remove.len()),
                    b" stale removed, ",
                    &n(self.stale_keep.len()),
                    b" preserved)",
                    &said,
                    b"\n",
                ]),
                sink,
            );
        }
        for (orig, inst) in &self.auto {
            super::answer(&q(&[
                b"extension-install: installed module '",
                orig,
                b"' as '",
                inst,
                b"' (its name is taken; the extension's configuration line records this name, and --as=",
                orig,
                b"=<name> picks another)\n",
            ]), sink);
        }
        Ok(())
    }

    /// The feature run's overlay: its note and backups on stable storage first, then the moves,
    /// the record's rename (the commit point), the note's own commit marker, the uninstall hook
    /// stash, and the kept data take back.
    fn feature_overlay(&mut self, laws: &[Vec<u8>], sink: &mut Output) -> S<()> {
        self.make_note(laws, sink)?;
        test_stop(b"plan");
        for (rel, _, _) in self.plan.clone() {
            let t = q(&[&self.ext, b"/", &rel]);
            if !self.make_dir(&dirname(&t)) {
                return Err(self.rollback(
                    &q(&[b"cannot create the directory for ", &rel]),
                    2,
                    sink,
                ));
            }
            if ctx_storage::sys::replace(&q(&[&self.stage, b"/files/", &rel]), &t).is_err() {
                return Err(self.rollback(&q(&[b"cannot install ", &rel]), 2, sink));
            }
            self.moved.push(t);
        }
        for p in self.stale_remove.clone() {
            let t = under(&self.ws, &p);
            if std::fs::remove_file(path_of(&t)).is_err() {
                return Err(self.rollback(&q(&[b"cannot remove the stale file ", &p]), 2, sink));
            }
            self.removed.push(t);
        }
        if (!self.bins.is_empty() || is_file(&q(&[&self.ext, b"/.gitignore"])))
            && !self.write_ignore()
        {
            return Err(self.rollback(b"cannot write the extension root's ignore file", 2, sink));
        }
        self.record_phase = true;
        if ctx_storage::sys::replace(&q(&[&self.stage, b"/record"]), &self.state_file).is_err() {
            return Err(self.rollback(b"cannot write the install record", 2, sink));
        }
        settle::commit(&self.stage);
        self.phase = b"overlay";
        self.uninstall_phase = true;
        let su = q(&[&self.stage, b"/uninstall"]);
        if is_file(&su) {
            if ctx_storage::sys::replace(&su, &self.stash).is_err() {
                return Err(self.rollback(b"cannot stash the uninstall hook", 2, sink));
            }
        } else if exists(&self.stash) && std::fs::remove_file(path_of(&self.stash)).is_err() {
            return Err(self.rollback(b"cannot remove the dropped uninstall hook", 2, sink));
        }
        if !self.kept_return.is_empty() {
            if !mkdir_p(&q(&[&self.stage, b"/backup/.kept"])) {
                return Err(self.rollback(b"cannot take back the kept data", 2, sink));
            }
            for (_, kn) in self.kept_return.clone() {
                if ctx_storage::sys::replace(
                    &q(&[&self.kept_root, b"/", &kn]),
                    &q(&[&self.stage, b"/backup/.kept/", &kn]),
                )
                .is_err()
                {
                    return Err(self.rollback(
                        &q(&[b"cannot take back the kept data of '", &kn, b"'"]),
                        2,
                        sink,
                    ));
                }
                self.kept_back.push(kn);
            }
            let _ = std::fs::remove_dir(path_of(&self.kept_root));
        }
        Ok(())
    }

    /// One git ignore line per installed binary at the extension root, root anchored, appended
    /// once: a machine's binary never enters git, and a fresh clone's install writes its own. A
    /// file the install no longer carries drops its old line, so a dropped or renamed binary
    /// never leaves an ignore line behind.
    fn write_ignore(&mut self) -> bool {
        let file = q(&[&self.ext, b"/.gitignore"]);
        let existed = is_file(&file);
        let prior = if existed {
            std::fs::read(path_of(&file)).unwrap_or_default()
        } else {
            Vec::new()
        };
        let mut lines: Vec<Vec<u8>> = ctx_storage::datafile::records(&prior)
            .into_iter()
            .map(|l| l.strip_suffix(b"\r").unwrap_or(l).to_vec())
            .collect();
        let mut dropped: Vec<Vec<u8>> = Vec::new();
        if self.have_record {
            for r in &self.record {
                if r.f.len() >= 4
                    && r.f[0] == b"file"
                    && !self.newpaths.contains(&r.f[3])
                    && !self.stale_keep.contains(&r.f[3])
                {
                    if let Some(rel) = r.f[3].strip_prefix(b".contexture/extensions/") {
                        dropped.push(rel.to_vec());
                    }
                }
            }
        }
        let before = lines.len();
        lines.retain(|l| !dropped.iter().any(|r| same_line(l, r)));
        let mut changed = lines.len() != before;
        for (rel, _) in &self.bins {
            if lines.iter().any(|l| same_line(l, rel)) {
                continue;
            }
            lines.push(q(&[b"/", rel]));
            changed = true;
        }
        if !changed {
            return true;
        }
        self.ignore_prior = existed.then_some(prior);
        self.ignore_written = true;
        let mut body = Vec::new();
        for l in &lines {
            body.extend_from_slice(l);
            body.push(b'\n');
        }
        let tmp = q(&[&file, b".tmp"]);
        if lines.is_empty() {
            std::fs::remove_file(path_of(&file)).is_ok() || !exists(&file)
        } else {
            std::fs::write(path_of(&tmp), &body).is_ok()
                && ctx_storage::sys::replace(&tmp, &file).is_ok()
        }
    }

    /// The plan, the new record, every backup, and one sync point, all before the first move.
    fn make_note(&mut self, laws: &[Vec<u8>], sink: &mut Output) -> S<()> {
        let body = self.record_text(laws);
        let record = q(&[&self.stage, b"/record"]);
        if std::fs::write(path_of(&record), &body).is_err() {
            return Err(self.rollback(b"cannot write the install record", 2, sink));
        }
        let Some(new) = cksum_of(&record) else {
            return Err(self.rollback(b"cannot read the install record's checksum", 2, sink));
        };
        let prior = if self.have_record {
            match cksum_of(&self.state_file) {
                Some(c) => c,
                None => {
                    return Err(self.rollback(
                        b"cannot read the install record's checksum",
                        2,
                        sink,
                    ))
                }
            }
        } else {
            b"-".to_vec()
        };
        let mut acts = Vec::new();
        acts.push(Act::Stash {
            put: is_file(&q(&[&self.pkg_root, b"/hooks/uninstall"])),
            prior: is_file(&self.stash),
        });
        let mut backups: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        let mut n = 0usize;
        for (rel, m, c) in &self.plan {
            let t = q(&[&self.ext, b"/", rel]);
            let bak = if exists(&t) {
                n += 1;
                let name = q(&[b"bak.", n.to_string().as_bytes()]);
                backups.push((t.clone(), q(&[&self.stage, b"/backup/", &name])));
                Some(name)
            } else {
                None
            };
            acts.push(Act::Put {
                mode: m.clone(),
                crc: c.clone(),
                bak,
                path: q(&[b".contexture/extensions/", rel]),
            });
        }
        for p in &self.stale_remove {
            let t = under(&self.ws, p);
            n += 1;
            let name = q(&[b"bak.", n.to_string().as_bytes()]);
            backups.push((t.clone(), q(&[&self.stage, b"/backup/", &name])));
            acts.push(Act::Del {
                mode: self.record_field(p, 2),
                crc: self.record_field(p, 3),
                bak: Some(name),
                path: p.clone(),
            });
        }
        for d in self.planned_dirs() {
            acts.push(Act::Dir { path: d });
        }
        for (_, kn) in &self.kept_return {
            acts.push(Act::Take {
                ns: kn.clone(),
                prior: exists(&q(&[&self.kept_root, b"/", kn])),
            });
        }
        let h = settle::head(b"install", &self.pkg, &self.ws);
        let bytes = settle::note_bytes(&h, &prior, &new, &acts);
        if !settle::write(&self.stage, &bytes) {
            return Err(self.rollback(b"cannot write the install note", 2, sink));
        }
        for (target, b) in &backups {
            if !settle::backup(target, b) {
                return Err(self.rollback(&q(&[b"cannot back up ", target]), 2, sink));
            }
        }
        if self.have_record
            && !settle::backup(&self.state_file, &q(&[&self.stage, b"/backup/.record"]))
        {
            return Err(self.rollback(b"cannot back up the install record", 2, sink));
        }
        if is_file(&self.stash)
            && !settle::backup(&self.stash, &q(&[&self.stage, b"/backup/.uninstall"]))
        {
            return Err(self.rollback(b"cannot back up the uninstall hook", 2, sink));
        }
        self.baks = backups;
        if !settle::sync(&self.stage, &[settle::PLAN.to_vec(), b"record".to_vec()]) {
            return Err(self.rollback(
                b"cannot write the install note and its backups on stable storage",
                2,
                sink,
            ));
        }
        Ok(())
    }

    /// The directories the moves make, parents first, from the live tree.
    fn planned_dirs(&self) -> Vec<Vec<u8>> {
        let mut v: Vec<Vec<u8>> = Vec::new();
        for (rel, _, _) in &self.plan {
            let mut p = dirname(&q(&[&self.ext, b"/", rel]));
            while p != self.ext && p != self.ws && !is_root(&p) && !exists(&p) && !v.contains(&p) {
                v.push(p.clone());
                p = dirname(&p);
            }
        }
        v.sort();
        v.into_iter()
            .map(|p| {
                p.strip_prefix(self.ws.as_slice())
                    .and_then(|r| r.strip_prefix(b"/"))
                    .unwrap_or(&p)
                    .to_vec()
            })
            .collect()
    }

    /// The driver extension's overlay as it was: no note, its stage and backups kept until its
    /// own move recovery reads them.
    fn driver_overlay(&mut self, laws: &[Vec<u8>], sink: &mut Output) -> S<()> {
        test_stop(b"plan");
        for (rel, _, _) in self.plan.clone() {
            let t = q(&[&self.ext, b"/", &rel]);
            if !self.make_dir(&dirname(&t)) {
                return Err(self.rollback(
                    &q(&[b"cannot create the directory for ", &rel]),
                    2,
                    sink,
                ));
            }
            if exists(&t) {
                let b = q(&[&self.stage, b"/.backup/.contexture/extensions/", &rel]);
                if !mkdir_p(&dirname(&b)) || !cp_p(&t, &b) {
                    return Err(self.rollback(&q(&[b"cannot back up ", &rel]), 2, sink));
                }
            }
            if ctx_storage::sys::replace(&q(&[&self.stage, b"/", &rel]), &t).is_err() {
                return Err(self.rollback(&q(&[b"cannot install ", &rel]), 2, sink));
            }
            self.moved.push(t);
        }
        for p in self.stale_remove.clone() {
            let t = under(&self.ws, &p);
            let b = q(&[&self.stage, b"/.backup/", &p]);
            if !mkdir_p(&dirname(&b)) || !cp_p(&t, &b) {
                return Err(self.rollback(&q(&[b"cannot back up ", &p]), 2, sink));
            }
            if std::fs::remove_file(path_of(&t)).is_err() {
                return Err(self.rollback(&q(&[b"cannot remove the stale file ", &p]), 2, sink));
            }
            self.removed.push(t);
        }
        if self.have_record && !cp_p(&self.state_file, &q(&[&self.stage, b"/.backup/.record"])) {
            return Err(self.rollback(b"cannot back up the install record", 2, sink));
        }
        self.record_phase = true;
        let body = self.record_text(laws);
        let staged = q(&[&self.stage, b"/.record"]);
        if std::fs::write(path_of(&staged), body).is_err()
            || ctx_storage::sys::replace(&staged, &self.state_file).is_err()
        {
            return Err(self.rollback(b"cannot write the install record", 2, sink));
        }
        if is_file(&self.stash) && !cp_p(&self.stash, &q(&[&self.stage, b"/.backup/.uninstall"])) {
            return Err(self.rollback(b"cannot back up the uninstall hook", 2, sink));
        }
        self.uninstall_phase = true;
        let su = q(&[&self.stage, b"/.uninstall"]);
        if is_file(&su) {
            if ctx_storage::sys::replace(&su, &self.stash).is_err() {
                return Err(self.rollback(b"cannot stash the uninstall hook", 2, sink));
            }
        } else if exists(&self.stash) && std::fs::remove_file(path_of(&self.stash)).is_err() {
            return Err(self.rollback(b"cannot remove the dropped uninstall hook", 2, sink));
        }
        if !self.kept_return.is_empty() {
            if !mkdir_p(&q(&[&self.stage, b"/.backup/.kept"])) {
                return Err(self.rollback(b"cannot take back the kept data", 2, sink));
            }
            for (_, kn) in self.kept_return.clone() {
                if ctx_storage::sys::replace(
                    &q(&[&self.kept_root, b"/", &kn]),
                    &q(&[&self.stage, b"/.backup/.kept/", &kn]),
                )
                .is_err()
                {
                    return Err(self.rollback(
                        &q(&[b"cannot take back the kept data of '", &kn, b"'"]),
                        2,
                        sink,
                    ));
                }
                self.kept_back.push(kn);
            }
            let _ = std::fs::remove_dir(path_of(&self.kept_root));
        }
        Ok(())
    }

    /// Identical command or signature patterns across installed filters warn at install, where
    /// only the declared bytes are detectable; the run itself names the clash it meets.
    fn filter_clashes(&self, sink: &mut Output) {
        let d = crate::listing::Drawer {
            dir: under(&self.ws, b".contexture"),
            root: self.ws.clone(),
        };
        let mut cmd: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        let mut sig: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for n in crate::listing::filter_modules(&d, &d.reserved()) {
            let Some(fd) = crate::listing::module_dir(&d, &n) else {
                continue;
            };
            let Ok(m) = crate::discovery::manifest(&q(&[&fd, b"/module"])) else {
                continue;
            };
            for f in m.filters {
                let Ok(rules) = crate::filter_rules::read(&q(&[&fd, b"/filter-rules/", &f.name]))
                else {
                    continue;
                };
                let label = q(&[&n, b"/", &f.name]);
                if !rules.command.is_empty() {
                    cmd.push((label.clone(), rules.command));
                }
                if !rules.signature.is_empty() {
                    sig.push((label, rules.signature));
                }
            }
        }
        let mine = |label: &[u8]| {
            let m = label.split(|&c| c == b'/').next().unwrap_or_default();
            self.inames.iter().any(|(_, i)| i == m)
        };
        for rows in [&cmd, &sig] {
            for (i, (a, pa)) in rows.iter().enumerate() {
                for (b, pb) in rows.iter().skip(i + 1) {
                    if pa == pb && (mine(a) || mine(b)) {
                        say(
                            L,
                            &q(&[
                                b"warning: filters '",
                                a,
                                b"' and '",
                                b,
                                b"' both claim '",
                                pa,
                                b"'; run.filter-prefer settles which serves",
                            ]),
                            sink,
                        );
                    }
                }
            }
        }
    }

    /// Each installed module's data format, read from its manifest: the number the install record
    /// already holds for that installed name wins, so a code update that raises the declaration
    /// waits for ctx migrate's upgrade hook to move the data and stamp the new number. A module
    /// whose kept data this install takes back restores the number its kept record carries, so
    /// ctx migrate finds the rise and runs the upgrade hook before or after the format switch.
    fn data_formats(&self) -> Vec<(Vec<u8>, Vec<u8>)> {
        let mut old: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        if self.have_record {
            for r in &self.record {
                if r.f.len() == 3 && r.f[0] == b"data-format" {
                    old.push((r.f[1].clone(), r.f[2].clone()));
                }
            }
        }
        let mut out = Vec::new();
        for (orig, installed) in &self.inames {
            let manifest = q(&[&self.payload, b"/modules/", orig, b"/module"]);
            let Ok(m) = crate::discovery::manifest(&manifest) else {
                continue;
            };
            if m.data_format.is_empty() {
                continue;
            }
            let record_line = old
                .iter()
                .find(|(name, _)| name == installed)
                .map(|(_, n)| n.clone());
            let kept_here = self.kept_return.iter().any(|(_, kn)| kn == installed);
            let kept_line = if kept_here {
                let origin = rec_file(&q(&[&self.kept_root, b"/", installed, b"/origin"]));
                kept_origin_format(&origin, installed)
            } else {
                None
            };
            let has_upgrade = m.hooks.iter().any(|h| h.point == b"upgrade");
            let n = restored_data_format(
                record_line.as_deref(),
                kept_line.as_deref(),
                kept_here,
                &m.data_format,
                has_upgrade,
            );
            out.push((installed.clone(), n));
        }
        out
    }

    fn record_text(&self, laws: &[Vec<u8>]) -> Vec<u8> {
        let mut b = q(&[
            b"package ",
            &self.pkg,
            b"\nversion ",
            &self.m.version,
            b"\nkind ",
            &self.m.kind,
            b"\n",
        ]);
        if !self.m.driver.is_empty() {
            b.extend_from_slice(&q(&[b"driver ", &self.m.driver, b"\n"]));
        }
        if !self.m.format.is_empty() {
            b.extend_from_slice(&q(&[b"format ", &self.m.format, b"\n"]));
        }
        for (module, n) in self.data_formats() {
            b.extend_from_slice(&q(&[b"data-format ", &module, b" ", &n, b"\n"]));
        }
        let pin = env_bytes("CTX_PACKAGE_PIN");
        if !pin.is_empty() {
            b.extend_from_slice(&q(&[b"pin ", &pin, b"\n"]));
        }
        for (o, i) in &self.inames {
            b.extend_from_slice(&q(&[b"module ", i, b" ", o, b"\n"]));
        }
        for c in &self.cons {
            b.extend_from_slice(&q(&[b"container ", &c.name, b" ", &c.orig, b"\n"]));
        }
        for (rel, m, c) in &self.plan {
            b.extend_from_slice(&q(&[
                b"file ",
                m,
                b" ",
                c,
                b" .contexture/extensions/",
                rel,
                b"\n",
            ]));
        }
        for p in &self.stale_keep {
            if let Some(r) = self
                .record
                .iter()
                .find(|r| r.f.len() >= 4 && r.f[0] == b"file" && r.f[3] == *p)
            {
                b.extend_from_slice(&q(&[&r.raw, b"\n"]));
            }
        }
        for l in laws {
            b.extend_from_slice(&q(&[b"law ", l, b"\n"]));
        }
        for p in &self.stale_keep {
            if let Some(r) = self
                .record
                .iter()
                .find(|r| r.f.len() >= 2 && r.f[0] == b"law" && r.f[1] == *p)
            {
                b.extend_from_slice(&q(&[&r.raw, b"\n"]));
            }
        }
        b
    }

    /// A hook's environment from the workspace root: the roots, the engine, the extension, the C
    /// locale; a module part hook its own module's tag and folder, every other hook neither; no
    /// variable of another hook kind or of ctx extension's private answers.
    fn hook_env(&self, c: &mut Command, module: Option<&[u8]>) {
        for v in super::NOT_A_PACKAGE_HOOKS {
            c.env_remove(v);
        }
        c.current_dir(path_of(&self.ws))
            .env("CTX_ROOT", path_of(&self.ws))
            .env("CTX_EXTENSION_ROOT", path_of(&self.pkg_root))
            .env("CTX_BIN", path_of(&self.ctx_bin))
            .env("CTX_EXTENSION_NAME", path_of(&self.pkg))
            .env("CTX_EXTENSION_VERSION", path_of(&self.m.version))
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

    // ---- the driver extension run ----

    fn driver_setting_ok(&self, k: &[u8], v: &[u8], what: &[u8], sink: &mut Output) -> S<()> {
        if !self.rows.iter().any(|r| r.key == k) {
            return Err(die(
                L,
                1,
                &q(&[
                    what,
                    b": the '",
                    &self.m.driver,
                    b"' driver's config schema declares no key '",
                    k,
                    b"'",
                ]),
                sink,
            ));
        }
        let cf = q(&[
            &self.payload,
            b"/storage/drivers/",
            &self.m.driver,
            b"/config",
        ]);
        if let Some(f) = crate::config::assembly::setting_problem(&cf, k, v, L) {
            let l = f.stderr.strip_suffix(b"\n").unwrap_or(&f.stderr);
            let why = l
                .strip_prefix(&b"extension-install: error: "[..])
                .unwrap_or_default()
                .to_vec();
            return Err(die(L, 1, &q(&[what, b": ", &why]), sink));
        }
        Ok(())
    }

    fn driver_settings_read(&mut self, sink: &mut Output) -> S<()> {
        let cf = q(&[
            &self.payload,
            b"/storage/drivers/",
            &self.m.driver,
            b"/config",
        ]);
        if is_file(&cf) {
            self.rows = crate::config::schema::parse_file(&cf, L).map_err(|f| {
                die(
                    L,
                    1,
                    &q(&[
                        b"the '",
                        &self.m.driver,
                        b"' driver's config schema cannot be read: ",
                        &first_of(&f.stderr),
                    ]),
                    sink,
                )
            })?;
        }
        for pair in crate::discovery::sh_lines(&env_bytes("CTX_PACKAGE_DRIVER_CONFIG")) {
            if pair.is_empty() {
                continue;
            }
            let e = pair.iter().position(|&c| c == b'=');
            let (k, v) = match e {
                Some(i) => (pair[..i].to_vec(), pair[i + 1..].to_vec()),
                None => (pair.clone(), pair.clone()),
            };
            if self.dset.iter().any(|(x, _)| *x == k) {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"--driver-config names the key '",
                        &k,
                        b"' twice; give the one value the human chose",
                    ]),
                    sink,
                ));
            }
            self.driver_setting_ok(&k, &v, &q(&[b"--driver-config=", &k, b"=", &v]), sink)?;
            self.dset.push((k, v));
        }
        Ok(())
    }

    fn setting_now(&self, k: &[u8]) -> Vec<u8> {
        ctx_storage::conf::get_file(
            &under(&self.ws, b".contexture/config"),
            &q(&[b"storage.", k]),
        )
        .ok()
        .flatten()
        .unwrap_or_default()
    }

    fn driver_settings_settle(&mut self, sink: &mut Output) -> S<()> {
        if self.mode == b"plain" {
            for (k, v) in &self.dset {
                if self.setting_now(k) != *v {
                    return Err(die(
                        L,
                        1,
                        &q(&[
                            b"--driver-config=",
                            k,
                            b"=",
                            v,
                            b" changes a setting of the configured driver '",
                            &self.m.driver,
                            b"', which holds the record: uninstall ",
                            &self.pkg,
                            b", then install it with --driver-config=",
                            k,
                            b"=",
                            v,
                        ]),
                        sink,
                    ));
                }
            }
            return Ok(());
        }
        let needed: Vec<Vec<u8>> = self
            .rows
            .iter()
            .filter(|r| r.presence == b"required" && r.default.is_none())
            .map(|r| r.key.clone())
            .collect();
        for k in needed {
            if self.dset.iter().any(|(x, _)| *x == k) || !self.setting_now(&k).is_empty() {
                continue;
            }
            let subject = q(&[
                b"installing '",
                &self.pkg,
                b"' needs the '",
                &self.m.driver,
                b"' driver's setting '",
                &k,
                b"', which has no default",
            ]);
            let v = crate::config::answer::value_of(
                L,
                &subject,
                &q(&[b"--driver-config=", &k, b"=<value>"]),
                sink,
            )
            .map_err(Stop::Exit)?;
            self.driver_setting_ok(&k, &v, &q(&[b"the answer for '", &k, b"'"]), sink)?;
            self.dset.push((k, v));
        }
        Ok(())
    }

    /// The storage core's behavior test on the installed part; its verdict line in why.
    fn driver_behavior(&mut self, sink: &mut Output) -> S<bool> {
        let tool = placed(&q(&[&self.dl().core, b"/driver-behavior"]));
        let note = self.dl().note_dir().to_vec();
        let make = || {
            let mut c = Command::new(path_of(&tool));
            c.arg(path_of(&self.part))
                .current_dir(path_of(&self.ws))
                .env_remove("CTX_DIR")
                .env("CTX_ROOT", path_of(&self.ws));
            c
        };
        let (o, e) = (
            q(&[&self.scratch, b"/behavior.out"]),
            q(&[&self.scratch, b"/behavior.err"]),
        );
        let rc = held((make(), make()), Out::Files(&o, &e), &note, sink)?;
        match rc {
            0 => return Ok(true),
            129 | 130 | 143 => return Err(Stop::Sig(rc)),
            _ => {}
        }
        self.why = first(&o);
        if self.why == b"it gave no reason" {
            self.why = q(&[
                b"it answered rc ",
                rc.to_string().as_bytes(),
                b": ",
                &first(&e),
            ]);
        }
        Ok(false)
    }

    /// Every namespace scanned through the configured driver into the run folder.
    fn driver_dump(&mut self, which: &[u8], sink: &mut Output) -> S<i32> {
        let Some(nss) = self.dl().namespaces() else {
            self.why = b"the namespaces cannot be listed".to_vec();
            return Ok(2);
        };
        self.dump_ns = nss.clone();
        let dir = self.dl().run_file(which);
        if !mkdir_p(&dir) {
            self.why = b"the run folder cannot be written".to_vec();
            return Ok(2);
        }
        let err = q(&[&self.scratch, b"/dump.err"]);
        for ns in nss.into_iter().filter(|n| !n.is_empty()) {
            let d = self.dl();
            let rc = held(
                d.core_cmd(None, false, b"driver-resolver", &[b"store.scan", &ns]),
                Out::Files(&q(&[&dir, b"/", &ns]), &err),
                d.note_dir(),
                sink,
            )?;
            if rc != 0 {
                self.why = q(&[b"namespace '", &ns, b"' cannot be read: ", &first(&err)]);
                return Ok(2);
            }
        }
        Ok(0)
    }

    fn plain_fail(&mut self, step: &[u8], why: &[u8], sink: &mut Output) -> Stop {
        ignore_signals();
        self.phase = b"unwinding";
        self.rollback(
            &q(&[
                b"the update failed at ",
                step,
                b" (",
                why,
                b"); its files are rolled back and the record reads as before",
            ]),
            2,
            sink,
        )
    }

    fn in_unwind(&mut self, sink: &mut Output) {
        self.unwound.clear();
        let driver = self.m.driver.clone();
        let version = self.m.version.clone();
        let part = self.part.clone();
        let (switched, copied, prepared) = (self.in_switch, self.in_copy, self.in_prep);
        let mut unwound = Vec::new();
        let d = self.dl();
        if switched {
            d.conf_revert(b"storage.driver");
        }
        if copied {
            let sub = d.run_file(b"in");
            unwound = match d.unwind_copy(&sub, &driver, sink) {
                Some(u) => u,
                None => q(&[
                    b"the unwind of the copy stopped (",
                    &first(&d.scr_file(b"move.err")),
                    b")",
                ]),
            };
        }
        d.release_now(sink);
        if prepared
            && d.hook(&part, b"cleanup", &version, b"in", b"", b"", sink)
                .unwrap_or(2)
                != 0
        {
            let line = d.line.clone();
            d.err(&q(&[b"the driver's cleanup failed (", &line, b")"]), sink);
        }
        if d.conf_back(sink) != 0 {
            d.err(b"the workspace configuration cannot be put back", sink);
        }
        self.unwound = unwound;
    }

    fn unwound_tail(&self) -> Vec<u8> {
        if self.unwound.is_empty() {
            Vec::new()
        } else {
            q(&[b"; unwound: ", &self.unwound])
        }
    }

    fn in_fail(&mut self, sink: &mut Output) -> Stop {
        ignore_signals();
        self.phase = b"unwinding";
        self.in_unwind(sink);
        let tail = self.unwound_tail();
        if self.mode == b"upgrade" {
            let msg = q(&[
                b"the update's move in failed at ",
                &self.step,
                b" (",
                &self.why,
                b")",
                &tail,
                b"; the record reads from posix, verified, and ",
                &self.pkg,
                b" stays installed at ",
                &self.old_version,
                b", not configured",
            ]);
            return self.rollback(&msg, 2, sink);
        }
        let msg = q(&[
            b"the install failed at ",
            &self.step,
            b" (",
            &self.why,
            b")",
            &tail,
            b"; the install is undone",
        ]);
        self.rollback(&msg, 2, sink)
    }

    fn unfinished(&mut self, sink: &mut Output) {
        let pending = self.dl().run_file(b"pending");
        let lines =
            crate::discovery::sh_lines(&std::fs::read(path_of(&pending)).unwrap_or_default());
        if lines.is_empty() {
            return;
        }
        if lines.iter().any(|l| l == b"retire") {
            say(L, &q(&[b"warning: the old copy step did not run: posix still holds the moved records; install ", &self.pkg, b" again to finish it"]), sink);
        }
        if lines.iter().any(|l| l == b"finish") {
            say(
                L,
                &q(&[
                    b"warning: the driver's finish did not run; install ",
                    &self.pkg,
                    b" again to finish it",
                ]),
                sink,
            );
        }
    }

    /// The trap: what a signal does at the phase the run reached; the exit code.
    fn on_sig(&mut self, sig: i32, sink: &mut Output) -> i32 {
        ignore_signals();
        let code = |s: Stop| match s {
            Stop::Exit(rc) | Stop::Sig(rc) => rc,
        };
        let tail = |u: &[u8]| {
            if u.is_empty() {
                Vec::new()
            } else {
                q(&[b"; unwound: ", u])
            }
        };
        match self.phase {
            b"pre" => code(die(L, sig, b"stopped by a signal before its overlay landed; nothing changed", sink)),
            b"overlay" => code(die(L,
                sig,
                &q(&[
                    b"stopped by a signal after the record landed: '",
                    &self.pkg,
                    b"' is installed and its extension line is not written, and its install hooks and the law layer's recompose may be unfinished; run ctx extension install ",
                    &self.pkg,
                    b" again to finish",
                ]),
             sink)),
            b"plain-pre" => {
                self.dl().release_now(sink);
                code(die(L, sig, b"stopped by a signal before the update's files landed; nothing changed", sink))
            }
            b"out" => {
                self.phase = b"unwinding";
                self.dl().out_unwind(sink);
                let u = self.dl().unwound.clone();
                let msg = q(&[b"stopped by a signal during the update's move out", &tail(&u), b"; ", &self.pkg, b" stays installed at ", &self.old_version, b" and configured"]);
                code(die(L, sig, &msg, sink))
            }
            b"out-past" => {
                self.dl().release_now(sink);
                let msg = q(&[
                    b"stopped by a signal after the update's move out passed its verify: the record reads from posix and ",
                    &self.pkg,
                    b" stays installed at ",
                    &self.old_version,
                    b", not configured; install it again to move the record back in",
                ]);
                code(die(L, sig, &msg, sink))
            }
            b"plain-post" => {
                self.phase = b"unwinding";
                code(self.rollback(b"stopped by a signal during the update; its files are rolled back and the record reads as before", sig, sink))
            }
            b"in" => {
                self.phase = b"unwinding";
                self.in_unwind(sink);
                let msg = if self.mode == b"upgrade" {
                    q(&[
                        b"stopped by a signal during the update's move in, at ",
                        &self.step,
                        &self.unwound_tail(),
                        b"; the record reads from posix, verified, and ",
                        &self.pkg,
                        b" stays installed at ",
                        &self.old_version,
                        b", not configured",
                    ])
                } else {
                    q(&[b"stopped by a signal during ", &self.step, &self.unwound_tail(), b"; the install is undone"])
                };
                code(self.rollback(&msg, sig, sink))
            }
            b"past" => {
                self.dl().release_now(sink);
                super::keep_run(true);
                say(L, &q(&[b"stopped by a signal after the move passed its verify: the record reads from the '", &self.m.driver, b"' driver"]), sink);
                self.unfinished(sink);
                sig
            }
            _ => sig,
        }
    }

    fn driver_pre(&mut self, sink: &mut Output) -> S<()> {
        let v = self.dl().env_vars();
        if let Some(line) = super::storage_env_refusal(&v) {
            return Err(die(L, 1, &line, sink));
        }
        if let Some((o, _, _)) = self
            .dl()
            .driver_pkgs()
            .into_iter()
            .find(|(p, _, _)| *p != self.pkg)
        {
            return Err(die(L, 1, &q(&[b"the driver extension '", &o, b"' is installed, and one driver extension is installed at a time: uninstall it first (ctx extension uninstall ", &o, b")"]), sink));
        }
        if !self.m.probe.is_empty() {
            let out = q(&[&self.scratch, b"/probe"]);
            let rc = held(self.probe_part(), Out::Both(&out), &self.scratch, sink)?;
            match rc {
                0 => {}
                1 | 3 => return Err(die(
                    L,
                    1,
                    &q(&[
                        b"the extension's readiness probe answers that this host cannot run it: ",
                        &first(&out),
                    ]),
                    sink,
                )),
                _ => {
                    return Err(die(
                        L,
                        2,
                        &q(&[
                            b"the extension's readiness probe failed (rc ",
                            rc.to_string().as_bytes(),
                            b"): ",
                            &first(&out),
                        ]),
                        sink,
                    ))
                }
            }
        }
        self.driver_settings_read(sink)?;
        if !self.dl().run_make() {
            return Err(die(L, 2, b"the drawer's scratch folder cannot hold the driver run, and a driver run never uses the system temp (nothing written)", sink));
        }
        let rc = self.dl().recover(sink)?;
        if rc != 0 {
            return Err(Stop::Exit(rc));
        }
        self.part = q(&[&self.ext, b"/storage/drivers/", &self.m.driver]);
        let conf = crate::config::effective_driver(&under(&self.ws, b".contexture"));
        if self.have_record && conf == self.m.driver {
            let f = super::first2(&self.record, b"format");
            self.old_format = if f.is_empty() { b"0".to_vec() } else { f };
            self.old_version = super::first2(&self.record, b"version");
            self.mode = if self.old_format == self.m.format {
                b"plain"
            } else {
                b"upgrade"
            };
        } else {
            if conf != b"posix" && conf != self.m.driver {
                return Err(die(
                    L,
                    1,
                    &q(&[
                        b"the configured storage driver is '",
                        &conf,
                        b"', not posix, so the record cannot move from posix into '",
                        &self.m.driver,
                        b"'",
                    ]),
                    sink,
                ));
            }
            self.mode = b"in";
        }
        self.driver_settings_settle(sink)?;
        if self.mode == b"in" || self.mode == b"upgrade" {
            let from: Vec<u8> = if self.mode == b"in" {
                b"posix".to_vec()
            } else {
                self.m.driver.clone()
            };
            let Some(counts) = self.dl().count(&from, sink)? else {
                return Err(die(
                    L,
                    2,
                    b"the namespaces cannot be listed, so the record cannot be counted",
                    sink,
                ));
            };
            let subject = if self.mode == b"in" {
                q(&[
                    b"installing '",
                    &self.pkg,
                    b"' moves the record from posix into the '",
                    &self.m.driver,
                    b"' driver and leaves its old posix copy",
                ])
            } else {
                q(&[
                    b"updating '",
                    &self.pkg,
                    b"' from storage format ",
                    &self.old_format,
                    b" to ",
                    &self.m.format,
                    b" moves the record out through posix and leaves the '",
                    &self.m.driver,
                    b"' driver's old storage, the old copy",
                ])
            };
            self.dl().ask(&counts, &subject, sink)?;
        }
        let driver = self.m.driver.clone();
        match self.mode {
            b"plain" => {
                self.phase = b"plain-pre";
                if self.dl().take(&driver, &driver, sink)? != 0 {
                    let w = first(&self.dl().scr_file(b"take.err"));
                    return Err(die(
                        L,
                        2,
                        &q(&[b"the update cannot take the storage moving freeze: ", &w]),
                        sink,
                    ));
                }
                if self.driver_dump(b"before", sink)? != 0 {
                    self.dl().release(sink)?;
                    return Err(die(
                        L,
                        2,
                        &q(&[
                            b"the update's dump before its files land failed: ",
                            &self.why,
                            b"; nothing changed",
                        ]),
                        sink,
                    ));
                }
                self.phase = b"plain-post";
            }
            b"upgrade" => {
                self.phase = b"out";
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
                            b"the update's move out failed at ",
                            &step,
                            b" (",
                            &why,
                            b")",
                            &tail,
                            b"; ",
                            &self.pkg,
                            b" stays installed at ",
                            &self.old_version,
                            b" and configured",
                        ]),
                        sink,
                    ));
                }
                self.phase = b"out-past";
                self.dl().conf_settle();
                let lines = self.dl().out_lines.clone();
                super::answer(&q(&[&lines, b"\n"]), sink);
                if self.dl().release(sink)? != 0 {
                    let w = first(&self.dl().scr_file(b"release.err"));
                    say(
                        L,
                        &q(&[
                            b"warning: the move out's freeze cannot be released (",
                            &w,
                            b")",
                        ]),
                        sink,
                    );
                }
                let mut ans = self.dl().answer.clone();
                if ans.is_empty() {
                    ans = if carried(&self.dl().run_file(b"out")) == 0 {
                        b"delete".to_vec()
                    } else {
                        b"backup".to_vec()
                    };
                }
                let old = self.old_version.clone();
                if self.dl().finish_out(&driver, &old, &ans, sink)? != 0 {
                    let line = self.dl().line.clone();
                    return Err(die(L,
                        2,
                        &q(&[
                            b"the update moved the record out through posix and verified it, but the old version's finish failed (",
                            &line,
                            b"), so the new version was not installed: ",
                            &self.pkg,
                            b" stays installed at ",
                            &self.old_version,
                            b", not configured; uninstall it with the human's answer to finish the old copy, then install it",
                        ]),
                     sink));
                }
                let done = self.dl().done.clone();
                super::answer(
                    &q(&[
                        b"extension-install: the '",
                        &driver,
                        b"' driver's old storage ",
                        &done,
                        b"\n",
                    ]),
                    sink,
                );
                self.phase = b"in";
            }
            _ => self.phase = b"in",
        }
        Ok(())
    }

    fn driver_post(&mut self, sink: &mut Output) -> S<()> {
        let driver = self.m.driver.clone();
        let version = self.m.version.clone();
        if self.mode == b"plain" {
            self.step = b"the behavior test".to_vec();
            if !self.driver_behavior(sink)? {
                let (s, w) = (self.step.clone(), self.why.clone());
                return Err(self.plain_fail(&s, &w, sink));
            }
            self.step = b"the dump after its files landed".to_vec();
            if self.driver_dump(b"after", sink)? != 0 {
                let (s, w) = (self.step.clone(), self.why.clone());
                return Err(self.plain_fail(&s, &w, sink));
            }
            for ns in self.dump_ns.clone() {
                let (b, a) = (
                    self.dl().run_file(&q(&[b"before/", &ns])),
                    self.dl().run_file(&q(&[b"after/", &ns])),
                );
                let same = matches!((std::fs::read(path_of(&b)), std::fs::read(path_of(&a))), (Ok(x), Ok(y)) if x == y);
                if !same {
                    let w = q(&[b"namespace '", &ns, b"' reads differently through the new version, so a format change went unmarked or its reads changed"]);
                    return Err(self.plain_fail(b"the compare", &w, sink));
                }
            }
            if self.dl().release(sink)? != 0 {
                let w = first(&self.dl().scr_file(b"release.err"));
                say(
                    L,
                    &q(&[
                        b"warning: the update's freeze cannot be released (",
                        &w,
                        b")",
                    ]),
                    sink,
                );
            }
            self.phase = b"done";
            return Ok(());
        }
        self.step = b"the behavior test".to_vec();
        if !self.driver_behavior(sink)? {
            return Err(self.in_fail(sink));
        }
        self.step = b"the driver settings".to_vec();
        if !self.dl().conf_save() {
            self.why = b"the workspace configuration cannot be saved in the run folder".to_vec();
            return Err(self.in_fail(sink));
        }
        for (k, v) in self.dset.clone() {
            if self.dl().conf_set(&q(&[b"storage.", &k]), &v) != 0 {
                self.why = first_of(&self.dl().conf_err);
                return Err(self.in_fail(sink));
            }
        }
        self.step = b"the driver's prepare".to_vec();
        let part = self.part.clone();
        let rc = self
            .dl()
            .hook(&part, b"prepare", &version, b"in", b"", b"", sink)?;
        let line = self.dl().line.clone();
        match rc {
            0 => self.in_prep = true,
            1 => {
                self.why = q(&[b"it refused: ", &line]);
                return Err(self.in_fail(sink));
            }
            _ => {
                self.why = q(&[b"it failed (rc ", rc.to_string().as_bytes(), b"): ", &line]);
                return Err(self.in_fail(sink));
            }
        }
        let sub = self.dl().run_file(b"in");
        self.step = b"the preflight".to_vec();
        if self
            .dl()
            .mv(&sub, &[b"preflight", b"posix", &driver], sink)?
            != 0
        {
            self.why = first(&self.dl().scr_file(b"move.err"));
            return Err(self.in_fail(sink));
        }
        self.step = b"the freeze".to_vec();
        if self.dl().take(b"posix", &driver, sink)? != 0 {
            self.why = first(&self.dl().scr_file(b"take.err"));
            return Err(self.in_fail(sink));
        }
        self.step = b"the copy".to_vec();
        self.in_copy = true;
        if self.dl().mv(&sub, &[b"copy", b"posix", &driver], sink)? != 0 {
            self.why = first(&self.dl().scr_file(b"move.err"));
            return Err(self.in_fail(sink));
        }
        let copy_lines =
            std::fs::read(path_of(&self.dl().scr_file(b"move.out"))).unwrap_or_default();
        let copy_notes: Vec<u8> = crate::discovery::sh_lines(
            &std::fs::read(path_of(&self.dl().scr_file(b"move.err"))).unwrap_or_default(),
        )
        .into_iter()
        .filter(|l| find(l, b": note: ").is_some())
        .flat_map(|l| q(&[&l, b"\n"]))
        .collect();
        self.step = b"the switch".to_vec();
        let (runf, pending) = (self.dl().run_file(b"run"), self.dl().run_file(b"pending"));
        let wrote = std::fs::write(
            path_of(&runf),
            q(&[&self.pkg, b" ", &driver, b" ", &version, b"\n"]),
        )
        .is_ok()
            && std::fs::write(path_of(&pending), b"check\nretire\nfinish\n").is_ok();
        if !wrote {
            self.why = b"the run folder cannot be written".to_vec();
            return Err(self.in_fail(sink));
        }
        self.in_switch = true;
        if self.dl().conf_set(b"storage.driver", &driver) != 0 {
            self.why = first_of(&self.dl().conf_err);
            return Err(self.in_fail(sink));
        }
        self.step = b"the check".to_vec();
        if self.dl().mv(&sub, &[b"check", b"posix"], sink)? != 0 {
            self.why = first(&self.dl().scr_file(b"move.err"));
            return Err(self.in_fail(sink));
        }
        let _ = std::fs::write(path_of(&pending), b"retire\nfinish\n");
        super::keep_run(true);
        self.phase = b"past";
        sink.err(&copy_notes);
        super::answer(&copy_lines, sink);
        Ok(())
    }

    fn driver_past(&mut self, sink: &mut Output) -> S<()> {
        if self.mode == b"plain" {
            return Ok(());
        }
        let ans = if self.dl().answer.is_empty() {
            b"backup".to_vec()
        } else {
            self.dl().answer.clone()
        };
        let stamp = self.dl().stamp.clone();
        let sub = self.dl().run_file(b"in");
        let pending = self.dl().run_file(b"pending");
        if self
            .dl()
            .mv(&sub, &[b"retire", b"posix", &ans, &stamp], sink)?
            == 0
        {
            if let Some(l) = last_line(&self.dl().scr_file(b"move.out")) {
                super::answer(&q(&[&l, b"\n"]), sink);
            }
            drop_line(&pending, b"retire");
        } else {
            let w = first(&self.dl().scr_file(b"move.err"));
            say(L, &q(&[b"the old copy step failed: ", &w]), sink);
        }
        if self.dl().release(sink)? != 0 {
            let w = first(&self.dl().scr_file(b"release.err"));
            say(
                L,
                &q(&[b"warning: the move's freeze cannot be released (", &w, b")"]),
                sink,
            );
        }
        let (part, version) = (self.part.clone(), self.m.version.clone());
        if self
            .dl()
            .hook(&part, b"finish", &version, b"in", b"", b"", sink)?
            == 0
        {
            drop_line(&pending, b"finish");
        } else {
            let l = self.dl().line.clone();
            say(L, &q(&[b"the driver's finish failed: ", &l]), sink);
        }
        if std::fs::metadata(path_of(&pending)).is_ok_and(|m| m.len() > 0) {
            self.unfinished(sink);
        } else {
            super::keep_run(false);
        }
        self.phase = b"done";
        Ok(())
    }
}

/// Whether one ignore line names the extension-root path, root anchored or bare.
fn same_line(line: &[u8], rel: &[u8]) -> bool {
    line == rel || (line.len() == rel.len() + 1 && line[0] == b'/' && &line[1..] == rel)
}

/// grep -vx <word> <file> > <file>.new; mv -f <file>.new <file>
fn drop_line(file: &[u8], word: &[u8]) {
    let kept: Vec<u8> =
        crate::discovery::sh_lines(&std::fs::read(path_of(file)).unwrap_or_default())
            .into_iter()
            .filter(|l| l != word)
            .flat_map(|l| q(&[&l, b"\n"]))
            .collect();
    let new = q(&[file, b".new"]);
    if std::fs::write(path_of(&new), kept).is_ok() {
        let _ = ctx_storage::sys::replace(&new, file);
    }
}

/// The run's scratch folder: the drawer's tmp when it can be made and written, else the system
/// temp; none when it cannot be made.
pub(crate) fn scratch(ws: &[u8], prefix: &[u8]) -> Option<Vec<u8>> {
    let tmp = under(ws, b".contexture/tmp");
    let base = if mkdir_p(&tmp) && is_dir(&tmp) && writable(&tmp) {
        tmp
    } else {
        let t = env_bytes("TMPDIR");
        if t.is_empty() {
            b"/tmp".to_vec()
        } else {
            t
        }
    };
    ctx_storage::sys::mktemp_dir(&q(&[
        &base,
        b"/",
        prefix,
        std::process::id().to_string().as_bytes(),
        b".",
    ]))
}

/// find . (links never followed): the paths below dir that are neither folders nor files, and
/// the files, each './'-led path a find prints; false when a folder cannot be read.
fn walk(dir: &[u8], rel: &[u8], specials: &mut Vec<Vec<u8>>, files: &mut Vec<Vec<u8>>) -> bool {
    let Ok(rd) = std::fs::read_dir(path_of(dir)) else {
        return false;
    };
    let mut ok = true;
    for e in rd {
        let Ok(e) = e else {
            ok = false;
            continue;
        };
        let n = os_bytes(&e.file_name());
        let p = q(&[dir, b"/", &n]);
        let r = q(&[rel, b"/", &n]);
        match e.file_type() {
            Ok(t) if t.is_dir() => ok &= walk(&p, &r, specials, files),
            Ok(t) if t.is_file() => files.push(r[2..].to_vec()),
            Ok(_) => specials.push(r),
            Err(_) => ok = false,
        }
    }
    ok
}

trait FilterSeg {
    fn filter_seg(&self, first: &[u8], min: usize, at: usize) -> Option<Vec<u8>>;
}

impl FilterSeg for Vec<&[u8]> {
    fn filter_seg(&self, first: &[u8], min: usize, at: usize) -> Option<Vec<u8>> {
        (self.len() >= min && self[0] == first).then(|| self[at].to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        driver_config_kind_refusal, driver_off_install_msg, kept_origin_format,
        restored_data_format,
    };
    use crate::install_state::rec_lines;

    #[test]
    fn a_driver_extension_install_is_refused_off_before_any_write() {
        assert_eq!(
            driver_off_install_msg(b"driver"),
            Some(&b"driver extensions are off until the storage move is reworked; nothing installed (ERR_INVALID_TRANSITION)"[..])
        );
        assert_eq!(driver_off_install_msg(b"feature"), None);
    }

    #[test]
    fn a_feature_extension_refuses_driver_config_naming_itself() {
        assert_eq!(
            driver_config_kind_refusal(b"feature", b"pkg-feature", b"limit=2\n"),
            Some(
                b"--driver-config sets a driver extension's setting, and 'pkg-feature' is a feature extension"
                    .to_vec()
            )
        );
        assert_eq!(
            driver_config_kind_refusal(b"feature", b"pkg-feature", b""),
            None
        );
        assert_eq!(
            driver_config_kind_refusal(b"driver", b"twin-pkg", b"limit=2\n"),
            None
        );
    }

    #[test]
    fn a_returning_module_restores_the_data_format_its_kept_record_carried() {
        assert_eq!(
            restored_data_format(Some(b"1"), Some(b"2"), true, b"2", true),
            b"1".to_vec()
        );
        assert_eq!(
            restored_data_format(None, Some(b"1"), true, b"2", true),
            b"1".to_vec()
        );
        // A legacy kept record without a line, raised by an upgrade hook, restores 1 so migrate
        // sees the rise; without a raise or hook the manifest's number stands.
        assert_eq!(
            restored_data_format(None, None, true, b"2", true),
            b"1".to_vec()
        );
        assert_eq!(
            restored_data_format(None, None, true, b"2", false),
            b"2".to_vec()
        );
        assert_eq!(
            restored_data_format(None, None, false, b"2", true),
            b"2".to_vec()
        );
        let origin = rec_lines(
            b"package docs-discipline\nversion 1.15.1\nmodule docs docs\ndata-format docs 1\n",
        );
        assert_eq!(kept_origin_format(&origin, b"docs"), Some(b"1".to_vec()));
        let legacy = rec_lines(b"package docs-discipline\nversion 1.15.1\nmodule docs docs\n");
        assert_eq!(kept_origin_format(&legacy, b"docs"), None);
    }
}
