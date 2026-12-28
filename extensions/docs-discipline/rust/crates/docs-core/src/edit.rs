//! The structural edit engine: one doc transformed by one request, driven by the grammar's
//! `#%` schema exactly as the shell's `docs-edit.awk` did. Every op reads and writes the same
//! lines the shell read, so the golden bytes and the refusal lines hold.
//!
//! The seven single-doc write verbs drive it through the write pipeline; `ids`, `show`, and
//! `replace` expose the engine's other ops (the first and the last stay shell verbs in this
//! phase, and the entry reader is the edit engine's own, merged from the former `show` module).

use std::collections::BTreeSet;

use crate::grammar::{BlockSchema, FieldSchema, Grammar};
use crate::model::{self, Entry, Field, KeySpec, Unit};

/// One field action parsed from the verb's arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    /// What the action does.
    pub kind: Act,
    /// The field name, underscores as the schema spells it.
    pub field: Vec<u8>,
    /// The value (empty for unset).
    pub value: Vec<u8>,
}

/// The four field actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// `--<field>=<value>`.
    Set,
    /// `--unset=<field>`.
    Unset,
    /// `--add-<field>=<item>`.
    Add,
    /// `--remove-<field>=<item>`.
    Remove,
}

/// One engine request, the shell's `EDIT_*` environment and operands in one value.
#[derive(Debug, Clone, Default)]
pub struct Request {
    /// The op: `new`, `write`, `header`, `rule`, `entry`, `section`, `ids`, `show`, `replace`.
    pub op: String,
    /// The doc's repo.
    pub repo: String,
    /// The doc's slug.
    pub slug: String,
    /// A new doc's kind (`new`).
    pub kind: String,
    /// The block (`rule` is `rule`, `entry` the addressed block, `section` the block name).
    pub block: String,
    /// The addressed key (a rule id, an entry key, a section's rule id).
    pub key: String,
    /// Place a new block or entry after this key.
    pub after: String,
    /// Place a new block or entry first.
    pub first: bool,
    /// Remove the addressed block or entry.
    pub remove: bool,
    /// A new entry's id.
    pub id: String,
    /// Stop before the write pipeline commits.
    pub dry: bool,
    /// `--replace` rewrites an existing doc whole, or refuses an absent one.
    pub replace: bool,
    /// The replace sweep's old text.
    pub old: Vec<u8>,
    /// The replace sweep's new text.
    pub new: Vec<u8>,
    /// The field actions, in argument order.
    pub actions: Vec<Action>,
    /// The `--stdin` payload, filling `stdin_action`.
    pub payload: Vec<u8>,
    /// Which action the payload fills, when the verb took `--stdin`.
    pub stdin_action: Option<usize>,
    /// The input doc lacks its final newline.
    pub no_eol: bool,
    /// The id draw's seed (a whole number, or anything else read as 0).
    pub seed: Option<String>,
    /// The removal reason a removal or dropping rewrite carries.
    pub reason: String,
}

impl Request {
    /// The action list with the `--stdin` payload filling its action: the raw payload's
    /// trailing newlines dropped, as the shell's payload operand read it.
    fn actions_with_payload(&self) -> Vec<Action> {
        let mut actions = self.actions.clone();
        if let Some(at) = self.stdin_action {
            if let Some(action) = actions.get_mut(at) {
                let mut value = self.payload.clone();
                while value.last() == Some(&b'\n') {
                    value.pop();
                }
                action.value = value;
            }
        }
        actions
    }
}

/// One engine run's answer: the bytes for stdout, the note for stderr's first line, the `ids`
/// dry listing, and the `--dry-run` changed lines the shell's note carried after the note line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The whole new doc (or the addressed entry for `show`, or the swept doc for `replace`).
    pub stdout: Vec<u8>,
    /// The note the verb prints after its `<repo>/<slug>` prefix.
    pub note: Vec<u8>,
    /// The `ids --dry-run` listing, one line per keyed entry.
    pub listing: Option<Vec<u8>>,
    /// The changed lines a dry run prints after the note.
    pub show: Option<Vec<u8>>,
}

/// A refusal: one line after the verb's name, exit 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditError {
    /// The message after the verb's name.
    pub message: String,
}

/// The raw entry reader's refusal, kept as the query verb words it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowError {
    /// The refusal's exit code (1 for every entry refusal).
    pub rc: i32,
    /// The message after the verb's name.
    pub message: String,
}

fn refusal<T>(message: impl Into<String>) -> Result<T, EditError> {
    Err(EditError {
        message: message.into(),
    })
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn dash(name: &[u8]) -> String {
    text(name).replace('_', "-")
}

fn split_lines(bytes: &[u8]) -> Vec<Vec<u8>> {
    bytes.split(|&b| b == b'\n').map(<[u8]>::to_vec).collect()
}

fn join_lines(lines: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            out.push(b'\n');
        }
        out.extend_from_slice(line);
    }
    out
}

/// Run one request over the doc's bytes.
///
/// # Errors
///
/// The request refuses: a schema shape, a missing field, a key that names no or several
/// entries, a carriage return, or an unknown block.
pub fn run(request: &Request, grammar: &Grammar, doc: &[u8]) -> Result<Outcome, EditError> {
    let mut editor = Editor {
        grammar,
        request,
        actions: request.actions_with_payload(),
        lines: model::Doc::open(doc).lines,
        blocks: Vec::new(),
        kind: Vec::new(),
        slug: request.slug.as_bytes().to_vec(),
        patch: Patch::default(),
        unit: Unit::load_lines(&[], 0, 0, 2, false, None),
        block: Vec::new(),
        acted: Vec::new(),
        drawn: BTreeSet::new(),
        draw: None,
        note: Vec::new(),
        listing: None,
        show: None,
    };
    if request.op == "replace" {
        return editor.op_replace();
    }
    editor.parse_doc();
    if request.op == "show" {
        return editor.op_show();
    }
    match request.op.as_str() {
        "new" => editor.op_new()?,
        "write" => editor.op_write()?,
        "header" => editor.op_header()?,
        "rule" => editor.op_rule()?,
        "entry" => editor.op_entry()?,
        "section" => editor.op_section()?,
        "ids" => editor.op_ids()?,
        other => return refusal(format!("unknown edit op '{other}' (ERR_INVALID_ARGUMENT)")),
    }
    let stdout = editor.emit();
    Ok(Outcome {
        stdout,
        note: editor.note,
        listing: editor.listing,
        show: editor.show,
    })
}

/// The entry reader behind `ctx docs query --entry`, now the edit engine's one reader.
///
/// # Errors
///
/// The doc does not open with its `@doc` line, the block is unknown to the grammar, the doc
/// carries no such block or entry, or a key names more than one entry.
pub fn show(
    repo: &str,
    slug: &str,
    bytes: &[u8],
    grammar: &Grammar,
    block: &[u8],
    key: &[u8],
) -> Result<Vec<u8>, ShowError> {
    let request = Request {
        op: "show".to_string(),
        repo: repo.to_string(),
        slug: slug.to_string(),
        block: text(block),
        key: text(key),
        ..Request::default()
    };
    let mut editor = Editor {
        grammar,
        request: &request,
        actions: Vec::new(),
        lines: model::Doc::open(bytes).lines,
        blocks: Vec::new(),
        kind: Vec::new(),
        slug: slug.as_bytes().to_vec(),
        patch: Patch::default(),
        unit: Unit::load_lines(&[], 0, 0, 2, false, None),
        block: Vec::new(),
        acted: Vec::new(),
        drawn: BTreeSet::new(),
        draw: None,
        note: Vec::new(),
        listing: None,
        show: None,
    };
    editor.parse_doc();
    editor
        .op_show()
        .map(|outcome| outcome.stdout)
        .map_err(|e| ShowError {
            rc: 1,
            message: e.message,
        })
}

#[derive(Default)]
struct Patch {
    del: BTreeSet<usize>,
    before: std::collections::BTreeMap<usize, Vec<Vec<u8>>>,
    after: std::collections::BTreeMap<usize, Vec<Vec<u8>>>,
}

impl Patch {
    /// The shell's `splice`: drop `start..=end`, then put `text` before line `start` when asked.
    fn splice(&mut self, start: usize, end: usize, text: &[u8], has: bool) {
        if start <= end {
            for at in start..=end {
                self.del.insert(at);
            }
        }
        if has {
            self.before
                .entry(start)
                .or_default()
                .extend(split_lines(text));
        }
    }
}

struct Editor<'a> {
    grammar: &'a Grammar,
    request: &'a Request,
    actions: Vec<Action>,
    lines: Vec<Vec<u8>>,
    blocks: Vec<model::Block>,
    kind: Vec<u8>,
    slug: Vec<u8>,
    patch: Patch,
    unit: Unit,
    block: Vec<u8>,
    acted: Vec<Vec<u8>>,
    drawn: BTreeSet<Vec<u8>>,
    draw: Option<u64>,
    note: Vec<u8>,
    listing: Option<Vec<u8>>,
    show: Option<Vec<u8>>,
}

impl<'a> Editor<'a> {
    fn parse_doc(&mut self) {
        self.blocks = model::blocks_lines(&self.lines);
        self.kind.clear();
        if let Some(first) = self.blocks.first() {
            if first.start == 0 && first.name == b"doc" {
                self.kind = first.id.clone();
                // the shell's parse_doc reads the doc's own slug from its @doc line, so the id
                // checks and the id draw name that slug even at another address
                self.slug = first.third.clone();
            }
        }
    }

    fn need_doc(&self) -> Result<(), EditError> {
        if self
            .blocks
            .first()
            .is_none_or(|b| b.start != 0 || b.name != b"doc")
        {
            return refusal(
                "the stored doc does not open with its @doc line (ERR_SCHEMA_VIOLATION)",
            );
        }
        Ok(())
    }

    fn block_schema(&self, name: &[u8]) -> Option<&'a BlockSchema> {
        self.grammar.block(name)
    }

    fn header_field(&self, name: &[u8]) -> Option<&'a crate::grammar::HeaderField> {
        self.grammar.header.iter().find(|f| f.name == name)
    }

    fn field_schema(&self, block: &[u8], name: &[u8]) -> Option<&'a FieldSchema> {
        self.grammar
            .fields
            .iter()
            .find(|f| f.block == block && f.name == name)
    }

    fn field_type(&self, block: &[u8], name: &[u8]) -> Option<Vec<u8>> {
        if block == b"@doc" {
            return self.header_field(name).map(|f| f.ty.clone());
        }
        self.field_schema(block, name).map(|f| f.ty.clone())
    }

    fn field_presence(&self, block: &[u8], name: &[u8]) -> Option<Vec<u8>> {
        if block == b"@doc" {
            return self.header_field(name).map(|f| f.presence.clone());
        }
        self.field_schema(block, name).map(|f| f.presence.clone())
    }

    fn required(&self, block: &[u8], name: &[u8]) -> bool {
        if self
            .field_presence(block, name)
            .is_some_and(|p| p == b"required" || p == b"new")
        {
            return true;
        }
        if block == b"@doc" {
            return self
                .grammar
                .requires
                .iter()
                .any(|r| r.field == name && r.kinds.contains(&self.kind));
        }
        false
    }

    fn field_order(&self, block: &[u8], name: &[u8]) -> Option<usize> {
        if block == b"@doc" {
            return self.grammar.header.iter().position(|f| f.name == name);
        }
        self.grammar
            .fields
            .iter()
            .position(|f| f.block == block && f.name == name)
    }

    fn header_fields(&self) -> String {
        let mut out = Vec::new();
        for field in &self.grammar.header {
            if field.name == b"repo" {
                continue;
            }
            out.push(dash(&field.name));
        }
        out.join(", ")
    }

    fn field_list(&self, block: &[u8]) -> String {
        let mut out = Vec::new();
        for field in &self.grammar.fields {
            if field.block == block {
                out.push(dash(&field.name));
            }
        }
        out.join(", ")
    }

    fn list_blocks(&self) -> String {
        let mut out = Vec::new();
        for block in &self.grammar.blocks {
            if block.shape == b"list" {
                out.push(text(&block.name));
            }
        }
        out.join(", ")
    }

    fn kind_blocks(&self, kind: &[u8]) -> String {
        let mut out = Vec::new();
        for block in &self.grammar.blocks {
            if self.kind_allows(kind, &block.name) {
                out.push(text(&block.name));
            }
        }
        out.join(", ")
    }

    fn kind_allows(&self, kind: &[u8], block: &[u8]) -> bool {
        self.grammar
            .allows
            .iter()
            .any(|a| a.kinds.iter().any(|k| k == kind) && a.blocks.iter().any(|b| b == block))
    }

    fn load_unit(&self, start: usize, end: usize, indent: usize, head: bool, block: &[u8]) -> Unit {
        let bare = if head {
            self.block_schema(block)
                .filter(|schema| self.field_type(block, &schema.first).as_deref() == Some(b"bare"))
                .map(|schema| schema.first.clone())
        } else {
            None
        };
        Unit::load_lines(&self.lines, start, end, indent, head, bare.as_deref())
    }

    fn unit_find(&self, name: &[u8]) -> Option<usize> {
        self.unit.fields.iter().position(|f| f.name == name)
    }

    fn unit_insert(&mut self, name: &[u8], field_text: &[u8]) {
        let order = self.field_order(&self.block.clone(), name);
        let mut at = self.unit.fields.len();
        if let Some(order) = order {
            for (j, field) in self.unit.fields.iter().enumerate() {
                if self.unit.head && j == 0 {
                    continue;
                }
                let existing = self.field_order(&self.block.clone(), &field.name);
                if existing.is_some_and(|e| e > order) {
                    at = j;
                    break;
                }
            }
        }
        self.unit.fields.insert(
            at,
            Field {
                name: name.to_vec(),
                lines: split_lines(field_text),
            },
        );
    }

    fn unit_delete(&mut self, at: usize) {
        if at < self.unit.fields.len() {
            self.unit.fields.remove(at);
        }
    }

    fn render(&self, head: bool, name: &[u8], value: &[u8], scalar: bool, quoted: bool) -> Vec<u8> {
        let ty = self.field_type(&self.block, name).unwrap_or_default();
        let indent = spaces(self.unit.indent);
        let pfx: &[u8] = if head { b"  - " } else { &indent };
        let body_indent = if self.block == b"@doc"
            || self
                .block_schema(&self.block.clone())
                .is_some_and(|b| b.shape == b"map")
        {
            4
        } else {
            6
        };
        let mut out = Vec::new();
        if ty == b"bare" {
            out.extend_from_slice(pfx);
            out.push(b'"');
            out.extend_from_slice(value);
            out.push(b'"');
            return out;
        }
        out.extend_from_slice(pfx);
        out.extend_from_slice(name);
        if ty == b"list" {
            out.extend_from_slice(b": [");
            out.extend_from_slice(value);
            out.push(b']');
            return out;
        }
        if ty == b"text" {
            if value.contains(&b'\n') || scalar {
                out.extend_from_slice(b" ::");
                for line in value.split(|&b| b == b'\n') {
                    out.push(b'\n');
                    if !line.is_empty() {
                        out.extend_from_slice(&spaces(body_indent));
                        out.extend_from_slice(line);
                    }
                }
                return out;
            }
            out.extend_from_slice(b": \"");
            out.extend_from_slice(value);
            out.push(b'"');
            return out;
        }
        if ty == b"word" && (quoted || !word_bare(value)) {
            out.extend_from_slice(b": \"");
            out.extend_from_slice(value);
            out.push(b'"');
            return out;
        }
        out.extend_from_slice(b": ");
        out.extend_from_slice(value);
        out
    }

    fn unit_scalar(&self, at: usize) -> bool {
        let first = first_line(self.unit.fields.get(at).map(|f| &f.lines));
        let trimmed = trim_end_spaces(first);
        trimmed.ends_with(b"::")
    }

    fn unit_quoted(&self, at: usize) -> bool {
        let first = first_line(self.unit.fields.get(at).map(|f| &f.lines));
        let Some(colon) = first.iter().position(|&b| b == b':') else {
            return false;
        };
        let rest = first.get(colon + 1..).unwrap_or_default();
        let rest = rest
            .iter()
            .skip_while(|&&b| b == b' ')
            .copied()
            .collect::<Vec<u8>>();
        rest.first() == Some(&b'"')
    }

    fn unit_items(&self, at: usize, name: &[u8]) -> Result<Vec<Vec<u8>>, EditError> {
        let first = first_line(self.unit.fields.get(at).map(|f| &f.lines));
        let Some(colon) = first.iter().position(|&b| b == b':') else {
            return Ok(Vec::new());
        };
        let mut value = first.get(colon + 1..).unwrap_or_default().to_vec();
        while value.first() == Some(&b' ') {
            value.remove(0);
        }
        while value.last() == Some(&b' ') {
            value.pop();
        }
        if value.first() == Some(&b'[') {
            value.remove(0);
        }
        if value.last() == Some(&b']') {
            value.pop();
        }
        if model::is_structural_blank(&value) {
            return Ok(Vec::new());
        }
        split_items(&value, name)
    }

    fn apply_actions(&mut self, is_new: bool) -> Result<(), EditError> {
        for action in self.actions.clone() {
            let block = self.block.clone();
            let field = action.field.clone();
            if !(self.field_type(&block, &field).is_some()
                && !(block == b"@doc" && field == b"repo"))
            {
                let fields = if block == b"@doc" {
                    self.header_fields()
                } else {
                    self.field_list(&block)
                };
                let where_ = if block == b"@doc" {
                    "the header".to_string()
                } else {
                    format!("@{}", text(&block))
                };
                return refusal(format!(
                    "unknown field '{}' for {where_} (fields: {fields}) (ERR_SCHEMA_VIOLATION)",
                    dash(&field)
                ));
            }
            let ty = self.field_type(&block, &field).unwrap_or_default();
            if ty == b"id" && !is_new {
                return refusal(format!(
                    "ids are stable: {} cannot be set or removed on an existing entry (ERR_INVALID_ARGUMENT)",
                    dash(&field)
                ));
            }
            let at = self.unit_find(&field);
            match action.kind {
                Act::Set => {
                    let mut value = action.value.clone();
                    if ty == b"list" {
                        if value.contains(&b'\r') {
                            return refusal(format!(
                                "a carriage return in the value of {} (ERR_INVALID_ARGUMENT)",
                                dash(&field)
                            ));
                        }
                        if value.contains(&b'\n') {
                            return refusal(format!(
                                "a newline in the one-line field {} (ERR_INVALID_ARGUMENT)",
                                dash(&field)
                            ));
                        }
                        let items = split_items(&value, &field)?;
                        if items.is_empty() {
                            return refusal(format!(
                                "an empty value for {}; --unset={} removes a field (ERR_INVALID_ARGUMENT)",
                                dash(&field),
                                dash(&field)
                            ));
                        }
                        value = join_items(&items);
                    } else {
                        check_value(self.grammar, &self.slug, &block, &field, &value)?;
                    }
                    if let Some(at) = at {
                        let scalar = self.unit_scalar(at);
                        let quoted = self.unit_quoted(at);
                        self.unit.fields[at].lines = split_lines(&self.render(
                            self.unit.head && at == 0,
                            &field,
                            &value,
                            scalar,
                            quoted,
                        ));
                    } else {
                        let rendered = self.render(false, &field, &value, false, false);
                        self.unit_insert(&field, &rendered);
                    }
                }
                Act::Unset => {
                    let Some(at) = at else {
                        return refusal(format!(
                            "{} is absent from {} (ERR_ENTITY_NOT_FOUND)",
                            dash(&field),
                            if block == b"@doc" {
                                "the header"
                            } else {
                                "the entry"
                            }
                        ));
                    };
                    if self.required(&block, &field) || (self.unit.head && at == 0) {
                        return refusal(format!(
                            "{} is required and cannot be removed (ERR_SCHEMA_VIOLATION)",
                            dash(&field)
                        ));
                    }
                    self.unit_delete(at);
                }
                Act::Add | Act::Remove => {
                    if ty != b"list" {
                        return refusal(format!(
                            "--{}-{} applies to a list field; {} is not one (ERR_INVALID_ARGUMENT)",
                            if action.kind == Act::Add {
                                "add"
                            } else {
                                "remove"
                            },
                            dash(&field),
                            dash(&field)
                        ));
                    }
                    let mut value = action.value.clone();
                    if value.contains(&b'\r') {
                        return refusal(format!(
                            "a carriage return in the value of {} (ERR_INVALID_ARGUMENT)",
                            dash(&field)
                        ));
                    }
                    if value.contains(&b'\n') {
                        return refusal(format!(
                            "a newline in the one-line field {} (ERR_INVALID_ARGUMENT)",
                            dash(&field)
                        ));
                    }
                    trim_edges(&mut value);
                    if value.is_empty() {
                        return refusal(format!(
                            "an empty item for {} (ERR_INVALID_ARGUMENT)",
                            dash(&field)
                        ));
                    }
                    let mut items = match at {
                        Some(at) => self.unit_items(at, &field)?,
                        None => Vec::new(),
                    };
                    let found = items
                        .iter()
                        .position(|item| *item == value || model::unquote(item) == value);
                    if action.kind == Act::Add {
                        if found.is_some() {
                            return refusal(format!(
                                "'{}' is already listed in {} (ERR_ENTITY_EXISTS)",
                                text(&value),
                                dash(&field)
                            ));
                        }
                        items.push(value);
                    } else {
                        let Some(found) = found else {
                            return refusal(format!(
                                "'{}' is not listed in {} (ERR_ENTITY_NOT_FOUND)",
                                text(&value),
                                dash(&field)
                            ));
                        };
                        items.remove(found);
                        if items.is_empty() {
                            if self.required(&block, &field) || (self.unit.head && at == Some(0)) {
                                return refusal(format!(
                                    "removing '{}' would empty {}; {} is required and cannot be removed (ERR_SCHEMA_VIOLATION)",
                                    text(&value),
                                    dash(&field),
                                    dash(&field)
                                ));
                            }
                            if let Some(at) = at {
                                self.unit_delete(at);
                            }
                            self.mark_acted(&field);
                            continue;
                        }
                    }
                    let joined = join_items(&items);
                    if let Some(at) = at {
                        self.unit.fields[at].lines = split_lines(&self.render(
                            self.unit.head && at == 0,
                            &field,
                            &joined,
                            false,
                            false,
                        ));
                    } else {
                        let rendered = self.render(false, &field, &joined, false, false);
                        self.unit_insert(&field, &rendered);
                    }
                }
            }
            self.mark_acted(&field);
        }
        Ok(())
    }

    fn mark_acted(&mut self, field: &[u8]) {
        if !self.acted.iter().any(|f| f == field) {
            self.acted.push(field.to_vec());
        }
    }

    fn acted_text(&self) -> String {
        let mut out = Vec::new();
        for field in &self.acted {
            out.push(dash(field));
        }
        out.join(", ")
    }

    fn find_blocks(&self, name: &[u8], id: &[u8]) -> Vec<usize> {
        self.blocks
            .iter()
            .enumerate()
            .filter(|(_, block)| block.name == name && (name != b"rule" || block.id == id))
            .map(|(at, _)| at)
            .collect()
    }

    fn parse_entries(&self, block: usize, entries: &mut Vec<Entry>) {
        entries.clear();
        entries.extend(model::entries_lines(&self.lines, &self.blocks[block]));
    }

    fn entry_key(&self, block_name: &[u8], entry: &Entry) -> Vec<u8> {
        let unit = self.load_unit(entry.start, entry.end, 4, true, block_name);
        let Some(schema) = self.block_schema(block_name) else {
            return Vec::new();
        };
        KeySpec::parse(&schema.key).value(&unit)
    }

    fn find_entry(
        &self,
        block_name: &[u8],
        entries: &[Entry],
        key: &[u8],
    ) -> Result<usize, EditError> {
        if let Some(digits) = key.strip_prefix(b"#") {
            if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit) {
                let ordinal = text(digits).parse::<usize>().unwrap_or(usize::MAX);
                if ordinal == 0 || ordinal > entries.len() {
                    return refusal(format!(
                        "@{} has no entry {} ({} entries) (ERR_ENTITY_NOT_FOUND)",
                        text(block_name),
                        text(key),
                        entries.len()
                    ));
                }
                return Ok(ordinal - 1);
            }
        }
        let mut hits = 0;
        let mut first = 0;
        for (at, entry) in entries.iter().enumerate() {
            let natural = self.entry_key(block_name, entry);
            if natural == key || (!natural.is_empty() && model::key_enc(&natural) == key) {
                hits += 1;
                if hits == 1 {
                    first = at;
                }
            }
        }
        if hits == 0 {
            return refusal(format!(
                "@{} has no entry '{}' (ERR_ENTITY_NOT_FOUND)",
                text(block_name),
                text(key)
            ));
        }
        if hits > 1 {
            return refusal(format!(
                "@{} has {hits} entries keyed '{}'; address one by #N (ERR_INVALID_ARGUMENT)",
                text(block_name),
                text(key)
            ));
        }
        Ok(first)
    }

    fn doc_ids(&self) -> BTreeSet<Vec<u8>> {
        let mut ids = BTreeSet::new();
        for line in &self.lines {
            let mut at = 0;
            while line.get(at) == Some(&b' ') {
                at += 1;
            }
            if line.get(at..at + 2) == Some(b"- ") {
                at += 2;
            }
            if line.get(at..at + 3) != Some(b"id:") {
                continue;
            }
            at += 3;
            while line.get(at) == Some(&b' ') {
                at += 1;
            }
            let mut value = line.get(at..).unwrap_or_default().to_vec();
            while value.last() == Some(&b' ') {
                value.pop();
            }
            ids.insert(model::unquote(&value).to_vec());
        }
        ids
    }

    fn draw_state(&mut self) -> u64 {
        if let Some(state) = self.draw {
            return state;
        }
        let seeded = self.request.seed.as_deref().unwrap_or("");
        let value = if !seeded.is_empty() && seeded.bytes().all(|b| b.is_ascii_digit()) {
            seeded.parse::<u64>().map_or(0, |v| v % 2_147_483_646)
        } else {
            0
        };
        let state = value + 1;
        self.draw = Some(state);
        state
    }

    fn new_id(&mut self, block: &[u8]) -> Vec<u8> {
        let letter = match block {
            b"contract" => "r",
            b"responsibilities" => "o",
            b"pitfalls" => "p",
            b"caveats" => "c",
            _ => "",
        };
        let prefix = format!("{}-{letter}-", text(&self.slug)).into_bytes();
        let ids = self.doc_ids();
        loop {
            let mut token = Vec::new();
            for _ in 0..5 {
                let state = self.draw_state();
                let next = state * 16_807 % 2_147_483_647;
                self.draw = Some(next);
                let index = (next * 36 / 2_147_483_647) as usize;
                token.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[index]);
            }
            let mut id = prefix.clone();
            id.extend_from_slice(&token);
            if !ids.contains(&id) && !self.drawn.contains(&id) {
                self.drawn.insert(id.clone());
                return id;
            }
        }
    }

    fn check_id(&self, block: &[u8], value: &[u8]) -> Result<(), EditError> {
        check_id_value(&self.slug, block, value)
    }

    fn op_new(&mut self) -> Result<(), EditError> {
        if !self
            .grammar
            .kinds
            .iter()
            .any(|k| *k == self.request.kind.as_bytes())
        {
            let kinds = self
                .grammar
                .kinds
                .iter()
                .map(|k| text(k))
                .collect::<Vec<_>>()
                .join(" ");
            return refusal(format!(
                "unknown doc kind '{}' (kinds: {kinds}) (ERR_SCHEMA_VIOLATION)",
                self.request.kind
            ));
        }
        self.kind = self.request.kind.as_bytes().to_vec();
        self.block = b"@doc".to_vec();
        self.unit = Unit::load_lines(&[], 0, 0, 2, false, None);
        self.unit.fields.push(Field {
            name: b"repo".to_vec(),
            lines: vec![format!("  repo: {}", self.request.repo).into_bytes()],
        });
        self.apply_actions(true)?;
        let header = self.grammar.header.clone();
        for field in &header {
            if self.required(b"@doc", &field.name) && self.unit_find(&field.name).is_none() {
                return refusal(format!(
                    "a {} doc requires {} (--{}=...) (ERR_SCHEMA_VIOLATION)",
                    self.request.kind,
                    dash(&field.name),
                    dash(&field.name)
                ));
            }
        }
        let mut doc = format!("@doc {} {}\n", self.request.kind, self.request.slug).into_bytes();
        doc.extend_from_slice(&self.unit.text());
        self.patch.before.insert(0, split_lines(&doc));
        self.note = format!("created ({})", self.request.kind).into_bytes();
        Ok(())
    }

    fn op_write(&mut self) -> Result<(), EditError> {
        for (at, line) in self.lines.iter().enumerate() {
            if line.contains(&b'\r') {
                return refusal(format!(
                    "a carriage return in the doc at line {} (ERR_INVALID_ARGUMENT)",
                    at + 1
                ));
            }
        }
        if self.lines.is_empty() {
            return refusal("the doc on stdin is empty (ERR_INVALID_ARGUMENT)");
        }
        let words = model::fields(&self.lines[0]);
        if words.first() != Some(&b"@doc".as_slice()) {
            return refusal(format!(
                "the doc on stdin must open with its @doc line naming {} (ERR_SCHEMA_VIOLATION)",
                self.request.slug
            ));
        }
        if words.get(2) != Some(&self.request.slug.as_bytes()) {
            let named = words.get(2).map_or_else(String::new, |w| text(w));
            return refusal(format!(
                "the @doc line names slug '{named}', the address names '{}' (ERR_SCHEMA_VIOLATION)",
                self.request.slug
            ));
        }
        let mut repo = Vec::new();
        for line in self.lines.iter().skip(1) {
            if model::is_structural_blank(line) || line.first() == Some(&b'@') {
                break;
            }
            if let Some(rest) = line.strip_prefix(b"  repo:") {
                let mut value = rest.to_vec();
                while value.first() == Some(&b' ') {
                    value.remove(0);
                }
                while value.last() == Some(&b' ') {
                    value.pop();
                }
                repo = value;
            }
        }
        if repo != self.request.repo.as_bytes() {
            return refusal(format!(
                "the header names repo '{}', the address names '{}' (ERR_SCHEMA_VIOLATION)",
                text(&repo),
                self.request.repo
            ));
        }
        self.note = format!("written ({} lines)", self.lines.len()).into_bytes();
        Ok(())
    }

    fn op_header(&mut self) -> Result<(), EditError> {
        self.need_doc()?;
        if self.actions.is_empty() {
            return refusal("no field to change (ERR_INVALID_ARGUMENT)");
        }
        self.block = b"@doc".to_vec();
        let end = self.blocks[0].end;
        self.unit = self.load_unit(1, end, 2, false, b"@doc");
        self.apply_actions(false)?;
        let text = self.unit.text();
        if text.is_empty() {
            self.patch.splice(1, end, b"", false);
        } else {
            self.patch.splice(1, end, &text, true);
        }
        self.note = format!("header updated ({})", self.acted_text()).into_bytes();
        Ok(())
    }

    fn rule_key_valid(&self) -> bool {
        let key = self.request.key.as_bytes();
        let Some(at) = key.iter().position(|&b| b == b'/') else {
            return false;
        };
        let (category, slug) = (&key[..at], &key[at + 1..]);
        !category.is_empty()
            && !slug.is_empty()
            && !slug.contains(&b'/')
            && segment(category)
            && segment(slug)
    }

    fn op_rule(&mut self) -> Result<(), EditError> {
        self.need_doc()?;
        if !self.rule_key_valid() {
            return refusal(format!(
                "a rule is addressed <category>/<rule-slug> (got '{}') (ERR_INVALID_ARGUMENT)",
                self.request.key
            ));
        }
        let found = self.find_blocks(b"rule", self.request.key.as_bytes());
        if found.len() > 1 {
            return refusal(format!(
                "the doc carries rule/{} {} times (ERR_SCHEMA_VIOLATION)",
                self.request.key,
                found.len()
            ));
        }
        let existing = found.first().copied();
        self.block = b"rule".to_vec();
        if self.request.remove {
            let Some(at) = existing else {
                return refusal(format!(
                    "no rule/{} in {}/{} (ERR_ENTITY_NOT_FOUND)",
                    self.request.key, self.request.repo, self.request.slug
                ));
            };
            if !self.actions.is_empty() || !self.request.after.is_empty() || self.request.first {
                return refusal("--remove takes no field or placement (ERR_INVALID_ARGUMENT)");
            }
            self.delete_block(at);
            self.note = format!(
                "rule/{} removed (the rule slug is not recycled)",
                self.request.key
            )
            .into_bytes();
            return Ok(());
        }
        if let Some(at) = existing {
            if !self.request.after.is_empty() || self.request.first {
                return refusal(format!(
                    "placement applies to a new rule; rule/{} exists (ERR_INVALID_ARGUMENT)",
                    self.request.key
                ));
            }
            if self.actions.is_empty() {
                return refusal("no field to change (ERR_INVALID_ARGUMENT)");
            }
            let (start, end) = (self.blocks[at].start, self.blocks[at].end);
            self.unit = self.load_unit(start + 1, end, 2, false, b"rule");
            self.apply_actions(false)?;
            let text = self.unit.text();
            self.patch.splice(start + 1, end, &text, true);
            self.note =
                format!("rule/{} updated ({})", self.request.key, self.acted_text()).into_bytes();
            return Ok(());
        }
        if !self.kind_allows(&self.kind.clone(), b"rule") {
            return refusal(format!(
                "a {} doc carries no @rule block (its blocks: {}) (ERR_SCHEMA_VIOLATION)",
                text(&self.kind),
                self.kind_blocks(&self.kind.clone())
            ));
        }
        self.unit = Unit::load_lines(&[], 0, 0, 2, false, None);
        self.apply_actions(true)?;
        let fields = self.grammar.fields.clone();
        for field in &fields {
            if field.block == b"rule"
                && self.required(b"rule", &field.name)
                && self.unit_find(&field.name).is_none()
            {
                return refusal(format!(
                    "a new rule requires {} (--{}=...) (ERR_SCHEMA_VIOLATION)",
                    dash(&field.name),
                    dash(&field.name)
                ));
            }
        }
        let mut text = format!("@rule {}\n", self.request.key).into_bytes();
        text.extend_from_slice(&self.unit.text());
        if !self.request.after.is_empty() {
            let after = self.find_blocks(b"rule", self.request.after.as_bytes());
            let Some(after) = after.first().copied() else {
                return refusal(format!(
                    "no rule/{} to place after (ERR_ENTITY_NOT_FOUND)",
                    self.request.after
                ));
            };
            self.insert_block_after(after, &text);
            self.note = format!(
                "rule/{} added after rule/{}",
                self.request.key, self.request.after
            )
            .into_bytes();
        } else if self.request.first {
            let first = self.blocks.iter().position(|b| b.name == b"rule");
            if let Some(first) = first {
                self.insert_block_before(first, &text);
            } else if let Some(last) = self.blocks.len().checked_sub(1) {
                self.insert_block_after(last, &text);
            }
            self.note = format!("rule/{} added first", self.request.key).into_bytes();
        } else if let Some(last) = self.blocks.len().checked_sub(1) {
            self.insert_block_after(last, &text);
            self.note = format!("rule/{} added at the end", self.request.key).into_bytes();
        }
        if self.request.dry {
            self.show = Some(text);
        }
        Ok(())
    }

    fn op_entry(&mut self) -> Result<(), EditError> {
        self.need_doc()?;
        let block_name = self.request.block.as_bytes().to_vec();
        if self.block_schema(&block_name).is_none() {
            return refusal(format!(
                "unknown block '{}' (list blocks: {}) (ERR_SCHEMA_VIOLATION)",
                text(&block_name),
                self.list_blocks()
            ));
        }
        if block_name == b"rule" {
            return refusal("a @rule block is written by ctx docs rule (ERR_INVALID_ARGUMENT)");
        }
        let schema = self
            .block_schema(&block_name)
            .cloned()
            .unwrap_or_else(|| BlockSchema {
                name: Vec::new(),
                shape: Vec::new(),
                first: Vec::new(),
                key: Vec::new(),
                order: None,
            });
        if schema.shape != b"list" {
            return refusal(format!(
                "@{} is not a list block; ctx docs section writes it whole (ERR_INVALID_ARGUMENT)",
                text(&block_name)
            ));
        }
        let found = self.find_blocks(&block_name, b"");
        if found.len() > 1 {
            return refusal(format!(
                "the doc carries @{} {} times (ERR_SCHEMA_VIOLATION)",
                text(&block_name),
                found.len()
            ));
        }
        let block = found.first().copied();
        let mut entries = Vec::new();
        if let Some(block) = block {
            self.parse_entries(block, &mut entries);
        }
        self.block = block_name.clone();
        if !self.request.key.is_empty() {
            let Some(block) = block else {
                return refusal(format!(
                    "the doc carries no @{} block (ERR_ENTITY_NOT_FOUND)",
                    text(&block_name)
                ));
            };
            let at = self.find_entry(&block_name, &entries, self.request.key.as_bytes())?;
            if !self.request.after.is_empty() || self.request.first {
                return refusal(format!(
                    "placement applies to a new entry; {}/{} exists (ERR_INVALID_ARGUMENT)",
                    text(&block_name),
                    self.request.key
                ));
            }
            if !self.request.id.is_empty() {
                return refusal(
                    "ids are stable: --id applies to a new entry only (ERR_INVALID_ARGUMENT)",
                );
            }
            if self.request.remove {
                if !self.actions.is_empty() {
                    return refusal("--remove takes no field (ERR_INVALID_ARGUMENT)");
                }
                let key = self.entry_key(&block_name, &entries[at]);
                let mut remaining = 0;
                for line_at in self.blocks[block].start + 1..=self.blocks[block].end {
                    let outside = line_at < entries[at].start || line_at > entries[at].end;
                    if outside
                        && self
                            .lines
                            .get(line_at)
                            .is_some_and(|l| !model::is_structural_blank(l))
                    {
                        remaining += 1;
                    }
                }
                if remaining == 0 {
                    self.delete_block(block);
                } else {
                    self.patch
                        .splice(entries[at].start, entries[at].end, b"", false);
                }
                let retire = schema.key == b"id" && !key.is_empty();
                self.note = format!(
                    "{}/{} removed{}",
                    text(&block_name),
                    self.request.key,
                    if retire {
                        format!(" (the id {} retires)", text(&key))
                    } else {
                        String::new()
                    }
                )
                .into_bytes();
                return Ok(());
            }
            if self.actions.is_empty() {
                return refusal("no field to change (ERR_INVALID_ARGUMENT)");
            }
            self.unit = self.load_unit(entries[at].start, entries[at].end, 4, true, &block_name);
            self.apply_actions(false)?;
            let body = self.unit.text();
            if schema.key != b"id" && schema.key != b"none" && !schema.key.is_empty() {
                let newkey = KeySpec::parse(&schema.key).value(&self.unit);
                for (other, entry) in entries.iter().enumerate() {
                    if other == at {
                        continue;
                    }
                    if self.entry_key(&block_name, entry) == newkey {
                        return refusal(format!(
                            "@{} already has an entry keyed '{}' (ERR_ENTITY_EXISTS)",
                            text(&block_name),
                            text(&newkey)
                        ));
                    }
                }
            }
            self.patch
                .splice(entries[at].start, entries[at].end, &body, true);
            self.note = format!(
                "{}/{} updated ({})",
                text(&block_name),
                self.request.key,
                self.acted_text()
            )
            .into_bytes();
            if self.request.dry {
                self.show = Some(body);
            }
            return Ok(());
        }
        if self.request.remove {
            return refusal("--remove needs the entry's key (ERR_INVALID_ARGUMENT)");
        }
        if block.is_none() && !self.kind_allows(&self.kind.clone(), &block_name) {
            return refusal(format!(
                "a {} doc carries no @{} block (its blocks: {}) (ERR_SCHEMA_VIOLATION)",
                text(&self.kind),
                text(&block_name),
                self.kind_blocks(&self.kind.clone())
            ));
        }
        if block.is_none() && !self.request.after.is_empty() {
            return refusal(format!(
                "the doc carries no @{} block, so no entry {} to place after (ERR_ENTITY_NOT_FOUND)",
                text(&block_name),
                self.request.after
            ));
        }
        if block.is_some() && !self.request.after.is_empty() {
            self.find_entry(&block_name, &entries, self.request.after.as_bytes())?;
        }
        let first_field = schema.first.clone();
        let id_keyed = schema.key == b"id";
        let mut id = Vec::new();
        if id_keyed {
            if !self.request.id.is_empty() {
                self.check_id(&block_name, self.request.id.as_bytes())?;
                if self.doc_ids().contains(self.request.id.as_bytes()) {
                    return refusal(format!(
                        "the id {} already exists in {}/{} (ERR_ENTITY_EXISTS)",
                        self.request.id, self.request.repo, self.request.slug
                    ));
                }
                id = self.request.id.as_bytes().to_vec();
            } else {
                id = self.new_id(&block_name);
            }
        } else if !self.request.id.is_empty() {
            return refusal(
                "@".to_string()
                    + &text(&block_name)
                    + " carries no id; --id applies to an id-keyed block (ERR_INVALID_ARGUMENT)",
            );
        }
        if self.actions.iter().any(|action| action.field == b"id") {
            return refusal("an id is assigned, or named by --id (ERR_INVALID_ARGUMENT)");
        }
        self.unit = Unit::load_lines(&[], 0, 0, 4, true, None);
        self.unit.bare = false;
        if first_field == b"id" {
            self.unit.fields.push(Field {
                name: b"id".to_vec(),
                lines: vec![b"  - id: ".to_vec().into_iter().chain(id.clone()).collect()],
            });
        } else {
            let at = self
                .actions
                .iter()
                .enumerate()
                .filter(|(_, action)| action.field == first_field && action.kind == Act::Set)
                .map(|(at, _)| at)
                .next_back();
            let Some(at) = at else {
                return refusal(format!(
                    "a new @{} entry requires {} (--{}=...) (ERR_SCHEMA_VIOLATION)",
                    text(&block_name),
                    dash(&first_field),
                    dash(&first_field)
                ));
            };
            let value = self.actions[at].value.clone();
            if self.field_type(&block_name, &first_field).is_none() {
                return refusal(format!(
                    "unknown field '{}' (ERR_SCHEMA_VIOLATION)",
                    dash(&first_field)
                ));
            }
            if self.field_type(&block_name, &first_field).as_deref() != Some(b"list") {
                check_value(self.grammar, &self.slug, &block_name, &first_field, &value)?;
            }
            self.unit.fields.push(Field {
                name: first_field.clone(),
                lines: split_lines(&self.render(true, &first_field, &value, false, false)),
            });
            if !id.is_empty() {
                let rendered = self.render(false, b"id", &id, false, false);
                self.unit_insert(b"id", &rendered);
            }
        }
        self.drop_first_sets(&first_field);
        self.apply_actions(true)?;
        let fields = self.grammar.fields.clone();
        for field in &fields {
            if field.block == block_name
                && self.required(&block_name, &field.name)
                && self.unit_find(&field.name).is_none()
            {
                return refusal(format!(
                    "a new @{} entry requires {} (--{}=...) (ERR_SCHEMA_VIOLATION)",
                    text(&block_name),
                    dash(&field.name),
                    dash(&field.name)
                ));
            }
        }
        let body = self.unit.text();
        let mut key = Vec::new();
        if id_keyed {
            key = id;
        } else if schema.key != b"none" && !schema.key.is_empty() {
            key = KeySpec::parse(&schema.key).value(&self.unit);
            for entry in &entries {
                if self.entry_key(&block_name, entry) == key {
                    return refusal(format!(
                        "@{} already has an entry keyed '{}' (ERR_ENTITY_EXISTS)",
                        text(&block_name),
                        text(&key)
                    ));
                }
            }
        }
        if key.is_empty() {
            key = format!("#{}", entries.len() + 1).into_bytes();
        }
        if block.is_none() {
            let mut whole = format!("@{}\n", text(&block_name)).into_bytes();
            whole.extend_from_slice(&body);
            self.insert_block_schema(&block_name, &whole);
            self.note = format!(
                "{}/{} added (a new @{} block)",
                text(&block_name),
                text(&key),
                text(&block_name)
            )
            .into_bytes();
        } else if !self.request.after.is_empty() {
            let at = self.find_entry(&block_name, &entries, self.request.after.as_bytes())?;
            self.patch
                .splice(entries[at].end + 1, entries[at].end, &body, true);
            if key.first() == Some(&b'#') {
                key = format!("#{}", at + 2).into_bytes();
            }
            self.note = format!(
                "{}/{} added after {}/{}",
                text(&block_name),
                text(&key),
                text(&block_name),
                self.request.after
            )
            .into_bytes();
        } else if self.request.first && !entries.is_empty() {
            self.patch.splice(
                entries[0].start,
                entries[0].start.saturating_sub(1),
                &body,
                true,
            );
            if key.first() == Some(&b'#') {
                key = b"#1".to_vec();
            }
            self.note = format!("{}/{} added first", text(&block_name), text(&key)).into_bytes();
        } else if let Some(block) = block {
            self.patch.splice(
                self.blocks[block].end + 1,
                self.blocks[block].end,
                &body,
                true,
            );
            self.note =
                format!("{}/{} added at the end", text(&block_name), text(&key)).into_bytes();
        }
        if self.request.dry {
            self.show = Some(body);
        }
        Ok(())
    }

    fn drop_first_sets(&mut self, field: &[u8]) {
        // the head field's sets were already rendered; its other actions never apply to a new
        // entry (the shell's drop_action kept the sets and dropped the rest)
        let mut kept = Vec::new();
        for action in self.actions.drain(..) {
            if action.field == field && action.kind != Act::Set {
                continue;
            }
            kept.push(action);
        }
        self.actions = kept;
    }

    fn op_section(&mut self) -> Result<(), EditError> {
        self.need_doc()?;
        let block_name = self.request.block.as_bytes().to_vec();
        if self.block_schema(&block_name).is_none() {
            return refusal(format!(
                "unknown block '{}' (ERR_SCHEMA_VIOLATION)",
                text(&block_name)
            ));
        }
        if block_name == b"rule" && !self.rule_key_valid() {
            return refusal(format!(
                "a rule section is addressed rule/<category>/<rule-slug> (got '{}') (ERR_INVALID_ARGUMENT)",
                self.request.key
            ));
        }
        let header = if block_name == b"rule" {
            format!("@rule {}", self.request.key)
        } else {
            format!("@{}", text(&block_name))
        };
        let found = if block_name == b"rule" {
            self.find_blocks(b"rule", self.request.key.as_bytes())
        } else {
            self.find_blocks(&block_name, b"")
        };
        if found.len() > 1 {
            return refusal(format!(
                "the doc carries {header} {} times (ERR_SCHEMA_VIOLATION)",
                found.len()
            ));
        }
        let existing = found.first().copied();
        self.block = block_name.clone();
        if self.request.remove {
            let Some(at) = existing else {
                return refusal(format!(
                    "no {header} in {}/{} (ERR_ENTITY_NOT_FOUND)",
                    self.request.repo, self.request.slug
                ));
            };
            if !self.request.after.is_empty() || self.request.first {
                return refusal("--remove takes no placement (ERR_INVALID_ARGUMENT)");
            }
            self.delete_block(at);
            self.note = format!("{} removed", &header[1..]).into_bytes();
            return Ok(());
        }
        let mut lines = model::Doc::open(&self.request.payload).lines;
        while lines
            .last()
            .is_some_and(|line| model::is_structural_blank(line))
        {
            lines.pop();
        }
        if lines.is_empty() {
            return refusal("the block on stdin is empty (ERR_INVALID_ARGUMENT)");
        }
        for (at, line) in lines.iter().enumerate() {
            if line.contains(&b'\r') {
                return refusal(format!(
                    "a carriage return in the block at line {} (ERR_INVALID_ARGUMENT)",
                    at + 1
                ));
            }
        }
        let mut first = lines[0].clone();
        while first.last() == Some(&b' ') {
            first.pop();
        }
        if first != header.as_bytes() {
            return refusal(format!(
                "the block on stdin must open with {header} (ERR_SCHEMA_VIOLATION)"
            ));
        }
        for (at, line) in lines.iter().enumerate().skip(1) {
            if line.first() == Some(&b'@') {
                return refusal(format!(
                    "the stdin carries more than one block (line {}) (ERR_SCHEMA_VIOLATION)",
                    at + 1
                ));
            }
        }
        let body = join_lines(&lines);
        if let Some(at) = existing {
            if !self.request.after.is_empty() || self.request.first {
                return refusal(format!(
                    "placement applies to a new block; {header} exists (ERR_INVALID_ARGUMENT)"
                ));
            }
            self.patch
                .splice(self.blocks[at].start, self.blocks[at].end, &body, true);
            self.note = format!("{} replaced", &header[1..]).into_bytes();
            if self.request.dry {
                self.show = Some(body);
            }
            return Ok(());
        }
        if !self.kind_allows(&self.kind.clone(), &block_name) {
            return refusal(format!(
                "a {} doc carries no @{} block (its blocks: {}) (ERR_SCHEMA_VIOLATION)",
                text(&self.kind),
                text(&block_name),
                self.kind_blocks(&self.kind.clone())
            ));
        }
        if !self.request.after.is_empty() {
            let after = if let Some(rest) = self.request.after.strip_prefix("rule/") {
                self.find_blocks(b"rule", rest.as_bytes())
            } else {
                self.find_blocks(self.request.after.as_bytes(), b"")
            };
            let Some(at) = after.first().copied() else {
                return refusal(format!(
                    "no {} block to place after (ERR_ENTITY_NOT_FOUND)",
                    self.request.after
                ));
            };
            self.insert_block_after(at, &body);
            self.note = format!("{} added after {}", &header[1..], self.request.after).into_bytes();
        } else if self.request.first {
            if self.blocks.is_empty() {
                self.patch.splice(0, 0, &body, true);
            } else {
                self.insert_block_after(0, &body);
            }
            self.note = format!("{} added first", &header[1..]).into_bytes();
        } else {
            self.insert_block_schema(&block_name, &body);
            self.note = format!("{} added", &header[1..]).into_bytes();
        }
        if self.request.dry {
            self.show = Some(body);
        }
        Ok(())
    }

    fn op_ids(&mut self) -> Result<(), EditError> {
        self.need_doc()?;
        let mut count = 0;
        let mut listing = Vec::new();
        let blocks = self.blocks.clone();
        for (block, schema) in blocks.iter().enumerate() {
            if schema.name != b"contract" && schema.name != b"responsibilities" {
                continue;
            }
            let mut entries = Vec::new();
            self.parse_entries(block, &mut entries);
            for (ordinal, entry) in entries.iter().enumerate() {
                let unit = self.load_unit(entry.start, entry.end, 4, true, &schema.name);
                if unit.find("id").is_some() {
                    continue;
                }
                let id = self.new_id(&schema.name);
                let first_lines = unit.fields.first().map_or(1, |f| f.lines.len());
                let at = entry.start + first_lines;
                let line = format!("    id: {}", text(&id)).into_bytes();
                self.patch
                    .after
                    .entry(at.saturating_sub(1))
                    .or_default()
                    .push(line);
                count += 1;
                let head = self
                    .lines
                    .get(entry.start)
                    .map(|l| l.get(4.min(l.len())..).unwrap_or_default())
                    .unwrap_or_default();
                let head = &head[..head.len().min(60)];
                if !listing.is_empty() {
                    listing.push(b'\n');
                }
                listing.extend_from_slice(
                    format!(
                        "{}/{} {} #{} {} {}",
                        self.request.repo,
                        self.request.slug,
                        text(&schema.name),
                        ordinal + 1,
                        text(&id),
                        text(head)
                    )
                    .as_bytes(),
                );
            }
        }
        self.note = format!("keyed {count}").into_bytes();
        if self.request.dry && !listing.is_empty() {
            self.listing = Some(listing);
        }
        Ok(())
    }

    fn op_show(&mut self) -> Result<Outcome, EditError> {
        self.need_doc()?;
        let block_name = self.request.block.as_bytes().to_vec();
        if block_name == b"rule" {
            let found = self.find_blocks(b"rule", self.request.key.as_bytes());
            let Some(at) = found.first().copied() else {
                return refusal(format!(
                    "no rule/{} in {}/{} (ERR_ENTITY_NOT_FOUND)",
                    self.request.key, self.request.repo, self.request.slug
                ));
            };
            let mut out = Vec::new();
            for line in &self.lines[self.blocks[at].start..=self.blocks[at].end] {
                out.extend_from_slice(line);
                out.push(b'\n');
            }
            return Ok(Outcome {
                stdout: out,
                note: Vec::new(),
                listing: None,
                show: None,
            });
        }
        let Some(schema) = self.block_schema(&block_name) else {
            return refusal(format!(
                "unknown block '{}' (ERR_SCHEMA_VIOLATION)",
                text(&block_name)
            ));
        };
        let found = self.find_blocks(&block_name, b"");
        let Some(at) = found.first().copied() else {
            return refusal(format!(
                "the doc carries no @{} block (ERR_ENTITY_NOT_FOUND)",
                text(&block_name)
            ));
        };
        if schema.shape != b"list" {
            let mut out = Vec::new();
            for line in &self.lines[self.blocks[at].start..=self.blocks[at].end] {
                out.extend_from_slice(line);
                out.push(b'\n');
            }
            return Ok(Outcome {
                stdout: out,
                note: Vec::new(),
                listing: None,
                show: None,
            });
        }
        let mut entries = Vec::new();
        self.parse_entries(at, &mut entries);
        let entry = self.find_entry(&block_name, &entries, self.request.key.as_bytes())?;
        let mut out = Vec::new();
        for line in &self.lines[entries[entry].start..=entries[entry].end] {
            out.extend_from_slice(line);
            out.push(b'\n');
        }
        Ok(Outcome {
            stdout: out,
            note: Vec::new(),
            listing: None,
            show: None,
        })
    }

    fn op_replace(&mut self) -> Result<Outcome, EditError> {
        if self.request.old.is_empty() {
            return refusal("--old is empty (ERR_INVALID_ARGUMENT)");
        }
        if self.request.old.contains(&b'\r') {
            return refusal("a carriage return in --old (ERR_INVALID_ARGUMENT)");
        }
        if self.request.new.contains(&b'\r') {
            return refusal("a carriage return in --new (ERR_INVALID_ARGUMENT)");
        }
        let mut source = Vec::new();
        for (i, line) in self.lines.iter().enumerate() {
            source.extend_from_slice(line);
            if i + 1 < self.lines.len() || !self.request.no_eol {
                source.push(b'\n');
            }
        }
        let mut out = Vec::new();
        let mut count = 0;
        let mut rest = source.as_slice();
        while let Some(at) = find(rest, &self.request.old) {
            out.extend_from_slice(&rest[..at]);
            out.extend_from_slice(&self.request.new);
            rest = &rest[at + self.request.old.len()..];
            count += 1;
        }
        out.extend_from_slice(rest);
        Ok(Outcome {
            stdout: out,
            note: format!("replaced {count}").into_bytes(),
            listing: None,
            show: None,
        })
    }

    fn delete_block(&mut self, at: usize) {
        let mut start = self.blocks[at].start;
        let mut end = self.blocks[at].end;
        if start > 0
            && self
                .lines
                .get(start - 1)
                .is_some_and(|l| model::is_structural_blank(l))
        {
            start -= 1;
        } else if end + 1 < self.lines.len()
            && self
                .lines
                .get(end + 1)
                .is_some_and(|l| model::is_structural_blank(l))
        {
            end += 1;
        }
        self.patch.splice(start, end, b"", false);
    }

    fn insert_block_after(&mut self, at: usize, text: &[u8]) {
        let end = self.blocks[at].end;
        let mut whole = vec![b'\n'];
        whole.extend_from_slice(text);
        self.patch.splice(end + 1, end, &whole, true);
    }

    fn insert_block_before(&mut self, at: usize, text: &[u8]) {
        let start = self.blocks[at].start;
        let mut whole = text.to_vec();
        whole.push(b'\n');
        self.patch
            .splice(start, start.saturating_sub(1), &whole, true);
    }

    fn insert_block_schema(&mut self, name: &[u8], text: &[u8]) {
        let order = self.block_schema(name).and_then(|b| b.order).unwrap_or(0);
        let mut at = 0;
        for (i, block) in self.blocks.iter().enumerate() {
            let value = if block.name == b"doc" {
                0
            } else {
                self.block_schema(&block.name)
                    .and_then(|b| b.order)
                    .unwrap_or(0)
            };
            if value <= order {
                at = i;
            }
        }
        let end = self.blocks.get(at).map_or(0, |b| b.end);
        let mut whole = vec![b'\n'];
        whole.extend_from_slice(text);
        self.patch.splice(end + 1, end, &whole, true);
    }

    fn emit(&self) -> Vec<u8> {
        let mut lines: Vec<Vec<u8>> = Vec::new();
        for i in 0..=self.lines.len() {
            if let Some(before) = self.patch.before.get(&i) {
                lines.extend(before.iter().cloned());
            }
            if i < self.lines.len() && !self.patch.del.contains(&i) {
                lines.push(self.lines[i].clone());
            }
            if let Some(after) = self.patch.after.get(&i) {
                lines.extend(after.iter().cloned());
            }
        }
        let mut out = join_lines(&lines);
        if !lines.is_empty() && !self.request.no_eol {
            out.push(b'\n');
        }
        out
    }
}

fn segment(bytes: &[u8]) -> bool {
    let Some(&first) = bytes.first() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    bytes
        .iter()
        .all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn word_bare(value: &[u8]) -> bool {
    !value.is_empty()
        && value.iter().all(|&b| {
            b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'/' | b'*' | b'@' | b'+' | b'-')
        })
}

fn spaces(count: usize) -> Vec<u8> {
    vec![b' '; count]
}

fn first_line(lines: Option<&Vec<Vec<u8>>>) -> &[u8] {
    let Some(lines) = lines else {
        return b"";
    };
    let Some(first) = lines.first() else {
        return b"";
    };
    match first.iter().position(|&b| b == b'\n') {
        Some(at) => &first[..at],
        None => first,
    }
}

fn trim_end_spaces(mut line: &[u8]) -> &[u8] {
    while line.last() == Some(&b' ') {
        line = &line[..line.len() - 1];
    }
    line
}

fn trim_edges(value: &mut Vec<u8>) {
    while value.first().is_some_and(|b| matches!(b, b' ' | b'\t')) {
        value.remove(0);
    }
    while value.last().is_some_and(|b| matches!(b, b' ' | b'\t')) {
        value.pop();
    }
}

pub(crate) fn split_items(value: &[u8], field: &[u8]) -> Result<Vec<Vec<u8>>, EditError> {
    let mut items = Vec::new();
    let mut depth = 0i32;
    let mut current: Vec<u8> = Vec::new();
    for &byte in value {
        match byte {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
            b',' if depth == 0 => {
                trim_edges(&mut current);
                if current.is_empty() {
                    return refusal(format!(
                        "an empty item in the list {} (ERR_INVALID_ARGUMENT)",
                        dash(field)
                    ));
                }
                items.push(std::mem::take(&mut current));
            }
            _ => {}
        }
        if byte != b',' || depth != 0 {
            current.push(byte);
        }
    }
    trim_edges(&mut current);
    if !current.is_empty() || !items.is_empty() {
        if current.is_empty() {
            return refusal(format!(
                "an empty item in the list {} (ERR_INVALID_ARGUMENT)",
                dash(field)
            ));
        }
        items.push(current);
    }
    Ok(items)
}

fn join_items(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(b", ");
        }
        out.extend_from_slice(item);
    }
    out
}

fn check_value(
    grammar: &Grammar,
    slug: &[u8],
    block: &[u8],
    field: &[u8],
    value: &[u8],
) -> Result<(), EditError> {
    if value.contains(&b'\r') {
        return refusal(format!(
            "a carriage return in the value of {} (ERR_INVALID_ARGUMENT)",
            dash(field)
        ));
    }
    let ty = schema_type(grammar, block, field);
    if ty != b"text" && value.contains(&b'\n') {
        return refusal(format!(
            "a newline in the one-line field {} (ERR_INVALID_ARGUMENT)",
            dash(field)
        ));
    }
    if value.is_empty() {
        return refusal(format!(
            "an empty value for {}; --unset={} removes a field (ERR_INVALID_ARGUMENT)",
            dash(field),
            dash(field)
        ));
    }
    if ty == b"enum" {
        let values = schema_values(grammar, block, field);
        if !values.iter().any(|v| v == value) {
            let joined = values.iter().map(|v| text(v)).collect::<Vec<_>>().join(" ");
            return refusal(format!(
                "{} takes one of: {joined} (got '{}') (ERR_SCHEMA_VIOLATION)",
                dash(field),
                text(value)
            ));
        }
    }
    if ty == b"int" && !value.iter().all(u8::is_ascii_digit) {
        return refusal(format!(
            "{} takes a whole number (got '{}') (ERR_SCHEMA_VIOLATION)",
            dash(field),
            text(value)
        ));
    }
    if ty == b"id" {
        check_id_value(slug, block, value)?;
    }
    if field == b"evidence" && line_number_evidence(value) {
        return refusal(format!(
            "evidence must be greppable code symbols, never line numbers: '{}' (ERR_SCHEMA_VIOLATION)",
            text(value)
        ));
    }
    Ok(())
}

// The schema lookup behind `check_value`, kept free so the reader does not borrow the editor's
// whole state.
fn schema_type(grammar: &Grammar, block: &[u8], field: &[u8]) -> Vec<u8> {
    if block == b"@doc" {
        return grammar
            .header
            .iter()
            .find(|f| f.name == field)
            .map_or_else(Vec::new, |f| f.ty.clone());
    }
    grammar
        .fields
        .iter()
        .find(|f| f.block == block && f.name == field)
        .map_or_else(Vec::new, |f| f.ty.clone())
}

fn schema_values(grammar: &Grammar, block: &[u8], field: &[u8]) -> Vec<Vec<u8>> {
    grammar
        .fields
        .iter()
        .find(|f| f.block == block && f.name == field)
        .map_or_else(Vec::new, |f| f.values.clone())
}

fn line_number_evidence(value: &[u8]) -> bool {
    // `:<digits>` followed by a quote, a blank, or the end
    let mut i = 0;
    while i < value.len() {
        if value[i] == b':' {
            let mut j = i + 1;
            let start = j;
            while j < value.len() && value[j].is_ascii_digit() {
                j += 1;
            }
            if j > start && (j == value.len() || matches!(value[j], b' ' | b'"')) {
                return true;
            }
        }
        i += 1;
    }
    // lines followed by digits
    let mut i = 0;
    while i + 4 <= value.len() {
        if &value[i..i + 4] == b"line" {
            let mut j = i + 4;
            if value.get(j) == Some(&b's') {
                j += 1;
            }
            while value.get(j) == Some(&b' ') {
                j += 1;
            }
            let start = j;
            while j < value.len() && value[j].is_ascii_digit() {
                j += 1;
            }
            if j > start {
                return true;
            }
        }
        i += 1;
    }
    // :L<digits> or #L<digits>, no terminator (the shell's third regex)
    let mut i = 0;
    while i + 2 < value.len() {
        if matches!(value[i], b':' | b'#') && value[i + 1] == b'L' {
            let mut j = i + 2;
            let start = j;
            while j < value.len() && value[j].is_ascii_digit() {
                j += 1;
            }
            if j > start {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn check_id_value(slug: &[u8], block: &[u8], value: &[u8]) -> Result<(), EditError> {
    let letter = match block {
        b"contract" => "r",
        b"responsibilities" => "o",
        b"pitfalls" => "p",
        b"caveats" => "c",
        _ => "",
    };
    let prefix = format!("{}-{letter}", text(slug));
    let ok = value.strip_prefix(prefix.as_bytes()).is_some_and(|suffix| {
        (suffix.first().is_some_and(|b| (b'1'..=b'9').contains(b))
            && suffix.iter().all(u8::is_ascii_digit))
            || (suffix.len() == 6
                && suffix[0] == b'-'
                && suffix[1..]
                    .iter()
                    .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase()))
    });
    if ok {
        return Ok(());
    }
    refusal(format!(
        "an id of @{} in this doc reads {prefix}<N> or {prefix}-<5 lowercase letters or digits> (got '{}') (ERR_SCHEMA_VIOLATION)",
        text(block),
        text(value)
    ))
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::Grammar;

    fn grammar() -> Grammar {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../.contexture/extensions/modules/docs/scripts/doc.grammar"
        ))
        .expect("grammar");
        Grammar::parse(&text).expect("schema")
    }

    const DOC: &[u8] = b"@doc capability keys\n  repo: ekeys\n  description: \"d\"\n\n@contract\n  - rule: \"A\"\n    evidence: \"s\"\n  - rule: \"B\"\n    id: keys-r1\n    evidence: \"s2\"\n\n@run\n  - step: \"Install dependencies\"\n    evidence: \"x\"\n";

    #[test]
    fn show_answers_an_entry_by_its_natural_encoded_and_ordinal_key() {
        let doc = DOC;
        let g = grammar();
        let natural = show("ekeys", "keys", doc, &g, b"contract", b"keys-r1").expect("entry");
        assert_eq!(
            natural,
            b"  - rule: \"B\"\n    id: keys-r1\n    evidence: \"s2\"\n"
        );
        let encoded =
            show("ekeys", "keys", doc, &g, b"run", b"Install%20dependencies").expect("entry");
        assert_eq!(
            encoded,
            b"  - step: \"Install dependencies\"\n    evidence: \"x\"\n"
        );
        assert_eq!(
            show("ekeys", "keys", doc, &g, b"contract", b"#1").expect("entry"),
            b"  - rule: \"A\"\n    evidence: \"s\"\n"
        );
    }

    #[test]
    fn show_refuses_an_absent_entry_and_names_the_block() {
        let err = show("ekeys", "keys", DOC, &grammar(), b"contract", b"Z").expect_err("miss");
        assert_eq!(err.rc, 1);
        assert_eq!(
            err.message,
            "@contract has no entry 'Z' (ERR_ENTITY_NOT_FOUND)"
        );
        let err = show("ekeys", "keys", DOC, &grammar(), b"nosuch", b"x").expect_err("block");
        assert_eq!(err.message, "unknown block 'nosuch' (ERR_SCHEMA_VIOLATION)");
        let err = show("ekeys", "keys", DOC, &grammar(), b"contract", b"#3").expect_err("ordinal");
        assert_eq!(
            err.message,
            "@contract has no entry #3 (2 entries) (ERR_ENTITY_NOT_FOUND)"
        );
    }

    #[test]
    fn the_line_number_guard_reads_the_three_shell_shapes() {
        for bad in [
            ":12",
            "file:12 ",
            "file:12\"",
            "line 4",
            "lines 4",
            ":L9",
            ":L9x",
            "#L2a",
        ] {
            assert!(line_number_evidence(bad.as_bytes()), "{bad}");
        }
        for good in ["file.sh", "symbol:name", "lineage", "a#Lx", "x:y"] {
            assert!(!line_number_evidence(good.as_bytes()), "{good}");
        }
    }
}
