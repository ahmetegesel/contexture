//! A strict JSON reader with no dependency: the machine-form answers the extension reads as
//! data, never as printed text. RFC 8259's grammar exactly, with duplicate object keys, lone
//! surrogates, trailing bytes, and non-JSON constants refused.

use std::fmt;

/// One JSON value. Numbers keep their exact source spelling so no precision is invented.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    /// The literal null.
    Null,
    /// The literal true or false.
    Bool(bool),
    /// A number's exact text.
    Number(String),
    /// A decoded string.
    String(String),
    /// An array in source order.
    Array(Vec<Json>),
    /// An object in source order, keys unique.
    Object(Vec<(String, Json)>),
}

impl Json {
    /// The value of an object member.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(members) => members
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    /// The string or None for another type.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::String(value) => Some(value),
            _ => None,
        }
    }

    /// The boolean or None for another type.
    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// The number as an unsigned integer when it is one written without fraction or exponent.
    #[must_use]
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Json::Number(text) => text.parse::<u64>().ok(),
            _ => None,
        }
    }

    /// The array items or None for another type.
    #[must_use]
    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(items) => Some(items),
            _ => None,
        }
    }

    /// The object members or None for another type.
    #[must_use]
    pub fn as_object(&self) -> Option<&[(String, Json)]> {
        match self {
            Json::Object(members) => Some(members),
            _ => None,
        }
    }
}

/// Why a JSON text was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonError {
    /// The reason with the byte offset.
    pub message: String,
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid JSON: {}", self.message)
    }
}

impl std::error::Error for JsonError {}

fn err(at: usize, why: &str) -> JsonError {
    JsonError {
        message: format!("{why} at byte {at}"),
    }
}

/// Parse one strict JSON value from UTF-8 bytes.
///
/// # Errors
///
/// The bytes are not UTF-8, or the text is not one strict RFC 8259 JSON value.
pub fn parse_bytes(bytes: &[u8]) -> Result<Json, JsonError> {
    let text = std::str::from_utf8(bytes).map_err(|e| err(e.valid_up_to(), "not UTF-8"))?;
    parse(text)
}

/// Parse one strict JSON value from text.
///
/// # Errors
///
/// The text is not one strict RFC 8259 JSON value with nothing after it.
pub fn parse(text: &str) -> Result<Json, JsonError> {
    let mut parser = Parser {
        bytes: text.as_bytes(),
        at: 0,
    };
    parser.ws();
    let value = parser.value(0)?;
    parser.ws();
    if parser.at != parser.bytes.len() {
        return Err(err(parser.at, "trailing bytes"));
    }
    Ok(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn expect(&mut self, byte: u8) -> Result<(), JsonError> {
        if self.peek() == Some(byte) {
            self.at += 1;
            Ok(())
        } else {
            Err(err(self.at, "unexpected byte"))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Json, JsonError> {
        if depth > 128 {
            return Err(err(self.at, "nesting too deep"));
        }
        match self.peek() {
            Some(b'n') => self.literal(b"null", Json::Null),
            Some(b't') => self.literal(b"true", Json::Bool(true)),
            Some(b'f') => self.literal(b"false", Json::Bool(false)),
            Some(b'"') => self.string().map(Json::String),
            Some(b'[') => self.array(depth),
            Some(b'{') => self.object(depth),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(_) => Err(err(self.at, "unexpected byte")),
            None => Err(err(self.at, "unexpected end")),
        }
    }

    fn literal(&mut self, word: &[u8], value: Json) -> Result<Json, JsonError> {
        if self.bytes.get(self.at..self.at + word.len()) == Some(word) {
            self.at += word.len();
            Ok(value)
        } else {
            Err(err(self.at, "unknown literal"))
        }
    }

    fn number(&mut self) -> Result<Json, JsonError> {
        let start = self.at;
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.at += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(err(self.at, "leading zero"));
                }
            }
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.at += 1;
                }
            }
            _ => return Err(err(self.at, "malformed number")),
        }
        if self.peek() == Some(b'.') {
            self.at += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(err(self.at, "malformed fraction"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.at += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(err(self.at, "malformed exponent"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.at += 1;
            }
        }
        let text = self.bytes.get(start..self.at).unwrap_or_default();
        Ok(Json::Number(String::from_utf8_lossy(text).into_owned()))
    }

    fn string(&mut self) -> Result<String, JsonError> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            let at = self.at;
            let Some(byte) = self.peek() else {
                return Err(err(self.at, "unterminated string"));
            };
            self.at += 1;
            match byte {
                b'"' => return Ok(out),
                b'\\' => {
                    let Some(escape) = self.peek() else {
                        return Err(err(self.at, "unterminated escape"));
                    };
                    self.at += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hi = self.hex4()?;
                            let code = if (0xD800..=0xDBFF).contains(&hi) {
                                if self.peek() == Some(b'\\') {
                                    self.at += 1;
                                    if self.peek() == Some(b'u') {
                                        self.at += 1;
                                        let lo = self.hex4()?;
                                        if !(0xDC00..=0xDFFF).contains(&lo) {
                                            return Err(err(self.at, "bad low surrogate"));
                                        }
                                        0x10000u32
                                            + ((u32::from(hi) - 0xD800) << 10)
                                            + (u32::from(lo) - 0xDC00)
                                    } else {
                                        return Err(err(self.at, "high surrogate without low"));
                                    }
                                } else {
                                    return Err(err(self.at, "high surrogate without low"));
                                }
                            } else if (0xDC00..=0xDFFF).contains(&hi) {
                                return Err(err(at, "lone low surrogate"));
                            } else {
                                hi as u32
                            };
                            let Some(ch) = char::from_u32(code) else {
                                return Err(err(at, "invalid code point"));
                            };
                            out.push(ch);
                        }
                        _ => return Err(err(at, "bad escape")),
                    }
                }
                0x00..=0x1f => return Err(err(at, "control byte in string")),
                b if b < 0x80 => out.push(char::from(b)),
                _ => {
                    let start = at;
                    while matches!(self.peek(), Some(0x80..=0xff)) {
                        self.at += 1;
                    }
                    let Some(piece) = self.bytes.get(start..self.at) else {
                        return Err(err(start, "bad UTF-8"));
                    };
                    let Ok(text) = std::str::from_utf8(piece) else {
                        return Err(err(start, "bad UTF-8"));
                    };
                    out.push_str(text);
                }
            }
        }
    }

    fn hex4(&mut self) -> Result<u16, JsonError> {
        let start = self.at;
        let Some(piece) = self.bytes.get(start..start + 4) else {
            return Err(err(start, "short unicode escape"));
        };
        let mut value: u16 = 0;
        for &byte in piece {
            let digit = match byte {
                b'0'..=b'9' => u16::from(byte - b'0'),
                b'a'..=b'f' => u16::from(byte - b'a' + 10),
                b'A'..=b'F' => u16::from(byte - b'A' + 10),
                _ => return Err(err(start, "bad unicode escape")),
            };
            value = (value << 4) | digit;
        }
        self.at += 4;
        Ok(value)
    }

    fn array(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.expect(b'[')?;
        self.ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.at += 1;
            return Ok(Json::Array(items));
        }
        loop {
            self.ws();
            items.push(self.value(depth + 1)?);
            self.ws();
            match self.peek() {
                Some(b',') => {
                    self.at += 1;
                }
                Some(b']') => {
                    self.at += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err(err(self.at, "expected comma or ]")),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.expect(b'{')?;
        self.ws();
        let mut members: Vec<(String, Json)> = Vec::new();
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok(Json::Object(members));
        }
        loop {
            self.ws();
            let key = self.string()?;
            if members.iter().any(|(name, _)| *name == key) {
                return Err(err(self.at, "duplicate object key"));
            }
            self.ws();
            self.expect(b':')?;
            self.ws();
            let value = self.value(depth + 1)?;
            members.push((key, value));
            self.ws();
            match self.peek() {
                Some(b',') => {
                    self.at += 1;
                }
                Some(b'}') => {
                    self.at += 1;
                    return Ok(Json::Object(members));
                }
                _ => return Err(err(self.at, "expected comma or }")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{parse, Json};

    #[test]
    fn reads_values_and_preserves_number_spelling() {
        let value = parse(r#"{"a":[1,-2,3.5,1e2,true,false,null,"x\n\u00e9"]}"#).expect("json");
        let array = value.get("a").and_then(Json::as_array).expect("array");
        assert_eq!(array.len(), 8);
        assert_eq!(array[0], Json::Number("1".to_string()));
        assert_eq!(array[1], Json::Number("-2".to_string()));
        assert_eq!(array[2], Json::Number("3.5".to_string()));
        assert_eq!(array[3], Json::Number("1e2".to_string()));
        assert_eq!(array[4], Json::Bool(true));
        assert_eq!(array[7], Json::String("x\né".to_string()));
    }

    #[test]
    fn refuses_what_strict_json_refuses() {
        for bad in [
            "",
            "01",
            "+1",
            "1.",
            "1e",
            "[1,]",
            "{\"a\":1,}",
            "{\"a\":1,\"a\":2}",
            "\"\\uD800\"",
            "\"\\uDC00\"",
            "\"\\x\"",
            "true false",
            "NaN",
            "\"line\nbreak\"",
        ] {
            assert!(parse(bad).is_err(), "should refuse {bad:?}");
        }
    }

    #[test]
    fn reads_surrogate_pairs() {
        assert_eq!(
            parse(r#""\uD83D\uDE00""#).expect("pair"),
            Json::String("😀".to_string())
        );
    }
}
