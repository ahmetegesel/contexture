//! The storage core's JSON flattener, json.awk's walk in process: one storage answer to path
//! lines in document order, `<path>=<value>` for a string in the payload escape form,
//! `<path>:<token>` for null, true, false, or a number as written, and `<path>#<n>` for an
//! array of n elements after its elements; a malformed answer refuses. Its leniencies are
//! json.awk's (no comma or colon placement check), so the move engine and the key counter
//! accept and refuse the answers the shell engine did.

use crate::sys::q;

struct Level {
    object: bool,
    path: Vec<u8>,
    idx: usize,
    key: Vec<u8>,
    expect_key: bool,
}

struct Walk {
    out: Vec<u8>,
    stack: Vec<Level>,
    lit: Vec<u8>,
}

/// Why an answer is malformed, as json.awk's jfail names it.
type Bad = Vec<u8>;

fn digits(s: &[u8]) -> usize {
    s.iter().take_while(|c| c.is_ascii_digit()).count()
}

/// The token rule json.awk's flush_lit holds: null, true, false, or a JSON number.
fn token_ok(t: &[u8]) -> bool {
    if matches!(t, b"null" | b"true" | b"false") {
        return true;
    }
    let mut i = usize::from(t.first() == Some(&b'-'));
    match t.get(i) {
        Some(b'0') => i += 1,
        Some(c) if c.is_ascii_digit() => i += digits(&t[i..]),
        _ => return false,
    }
    if t.get(i) == Some(&b'.') {
        let n = digits(&t[i + 1..]);
        if n == 0 {
            return false;
        }
        i += 1 + n;
    }
    if matches!(t.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(t.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let n = digits(&t[i..]);
        if n == 0 {
            return false;
        }
        i += n;
    }
    i == t.len()
}

fn hexval(h: &[u8]) -> Option<u32> {
    if h.len() != 4 {
        return None;
    }
    h.iter()
        .try_fold(0u32, |v, c| (*c as char).to_digit(16).map(|d| v * 16 + d))
}

impl Walk {
    fn path_of_value(&mut self) -> Vec<u8> {
        let Some(l) = self.stack.last_mut() else {
            return Vec::new();
        };
        let p = if l.object {
            l.key.clone()
        } else {
            l.idx += 1;
            l.idx.to_string().into_bytes()
        };
        if l.path.is_empty() {
            p
        } else {
            [&l.path[..], b".", &p].concat()
        }
    }

    fn flush_lit(&mut self) -> Result<(), Bad> {
        if self.lit.is_empty() {
            return Ok(());
        }
        if !token_ok(&self.lit) {
            return Err(q(&[b"a bad token '", &self.lit, b"'"]));
        }
        let vp = self.path_of_value();
        self.out.extend_from_slice(&vp);
        self.out.push(b':');
        self.out.append(&mut self.lit);
        self.out.push(b'\n');
        Ok(())
    }

    /// The structural text between two strings.
    fn outside(&mut self, t: &[u8]) -> Result<(), Bad> {
        for &c in t {
            match c {
                b'{' | b'[' => {
                    if !self.lit.is_empty() {
                        return Err("a token before a container".into());
                    }
                    let path = self.path_of_value();
                    let object = c == b'{';
                    self.stack.push(Level {
                        object,
                        path,
                        idx: 0,
                        key: Vec::new(),
                        expect_key: object,
                    });
                }
                b'}' | b']' => {
                    self.flush_lit()?;
                    let Some(l) = self.stack.pop() else {
                        return Err("an unbalanced close".into());
                    };
                    if !l.object {
                        self.out.extend_from_slice(&l.path);
                        self.out.push(b'#');
                        self.out.extend_from_slice(l.idx.to_string().as_bytes());
                        self.out.push(b'\n');
                    }
                }
                b':' => match self.stack.last_mut() {
                    Some(l) if l.object => l.expect_key = false,
                    _ => return Err("a colon outside an object".into()),
                },
                b',' => {
                    self.flush_lit()?;
                    if let Some(l) = self.stack.last_mut().filter(|l| l.object) {
                        l.expect_key = true;
                    }
                }
                b' ' | b'\t' | b'\n' | b'\r' => self.flush_lit()?,
                _ => self.lit.push(c),
            }
        }
        Ok(())
    }

    /// One chunk of a string in the payload form; every backslash of it opens a whole JSON
    /// escape.
    fn conv(&mut self, c: &[u8]) -> Result<(), Bad> {
        if !c.contains(&b'\\') {
            self.out.extend_from_slice(c);
            return Ok(());
        }
        let a: Vec<&[u8]> = c.split(|&b| b == b'\\').collect();
        let m = a.len();
        self.out.extend_from_slice(a[0]);
        let mut k = 1;
        while k < m {
            let p = a[k];
            let Some((&e, rest)) = p.split_first() else {
                if k + 1 == m {
                    return Err("a dangling backslash".into());
                }
                self.out.extend_from_slice(b"\\\\");
                self.out.extend_from_slice(a[k + 1]);
                k += 2;
                continue;
            };
            match e {
                b'n' | b't' | b'r' => {
                    self.out.push(b'\\');
                    self.out.push(e);
                    self.out.extend_from_slice(rest);
                }
                b'/' => {
                    self.out.push(b'/');
                    self.out.extend_from_slice(rest);
                }
                b'b' | b'f' => {
                    self.out.push(if e == b'b' { 8 } else { 12 });
                    self.out.extend_from_slice(rest);
                }
                b'u' => {
                    let v = hexval(&rest[..rest.len().min(4)])
                        .filter(|v| (1..128).contains(v))
                        .ok_or_else(|| b"a \\u escape outside 0x01 to 0x7f".to_vec())?;
                    let tail = &rest[4..];
                    match v {
                        10 => self.out.extend_from_slice(b"\\n"),
                        9 => self.out.extend_from_slice(b"\\t"),
                        13 => self.out.extend_from_slice(b"\\r"),
                        92 => self.out.extend_from_slice(b"\\\\"),
                        _ => self.out.push(v as u8),
                    }
                    self.out.extend_from_slice(tail);
                }
                _ => return Err(q(&[b"an unknown escape \\", &[e]])),
            }
            k += 1;
        }
        Ok(())
    }
}

fn odd_tail(s: &[u8]) -> bool {
    s.iter().rev().take_while(|&&c| c == b'\\').count() % 2 == 1
}

/// The answer flattened into path lines, or the reason it is malformed.
///
/// # Errors
///
/// Returns the message of the first malformed token or structure in the answer, byte for byte
/// as json.awk's jfail names it; the bytes are data, not a refusal line.
pub fn flatten(input: &[u8]) -> Result<Vec<u8>, Bad> {
    if input.is_empty() {
        return Err("an empty answer".into());
    }
    let s = input.strip_suffix(b"\n").unwrap_or(input);
    let p: Vec<&[u8]> = if s.is_empty() {
        Vec::new()
    } else {
        s.split(|&c| c == b'"').collect()
    };
    let n = p.len();
    let mut w = Walk {
        out: Vec::new(),
        stack: Vec::new(),
        lit: Vec::new(),
    };
    w.outside(p.first().copied().unwrap_or_default())?;
    let mut i = 1;
    while i < n {
        let mut j = i;
        while j + 1 < n && odd_tail(p[j]) {
            j += 1;
        }
        if j + 1 == n {
            return Err("an unterminated string".into());
        }
        let piece = |q: usize| if q < j { &p[q][..p[q].len() - 1] } else { p[q] };
        if w.stack.last().is_some_and(|l| l.object && l.expect_key) {
            let mut k = Vec::new();
            for q in i..=j {
                k.extend_from_slice(piece(q));
                if q < j {
                    k.push(b'"');
                }
            }
            if let Some(l) = w.stack.last_mut() {
                l.key = k;
            }
        } else {
            if !w.lit.is_empty() {
                return Err("a token before a string".into());
            }
            let vp = w.path_of_value();
            w.out.extend_from_slice(&vp);
            w.out.push(b'=');
            for q in i..=j {
                w.conv(piece(q))?;
                if q < j {
                    w.out.push(b'"');
                }
            }
            w.out.push(b'\n');
        }
        w.outside(p[j + 1])?;
        i = j + 2;
    }
    w.flush_lit()?;
    if !w.stack.is_empty() {
        return Err("an unclosed container".into());
    }
    Ok(w.out)
}

/// The flattened lines opening with the path prefix, each line's text after it: the values
/// `awk 'index($0, "<prefix>") == 1 { print substr($0, <after>) }'` prints.
pub fn after<'a>(flat: &'a [u8], prefix: &'a [u8]) -> impl Iterator<Item = &'a [u8]> + 'a {
    lines(flat).filter_map(move |l| l.strip_prefix(prefix))
}

/// awk's records of a text: its lines, a last one without a newline among them.
pub fn lines(t: &[u8]) -> impl Iterator<Item = &[u8]> {
    let body = t.strip_suffix(b"\n").unwrap_or(t);
    let none = t.is_empty();
    body.split(|&c| c == b'\n').filter(move |_| !none)
}

/// What `$(awk ... print ...)` captures of several printed values: joined by a newline.
pub fn joined<'a>(values: impl Iterator<Item = &'a [u8]>) -> Option<Vec<u8>> {
    let mut out: Option<Vec<u8>> = None;
    for v in values {
        match out.as_mut() {
            Some(o) => {
                o.push(b'\n');
                o.extend_from_slice(v);
            }
            None => out = Some(v.to_vec()),
        }
    }
    out
}

/// The listed keys of a store.list answer, each in the payload escape, one per `keys.<i>=`
/// line (the text after the line's first `=`).
pub fn listed_keys(flat: &[u8]) -> Vec<&[u8]> {
    lines(flat)
        .filter(|l| l.starts_with(b"keys."))
        .filter_map(|l| l.iter().position(|&c| c == b'=').map(|p| &l[p + 1..]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::flatten;

    fn f(s: &str) -> Result<String, String> {
        flatten(s.as_bytes())
            .map(|v| String::from_utf8(v).unwrap())
            .map_err(|e| String::from_utf8(e).unwrap())
    }

    #[test]
    fn flattens_as_json_awk_does() {
        assert_eq!(
            f("{\"keys\":[\"a/b\",\"c\"]}\n").unwrap(),
            "keys.1=a/b\nkeys.2=c\nkeys#2\n"
        );
        assert_eq!(
            f("{\"actions\":3,\"ok\":true}").unwrap(),
            "actions:3\nok:true\n"
        );
        assert_eq!(
            f("{\"a\":{\"b\":[1,{\"c\":null}]}}").unwrap(),
            "a.b.1:1\na.b.2.c:null\na.b#2\n"
        );
        assert_eq!(
            f("{\"s\":\"x\\\"y\\\\z\\n\\u0041\\/\"}").unwrap(),
            "s=x\"y\\\\z\\nA/\n"
        );
        assert_eq!(f("\n").unwrap(), "");
        assert_eq!(f("{\"items\":[]}").unwrap(), "items#0\n");
    }

    #[test]
    fn refuses_what_json_awk_refuses() {
        assert!(f("").is_err());
        assert_eq!(f("{\"a\":tru}"), Err("a bad token 'tru'".to_string()));
        assert!(f("{\"a\":\"b}").is_err());
        assert!(f("{\"a\":1").is_err());
        assert!(f("}").is_err());
        assert!(f("{\"a\":\"\\u0000\"}").is_err());
        assert_eq!(
            f("{\"a\":\"\\q\"}"),
            Err("an unknown escape \\q".to_string())
        );
        assert!(f("[1]:").is_err());
        // json.awk's leniency kept: a token before a key joins the value after its colon
        assert_eq!(f("{1\"a\":2}").unwrap(), "a:12\n");
    }
}
