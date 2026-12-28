//! The resolver front door's answers that sit above the driver: the list and scan keys filtered
//! through the pure key rule and the namespace pattern, the exact search run over the driver's
//! raw scan values, and the health verdict computed from the driver's plain facts.

use ctx_core::store_rule::key::key_admits_for;
use ctx_core::store_rule::{
    check_registered_mode, check_search_limit, exact_search, health_verdict, key_admits,
    query_from_lines, search_answer, HealthDetail, HealthFacts, HealthState, SearchSchema,
};

use crate::front::Front;
use crate::posix::End;

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_decode(s: &[u8]) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(4) {
        return None;
    }
    let val = |c: u8| B64.iter().position(|&b| b == c).map(|i| i as u32);
    let mut o = Vec::with_capacity(s.len() / 4 * 3);
    let groups = s.len() / 4;
    for (g, c) in s.chunks(4).enumerate() {
        let last = g + 1 == groups;
        let pad = c.iter().rev().take_while(|&&b| b == b'=').count();
        if pad > 2 || (pad > 0 && !last) || pad == 3 {
            return None;
        }
        let mut n = 0u32;
        for &b in &c[..4 - pad] {
            n = (n << 6) | val(b)?;
        }
        n <<= 6 * pad as u32;
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        if (pad == 2 && (n & 0xffff) != 0) || (pad == 1 && (n & 0xff) != 0) {
            return None;
        }
        o.extend_from_slice(&bytes[..3 - pad]);
    }
    Some(o)
}

fn parse_quoted(s: &[u8], i: &mut usize) -> Option<Vec<u8>> {
    if s.get(*i) != Some(&b'"') {
        return None;
    }
    *i += 1;
    let mut o = Vec::new();
    while *i < s.len() {
        let c = s[*i];
        *i += 1;
        match c {
            b'"' => return Some(o),
            b'\\' => {
                let e = *s.get(*i)?;
                *i += 1;
                match e {
                    b'"' => o.push(b'"'),
                    b'\\' => o.push(b'\\'),
                    b'/' => o.push(b'/'),
                    b'b' => o.push(8),
                    b'f' => o.push(12),
                    b'n' => o.push(b'\n'),
                    b'r' => o.push(b'\r'),
                    b't' => o.push(b'\t'),
                    b'u' => {
                        if *i + 4 > s.len() {
                            return None;
                        }
                        let h = std::str::from_utf8(&s[*i..*i + 4]).ok()?;
                        let v = u32::from_str_radix(h, 16).ok()?;
                        *i += 4;
                        let ch = char::from_u32(v)?;
                        let mut buf = [0u8; 4];
                        o.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                    }
                    _ => return None,
                }
            }
            _ => o.push(c),
        }
    }
    None
}

fn expect(s: &[u8], i: &mut usize, lit: &[u8]) -> Option<()> {
    if s.get(*i..*i + lit.len()) == Some(lit) {
        *i += lit.len();
        Some(())
    } else {
        None
    }
}

fn parse_list(out: &[u8]) -> Option<Vec<Vec<u8>>> {
    let s = out.strip_suffix(b"\n").unwrap_or(out);
    let mut i = 0;
    expect(s, &mut i, b"{\"namespace\":")?;
    parse_quoted(s, &mut i)?;
    expect(s, &mut i, b",\"keys\":[")?;
    let mut keys = Vec::new();
    if s.get(i) == Some(&b']') {
        i += 1;
    } else {
        loop {
            keys.push(parse_quoted(s, &mut i)?);
            match s.get(i) {
                Some(b',') => i += 1,
                Some(b']') => {
                    i += 1;
                    break;
                }
                _ => return None,
            }
        }
    }
    expect(s, &mut i, b"}")?;
    (i == s.len()).then_some(keys)
}

fn parse_scan(out: &[u8]) -> Option<Vec<(Vec<u8>, Vec<u8>)>> {
    let s = out.strip_suffix(b"\n").unwrap_or(out);
    let mut i = 0;
    expect(s, &mut i, b"{\"namespace\":")?;
    parse_quoted(s, &mut i)?;
    expect(s, &mut i, b",\"items\":[")?;
    let mut items = Vec::new();
    if s.get(i) == Some(&b']') {
        i += 1;
    } else {
        loop {
            expect(s, &mut i, b"{\"key\":")?;
            let key = parse_quoted(s, &mut i)?;
            expect(s, &mut i, b",\"value_b64\":")?;
            let val = parse_quoted(s, &mut i)?;
            expect(s, &mut i, b"}")?;
            items.push((key, val));
            match s.get(i) {
                Some(b',') => i += 1,
                Some(b']') => {
                    i += 1;
                    break;
                }
                _ => return None,
            }
        }
    }
    expect(s, &mut i, b"}")?;
    (i == s.len()).then_some(items)
}

/// The plain health facts a driver reports, compact JSON booleans and strings.
struct Facts {
    driver: Vec<u8>,
    namespace: Vec<u8>,
    made: bool,
    readable: bool,
    writable: bool,
    present: bool,
    locked: bool,
}

fn parse_facts(out: &[u8]) -> Option<Facts> {
    let s = out.strip_suffix(b"\n").unwrap_or(out);
    let mut i = 0;
    expect(s, &mut i, b"{")?;
    let (mut driver, mut namespace) = (None, None);
    let mut b = [None; 5];
    let names: [&[u8]; 5] = [b"made", b"readable", b"writable", b"present", b"locked"];
    loop {
        let key = parse_quoted(s, &mut i)?;
        expect(s, &mut i, b":")?;
        if s.get(i) == Some(&b'"') {
            let v = parse_quoted(s, &mut i)?;
            if key == b"driver" {
                driver = Some(v);
            } else if key == b"namespace" {
                namespace = Some(v);
            } else {
                return None;
            }
        } else {
            let st = i;
            while i < s.len() && !matches!(s[i], b',' | b'}') {
                i += 1;
            }
            let tok = &s[st..i];
            let v = match tok {
                b"true" => true,
                b"false" => false,
                _ => return None,
            };
            let at = names.iter().position(|n| *n == key.as_slice())?;
            if b[at].replace(v).is_some() {
                return None;
            }
        }
        match s.get(i) {
            Some(b',') => i += 1,
            Some(b'}') => {
                i += 1;
                break;
            }
            _ => return None,
        }
    }
    if i != s.len() {
        return None;
    }
    Some(Facts {
        driver: driver?,
        namespace: namespace?,
        made: b[0]?,
        readable: b[1]?,
        writable: b[2]?,
        present: b[3]?,
        locked: b[4]?,
    })
}

/// The plain facts of every asked namespace from `storage.healths`'s one facts line each, in
/// asked order: one locked fact per namespace, or the namespace whose line is missing, malformed,
/// or answers another namespace first; extra answering lines refuse naming the first namespace.
pub(super) fn parse_healths(out: &[u8], names: &[Vec<u8>]) -> Result<Vec<bool>, Vec<u8>> {
    let mut lines = out.split(|&c| c == b'\n');
    let mut locked = Vec::with_capacity(names.len());
    for ns in names {
        let line = lines.next().unwrap_or_default();
        let Some(f) = parse_facts(line) else {
            return Err(ns.clone());
        };
        if f.namespace != *ns {
            return Err(ns.clone());
        }
        locked.push(f.locked);
    }
    if lines.any(|l| !l.is_empty()) {
        return Err(names.first().cloned().unwrap_or_default());
    }
    Ok(locked)
}

fn search_err(b: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(b.len());
    for line in b.split_inclusive(|&c| c == b'\n') {
        if let Some(rest) = line.strip_prefix(b"store.scan:") {
            o.extend_from_slice(b"store.search:");
            o.extend_from_slice(rest);
        } else {
            o.extend_from_slice(line);
        }
    }
    o
}

impl<'a> Front<'a> {
    /// The answer on stdout under the dispatched function's own refusal line when the output
    /// refuses it, as the driver itself printed before the front door answered.
    fn emit(&mut self, b: &[u8]) -> Result<(), End> {
        if self.out.write_all(b).is_err() {
            let line = crate::sys::q(&[
                &self.method,
                b": error: the answer cannot be written (ERR_STORAGE_WRITE)",
            ]);
            self.err_line(&line);
            return Err(End(2));
        }
        Ok(())
    }

    fn forward(&mut self, out: &[u8], err: &[u8], rc: i32) -> Result<(), End> {
        if !out.is_empty() {
            self.emit(out)?;
        }
        self.err_raw(err);
        if rc != 0 {
            Err(End(rc))
        } else {
            Ok(())
        }
    }

    /// store.list: the driver's raw key listing filtered through the pure key rule and pattern.
    /// The move engine's preflight asks move-list, which reaches the driver's raw listing itself.
    pub(super) fn door_list(&mut self, path: &[u8], a: &[Vec<u8>]) -> Result<(), End> {
        let method = self.method.clone();
        let args: Vec<&[u8]> = std::iter::once(method.as_slice())
            .chain(a.iter().map(Vec::as_slice))
            .collect();
        let (rc, out, err) = self.run_driver(path, &args, None);
        if rc != 0 {
            return self.forward(&out, &err, rc);
        }
        let Some(keys) = parse_list(&out) else {
            return self.forward(&out, &err, 0);
        };
        let facts = self.decl.facts();
        let reserved = self.admission == crate::front::Admission::RecordPath;
        let kept: Vec<Vec<u8>> = keys
            .into_iter()
            .filter(|k| key_admits_for(&facts, k, reserved).is_ok())
            .collect();
        let ns = a.first().map_or(&[][..], Vec::as_slice);
        let mut o = crate::sys::q(&[
            b"{\"namespace\":\"",
            &crate::text::driver_esc(ns),
            b"\",\"keys\":[",
        ]);
        for (i, k) in kept.iter().enumerate() {
            if i > 0 {
                o.push(b',');
            }
            o.push(b'"');
            o.extend_from_slice(&crate::text::driver_esc(k));
            o.push(b'"');
        }
        o.extend_from_slice(b"]}\n");
        self.emit(&o)?;
        self.err_raw(&err);
        Ok(())
    }

    /// store.scan: the driver's raw scan filtered through the pure key rule and pattern.
    pub(super) fn door_scan(&mut self, path: &[u8], a: &[Vec<u8>]) -> Result<(), End> {
        let method = self.method.clone();
        let args: Vec<&[u8]> = std::iter::once(method.as_slice())
            .chain(a.iter().map(Vec::as_slice))
            .collect();
        let (rc, out, err) = self.run_driver(path, &args, None);
        if rc != 0 {
            return self.forward(&out, &err, rc);
        }
        let Some(items) = parse_scan(&out) else {
            return self.forward(&out, &err, 0);
        };
        let facts = self.decl.facts();
        let ns = a.first().map_or(&[][..], Vec::as_slice);
        let mut o = crate::sys::q(&[
            b"{\"namespace\":\"",
            &crate::text::driver_esc(ns),
            b"\",\"items\":[",
        ]);
        let mut first = true;
        for (key, val) in items {
            if key_admits(&facts, &key).is_err() {
                continue;
            }
            if !first {
                o.push(b',');
            }
            first = false;
            o.extend_from_slice(&crate::sys::q(&[
                b"{\"key\":\"",
                &crate::text::driver_esc(&key),
                b"\",\"value_b64\":\"",
                &val,
                b"\"}",
            ]));
        }
        o.extend_from_slice(b"]}\n");
        self.emit(&o)?;
        self.err_raw(&err);
        Ok(())
    }

    /// storage.health: the driver's plain facts turned into today's verdict, detail, and JSON
    /// answer through the pure health table.
    pub(super) fn door_health(&mut self, path: &[u8], a: &[Vec<u8>]) -> Result<(), End> {
        let method = self.method.clone();
        let args: Vec<&[u8]> = std::iter::once(method.as_slice())
            .chain(a.iter().map(Vec::as_slice))
            .collect();
        let (rc, out, err) = self.run_driver(path, &args, None);
        if rc != 0 {
            return self.forward(&out, &err, rc);
        }
        let Some(f) = parse_facts(&out) else {
            return self.forward(&out, &err, 0);
        };
        let facts = HealthFacts {
            made: f.made,
            readable: f.readable,
            writable: f.writable,
            present: f.present,
            locked: f.locked,
        };
        let verdict = health_verdict(&facts);
        let health: &[u8] = match verdict.health {
            HealthState::Ok => b"ok",
            HealthState::Degraded => b"degraded",
            HealthState::ErrorNotReadable | HealthState::ErrorNotWritable => b"error",
            HealthState::Locked => b"locked",
        };
        let store: &[u8] = if verdict.store_present {
            b"present"
        } else {
            b"absent"
        };
        let ns = a.first().map_or(&[][..], Vec::as_slice);
        let detail: Vec<u8> = match verdict.detail {
            HealthDetail::NotMade => {
                b"the storage layer is not made yet for the namespace (the first write makes it)"
                    .to_vec()
            }
            HealthDetail::NotReadable => {
                b"the storage layer is not readable for the namespace".to_vec()
            }
            HealthDetail::NotWritable => {
                b"the storage layer is not writable for the namespace".to_vec()
            }
            HealthDetail::Locked => crate::sys::q(&[
                b"the storage layer's namespace '",
                ns,
                b"' is locked by a writer",
            ]),
            HealthDetail::WritableUnlocked => {
                b"the storage layer is writable and unlocked for the namespace".to_vec()
            }
            HealthDetail::WritableHoldsNoKey => {
                b"the storage layer is writable and holds no key of the namespace yet".to_vec()
            }
        };
        let o = crate::sys::q(&[
            b"{\"driver\":\"",
            &crate::text::driver_esc(&f.driver),
            b"\",\"health\":\"",
            health,
            b"\",\"detail\":\"",
            &detail,
            b"\",\"store\":\"",
            store,
            b"\"}\n",
        ]);
        self.emit(&o)?;
        self.err_raw(&err);
        Ok(())
    }

    /// store.search: arguments, mode, limit, and declaration are already validated at the gate;
    /// the registered mode is checked against the driver's card before any stdin is read, the
    /// query wire is read here for the exact mode, and the exact mode runs the pure engine over
    /// the driver's raw scan values; a registered faster mode forwards the raw stdin to the
    /// driver's own store.search and answers its bytes and exit code.
    pub(super) fn door_search(&mut self, path: &[u8], a: &[Vec<u8>]) -> Result<(), End> {
        let (ns, mode) = (&a[0], &a[1]);
        let limit = match check_search_limit(a.get(2).map(Vec::as_slice)) {
            Ok(l) => l,
            Err(r) => return Err(self.search_fail(r, &[])),
        };
        let exact = mode.as_slice() == b"exact";
        if !exact {
            let target = self.target.clone();
            let card = self.verify_capabilities(path, &target)?;
            let pairs = crate::resolver::card::desc_modes(&card).unwrap_or_default();
            let mut names: Vec<Vec<u8>> = Vec::new();
            for line in pairs.split(|&c| c == b'\n') {
                if line.is_empty() {
                    continue;
                }
                names.push(
                    line.split(|&c| c == b'\t')
                        .next()
                        .unwrap_or_default()
                        .to_vec(),
                );
            }
            let refs: Vec<&[u8]> = names.iter().map(Vec::as_slice).collect();
            if let Err(r) = check_registered_mode(mode, &refs) {
                return Err(self.search_fail(r, &refs));
            }
            let mut raw = Vec::new();
            let _ = self.reader.read_to_end(&mut raw);
            let method = self.method.clone();
            let mut args: Vec<&[u8]> = Vec::with_capacity(a.len() + 1);
            args.push(method.as_slice());
            args.extend(a.iter().map(Vec::as_slice));
            let (rc, out, err) = self.run_driver(path, &args, Some(&raw));
            return self.forward(&out, &err, rc);
        }
        let mut raw = Vec::new();
        let _ = self.reader.read_to_end(&mut raw);
        let mut all = raw.clone();
        all.retain(|&c| c != 0);
        let mut lines: Vec<Vec<u8>> = all.split(|&c| c == b'\n').map(|l| l.to_vec()).collect();
        if lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        let query = match query_from_lines(&lines) {
            Ok(q) => q,
            Err(r) => return Err(self.search_fail(r, &[b"exact".as_slice()])),
        };
        let (rc, out, err) = self.run_driver(path, &[b"store.scan", ns.as_slice()], None);
        if rc != 0 {
            return self.forward(&out, &search_err(&err), rc);
        }
        let Some(items) = parse_scan(&out) else {
            return self.forward(&out, &search_err(&err), 0);
        };
        let facts = self.decl.facts();
        let mut values: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for (key, b64) in items {
            if key_admits(&facts, &key).is_err() {
                continue;
            }
            let Some(val) = b64_decode(&b64) else {
                return self.forward(&out, &search_err(&err), 0);
            };
            values.push((key, val));
        }
        let schema = match self.decl.decl.as_ref() {
            Some(d) => SearchSchema::from_declaration(d),
            None => SearchSchema::default(),
        };
        let result = match exact_search(&schema, &values, &query, limit) {
            Ok(r) => r,
            Err(r) => return Err(self.search_fail(r, &[b"exact".as_slice()])),
        };
        let answer = search_answer(ns, &query, &result);
        self.emit(&answer)?;
        self.err_raw(&search_err(&err));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::parse_healths;

    fn facts(ns: &str, locked: bool) -> Vec<u8> {
        format!(
            "{{\"driver\":\"posix\",\"namespace\":\"{ns}\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":false,\"locked\":{locked}}}\n"
        )
        .into_bytes()
    }

    fn names() -> Vec<Vec<u8>> {
        vec![b"alpha".to_vec(), b"beta".to_vec()]
    }

    // [the-engine-r-mvf01, the-engine-r24] one valid plain facts line per asked namespace is
    // read in asked order, and a matching namespace's locked true fact is returned as true
    #[test]
    fn parse_healths_reads_one_locked_fact_per_asked_namespace_in_order() {
        let mut out = facts("alpha", true);
        out.extend(facts("beta", false));
        assert_eq!(parse_healths(&out, &names()), Ok(vec![true, false]));
        let mut out = facts("alpha", false);
        out.extend(facts("beta", true));
        assert_eq!(parse_healths(&out, &names()), Ok(vec![false, true]));
        assert_eq!(
            parse_healths(&facts("alpha", true), &names()[..1]),
            Ok(vec![true])
        );
        assert_eq!(
            parse_healths(&facts("alpha", false), &names()[..1]),
            Ok(vec![false])
        );
    }

    // [the-engine-r-mvf01, the-engine-r24] a missing answer line refuses naming the namespace
    // whose line is missing and never reads quiet
    #[test]
    fn parse_healths_refuses_a_missing_line_naming_the_expected_namespace() {
        assert_eq!(
            parse_healths(&facts("alpha", true), &names()),
            Err(b"beta".to_vec())
        );
        assert_eq!(parse_healths(b"", &names()), Err(b"alpha".to_vec()));
        let mut out = facts("alpha", false);
        out.push(b'\n');
        assert_eq!(parse_healths(&out, &names()), Err(b"beta".to_vec()));
    }

    // [the-engine-r-mvf01, the-engine-r24] a malformed answer line refuses naming the expected
    // namespace
    #[test]
    fn parse_healths_refuses_a_malformed_line_naming_the_expected_namespace() {
        let mut out = facts("alpha", false);
        out.extend_from_slice(b"not facts\n");
        assert_eq!(parse_healths(&out, &names()), Err(b"beta".to_vec()));
        let mut out = facts("alpha", false);
        out.extend_from_slice(
            b"{\"driver\":\"posix\",\"namespace\":\"beta\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":false}\n",
        );
        assert_eq!(parse_healths(&out, &names()), Err(b"beta".to_vec()));
        assert_eq!(
            parse_healths(b"garbage\n", &names()),
            Err(b"alpha".to_vec())
        );
    }

    // [the-engine-r-mvf01, the-engine-r24] an extra non-empty line refuses naming the first
    // asked namespace, while trailing empty lines are not extra answers
    #[test]
    fn parse_healths_refuses_extra_non_empty_lines_naming_the_first_namespace() {
        let mut out = facts("alpha", false);
        out.extend(facts("beta", false));
        out.extend(facts("gamma", false));
        assert_eq!(parse_healths(&out, &names()), Err(b"alpha".to_vec()));
        let mut out = facts("alpha", false);
        out.extend(facts("beta", false));
        out.extend_from_slice(b"extra\n");
        assert_eq!(parse_healths(&out, &names()), Err(b"alpha".to_vec()));
        let mut out = facts("alpha", false);
        out.extend(facts("beta", false));
        out.extend_from_slice(b"\n");
        assert_eq!(parse_healths(&out, &names()), Ok(vec![false, false]));
    }

    // [the-engine-r-mvf01, the-engine-r24] a line answering another namespace refuses naming
    // the namespace that was asked
    #[test]
    fn parse_healths_refuses_a_line_answering_another_namespace() {
        let mut out = facts("beta", false);
        out.extend(facts("beta", false));
        assert_eq!(parse_healths(&out, &names()), Err(b"alpha".to_vec()));
        let mut out = facts("alpha", false);
        out.extend(facts("alpha", true));
        assert_eq!(parse_healths(&out, &names()), Err(b"beta".to_vec()));
    }
}
