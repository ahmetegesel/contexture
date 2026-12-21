//! The ideas module's seven verbs over the doorway: list, get, add, pick, drop, set, search.
//! Each refusal is one stderr line under the verb's name, its code last; a write refusal writes
//! nothing. The module keeps the pairing rules (picked_by with PICKED, reason with DROPPED), the
//! OPEN-only moves, the ref checks, and no delete.

use crate::data::{self, Door, Reframed};
use crate::record::{self, Decl, Record};
use crate::refs;
use crate::text::{
    blank, date_ok, env_bytes, esc, jesc, one_line, os_bytes, q, status_ok, word_ok,
};
use std::ffi::OsString;

pub struct Fail {
    pub rc: i32,
    pub code: Vec<u8>,
    pub msg: Vec<u8>,
}

fn f(rc: i32, code: &[u8], msg: Vec<u8>) -> Fail {
    Fail {
        rc,
        code: code.to_vec(),
        msg,
    }
}

fn from_reframed(r: Reframed) -> Fail {
    let msg = if r.msg.is_empty() {
        format!("the ideas doorway answered no error line (rc {})", r.rc).into_bytes()
    } else {
        r.msg
    };
    Fail {
        rc: r.rc,
        code: r.code.unwrap_or_else(|| b"ERR_INVALID_ARGUMENT".to_vec()),
        msg,
    }
}

pub struct Ctx {
    pub me: Vec<u8>,
    pub verb: Vec<u8>,
    pub root: Vec<u8>,
    pub door: Door,
    pub stdin_used: Option<Vec<u8>>,
}

impl Ctx {
    fn label(&self) -> Vec<u8> {
        q(&[&self.me, b" ", &self.verb])
    }

    fn refuse(&self, fail: Fail) -> i32 {
        let line = q(&[
            &self.label(),
            b": error: ",
            &fail.msg,
            b" (",
            &fail.code,
            b")\n",
        ]);
        use std::io::Write;
        let _ = std::io::stderr().write_all(&line);
        fail.rc
    }

    fn usage(&self, tail: &[u8]) -> Fail {
        f(
            1,
            b"ERR_INVALID_ARGUMENT",
            q(&[b"usage: ctx ", &self.me, b" ", tail]),
        )
    }

    fn data(&self, args: &[&[u8]], input: &[u8]) -> Result<Vec<u8>, Fail> {
        match self.door.call(args, input) {
            Ok(raw) if raw.rc == 0 => Ok(raw.out),
            Ok(raw) => Err(from_reframed(data::reframe(&raw))),
            Err(e) => Err(f(
                2,
                b"ERR_STORAGE_READ",
                q(&[b"cannot run ctx _data: ", e.to_string().as_bytes()]),
            )),
        }
    }

    fn fields(&self) -> Result<Vec<Decl>, Fail> {
        match self.door.call(&[b"fields"], b"") {
            Ok(raw) if raw.rc == 0 => {
                let Some(v) = crate::json::parse(&raw.out) else {
                    return Err(f(
                        2,
                        b"ERR_STORAGE_READ",
                        b"the storage layer answered malformed fields".to_vec(),
                    ));
                };
                let Some(arr) = v.get(b"fields").and_then(crate::json::Value::as_arr) else {
                    return Err(f(
                        2,
                        b"ERR_STORAGE_READ",
                        b"the storage layer answered malformed fields".to_vec(),
                    ));
                };
                let mut lines = Vec::new();
                for x in arr {
                    let Some(s) = x.as_str() else {
                        return Err(f(
                            2,
                            b"ERR_STORAGE_READ",
                            b"the storage layer answered malformed fields".to_vec(),
                        ));
                    };
                    lines.push(s.to_vec());
                }
                Ok(record::decl(&lines))
            }
            Ok(raw) => Err(from_reframed(data::reframe(&raw))),
            Err(e) => Err(f(
                2,
                b"ERR_STORAGE_READ",
                q(&[b"cannot run ctx _data: ", e.to_string().as_bytes()]),
            )),
        }
    }

    fn raw(&self, id: &[u8]) -> Result<data::Got, Fail> {
        match self.door.call(&[b"get", b"--raw", id], b"") {
            Ok(raw) if raw.rc == 0 => match data::split_raw(&raw.out) {
                Some(g) => Ok(g),
                None => Err(f(
                    2,
                    b"ERR_STORAGE_READ",
                    b"the storage layer answered no fingerprint".to_vec(),
                )),
            },
            Ok(raw) => {
                let first = raw.err.split(|&c| c == b'\n').next().unwrap_or_default();
                if first.windows(22).any(|w| w == b"(ERR_ENTITY_NOT_FOUND)") {
                    Err(f(
                        1,
                        b"ERR_ENTITY_NOT_FOUND",
                        q(&[b"idea '", &esc(id), b"' not found"]),
                    ))
                } else {
                    Err(from_reframed(data::reframe(&raw)))
                }
            }
            Err(e) => Err(f(
                2,
                b"ERR_STORAGE_READ",
                q(&[b"cannot run ctx _data: ", e.to_string().as_bytes()]),
            )),
        }
    }

    fn id_arg(&self, id: &[u8]) -> Result<(), Fail> {
        if word_ok(id) {
            Ok(())
        } else {
            Err(f(
                1,
                b"ERR_INVALID_ARGUMENT",
                q(&[
                    b"malformed id '",
                    &esc(id),
                    b"' (letters, digits, underscore, and dash, starting with a letter or digit)",
                ]),
            ))
        }
    }

    fn one_line(&self, flag: &[u8], v: &[u8], hint: &[u8]) -> Result<(), Fail> {
        if one_line(v) {
            Ok(())
        } else {
            Err(f(
                1,
                b"ERR_INVALID_ARGUMENT",
                q(&[flag, b" takes one line", hint]),
            ))
        }
    }

    fn nonblank(&self, field: &[u8], v: &[u8]) -> Result<(), Fail> {
        if blank(v) {
            Err(f(
                1,
                b"ERR_INVALID_ARGUMENT",
                q(&[b"field '", field, b"': an empty value"]),
            ))
        } else {
            Ok(())
        }
    }

    fn twice(&self, field: &[u8]) -> Fail {
        f(
            1,
            b"ERR_INVALID_ARGUMENT",
            q(&[b"field '", field, b"' is given twice"]),
        )
    }

    fn check_refs(&self, list: &[Vec<u8>]) -> Result<(), Fail> {
        let c = refs::Check {
            bin: &self.door.bin,
            root: &self.root,
        };
        refs::check(&c, list).map_err(|(rc, msg, code)| f(rc, code.as_bytes(), msg))
    }
}

fn module_name() -> Vec<u8> {
    let m = env_bytes("CTX_MODULE");
    if !m.is_empty() {
        return m;
    }
    let d = env_bytes("CTX_MODULE_DIR");
    if !d.is_empty() {
        if let Some(i) = d.iter().rposition(|&c| c == b'/') {
            return d[i + 1..].to_vec();
        }
        return d;
    }
    b"ideas".to_vec()
}

/// The mailbox: the verb's fixed argument the manifest names, then the caller's arguments.
pub fn run(argv: Vec<OsString>) -> i32 {
    let mut it = argv.into_iter();
    let _prog = it.next();
    let all: Vec<Vec<u8>> = it.map(|s| os_bytes(&s)).collect();
    let verb = all.first().cloned().unwrap_or_default();
    let rest = if all.is_empty() { &[][..] } else { &all[1..] };
    let me = module_name();
    let root = env_bytes("CTX_ROOT");
    let bin = {
        let b = env_bytes("CTX_BIN");
        if b.is_empty() {
            b"ctx".to_vec()
        } else {
            b
        }
    };
    let mut cx = Ctx {
        me,
        verb: verb.clone(),
        root: root.clone(),
        door: Door {
            bin,
            root: root.clone(),
        },
        stdin_used: None,
    };
    if root.is_empty() {
        return cx.refuse(f(
            2,
            b"ERR_INVALID_ARGUMENT",
            b"run this module through ctx (CTX_ROOT is not set)".to_vec(),
        ));
    }
    let r = match verb.as_slice() {
        b"get" => cx.get(rest),
        b"list" => cx.list(rest),
        b"add" => cx.add(rest),
        b"pick" => cx.move_one(rest, true),
        b"drop" => cx.move_one(rest, false),
        b"set" => cx.set(rest),
        b"search" => cx.search(rest),
        _ => Err(f(
            1,
            b"ERR_INVALID_ARGUMENT",
            q(&[b"unknown verb '", &esc(&verb), b"'"]),
        )),
    };
    match r {
        Ok(()) => 0,
        Err(e) => cx.refuse(e),
    }
}

fn print_record(cx: &Ctx, id: &[u8], rec: &Record, json: bool) {
    if json {
        let mut out = q(&[
            b"{\"container\":\"ideas\",\"id\":",
            &jesc(id),
            b",\"address\":",
            &jesc(&q(&[&cx.me, b"#", id])),
            b",\"record\":",
        ]);
        out.extend_from_slice(&rec.json(&[b"ref"]));
        out.extend_from_slice(b"}\n");
        data::out(&out);
    } else {
        data::out(&rec.emit());
    }
}

impl Ctx {
    fn get(&self, args: &[Vec<u8>]) -> Result<(), Fail> {
        let mut json = false;
        let mut id: Option<&[u8]> = None;
        for a in args {
            if a == b"--json" {
                json = true;
            } else if a.first() == Some(&b'-') {
                return Err(f(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    q(&[
                        b"unknown flag '",
                        &esc(a),
                        b"' (usage: ctx ",
                        &self.me,
                        b" get <id> [--json])",
                    ]),
                ));
            } else if id.is_some() {
                return Err(self.usage_for(
                    b"get",
                    b" takes one id (usage: ctx ",
                    b" get <id> [--json])",
                ));
            } else {
                id = Some(a);
            }
        }
        let Some(id) = id else {
            return Err(self.usage(b"get <id> [--json]"));
        };
        self.id_arg(id)?;
        let decl = self.fields()?;
        let got = self.raw(id)?;
        let rec = record::parse(&got.record).effective(&decl);
        print_record(self, id, &rec, json);
        Ok(())
    }

    fn usage_for(&self, verb: &[u8], mid: &[u8], tail: &[u8]) -> Fail {
        f(1, b"ERR_INVALID_ARGUMENT", q(&[verb, mid, &self.me, tail]))
    }

    fn list(&self, args: &[Vec<u8>]) -> Result<(), Fail> {
        let mut json = false;
        let mut want: Vec<u8> = b"OPEN".to_vec();
        for a in args {
            if a == b"--json" {
                json = true;
            } else if let Some(v) = a.strip_prefix(b"--status=") {
                if v.is_empty() {
                    return Err(f(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        b"field 'status': an empty filter value".to_vec(),
                    ));
                }
                if !status_ok(v) {
                    return Err(f(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        q(&[
                            b"field 'status': '",
                            &esc(v),
                            b"' is not one of OPEN|PICKED|DROPPED",
                        ]),
                    ));
                }
                want = v.to_vec();
            } else if a.first() == Some(&b'-') {
                return Err(f(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    q(&[
                        b"unknown flag '",
                        &esc(a),
                        b"' (usage: ctx ",
                        &self.me,
                        b" list [--status=OPEN|PICKED|DROPPED] [--json])",
                    ]),
                ));
            } else {
                return Err(self.usage_for(
                    b"list",
                    b" takes no operand (usage: ctx ",
                    b" list [--status=OPEN|PICKED|DROPPED] [--json])",
                ));
            }
        }
        let decl = self.fields()?;
        let scan = self.data(&[b"scan"], b"")?;
        let Some(rows) = data::scan(&scan) else {
            return Err(f(
                2,
                b"ERR_STORAGE_READ",
                b"the storage layer answered a malformed scan".to_vec(),
            ));
        };
        let mut out = if json {
            b"{\"container\":\"ideas\",\"records\":[".to_vec()
        } else {
            Vec::new()
        };
        let mut count = 0u64;
        let mut first = true;
        for (key, raw) in rows {
            let eff = record::parse(&raw).effective(&decl);
            if eff.value(b"status") != want {
                continue;
            }
            count += 1;
            if json {
                if !first {
                    out.push(b',');
                }
                first = false;
                out.extend_from_slice(b"{\"id\":");
                out.extend_from_slice(&jesc(&key));
                out.extend_from_slice(b",\"address\":");
                out.extend_from_slice(&jesc(&q(&[&self.me, b"#", &key])));
                out.extend_from_slice(b",\"record\":");
                out.extend_from_slice(&eff.json(&[b"ref"]));
                out.push(b'}');
            } else {
                out.extend_from_slice(&eff.text(&key));
            }
        }
        if json {
            out.extend_from_slice(b"],\"total\":");
            out.extend_from_slice(count.to_string().as_bytes());
            out.extend_from_slice(b"}\n");
        }
        data::out(&out);
        Ok(())
    }

    fn read_stdin_once(&mut self, field: &[u8]) -> Result<Vec<u8>, Fail> {
        if let Some(used) = &self.stdin_used {
            return Err(f(
                1,
                b"ERR_INVALID_ARGUMENT",
                q(&[b"one block per call: --stdin names '", used, b"' already"]),
            ));
        }
        self.stdin_used = Some(field.to_vec());
        match data::stdin_bytes() {
            Ok(b) => {
                // the shell's block_in: a block of only spaces, tabs, and newlines is empty,
                // so the doorway refuses it as the empty value it is
                if b.iter().all(|&c| c == b' ' || c == b'\t' || c == b'\n') {
                    Ok(Vec::new())
                } else {
                    Ok(b)
                }
            }
            Err(e) => Err(f(
                2,
                b"ERR_STORAGE_READ",
                q(&[b"cannot read stdin: ", e.to_string().as_bytes()]),
            )),
        }
    }

    fn add(&mut self, args: &[Vec<u8>]) -> Result<(), Fail> {
        let Some(first) = args.first() else {
            return Err(self.usage(
                b"add <id> --what=<line>|--stdin=what [--why=<line>|--stdin=why] [--ref=<full address>]... [--dumped=<YYYY-MM-DD>]",
            ));
        };
        if first.first() == Some(&b'-') {
            return Err(f(
                1,
                b"ERR_INVALID_ARGUMENT",
                q(&[
                    b"add takes the id first (usage: ctx ",
                    &self.me,
                    b" add <id> [flags])",
                ]),
            ));
        }
        let id = first.as_slice();
        let flags = &args[1..];
        let mut what: Option<Vec<u8>> = None;
        let mut why: Option<Vec<u8>> = None;
        let mut vals: Vec<Vec<u8>> = Vec::new();
        let mut refs: Vec<Vec<u8>> = Vec::new();
        let mut given: Vec<Vec<u8>> = Vec::new();
        for a in flags {
            if let Some(v) = a.strip_prefix(b"--what=") {
                self.given_flag(&mut given, b"what")?;
                self.one_line(b"--what", v, b" (a block comes on stdin: --stdin=what)")?;
                self.nonblank(b"what", v)?;
                what = Some(v.to_vec());
            } else if let Some(v) = a.strip_prefix(b"--why=") {
                self.given_flag(&mut given, b"why")?;
                self.one_line(b"--why", v, b" (a block comes on stdin: --stdin=why)")?;
                self.nonblank(b"why", v)?;
                why = Some(v.to_vec());
            } else if a == b"--stdin=what" {
                self.given_flag(&mut given, b"what")?;
                what = Some(self.read_stdin_once(b"what")?);
            } else if a == b"--stdin=why" {
                self.given_flag(&mut given, b"why")?;
                why = Some(self.read_stdin_once(b"why")?);
            } else if let Some(v) = a.strip_prefix(b"--stdin=") {
                return Err(f(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    q(&[
                        b"add reads one block of what or why on stdin, not '",
                        &esc(v),
                        b"'",
                    ]),
                ));
            } else if let Some(v) = a.strip_prefix(b"--dumped=") {
                self.given_flag(&mut given, b"dumped")?;
                if !date_ok(v) {
                    return Err(f(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        q(&[
                            b"field 'dumped': '",
                            &esc(v),
                            b"' is no calendar date YYYY-MM-DD (the month 01 to 12, the day within its month)",
                        ]),
                    ));
                }
                vals.push(q(&[b"--dumped=", v]));
            } else if let Some(v) = a.strip_prefix(b"--ref=") {
                if !refs::shape_ok(v) {
                    return Err(f(1, b"ERR_INVALID_ARGUMENT", refs::shape_fail(v)));
                }
                if !refs.iter().any(|r| r == v) {
                    refs.push(v.to_vec());
                }
                vals.push(q(&[b"--add-ref=", v]));
            } else {
                return Err(f(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    q(&[
                        b"unknown argument '",
                        &esc(a),
                        b"' (add takes --what, --why, --stdin=what or --stdin=why, --ref, and --dumped)",
                    ]),
                ));
            }
        }
        self.id_arg(id)?;
        self.check_refs(&refs)?;
        let mut call: Vec<Vec<u8>> = vec![b"record-put".to_vec(), id.to_vec()];
        call.extend(vals);
        let has_what = what.is_some();
        let input = what.unwrap_or_default();
        if has_what {
            call.push(b"--stdin=what".to_vec());
        }
        let argv: Vec<&[u8]> = call.iter().map(Vec::as_slice).collect();
        let answer = self.data(&argv, &input)?;
        if let Some(why) = why {
            let Some(fp) = data::answer_fp(&answer) else {
                return Err(f(
                    2,
                    b"ERR_STORAGE_READ",
                    b"the storage layer answered no fingerprint".to_vec(),
                ));
            };
            let opts = q(&[b"--if-match=", &fp]);
            let argv2: Vec<&[u8]> = vec![b"record-set", id, &opts, b"--stdin=why"];
            if let Err(e) = self.data(&argv2, &why) {
                let _ = self.door.call(&[b"delete", id, &opts], b"");
                return Err(e);
            }
        }
        data::out(&q(&[id, b"\n"]));
        Ok(())
    }

    fn given_flag(&self, given: &mut Vec<Vec<u8>>, field: &[u8]) -> Result<(), Fail> {
        if given.iter().any(|g| g == field) {
            return Err(self.twice(field));
        }
        given.push(field.to_vec());
        Ok(())
    }

    fn move_one(&self, args: &[Vec<u8>], pick: bool) -> Result<(), Fail> {
        let (field, flag, to, what): (&[u8], &[u8], &[u8], &[u8]) = if pick {
            (b"picked_by", b"--by", b"PICKED", b"<unit>")
        } else {
            (b"reason", b"--reason", b"DROPPED", b"<text>")
        };
        let mut id: Option<&[u8]> = None;
        let mut val: Option<&[u8]> = None;
        let needle = q(&[flag, b"="]);
        for a in args {
            if let Some(v) = a.strip_prefix(needle.as_slice()) {
                if val.is_some() {
                    return Err(self.twice(field));
                }
                val = Some(v);
            } else if a.first() == Some(&b'-') {
                return Err(f(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    q(&[
                        b"unknown flag '",
                        &esc(a),
                        b"' (usage: ctx ",
                        &self.me,
                        b" ",
                        &self.verb,
                        b" <id> ",
                        flag,
                        b"=",
                        what,
                        b")",
                    ]),
                ));
            } else if id.is_some() {
                return Err(f(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    q(&[
                        &self.verb,
                        b" takes one id (usage: ctx ",
                        &self.me,
                        b" ",
                        &self.verb,
                        b" <id> ",
                        flag,
                        b"=",
                        what,
                        b")",
                    ]),
                ));
            } else {
                id = Some(a);
            }
        }
        let Some(id) = id else {
            return Err(f(
                1,
                b"ERR_INVALID_ARGUMENT",
                q(&[
                    b"usage: ctx ",
                    &self.me,
                    b" ",
                    &self.verb,
                    b" <id> ",
                    flag,
                    b"=",
                    what,
                ]),
            ));
        };
        self.id_arg(id)?;
        let Some(val) = val else {
            return Err(f(
                1,
                b"ERR_INVALID_ARGUMENT",
                q(&[
                    &self.verb,
                    b" needs ",
                    flag,
                    b"=",
                    what,
                    b": field '",
                    field,
                    b"' pairs with status ",
                    to,
                ]),
            ));
        };
        // the shell's order: an exactly empty value is the empty refusal on both moves, while a
        // blanks-only pick is no unit slug (its word check runs before the drop's blank check)
        if val.is_empty() {
            return Err(f(
                1,
                b"ERR_INVALID_ARGUMENT",
                q(&[b"field '", field, b"': an empty value"]),
            ));
        }
        if pick {
            if !word_ok(val) {
                return Err(f(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    q(&[
                        b"field 'picked_by': '",
                        &esc(val),
                        b"' is no unit slug (letters, digits, underscore, and dash, starting with a letter or digit)",
                    ]),
                ));
            }
        } else if blank(val) {
            return Err(f(
                1,
                b"ERR_INVALID_ARGUMENT",
                q(&[b"field '", field, b"': an empty value"]),
            ));
        }
        self.move_to(id, to, field, val)
    }

    fn move_to(&self, id: &[u8], to: &[u8], field: &[u8], val: &[u8]) -> Result<(), Fail> {
        let decl = self.fields()?;
        let other: &[u8] = if field == b"picked_by" {
            b"reason"
        } else {
            b"picked_by"
        };
        let other_status: &[u8] = if field == b"picked_by" {
            b"DROPPED"
        } else {
            b"PICKED"
        };
        let mut last: Option<Fail> = None;
        for _ in 0..5 {
            let got = self.raw(id)?;
            let eff = record::parse(&got.record).effective(&decl);
            let st = eff.value(b"status");
            if st != b"OPEN" {
                return Err(f(
                    1,
                    b"ERR_INVALID_TRANSITION",
                    q(&[
                        b"idea '",
                        &esc(id),
                        b"' is ",
                        &esc(&st),
                        b"; ",
                        &self.verb,
                        b" moves only from OPEN",
                    ]),
                ));
            }
            if !eff.value(other).is_empty() {
                return Err(f(
                    1,
                    b"ERR_SCHEMA_VIOLATION",
                    q(&[
                        b"idea '",
                        &esc(id),
                        b"' holds field '",
                        other,
                        b"', which pairs only with status ",
                        other_status,
                        b", so ",
                        &self.verb,
                        b" would leave it beside ",
                        to,
                    ]),
                ));
            }
            let ifm = q(&[b"--if-match=", &got.fingerprint]);
            let status = q(&[b"--status=", to]);
            let pair = q(&[b"--", field, b"=", val]);
            let argv: Vec<&[u8]> = vec![b"record-set", id, &ifm, &status, &pair];
            match self.door.call(&argv, b"") {
                Ok(raw) if raw.rc == 0 => {
                    data::out(&q(&[id, b"\n"]));
                    return Ok(());
                }
                Ok(raw) => {
                    let conflict = raw.err.windows(14).any(|w| w == b"(ERR_CONFLICT)");
                    let e = from_reframed(data::reframe(&raw));
                    if conflict {
                        last = Some(e);
                        continue;
                    }
                    return Err(e);
                }
                Err(e) => {
                    return Err(f(
                        2,
                        b"ERR_STORAGE_READ",
                        q(&[b"cannot run ctx _data: ", e.to_string().as_bytes()]),
                    ))
                }
            }
        }
        Err(last.unwrap_or_else(|| {
            f(
                1,
                b"ERR_CONFLICT",
                b"the storage layer kept the idea changed through every retry".to_vec(),
            )
        }))
    }

    fn set(&mut self, args: &[Vec<u8>]) -> Result<(), Fail> {
        let Some(first) = args.first() else {
            return Err(self.usage(
                b"set <id> [--<field>=<line>]... [--stdin=<field>] [--unset=<field>]... [--add-ref=<full address>]... [--remove-ref=<address>]...",
            ));
        };
        if first.first() == Some(&b'-') {
            return Err(f(
                1,
                b"ERR_INVALID_ARGUMENT",
                q(&[
                    b"set takes the id first (usage: ctx ",
                    &self.me,
                    b" set <id> [flags])",
                ]),
            ));
        }
        let id = first.as_slice();
        let flags = &args[1..];
        let mut vals: Vec<Vec<u8>> = Vec::new();
        let mut refs: Vec<Vec<u8>> = Vec::new();
        let mut blocks: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        let mut given: Vec<Vec<u8>> = Vec::new();
        for a in flags {
            if let Some(v) = a.strip_prefix(b"--add-ref=") {
                if !refs::shape_ok(v) {
                    return Err(f(1, b"ERR_INVALID_ARGUMENT", refs::shape_fail(v)));
                }
                if !refs.iter().any(|r| r == v) {
                    refs.push(v.to_vec());
                }
                vals.push(q(&[b"--add-ref=", v]));
                continue;
            }
            if let Some(v) = a.strip_prefix(b"--remove-ref=") {
                self.one_line(b"--remove-ref", v, b"")?;
                if v.is_empty() {
                    return Err(f(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        b"field 'ref': an empty value (unset removes a field)".to_vec(),
                    ));
                }
                vals.push(q(&[b"--remove-ref=", v]));
                continue;
            }
            if a == b"--unset=ref" {
                vals.push(b"--unset=ref".to_vec());
                continue;
            }
            if let Some(v) = a.strip_prefix(b"--unset=") {
                let field = v;
                if !matches!(
                    field,
                    b"what" | b"why" | b"note" | b"status" | b"dumped" | b"picked_by" | b"reason"
                ) {
                    return Err(self.set_unknown(a));
                }
                self.given_flag(&mut given, field)?;
                vals.push(q(&[b"--unset=", field]));
                continue;
            }
            if let Some(v) = a.strip_prefix(b"--stdin=") {
                let field = v;
                if !matches!(field, b"what" | b"why" | b"note") {
                    return Err(f(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        q(&[
                            b"set reads one block of what, why, or note on stdin, not '",
                            &esc(field),
                            b"'",
                        ]),
                    ));
                }
                self.given_flag(&mut given, field)?;
                let body = self.read_stdin_once(field)?;
                blocks.push((field.to_vec(), body));
                continue;
            }
            if let Some(v) = a.strip_prefix(b"--what=") {
                self.given_flag(&mut given, b"what")?;
                self.one_line(b"--what", v, b" (a block comes on stdin: --stdin=what)")?;
                self.nonblank(b"what", v)?;
                blocks.push((b"what".to_vec(), v.to_vec()));
                continue;
            }
            if let Some(v) = a.strip_prefix(b"--why=") {
                self.given_flag(&mut given, b"why")?;
                self.one_line(b"--why", v, b" (a block comes on stdin: --stdin=why)")?;
                self.nonblank(b"why", v)?;
                blocks.push((b"why".to_vec(), v.to_vec()));
                continue;
            }
            if let Some(v) = a.strip_prefix(b"--note=") {
                self.given_flag(&mut given, b"note")?;
                self.one_line(b"--note", v, b" (a block comes on stdin: --stdin=note)")?;
                self.nonblank(b"note", v)?;
                blocks.push((b"note".to_vec(), v.to_vec()));
                continue;
            }
            let (field, v) = if let Some(v) = a.strip_prefix(b"--status=") {
                (b"status".as_slice(), v)
            } else if let Some(v) = a.strip_prefix(b"--dumped=") {
                (b"dumped".as_slice(), v)
            } else if let Some(v) = a.strip_prefix(b"--picked_by=") {
                (b"picked_by".as_slice(), v)
            } else if let Some(v) = a.strip_prefix(b"--reason=") {
                (b"reason".as_slice(), v)
            } else if a.first() == Some(&b'-') {
                return Err(self.set_unknown(a));
            } else {
                return Err(self.usage_for(
                    b"set",
                    b" takes one id (usage: ctx ",
                    b" set <id> [flags])",
                ));
            };
            self.given_flag(&mut given, field)?;
            self.one_line(&q(&[b"--", field]), v, b"")?;
            self.nonblank(field, v)?;
            if field == b"dumped" && !date_ok(v) {
                return Err(f(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    q(&[
                        b"field 'dumped': '",
                        &esc(v),
                        b"' is no calendar date YYYY-MM-DD (the month 01 to 12, the day within its month)",
                    ]),
                ));
            }
            vals.push(q(&[b"--", field, b"=", v]));
        }
        if vals.is_empty() && blocks.is_empty() {
            return Err(f(
                1,
                b"ERR_INVALID_ARGUMENT",
                b"set takes at least one field flag".to_vec(),
            ));
        }
        self.id_arg(id)?;
        self.check_refs(&refs)?;
        if blocks.len() <= 1 {
            let block = blocks.first();
            let mut last: Option<Fail> = None;
            for _ in 0..5 {
                let got = self.raw(id)?;
                let ifm = q(&[b"--if-match=", &got.fingerprint]);
                let mut call: Vec<Vec<u8>> = vec![b"record-set".to_vec(), id.to_vec(), ifm];
                call.extend(vals.iter().cloned());
                let input = if let Some((name, body)) = block {
                    call.push(q(&[b"--stdin=", name]));
                    body.clone()
                } else {
                    Vec::new()
                };
                let argv: Vec<&[u8]> = call.iter().map(Vec::as_slice).collect();
                match self.door.call(&argv, &input) {
                    Ok(raw) if raw.rc == 0 => {
                        data::out(&q(&[id, b"\n"]));
                        return Ok(());
                    }
                    Ok(raw) => {
                        let conflict = raw.err.windows(14).any(|w| w == b"(ERR_CONFLICT)");
                        let e = from_reframed(data::reframe(&raw));
                        if conflict {
                            last = Some(e);
                            continue;
                        }
                        return Err(e);
                    }
                    Err(e) => {
                        return Err(f(
                            2,
                            b"ERR_STORAGE_READ",
                            q(&[b"cannot run ctx _data: ", e.to_string().as_bytes()]),
                        ))
                    }
                }
            }
            return Err(last.unwrap_or_else(|| {
                f(
                    1,
                    b"ERR_CONFLICT",
                    b"the storage layer kept the idea changed through every retry".to_vec(),
                )
            }));
        }
        // more than one block: write them in order under the create's fingerprint, restoring
        // the record read before the run when a later block refuses
        let mut tries = 0;
        loop {
            tries += 1;
            let got = self.raw(id)?;
            let orig = got.record.clone();
            let mut cur = q(&[b"--if-match=", &got.fingerprint]);
            let mut failed: Option<Fail> = None;
            let mut restart = false;
            for (i, (name, body)) in blocks.iter().enumerate() {
                let mut call: Vec<Vec<u8>> = vec![b"record-set".to_vec(), id.to_vec(), cur.clone()];
                if i == 0 {
                    call.extend(vals.iter().cloned());
                }
                call.push(q(&[b"--stdin=", name]));
                let argv: Vec<&[u8]> = call.iter().map(Vec::as_slice).collect();
                match self.door.call(&argv, body) {
                    Ok(raw) if raw.rc == 0 => {
                        let Some(fp) = data::answer_fp(&raw.out) else {
                            return Err(f(
                                2,
                                b"ERR_STORAGE_READ",
                                b"the storage layer answered no fingerprint".to_vec(),
                            ));
                        };
                        cur = q(&[b"--if-match=", &fp]);
                    }
                    Ok(raw) => {
                        let conflict = raw.err.windows(14).any(|w| w == b"(ERR_CONFLICT)");
                        if i == 0 && conflict && tries < 5 {
                            restart = true;
                            break;
                        }
                        failed = Some(from_reframed(data::reframe(&raw)));
                        if !conflict {
                            let _ = self.door.call(&[b"put", id, &cur], &orig);
                        }
                        break;
                    }
                    Err(e) => {
                        return Err(f(
                            2,
                            b"ERR_STORAGE_READ",
                            q(&[b"cannot run ctx _data: ", e.to_string().as_bytes()]),
                        ))
                    }
                }
            }
            if restart {
                continue;
            }
            if let Some(e) = failed {
                return Err(e);
            }
            data::out(&q(&[id, b"\n"]));
            return Ok(());
        }
    }

    fn set_unknown(&self, a: &[u8]) -> Fail {
        f(
            1,
            b"ERR_INVALID_ARGUMENT",
            q(&[
                b"unknown flag '",
                &esc(a),
                b"' (set takes --<field>=<line>, --stdin=<field>, and --unset=<field> for the fields what, why, status, dumped, picked_by, reason, and note, then --unset=ref, --add-ref=<full address>, and --remove-ref=<address>)",
            ]),
        )
    }

    fn search(&self, args: &[Vec<u8>]) -> Result<(), Fail> {
        let mut query: Option<&[u8]> = None;
        let mut ty: Option<&[u8]> = None;
        let mut mode: &[u8] = b"exact";
        let mut limit: u64 = 20;
        let mut json = false;
        for a in args {
            if let Some(v) = a.strip_prefix(b"--type=") {
                // an empty --type= is no filter, as the shell read it; a non-empty one is checked
                ty = if v.is_empty() { None } else { Some(v) };
            } else if let Some(v) = a.strip_prefix(b"--mode=") {
                mode = v;
            } else if let Some(v) = a.strip_prefix(b"--limit=") {
                if v.is_empty() || !v.iter().all(u8::is_ascii_digit) || v.first() == Some(&b'0') {
                    return Err(f(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        q(&[
                            b"--limit takes a positive whole number, not '",
                            &esc(v),
                            b"'",
                        ]),
                    ));
                }
                limit = std::str::from_utf8(v)
                    .ok()
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(u64::MAX);
            } else if a == b"--json" {
                json = true;
            } else if a.first() == Some(&b'-') {
                return Err(f(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    q(&[
                        b"unknown flag '",
                        &esc(a),
                        b"' (usage: ctx ",
                        &self.me,
                        b" search \"<query>\" [--type=idea] [--mode=<m>] [--limit=<n>] [--json])",
                    ]),
                ));
            } else if query.is_some() {
                return Err(f(
                    1,
                    b"ERR_INVALID_ARGUMENT",
                    b"search takes one query".to_vec(),
                ));
            } else {
                query = Some(a);
            }
        }
        let Some(query) = query else {
            return Err(
                self.usage(b"search \"<query>\" [--type=idea] [--mode=<m>] [--limit=<n>] [--json]")
            );
        };
        if !one_line(query) {
            return Err(f(
                1,
                b"ERR_INVALID_ARGUMENT",
                b"a query holds no newline or carriage return".to_vec(),
            ));
        }
        let fanout = !env_bytes("CTX_SEARCH_FANOUT").is_empty();
        if mode != b"exact" && !fanout {
            return Err(f(
                1,
                b"ERR_INVALID_ARGUMENT",
                q(&[
                    b"mode '",
                    &esc(mode),
                    b"' cannot answer the ",
                    &self.me,
                    b" module (it answers: exact)",
                ]),
            ));
        }
        let mut hit = true;
        if let Some(t) = ty {
            if t != b"idea" {
                if !fanout {
                    return Err(f(
                        1,
                        b"ERR_INVALID_ARGUMENT",
                        q(&[
                            b"type '",
                            &esc(t),
                            b"' is no ",
                            &self.me,
                            b" type (the ",
                            &self.me,
                            b" module answers type idea)",
                        ]),
                    ));
                }
                hit = false;
            }
        }
        let found = if hit {
            let raw = self.data(&[b"search", query], b"")?;
            match data::search(&raw) {
                Some(v) => v,
                None => {
                    return Err(f(
                        2,
                        b"ERR_STORAGE_READ",
                        b"the storage layer answered a malformed search".to_vec(),
                    ))
                }
            }
        } else {
            data::Found {
                total: 0,
                rows: Vec::new(),
            }
        };
        let shown_max = usize::try_from(limit).unwrap_or(usize::MAX);
        let mut out = Vec::new();
        if json {
            out.extend_from_slice(b"{\"query\":");
            out.extend_from_slice(&jesc(query));
            out.extend_from_slice(b",\"mode\":\"exact\",\"total\":");
            out.extend_from_slice(found.total.to_string().as_bytes());
            out.extend_from_slice(b",\"rows\":[");
            let mut first = true;
            let mut shown = 0usize;
            for (key, snippet) in &found.rows {
                if key.contains(&b'/') || shown >= shown_max {
                    continue;
                }
                shown += 1;
                if !first {
                    out.push(b',');
                }
                first = false;
                let snip = strip_leading_spaces(snippet);
                out.extend_from_slice(b"{\"module\":");
                out.extend_from_slice(&jesc(&self.me));
                out.extend_from_slice(b",\"container\":\"ideas\",\"type\":\"idea\",\"id\":");
                out.extend_from_slice(&jesc(key));
                out.extend_from_slice(b",\"address\":");
                out.extend_from_slice(&jesc(&q(&[&self.me, b"#", key])));
                out.extend_from_slice(b",\"snippet\":");
                out.extend_from_slice(&jesc(&snip));
                out.extend_from_slice(b",\"read\":");
                out.extend_from_slice(&jesc(&q(&[b"ctx ", &self.me, b" get ", key])));
                out.push(b'}');
            }
            out.extend_from_slice(b"]}\n");
        } else {
            let mut shown = 0usize;
            let mut body = Vec::new();
            for (key, snippet) in &found.rows {
                if key.contains(&b'/') || shown >= shown_max {
                    continue;
                }
                shown += 1;
                let snip = strip_leading_spaces(snippet);
                body.extend_from_slice(b"  idea ");
                body.extend_from_slice(&self.me);
                body.push(b'#');
                body.extend_from_slice(key);
                body.extend_from_slice(b": ");
                body.extend_from_slice(&snip);
                body.push(b'\n');
            }
            out.extend_from_slice(b"search \"");
            out.extend_from_slice(query);
            out.extend_from_slice(b"\": ");
            out.extend_from_slice(found.total.to_string().as_bytes());
            out.extend_from_slice(if found.total == 1 {
                b" match, ".as_slice()
            } else {
                b" matches, ".as_slice()
            });
            out.extend_from_slice(shown.to_string().as_bytes());
            out.extend_from_slice(b" shown\n");
            out.extend_from_slice(&body);
            out.extend_from_slice(b"read one: ctx ");
            out.extend_from_slice(&self.me);
            out.extend_from_slice(b" get <id> (the address after ");
            out.extend_from_slice(&self.me);
            out.extend_from_slice(b"#)\n");
        }
        data::out(&out);
        Ok(())
    }
}

fn strip_leading_spaces(s: &[u8]) -> Vec<u8> {
    let mut i = 0;
    while i < s.len() && s[i] == b' ' {
        i += 1;
    }
    s[i..].to_vec()
}
