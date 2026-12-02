//! The sweep: the storage leftovers outside the record's documents, segment by segment under its lock.

use crate::engine::{find_bytes, first_line_msg, ident_valid, Engine};
use crate::store::Fail;
use crate::text::q_join;
use ctx_storage::sys::path_of;

impl Engine {
    pub fn f_sweep(&mut self) -> Result<Vec<u8>, Fail> {
        let mut argv = vec![self.unit.clone()];
        argv.extend(self.args.clone());
        let mut dry = false;
        let mut del = false;
        let mut i = 0;
        while i < argv.len() {
            match argv[i].as_slice() {
                b"--dry-run" if dry => {
                    return Err(self.refuse(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        b"--dry-run is given twice",
                    ))
                }
                b"--dry-run" => {
                    dry = true;
                    i += 1;
                }
                b"--delete" if del => {
                    return Err(self.refuse(1, b"ERR_INVALID_ARGUMENT", b"--delete is given twice"))
                }
                b"--delete" => {
                    del = true;
                    i += 1;
                }
                _ => break,
            }
        }
        let rest: Vec<Vec<u8>> = argv[i..].to_vec();
        if rest.is_empty() {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                b"unit.sweep takes the units or --all",
            ));
        }
        // the declaration guard: the installed unit data declares the state unsearched
        let decl = self.store.data_reader(&self.store.ns.clone(), b"--with-unsearched").map_err(|_| Fail {
        rc: 2,
        stderr: q_join(&[
            self.label(),
            b": error: the installed unit declaration cannot be read, so the sweep cannot rule out taking the states; it swept nothing (ERR_STORAGE_READ)\n",
        ]),
    })?;
        if !decl.split(|&c| c == b'\n').any(|l| {
            l.starts_with(b"@unsearched\t") && {
                let u = &l[12..];
                u.ends_with(b">/state")
                    && u.starts_with(b"<")
                    && u[1..u.len() - 7]
                        .iter()
                        .all(|&c| c.is_ascii_alphanumeric() || c == b'_')
            }
        }) {
            return Err(self.refuse(
                1,
                b"ERR_INVALID_ARGUMENT",
                b"the installed unit declaration does not declare the state unsearched, so the sweep would take every unit's state for a key outside the document rules; it swept nothing (install the whole unit module first)",
            ));
        }
        let sw_dir = match std::env::var_os("SW_DIR") {
            Some(v) => ctx_storage::sys::os_bytes(&v),
            None => self.work.scratch()?,
        };
        if !ctx_storage::sys::is_dir(&sw_dir) || !ctx_storage::sys::writable(&sw_dir) {
            return Err(self.refuse(2, b"ERR_STORAGE_WRITE", b"cannot write the sweep folder"));
        }
        let run_file = q_join(&[&sw_dir, b"/run"]);
        let stop_file = q_join(&[&sw_dir, b"/stop"]);
        let _ = std::fs::remove_file(ctx_storage::sys::path_of(&run_file));
        let _ = std::fs::remove_file(ctx_storage::sys::path_of(&stop_file));
        let mut calls = 0usize;
        let mut segments: Vec<(Vec<u8>, Vec<u8>)> = Vec::new(); // kind, name
        let all = rest.first().map(|a| a.as_slice()) == Some(b"--all");
        if all {
            let keys = self.store.list(b"").map_err(|f| {
                self.store_fail(
                    f,
                    b"store.list",
                    b"the storage layer list failed (ERR_STORAGE_READ)",
                )
            })?;
            let mut seen: Vec<Vec<u8>> = Vec::new();
            for k in keys {
                let Some(sl) = k.iter().position(|&c| c == b'/') else {
                    continue;
                };
                let seg = k[..sl].to_vec();
                if !seen.iter().any(|x| x == &seg) {
                    seen.push(seg);
                }
            }
            let mut units: Vec<Vec<u8>> = Vec::new();
            for k in self.store.list(b"").map_err(|f| {
                self.store_fail(
                    f,
                    b"store.list",
                    b"the storage layer list failed (ERR_STORAGE_READ)",
                )
            })? {
                if let Some(u) = k.strip_suffix(b"/state") {
                    if !u.contains(&b'/') {
                        units.push(u.to_vec());
                    }
                }
            }
            for seg in seen {
                let kind = if units.iter().any(|u| u == &seg) {
                    b"unit".to_vec()
                } else {
                    b"prefix".to_vec()
                };
                segments.push((kind, seg));
            }
        } else {
            for u in &rest {
                if !ident_valid(u) {
                    return Err(self.refuse(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        &q_join(&[b"malformed unit '", u, b"'"]),
                    ));
                }
                if !self.held(u)? {
                    return Err(self.refuse(
                        1,
                        b"ERR_ENTITY_NOT_FOUND",
                        &q_join(&[b"unit '", u, b"' not found"]),
                    ));
                }
                segments.push((b"unit".to_vec(), u.clone()));
            }
        }
        let stamp = if dry || del {
            String::new()
        } else {
            format!(
                "{}-{}",
                String::from_utf8_lossy(&ctx_storage::sys::local_time("%Y%m%d-%H%M%S")).to_string(),
                std::process::id()
            )
        };
        let _ = std::fs::write(ctx_storage::sys::path_of(&run_file), format!("{stamp}\n"));
        let _ = std::fs::write(
            ctx_storage::sys::path_of(&q_join(&[&sw_dir, b"/sweep.tsv"])),
            b"",
        );
        let mut fallback_asked = false;
        let mut fallback_walked = false;
        let mut tsv = Vec::new();
        for (kind, seg) in &segments {
            calls += 1;
            let what = if kind == b"unit" {
                q_join(&[b"unit '", seg, b"'"])
            } else {
                q_join(&[b"key segment '", seg, b"' outside the units"])
            };
            if !dry {
                self.lock_unit(seg)?;
            }
            let mut guard_file: Option<Vec<u8>> = None;
            if dry {
                let mut dargs: Vec<Vec<u8>> = vec![b"--dry-run".to_vec()];
                if del {
                    dargs.push(b"--delete".to_vec());
                }
                dargs.push(q_join(&[b"--prefix=", seg, b"/"]));
                let drefs: Vec<&[u8]> = dargs.iter().map(|a| a.as_slice()).collect();
                let ans = self.sweep_call(&sw_dir, calls, &what, &drefs)?;
                if let Some(n) = self.sweep_shadowed(&ans, &what, seg)? {
                    if n > 0 {
                        let w = if n == 1 {
                            "1 key".to_string()
                        } else {
                            format!("{n} keys")
                        };
                        return Err(self.refuse(
                            1,
                            b"ERR_ENTITY_EXISTS",
                            &q_join(&[&what, b": key prefix '", seg, b"/' is held in both roots of namespace '", &self.store.ns.clone(), b"', so the sweep would take the deprecated root's copy of ", w.as_bytes(), b" the root holds too; it swept nothing of it (ctx unit migrate refuses it too)"]),
                        ));
                    }
                }
                guard_file = Some(ans);
            } else if !fallback_asked || fallback_walked {
                fallback_asked = true;
                let ans = self.sweep_call(
                    &sw_dir,
                    calls + 100000,
                    &what,
                    &[b"--dry-run".as_slice(), &q_join(&[b"--prefix=", seg, b"/"])],
                )?;
                if let Some(n) = self.sweep_shadowed(&ans, &what, seg)? {
                    if n > 0 {
                        let w = if n == 1 {
                            "1 key".to_string()
                        } else {
                            format!("{n} keys")
                        };
                        return Err(self.refuse(
                            1,
                            b"ERR_ENTITY_EXISTS",
                            &q_join(&[&what, b": key prefix '", seg, b"/' is held in both roots of namespace '", &self.store.ns.clone(), b"', so the sweep would take the deprecated root's copy of ", w.as_bytes(), b" the root holds too; it swept nothing of it (ctx unit migrate refuses it too)"]),
                        ));
                    }
                    fallback_walked = true;
                } else {
                    fallback_walked = false;
                }
            }
            if !dry {
                let mut args: Vec<Vec<u8>> = Vec::new();
                if del {
                    args.push(b"--delete".to_vec());
                }
                if !stamp.is_empty() {
                    args.push(q_join(&[b"--stamp=", stamp.as_bytes()]));
                }
                args.push(q_join(&[b"--prefix=", seg, b"/"]));
                let refs: Vec<&[u8]> = args.iter().map(|a| a.as_slice()).collect();
                let ans = self.sweep_call(&sw_dir, calls, &what, &refs)?;
                let _ = ans;
                self.work.unlock_all();
            } else {
                let _ = guard_file;
            }
            let line = q_join(&[
                kind,
                b"\t",
                seg,
                b"\t",
                format!("{calls}.json").as_bytes(),
                b"\n",
            ]);
            tsv.extend_from_slice(&line);
            let _ = std::fs::OpenOptions::new()
                .append(true)
                .open(path_of(&q_join(&[&sw_dir, b"/sweep.tsv"])))
                .and_then(|mut f| std::io::Write::write_all(&mut f, &line));
        }
        if all {
            calls += 1;
            let mut targs: Vec<Vec<u8>> = Vec::new();
            if dry {
                targs.push(b"--dry-run".to_vec());
                if del {
                    targs.push(b"--delete".to_vec());
                }
            } else {
                if del {
                    targs.push(b"--delete".to_vec());
                }
                if !stamp.is_empty() {
                    targs.push(q_join(&[b"--stamp=", stamp.as_bytes()]));
                }
            }
            targs.push(b"--loose".to_vec());
            let refs: Vec<&[u8]> = targs.iter().map(|a| a.as_slice()).collect();
            self.sweep_call(&sw_dir, calls, b"the top of the roots", &refs)?;
            let line = q_join(&[b"top\t-\t", format!("{calls}.json").as_bytes(), b"\n"]);
            tsv.extend_from_slice(&line);
            let _ = std::fs::OpenOptions::new()
                .append(true)
                .open(path_of(&q_join(&[&sw_dir, b"/sweep.tsv"])))
                .and_then(|mut f| std::io::Write::write_all(&mut f, &line));
        }
        let _ = std::fs::write(
            ctx_storage::sys::path_of(&q_join(&[&sw_dir, b"/sweep.tsv"])),
            &tsv,
        );
        let mode = if del { "delete" } else { "move" };
        Ok(q_join(&[
            b"{\"mode\":\"",
            mode.as_bytes(),
            b"\",\"dry_run\":",
            if dry { b"true" } else { b"false" },
            b",\"calls\":",
            calls.to_string().as_bytes(),
            b"}",
        ]))
    }

    /// One storage layer sweep call, its answer kept as <dir>/<n>.json; a refusal writes the
    /// stop file with the items it swept before and becomes the function's one line.
    fn sweep_call(
        &mut self,
        dir: &[u8],
        n: usize,
        what: &[u8],
        args: &[&[u8]],
    ) -> Result<Vec<u8>, Fail> {
        match self.store.sweep(args) {
            Ok(ans) => {
                let f = q_join(&[dir, b"/", n.to_string().as_bytes(), b".json"]);
                let _ = std::fs::write(ctx_storage::sys::path_of(&f), &ans);
                Ok(ans)
            }
            Err(f) => {
                let msg = first_line_msg(&f.stderr);
                let done = msg
                    .windows(b"items swept before it".len())
                    .position(|w| w == b"items swept before it")
                    .map(|p| {
                        let b = &msg[..p];
                        let digits: Vec<u8> = b
                            .iter()
                            .rev()
                            .skip_while(|c| **c == b' ')
                            .take_while(|c| c.is_ascii_digit())
                            .copied()
                            .collect();
                        let s: String = digits.iter().rev().map(|&c| c as char).collect();
                        if s.is_empty() {
                            "0".to_string()
                        } else {
                            s
                        }
                    })
                    .unwrap_or_else(|| "0".to_string());
                let _ = std::fs::write(
                    ctx_storage::sys::path_of(&q_join(&[dir, b"/stop"])),
                    format!("{done}\n"),
                );
                Err(Fail {
                    rc: f.rc,
                    stderr: q_join(&[self.label(), b": error: ", what, b": ", &msg, b"\n"]),
                })
            }
        }
    }

    /// The both-roots guard of one segment from its dry run answer: Some(count) when the
    /// fallback was walked, None when it was not.
    fn sweep_shadowed(&self, ans: &[u8], _what: &[u8], _seg: &[u8]) -> Result<Option<usize>, Fail> {
        const START: &[u8] = b"\"fallback\":{\"state\":\"";
        let Some(p) = find_bytes(ans, START) else {
            return Ok(None);
        };
        let s = &ans[p + START.len()..];
        let Some(q) = s.iter().position(|&c| c == b'"') else {
            return Ok(None);
        };
        if &s[..q] != b"walked" {
            return Ok(None);
        }
        const KEY: &[u8] = b"\"shadowed_keys\":{\"count\":";
        let rest = &s[q..];
        let Some(k) = find_bytes(rest, KEY) else {
            return Ok(Some(0));
        };
        let n = &rest[k + KEY.len()..];
        let len = n.iter().take_while(|c| c.is_ascii_digit()).count();
        Ok(Some(
            String::from_utf8_lossy(&n[..len]).parse().unwrap_or(0),
        ))
    }
}
