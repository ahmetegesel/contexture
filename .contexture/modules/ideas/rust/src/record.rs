//! The idea record: the stored record dialect the shared logic reads and writes, parsed
//! leniently for the read views, with the module's embedded idea schema filling static defaults
//! and ordering fields. The four mechanical fields are carried in stored bytes and hidden from
//! every printed view.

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
/// which the shared logic fills at birth.
pub struct Decl {
    pub name: Vec<u8>,
    pub default: Option<Vec<u8>>,
}

/// The four mechanical fields the shared logic fills, in stored order.
pub const MECHANICAL: [&[u8]; 4] = [b"_born", b"_changed", b"_change", b"_version"];

/// Whether a field name is one of the four mechanical names.
pub fn is_mechanical(name: &[u8]) -> bool {
    MECHANICAL.contains(&name)
}

fn name_ok(n: &[u8]) -> bool {
    if is_mechanical(n) {
        return true;
    }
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

/// The ideas container's embedded field schema, in declaration order, with its one static read
/// default: status OPEN. The declaration record `_decl/idea` is the stored authority; these lines
/// keep the module's read view and argument pre-checks without asking the doorway for fields.
pub fn schema() -> Vec<Decl> {
    let d = |name: &[u8], default: Option<&[u8]>| Decl {
        name: name.to_vec(),
        default: default.map(<[u8]>::to_vec),
    };
    vec![
        d(b"what", None),
        d(b"why", None),
        d(b"status", Some(b"OPEN")),
        d(b"dumped", None),
        d(b"picked_by", None),
        d(b"reason", None),
        d(b"note", None),
    ]
}

/// The record read leniently, line by line: a block header opens a block, a two-space line
/// continues it, a `name: "value"` line adds a value, and any other line is ignored. The
/// mechanical names parse beside the declared fields.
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

    /// The stored record's version, defaulting to one when an old record carries no version.
    pub fn version(&self) -> u64 {
        std::str::from_utf8(&self.value(b"_version"))
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|n| *n >= 1)
            .unwrap_or(1)
    }

    /// Replace or add a line field with one value.
    pub fn put_line(&mut self, name: &[u8], value: &[u8]) {
        if let Some(f) = self.fields.iter_mut().find(|f| f.name == name) {
            f.shape = Shape::Line;
            f.values = vec![value.to_vec()];
            f.body.clear();
        } else {
            self.fields.push(Field {
                name: name.to_vec(),
                shape: Shape::Line,
                values: vec![value.to_vec()],
                body: Vec::new(),
            });
        }
    }

    /// Replace or add a block field with its body.
    pub fn put_block(&mut self, name: &[u8], body: &[u8]) {
        if let Some(f) = self.fields.iter_mut().find(|f| f.name == name) {
            f.shape = Shape::Block;
            f.values.clear();
            f.body = body.to_vec();
        } else {
            self.fields.push(Field {
                name: name.to_vec(),
                shape: Shape::Block,
                values: Vec::new(),
                body: body.to_vec(),
            });
        }
    }

    /// Remove one field by name.
    pub fn unset(&mut self, name: &[u8]) {
        self.fields.retain(|f| f.name != name);
    }

    /// The held built-in ref lines in their stored order.
    pub fn ref_values(&self) -> Vec<Vec<u8>> {
        match self.field(b"ref") {
            Some(f) if f.shape == Shape::Line => f.values.clone(),
            _ => Vec::new(),
        }
    }

    /// Replace the built-in ref lines; an empty list removes the field.
    pub fn set_refs(&mut self, refs: &[Vec<u8>]) {
        self.unset(b"ref");
        if !refs.is_empty() {
            self.fields.push(Field {
                name: b"ref".to_vec(),
                shape: Shape::Line,
                values: refs.to_vec(),
                body: Vec::new(),
            });
        }
    }

    /// The record with the declared fields first, the static defaults filled, then every field
    /// the declaration does not name in encounter order; the mechanical fields always hidden.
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
            if !used.contains_key(&f.name) && !is_mechanical(&f.name) {
                out.fields.push(f.clone());
            }
        }
        out
    }

    /// The record as a write carries it: the declared fields present, in schema order, then the
    /// built-in ref lines; the mechanical fields are filled by the shared logic and never sent.
    pub fn ordered_present(&self, decl: &[Decl]) -> Record {
        let mut out = Record::default();
        for d in decl {
            if let Some(f) = self.field(&d.name) {
                out.fields.push(f.clone());
            }
        }
        if let Some(f) = self.field(b"ref") {
            out.fields.push(f.clone());
        }
        out
    }

    /// The record as stored or printed: a block header with its indented body, each line field's
    /// value on its own line; the mechanical fields hidden.
    pub fn emit(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for f in &self.fields {
            if is_mechanical(&f.name) {
                continue;
            }
            match f.shape {
                Shape::Block => {
                    out.extend_from_slice(&f.name);
                    out.extend_from_slice(b" ::\n");
                    if f.body.is_empty() {
                        continue;
                    }
                    let body = f.body.strip_suffix(b"\n").unwrap_or(f.body.as_slice());
                    for line in body.split(|&c| c == b'\n') {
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
    /// block its body string, every other field a string; the mechanical fields hidden.
    pub fn json(&self, lists: &[&[u8]]) -> Vec<u8> {
        let mut out = b"{".to_vec();
        let mut first = true;
        for f in &self.fields {
            if is_mechanical(&f.name) {
                continue;
            }
            if !first {
                out.push(b',');
            }
            first = false;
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

    /// One text line: the id, then each line field and its values, block fields and the
    /// mechanical fields left out.
    pub fn text(&self, id: &[u8]) -> Vec<u8> {
        let mut out = id.to_vec();
        for f in &self.fields {
            if f.shape == Shape::Block || is_mechanical(&f.name) {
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
    fn reads_a_block_with_a_blank_line_a_list_and_mechanical_fields() {
        let rec = parse(b"what ::\n  a\n  \n  b\nstatus: \"OPEN\"\nref: \"x\"\nref: \"y\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_version: \"2\"\n");
        assert_eq!(rec.value(b"what"), b"a\n\nb".to_vec());
        assert_eq!(rec.field(b"ref").map(|f| f.values.len()), Some(2));
        assert_eq!(rec.version(), 2);
        assert_eq!(
            rec.emit(),
            b"what ::\n  a\n  \n  b\nstatus: \"OPEN\"\nref: \"x\"\nref: \"y\"\n"
        );
    }

    #[test]
    fn fills_the_embedded_schema_defaults_in_its_order_and_hides_mechanical() {
        let d = schema();
        let rec = parse(b"note ::\n  n\nwhat ::\n  w\n_born: \"t\"\nref: \"a\"\n");
        let eff = rec.effective(&d);
        assert_eq!(
            eff.emit(),
            b"what ::\n  w\nstatus: \"OPEN\"\nnote ::\n  n\nref: \"a\"\n"
        );
    }

    #[test]
    fn ordered_present_carries_declared_fields_and_refs_only() {
        let d = schema();
        let rec = parse(b"ref: \"a\"\nstatus: \"PICKED\"\nwhat ::\n  w\n_born: \"t\"\n");
        assert_eq!(
            rec.ordered_present(&d).emit(),
            b"what ::\n  w\nstatus: \"PICKED\"\nref: \"a\"\n"
        );
    }
}
