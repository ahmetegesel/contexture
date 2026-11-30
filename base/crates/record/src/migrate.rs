//! The record migration's plumbing: the shell's u_unit_migrate over the unchanged
//! lib/migrate.awk, one unit's stored artifacts at a time. The root move and the pointer
//! rewrite retire in phase C; this phase keeps them for parity with v0.86.0.

use std::process::{Command, Stdio};

use ctx_storage::sys::{env_bytes, is_dir, path_of, q};

use crate::model::BlockKind;
use crate::ops::{ident_valid, Engine};
use crate::store::Fail;
use crate::text::{b64, escape, q_join};

fn scratch_file(e: &mut Engine, name: &[u8]) -> Result<Vec<u8>, Fail> {
    let d = e.work.scratch()?;
    Ok(q_join(&[&d, b"/", name]))
}

fn migrate_awk(e: &Engine) -> Option<Vec<u8>> {
    [q(&[&e.store.root, b"/.contexture/modules/unit/lib/migrate.awk"]), q(&[&e.store.root, b"/base/.contexture/modules/unit/lib/migrate.awk"])]
        .into_iter()
        .find(|p| ctx_storage::sys::is_file(p))
}

fn run_awk(prog: &[u8], envs: &[(&str, Vec<u8>)], files: &[Vec<u8>]) -> Result<Vec<u8>, Fail> {
    let mut c = Command::new("awk");
    c.arg("-f").arg(path_of(prog));
    for f in files {
        c.arg(path_of(f));
    }
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for (k, v) in envs {
        c.env(k, if v.is_empty() { std::ffi::OsString::new() } else { path_of(v).into_os_string() });
    }
    ctx_storage::entry::child(&mut c);
    let out = c.output().map_err(|x| Fail { rc: 2, stderr: format!("awk: {x}\n").into_bytes() })?;
    if !out.status.success() {
        return Err(Fail { rc: out.status.code().unwrap_or(2), stderr: out.stderr });
    }
    Ok(out.stdout)
}

impl Engine {
    pub fn f_migrate(&mut self) -> Result<Vec<u8>, Fail> {
        let mut argv = vec![self.unit.clone()];
        argv.extend(self.args.clone());
        let mut dry = false;
        let mut collect = false;
        let mut i = 0;
        while i < argv.len() {
            match argv[i].as_slice() {
                b"--dry-run" => {
                    dry = true;
                    i += 1;
                }
                b"--collect" => {
                    dry = true;
                    collect = true;
                    i += 1;
                }
                _ => break,
            }
        }
        let rest: Vec<Vec<u8>> = argv[i..].to_vec();
        if rest.is_empty() {
            return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"unit.migrate takes the units or --all"));
        }
        let mg_dir = match std::env::var_os("MG_DIR") {
            Some(v) => ctx_storage::sys::os_bytes(&v),
            None => self.work.scratch()?,
        };
        if !is_dir(&mg_dir) || !ctx_storage::sys::writable(&mg_dir) {
            return Err(self.refuse(2, b"ERR_STORAGE_WRITE", b"cannot write the census folder"));
        }
        let _ = std::fs::write(path_of(&q_join(&[&mg_dir, b"/units.txt"])), b"");
        let _ = std::fs::write(path_of(&q_join(&[&mg_dir, b"/residual.tsv"])), b"");        let all = rest[0] == b"--all";
        let mut targets: Vec<Vec<u8>> = Vec::new();
        if !all {
            for u in &rest {
                if !ident_valid(u) {
                    return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", &q_join(&[b"malformed unit '", u, b"'"])));
                }
                if !self.held(u)? {
                    return Err(self.refuse(1, b"ERR_ENTITY_NOT_FOUND", &q_join(&[b"unit '", u, b"' not found"])));
                }
                targets.push(u.clone());
            }
        }
        let keys = self.store.list(b"").map_err(|f| self.store_fail(f, b"store.list", b"the storage layer list failed (ERR_STORAGE_READ)"))?;
        let mut held: Vec<Vec<u8>> = Vec::new();
        for k in &keys {
            if let Some(u) = k.strip_suffix(b"/state") {
                if !u.contains(&b'/') && ident_valid(u) && !held.iter().any(|x| x == u) {
                    held.push(u.to_vec());
                }
            }
        }
        if all {
            targets = held.clone();
        }
        let held_file = scratch_file(self, b"mg.held")?;
        std::fs::write(path_of(&held_file), held.iter().flat_map(|u| [u.as_slice(), b"\n"].concat()).collect::<Vec<u8>>()).map_err(|_| self.refuse(2, b"ERR_STORAGE_WRITE", b"cannot write the census folder"))?;
        let promote = self.store.has(b"store.promote").unwrap_or(false);
        if collect {
            let Some(old) = std::env::var_os("MG_FWD_OLD") else {
                return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"unit.migrate --collect takes a forward"));
            };
            let Some(new) = std::env::var_os("MG_FWD_NEW") else {
                return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"unit.migrate --collect takes a forward"));
            };
            let (old, new) = (ctx_storage::sys::os_bytes(&old), ctx_storage::sys::os_bytes(&new));
            let cand = q_join(&[&mg_dir, b"/forward.cand"]);
            let _ = std::fs::write(path_of(&cand), b"");
            let Some(prog) = migrate_awk(self) else {
                return Err(self.refuse(2, b"ERR_DRIVER_NOT_FOUND", b"the record migration program is not installed"));
            };
            for u in &targets {
                let map = self.build_map(u)?;
                let files = self.map_files(&map);
                let envs = vec![
                    ("MG_MODE", b"collect".to_vec()),
                    ("MG_UNIT", u.clone()),
                    ("MG_REPOS", env_bytes("MG_REPOS")),
                    ("MG_HELD", held_file.clone()),
                    ("MG_MAP", map.0.clone()),
                    ("MG_CENSUS", b"/dev/null".to_vec()),
                    ("MG_CHANGED", Vec::new()),
                    ("MG_FWD_OLD", old.clone()),
                    ("MG_FWD_NEW", new.clone()),
                    ("MG_FWD_OUT", cand.clone()),
                ];
                run_awk(&prog, &envs, &files)?;
            }
            let n = std::fs::read(path_of(&cand)).unwrap_or_default().split(|&c| c == b'\n').filter(|l| !l.is_empty()).count();
            return Ok(q_join(&[b"{\"collected\":", n.to_string().as_bytes(), b"}"]));
        }
        let mut moved = 0usize;
        let mut rewritten = 0usize;
        let mut migrated = 0usize;
        let Some(prog) = migrate_awk(self) else {
            return Err(self.refuse(2, b"ERR_DRIVER_NOT_FOUND", b"the record migration program is not installed"));
        };
        for u in &targets {
            let _ = std::fs::OpenOptions::new().append(true).open(path_of(&q_join(&[&mg_dir, b"/units.txt"]))).and_then(|mut f| std::io::Write::write_all(&mut f, &q_join(&[u, b"\n"])));
            if !dry {
                self.lock_unit(u)?;
            }
            let mut hit = false;
            if promote && !dry {
                match self.store.promote(&q_join(&[u, b"/"])) {
                    Ok(ans) => {
                        if ans.windows(15).any(|w| w == b"\"state\":\"moved\"") {
                            moved += 1;
                            hit = true;
                        }
                    }
                    Err(f) => {
                        let msg = crate::ops4::first_line_msg(&f.stderr);
                        return Err(Fail { rc: f.rc, stderr: q_join(&[self.label(), b": error: unit '", u, b"': ", &msg, b"\n"]) });
                    }
                }
            }
            let (map, files, keys) = self.build_map(u)?;
            let changed_file = scratch_file(self, b"mg.changed")?;
            let _ = std::fs::write(path_of(&changed_file), b"");
            let before = q_join(&[&mg_dir, b"/before.tsv"]);
            let envs = vec![
                ("MG_MODE", b"rewrite".to_vec()),
                ("MG_UNIT", u.clone()),
                ("MG_REPOS", env_bytes("MG_REPOS")),
                ("MG_HELD", held_file.clone()),
                ("MG_MAP", map.clone()),
                ("MG_CENSUS", before),
                ("MG_CHANGED", changed_file.clone()),
                ("MG_FWD_OLD", env_bytes("MG_FWD_OLD")),
                ("MG_FWD_NEW", env_bytes("MG_FWD_NEW")),
                ("MG_FWD_CHECK", env_bytes("MG_FWD_CHECK")),
            ];
            run_awk(&prog, &envs, &files)?;
            let changed: Vec<Vec<u8>> = std::fs::read(path_of(&changed_file)).unwrap_or_default().split(|&c| c == b'\n').filter(|l| !l.is_empty()).map(|l| l.to_vec()).collect();
            // the after map: a changed artifact reads its output, every other its input
            let mut map2 = Vec::new();
            let mut files2 = Vec::new();
            for (src, kind, lane, out, part, _nl) in &keys {
                let s = if changed.iter().any(|c| c == part) { out.clone() } else { src.clone() };
                map2.extend_from_slice(&q_join(&[&s, b"\t", kind, b"\t", lane, b"\t", &s, b".after\t", part, b"\t1\n"]));
                files2.push(s);
            }
            let map2_file = scratch_file(self, b"mg.map2")?;
            std::fs::write(path_of(&map2_file), &map2).map_err(|_| self.refuse(2, b"ERR_STORAGE_WRITE", b"cannot write the census folder"))?;
            let after = q_join(&[&mg_dir, b"/after.tsv"]);
            let envs2 = vec![
                ("MG_MODE", b"census".to_vec()),
                ("MG_UNIT", u.clone()),
                ("MG_REPOS", env_bytes("MG_REPOS")),
                ("MG_HELD", held_file.clone()),
                ("MG_MAP", map2_file.clone()),
                ("MG_CENSUS", after),
                ("MG_CHANGED", Vec::new()),
                ("MG_FWD_OLD", env_bytes("MG_FWD_OLD")),
                ("MG_FWD_NEW", env_bytes("MG_FWD_NEW")),
                ("MG_FWD_CHECK", env_bytes("MG_FWD_CHECK")),
            ];
            run_awk(&prog, &envs2, &files2)?;
            self.residual(u, &map2_file, &q_join(&[&mg_dir, b"/residual.tsv"]))?;
            if !changed.is_empty() {
                rewritten += 1;
                hit = true;
            }
            if hit {
                migrated += 1;
            }
            if !dry && !changed.is_empty() {
                let mut batch = Vec::new();
                for (src, _kind, _lane, out, part, _nl) in &keys {
                    if !changed.iter().any(|c| c == part) {
                        continue;
                    }
                    let file = out.clone();
                    let _ = src;
                    let value = std::fs::read(path_of(&file)).map_err(|_| self.refuse(2, b"ERR_STORAGE_WRITE", &q_join(&[b"cannot read the rewritten value of ", part])))?;
                    let key = self.key_for_part(u, part);
                    batch.extend_from_slice(b"action=put\n");
                    batch.extend_from_slice(&q_join(&[b"key=", &escape(&key), b"\n"]));
                    batch.extend_from_slice(&q_join(&[b"value_b64=", &b64(&value), b"\n"]));
                }
                if let Err(f) = self.store.batch(&batch) {
                    return Err(self.store_fail(f, b"store.batch", b"the storage layer batch failed (ERR_STORAGE_WRITE)"));
                }
            }
            self.work.unlock_all();
        }
        Ok(q_join(&[b"{\"promote\":", if promote { b"true" } else { b"false" }, b",\"moved\":", moved.to_string().as_bytes(), b",\"rewritten\":", rewritten.to_string().as_bytes(), b",\"migrated\":", migrated.to_string().as_bytes(), b"}"]))
    }

    /// build_map: the unit's artifacts written to the run's input files, the migrate map, and
    /// the writeback keys.
    fn build_map(&mut self, u: &[u8]) -> Result<(Vec<u8>, Vec<Vec<u8>>, Vec<(Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, u8)>), Fail> {
        self.fetch_unit(u, &[], true, false, None, 1)?;
        let dir = self.work.scratch()?;
        let mg = q_join(&[&dir, b"/mg"]);
        let _ = std::fs::remove_dir_all(path_of(&mg));
        ctx_storage::sys::mkdir_p(&mg);
        let order: Vec<Vec<u8>> = vec![b"state".to_vec(), b"backlog".to_vec(), b"knowledge".to_vec(), b"journal".to_vec()];
        let mut parts: Vec<Vec<u8>> = Vec::new();
        for p in &order {
            if self.arts.contains_key(&crate::ops::key(u, p)) {
                parts.push(p.clone());
            }
        }
        let mut lane_parts: Vec<Vec<u8>> = self
            .arts
            .keys()
            .filter_map(|k| {
                let bar = k.iter().position(|&c| c == b'|')?;
                (k[..bar] == *u).then(|| k[bar + 1..].to_vec())
            })
            .filter(|p| p.starts_with(b"lane/"))
            .collect();
        lane_parts.sort();
        parts.extend(lane_parts);
        let map_file = q_join(&[&dir, b"/mg.map"]);
        let mut map = Vec::new();
        let mut files = Vec::new();
        let mut keys = Vec::new();
        for (n, part) in parts.iter().enumerate() {
            let bytes = self.art(u, part).bytes();
            let input = q_join(&[&mg, b"/in.", (n + 1).to_string().as_bytes()]);
            std::fs::write(path_of(&input), &bytes).map_err(|_| self.refuse(2, b"ERR_STORAGE_WRITE", b"cannot write the data script's scratch"))?;
            files.push(input.clone());
            let (kind, lane) = match part.as_slice() {
                b"state" => (b"state".to_vec(), Vec::new()),
                b"backlog" => (b"backlog".to_vec(), Vec::new()),
                b"journal" => (b"journal".to_vec(), Vec::new()),
                b"knowledge" => (b"knowledge".to_vec(), Vec::new()),
                p => {
                    let rest = &p[5..];
                    let Some(sl) = rest.iter().position(|&c| c == b'/') else { continue };
                    let (l, a) = (&rest[..sl], &rest[sl + 1..]);
                    let kind = match a {
                        b"recipe" => b"recipe".to_vec(),
                        b"report" => b"report".to_vec(),
                        _ => b"ljournal".to_vec(),
                    };
                    (kind, l.to_vec())
                }
            };
            let out = q_join(&[&mg, b"/", (n + 1).to_string().as_bytes()]);
            let nl = if bytes.is_empty() || bytes.ends_with(b"\n") { 1u8 } else { 0u8 };
            map.extend_from_slice(&q_join(&[&input, b"\t", &kind, b"\t", &lane, b"\t", &out, b"\t", part, b"\t", if nl == 1 { b"1" } else { b"0" }, b"\n"]));
            keys.push((input, kind, lane, out, part.clone(), nl));
        }
        std::fs::write(path_of(&map_file), &map).map_err(|_| self.refuse(2, b"ERR_STORAGE_WRITE", b"cannot write the data script's scratch"))?;
        Ok((map_file, files, keys))
    }

    fn map_files(&self, map: &(Vec<u8>, Vec<Vec<u8>>, Vec<(Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, u8)>)) -> Vec<Vec<u8>> {
        map.1.clone()
    }

    fn key_for_part(&self, u: &[u8], part: &[u8]) -> Vec<u8> {
        match part.strip_prefix(b"lane/") {
            Some(rest) => q_join(&[u, b"/lanes/", rest]),
            None => q_join(&[u, b"/", part]),
        }
    }

    /// The residual scan, independent of migrate.awk's tokenizer, over what the unit is left
    /// holding: every token still holding an old pointer form at its start or after a
    /// character no slug holds.
    fn residual(&mut self, u: &[u8], map_file: &[u8], out: &[u8]) -> Result<(), Fail> {
        let map = std::fs::read(path_of(map_file)).unwrap_or_default();
        // the census files in the map's own order, the order the shell's tokenizer read them
        let mut parts: Vec<(Vec<u8>, Vec<u8>, Vec<u8>)> = Vec::new();
        for line in map.split(|&c| c == b'\n') {
            let f: Vec<&[u8]> = line.split(|&c| c == b'\t').collect();
            if f.len() < 5 || parts.iter().any(|(file, _, _)| file == f[0]) {
                continue;
            }
            parts.push((f[0].to_vec(), f[1].to_vec(), f[4].to_vec()));
        }
        let mut rows = Vec::new();
        let fwd = env_bytes("MG_FWD_OLD");
        for (file, kind, label) in &parts {
            let bytes = std::fs::read(path_of(file)).unwrap_or_default();
            let block = matches!(kind.as_slice(), b"backlog" | b"journal" | b"knowledge" | b"ljournal");
            for (i, line) in bytes.split(|&c| c == b'\n').enumerate() {
                let t = line.strip_suffix(b"\r").unwrap_or(line);
                if block && (t.starts_with(b"  NOTE:") || t.starts_with(b"  CLOSES:") || t.starts_with(b"  SUPERSEDES:")) {
                    continue;
                }
                if kind == b"state" && t.starts_with(b"ref_sessions") {
                    continue;
                }
                for tok in t.split(|&c| c == b' ' || c == b'\t') {
                    if tok.is_empty() {
                        continue;
                    }
                    let core = cut_token(tok);
                    if dangling(core, &fwd) {
                        rows.extend_from_slice(&q_join(&[u, b"\t", label, b"\t", (i + 1).to_string().as_bytes(), b"\t", core, b"\n"]));
                    }
                }
            }
        }
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path_of(out)).map_err(|_| self.refuse(2, b"ERR_STORAGE_WRITE", b"the residual scan failed"))?;
        std::io::Write::write_all(&mut f, &rows).map_err(|_| self.refuse(2, b"ERR_STORAGE_WRITE", b"the residual scan failed"))?;
        Ok(())
    }
}

fn cut_token(t: &[u8]) -> &[u8] {
    let lead = |c: u8| b"([{\"'`*\\".contains(&c);
    let trail = |c: u8| b")]}\"'`,;:.!?*\\".contains(&c);
    let mut s = t;
    while s.first().is_some_and(|&c| lead(c)) {
        s = &s[1..];
    }
    while s.last().is_some_and(|&c| trail(c)) {
        s = &s[..s.len() - 1];
    }
    s
}

fn at_boundary(t: &[u8], p: usize, bad: &[u8]) -> bool {
    p == 0 || !bad.contains(&t[p - 1])
}

/// `pat` at the start of `t` or after a character no slug holds, at any occurrence, more text
/// following it: the frozen scan's hit loop, which read every occurrence of a pattern in a token.
fn found(t: &[u8], pat: &[u8], slug: &[u8], more: bool) -> bool {
    let mut at = 0;
    while let Some(p) = find(&t[at..], pat).map(|x| at + x) {
        if at_boundary(t, p, slug) && (!more || p + pat.len() < t.len()) {
            return true;
        }
        at = p + 1;
    }
    false
}

fn dangling(t: &[u8], fwd: &[u8]) -> bool {
    if t.is_empty() {
        return false;
    }
    if find(t, b"IDEAS.md").is_some() {
        return true;
    }
    let slug = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_.-";
    for o in [&b"journal"[..], b"knowledge", b"backlog", b"lane", b"task", b"finding", b"entry"] {
        if found(t, &q_join(&[o, b".md#"]), slug, true) {
            return true;
        }
        if found(t, &q_join(&[o, b"#"]), slug, true) {
            return true;
        }
    }
    let mut at = 0;
    while let Some(p) = find(&t[at..], b"lanes/").map(|x| at + x) {
        if at_boundary(t, p, b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_./#-") {
            let rest = &t[p..];
            let parts: Vec<&[u8]> = rest.split(|&c| c == b'/').collect();
            if parts.len() >= 3 && is_artifact(parts[2]) {
                return true;
            }
        }
        at = p + 1;
    }
    // (sessions|units)/<unit>/lanes/<lane>/(recipe|journal|report), after a character no slug holds
    for pre in [&b"sessions/"[..], b"units/"] {
        let mut at = 0;
        while let Some(p) = find(&t[at..], pre).map(|x| at + x) {
            if at_boundary(t, p, b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_.-") {
                if lane_artifact(&t[p + pre.len()..]) {
                    return true;
                }
            }
            at = p + 1;
        }
    }
    // ../<unit>/lanes/ at the token's start
    if let Some(rest) = t.strip_prefix(b"../") {
        if let Some(p) = find(rest, b"/lanes/") {
            let unit = &rest[..p];
            if !unit.is_empty() && unit.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') {
                return true;
            }
        }
    }
    if !fwd.is_empty() {
        if let Some(p) = find(t, fwd) {
            if at_boundary(t, p, b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_.-") && p + fwd.len() < t.len() {
                return true;
            }
        }
    }
    false
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}

/// `<unit>/lanes/<lane>/(recipe|journal|report)` at the start of `rest`.
fn lane_artifact(rest: &[u8]) -> bool {
    let mut it = rest.split(|&c| c == b'/');
    let unit = it.next().unwrap_or(b"");
    if unit.is_empty() || !unit.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') {
        return false;
    }
    if it.next() != Some(&b"lanes"[..]) {
        return false;
    }
    let Some(lane) = it.next() else { return false };
    if lane.is_empty() {
        return false;
    }
    matches!(it.next(), Some(a) if is_artifact(a))
}

/// The shell's `(recipe|journal|report)` reads a prefix, so `report.md` and `recipe.md#x` are
/// artifacts too.
fn is_artifact(a: &[u8]) -> bool {
    a.starts_with(b"recipe") || a.starts_with(b"journal") || a.starts_with(b"report")
}
