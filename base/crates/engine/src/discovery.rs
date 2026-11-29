//! Module discovery as the shell engine reads it: the module manifest's grammar (its private
//! reader ctx _module), the builtin and reserved name sets (ctx _builtin, ctx _reserved), and
//! the module name rule.

use ctx_storage::sys::{is_file, names, path_of, q};

/// The manifest's fields: the summary, the version (empty when absent), and the description
/// block, each of its lines ending with a newline.
pub struct Manifest {
    pub summary: Vec<u8>,
    pub version: Vec<u8>,
    pub description: Vec<u8>,
}

/// A byte of the C locale's [[:space:]] class.
pub fn space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// The bytes with their leading and trailing [[:space:]] run removed.
pub fn trim(b: &[u8]) -> &[u8] {
    let s = b.iter().position(|&c| !space(c)).unwrap_or(b.len());
    let e = b.iter().rposition(|&c| !space(c)).map_or(s, |i| i + 1);
    &b[s..e]
}

/// The lines a shell's `while IFS= read -r line || [ -n "$line" ]` reads: split at newlines, a
/// last line without one still read, NUL bytes dropped.
pub fn sh_lines(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut lines: Vec<Vec<u8>> = bytes.split(|&c| c == b'\n').map(|l| l.iter().copied().filter(|&c| c != 0).collect()).collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines
}

/// module_file_parse: the manifest's fields, or the reader's refusal (the text after
/// 'module-file: error: '). A line's carriage return before its newline reads as its LF twin.
pub fn manifest(file: &[u8]) -> Result<Manifest, Vec<u8>> {
    if !is_file(file) {
        return Err(q(&[b"no module file at ", file]));
    }
    match std::fs::read(path_of(file)) {
        Ok(b) => parse_manifest(&b),
        Err(_) => Err(q(&[b"the module file cannot be read: ", file])),
    }
}

fn parse_manifest(bytes: &[u8]) -> Result<Manifest, Vec<u8>> {
    let mut m = Manifest { summary: Vec::new(), version: Vec::new(), description: Vec::new() };
    let (mut seen_summary, mut seen_version, mut seen_desc) = (false, false, false);
    for (i, raw) in sh_lines(bytes).iter().enumerate() {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        let at = |what: &[u8]| q(&[b"line ", (i + 1).to_string().as_bytes(), b": ", what]);
        if seen_desc {
            match line {
                b"#" => m.description.push(b'\n'),
                l if l.starts_with(b"# ") => {
                    m.description.extend_from_slice(&l[2..]);
                    m.description.push(b'\n');
                }
                _ => return Err(at(b"the description block takes only # lines to the end of the file")),
            }
            continue;
        }
        if line.first().is_some_and(|&c| space(c)) {
            if line.iter().any(|&c| !space(c)) {
                return Err(at(b"not a # header line"));
            }
            continue;
        }
        if line.is_empty() || line == b"#" {
            continue;
        }
        if let Some(v) = line.strip_prefix(b"# summary: ") {
            if seen_summary {
                return Err(at(b"duplicate # summary:"));
            }
            let v = trim(v);
            if v.is_empty() {
                return Err(at(b"the summary is empty"));
            }
            m.summary = v.to_vec();
            seen_summary = true;
        } else if line == b"# summary:" {
            return Err(at(b"the summary is empty"));
        } else if let Some(v) = line.strip_prefix(b"# version: ") {
            if seen_version {
                return Err(at(b"duplicate # version:"));
            }
            let v = trim(v);
            if v.is_empty() || !v.iter().all(|&c| c.is_ascii_alphanumeric() || b"._+-".contains(&c)) {
                return Err(at(&q(&[b"malformed version '", v, b"' (one token of letters, digits, dot, underscore, plus, or hyphen)"])));
            }
            m.version = v.to_vec();
            seen_version = true;
        } else if line == b"# version:" {
            return Err(at(b"the version is empty"));
        } else if line.starts_with(b"# requires:") {
            return Err(at(b"requires is reserved and refused"));
        } else if line == b"# description:" {
            if seen_desc {
                return Err(at(b"duplicate # description:"));
            }
            seen_desc = true;
        } else if line.starts_with(b"# description: ") {
            return Err(at(b"the description marker carries no value"));
        } else if [&b"# summary:"[..], b"# version:", b"# description:"].iter().any(|p| line.starts_with(p)) {
            return Err(at(b"malformed field line (expected '# <field>: <value>')"));
        } else if let Some(key) = line.strip_prefix(b"# ") {
            if key.first().is_some_and(u8::is_ascii_alphabetic) {
                if let Some(colon) = key.iter().position(|&c| c == b':') {
                    let k = &key[..colon];
                    if k.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') {
                        return Err(at(&q(&[b"unknown field '", k, b"'"])));
                    }
                }
            }
        } else {
            return Err(at(b"not a # header line"));
        }
    }
    if !seen_summary {
        return Err(b"the module file carries no # summary: line".to_vec());
    }
    Ok(m)
}

/// is_builtin: the shipped builtin modules.
pub fn is_builtin(name: &[u8]) -> bool {
    matches!(name, b"unit" | b"run" | b"lane" | b"rhythm" | b"store")
}

/// module_name_ok: lowercase letters, digits, dot, underscore, and dash, starting with a
/// letter or digit.
pub fn name_ok(name: &[u8]) -> bool {
    let word = |c: &u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    name.first().is_some_and(word) && name.iter().all(|c| word(c) || b"._-".contains(c))
}

/// The engine's reserved names: the static list, help, and the unit module's verbs (the
/// scripts carrying a summary line in their leading header block).
pub struct Reserved {
    unit_verbs: Vec<Vec<u8>>,
}

impl Reserved {
    /// load_unit_verbs over the drawer's unit scripts.
    pub fn load(drawer: &[u8]) -> Reserved {
        let sd = q(&[drawer, b"/modules/unit/scripts"]);
        let unit_verbs = names(&sd)
            .unwrap_or_default()
            .into_iter()
            .filter(|n| n.first() != Some(&b'.') && !n.iter().any(|&c| space(c)))
            .filter(|n| {
                let f = q(&[&sd, b"/", n]);
                is_file(&f) && std::fs::read(path_of(&f)).is_ok_and(|b| summary_verb(&b))
            })
            .collect();
        Reserved { unit_verbs }
    }

    /// is_reserved
    pub fn has(&self, name: &[u8]) -> bool {
        const STATIC: &[&[u8]] = &[
            b"refresh", b"run", b"hooks", b"compose", b"package", b"search", b"config", b"append", b"amend", b"query", b"flip", b"drop", b"next",
            b"resolve", b"help",
        ];
        STATIC.contains(&name) || self.unit_verbs.iter().any(|v| v == name)
    }

    /// One of the unit module's verbs.
    pub fn has_unit_verb(&self, name: &[u8]) -> bool {
        self.unit_verbs.iter().any(|v| v == name)
    }
}

/// summary_files' test of one script: its leading header block (the lines before the first
/// one that is neither a comment nor blank) opens a '# summary: ' line whose value is not
/// blank; only the first such line counts.
pub(crate) fn summary_verb(bytes: &[u8]) -> bool {
    let mut lines: Vec<&[u8]> = bytes.split(|&c| c == b'\n').collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    for l in lines {
        if !l.starts_with(b"#") && l.iter().any(|&c| !space(c)) {
            return false;
        }
        if let Some(v) = l.strip_prefix(b"# summary: ") {
            return !trim(v).is_empty();
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{name_ok, parse_manifest, summary_verb};

    fn refusal(b: &[u8]) -> String {
        String::from_utf8(parse_manifest(b).err().unwrap()).unwrap()
    }

    #[test]
    fn reads_the_fields_and_refuses_as_the_shell_reader() {
        let m = parse_manifest(b"# summary:  the s \r\n# version: 1.2.3\r\n#\n# description:\n# One.\n#\n# Two.\n").unwrap();
        assert_eq!(m.summary, b"the s");
        assert_eq!(m.version, b"1.2.3");
        assert_eq!(m.description, b"One.\n\nTwo.\n");
        assert_eq!(refusal(b"# summary: a\n# requires: x\n"), "line 2: requires is reserved and refused");
        assert_eq!(refusal(b"# summary: a\n# owner: x\n"), "line 2: unknown field 'owner'");
        assert_eq!(refusal(b"# summary: a\n# note: two words: ok\n# a b: c\n"), "line 2: unknown field 'note'");
        assert!(parse_manifest(b"# summary: a\n# a b: c\n").is_ok());
        assert_eq!(refusal(b"# summary:x\n"), "line 1: malformed field line (expected '# <field>: <value>')");
        assert_eq!(refusal(b"# version: 1\n"), "the module file carries no # summary: line");
        assert_eq!(refusal(b"# summary: a\n# version: 1 2\n"), "line 2: malformed version '1 2' (one token of letters, digits, dot, underscore, plus, or hyphen)");
        assert_eq!(refusal(b"# summary: a\n  # x\n"), "line 2: not a # header line");
        assert_eq!(refusal(b"# summary: a\n# description:\n\n"), "line 3: the description block takes only # lines to the end of the file");
        assert_eq!(refusal(b"# summary: a\n# description: x\n"), "line 2: the description marker carries no value");
        assert_eq!(refusal(b"#!/bin/sh\n"), "line 1: not a # header line");
        assert!(parse_manifest(b"\t \n# summary: a").is_ok());
    }

    #[test]
    fn names_and_summary_lines() {
        assert!(name_ok(b"a.b_c-1"));
        assert!(!name_ok(b"_hooks") && !name_ok(b"A") && !name_ok(b"") && !name_ok(b"a b"));
        assert!(summary_verb(b"#!/bin/sh\n# summary: list units\r\nbody\n"));
        assert!(!summary_verb(b"#!/bin/sh\nbody\n# summary: late\n"));
        assert!(!summary_verb(b"# summary: \n# summary: second\n"));
        assert!(summary_verb(b"\n   \n# summary: x"));
    }
}
