//! The `filter-rules/<name>` file a manifest filter names: the command pattern it claims, the
//! stream signature it claims, whether the command's stderr joins the stream, whether a
//! marker-less reduction is layout, and whether it is the fallback.

use ctx_storage::sys::{path_of, q};

#[derive(Default)]
pub struct Rules {
    pub command: Vec<u8>,
    pub signature: Vec<u8>,
    pub merged: bool,
    pub format_only: bool,
    pub default: bool,
}

fn at(n: usize, what: &[u8]) -> Vec<u8> {
    q(&[b"line ", n.to_string().as_bytes(), b": ", what])
}

/// The rules file's directives, read from disk (an unreadable file reads as empty).
///
/// # Errors
///
/// The refusal's message bytes from [`parse`].
pub fn read(file: &[u8]) -> Result<Rules, Vec<u8>> {
    parse(&std::fs::read(path_of(file)).unwrap_or_default())
}

/// The rules file's directives, or the refusal's message.
///
/// # Errors
///
/// The refusal's message bytes: a malformed directive or a duplicate.
pub fn parse(bytes: &[u8]) -> Result<Rules, Vec<u8>> {
    let mut r = Rules::default();
    let mut seen: Vec<&[u8]> = Vec::new();
    for (i, raw) in bytes.split(|&c| c == b'\n').enumerate() {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if line.iter().all(|&c| c == b' ' || c == b'\t') || line.is_empty() {
            continue;
        }
        let Some(colon) = line.iter().position(|&c| c == b':') else {
            return Err(at(i + 1, b"not a <field>: <value> line"));
        };
        let (key, rest) = (&line[..colon], &line[colon + 1..]);
        let value = rest.strip_prefix(b" ").unwrap_or(rest);
        let value = value.strip_suffix(b" ").unwrap_or(value);
        if seen.contains(&key) {
            return Err(at(i + 1, &q(&[b"duplicate ", key])));
        }
        match key {
            b"command" => r.command = value.to_vec(),
            b"match" => r.signature = value.to_vec(),
            b"stream" => {
                if value != b"merged" {
                    return Err(at(i + 1, b"the stream line takes the word merged"));
                }
                r.merged = true;
            }
            b"format-only" => r.format_only = true,
            b"default" => match value {
                b"true" => r.default = true,
                b"false" => r.default = false,
                _ => return Err(at(i + 1, b"the default line takes true or false")),
            },
            _ => return Err(at(i + 1, &q(&[b"unknown field '", key, b"'"]))),
        }
        seen.push(key);
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::parse;

    fn refusal(b: &[u8]) -> String {
        String::from_utf8(parse(b).err().unwrap()).unwrap()
    }

    #[test]
    fn reads_lf_and_crlf_rules_alike() {
        let lf = b"command: ^perl( |$)\nmatch: ^perl -e\nstream: merged\nformat-only: layout\ndefault: true\n";
        let mut crlf = Vec::with_capacity(lf.len() + 5);
        for &c in lf {
            if c == b'\n' {
                crlf.push(b'\r');
            }
            crlf.push(c);
        }
        let a = parse(lf).unwrap();
        let b = parse(&crlf).unwrap();
        assert_eq!(a.command, b.command);
        assert_eq!(a.signature, b.signature);
        assert_eq!(a.merged, b.merged);
        assert_eq!(a.format_only, b.format_only);
        assert_eq!(a.default, b.default);
        let bad = b"command: a\ncommand: b\n";
        let mut bad_crlf = Vec::new();
        for &c in bad {
            if c == b'\n' {
                bad_crlf.push(b'\r');
            }
            bad_crlf.push(c);
        }
        assert_eq!(parse(bad).err(), parse(&bad_crlf).err());
    }

    #[test]
    fn reads_the_rules_and_refuses_bad_lines() {
        let r = parse(b"command: ^git diff$\r\nmatch: ^diff --git\nstream: merged\nformat-only: layout\ndefault: true\n").unwrap();
        assert_eq!(r.command, b"^git diff$");
        assert_eq!(r.signature, b"^diff --git");
        assert!(r.merged && r.format_only && r.default);
        assert_eq!(
            refusal(b"stream: split\n"),
            "line 1: the stream line takes the word merged"
        );
        assert_eq!(
            refusal(b"default: yes\n"),
            "line 1: the default line takes true or false"
        );
        assert_eq!(refusal(b"other: x\n"), "line 1: unknown field 'other'");
        assert_eq!(
            refusal(b"command: a\ncommand: b\n"),
            "line 2: duplicate command"
        );
        assert_eq!(
            refusal(b"no colon\n"),
            "line 1: not a <field>: <value> line"
        );
        assert!(parse(b"# a comment is not a key\n").is_err());
    }
}
