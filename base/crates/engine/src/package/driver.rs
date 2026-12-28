//! The driver extension run (config-lib's driver run section): the steps the installer and the
//! uninstaller share when a driver extension moves the record between posix and its driver, the
//! long ones held children in a process group of their own: the storage core's tools and the
//! driver hooks, the storage moving freeze, the configuration's snapshot and its put back, and
//! the move state read with crash recovery. The run folder is the drawer's tmp/driver-run.`<pid>`.

use std::process::Command;

use ctx_storage::drawer::under;
use ctx_storage::sys::{
    alive_since, is_dir, is_file, mkdir_p, path_of, placed, q, remove_tree, writable,
};

use super::{held, part_command, rec_file, say, storage_vars, Out, Stop, S};
use crate::children::stop_noted;
use crate::config::writer::{apply, Mode};
use crate::stream::Output;

/// dl_first over bytes: the first line holding a character, its carriage return read away; a
/// line naming a path is left out.
pub(crate) fn first_of(b: &[u8]) -> Vec<u8> {
    for l in b.split(|&c| c == b'\n') {
        if l.iter().any(|&c| !crate::discovery::space(c)) {
            let l = l.strip_suffix(b"\r").unwrap_or(l);
            if l.contains(&b'/') {
                return b"its message names a path, so it is left out".to_vec();
            }
            return l.to_vec();
        }
    }
    b"it gave no reason".to_vec()
}

pub(crate) fn first(p: &[u8]) -> Vec<u8> {
    first_of(&std::fs::read(path_of(p)).unwrap_or_default())
}

/// The first non-blank line as the program wrote it, a path in it included: the partial
/// readiness warning names its line.
pub(crate) fn first_raw(p: &[u8]) -> Vec<u8> {
    let b = std::fs::read(path_of(p)).unwrap_or_default();
    for l in b.split(|&c| c == b'\n') {
        if l.iter().any(|&c| !crate::discovery::space(c)) {
            return l.strip_suffix(b"\r").unwrap_or(l).to_vec();
        }
    }
    b"it gave no reason".to_vec()
}

/// $(cat <file>): the bytes, trailing newlines removed.
pub(crate) fn slurp(p: &[u8]) -> Vec<u8> {
    let mut b = std::fs::read(path_of(p)).unwrap_or_default();
    while b.last() == Some(&b'\n') {
        b.pop();
    }
    b
}

/// sed -n '$p': the last line, none for an empty file.
pub(crate) fn last_line(p: &[u8]) -> Option<Vec<u8>> {
    let b = std::fs::read(path_of(p)).unwrap_or_default();
    if b.is_empty() {
        return None;
    }
    let body = b.strip_suffix(b"\n").unwrap_or(&b);
    Some(
        body.rsplit(|&c| c == b'\n')
            .next()
            .unwrap_or_default()
            .to_vec(),
    )
}

/// awk's numeric reading of a leading run of digits.
pub(crate) fn num(b: &[u8]) -> u64 {
    let t = ctx_storage::conf::trim_start(b);
    t.iter()
        .take_while(|c| c.is_ascii_digit())
        .fold(0u64, |n, &c| {
            n.saturating_mul(10).saturating_add((c - b'0') as u64)
        })
}

/// cp -p: the bytes, then the mode and the times.
pub(crate) fn cp_p(from: &[u8], to: &[u8]) -> bool {
    if std::fs::copy(path_of(from), path_of(to)).is_err() {
        return false;
    }
    if let Ok(m) = std::fs::metadata(path_of(from)) {
        if let (Ok(a), Ok(md), Ok(f)) = (
            m.accessed(),
            m.modified(),
            std::fs::File::options().write(true).open(path_of(to)),
        ) {
            let _ = f.set_times(std::fs::FileTimes::new().set_accessed(a).set_modified(md));
        }
    }
    true
}

/// The lines a file holds, its last one read without a newline.
fn lines(p: &[u8]) -> Vec<Vec<u8>> {
    crate::discovery::sh_lines(&std::fs::read(path_of(p)).unwrap_or_default())
}

/// grep -vx <word>... over the pending file, written back through a stage.
fn drop_pending(file: &[u8], words: &[&[u8]]) {
    let kept: Vec<u8> = lines(file)
        .into_iter()
        .filter(|l| !words.contains(&l.as_slice()))
        .flat_map(|l| q(&[&l, b"\n"]))
        .collect();
    let new = q(&[file, b".new"]);
    if std::fs::write(path_of(&new), kept).is_ok() {
        let _ = ctx_storage::sys::replace(&new, file);
    }
}

fn holds(file: &[u8], word: &[u8]) -> bool {
    lines(file).iter().any(|l| l == word)
}

pub(crate) type Counts = Vec<(Vec<u8>, Vec<u8>)>;

pub(crate) struct Dl {
    pub ws: Vec<u8>,
    pub label: &'static [u8],
    pub bin: Vec<u8>,
    pub scr: Vec<u8>,
    pub pkg: Vec<u8>,
    pub pkg_root: Vec<u8>,
    pub answer: Vec<u8>,
    pub core: Vec<u8>,
    pub drawer: Vec<u8>,
    pub state: Vec<u8>,
    pub run: Vec<u8>,
    pub stamp: Vec<u8>,
    pub token: bool,
    conf_saved: bool,
    pub conf_err: Vec<u8>,
    pub line: Vec<u8>,
    pub step: Vec<u8>,
    pub out_lines: Vec<u8>,
    pub unwound: Vec<u8>,
    pub done: Vec<u8>,
    o_copy: bool,
    o_switch: bool,
    written: Vec<(Vec<u8>, u64)>,
}

impl Dl {
    pub fn new(
        ws: &[u8],
        label: &'static [u8],
        bin: &[u8],
        scr: &[u8],
        pkg: &[u8],
        pkg_root: &[u8],
        answer: &[u8],
    ) -> Dl {
        Dl {
            ws: ws.to_vec(),
            label,
            bin: bin.to_vec(),
            scr: scr.to_vec(),
            pkg: pkg.to_vec(),
            pkg_root: pkg_root.to_vec(),
            answer: answer.to_vec(),
            core: under(ws, b".contexture/storage/scripts"),
            drawer: under(ws, b".contexture"),
            state: under(ws, b".contexture/extensions/.state"),
            run: Vec::new(),
            stamp: Vec::new(),
            token: false,
            conf_saved: false,
            conf_err: Vec::new(),
            line: Vec::new(),
            step: Vec::new(),
            out_lines: Vec::new(),
            unwound: Vec::new(),
            done: Vec::new(),
            o_copy: false,
            o_switch: false,
            written: Vec::new(),
        }
    }

    pub fn err(&self, msg: &[u8], sink: &mut Output) {
        say(self.label, msg, sink);
    }

    /// One stdout line under the label.
    pub fn note(&self, msg: &[u8], sink: &mut Output) {
        super::answer(&q(&[self.label, b": ", msg, b"\n"]), sink);
    }

    pub fn scr_file(&self, name: &[u8]) -> Vec<u8> {
        q(&[&self.scr, b"/", name])
    }

    /// Where a held child's group is noted: the run folder, else the scratch.
    pub(crate) fn note_dir(&self) -> &[u8] {
        if self.run.is_empty() {
            &self.scr
        } else {
            &self.run
        }
    }

    /// dl_env_vars
    pub fn env_vars(&self) -> Vec<u8> {
        storage_vars().join(&b", "[..])
    }

    /// dl_run_make: the run folder and the run's one stamp; false when the drawer's scratch
    /// cannot hold it (never the system temp).
    pub fn run_make(&mut self) -> bool {
        let tmp = under(&self.ws, b".contexture/tmp");
        if !(is_dir(&tmp) || mkdir_p(&tmp)) || !writable(&tmp) {
            return false;
        }
        let pid = std::process::id().to_string();
        let run = q(&[&tmp, b"/driver-run.", pid.as_bytes()]);
        remove_tree(&run);
        let mut ok = true;
        for d in [run.clone(), q(&[&run, b"/in"]), q(&[&run, b"/out"])] {
            ok &= std::fs::create_dir(path_of(&d)).is_ok();
        }
        if !ok {
            return false;
        }
        self.run = run;
        super::hold_run(&self.run);
        self.stamp = q(&[
            &ctx_storage::sys::local_time("%Y%m%d-%H%M%S"),
            b"-",
            pid.as_bytes(),
        ]);
        std::fs::write(
            path_of(&q(&[&self.run, b"/stamp"])),
            q(&[&self.stamp, b"\n"]),
        )
        .is_ok()
    }

    /// dl_core_exec: a storage core tool from the workspace root, the scratch root and the
    /// freeze token exported into it when given.
    pub(crate) fn core_cmd(
        &self,
        scratch: Option<&[u8]>,
        token: bool,
        tool: &[u8],
        args: &[&[u8]],
    ) -> (Command, Command) {
        let make = || {
            let mut c = Command::new(path_of(&placed(&q(&[&self.core, b"/", tool]))));
            for a in args {
                c.arg(path_of(a));
            }
            c.current_dir(path_of(&self.ws))
                .env_remove("CTX_DIR")
                .env("CTX_ROOT", path_of(&self.ws))
                .env("CTX_STORE_WORKSPACE", path_of(&self.ws));
            if let Some(s) = scratch {
                c.env("CTX_SCRATCH_ROOT", path_of(s));
            }
            if token && self.token {
                c.env("CTX_STORAGE_MOVE", std::process::id().to_string());
            }
            c
        };
        (make(), make())
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the held storage tool call carries the scratch, token, tool, its arguments, the two output files and the sink"
    )]
    fn tool(
        &self,
        scratch: Option<&[u8]>,
        token: bool,
        tool: &[u8],
        args: &[&[u8]],
        out: &[u8],
        err: &[u8],
        sink: &mut Output,
    ) -> S<i32> {
        held(
            self.core_cmd(scratch, token, tool, args),
            Out::Files(&self.scr_file(out), &self.scr_file(err)),
            self.note_dir(),
            sink,
        )
    }

    /// dl_move <run subfolder> <store-move arguments>...
    pub fn mv(&self, sub: &[u8], args: &[&[u8]], sink: &mut Output) -> S<i32> {
        self.tool(
            Some(sub),
            true,
            b"store-move",
            args,
            b"move.out",
            b"move.err",
            sink,
        )
    }

    /// dl_take <source> <target>: the storage moving freeze for this run.
    pub fn take(&mut self, src: &[u8], tgt: &[u8], sink: &mut Output) -> S<i32> {
        let pid = std::process::id().to_string();
        let rc = self.tool(
            None,
            false,
            b"driver-resolver",
            &[
                &q(&[b"--driver=", src]),
                b"move-freeze",
                pid.as_bytes(),
                tgt,
            ],
            b"take.out",
            b"take.err",
            sink,
        )?;
        if rc == 0 {
            self.token = true;
        }
        Ok(rc)
    }

    /// dl_release
    pub fn release(&mut self, sink: &mut Output) -> S<i32> {
        if !self.token {
            return Ok(0);
        }
        let pid = std::process::id().to_string();
        let rc = held(
            self.core_cmd(
                None,
                false,
                b"driver-resolver",
                &[b"move-release", pid.as_bytes()],
            ),
            Out::Null(&self.scr_file(b"release.err")),
            self.note_dir(),
            sink,
        )?;
        if rc == 0 {
            self.token = false;
        }
        Ok(rc)
    }

    /// The release in an unwind, where no signal acts.
    pub fn release_now(&mut self, sink: &mut Output) -> i32 {
        self.release(sink).unwrap_or(2)
    }

    /// dl_namespaces: the namespaces the declaration listing names, none when it fails.
    pub fn namespaces(&self) -> Option<Vec<Vec<u8>>> {
        let listed = ctx_storage::store_data::list(&self.ws);
        if listed.rc != 0 {
            return None;
        }
        let out = listed.stdout;
        Some(
            ctx_storage::datafile::records(&out)
                .into_iter()
                .map(|l| l.split(|&c| c == b'\t').next().unwrap_or_default().to_vec())
                .collect(),
        )
    }

    /// dl_count <driver>: each namespace's key count through the driver, unknown when a count
    /// fails; none when the namespace listing fails.
    pub fn count(&self, driver: &[u8], sink: &mut Output) -> S<Option<Counts>> {
        let Some(nss) = self.namespaces() else {
            return Ok(None);
        };
        let mut v = Vec::new();
        for ns in nss.into_iter().filter(|n| !n.is_empty()) {
            let rc = self.tool(
                None,
                false,
                b"store-clear",
                &[b"count", &q(&[b"--driver=", driver]), &ns],
                b"count.out",
                b"count.err",
                sink,
            )?;
            let n = slurp(&self.scr_file(b"count.out"));
            v.push((
                ns,
                if rc == 0 && !n.is_empty() {
                    n
                } else {
                    b"unknown".to_vec()
                },
            ));
        }
        Ok(Some(v))
    }

    /// dl_ask <counts> <subject>: the old copy answer settled before anything is written.
    pub fn ask(&mut self, counts: &Counts, subject: &[u8], sink: &mut Output) -> S<()> {
        if !self.answer.is_empty() {
            return Ok(());
        }
        let h = holding(counts);
        if h.is_empty() {
            return Ok(());
        }
        let subj = q(&[subject, b": ", &h, b"; back it up or delete it"]);
        match crate::config::answer::choose(
            self.label,
            &subj,
            b"backup",
            b"--backup-old",
            b"delete",
            b"--delete-old",
            sink,
        ) {
            Ok(w) => {
                self.answer = w;
                Ok(())
            }
            Err(rc) => Err(Stop::Exit(rc)),
        }
    }

    /// dl_hook <part> <hook> <version> <direction> [<old copy> [<backup folder>]]: a driver
    /// hook as a held child, never with the freeze token, a storage variable, or a module tag or folder;
    /// a missing hook answers 0; line holds its first stderr line.
    #[expect(
        clippy::too_many_arguments,
        reason = "the driver hook run carries the part, hook, version, direction, old copy, backup folder and the sink"
    )]
    pub fn hook(
        &mut self,
        part: &[u8],
        hook: &[u8],
        version: &[u8],
        direction: &[u8],
        old: &[u8],
        backup: &[u8],
        sink: &mut Output,
    ) -> S<i32> {
        self.line.clear();
        let file = q(&[part, b"/hooks/", hook]);
        if !is_file(&file) {
            return Ok(0);
        }
        let driver = part.rsplit(|&c| c == b'/').next().unwrap_or(part).to_vec();
        let setup = |c: &mut Command| {
            c.current_dir(path_of(&self.ws));
            for v in storage_vars() {
                c.env_remove(path_of(&v));
            }
            for v in super::NOT_A_PACKAGE_HOOKS {
                c.env_remove(v);
            }
            c.env_remove("CTX_MODULE").env_remove("CTX_MODULE_DIR");
            c.env("CTX_ROOT", path_of(&self.ws))
                .env("CTX_BIN", path_of(&self.bin))
                .env("CTX_EXTENSION_NAME", path_of(&self.pkg))
                .env("CTX_EXTENSION_VERSION", path_of(version))
                .env("CTX_EXTENSION_ROOT", path_of(&self.pkg_root))
                .env("CTX_DRIVER", path_of(&driver))
                .env("CTX_DRIVER_DIRECTION", path_of(direction))
                .env("LC_ALL", "C");
            if !old.is_empty() {
                c.env("CTX_DRIVER_OLD_COPY", path_of(old));
            }
            if !backup.is_empty() {
                c.env("CTX_DRIVER_BACKUP", path_of(backup));
            }
        };
        let rc = held(
            part_command(&file, false, &setup),
            Out::Files(&self.scr_file(b"hook.out"), &self.scr_file(b"hook.err")),
            self.note_dir(),
            sink,
        )?;
        self.line = first(&self.scr_file(b"hook.err"));
        Ok(rc)
    }

    /// dl_finish_out <driver> <version> <backup|delete>: the driver's finish out; done says
    /// what it did with its own storage.
    pub fn finish_out(
        &mut self,
        driver: &[u8],
        version: &[u8],
        ans: &[u8],
        sink: &mut Output,
    ) -> S<i32> {
        let part = q(&[
            &under(&self.ws, b".contexture/extensions/storage/drivers/"),
            driver,
        ]);
        let mut b = Vec::new();
        if ans == b"backup" {
            b = q(&[
                &under(&self.ws, b".contexture/backups/move-"),
                &self.stamp,
                b"/@",
                driver,
            ]);
            if !mkdir_p(&b) {
                self.line = b"the backup folder cannot be made in the drawer".to_vec();
                return Ok(2);
            }
        }
        let rc = self.hook(&part, b"finish", version, b"out", ans, &b, sink)?;
        self.done = if b.is_empty() {
            b"deleted".to_vec()
        } else if std::fs::remove_dir(path_of(&b)).is_ok() {
            let _ = std::fs::remove_dir(path_of(&ctx_storage::sys::dirname(&b)));
            b"held nothing to back up".to_vec()
        } else {
            q(&[b"moved into the backup stamped ", &self.stamp])
        };
        Ok(rc)
    }

    fn conf(&self) -> Vec<u8> {
        q(&[&self.drawer, b"/config"])
    }

    pub(crate) fn run_file(&self, name: &[u8]) -> Vec<u8> {
        q(&[&self.run, b"/", name])
    }

    /// dl_conf_save: the configuration's bytes and mode (or its absence) saved in the run folder.
    pub fn conf_save(&mut self) -> bool {
        let (saved, expect) = (
            self.run_file(b"config.saved"),
            self.run_file(b"config.expect"),
        );
        let _ = std::fs::remove_file(path_of(&saved));
        let _ = std::fs::remove_file(path_of(&expect));
        if is_file(&self.conf()) && !cp_p(&self.conf(), &saved) {
            return false;
        }
        if std::fs::write(path_of(&self.run_file(b"config.keys")), b"").is_err() {
            return false;
        }
        self.conf_saved = true;
        self.conf_mark();
        true
    }

    fn conf_mark(&self) {
        let expect = self.run_file(b"config.expect");
        if is_file(&self.conf()) {
            cp_p(&self.conf(), &expect);
        } else {
            let _ = std::fs::remove_file(path_of(&expect));
        }
    }

    fn note_key(&self, key: &[u8]) {
        let keys = self.run_file(b"config.keys");
        if !lines(&keys).iter().any(|l| l == key) {
            let mut b = std::fs::read(path_of(&keys)).unwrap_or_default();
            b.extend_from_slice(&q(&[key, b"\n"]));
            let _ = std::fs::write(path_of(&keys), b);
        }
    }

    fn write(&mut self, key: &[u8], mode: Mode<'_>) -> i32 {
        self.note_key(key);
        match apply(&self.drawer, key, mode, ctx_storage::LOCK_WAIT) {
            Ok(()) => {
                self.conf_err.clear();
                self.conf_mark();
                0
            }
            Err(f) => {
                self.conf_err = f.stderr;
                f.rc
            }
        }
    }

    pub fn conf_set(&mut self, key: &[u8], val: &[u8]) -> i32 {
        self.write(key, Mode::Set(val))
    }

    pub fn conf_unset(&mut self, key: &[u8]) -> i32 {
        self.write(key, Mode::Unset)
    }

    /// dl_conf_revert <key>: one key put back to its saved value (or unset when it had none).
    pub fn conf_revert(&mut self, key: &[u8]) {
        let saved = self.run_file(b"config.saved");
        match is_file(&saved).then(|| ctx_storage::conf::get_file(&saved, key)) {
            Some(Ok(Some(v))) if !v.is_empty() => self.conf_set(key, &v),
            _ => self.conf_unset(key),
        };
    }

    /// The run's writes so far stand: a later put back restores none of them (a format change
    /// whose move out passed keeps posix configured whatever its move in does).
    pub fn conf_settle(&mut self) {
        self.conf_saved = false;
    }

    /// dl_conf_back: the saved bytes put back under the lock while the file holds what the
    /// run's writes left, else each noted key alone, said so.
    pub fn conf_back(&mut self, sink: &mut Output) -> i32 {
        if !self.conf_saved {
            return 0;
        }
        self.conf_saved = false;
        let saved = self.run_file(b"config.saved");
        let expect = self.run_file(b"config.expect");
        let s: Vec<u8> = if is_file(&saved) {
            saved
        } else {
            b"-".to_vec()
        };
        let rc = if is_file(&expect) {
            match apply(
                &self.drawer,
                &s,
                Mode::Restore(&expect),
                ctx_storage::LOCK_WAIT,
            ) {
                Ok(()) => 0,
                Err(f) => f.rc,
            }
        } else if is_file(&self.conf()) {
            3
        } else {
            0
        };
        if rc == 0 {
            return 0;
        }
        if rc != 3 {
            return rc;
        }
        for k in lines(&self.run_file(b"config.keys"))
            .into_iter()
            .filter(|k| !k.is_empty())
        {
            let v = if s != b"-" {
                ctx_storage::conf::get_file(&s, &k)
                    .ok()
                    .flatten()
                    .filter(|v| !v.is_empty())
            } else {
                None
            };
            let r = match v {
                Some(v) => apply(&self.drawer, &k, Mode::Set(&v), ctx_storage::LOCK_WAIT),
                None => apply(&self.drawer, &k, Mode::Unset, ctx_storage::LOCK_WAIT),
            };
            if r.is_err() {
                return 2;
            }
        }
        self.err(b"the workspace configuration changed during the run, so each key the run wrote was put back alone", sink);
        0
    }

    /// dl_driver_pkgs: (extension, driver, version) per installed driver extension.
    pub fn driver_pkgs(&self) -> Vec<(Vec<u8>, Vec<u8>, Vec<u8>)> {
        let mut v = Vec::new();
        for f in super::state_records(&self.state) {
            let l = rec_file(&f);
            let (p, ver, k, d) = (
                super::first2(&l, b"package"),
                super::first2(&l, b"version"),
                super::first2(&l, b"kind"),
                super::first2(&l, b"driver"),
            );
            if k == b"driver" && !p.is_empty() && !d.is_empty() {
                v.push((p, d, ver));
            }
        }
        v
    }

    /// dl_written <run subfolder>: the keys the copy sent per namespace, before an unwind.
    fn note_written(&mut self, sub: &[u8]) {
        self.written = super::listed(sub)
            .into_iter()
            .filter_map(|n| n.strip_prefix(b"written.").map(<[u8]>::to_vec))
            .filter(|ns| is_file(&q(&[sub, b"/written.", ns])))
            .map(|ns| {
                let n = lines(&q(&[sub, b"/written.", &ns])).len() as u64;
                (ns, n)
            })
            .collect();
    }

    /// dl_unwound <unwind stdout>: '<namespace> <w> written, <d> deleted' joined by semicolons.
    fn unwound_of(&self, out: &[u8]) -> Vec<u8> {
        let mut deleted: Vec<(Vec<u8>, u64)> = Vec::new();
        for l in lines(out) {
            if let Some(i) = ctx_storage::sys::find(&l, b": ") {
                let ns = l[..i].to_vec();
                let n = num(&l[i + 2..]);
                if let Some(e) = deleted.iter_mut().find(|(k, _)| *k == ns) {
                    e.1 = n;
                } else {
                    deleted.push((ns, n));
                }
            }
        }
        let mut parts: Vec<Vec<u8>> = Vec::new();
        for (ns, w) in &self.written {
            let d = deleted
                .iter()
                .find(|(k, _)| k == ns)
                .map(|(_, n)| *n)
                .unwrap_or(0);
            if *w > 0 || d > 0 {
                parts.push(q(&[
                    ns,
                    b" ",
                    w.to_string().as_bytes(),
                    b" written, ",
                    d.to_string().as_bytes(),
                    b" deleted",
                ]));
            }
        }
        parts.join(&b"; "[..])
    }

    /// The written note and the unwind of one move's copy, its words; an unwind that stops
    /// gives none.
    pub fn unwind_copy(&mut self, sub: &[u8], target: &[u8], sink: &mut Output) -> Option<Vec<u8>> {
        self.note_written(sub);
        match self.mv(sub, &[b"unwind", target], sink) {
            Ok(0) => Some(self.unwound_of(&self.scr_file(b"move.out"))),
            _ => None,
        }
    }

    /// dl_out <driver>: the move back into posix through the check; step names the step
    /// reached, line a failure's reason, out_lines the copy's lines.
    pub fn out(&mut self, driver: &[u8], sink: &mut Output) -> S<i32> {
        if let Some(line) = super::uninstall::driver_uninstall_off(
            ctx_storage::drawer::format(&self.drawer).unwrap_or(0),
        ) {
            self.line = line.to_vec();
            return Ok(1);
        }
        self.o_copy = false;
        self.o_switch = false;
        self.step = b"the freeze".to_vec();
        if !self.conf_save() {
            self.line = b"the workspace configuration cannot be saved in the run folder".to_vec();
            return Ok(2);
        }
        if self.take(driver, b"posix", sink)? != 0 {
            self.line = first(&self.scr_file(b"take.err"));
            return Ok(2);
        }
        self.step = b"the copy into posix".to_vec();
        self.o_copy = true;
        let sub = q(&[&self.run, b"/out"]);
        if self.mv(&sub, &[b"copy", driver, b"posix"], sink)? != 0 {
            self.line = first(&self.scr_file(b"move.err"));
            return Ok(2);
        }
        self.out_lines = slurp(&self.scr_file(b"move.out"));
        self.step = b"the switch to posix".to_vec();
        self.o_switch = true;
        if self.conf_unset(b"storage.driver") != 0 {
            self.line = first_of(&self.conf_err);
            return Ok(2);
        }
        self.step = b"the check through posix".to_vec();
        if self.mv(&sub, &[b"check", driver], sink)? != 0 {
            self.line = first(&self.scr_file(b"move.err"));
            return Ok(2);
        }
        Ok(0)
    }

    /// dl_out_unwind: a failed move out undone, signals ignored.
    pub fn out_unwind(&mut self, sink: &mut Output) -> i32 {
        self.unwound.clear();
        if super::uninstall::driver_uninstall_off(
            ctx_storage::drawer::format(&self.drawer).unwrap_or(0),
        )
        .is_some()
        {
            if self.o_switch {
                self.conf_revert(b"storage.driver");
            }
            let _ = self.release_now(sink);
            let _ = self.conf_back(sink);
            return 2;
        }
        let mut rc = 0;
        if self.o_switch {
            self.conf_revert(b"storage.driver");
        }
        if self.o_copy {
            let sub = q(&[&self.run, b"/out"]);
            match self.unwind_copy(&sub, b"posix", sink) {
                Some(u) => self.unwound = u,
                None => {
                    self.unwound = q(&[
                        b"the unwind of the posix copy stopped (",
                        &first(&self.scr_file(b"move.err")),
                        b"), so its freeze stays for the next driver extension run, which deletes that copy",
                    ]);
                    rc = 2;
                }
            }
        }
        if rc == 0 {
            self.release_now(sink);
        }
        if self.conf_back(sink) != 0 {
            rc = 2;
        }
        rc
    }

    /// dl_recover: the move state read first by every driver extension run, once every stopped
    /// run's held group is stopped: held refuses rc 2, a stale one is recovered, then each stopped
    /// run's kept step finished; the exit code.
    pub fn recover(&mut self, sink: &mut Output) -> S<i32> {
        for d in self.runs().into_iter().filter(|d| self.dead(d)) {
            stop_noted(&d, sink);
        }
        let rc = self.tool(
            None,
            false,
            b"driver-resolver",
            &[b"move-state"],
            b"state.out",
            b"state.err",
            sink,
        )?;
        let line = slurp(&self.scr_file(b"state.out"));
        if rc != 0 {
            self.err(
                &q(&[
                    b"the storage moving state cannot be read (",
                    &first(&self.scr_file(b"state.err")),
                    b")",
                ]),
                sink,
            );
            return Ok(2);
        }
        if line == b"free" {
        } else if line == b"held" {
            self.err(b"storage is being moved by another run; retry after that move ends (ERR_STORAGE_LOCKED)", sink);
            return Ok(2);
        } else if let Some(d) = line.strip_prefix(b"held ") {
            self.err(
                &q(&[
                    b"storage is being moved to driver '",
                    d,
                    b"' by another run; retry after that move ends (ERR_STORAGE_LOCKED)",
                ]),
                sink,
            );
            return Ok(2);
        } else if let Some(t) = line.strip_prefix(b"stale ") {
            let rc = self.stale(t, sink)?;
            if rc != 0 {
                return Ok(rc);
            }
        } else {
            self.err(
                &q(&[b"the storage moving state reads '", &line, b"'"]),
                sink,
            );
            return Ok(2);
        }
        self.kept(sink)
    }

    /// dl_clear <source>: a crashed move's freeze removed through a take naming posix and the
    /// release.
    fn clear(&mut self, src: &[u8], sink: &mut Output) -> S<i32> {
        if self.take(src, b"posix", sink)? != 0 {
            self.err(
                &q(&[
                    b"the freeze a stopped move left cannot be cleared (",
                    &first(&self.scr_file(b"take.err")),
                    b")",
                ]),
                sink,
            );
            return Ok(2);
        }
        self.release(sink)
    }

    fn runs(&self) -> Vec<Vec<u8>> {
        let tmp = under(&self.ws, b".contexture/tmp");
        super::listed(&tmp)
            .into_iter()
            .filter(|n| n.starts_with(b"driver-run."))
            .map(|n| q(&[&tmp, b"/", &n]))
            .collect()
    }

    /// dl_kept_for <driver>: a stopped run's folder holds an unfinished step of a move into it.
    fn kept_for(&self, driver: &[u8]) -> bool {
        self.runs().iter().any(|d| {
            let (pending, run) = (q(&[d, b"/pending"]), q(&[d, b"/run"]));
            let full = std::fs::metadata(path_of(&pending)).is_ok_and(|m| m.len() > 0);
            full && is_file(&run)
                && rec_file(&run)
                    .first()
                    .and_then(|r| r.f.get(1))
                    .is_some_and(|f| f == driver)
        })
    }

    fn stale(&mut self, t: &[u8], sink: &mut Output) -> S<i32> {
        let c = crate::config::effective_driver(&self.drawer);
        if t == b"posix" && c == b"posix" {
            if self.clear(b"posix", sink)? != 0 {
                return Ok(2);
            }
            let mut what = b"the record reads from posix".to_vec();
            if let Some((p, d, v)) = self.driver_pkgs().into_iter().next() {
                let Some(counts) = self.count(&d, sink)? else {
                    self.err(
                        b"the namespaces cannot be listed, so the stopped move cannot be recovered",
                        sink,
                    );
                    return Ok(2);
                };
                if !holding(&counts).is_empty() {
                    self.ask(
                        &counts,
                        &q(&[
                            b"a stopped move back into posix left the '",
                            &d,
                            b"' driver's own storage, the old copy",
                        ]),
                        sink,
                    )?;
                    let ans = if self.answer.is_empty() {
                        b"backup".to_vec()
                    } else {
                        self.answer.clone()
                    };
                    if self.finish_out(&d, &v, &ans, sink)? != 0 {
                        self.err(
                            &q(&[
                                b"found a move back into posix stopped after its switch, but the '",
                                &d,
                                b"' driver's finish failed (",
                                &self.line,
                                b"); run the uninstall of ",
                                &p,
                                b" with the human's answer to finish",
                            ]),
                            sink,
                        );
                        return Ok(2);
                    }
                    what = q(&[
                        &what,
                        b"; the '",
                        &d,
                        b"' driver's own storage ",
                        &self.done,
                    ]);
                }
                what = q(&[&what, b"; ", &p, b" stays installed, not configured"]);
            }
            self.note(
                &q(&[
                    b"recovered a move back into posix stopped after its switch: ",
                    &what,
                ]),
                sink,
            );
        } else if t == c.as_slice() {
            if self.kept_for(t) {
                return Ok(0);
            }
            if self.clear(b"posix", sink)? != 0 {
                return Ok(2);
            }
            self.note(
                &q(&[
                    b"recovered a move into '",
                    t,
                    b"' stopped after its switch: the record reads from '",
                    t,
                    b"' and nothing was left to finish",
                ]),
                sink,
            );
        } else if t == b"posix" {
            if self.take(&c, b"posix", sink)? != 0 {
                self.err(
                    &q(&[
                        b"the freeze a stopped move left cannot be cleared (",
                        &first(&self.scr_file(b"take.err")),
                        b")",
                    ]),
                    sink,
                );
                return Ok(2);
            }
            let Some(nss) = self.namespaces() else {
                self.release_now(sink);
                self.err(
                    b"the namespaces cannot be listed, so the stopped move cannot be recovered",
                    sink,
                );
                return Ok(2);
            };
            let mut n: u64 = 0;
            for ns in nss.into_iter().filter(|n| !n.is_empty()) {
                if self.tool(
                    None,
                    true,
                    b"store-clear",
                    &[b"namespace", b"--driver=posix", &ns],
                    b"clear.out",
                    b"clear.err",
                    sink,
                )? != 0
                {
                    self.release_now(sink);
                    self.err(
                        &q(&[
                            b"the partial posix copy a stopped move back left cannot be deleted (",
                            &first(&self.scr_file(b"clear.err")),
                            b")",
                        ]),
                        sink,
                    );
                    return Ok(2);
                }
                n += num(&slurp(&self.scr_file(b"clear.out")));
            }
            self.release(sink)?;
            self.note(
                &q(&[
                    b"recovered a move back into posix stopped before its switch: deleted the ",
                    n.to_string().as_bytes(),
                    b" keys of its partial posix copy; the record reads from '",
                    &c,
                    b"'",
                ]),
                sink,
            );
        } else {
            let mut what = b"nothing of it was found installed".to_vec();
            if let Some((p, d, v)) = self.driver_pkgs().into_iter().find(|(_, d, _)| d == t) {
                let part = q(&[
                    &under(&self.ws, b".contexture/extensions/storage/drivers/"),
                    &d,
                ]);
                if self.hook(&part, b"cleanup", &v, b"in", b"", b"", sink)? != 0 {
                    self.err(
                        &q(&[
                            b"found a move into '",
                            &d,
                            b"' stopped before its switch, but the driver's cleanup failed (",
                            &self.line,
                            b")",
                        ]),
                        sink,
                    );
                    return Ok(2);
                }
                what = q(&[
                    b"the driver's cleanup removed what the move made; ",
                    &p,
                    b" stays installed, not configured",
                ]);
            }
            if self.clear(b"posix", sink)? != 0 {
                return Ok(2);
            }
            self.note(
                &q(&[
                    b"recovered a move into '",
                    t,
                    b"' stopped before its switch: the record reads from '",
                    &c,
                    b"'; ",
                    &what,
                ]),
                sink,
            );
        }
        Ok(0)
    }

    /// dl_kept: each stopped run's folder (its pid gone, its held group stopped): an unfinished
    /// step of a move into the configured driver finished, every such folder then removed.
    /// A stopped run's folder: its pid in its name, never this run's, gone.
    fn dead(&self, d: &[u8]) -> bool {
        let p = d.rsplit(|&c| c == b'.').next().unwrap_or_default();
        is_dir(d)
            && !p.is_empty()
            && p.iter().all(u8::is_ascii_digit)
            && p != std::process::id().to_string().as_bytes()
            && !alive_since(p, d)
    }

    fn kept(&mut self, sink: &mut Output) -> S<i32> {
        for d in self.runs() {
            if !self.dead(&d) {
                continue;
            }
            stop_noted(&d, sink);
            let full =
                std::fs::metadata(path_of(&q(&[&d, b"/pending"]))).is_ok_and(|m| m.len() > 0);
            if full && is_file(&q(&[&d, b"/run"])) {
                let rc = self.kept_finish(&d, sink)?;
                if rc != 0 {
                    return Ok(rc);
                }
            }
            remove_tree(&d);
        }
        Ok(0)
    }

    fn kept_finish(&mut self, d: &[u8], sink: &mut Output) -> S<i32> {
        let runf = std::fs::read(path_of(&q(&[d, b"/run"]))).unwrap_or_default();
        let Some(nl) = runf.iter().position(|&c| c == b'\n') else {
            return Ok(0);
        };
        let f = ctx_storage::datafile::awk_fields(&runf[..nl]);
        let at = |i: usize| f.get(i).map(|s| s.to_vec()).unwrap_or_default();
        let (pkg, drv) = (at(0), at(1));
        let ver: Vec<u8> = if f.len() > 3 {
            f[2..].join(&b' ')
        } else {
            at(2)
        };
        if crate::config::effective_driver(&self.drawer) != drv {
            return Ok(0);
        }
        let stamp = lines(&q(&[d, b"/stamp"]))
            .into_iter()
            .next()
            .unwrap_or_default();
        let pending = q(&[d, b"/pending"]);
        let sub = q(&[d, b"/in"]);
        let mut said = Vec::new();
        let counts = if holds(&pending, b"retire") {
            let Some(c) = self.count(b"posix", sink)? else {
                self.err(b"the namespaces cannot be listed, so a stopped run's old copy step cannot be finished", sink);
                return Ok(2);
            };
            if holding(&c).is_empty() {
                drop_pending(&pending, &[b"check", b"retire"]);
                said = b"its old copy step had already run".to_vec();
            }
            c
        } else {
            Vec::new()
        };
        if holds(&pending, b"retire") {
            self.ask(
                &counts,
                &q(&[
                    b"a stopped run of '",
                    &pkg,
                    b"' left the old posix copy of the record it moved into '",
                    &drv,
                    b"'",
                ]),
                sink,
            )?;
            if self.take(b"posix", &drv, sink)? != 0 {
                self.err(&q(&[b"a stopped run's old copy step cannot be finished: the freeze cannot be taken (", &first(&self.scr_file(b"take.err")), b")"]), sink);
                return Ok(2);
            }
            let mut why = Vec::new();
            if holds(&pending, b"check") {
                if self.mv(&sub, &[b"check", b"posix"], sink)? == 0 {
                    drop_pending(&pending, &[b"check"]);
                    said = b"its check passed again".to_vec();
                } else {
                    why = first(&self.scr_file(b"move.err"));
                }
            }
            let ans = if self.answer.is_empty() {
                b"backup".to_vec()
            } else {
                self.answer.clone()
            };
            let rc = if why.is_empty() {
                self.mv(&sub, &[b"retire", b"posix", &ans, &stamp], sink)?
            } else {
                self.mv(
                    &sub,
                    &[b"retire", b"posix", b"backup", &stamp, b"--rescan"],
                    sink,
                )?
            };
            if rc != 0 {
                self.release_now(sink);
                self.err(
                    &q(&[
                        b"a stopped run's old copy step cannot be finished (",
                        &first(&self.scr_file(b"move.err")),
                        b"); its run state stays for the next driver extension run",
                    ]),
                    sink,
                );
                return Ok(2);
            }
            self.release(sink)?;
            let last = last_line(&self.scr_file(b"move.out")).unwrap_or_default();
            said = if said.is_empty() {
                last
            } else {
                q(&[&said, b"; ", &last])
            };
            drop_pending(&pending, &[b"check", b"retire"]);
            if !why.is_empty() {
                self.err(&q(&[
                    b"warning: a run of '",
                    &pkg,
                    b"' stopped after its switch, and its check run again no longer passes (",
                    &why,
                    b"), so the '",
                    &drv,
                    b"' driver took writes after the stop: the old posix copy was saved from a fresh scan of posix into the backup stamped ",
                    &stamp,
                    b", kept whatever the answer, then retired",
                ]), sink);
            }
        }
        if holds(&pending, b"finish") {
            let part = q(&[
                &under(&self.ws, b".contexture/extensions/storage/drivers/"),
                &drv,
            ]);
            if self.hook(&part, b"finish", &ver, b"in", b"", b"", sink)? != 0 {
                self.err(
                    &q(&[
                        b"a stopped run's driver finish cannot be completed (",
                        &self.line,
                        b")",
                    ]),
                    sink,
                );
                return Ok(2);
            }
            said = if said.is_empty() {
                b"the driver's finish ran".to_vec()
            } else {
                q(&[&said, b"; the driver's finish ran"])
            };
        }
        let said = if said.is_empty() {
            b"nothing remained".to_vec()
        } else {
            said
        };
        self.note(
            &q(&[
                b"finished what a stopped run of '",
                &pkg,
                b"' left after its verify: ",
                &said,
            ]),
            sink,
        );
        Ok(0)
    }
}

/// dl_holding <counts>: the namespaces holding a key (or whose count failed), for a line.
pub(crate) fn holding(counts: &Counts) -> Vec<u8> {
    counts
        .iter()
        .filter(|(_, n)| n != b"0")
        .map(|(ns, n)| q(&[ns, b" (", &super::keys_text(n), b")"]))
        .collect::<Vec<_>>()
        .join(&b", "[..])
}

/// dl_carried <run subfolder>: the keys a move copied, summed over its namespaces.
pub(crate) fn carried(sub: &[u8]) -> u64 {
    super::listed(sub)
        .into_iter()
        .filter(|n| n.starts_with(b"copied."))
        .map(|n| q(&[sub, b"/", &n]))
        .filter(|f| is_file(f))
        .flat_map(|f| lines(&f))
        .map(|l| num(&l))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::Dl;
    use crate::stream::Output;
    use ctx_storage::sys::os_bytes;
    use std::path::Path;

    #[test]
    fn the_move_out_and_its_unwind_refuse_off_at_format_two_before_any_freeze() {
        let exe = std::env::current_exe().expect("test exe");
        let profile = exe.parent().and_then(Path::parent).expect("test profile");
        let root = profile
            .join("tmp")
            .join(format!("ctx-driver-off-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".contexture")).expect("drawer");
        std::fs::write(root.join(".contexture/config"), "record.format: 2\n").expect("config");
        let ws = os_bytes(root.as_os_str());
        let mut dl = Dl::new(
            &ws,
            b"extension-uninstall",
            b"",
            b"",
            b"twin-pkg",
            b"",
            b"delete",
        );
        let mut sink = Output::capture();
        let out_rc = match dl.out(b"twin", &mut sink) {
            Ok(rc) => rc,
            Err(_) => panic!("out must refuse by its line, not stop"),
        };
        assert_eq!(out_rc, 1);
        assert_eq!(
            String::from_utf8_lossy(&dl.line),
            "driver extensions are off until the storage move is reworked; no record move back at format 2, nothing removed, no freeze taken (ERR_INVALID_TRANSITION)"
        );
        assert_eq!(dl.out_unwind(&mut sink), 2);
        assert!(dl.unwound.is_empty());
        assert!(String::from_utf8_lossy(sink.err_text()).is_empty());
        assert!(!root.join(".contexture/tmp").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
