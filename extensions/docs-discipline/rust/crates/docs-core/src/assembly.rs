//! Printing a doc from its record and its pieces: the blocks in the grammar's block order,
//! the entries of a block by record name ascending (layers and stages by their order field,
//! provisional), the header fields in the grammar's header order, canonical field rendering,
//! one blank line between blocks, and one closing newline. No skeleton, position, comment,
//! blank line, author order, or final newline is stored; the printed bytes are assembled here.

use std::fmt;

use crate::grammar::{FieldSchema, Grammar};
use crate::records::{FieldValue, Validated};

/// Why a doc could not be assembled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssemblyError {
    /// One line naming what failed.
    pub message: String,
}

impl fmt::Display for AssemblyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for AssemblyError {}

fn fail<T>(message: impl Into<String>) -> Result<T, AssemblyError> {
    Err(AssemblyError {
        message: message.into(),
    })
}

/// One piece record of a doc: its container, record name, and validated record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceRecord {
    /// The container name: `member_source`, `rule`, or one of the 21 list-block containers.
    pub container: String,
    /// The record's name, the entry sort's primary key.
    pub record_name: String,
    /// The record checked against its declaration.
    pub record: Validated,
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn word_bare(value: &str) -> bool {
    !value.is_empty()
        && value.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(byte, b'.' | b'_' | b'/' | b'*' | b'@' | b'+' | b'-')
        })
}

fn spaces(count: usize) -> String {
    " ".repeat(count)
}

fn render_value(ty: &str, value: &FieldValue) -> Result<String, AssemblyError> {
    match value {
        FieldValue::List(items) => {
            if ty != "list" {
                return fail(format!("a {ty} field is stored as a list"));
            }
            Ok(format!("[{}]", items.join(", ")))
        }
        FieldValue::Block(body) => {
            if ty != "text" && ty != "bare" {
                return fail(format!("a {ty} field is stored as a block"));
            }
            Ok(body.clone())
        }
        FieldValue::Line(text_value) => {
            if ty == "list" {
                return fail("a list field is stored as a line value");
            }
            if ty != "text" && text_value.contains('\n') {
                return fail(format!("a {ty} field carries a newline"));
            }
            Ok(text_value.clone())
        }
    }
}

/// Render one field line at an indent, with a block scalar body at `body_indent`; the head
/// prefix `  - ` is used for a list entry's first field.
fn render_field(
    out: &mut String,
    indent: usize,
    prefix: &str,
    name: &str,
    ty: &str,
    value: &FieldValue,
    body_indent: usize,
) -> Result<(), AssemblyError> {
    let raw = render_value(ty, value)?;
    if ty == "bare" {
        out.push_str(&spaces(indent));
        out.push_str(prefix);
        out.push('"');
        out.push_str(&raw);
        out.push('"');
        out.push('\n');
        return Ok(());
    }
    out.push_str(&spaces(indent));
    out.push_str(prefix);
    out.push_str(name);
    if ty == "list" {
        out.push_str(": ");
        out.push_str(&raw);
        out.push('\n');
        return Ok(());
    }
    if ty == "text" {
        if raw.contains('\n') {
            out.push_str(" ::\n");
            for line in raw.split('\n') {
                if !line.is_empty() {
                    out.push_str(&spaces(body_indent));
                    out.push_str(line);
                }
                out.push('\n');
            }
            return Ok(());
        }
        out.push_str(": \"");
        out.push_str(&raw);
        out.push_str("\"\n");
        return Ok(());
    }
    if ty == "word" && !word_bare(&raw) {
        out.push_str(": \"");
        out.push_str(&raw);
        out.push_str("\"\n");
        return Ok(());
    }
    out.push_str(": ");
    out.push_str(&raw);
    out.push('\n');
    Ok(())
}

fn render_declared_fields(
    out: &mut String,
    indent: usize,
    schema_fields: &[&FieldSchema],
    record: &Validated,
    skip: &[&str],
) -> Result<(), AssemblyError> {
    let body_indent = indent + 2;
    for schema in schema_fields {
        let name = text(&schema.name);
        if skip.contains(&name.as_str()) {
            continue;
        }
        let Some(value) = record.field(&name) else {
            continue;
        };
        render_field(
            out,
            indent,
            "",
            &name,
            &text(&schema.ty),
            value,
            body_indent,
        )?;
    }
    Ok(())
}

fn render_doc_header(
    out: &mut String,
    doc: &Validated,
    grammar: &Grammar,
) -> Result<(), AssemblyError> {
    let kind = doc.line("kind");
    let slug = doc.line("slug");
    if kind.is_empty() || slug.is_empty() {
        return fail("the doc record carries no kind or slug");
    }
    if !grammar.kinds.iter().any(|k| k == kind.as_bytes()) {
        return fail(format!("unknown doc kind '{kind}'"));
    }
    if doc.line("repo").is_empty() {
        return fail("the doc record carries no repo");
    }
    out.push_str("@doc ");
    out.push_str(kind);
    out.push(' ');
    out.push_str(slug);
    out.push('\n');
    for header in &grammar.header {
        let name = text(&header.name);
        let Some(value) = doc.field(&name) else {
            continue;
        };
        render_field(out, 2, "", &name, &text(&header.ty), value, 4)?;
    }
    Ok(())
}

fn fields_of<'a>(grammar: &'a Grammar, block: &str) -> Vec<&'a FieldSchema> {
    grammar
        .fields
        .iter()
        .filter(|f| f.block == block.as_bytes())
        .collect()
}

fn sort_entries<'a>(pieces: &[&'a PieceRecord], container: &str) -> Vec<&'a PieceRecord> {
    let mut sorted = pieces.to_vec();
    if container == "layers" || container == "stages" {
        sorted.sort_by(|a, b| {
            let order_a = a.record.line("order").parse::<i64>().unwrap_or(i64::MAX);
            let order_b = b.record.line("order").parse::<i64>().unwrap_or(i64::MAX);
            order_a
                .cmp(&order_b)
                .then_with(|| a.record_name.cmp(&b.record_name))
        });
    } else {
        sorted.sort_by(|a, b| a.record_name.cmp(&b.record_name));
    }
    sorted
}

fn render_map_block(
    out: &mut String,
    block: &str,
    schema_fields: &[&FieldSchema],
    piece: &PieceRecord,
) -> Result<(), AssemblyError> {
    if block == "rule" {
        let id = piece.record.line("id");
        if id.is_empty() {
            return fail(format!("rule record '{}' carries no id", piece.record_name));
        }
        out.push_str("@rule ");
        out.push_str(id);
        out.push('\n');
        render_declared_fields(out, 2, schema_fields, &piece.record, &["id"])?;
    } else {
        out.push('@');
        out.push_str(block);
        out.push('\n');
        render_declared_fields(out, 2, schema_fields, &piece.record, &[])?;
    }
    Ok(())
}

fn render_list_block(
    out: &mut String,
    block: &str,
    schema_fields: &[&FieldSchema],
    pieces: &[&PieceRecord],
) -> Result<(), AssemblyError> {
    out.push('@');
    out.push_str(block);
    out.push('\n');
    let first = schema_fields
        .first()
        .map(|f| text(&f.name))
        .unwrap_or_default();
    for piece in pieces {
        let head_schema = schema_fields
            .iter()
            .find(|f| text(&f.name) == first)
            .copied();
        let head_present = piece.record.field(&first).is_some();
        if head_present {
            if let Some(schema) = head_schema {
                if let Some(value) = piece.record.field(&first) {
                    render_field(out, 2, "- ", &first, &text(&schema.ty), value, 6)?;
                }
            }
        }
        for schema in schema_fields {
            let name = text(&schema.name);
            if name == first {
                continue;
            }
            let Some(value) = piece.record.field(&name) else {
                continue;
            };
            render_field(out, 4, "", &name, &text(&schema.ty), value, 6)?;
        }
    }
    Ok(())
}

/// Print one doc from its validated `doc` record and its validated piece records.
///
/// # Errors
///
/// A missing kind, slug, or repo; an unknown kind; a piece whose container is not a grammar
/// block; a field whose stored shape cannot render as its grammar type; or a rule record
/// without its id.
pub fn print_doc(
    doc: &Validated,
    pieces: &[PieceRecord],
    grammar: &Grammar,
) -> Result<String, AssemblyError> {
    let mut out = String::new();
    render_doc_header(&mut out, doc, grammar)?;
    let mut block_order: Vec<usize> = (0..grammar.blocks.len()).collect();
    block_order.sort_by_key(|&i| {
        grammar
            .blocks
            .get(i)
            .and_then(|b| b.order)
            .unwrap_or(u32::MAX)
    });
    for index in block_order {
        let Some(schema) = grammar.blocks.get(index) else {
            continue;
        };
        let block = text(&schema.name);
        let matching: Vec<&PieceRecord> = pieces
            .iter()
            .filter(|piece| piece.container == block)
            .collect();
        if matching.is_empty() {
            continue;
        }
        let schema_fields = fields_of(grammar, &block);
        let mut rendered = String::new();
        if schema.shape == b"map" {
            let mut ordered = matching;
            ordered.sort_by(|a, b| a.record_name.cmp(&b.record_name));
            let mut first = true;
            for piece in ordered {
                if !first {
                    rendered.push('\n');
                }
                first = false;
                render_map_block(&mut rendered, &block, &schema_fields, piece)?;
            }
        } else {
            let ordered = sort_entries(&matching, &block);
            render_list_block(&mut rendered, &block, &schema_fields, &ordered)?;
        }
        out.push('\n');
        out.push_str(&rendered);
    }
    for piece in pieces {
        if !grammar
            .blocks
            .iter()
            .any(|b| b.name == piece.container.as_bytes())
        {
            return fail(format!(
                "piece container '{}' is unknown to the grammar",
                piece.container
            ));
        }
    }
    Ok(out)
}

fn value_text_lenient(value: &FieldValue) -> String {
    match value {
        FieldValue::List(items) => format!("[{}]", items.join(", ")),
        FieldValue::Block(body) => body.clone(),
        FieldValue::Line(text_value) => text_value.clone(),
    }
}

fn render_field_lenient(
    out: &mut String,
    indent: usize,
    prefix: &str,
    name: &str,
    ty: &str,
    value: &FieldValue,
    body_indent: usize,
) {
    let raw = value_text_lenient(value);
    match value {
        FieldValue::Block(body) => {
            out.push_str(&spaces(indent));
            out.push_str(prefix);
            out.push_str(name);
            out.push_str(" ::\n");
            if !body.is_empty() {
                for line in body.split('\n') {
                    if !line.is_empty() {
                        out.push_str(&spaces(body_indent));
                        out.push_str(line);
                    }
                    out.push('\n');
                }
            }
        }
        FieldValue::List(items) => {
            out.push_str(&spaces(indent));
            out.push_str(prefix);
            out.push_str(name);
            out.push_str(": [");
            out.push_str(&items.join(", "));
            out.push_str("]\n");
        }
        FieldValue::Line(_) => {
            if ty == "bare" {
                out.push_str(&spaces(indent));
                out.push_str(prefix);
                out.push('"');
                out.push_str(&raw);
                out.push('"');
                out.push('\n');
            } else if ty == "text" || (ty == "word" && !word_bare(&raw)) {
                out.push_str(&spaces(indent));
                out.push_str(prefix);
                out.push_str(name);
                out.push_str(": \"");
                out.push_str(&raw);
                out.push_str("\"\n");
            } else {
                out.push_str(&spaces(indent));
                out.push_str(prefix);
                out.push_str(name);
                out.push_str(": ");
                out.push_str(&raw);
                out.push('\n');
            }
        }
    }
}

fn render_declared_fields_lenient(
    out: &mut String,
    indent: usize,
    schema_fields: &[&FieldSchema],
    record: &Validated,
    skip: &[&str],
) {
    let body_indent = indent + 2;
    for schema in schema_fields {
        let name = text(&schema.name);
        if skip.contains(&name.as_str()) {
            continue;
        }
        let Some(value) = record.field(&name) else {
            continue;
        };
        render_field_lenient(
            out,
            indent,
            "",
            &name,
            &text(&schema.ty),
            value,
            body_indent,
        );
    }
}

fn render_doc_header_lenient(out: &mut String, doc: &Validated, grammar: &Grammar) {
    let kind = doc.line("kind");
    let kind = if kind.is_empty() { "capability" } else { kind };
    let slug = doc.line("slug");
    out.push_str("@doc ");
    out.push_str(kind);
    out.push(' ');
    out.push_str(slug);
    out.push('\n');
    for header in &grammar.header {
        let name = text(&header.name);
        let Some(value) = doc.field(&name) else {
            continue;
        };
        render_field_lenient(out, 2, "", &name, &text(&header.ty), value, 4);
    }
}

fn render_map_block_lenient(
    out: &mut String,
    block: &str,
    schema_fields: &[&FieldSchema],
    piece: &PieceRecord,
) {
    if block == "rule" {
        let id = piece.record.line("id");
        let printed = if id.is_empty() {
            piece.record_name.rsplit('/').next().unwrap_or("unnamed")
        } else {
            id
        };
        out.push_str("@rule ");
        out.push_str(printed);
        out.push('\n');
        render_declared_fields_lenient(out, 2, schema_fields, &piece.record, &["id"]);
    } else {
        out.push('@');
        out.push_str(block);
        out.push('\n');
        render_declared_fields_lenient(out, 2, schema_fields, &piece.record, &[]);
    }
}

fn render_list_block_lenient(
    out: &mut String,
    block: &str,
    schema_fields: &[&FieldSchema],
    pieces: &[&PieceRecord],
) {
    out.push('@');
    out.push_str(block);
    out.push('\n');
    let first = schema_fields
        .first()
        .map(|f| text(&f.name))
        .unwrap_or_default();
    for piece in pieces {
        let head_schema = schema_fields
            .iter()
            .find(|f| text(&f.name) == first)
            .copied();
        let head_present = piece.record.field(&first).is_some();
        if head_present {
            if let Some(schema) = head_schema {
                if let Some(value) = piece.record.field(&first) {
                    render_field_lenient(out, 2, "- ", &first, &text(&schema.ty), value, 6);
                }
            }
        }
        for schema in schema_fields {
            let name = text(&schema.name);
            if name == first {
                continue;
            }
            let Some(value) = piece.record.field(&name) else {
                continue;
            };
            render_field_lenient(out, 4, "", &name, &text(&schema.ty), value, 6);
        }
    }
}

/// Print one doc strictly when it fits, falling back to the lenient print for a migrated record
/// that does not fit so every piece still answers at its address.
#[must_use]
pub fn print_doc_or_lenient(doc: &Validated, pieces: &[PieceRecord], grammar: &Grammar) -> String {
    match print_doc(doc, pieces, grammar) {
        Ok(printed) => printed,
        Err(_) => print_doc_lenient(doc, pieces, grammar),
    }
}

/// Print one doc leniently: a migrated record that misses a required field, holds a value outside
/// its set, has a wrong shape, or names an unknown kind still prints so every piece answers.
#[must_use]
pub fn print_doc_lenient(doc: &Validated, pieces: &[PieceRecord], grammar: &Grammar) -> String {
    let mut out = String::new();
    render_doc_header_lenient(&mut out, doc, grammar);
    let mut block_order: Vec<usize> = (0..grammar.blocks.len()).collect();
    block_order.sort_by_key(|&i| {
        grammar
            .blocks
            .get(i)
            .and_then(|b| b.order)
            .unwrap_or(u32::MAX)
    });
    for index in block_order {
        let Some(schema) = grammar.blocks.get(index) else {
            continue;
        };
        let block = text(&schema.name);
        let matching: Vec<&PieceRecord> = pieces
            .iter()
            .filter(|piece| piece.container == block)
            .collect();
        if matching.is_empty() {
            continue;
        }
        let schema_fields = fields_of(grammar, &block);
        let mut rendered = String::new();
        if schema.shape == b"map" {
            let mut ordered = matching;
            ordered.sort_by(|a, b| a.record_name.cmp(&b.record_name));
            let mut first = true;
            for piece in ordered {
                if !first {
                    rendered.push('\n');
                }
                first = false;
                render_map_block_lenient(&mut rendered, &block, &schema_fields, piece);
            }
        } else {
            let ordered = sort_entries(&matching, &block);
            render_list_block_lenient(&mut rendered, &block, &schema_fields, &ordered);
        }
        out.push('\n');
        out.push_str(&rendered);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::declarations;
    use crate::records::{Decl, FieldValue, Mechanical};

    fn doc_from(fields: Vec<(&str, FieldValue)>) -> Validated {
        let decl = declarations::by_name("doc").expect("doc decl");
        let record = Validated {
            fields: fields
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
            refs: Vec::new(),
            mechanical: Mechanical::at_birth("2026-12-25T09:00:00.000001Z"),
        };
        // validate through emit and parse to prove the shape against the declaration
        let emitted = record.emit(&decl);
        let parsed = crate::records::parse(&emitted).expect("parse");
        parsed.validate(&decl).expect("validate")
    }

    fn piece(container: &str, name: &str, fields: Vec<(&str, FieldValue)>) -> PieceRecord {
        let decl: Decl = declarations::by_name(container).expect("piece decl");
        let record = Validated {
            fields: fields
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
            refs: Vec::new(),
            mechanical: Mechanical::at_birth("2026-12-25T09:00:00.000001Z"),
        };
        let emitted = record.emit(&decl);
        let parsed = crate::records::parse(&emitted).expect("parse");
        let validated = parsed.validate(&decl).expect("validate");
        PieceRecord {
            container: container.to_string(),
            record_name: name.to_string(),
            record: validated,
        }
    }

    fn grammar() -> Grammar {
        let text =
            include_str!("../../../../.contexture/extensions/modules/docs/scripts/doc.grammar");
        Grammar::parse(text).expect("grammar")
    }

    #[test]
    fn a_doc_prints_blocks_in_grammar_order_and_entries_by_name() {
        let doc = doc_from(vec![
            ("kind", FieldValue::Line("structural".to_string())),
            ("slug", FieldValue::Line("demo".to_string())),
            ("repo", FieldValue::Line("workspace".to_string())),
            ("description", FieldValue::Line("A demo doc".to_string())),
            ("sources", FieldValue::List(vec!["tests/**".to_string()])),
        ]);
        let pieces = vec![
            piece(
                "run",
                "workspace/demo/run/z-last",
                vec![
                    ("step", FieldValue::Line("z last".to_string())),
                    ("evidence", FieldValue::Line("z_sym".to_string())),
                    ("detail", FieldValue::Block("run z".to_string())),
                ],
            ),
            piece(
                "run",
                "workspace/demo/run/a-first",
                vec![
                    ("step", FieldValue::Line("a first".to_string())),
                    ("evidence", FieldValue::Line("a_sym".to_string())),
                    ("detail", FieldValue::Block("run a".to_string())),
                ],
            ),
            piece(
                "contract",
                "workspace/demo/contract/demo-r1",
                vec![
                    ("rule", FieldValue::Line("R".to_string())),
                    ("id", FieldValue::Line("demo-r1".to_string())),
                    ("evidence", FieldValue::Line("sym".to_string())),
                ],
            ),
        ];
        let out = print_doc(&doc, &pieces, &grammar()).expect("print");
        assert_eq!(
            out,
            "@doc structural demo\n  repo: workspace\n  description: \"A demo doc\"\n  sources: [tests/**]\n\n@contract\n  - rule: \"R\"\n    id: demo-r1\n    evidence: \"sym\"\n\n@run\n  - step: \"a first\"\n    evidence: \"a_sym\"\n    detail: \"run a\"\n  - step: \"z last\"\n    evidence: \"z_sym\"\n    detail: \"run z\"\n"
        );
        assert!(out.ends_with('\n') && !out.ends_with("\n\n"));
    }

    #[test]
    fn layers_print_by_order_field_and_comments_are_never_stored() {
        let doc = doc_from(vec![
            ("kind", FieldValue::Line("architecture".to_string())),
            ("slug", FieldValue::Line("sys".to_string())),
            ("repo", FieldValue::Line("workspace".to_string())),
            ("description", FieldValue::Line("sys".to_string())),
        ]);
        let make = |name: &str, order: &str| {
            piece(
                "layers",
                &format!("workspace/sys/layers/{name}"),
                vec![
                    ("name", FieldValue::Line(name.to_string())),
                    ("order", FieldValue::Line(order.to_string())),
                    ("responsibilities", FieldValue::Line(name.to_string())),
                    (
                        "allowed_dependencies",
                        FieldValue::List(vec!["core".to_string()]),
                    ),
                    (
                        "path_patterns",
                        FieldValue::List(vec!["plugins/**".to_string()]),
                    ),
                ],
            )
        };
        let pieces = vec![make("beta", "2"), make("alpha", "1")];
        let out = print_doc(&doc, &pieces, &grammar()).expect("print");
        let alpha = out.find("name: \"alpha\"").expect("alpha");
        let beta = out.find("name: \"beta\"").expect("beta");
        assert!(alpha < beta);
        assert!(!out.contains('#'));
    }
}
