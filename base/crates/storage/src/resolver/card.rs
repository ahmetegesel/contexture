//! The capability card: its readers (desc_field, desc_modes, driver_caps), the contract 6
//! handshake every driver but the core posix driver proves before it serves, posix skipped by
//! name, the require and has probes, and the verdicts extension drivers cache in the drawer's
//! scratch under bounded path and capability fingerprints while fresh.

use crate::front::Front;
use crate::posix::End;
use crate::sys::{find, is_file, mkdir_p, path_of, q, searchable};

const STORE_FUNCTIONS: &[u8] = b"list get put delete batch scan";

/// The text as the shell's $(...) captures it: every trailing newline stripped.
pub fn strip_nl(mut v: Vec<u8>) -> Vec<u8> {
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}

/// desc_field <key>: the first "<key>" anywhere in the card (key order matters), then a string
/// value as one line, or each string of a list (cut at the first ']') on its own line.
pub fn desc_field(card: &[u8], key: &[u8]) -> Vec<u8> {
    let t = q(&[card, b"\n"]);
    let k = q(&[b"\"", key, b"\""]);
    let Some(p) = find(&t, &k) else {
        return Vec::new();
    };
    let mut r = &t[p + k.len()..];
    let ws = |s: &[u8]| {
        s.iter()
            .position(|c| !b" \t\r\n".contains(c))
            .unwrap_or(s.len())
    };
    let lead = ws(r);
    if r.get(lead) == Some(&b':') {
        r = &r[lead + 1..];
        r = &r[ws(r)..];
    }
    let mut out = Vec::new();
    match r.first() {
        Some(b'[') => {
            let inner = match r.iter().position(|&c| c == b']') {
                Some(e) => &r[1..e],
                None => &[][..],
            };
            let mut rest = inner;
            while let Some(a) = rest.iter().position(|&c| c == b'"') {
                let Some(b) = rest[a + 1..].iter().position(|&c| c == b'"') else {
                    break;
                };
                out.extend_from_slice(&rest[a + 1..a + 1 + b]);
                out.push(b'\n');
                rest = &rest[a + 2 + b..];
            }
        }
        Some(b'"') => {
            let s = &r[1..];
            let end = s.iter().position(|&c| c == b'"').unwrap_or(0);
            out.extend_from_slice(&s[..end]);
            out.push(b'\n');
        }
        _ => {}
    }
    out
}

/// The card's tokens as the shell splits $(desc_field ... | tr '\n' ' '): blanks, tabs, and
/// newlines apart.
fn words(s: &[u8]) -> Vec<Vec<u8>> {
    s.split(|c| b" \t\n".contains(c))
        .filter(|w| !w.is_empty())
        .map(|w| w.to_vec())
        .collect()
}

fn tr_nl(v: &[u8]) -> Vec<u8> {
    v.iter()
        .map(|&c| if c == b'\n' { b' ' } else { c })
        .collect()
}

/// desc_modes: the search mode registry, one name TAB description line per mode in the card's
/// order; a card without the key answers nothing, an element that is not a name and
/// description object answers none.
pub fn desc_modes(card: &[u8]) -> Option<Vec<u8>> {
    let t = q(&[card, b"\n"]);
    let n = t.len();
    let at = |i: usize| -> u8 {
        if i >= 1 && i <= n {
            t[i - 1]
        } else {
            0
        }
    };
    let k = b"\"search_modes\"";
    let Some(p) = find(&t, k) else {
        return Some(Vec::new());
    };
    let mut i = p + 1 + k.len();
    let ws = |i: &mut usize| {
        while *i <= n && b" \t\r\n".contains(&at(*i)) {
            *i += 1;
        }
    };
    let s = |i: &mut usize| -> Option<Vec<u8>> {
        if at(*i) != b'"' {
            return None;
        }
        *i += 1;
        let mut o = Vec::new();
        while *i <= n {
            let c = at(*i);
            if c == b'"' {
                *i += 1;
                return Some(o);
            }
            if c == b'\\' {
                let e = at(*i + 1);
                *i += 2;
                match e {
                    b'n' | b't' | b'r' => o.push(b' '),
                    b'u' => {
                        o.push(b'?');
                        *i += 4;
                    }
                    0 => {}
                    _ => o.push(e),
                }
                continue;
            }
            o.push(c);
            *i += 1;
        }
        None
    };
    ws(&mut i);
    if at(i) != b':' {
        return None;
    }
    i += 1;
    ws(&mut i);
    if at(i) != b'[' {
        return None;
    }
    i += 1;
    ws(&mut i);
    if at(i) == b']' {
        return Some(Vec::new());
    }
    let mut out = Vec::new();
    while i <= n {
        ws(&mut i);
        if at(i) != b'{' {
            return None;
        }
        i += 1;
        let (mut name, mut desc) = (None::<Vec<u8>>, None::<Vec<u8>>);
        loop {
            ws(&mut i);
            if at(i) == b'}' {
                i += 1;
                break;
            }
            let key = s(&mut i)?;
            ws(&mut i);
            if at(i) != b':' {
                return None;
            }
            i += 1;
            ws(&mut i);
            let val = s(&mut i)?;
            match key.as_slice() {
                b"name" => name = Some(val),
                b"description" => desc = Some(val),
                _ => {}
            }
            ws(&mut i);
            match at(i) {
                b',' => i += 1,
                b'}' => {
                    i += 1;
                    break;
                }
                _ => return None,
            }
        }
        let (Some(name), Some(desc)) = (name, desc) else {
            return None;
        };
        let name_ok = name.first().is_some_and(u8::is_ascii_lowercase)
            && name
                .iter()
                .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-');
        if !name_ok || desc.is_empty() {
            return None;
        }
        out.extend_from_slice(&q(&[&name, b"\t", &desc, b"\n"]));
        ws(&mut i);
        match at(i) {
            b',' => i += 1,
            b']' => return Some(out),
            _ => return None,
        }
    }
    None
}

/// The first tab field of each line of a desc_modes answer, as cut -f 1 reads them.
fn mode_names(pairs: &[u8]) -> Vec<Vec<u8>> {
    let body = pairs.strip_suffix(b"\n").unwrap_or(pairs);
    if pairs.is_empty() {
        return Vec::new();
    }
    body.split(|&c| c == b'\n')
        .map(|l| l.split(|&c| c == b'\t').next().unwrap_or_default().to_vec())
        .collect()
}

/// driver_caps: the capabilities a card declares, one per line: its optional tokens, the store
/// capability its family implies, then search.mode.<m> per registered mode.
fn driver_caps(card: &[u8]) -> Vec<Vec<u8>> {
    let opt = strip_nl(desc_field(card, b"optional"));
    let store = strip_nl(desc_field(card, b"store"));
    let mut out: Vec<Vec<u8>> = opt.split(|&c| c == b'\n').map(|l| l.to_vec()).collect();
    let joined = q(&[b" ", &tr_nl(&q(&[&opt, b"\n"])), b" "]);
    if find(&joined, b" store ").is_none() && !store.is_empty() {
        out.push(b"store".to_vec());
    }
    if let Some(pairs) = desc_modes(card) {
        for m in mode_names(&pairs) {
            if !m.is_empty() {
                out.push(q(&[b"search.mode.", &m]));
            }
        }
    }
    out
}

/// The contract 6 card check without a driver process: `Ok` when the card is contract 6's, else
/// the refusal line's tail, `driver '<name>' <why> (ERR_DRIVER_PROTOCOL)`, which the caller
/// frames with its `driver-resolver: ERROR: ` prefix.
fn verify_card(card: &[u8], name: &[u8]) -> Result<(), Vec<u8>> {
    let says = |tail: &[u8]| {
        Err(q(&[
            b"driver '",
            name,
            b"' ",
            tail,
            b" (ERR_DRIVER_PROTOCOL)",
        ]))
    };
    let contract = strip_nl(desc_field(card, b"contract"));
    if contract != b"6" {
        return says(&q(&[b"declares contract '", &contract, b"', not 6"]));
    }
    if find(card, b"\"functions\"").is_some() {
        return says(b"declares a record function family, which contract 6 does not carry");
    }
    let store = tr_nl(&desc_field(card, b"store"));
    if store.is_empty() {
        return says(b"declares no store family; contract 6 serves the store family alone");
    }
    if store != q(&[STORE_FUNCTIONS, b" "]) {
        return says(&q(&[
            b"declares the store family '",
            &store,
            b"', not the six data names in the fixed order (",
            STORE_FUNCTIONS,
            b")",
        ]));
    }
    let Some(pairs) = desc_modes(card) else {
        return says(b"declares search_modes that are not a list of name and description objects");
    };
    let names = mode_names(&strip_nl(pairs));
    if names.first().map(Vec::as_slice) != Some(b"exact".as_slice()) {
        let joined = names.join(&b' ');
        let modes = &joined[..joined
            .iter()
            .rposition(|c| !b" \t\n\x0b\x0c\r".contains(c))
            .map_or(0, |i| i + 1)];
        return says(&q(&[
            b"declares the search modes [",
            modes,
            b"], not the exact mode first",
        ]));
    }
    for (i, m) in names.iter().enumerate() {
        if names[..i].contains(m) {
            return says(&q(&[b"declares search mode '", m, b"' twice"]));
        }
    }
    for o in words(&tr_nl(&desc_field(card, b"optional"))) {
        if o != b"store" && o != b"store.promote" && o != b"store.cond" {
            return says(&q(&[
                b"declares optional capability '",
                &o,
                b"' outside store, store.promote, store.cond",
            ]));
        }
    }
    Ok(())
}

/// The refusal line for an extension driver whose executable cannot be found or run: names the
/// driver and no path.
fn missing_executable_line(name: &[u8]) -> Vec<u8> {
    q(&[
        b"driver-resolver: ERROR: driver '",
        name,
        b"' executable not found or not executable (ERR_DRIVER_NOT_FOUND)",
    ])
}

/// A driver path as a bounded verdict file name: v2- and the lowercase SHA-256 hex of the
/// path bytes.
fn verdict_key(path: &[u8]) -> Vec<u8> {
    q(&[b"v2-", &crate::sha256::hex(path)])
}

/// A require verdict file name: the driver path's bounded key, then .require. and the
/// lowercase SHA-256 hex of the sorted capability tag.
fn require_key(path: &[u8], tag: &[u8]) -> Vec<u8> {
    q(&[&verdict_key(path), b".require.", &crate::sha256::hex(tag)])
}

#[cfg(unix)]
fn mtime(p: &[u8]) -> Option<i64> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path_of(p)).ok().map(|m| m.mtime())
}

#[cfg(not(unix))]
fn mtime(p: &[u8]) -> Option<i64> {
    let t = std::fs::metadata(path_of(p)).ok()?.modified().ok()?;
    t.duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs() as i64)
}

/// test <a> -nt <b> over whole second times.
fn newer(a: &[u8], b: &[u8]) -> bool {
    matches!((mtime(a), mtime(b)), (Some(x), Some(y)) if x > y)
}

impl<'a> Front<'a> {
    fn verdicts(&self) -> Vec<u8> {
        q(&[&self.ctx, b"/tmp/driver-verdicts"])
    }

    /// verdict_fresh: the verdict stands while its bytes are the expected line, the driver
    /// exists, and the verdict is strictly newer than it, than this resolver, and than the
    /// workspace configuration when present.
    fn verdict_fresh(&self, verdict: &[u8], driver: &[u8], expected: &[u8]) -> bool {
        if !(is_file(verdict) && is_file(driver)) {
            return false;
        }
        if std::fs::read(path_of(verdict)).ok().as_deref() != Some(expected) {
            return false;
        }
        if !newer(verdict, driver) {
            return false;
        }
        if is_file(&self.me) && !newer(verdict, &self.me) {
            return false;
        }
        let conf = q(&[&self.ctx, b"/config"]);
        !is_file(&conf) || newer(verdict, &conf)
    }

    /// A verdict written through <file>.<pid> and a rename; a drawer that cannot hold it keeps
    /// nothing and says nothing.
    fn cache(&self, file: &[u8], line: &[u8]) {
        if !mkdir_p(&self.verdicts()) {
            return;
        }
        let tmp = q(&[file, b".", &self.pid]);
        if std::fs::write(path_of(&tmp), line).is_ok() && crate::sys::replace(&tmp, file).is_err() {
            let _ = std::fs::remove_file(path_of(&tmp));
        }
    }

    /// The driver's card: `<driver> capability` from /dev/null; a failing driver refuses with
    /// its first stderr line, else its exit code.
    fn card(&mut self, path: &[u8], name: &[u8]) -> Result<Vec<u8>, End> {
        let (rc, out, err) = self.run_driver(path, &[b"capability"], None);
        if rc == 0 {
            let mut card = out;
            card.retain(|&c| c != 0);
            return Ok(strip_nl(card));
        }
        let mut first = err
            .split(|&c| c == b'\n')
            .next()
            .unwrap_or_default()
            .to_vec();
        first.retain(|&c| c != 0);
        if !first.is_empty() {
            let line = q(&[
                b"driver-resolver: ERROR: capability handshake failed for driver '",
                name,
                b"': ",
                &first,
            ]);
            self.err_line(&line);
        } else {
            let line = q(&[
                b"driver-resolver: ERROR: capability handshake failed for driver '",
                name,
                b"' with exit code ",
                rc.to_string().as_bytes(),
                b" (ERR_DRIVER_PROTOCOL)",
            ]);
            self.err_line(&line);
        }
        Err(End(2))
    }

    /// verify_capabilities: the contract 6 card, the six store data names in the fixed order,
    /// the exact search mode first with optional driver-registered faster modes after it, and
    /// the optional tokens inside store, store.promote, store.cond; the card on success, else one
    /// refusal line (rc 2).
    ///
    /// # Errors
    ///
    /// Returns the refusal exit after the refusal line when the executable is missing or the
    /// card breaks the contract.
    pub fn verify_capabilities(&mut self, path: &[u8], name: &[u8]) -> Result<Vec<u8>, End> {
        if name != b"posix" && !searchable(path) {
            let line = missing_executable_line(name);
            self.err_line(&line);
            return Err(End(2));
        }
        let card = self.card(path, name)?;
        match verify_card(&card, name) {
            Ok(()) => Ok(card),
            Err(tail) => {
                let line = q(&[b"driver-resolver: ERROR: ", &tail]);
                self.err_line(&line);
                Err(End(2))
            }
        }
    }

    /// handshake_at_dispatch: every driver but the core posix driver, skipped by name, proves its
    /// card before it serves, once per driver change: the bounded verdict stands while its line
    /// is the expected one and fresh.
    ///
    /// # Errors
    ///
    /// Returns the refusal exit of [`Self::verify_capabilities`] when the driver's card refuses.
    pub fn handshake_at_dispatch(&mut self, path: &[u8], name: &[u8]) -> Result<(), End> {
        if name == b"posix" {
            return Ok(());
        }
        let file = q(&[&self.verdicts(), b"/", &verdict_key(path)]);
        let line = q(&[b"verified ", path, b"\n"]);
        if self.verdict_fresh(&file, path, &line) {
            return Ok(());
        }
        self.verify_capabilities(path, name)?;
        self.cache(&file, &line);
        Ok(())
    }

    /// require_caps: Ok(true) when the driver declares every capability, Ok(false) when some
    /// are missing (named on stderr unless quiet), Err when the driver cannot answer its card.
    /// The core posix driver skips searchable, verdict_fresh, and cache; an extension driver's
    /// require that passes caches its verdict by its driver path and sorted capability set
    /// fingerprints, and has reads it and writes none.
    ///
    /// # Errors
    ///
    /// Returns the refusal exit when the driver cannot answer its card.
    pub fn require_caps(
        &mut self,
        quiet: bool,
        path: &[u8],
        name: &[u8],
        caps: &[Vec<u8>],
    ) -> Result<bool, End> {
        let mut set = caps.to_vec();
        set.sort();
        set.dedup();
        let tag = set.join(&b'+');
        let file = q(&[&self.verdicts(), b"/", &require_key(path, &tag)]);
        let line = q(&[b"declares ", path, b": ", &tag, b"\n"]);
        let posix = name == b"posix";
        if !posix {
            if !searchable(path) {
                let line = missing_executable_line(name);
                self.err_line(&line);
                return Err(End(2));
            }
            if self.verdict_fresh(&file, path, &line) {
                return Ok(true);
            }
        }
        let card = self.card(path, name)?;
        let have = driver_caps(&card);
        let missing: Vec<&Vec<u8>> = set.iter().filter(|c| !have.contains(c)).collect();
        if !missing.is_empty() {
            if !quiet {
                let mut line = q(&[
                    b"driver-resolver: ERROR: driver '",
                    name,
                    b"' lacks capability:",
                ]);
                for m in missing {
                    line.push(b' ');
                    line.extend_from_slice(m);
                }
                line.extend_from_slice(b" (ERR_CAPABILITY_UNSUPPORTED)");
                self.err_line(&line);
            }
            return Ok(false);
        }
        if !quiet && !posix {
            self.cache(&file, &line);
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const POSIX: &[u8] = br#"{"driver":"posix","version":"6.0.0","contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"a rule"}],"optional":["store","store.promote","store.cond"]}"#;

    #[test]
    fn fields_read_as_the_awk_reader() {
        assert_eq!(desc_field(POSIX, b"contract"), b"6\n");
        assert_eq!(
            desc_field(POSIX, b"store"),
            b"list\nget\nput\ndelete\nbatch\nscan\n"
        );
        assert_eq!(desc_field(POSIX, b"nothing"), b"");
        assert_eq!(desc_field(br#"{"contract": 6}"#, b"contract"), b"");
        assert_eq!(desc_field(br#"{"contract":"6"#, b"contract"), b"\n");
        assert_eq!(
            desc_field(br#"{"x":"contract","contract":"6"}"#, b"contract"),
            b""
        );
        assert_eq!(desc_field(br#"{"store":["a","b"#, b"store"), b"");
        assert_eq!(
            desc_field(br#"{"optional" :	["x y", "z"]}"#, b"optional"),
            b"x y\nz\n"
        );
    }

    #[test]
    fn modes_read_as_the_awk_reader() {
        assert_eq!(desc_modes(POSIX).unwrap(), b"exact\ta rule\n");
        let quoted = br#"{"search_modes":[{"description":"one ] line, with {a} \"quote\"\n\u0041","name":"exact"}]}"#;
        assert_eq!(
            desc_modes(quoted).unwrap(),
            b"exact\tone ] line, with {a} \"quote\" ?\n"
        );
        assert_eq!(desc_modes(b"{}").unwrap(), b"");
        assert_eq!(desc_modes(br#"{"search_modes":[]}"#).unwrap(), b"");
        for bad in [
            &br#"{"search_modes":["exact"]}"#[..],
            br#"{"search_modes":[{"name":"exact"}]}"#,
            br#"{"search_modes":[{"name":"Exact","description":"d"}]}"#,
            br#"{"search_modes":[{"name":"exact","description":""}]}"#,
            br#"{"search_modes":[{"name":"exact","description":"d"},]}"#,
            br#"{"search_modes":{}}"#,
            br#"{"search_modes" [ ]}"#,
        ] {
            assert_eq!(desc_modes(bad), None, "{}", String::from_utf8_lossy(bad));
        }
    }

    #[test]
    fn the_missing_executable_line_names_the_driver_and_no_path() {
        assert_eq!(
            missing_executable_line(b"gone"),
            b"driver-resolver: ERROR: driver 'gone' executable not found or not executable (ERR_DRIVER_NOT_FOUND)"
        );
        assert!(!missing_executable_line(b"gone").contains(&b'/'));
    }

    #[test]
    fn caps_as_the_card_declares_them() {
        assert_eq!(
            driver_caps(POSIX),
            vec![
                b"store".to_vec(),
                b"store.promote".to_vec(),
                b"store.cond".to_vec(),
                b"search.mode.exact".to_vec()
            ]
        );
        let bare = br#"{"store":["list"],"search_modes":[{"name":"exact","description":"d"}]}"#;
        assert_eq!(
            driver_caps(bare),
            vec![
                b"".to_vec(),
                b"store".to_vec(),
                b"search.mode.exact".to_vec()
            ]
        );
        assert_eq!(
            verdict_key(b"/a/b/driver"),
            b"v2-7ccf78244a4998173fbe96fb0127dbe75fa556b72244402ea068d4c69656c311"
        );
    }

    #[test]
    fn verdict_keys_are_bounded_path_fingerprints() {
        let key = verdict_key(b"/a/b/driver");
        assert_eq!(key.len(), 67);
        assert!(key.starts_with(b"v2-"));
        let other = verdict_key(b"/a/b/other");
        assert_eq!(other.len(), 67);
        assert_ne!(key, other);
        let long = vec![b'a'; 400];
        assert_eq!(verdict_key(&long).len(), 67);
        assert_ne!(verdict_key(&long), key);
        let require = require_key(&long, b"store");
        assert!(require.len() <= 140);
        assert_eq!(require.len(), 67 + b".require.".len() + 64);
        let mut expected = verdict_key(&long);
        expected.extend_from_slice(b".require.");
        expected.extend_from_slice(&crate::sha256::hex(b"store"));
        assert_eq!(require, expected);
        let other_tag = require_key(&long, b"search.mode.exact+store");
        assert!(other_tag.len() <= 140);
        assert_ne!(require, other_tag);
    }

    #[test]
    fn the_card_contract_refusals() {
        const SIX: &str = r#""list","get","put","delete","batch","scan""#;
        const EXACT: &str = r#""search_modes":[{"name":"exact","description":"d"}]"#;
        let refused_card = |card: &str| -> String {
            let tail = verify_card(card.as_bytes(), b"w").unwrap_err();
            format!(
                "driver-resolver: ERROR: {}\n",
                String::from_utf8(tail).unwrap()
            )
        };
        let line =
            |why: &str| format!("driver-resolver: ERROR: driver 'w' {why} (ERR_DRIVER_PROTOCOL)\n");
        for (card, why) in [
            (
                format!(r#"{{"contract":"6","store":[],{EXACT}}}"#),
                "declares no store family; contract 6 serves the store family alone",
            ),
            (
                format!(r#"{{"contract":"2","store":[{SIX}],{EXACT}}}"#),
                "declares contract '2', not 6",
            ),
            (
                format!(r#"{{"contract":"3","store":[{SIX}],{EXACT}}}"#),
                "declares contract '3', not 6",
            ),
            (
                format!(
                    r#"{{"contract":"6","store":[{SIX}],"functions":["session.list"],{EXACT}}}"#
                ),
                "declares a record function family, which contract 6 does not carry",
            ),
            (
                format!(r#"{{"contract":"6","store":[],"optional":["store"],{EXACT}}}"#),
                "declares no store family; contract 6 serves the store family alone",
            ),
            (
                r#"{"contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"hybrid","description":"x"}]}"#.to_string(),
                "declares the search modes [hybrid], not the exact mode first",
            ),
            (
                r#"{"contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[]}"#.to_string(),
                "declares the search modes [], not the exact mode first",
            ),
            (
                r#"{"contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"x"},{"name":"exact","description":"y"}]}"#.to_string(),
                "declares search mode 'exact' twice",
            ),
            (
                r#"{"contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":["exact"]}"#.to_string(),
                "declares search_modes that are not a list of name and description objects",
            ),
            (
                r#"{"contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact"}]}"#.to_string(),
                "declares search_modes that are not a list of name and description objects",
            ),
            (
                r#"{"contract":"6","store":["list","get","put","delete","scan"],"search_modes":[{"name":"exact","description":"d"}]}"#.to_string(),
                "declares the store family 'list get put delete scan ', not the six data names in the fixed order (list get put delete batch scan)",
            ),
            (
                r#"{"contract":"6","store":["list","get","put","delete","batch","scan","store.search"],"search_modes":[{"name":"exact","description":"d"}]}"#.to_string(),
                "declares the store family 'list get put delete batch scan store.search ', not the six data names in the fixed order (list get put delete batch scan)",
            ),
            (
                r#"{"contract":"6","store":["list","get","put","delete","changes","batch","scan"],"search_modes":[{"name":"exact","description":"d"}]}"#.to_string(),
                "declares the store family 'list get put delete changes batch scan ', not the six data names in the fixed order (list get put delete batch scan)",
            ),
            (
                format!(
                    r#"{{"contract":"6","store":[{SIX}],"optional":["store","retired.token"],{EXACT}}}"#
                ),
                "declares optional capability 'retired.token' outside store, store.promote, store.cond",
            ),
            (
                format!(
                    r#"{{"contract":"6","store":[{SIX}],"optional":["store","store.changelog"],{EXACT}}}"#
                ),
                "declares optional capability 'store.changelog' outside store, store.promote, store.cond",
            ),
            (
                format!(
                    r#"{{"contract":"6","store":[{SIX}],"optional":["search.schema"],{EXACT}}}"#
                ),
                "declares optional capability 'search.schema' outside store, store.promote, store.cond",
            ),
        ] {
            assert_eq!(refused_card(&card), line(why), "{card}");
        }
        // a complete card passes
        assert!(verify_card(
            format!(r#"{{"contract":"6","store":[{SIX}],{EXACT}}}"#).as_bytes(),
            b"w"
        )
        .is_ok());
        // exact first with optional faster driver-registered modes after it passes
        assert!(verify_card(
            format!(
                r#"{{"contract":"6","store":[{SIX}],"search_modes":[{{"name":"exact","description":"d"}},{{"name":"hybrid","description":"faster"}}]}}"#
            )
            .as_bytes(),
            b"w"
        )
        .is_ok());
    }
}
