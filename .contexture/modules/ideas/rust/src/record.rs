//! The idea record: the unit record dialect the storage layer writes, read as the shell
//! module's idea.awk read it (a line field, a list, a block), with the declaration's static
//! defaults filled for the read views, the store's JSON object, and the list's text line.

use crate::text::{esc, jesc, unesc};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Line,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: Vec<u8>,
    pub shape: Shape,
    pub values: Vec<Vec<u8>>,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub fields: Vec<Field>,
}

/// A declared field: its name and the static default a read fills, never the word `today`,
/// which the storage layer writes at a create.
pub struct Decl {
    pub name: Vec<u8>,
    pub default: Option<Vec<u8>>,
}

fn name_ok(n: &[u8]) -> bool {
    match n.first() {
        Some(c) if c.is_ascii_lowercase() => n
            .iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-'),
        _ => false,
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// The field lines as the doorway answers them (`<name>: <spec>`), the declaration's order and
/// static defaults.
pub fn decl(lines: &[Vec<u8>]) -> Vec<Decl> {
    let mut out = Vec::new();
    for line in lines {
        let Some(p) = line.iter().position(|&c| c == b':') else {
            continue;
        };
        if p < 1 {
            continue;
        }
        let name = line[..p].to_vec();
        if !name_ok(&name) {
            continue;
        }
        let mut default = None;
        if let Some(d) = find(line, b" default ") {
            let v = &line[d + 9..];
            if v != b"today" {
                default = Some(v.to_vec());
            }
        }
        out.push(Decl { name, default });
    }
    out
}

/// The record read leniently, line by line, as idea.awk reads it: a block header opens a block,
/// a two-space line continues it, a `name: "value"` line adds a value, and any other line is
/// ignored.
///
/// The named limits against idea.awk: a stored field line's name is read as whatever stands
/// before the colon, so a malformed name is kept rather than refused, and a quoted value with no
/// closing quote is read to the line's end. Both are unreachable through the verbs, which
/// validate before writing; a hand-edited file reads leniently instead of refusing.
pub fn parse(text: &[u8]) -> Record {
    let mut rec = Record::default();
    let mut cur: Option<usize> = None;
    let mut body_lines: Vec<usize> = Vec::new();
    let mut lines: Vec<&[u8]> = text.split(|&c| c == b'\n').collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    for raw in lines {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if let Some(k) = cur {
            if line.starts_with(b"  ") {
                let f = &mut rec.fields[k];
                if body_lines[k] > 0 {
                    f.body.push(b'\n');
                }
                f.body.extend_from_slice(&line[2..]);
                body_lines[k] += 1;
                continue;
            }
        }
        cur = None;
        if let Some(name) = line.strip_suffix(b" ::") {
            if name_ok(name) {
                if let Some(k) = rec.fields.iter().position(|f| f.name == name) {
                    cur = Some(k);
                    continue;
                }
                rec.fields.push(Field {
                    name: name.to_vec(),
                    shape: Shape::Block,
                    values: Vec::new(),
                    body: Vec::new(),
                });
                body_lines.push(0);
                cur = Some(rec.fields.len() - 1);
                continue;
            }
        }
        let Some(p) = find(line, b": \"") else {
            continue;
        };
        if p == 0 || !name_ok(&line[..p]) {
            continue;
        }
        let rest = &line[p + 3..];
        let value = rest.strip_suffix(b"\"").unwrap_or(rest);
        let value = unesc(value);
        if let Some(k) = rec.fields.iter().position(|f| f.name == line[..p]) {
            if rec.fields[k].shape == Shape::Line {
                rec.fields[k].values.push(value);
            }
        } else {
            rec.fields.push(Field {
                name: line[..p].to_vec(),
                shape: Shape::Line,
                values: vec![value],
                body: Vec::new(),
            });
            body_lines.push(0);
        }
    }
    rec
}

impl Record {
    pub fn field(&self, name: &[u8]) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name)
    }

    /// The field's one value: a block's body or a line field's first value.
    pub fn value(&self, name: &[u8]) -> Vec<u8> {
        match self.field(name) {
            Some(f) if f.shape == Shape::Block => f.body.clone(),
            Some(f) => f.values.first().cloned().unwrap_or_default(),
            None => Vec::new(),
        }
    }

    /// The record with the declared fields first, the static defaults filled, then every field
    /// the declaration does not name in encounter order.
    pub fn effective(&self, decl: &[Decl]) -> Record {
        let mut out = Record::default();
        let mut used = HashMap::new();
        for d in decl {
            if let Some(f) = self.field(&d.name) {
                used.insert(d.name.clone(), ());
                out.fields.push(f.clone());
            } else if let Some(v) = &d.default {
                used.insert(d.name.clone(), ());
                out.fields.push(Field {
                    name: d.name.clone(),
                    shape: Shape::Line,
                    values: vec![v.clone()],
                    body: Vec::new(),
                });
            }
        }
        for f in &self.fields {
            if !used.contains_key(&f.name) {
                out.fields.push(f.clone());
            }
        }
        out
    }

    /// The record as the store writes it: a block header with its indented body, each line
    /// field's value on its own line.
    pub fn emit(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for f in &self.fields {
            match f.shape {
                Shape::Block => {
                    out.extend_from_slice(&f.name);
                    out.extend_from_slice(b" ::\n");
                    if f.body.is_empty() {
                        continue;
                    }
                    for line in f.body.split(|&c| c == b'\n') {
                        out.extend_from_slice(b"  ");
                        out.extend_from_slice(line);
                        out.push(b'\n');
                    }
                }
                Shape::Line => {
                    for v in &f.values {
                        out.extend_from_slice(&f.name);
                        out.extend_from_slice(b": \"");
                        out.extend_from_slice(&esc(v));
                        out.extend_from_slice(b"\"\n");
                    }
                }
            }
        }
        out
    }

    /// The record as one JSON object: named fields always lists, a repeated field a list, a
    /// block its body string, every other field a string.
    pub fn json(&self, lists: &[&[u8]]) -> Vec<u8> {
        let mut out = b"{".to_vec();
        for (i, f) in self.fields.iter().enumerate() {
            if i > 0 {
                out.push(b',');
            }
            out.extend_from_slice(&jesc(&f.name));
            out.push(b':');
            match f.shape {
                Shape::Block => out.extend_from_slice(&jesc(&f.body)),
                Shape::Line if lists.contains(&f.name.as_slice()) || f.values.len() > 1 => {
                    out.push(b'[');
                    for (j, v) in f.values.iter().enumerate() {
                        if j > 0 {
                            out.push(b',');
                        }
                        out.extend_from_slice(&jesc(v));
                    }
                    out.push(b']');
                }
                Shape::Line => {
                    let v = f.values.first().map_or(b"".as_slice(), |v| v.as_slice());
                    out.extend_from_slice(&jesc(v));
                }
            }
        }
        out.push(b'}');
        out
    }

    /// One text line: the id, then each line field and its values, block fields left out.
    pub fn text(&self, id: &[u8]) -> Vec<u8> {
        let mut out = id.to_vec();
        for f in &self.fields {
            if f.shape == Shape::Block {
                continue;
            }
            out.extend_from_slice(b" | ");
            out.extend_from_slice(&f.name);
            out.extend_from_slice(b": ");
            for (i, v) in f.values.iter().enumerate() {
                if i > 0 {
                    out.extend_from_slice(b", ");
                }
                out.extend_from_slice(v);
            }
        }
        out.push(b'\n');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_block_with_a_blank_line_and_a_list() {
        let rec = parse(b"what ::\n  a\n  \n  b\nstatus: \"OPEN\"\nref: \"x\"\nref: \"y\"\n");
        assert_eq!(rec.value(b"what"), b"a\n\nb".to_vec());
        assert_eq!(rec.field(b"ref").map(|f| f.values.len()), Some(2));
        assert_eq!(
            rec.emit(),
            b"what ::\n  a\n  \n  b\nstatus: \"OPEN\"\nref: \"x\"\nref: \"y\"\n"
        );
    }

    #[test]
    fn fills_the_declaration_defaults_in_its_order() {
        let d = decl(&[
            b"what: required block".to_vec(),
            b"why: optional block".to_vec(),
            b"status: optional line one-of OPEN|PICKED|DROPPED default OPEN".to_vec(),
            b"dumped: optional line default today".to_vec(),
        ]);
        let rec = parse(b"note ::\n  n\nwhat ::\n  w\nref: \"a\"\n");
        let eff = rec.effective(&d);
        assert_eq!(
            eff.emit(),
            b"what ::\n  w\nstatus: \"OPEN\"\nnote ::\n  n\nref: \"a\"\n"
        );
    }
}
