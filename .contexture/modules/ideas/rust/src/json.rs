//! A small JSON reader for the doorway's answers: objects, arrays, strings, numbers, booleans,
//! and null. Values the storage layer writes carry UTF-8 and the escape forms `json` uses.

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Str(Vec<u8>),
    Arr(Vec<Value>),
    Obj(Vec<(Vec<u8>, Value)>),
}

impl Value {
    pub fn get(&self, key: &[u8]) -> Option<&Value> {
        match self {
            Value::Obj(items) => items
                .iter()
                .find(|(k, _)| k.as_slice() == key)
                .map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&[u8]> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> Option<&[Value]> {
        match self {
            Value::Arr(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(n) => Some(*n),
            _ => None,
        }
    }
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}

/// Parse one whole value, trailing blanks allowed.
pub fn parse(b: &[u8]) -> Option<Value> {
    let mut p = Parser { b, i: 0 };
    let v = p.value()?;
    p.ws();
    (p.i == p.b.len()).then_some(v)
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }

    fn byte(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn value(&mut self) -> Option<Value> {
        self.ws();
        match self.byte()? {
            b'{' => self.object(),
            b'[' => self.array(),
            b'"' => self.string().map(Value::Str),
            b't' => self.lit(b"true").map(|()| Value::Bool(true)),
            b'f' => self.lit(b"false").map(|()| Value::Bool(false)),
            b'n' => self.lit(b"null").map(|()| Value::Null),
            _ => self.number(),
        }
    }

    fn lit(&mut self, want: &[u8]) -> Option<()> {
        if self.b.get(self.i..self.i + want.len())? == want {
            self.i += want.len();
            Some(())
        } else {
            None
        }
    }

    fn number(&mut self) -> Option<Value> {
        let st = self.i;
        if self.byte() == Some(b'-') {
            self.i += 1;
        }
        while self.byte().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        if self.byte() == Some(b'.') || self.byte() == Some(b'e') || self.byte() == Some(b'E') {
            // a fraction or an exponent: only the integer part is read, and the rest is refused
            return None;
        }
        let text = std::str::from_utf8(&self.b[st..self.i]).ok()?;
        text.parse::<i64>().ok().map(Value::Int)
    }

    fn string(&mut self) -> Option<Vec<u8>> {
        if self.byte() != Some(b'"') {
            return None;
        }
        self.i += 1;
        let mut out = Vec::new();
        loop {
            let c = self.byte()?;
            self.i += 1;
            match c {
                b'"' => return Some(out),
                b'\\' => {
                    let e = self.byte()?;
                    self.i += 1;
                    match e {
                        b'"' => out.push(b'"'),
                        b'\\' => out.push(b'\\'),
                        b'/' => out.push(b'/'),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let hi = self.hex4()?;
                            let cp = if (0xd800..=0xdbff).contains(&hi) {
                                if self.byte()? != b'\\' {
                                    return None;
                                }
                                self.i += 1;
                                if self.byte()? != b'u' {
                                    return None;
                                }
                                self.i += 1;
                                let lo = self.hex4()?;
                                if !(0xdc00..=0xdfff).contains(&lo) {
                                    return None;
                                }
                                0x10000 + ((hi - 0xd800) << 10) + (lo - 0xdc00)
                            } else {
                                hi
                            };
                            push_utf8(&mut out, cp)?;
                        }
                        _ => return None,
                    }
                }
                _ => out.push(c),
            }
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let mut n = 0u32;
        for _ in 0..4 {
            let c = self.byte()?;
            self.i += 1;
            let d = match c {
                b'0'..=b'9' => u32::from(c - b'0'),
                b'a'..=b'f' => u32::from(c - b'a') + 10,
                b'A'..=b'F' => u32::from(c - b'A') + 10,
                _ => return None,
            };
            n = n * 16 + d;
        }
        Some(n)
    }

    fn array(&mut self) -> Option<Value> {
        self.i += 1;
        let mut out = Vec::new();
        self.ws();
        if self.byte() == Some(b']') {
            self.i += 1;
            return Some(Value::Arr(out));
        }
        loop {
            out.push(self.value()?);
            self.ws();
            match self.byte()? {
                b',' => self.i += 1,
                b']' => {
                    self.i += 1;
                    return Some(Value::Arr(out));
                }
                _ => return None,
            }
        }
    }

    fn object(&mut self) -> Option<Value> {
        self.i += 1;
        let mut out = Vec::new();
        self.ws();
        if self.byte() == Some(b'}') {
            self.i += 1;
            return Some(Value::Obj(out));
        }
        loop {
            self.ws();
            let k = self.string()?;
            self.ws();
            if self.byte()? != b':' {
                return None;
            }
            self.i += 1;
            let v = self.value()?;
            out.push((k, v));
            self.ws();
            match self.byte()? {
                b',' => self.i += 1,
                b'}' => {
                    self.i += 1;
                    return Some(Value::Obj(out));
                }
                _ => return None,
            }
        }
    }
}

fn push_utf8(out: &mut Vec<u8>, cp: u32) -> Option<()> {
    let c = char::from_u32(cp)?;
    let mut buf = [0u8; 4];
    out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_doorway_answers() {
        let v = parse(br#"{"namespace":"ideas","fields":["what: required block","status: optional line default OPEN"]}"#);
        let v = v.expect("an object");
        assert_eq!(
            v.get(b"namespace").and_then(Value::as_str),
            Some(&b"ideas"[..])
        );
        let f = v.get(b"fields").and_then(Value::as_arr).expect("fields");
        assert_eq!(f.len(), 2);
        let e = parse(br#"{"key":"a\"b","snippet":"x\ny"}"#).expect("escapes");
        assert_eq!(e.get(b"key").and_then(Value::as_str), Some(&b"a\"b"[..]));
        assert_eq!(
            e.get(b"snippet").and_then(Value::as_str),
            Some(&b"x\ny"[..])
        );
    }
}
