//! The private data doorway's wire: one `ctx _data` client, base64, the answer shapes the
//! module reads, and the conditioned batch it writes. This is the one module that starts
//! `ctx _data`; no other module reaches the storage layer.
//!
//! The answers are the storage layer's fixed shapes, so the readers are exact rather than a
//! general JSON parser: a key holds no quote, backslash, or control character (the key rule
//! refuses them), and a base64 value holds none either. The bytes are handled as bytes, never
//! as text, so a document of any encoding rides unchanged.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A doorway or storage refusal: the exit code and the line the caller prints under its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The refusal's exit code (1 a semantic refusal, 2 a storage or engine failure).
    pub rc: i32,
    /// The refusal line as the doorway worded it, already ending in a newline.
    pub stderr: Vec<u8>,
}

/// The wire's own reading failure: the answer did not carry the shape it promised.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireError {
    /// What the reader expected and did not find.
    pub what: String,
}

impl std::fmt::Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.what)
    }
}

impl std::error::Error for WireError {}

/// One call at the private doorway: the ctx runtime, the workspace root it runs in, and the
/// caller's own environment (the module tag and folder ctx exported), handed on unchanged.
#[derive(Debug, Clone)]
pub struct Doorway {
    ctx: PathBuf,
    root: PathBuf,
}

impl Doorway {
    /// The doorway a verb uses: `<ctx> _data` run in the workspace root.
    #[must_use]
    pub fn new(ctx: PathBuf, root: PathBuf) -> Self {
        Self { ctx, root }
    }

    /// The ctx runtime this doorway calls.
    #[must_use]
    pub fn ctx(&self) -> &Path {
        &self.ctx
    }

    /// The workspace root it runs in.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// One call with the input bytes on stdin; the answer's bytes, or the refusal.
    ///
    /// # Errors
    ///
    /// The doorway's or driver's refusal: its exit code and the stderr line it printed, or
    /// this client's own line when the runtime cannot start.
    pub fn call(&self, args: &[&[u8]], input: &[u8]) -> Result<Vec<u8>, Refusal> {
        self.call_with(args, Some(input))
    }

    /// One call with this program's own stdin handed on (a batch wire read whole).
    ///
    /// # Errors
    ///
    /// As [`Doorway::call`].
    pub fn call_stdin(&self, args: &[&[u8]]) -> Result<Vec<u8>, Refusal> {
        self.call_with(args, None)
    }

    fn call_with(&self, args: &[&[u8]], input: Option<&[u8]>) -> Result<Vec<u8>, Refusal> {
        let mut c = Command::new(&self.ctx);
        c.arg("_data");
        for a in args {
            c.arg(String::from_utf8_lossy(a).as_ref());
        }
        c.current_dir(&self.root)
            .env_remove("CTX_DIR")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = c.spawn().map_err(|e| Refusal {
            rc: 2,
            stderr: format!("ctx _data: error: {e}\n").into_bytes(),
        })?;
        if let Some(mut si) = child.stdin.take() {
            let handed = match input {
                Some(b) => si.write_all(b).is_ok(),
                None => std::io::copy(&mut std::io::stdin().lock(), &mut si).is_ok(),
            };
            // a child that refuses before reading closes its own end; its line carries the reason
            let _ = handed;
        }
        let answer = child.wait_with_output().map_err(|e| Refusal {
            rc: 2,
            stderr: format!("ctx _data: error: {e}\n").into_bytes(),
        })?;
        let rc = status_code(answer.status);
        if rc != 0 {
            return Err(Refusal {
                rc,
                stderr: answer.stderr,
            });
        }
        Ok(answer.stdout)
    }
}

/// The shell's and the engine's status reading: an exited child's code, else 1.
#[must_use]
pub fn status_code(status: std::process::ExitStatus) -> i32 {
    status.code().unwrap_or(1)
}

/// The refusal's first line with the doorway prefix stripped, as the verb prints it under its
/// own name: `ctx _data: error: <line>` reads back as `<line>`.
#[must_use]
pub fn refusal_line(stderr: &[u8]) -> Option<Vec<u8>> {
    let first = stderr.split(|&b| b == b'\n').next()?;
    if first.is_empty() {
        return None;
    }
    let marker = b": error: ";
    let at = first
        .windows(marker.len())
        .position(|w| w == marker)
        .map_or(0, |p| p + marker.len());
    Some(first[at..].to_vec())
}

fn b64_table() -> &'static [u8; 64] {
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
}

/// The bytes as standard base64, no line breaks.
#[must_use]
pub fn b64_encode(bytes: &[u8]) -> Vec<u8> {
    let table = b64_table();
    let mut out = Vec::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let c1 = u32::from(chunk[0]);
        let c2 = chunk.get(1).map_or(0, |&b| u32::from(b));
        let c3 = chunk.get(2).map_or(0, |&b| u32::from(b));
        out.push(table[((c1 >> 2) & 0x3f) as usize]);
        out.push(table[(((c1 & 0x03) << 4) | ((c2 >> 4) & 0x0f)) as usize]);
        out.push(if chunk.len() > 1 {
            table[((((c2 & 0x0f) << 2) | ((c3 >> 6) & 0x03)) & 0x3f) as usize]
        } else {
            b'='
        });
        out.push(if chunk.len() > 2 {
            table[((c3 & 0x3f) & 0x3f) as usize]
        } else {
            b'='
        });
    }
    out
}

/// The bytes a standard base64 string names; padding optional, whitespace refused.
///
/// # Errors
///
/// A character outside the alphabet or a length that cannot name whole bytes.
pub fn b64_decode(text: &[u8]) -> Result<Vec<u8>, WireError> {
    let value = |c: u8| -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut vals = Vec::with_capacity(text.len());
    let mut padded = false;
    for &c in text {
        if c == b'=' {
            padded = true;
            continue;
        }
        if padded {
            return Err(WireError {
                what: "base64 padding inside the text".to_string(),
            });
        }
        vals.push(value(c).ok_or_else(|| WireError {
            what: "a character outside the base64 alphabet".to_string(),
        })?);
    }
    if vals.len() % 4 == 1 {
        return Err(WireError {
            what: "a base64 length that names no whole bytes".to_string(),
        });
    }
    let mut out = Vec::with_capacity(vals.len() / 4 * 3 + 2);
    for group in vals.chunks(4) {
        let c1 = group[0];
        let c2 = group.get(1).copied().unwrap_or(0);
        let c3 = group.get(2).copied().unwrap_or(0);
        let c4 = group.get(3).copied().unwrap_or(0);
        out.push((c1 << 2) | (c2 >> 4));
        if group.len() > 2 {
            out.push((c2 << 4) | (c3 >> 2));
        }
        if group.len() > 3 {
            out.push((c3 << 6) | c4);
        }
    }
    Ok(out)
}

/// The value of `"<name>":"..."` in one answer line, the fixed escapes decoded; an escaped
/// quote is never taken for the closing one (a root may hold a double quote).
#[must_use]
pub fn json_field(line: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut needle = Vec::with_capacity(name.len() + 4);
    needle.push(b'"');
    needle.extend_from_slice(name.as_bytes());
    needle.extend_from_slice(b"\":\"");
    let at = find(line, &needle)? + needle.len();
    let mut out = Vec::new();
    let mut i = at;
    while i < line.len() {
        let c = line[i];
        if c == b'"' {
            break;
        }
        if c != b'\\' {
            out.push(c);
            i += 1;
            continue;
        }
        i += 1;
        let Some(&e) = line.get(i) else { break };
        out.push(match e {
            b'n' => b'\n',
            b't' => b'\t',
            b'r' => b'\r',
            b'b' => 0x08,
            b'f' => 0x0c,
            other => other,
        });
        i += 1;
    }
    Some(out)
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// One scan answer item: the stored key and its base64 value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanItem {
    /// The stored key.
    pub key: Vec<u8>,
    /// The value in base64.
    pub value_b64: Vec<u8>,
}

/// The scan answer's items: every `{"key":"<key>","value_b64":"<value>"}` pair, in answer order.
///
/// # Errors
///
/// A key that carries no base64 value after it.
pub fn scan_items(answer: &[u8]) -> Result<Vec<ScanItem>, WireError> {
    let mut items = Vec::new();
    let key_marker = b"{\"key\":\"";
    let value_marker = b"\"value_b64\":\"";
    let mut rest = answer;
    while let Some(at) = find(rest, key_marker) {
        rest = &rest[at + key_marker.len()..];
        let Some(end) = rest.iter().position(|&b| b == b'"') else {
            break;
        };
        let key = rest[..end].to_vec();
        rest = &rest[end + 1..];
        let Some(vat) = find(rest, value_marker) else {
            return Err(WireError {
                what: "a scan item carries no value_b64".to_string(),
            });
        };
        rest = &rest[vat + value_marker.len()..];
        let Some(vend) = rest.iter().position(|&b| b == b'"') else {
            return Err(WireError {
                what: "a scan item's value_b64 has no closing quote".to_string(),
            });
        };
        items.push(ScanItem {
            key,
            value_b64: rest[..vend].to_vec(),
        });
        rest = &rest[vend + 1..];
    }
    Ok(items)
}

/// The list answer's keys: every string of `"keys":[...]`, in answer order.
///
/// # Errors
///
/// An answer that carries no keys array.
pub fn list_keys(answer: &[u8]) -> Result<Vec<Vec<u8>>, WireError> {
    let marker = b"\"keys\":[";
    let Some(at) = find(answer, marker) else {
        return Err(WireError {
            what: "the list answer carries no keys array".to_string(),
        });
    };
    // the array alone: a field after it names no key (the key rule refuses a bracket anyway)
    let rest = &answer[at + marker.len()..];
    let end = rest.iter().position(|&b| b == b']').unwrap_or(rest.len());
    let mut rest = &rest[..end];
    let mut keys = Vec::new();
    loop {
        let Some(open) = rest.iter().position(|&b| b == b'"') else {
            break;
        };
        rest = &rest[open + 1..];
        let Some(end) = rest.iter().position(|&b| b == b'"') else {
            return Err(WireError {
                what: "a list key has no closing quote".to_string(),
            });
        };
        keys.push(rest[..end].to_vec());
        rest = &rest[end + 1..];
    }
    Ok(keys)
}

/// One fingerprint answer line: the key and the fingerprint the doorway reported (`absent`
/// kept, as the shell's codec does).
#[must_use]
pub fn fingerprint(line: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let key_marker = b"{\"key\":\"";
    let at = find(line, key_marker)? + key_marker.len();
    let rest = &line[at..];
    let end = rest.iter().position(|&b| b == b'"')?;
    let key = rest[..end].to_vec();
    let fp = json_field(line, "fingerprint")?;
    Some((key, fp))
}

/// One conditioned batch action: the storage wire's put or delete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// A put with the condition the caller read at (`absent` creates only).
    Put {
        /// The key.
        key: Vec<u8>,
        /// The fingerprint the caller read, or `absent`.
        condition: Vec<u8>,
        /// The value's bytes.
        value: Vec<u8>,
    },
    /// A delete with the fingerprint the caller read.
    Delete {
        /// The key.
        key: Vec<u8>,
        /// The fingerprint the caller read.
        condition: Vec<u8>,
    },
}

/// The batch wire the doorway reads: each action's lines, the value base64 encoded.
#[must_use]
pub fn batch_wire(actions: &[Action]) -> Vec<u8> {
    let mut out = Vec::new();
    for action in actions {
        let (op, key, condition) = match action {
            Action::Put { key, condition, .. } | Action::Delete { key, condition } => {
                let op: &[u8] = if matches!(action, Action::Put { .. }) {
                    b"put"
                } else {
                    b"delete"
                };
                (op, key, condition)
            }
        };
        out.extend_from_slice(b"action=");
        out.extend_from_slice(op);
        out.extend_from_slice(b"\nkey=");
        out.extend_from_slice(key);
        out.extend_from_slice(b"\nif-match=");
        out.extend_from_slice(condition);
        out.push(b'\n');
        if let Action::Put { value, .. } = action {
            out.extend_from_slice(b"value_b64=");
            out.extend_from_slice(&b64_encode(value));
            out.push(b'\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trips_every_tail_length() {
        for (raw, encoded) in [
            (&b""[..], &b""[..]),
            (b"f", b"Zg=="),
            (b"fo", b"Zm8="),
            (b"foo", b"Zm9v"),
            (b"foob", b"Zm9vYg=="),
            (b"fooba", b"Zm9vYmE="),
            (b"foobar", b"Zm9vYmFy"),
        ] {
            assert_eq!(b64_encode(raw), encoded.to_vec());
            assert_eq!(b64_decode(encoded).expect("valid"), raw.to_vec());
        }
        let all: Vec<u8> = (0u8..=255).collect();
        assert_eq!(b64_decode(&b64_encode(&all)).expect("valid"), all);
    }

    #[test]
    fn base64_refuses_a_bad_alphabet_and_length() {
        assert!(b64_decode(b"Zm9v!").is_err());
        assert!(b64_decode(b"Z").is_err());
        assert!(b64_decode(b"Zg==Zg==").is_err());
    }

    #[test]
    fn json_field_decodes_the_fixed_escapes_only() {
        let line = br#"{"namespace":"docs","root":"a\"b\\c\td"}"#;
        assert_eq!(json_field(line, "root"), Some(b"a\"b\\c\td".to_vec()));
        assert_eq!(json_field(line, "namespace"), Some(b"docs".to_vec()));
        assert_eq!(json_field(line, "absent"), None);
    }

    #[test]
    fn scan_items_reads_the_scan_answer() {
        let answer = br#"{"namespace":"docs","items":[{"key":"r/a","value_b64":"QQ=="},{"key":"r/b","value_b64":""}]}
"#;
        assert_eq!(
            scan_items(answer).expect("shape"),
            vec![
                ScanItem {
                    key: b"r/a".to_vec(),
                    value_b64: b"QQ==".to_vec()
                },
                ScanItem {
                    key: b"r/b".to_vec(),
                    value_b64: Vec::new()
                }
            ]
        );
    }

    #[test]
    fn list_keys_reads_the_list_answer() {
        let answer = br#"{"keys":["r/a","r/b"]}
"#;
        assert_eq!(
            list_keys(answer).expect("shape"),
            vec![b"r/a".to_vec(), b"r/b".to_vec()]
        );
        assert!(list_keys(b"{}").is_err());
        assert_eq!(
            list_keys(br#"{"keys":["r/a"],"namespace":"docs"}"#).expect("shape"),
            vec![b"r/a".to_vec()]
        );
    }

    #[test]
    fn fingerprint_reads_absent_and_a_hash() {
        assert_eq!(
            fingerprint(br#"{"key":"r/a","fingerprint":"absent"}"#),
            Some((b"r/a".to_vec(), b"absent".to_vec()))
        );
        assert_eq!(
            fingerprint(br#"{"key":"r/a","fingerprint":"abc","value":"x"}"#),
            Some((b"r/a".to_vec(), b"abc".to_vec()))
        );
    }

    #[test]
    fn batch_wire_puts_and_deletes_each_with_its_condition() {
        let wire = batch_wire(&[
            Action::Put {
                key: b"r/a".to_vec(),
                condition: b"absent".to_vec(),
                value: b"hi\n".to_vec(),
            },
            Action::Delete {
                key: b"r/b".to_vec(),
                condition: b"f".to_vec(),
            },
        ]);
        assert_eq!(
            wire,
            b"action=put\nkey=r/a\nif-match=absent\nvalue_b64=aGkK\naction=delete\nkey=r/b\nif-match=f\n"
                .to_vec()
        );
    }

    #[test]
    fn refusal_line_strips_the_doorway_prefix() {
        assert_eq!(
            refusal_line(b"ctx _data: error: the driver 'planted' declares no store family (ERR_DRIVER_NOT_SUPPORTED)\n"),
            Some(b"the driver 'planted' declares no store family (ERR_DRIVER_NOT_SUPPORTED)".to_vec())
        );
        assert_eq!(refusal_line(b"\n"), None);
    }
}
