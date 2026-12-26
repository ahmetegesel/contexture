//! The stored record codec of the docs extension: the record grammar of table 3 section 2.1
//! (`name: "value"` in the payload escape, a list as one line per item, a block as `name ::`
//! with a two-space body), the four mechanical fields of section 2.2, built-in `ref` lines, the
//! declaration record model of sections 4.2 to 4.4, and validation of a record against its
//! declaration.

use std::fmt;

/// The four mechanical fields every record carries, in emitted order.
pub const MECHANICAL: [&str; 4] = ["_born", "_changed", "_change", "_version"];

/// Why a stored record or declaration was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordError {
    /// One line naming what failed.
    pub message: String,
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for RecordError {}

fn fail<T>(message: impl Into<String>) -> Result<T, RecordError> {
    Err(RecordError {
        message: message.into(),
    })
}

/// One piece a converted or migrated doc leaves off, with the docs command that puts it right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// The logical address of the doc or piece, `docs#<repo>/<slug>[/<container>/<key>]`.
    pub piece: String,
    /// What is off.
    pub what: String,
    /// The docs command that puts it right once the migration has run; empty when none applies.
    pub fix: String,
}

impl Issue {
    /// The one-line answer the upgrade hook and the audit print.
    #[must_use]
    pub fn line(&self) -> String {
        if self.fix.is_empty() {
            format!("{}: {}", self.piece, self.what)
        } else {
            format!("{}: {}; fix: {}", self.piece, self.what, self.fix)
        }
    }
}

/// One declaration defect of a stored record, kept by the lenient check a migrated record reads
/// under (required fields, one-of sets, and stored shapes are not enforced there).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Defect {
    /// A required declared field is absent.
    Missing {
        /// The container name.
        container: String,
        /// The field name.
        field: String,
    },
    /// A required list field holds no items.
    EmptyRequiredList {
        /// The container name.
        container: String,
        /// The field name.
        field: String,
    },
    /// A field value falls outside its one-of set.
    OutsideSet {
        /// The container name.
        container: String,
        /// The field name.
        field: String,
        /// The stored value.
        value: String,
        /// The allowed values.
        allowed: Vec<String>,
    },
    /// A field is stored in a shape other than its declared one.
    WrongShape {
        /// The container name.
        container: String,
        /// The field name.
        field: String,
        /// The stored shape.
        stored: String,
        /// The declared shape.
        declared: String,
    },
    /// A one-value line field carries several values.
    LineCarriesValues {
        /// The container name.
        container: String,
        /// The field name.
        field: String,
        /// How many values it carries.
        count: usize,
    },
    /// A field is not declared by the container.
    UndeclaredField {
        /// The container name.
        container: String,
        /// The field name.
        field: String,
    },
}

/// A record read leniently: its validated view plus every declaration defect found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    /// The record with every present declared field kept in its stored shape.
    pub validated: Validated,
    /// What is off against the declaration.
    pub defects: Vec<Defect>,
}

fn dash(name: &str) -> String {
    name.replace('_', "-")
}

/// A concrete value a fix command sets for a field: the first allowed value for a one-of field, a
/// whole number where the grammar names one, and a plain word otherwise.
#[must_use]
pub fn fix_value(field: &DeclField) -> String {
    if let Some(first) = field.one_of.first() {
        return first.clone();
    }
    if matches!(field.name.as_str(), "order" | "version" | "count") {
        return "1".to_string();
    }
    if field.name == "evidence" {
        return "symbol".to_string();
    }
    "restored".to_string()
}

fn key_field(name: &str) -> bool {
    matches!(
        name,
        "id" | "target"
            | "name"
            | "ref"
            | "stage"
            | "step"
            | "area"
            | "from"
            | "to"
            | "direction"
            | "key"
            | "repo"
            | "slug"
            | "kind"
    )
}

fn write_replace_fix(repo: &str, slug: &str, why: &str) -> String {
    format!("ctx docs write {repo} {slug} --replace --reason=\"{why}\" < <doc>")
}

/// The docs command that puts one defect right, as the audit and dry run name it.
#[must_use]
pub fn fix_for_defect(
    decl: &Decl,
    defect: &Defect,
    repo: &str,
    slug: &str,
    container: &str,
    key: &str,
) -> String {
    let Some((field, value)) = defect_field_and_value(decl, defect) else {
        return write_replace_fix(repo, slug, &format!("fix {container}"));
    };
    let flag = dash(&field);
    if key_field(&field) || key.is_empty() && container != "doc" {
        return write_replace_fix(repo, slug, &format!("fix field {field}"));
    }
    match container {
        "doc" => {
            if field == "description" || field == "role" || field == "upstream" || field == "parent"
            {
                format!("ctx docs header {repo} {slug} --{flag}={value}")
            } else if field == "sources" {
                format!("ctx docs header {repo} {slug} --add-source={value}")
            } else if field == "keywords" {
                format!("ctx docs header {repo} {slug} --add-keyword={value}")
            } else if field == "children" {
                format!("ctx docs header {repo} {slug} --add-child={value}")
            } else {
                write_replace_fix(repo, slug, &format!("fix field {field}"))
            }
        }
        "rule" => format!("ctx docs rule {repo} {slug} {key} --{flag}={value}"),
        "member_source" => write_replace_fix(repo, slug, &format!("fix field {field}")),
        "pitfalls" => format!("ctx docs pitfall {repo} {slug} {key} --{flag}={value}"),
        _ => format!("ctx docs entry {repo} {slug} {container} {key} --{flag}={value}"),
    }
}

fn defect_field_and_value(decl: &Decl, defect: &Defect) -> Option<(String, String)> {
    match defect {
        Defect::Missing { field, .. } => decl.field(field).map(|f| (field.clone(), fix_value(f))),
        Defect::EmptyRequiredList { field, .. } => {
            decl.field(field).map(|f| (field.clone(), fix_value(f)))
        }
        Defect::OutsideSet { field, allowed, .. } => {
            allowed.first().map(|first| (field.clone(), first.clone()))
        }
        Defect::WrongShape { field, .. } => {
            decl.field(field).map(|f| (field.clone(), fix_value(f)))
        }
        Defect::LineCarriesValues { field, .. } => {
            decl.field(field).map(|f| (field.clone(), fix_value(f)))
        }
        Defect::UndeclaredField { .. } => None,
    }
}

/// The what-is-off text of one defect, shared by the conversion and the audit.
#[must_use]
pub fn defect_what(defect: &Defect) -> String {
    match defect {
        Defect::Missing { container, field } => {
            format!("required field '{field}' is missing in container '{container}'")
        }
        Defect::EmptyRequiredList { container, field } => {
            format!("required list field '{field}' is empty in container '{container}'")
        }
        Defect::OutsideSet {
            field,
            value,
            allowed,
            ..
        } => format!(
            "field '{field}' value '{value}' is outside one-of {}",
            allowed.join("|")
        ),
        Defect::WrongShape {
            field,
            stored,
            declared,
            ..
        } => format!("field '{field}' is stored as a {stored}, declared {declared}"),
        Defect::LineCarriesValues { field, count, .. } => {
            format!("line field '{field}' carries {count} values")
        }
        Defect::UndeclaredField { container, field } => {
            format!("field '{field}' is not declared by container '{container}'")
        }
    }
}

/// The logical address of a doc or piece in the docs corpus.
#[must_use]
pub fn piece_address(repo: &str, slug: &str, container: &str, key: &str) -> String {
    match container {
        "doc" => format!("docs#{repo}/{slug}"),
        "member_source" => format!("docs#{repo}/{slug}/member_source/member_source"),
        _ if key.is_empty() => format!("docs#{repo}/{slug}/{container}"),
        _ => format!("docs#{repo}/{slug}/{container}/{key}"),
    }
}

/// The issues one record's declaration defects raise.
#[must_use]
pub fn issues_for_defects(
    decl: &Decl,
    defects: &[Defect],
    repo: &str,
    slug: &str,
    container: &str,
    key: &str,
) -> Vec<Issue> {
    defects
        .iter()
        .map(|defect| Issue {
            piece: piece_address(repo, slug, container, key),
            what: defect_what(defect),
            fix: fix_for_defect(decl, defect, repo, slug, container, key),
        })
        .collect()
}

/// The payload escape: backslash, newline, tab, carriage return written as two bytes.
#[must_use]
pub fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

/// The store record escape read back, a lone trailing backslash kept.
#[must_use]
pub fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let bytes = value.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            match bytes[i + 1] {
                b'\\' => {
                    out.push('\\');
                    i += 2;
                    continue;
                }
                b'n' => {
                    out.push('\n');
                    i += 2;
                    continue;
                }
                b't' => {
                    out.push('\t');
                    i += 2;
                    continue;
                }
                b'r' => {
                    out.push('\r');
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        let rest = &value[i..];
        if let Some(ch) = rest.chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

fn declared_name_ok(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_lowercase()
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

fn mechanical_name(name: &str) -> bool {
    MECHANICAL.contains(&name)
}

fn parse_name_ok(name: &str) -> bool {
    declared_name_ok(name) || mechanical_name(name)
}

/// One field as it stands in a stored record: a line field with its values, or a block field
/// with its body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RawField {
    /// A `name: "value"` field; a list repeats the line, one value each.
    Line {
        /// The field name.
        name: String,
        /// The values in read order.
        values: Vec<String>,
    },
    /// A `name ::` field and its two-space body.
    Block {
        /// The field name.
        name: String,
        /// The body with the two-space indent removed.
        body: String,
    },
}

impl RawField {
    /// The field's name.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            RawField::Line { name, .. } | RawField::Block { name, .. } => name,
        }
    }
}

/// A stored record: fields in encounter order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    /// The fields in read order.
    pub fields: Vec<RawField>,
}

fn block_header(line: &str) -> Option<&str> {
    let name = line.strip_suffix(" ::")?;
    if parse_name_ok(name) {
        Some(name)
    } else {
        None
    }
}

/// Parse stored record bytes into their raw fields.
///
/// # Errors
///
/// A line that is not a field, a name outside the record grammar, a repeated block, a field met
/// under two shapes, or a value that is not UTF-8.
pub fn parse(text: &[u8]) -> Result<Record, RecordError> {
    if text.is_empty() {
        return Ok(Record::default());
    }
    let body = std::str::from_utf8(text).map_err(|e| RecordError {
        message: format!("record is not UTF-8 at byte {}", e.valid_up_to()),
    })?;
    let mut lines: Vec<&str> = body.split('\n').collect();
    if body.ends_with('\n') {
        lines.pop();
    }
    let mut record = Record::default();
    let mut current: Option<usize> = None;
    let mut first_body_line = true;
    for (i0, raw) in lines.iter().enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let n = i0 + 1;
        if let Some(k) = current {
            if let Some(rest) = line.strip_prefix("  ") {
                if let Some(RawField::Block { body, .. }) = record.fields.get_mut(k) {
                    if !first_body_line {
                        body.push('\n');
                    }
                    body.push_str(rest);
                }
                first_body_line = false;
                continue;
            }
        }
        current = None;
        first_body_line = true;
        if let Some(name) = block_header(line) {
            if record.fields.iter().any(|f| f.name() == name) {
                return fail(format!("line {n}: field '{name}' appears twice"));
            }
            record.fields.push(RawField::Block {
                name: name.to_string(),
                body: String::new(),
            });
            current = Some(record.fields.len() - 1);
            continue;
        }
        let Some(marker) = line.find(": \"") else {
            return fail(format!("line {n}: malformed record line"));
        };
        if marker == 0 || line.len() < marker + 3 || !line.ends_with('"') {
            return fail(format!("line {n}: malformed record line"));
        }
        let name = &line[..marker];
        if !parse_name_ok(name) {
            return fail(format!("line {n}: bad field name '{name}'"));
        }
        let raw_value = &line[marker + 3..line.len() - 1];
        let value = unescape(raw_value);
        match record.fields.iter_mut().find(|f| f.name() == name) {
            Some(RawField::Line { values, .. }) => values.push(value),
            Some(RawField::Block { .. }) => {
                return fail(format!(
                    "line {n}: field '{name}' met twice under two shapes"
                ));
            }
            None => record.fields.push(RawField::Line {
                name: name.to_string(),
                values: vec![value],
            }),
        }
    }
    Ok(record)
}

fn emit_field(out: &mut String, field: &RawField) {
    match field {
        RawField::Line { name, values } => {
            for value in values {
                out.push_str(name);
                out.push_str(": \"");
                out.push_str(&escape(value));
                out.push_str("\"\n");
            }
        }
        RawField::Block { name, body } => {
            out.push_str(name);
            out.push_str(" ::\n");
            if body.is_empty() {
                return;
            }
            for line in body.split('\n') {
                out.push_str("  ");
                out.push_str(line);
                out.push('\n');
            }
        }
    }
}

impl Record {
    /// The raw field of a name.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&RawField> {
        self.fields.iter().find(|f| f.name() == name)
    }

    /// Emit the record in encounter order.
    #[must_use]
    pub fn emit(&self) -> Vec<u8> {
        let mut out = String::new();
        for field in &self.fields {
            emit_field(&mut out, field);
        }
        out.into_bytes()
    }

    /// Emit the record with the named fields first in that order, then the rest in encounter
    /// order.
    #[must_use]
    pub fn emit_ordered(&self, order: &[String]) -> Vec<u8> {
        let mut out = String::new();
        for name in order {
            if let Some(field) = self.field(name) {
                emit_field(&mut out, field);
            }
        }
        for field in &self.fields {
            if !order.iter().any(|name| name == field.name()) {
                emit_field(&mut out, field);
            }
        }
        out.into_bytes()
    }

    /// Check the record against a declaration and return its canonical fields.
    ///
    /// # Errors
    ///
    /// An undeclared field, a missing required field, a wrong shape, a value outside its
    /// one-of set, a malformed mechanical field, or an empty ref line.
    pub fn validate(&self, decl: &Decl) -> Result<Validated, RecordError> {
        for field in &self.fields {
            let name = field.name();
            if name == "ref" || mechanical_name(name) || decl.field(name).is_some() {
                continue;
            }
            return fail(format!(
                "field '{name}' is not declared by container '{}'",
                decl.name
            ));
        }
        let mut fields: Vec<(String, FieldValue)> = Vec::new();
        for declared in &decl.fields {
            let present = self.field(&declared.name);
            let Some(raw) = present else {
                if declared.required {
                    return fail(format!(
                        "required field '{}' is missing in container '{}'",
                        declared.name, decl.name
                    ));
                }
                continue;
            };
            let value = match (&declared.shape, raw) {
                (FieldShape::Line, RawField::Line { values, .. }) => {
                    // The see_also block's declared field is named `ref`, the same word the
                    // built-in reference lines use; the declared value comes first in canonical
                    // order and every later value is a built-in reference.
                    let declared_ref = declared.name == "ref";
                    if values.is_empty() || (!declared_ref && values.len() != 1) {
                        return fail(format!(
                            "line field '{}' carries {} values",
                            declared.name,
                            values.len()
                        ));
                    }
                    let value = values.first().cloned().unwrap_or_default();
                    check_one_of(declared, &value)?;
                    FieldValue::Line(value)
                }
                (FieldShape::Block, RawField::Block { body, .. }) => {
                    FieldValue::Block(body.clone())
                }
                (FieldShape::List, RawField::Line { values, .. }) => {
                    if values.is_empty() {
                        if declared.required {
                            return fail(format!(
                                "required list field '{}' is empty",
                                declared.name
                            ));
                        }
                        FieldValue::List(Vec::new())
                    } else {
                        for value in values {
                            check_one_of(declared, value)?;
                        }
                        FieldValue::List(values.clone())
                    }
                }
                (FieldShape::Line, RawField::Block { .. })
                | (FieldShape::List, RawField::Block { .. }) => {
                    return fail(format!(
                        "field '{}' is stored as a block, declared {}",
                        declared.name,
                        declared.shape.shape_name()
                    ));
                }
                (FieldShape::Block, RawField::Line { .. }) => {
                    return fail(format!(
                        "field '{}' is stored as a line, declared block",
                        declared.name
                    ));
                }
            };
            fields.push((declared.name.clone(), value));
        }
        let refs = match self.field("ref") {
            None => Vec::new(),
            Some(RawField::Line { values, .. }) => {
                let start = usize::from(decl.field("ref").is_some());
                let rest = values.get(start..).unwrap_or_default();
                if rest.iter().any(String::is_empty) {
                    return fail("a ref line is empty");
                }
                rest.to_vec()
            }
            Some(RawField::Block { .. }) => return fail("field 'ref' must be a line field"),
        };
        let mechanical = self.parse_mechanical()?;
        Ok(Validated {
            fields,
            refs,
            mechanical,
        })
    }

    /// Read the record against a declaration without enforcing its required fields, one-of
    /// sets, or stored shapes: every declared field present is kept as stored, and each defect
    /// is reported in the returned list. The four mechanical fields must still be valid.
    ///
    /// # Errors
    ///
    /// A malformed mechanical field.
    pub fn validate_lenient(&self, decl: &Decl) -> Result<Checked, RecordError> {
        let mut defects: Vec<Defect> = Vec::new();
        for field in &self.fields {
            let name = field.name();
            if name == "ref" || mechanical_name(name) || decl.field(name).is_some() {
                continue;
            }
            defects.push(Defect::UndeclaredField {
                container: decl.name.clone(),
                field: name.to_string(),
            });
        }
        let mut fields: Vec<(String, FieldValue)> = Vec::new();
        for declared in &decl.fields {
            let Some(raw) = self.field(&declared.name) else {
                if declared.required {
                    defects.push(Defect::Missing {
                        container: decl.name.clone(),
                        field: declared.name.clone(),
                    });
                }
                continue;
            };
            let value = match (&declared.shape, raw) {
                (FieldShape::Line, RawField::Line { values, .. }) => {
                    let declared_ref = declared.name == "ref";
                    if values.len() != 1 && (values.is_empty() || !declared_ref) {
                        defects.push(Defect::LineCarriesValues {
                            container: decl.name.clone(),
                            field: declared.name.clone(),
                            count: values.len(),
                        });
                    }
                    let value = values.first().cloned().unwrap_or_default();
                    if !declared.one_of.is_empty()
                        && !declared.one_of.iter().any(|allowed| allowed == &value)
                    {
                        defects.push(Defect::OutsideSet {
                            container: decl.name.clone(),
                            field: declared.name.clone(),
                            value: value.clone(),
                            allowed: declared.one_of.clone(),
                        });
                    }
                    FieldValue::Line(value)
                }
                (FieldShape::Block, RawField::Block { body, .. }) => {
                    FieldValue::Block(body.clone())
                }
                (FieldShape::List, RawField::Line { values, .. }) => {
                    if values.is_empty() {
                        if declared.required {
                            defects.push(Defect::EmptyRequiredList {
                                container: decl.name.clone(),
                                field: declared.name.clone(),
                            });
                        }
                        FieldValue::List(Vec::new())
                    } else {
                        if !declared.one_of.is_empty() {
                            for value in values {
                                if !declared.one_of.iter().any(|allowed| allowed == value) {
                                    defects.push(Defect::OutsideSet {
                                        container: decl.name.clone(),
                                        field: declared.name.clone(),
                                        value: value.clone(),
                                        allowed: declared.one_of.clone(),
                                    });
                                }
                            }
                        }
                        FieldValue::List(values.clone())
                    }
                }
                (FieldShape::Line, RawField::Block { body, .. }) => {
                    defects.push(Defect::WrongShape {
                        container: decl.name.clone(),
                        field: declared.name.clone(),
                        stored: "block".to_string(),
                        declared: "line".to_string(),
                    });
                    FieldValue::Block(body.clone())
                }
                (FieldShape::Block, RawField::Line { values, .. }) => {
                    defects.push(Defect::WrongShape {
                        container: decl.name.clone(),
                        field: declared.name.clone(),
                        stored: "line".to_string(),
                        declared: "block".to_string(),
                    });
                    FieldValue::Line(values.first().cloned().unwrap_or_default())
                }
                (FieldShape::List, RawField::Block { body, .. }) => {
                    defects.push(Defect::WrongShape {
                        container: decl.name.clone(),
                        field: declared.name.clone(),
                        stored: "block".to_string(),
                        declared: "list".to_string(),
                    });
                    FieldValue::Block(body.clone())
                }
            };
            fields.push((declared.name.clone(), value));
        }
        let refs = match self.field("ref") {
            None => Vec::new(),
            Some(RawField::Line { values, .. }) => {
                let start = usize::from(decl.field("ref").is_some());
                let rest = values.get(start..).unwrap_or_default();
                rest.iter()
                    .filter(|value| !value.is_empty())
                    .cloned()
                    .collect()
            }
            Some(RawField::Block { .. }) => Vec::new(),
        };
        let mechanical = self.parse_mechanical()?;
        Ok(Checked {
            validated: Validated {
                fields,
                refs,
                mechanical,
            },
            defects,
        })
    }

    fn mechanical_line(&self, name: &str) -> Result<Option<String>, RecordError> {
        match self.field(name) {
            None => Ok(None),
            Some(RawField::Line { values, .. }) => {
                if values.len() != 1 {
                    return fail(format!(
                        "mechanical field '{name}' appears {} times",
                        values.len()
                    ));
                }
                Ok(values.first().cloned())
            }
            Some(RawField::Block { .. }) => {
                fail(format!("mechanical field '{name}' must be a line field"))
            }
        }
    }

    fn parse_mechanical(&self) -> Result<Mechanical, RecordError> {
        let born = self.mechanical_line("_born")?;
        let changed = self.mechanical_line("_changed")?;
        if let Some(born) = &born {
            check_timestamp("_born", born)?;
        }
        if let Some(changed) = &changed {
            check_timestamp("_changed", changed)?;
        }
        let change = self
            .mechanical_line("_change")?
            .ok_or_else(|| RecordError {
                message: "mechanical field '_change' is missing".to_string(),
            })?;
        if !matches!(change.as_str(), "changed" | "wrong" | "not_said") {
            return fail(format!(
                "'_change' takes changed, wrong, or not_said (got '{change}')"
            ));
        }
        let version_text = self
            .mechanical_line("_version")?
            .ok_or_else(|| RecordError {
                message: "mechanical field '_version' is missing".to_string(),
            })?;
        let version = version_text.parse::<u64>().map_err(|_| RecordError {
            message: format!(
                "'_version' must be a positive decimal integer (got '{version_text}')"
            ),
        })?;
        if version == 0 || version_text.starts_with('+') {
            return fail(format!(
                "'_version' must be a positive decimal integer (got '{version_text}')"
            ));
        }
        Ok(Mechanical {
            born,
            changed,
            change,
            version,
        })
    }
}

fn check_one_of(field: &DeclField, value: &str) -> Result<(), RecordError> {
    if field.one_of.is_empty() || field.one_of.iter().any(|allowed| allowed == value) {
        return Ok(());
    }
    fail(format!(
        "field '{}' value '{value}' is outside one-of {}",
        field.name,
        field.one_of.join("|")
    ))
}

/// Check the RFC 3339 UTC spelling with six fractional digits, as table 3 section 2.2 pins it.
pub fn check_timestamp(name: &str, value: &str) -> Result<(), RecordError> {
    let bytes = value.as_bytes();
    let shape = bytes.len() == 27
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b'T'
        && bytes[19] == b'.'
        && bytes[26] == b'Z'
        && matches!(bytes[0..4], [d0, d1, d2, d3] if [d0,d1,d2,d3].iter().all(u8::is_ascii_digit))
        && matches!(bytes[5..7], [d0, d1] if d0.is_ascii_digit() && d1.is_ascii_digit())
        && matches!(bytes[8..10], [d0, d1] if d0.is_ascii_digit() && d1.is_ascii_digit())
        && matches!(bytes[11..13], [d0, d1] if d0.is_ascii_digit() && d1.is_ascii_digit())
        && matches!(bytes[14..16], [d0, d1] if d0.is_ascii_digit() && d1.is_ascii_digit())
        && matches!(bytes[17..19], [d0, d1] if d0.is_ascii_digit() && d1.is_ascii_digit())
        && bytes[20..26].iter().all(u8::is_ascii_digit);
    if !shape {
        return fail(format!(
            "'{name}' must be RFC 3339 UTC with six fractional digits (got '{value}')"
        ));
    }
    let number = |range: std::ops::Range<usize>| -> u32 {
        value
            .get(range)
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0)
    };
    let month = number(5..7);
    let day = number(8..10);
    let hour = number(11..13);
    let minute = number(14..16);
    let second = number(17..19);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return fail(format!(
            "'{name}' carries an out-of-range date or time (got '{value}')"
        ));
    }
    Ok(())
}

/// One declared field's shape in stored records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldShape {
    /// A `name: "value"` line field.
    Line,
    /// A `name ::` block field.
    Block,
    /// A line field repeated once per item.
    List,
}

impl FieldShape {
    /// The declaration's word for the shape.
    #[must_use]
    pub fn shape_name(self) -> &'static str {
        match self {
            FieldShape::Line => "line",
            FieldShape::Block => "block",
            FieldShape::List => "list",
        }
    }
}

/// One declared field from a declaration record's `fields` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclField {
    /// The field name.
    pub name: String,
    /// Required on every record.
    pub required: bool,
    /// The field's stored shape.
    pub shape: FieldShape,
    /// The values a one-of field admits.
    pub one_of: Vec<String>,
    /// The default, when the declaration gives one.
    pub default: Option<String>,
    /// The trailing `never`: the field never changes after birth.
    pub never: bool,
}

impl DeclField {
    /// Read one field line of the declaration grammar.
    ///
    /// # Errors
    ///
    /// A name outside the field rule, missing presence or shape words, an unknown clause, or an
    /// empty one-of set or value.
    pub fn parse(line: &str) -> Result<Self, RecordError> {
        let Some(colon) = line.find(':') else {
            return fail(format!("field line has no colon: '{line}'"));
        };
        if colon == 0 {
            return fail(format!("field line malformed: '{line}'"));
        }
        let name = line.get(..colon).unwrap_or_default();
        if !declared_name_ok(name) {
            return fail(format!("field name '{name}' is invalid"));
        }
        if line.ends_with(' ') || line.contains("  ") {
            return fail(format!(
                "field line has doubled or trailing spaces: '{line}'"
            ));
        }
        if line.contains('\n') || line.contains('\r') || line.contains('\t') {
            return fail(format!("field line carries a control byte: '{line:?}'"));
        }
        let rest = line.get(colon + 1..).unwrap_or_default().trim_start();
        let mut words = rest.split(' ').filter(|w| !w.is_empty()).peekable();
        let Some(presence) = words.next() else {
            return fail(format!("field line '{line}' has no presence"));
        };
        let required = match presence {
            "required" => true,
            "optional" => false,
            other => {
                return fail(format!(
                    "field '{name}' presence '{other}' is not required or optional"
                ))
            }
        };
        let Some(shape_word) = words.next() else {
            return fail(format!("field line '{line}' has no shape"));
        };
        let mut shape = match shape_word {
            "line" => FieldShape::Line,
            "block" => FieldShape::Block,
            "list" => FieldShape::List,
            other => {
                return fail(format!(
                    "field '{name}' shape '{other}' is not line or block"
                ))
            }
        };
        let mut remaining: Vec<&str> = words.collect();
        if shape == FieldShape::Line && remaining.first() == Some(&"list") {
            shape = FieldShape::List;
            remaining.remove(0);
        }
        if remaining.last() == Some(&"never") {
            remaining.pop();
        }
        let never = line.ends_with(" never");
        let mut one_of: Vec<String> = Vec::new();
        let mut default: Option<String> = None;
        let mut at = 0;
        if remaining.get(at) == Some(&"one-of") {
            at += 1;
            let Some(set) = remaining.get(at) else {
                return fail(format!("field '{name}' one-of names no values"));
            };
            at += 1;
            if set.is_empty()
                || set
                    .split('|')
                    .any(|v| v.is_empty() || v.chars().any(char::is_whitespace))
            {
                return fail(format!("field '{name}' one-of set '{set}' is malformed"));
            }
            one_of = set.split('|').map(str::to_string).collect();
        }
        if remaining.get(at) == Some(&"default") {
            at += 1;
            let Some(value) = remaining.get(at) else {
                return fail(format!("field '{name}' default names no value"));
            };
            at += 1;
            default = Some((*value).to_string());
        }
        if at != remaining.len() {
            return fail(format!(
                "field '{name}' has an unknown clause '{}'",
                remaining.get(at).copied().unwrap_or_default()
            ));
        }
        if shape == FieldShape::Block && (!one_of.is_empty() || default.is_some()) {
            return fail(format!("block field '{name}' carries one-of or default"));
        }
        if shape == FieldShape::List && default.is_some() {
            return fail(format!("list field '{name}' carries a default"));
        }
        if let Some(value) = &default {
            if !one_of.is_empty() && !one_of.iter().any(|v| v == value) {
                return fail(format!(
                    "field '{name}' default '{value}' is outside its one-of set"
                ));
            }
        }
        Ok(DeclField {
            name: name.to_string(),
            required,
            shape,
            one_of,
            default,
            never,
        })
    }

    /// Render the field line in the declaration grammar the core reads (`line list` for a list).
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = format!(
            "{}: {} {}",
            self.name,
            if self.required {
                "required"
            } else {
                "optional"
            },
            match self.shape {
                FieldShape::Line => "line",
                FieldShape::Block => "block",
                FieldShape::List => "line list",
            }
        );
        if !self.one_of.is_empty() {
            out.push_str(" one-of ");
            out.push_str(&self.one_of.join("|"));
        }
        if let Some(default) = &self.default {
            out.push_str(" default ");
            out.push_str(default);
        }
        if self.never {
            out.push_str(" never");
        }
        out
    }
}

/// The four mechanical values of a record; unknown times are absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mechanical {
    /// `_born`, absent where the birth time is unknown.
    pub born: Option<String>,
    /// `_changed`, absent where the change time is unknown.
    pub changed: Option<String>,
    /// `_change`, one of changed, wrong, or not_said.
    pub change: String,
    /// `_version`, the positive decimal version.
    pub version: u64,
}

impl Mechanical {
    /// A declaration file's mechanical fields, born and changed at one reading.
    #[must_use]
    pub fn at_birth(time: &str) -> Self {
        Mechanical {
            born: Some(time.to_string()),
            changed: Some(time.to_string()),
            change: "not_said".to_string(),
            version: 1,
        }
    }

    /// A migrated record's mechanical fields: unknown times omitted, `_change` not said, and
    /// version one. The shared migrated landing path fills these stored bytes.
    #[must_use]
    pub fn unknown() -> Self {
        Mechanical {
            born: None,
            changed: None,
            change: "not_said".to_string(),
            version: 1,
        }
    }
}

/// One validated field value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldValue {
    /// A line field's value.
    Line(String),
    /// A block field's body.
    Block(String),
    /// A list field's items.
    List(Vec<String>),
}

/// A record checked against its declaration: present fields in declaration order, refs, and the
/// mechanical fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Validated {
    /// Present declared fields in declaration order.
    pub fields: Vec<(String, FieldValue)>,
    /// Built-in ref lines in read order.
    pub refs: Vec<String>,
    /// The mechanical fields.
    pub mechanical: Mechanical,
}

impl Validated {
    /// The value of a present field.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&FieldValue> {
        self.fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, value)| value)
    }

    /// A line field's value or an empty string.
    #[must_use]
    pub fn line(&self, name: &str) -> &str {
        match self.field(name) {
            Some(FieldValue::Line(value)) => value,
            _ => "",
        }
    }

    /// A line field's optional value.
    #[must_use]
    pub fn line_opt(&self, name: &str) -> Option<&str> {
        match self.field(name) {
            Some(FieldValue::Line(value)) => Some(value),
            _ => None,
        }
    }

    /// A block field's body.
    #[must_use]
    pub fn block(&self, name: &str) -> Option<&str> {
        match self.field(name) {
            Some(FieldValue::Block(value)) => Some(value),
            _ => None,
        }
    }

    /// A list field's items (empty when absent or another shape).
    #[must_use]
    pub fn list(&self, name: &str) -> Vec<&str> {
        match self.field(name) {
            Some(FieldValue::List(items)) => items.iter().map(String::as_str).collect(),
            _ => Vec::new(),
        }
    }

    /// Set or replace a line field, keeping declaration order when the declaration names it.
    pub fn set_line(&mut self, name: &str, value: String) {
        self.set_value(name, FieldValue::Line(value));
    }

    /// Set or replace a field's value.
    pub fn set_value(&mut self, name: &str, value: FieldValue) {
        if let Some((_, existing)) = self.fields.iter_mut().find(|(field, _)| field == name) {
            *existing = value;
        } else {
            self.fields.push((name.to_string(), value));
        }
    }

    /// Emit the canonical stored bytes: declared fields in declaration order, then built-in ref
    /// lines, then `_born`, `_changed`, `_change`, `_version`.
    #[must_use]
    pub fn emit(&self, decl: &Decl) -> Vec<u8> {
        let mut out = String::new();
        for declared in &decl.fields {
            let Some(value) = self.field(&declared.name) else {
                continue;
            };
            match value {
                FieldValue::Line(text) => emit_line(&mut out, &declared.name, text),
                FieldValue::Block(body) => emit_block(&mut out, &declared.name, body),
                FieldValue::List(items) => {
                    for item in items {
                        emit_line(&mut out, &declared.name, item);
                    }
                }
            }
        }
        for reference in &self.refs {
            emit_line(&mut out, "ref", reference);
        }
        if let Some(born) = &self.mechanical.born {
            emit_line(&mut out, "_born", born);
        }
        if let Some(changed) = &self.mechanical.changed {
            emit_line(&mut out, "_changed", changed);
        }
        emit_line(&mut out, "_change", &self.mechanical.change);
        emit_line(&mut out, "_version", &self.mechanical.version.to_string());
        out.into_bytes()
    }

    /// Emit the record's content alone: declared fields in declaration order then built-in ref
    /// lines, without the four mechanical fields the shared logic fills.
    #[must_use]
    pub fn emit_content(&self, decl: &Decl) -> Vec<u8> {
        let mut out = String::new();
        for declared in &decl.fields {
            let Some(value) = self.field(&declared.name) else {
                continue;
            };
            match value {
                FieldValue::Line(text) => emit_line(&mut out, &declared.name, text),
                FieldValue::Block(body) => emit_block(&mut out, &declared.name, body),
                FieldValue::List(items) => {
                    for item in items {
                        emit_line(&mut out, &declared.name, item);
                    }
                }
            }
        }
        for reference in &self.refs {
            emit_line(&mut out, "ref", reference);
        }
        out.into_bytes()
    }

    /// Check the declaration's never rule against an earlier version of the same record: a
    /// declared field carrying the trailing `never` must stand unchanged.
    ///
    /// # Errors
    ///
    /// A field the declaration marks `never` changed its value.
    pub fn check_never(&self, old: &Validated, decl: &Decl) -> Result<(), RecordError> {
        for field in decl.fields.iter().filter(|f| f.never) {
            let before = old.field(&field.name);
            let after = self.field(&field.name);
            if before != after {
                return fail(format!(
                    "field '{}' never changes in container '{}'",
                    field.name, decl.name
                ));
            }
        }
        Ok(())
    }
}

fn emit_line(out: &mut String, name: &str, value: &str) {
    out.push_str(name);
    out.push_str(": \"");
    out.push_str(&escape(value));
    out.push_str("\"\n");
}

fn emit_block(out: &mut String, name: &str, body: &str) {
    out.push_str(name);
    out.push_str(" ::\n");
    if body.is_empty() {
        return;
    }
    for line in body.split('\n') {
        out.push_str("  ");
        out.push_str(line);
        out.push('\n');
    }
}

/// A container declaration record: identity, description, minting, fields, moves, remove rule,
/// and its mechanical fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decl {
    /// The module namespace.
    pub module: String,
    /// The parent container path, empty at top level.
    pub parent: String,
    /// The container name.
    pub name: String,
    /// One line describing the container.
    pub description: String,
    /// `given` or `generated`.
    pub minting: String,
    /// The declared fields in declaration order.
    pub fields: Vec<DeclField>,
    /// The status move lines, in declaration order.
    pub moves: Vec<String>,
    /// The declaration's one line about removal: `None` removed with the name retired,
    /// `Some("never")` never removed, `Some("free")` removed with the name free again.
    pub remove: Option<String>,
    /// The declaration record's mechanical fields.
    pub mechanical: Mechanical,
}

impl Decl {
    /// The declared field of a name.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&DeclField> {
        self.fields.iter().find(|f| f.name == name)
    }

    /// Whether the declaration states that a record of this container is never removed.
    #[must_use]
    pub fn remove_never(&self) -> bool {
        self.remove.as_deref() == Some("never")
    }

    /// Whether the declaration states that a removed record's name is free again.
    #[must_use]
    pub fn remove_free(&self) -> bool {
        self.remove.as_deref() == Some("free")
    }

    /// Parse a declaration record's stored bytes.
    ///
    /// # Errors
    ///
    /// An unknown field, a malformed required/identity field, a malformed field or move line, a
    /// remove line other than `never` or `free`, or malformed mechanical fields.
    pub fn parse(text: &[u8]) -> Result<Self, RecordError> {
        let record = parse(text)?;
        Self::from_record(&record)
    }

    fn from_record(record: &Record) -> Result<Self, RecordError> {
        let known = [
            "module",
            "parent",
            "name",
            "description",
            "minting",
            "fields",
            "moves",
            "remove",
        ];
        for field in &record.fields {
            let name = field.name();
            if !known.contains(&name) && !mechanical_name(name) {
                return fail(format!("unknown declaration field '{name}'"));
            }
            if let RawField::Block { name, .. } = field {
                return fail(format!("declaration field '{name}' must be a line field"));
            }
        }
        let required_line = |name: &str| -> Result<String, RecordError> {
            match record.field(name) {
                Some(RawField::Line { values, .. }) if values.len() == 1 => {
                    Ok(values.first().cloned().unwrap_or_default())
                }
                Some(_) => fail(format!("declaration field '{name}' must be one line value")),
                None => fail(format!("declaration field '{name}' is missing")),
            }
        };
        let module = required_line("module")?;
        let parent = required_line("parent")?;
        let name = required_line("name")?;
        let description = required_line("description")?;
        let minting = required_line("minting")?;
        if module.is_empty() || name.is_empty() {
            return fail("declaration module and name must not be empty");
        }
        if minting != "given" && minting != "generated" {
            return fail(format!(
                "declaration minting '{minting}' is not given or generated"
            ));
        }
        let mut fields = Vec::new();
        if let Some(raw) = record.field("fields") {
            match raw {
                RawField::Line { values, .. } => {
                    for line in values {
                        let field = DeclField::parse(line)?;
                        if fields.iter().any(|f: &DeclField| f.name == field.name) {
                            return fail(format!("declared field '{}' appears twice", field.name));
                        }
                        fields.push(field);
                    }
                }
                RawField::Block { .. } => return fail("declaration field 'fields' must be lines"),
            }
        }
        let mut moves = Vec::new();
        if let Some(raw) = record.field("moves") {
            match raw {
                RawField::Line { values, .. } => {
                    for line in values {
                        if line.is_empty() {
                            return fail("a moves line is empty");
                        }
                        moves.push(line.clone());
                    }
                }
                RawField::Block { .. } => return fail("declaration field 'moves' must be lines"),
            }
        }
        let remove = match record.field("remove") {
            None => None,
            Some(RawField::Line { values, .. }) if values.len() == 1 => {
                let value = values.first().cloned().unwrap_or_default();
                if value != "never" && value != "free" {
                    return fail(format!(
                        "declaration remove line takes 'never' or 'free' (got '{value}')"
                    ));
                }
                Some(value)
            }
            Some(_) => return fail("declaration field 'remove' must be one line value"),
        };
        let mechanical = record.parse_mechanical()?;
        Ok(Decl {
            module,
            parent,
            name,
            description,
            minting,
            fields,
            moves,
            remove,
            mechanical,
        })
    }

    /// Emit the declaration in the declaration record's field order: module, parent, name,
    /// description, minting, fields lines, moves lines, remove line, then the mechanical fields.
    #[must_use]
    pub fn emit(&self) -> Vec<u8> {
        let mut out = String::new();
        emit_line(&mut out, "module", &self.module);
        emit_line(&mut out, "parent", &self.parent);
        emit_line(&mut out, "name", &self.name);
        emit_line(&mut out, "description", &self.description);
        emit_line(&mut out, "minting", &self.minting);
        for field in &self.fields {
            emit_line(&mut out, "fields", &field.render());
        }
        for line in &self.moves {
            emit_line(&mut out, "moves", line);
        }
        if let Some(remove) = &self.remove {
            emit_line(&mut out, "remove", remove);
        }
        if let Some(born) = &self.mechanical.born {
            emit_line(&mut out, "_born", born);
        }
        if let Some(changed) = &self.mechanical.changed {
            emit_line(&mut out, "_changed", changed);
        }
        emit_line(&mut out, "_change", &self.mechanical.change);
        emit_line(&mut out, "_version", &self.mechanical.version.to_string());
        out.into_bytes()
    }

    /// Check that the declaration's identity names the namespace and key it stands at.
    ///
    /// # Errors
    ///
    /// The module, parent, or name differs from the expected identity.
    pub fn check_identity(
        &self,
        module: &str,
        parent: &str,
        name: &str,
    ) -> Result<(), RecordError> {
        if self.module != module || self.parent != parent || self.name != name {
            return fail(format!(
                "declaration identity is {}:{}:{} not {module}:{parent}:{name}",
                self.module, self.parent, self.name
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_round_trips_the_stored_grammar() {
        let text = b"objective: \"Ship the door\"\nwhat ::\n  line one\n  line two\nref: \"unit#u/entry/e\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"changed\"\n_version: \"2\"\n";
        let record = parse(text).expect("parse");
        assert_eq!(record.emit(), text);
        assert_eq!(
            record.field("what"),
            Some(&RawField::Block {
                name: "what".to_string(),
                body: "line one\nline two".to_string(),
            })
        );
        assert_eq!(
            parse(b"name: \"a\\n\\t\\r\\\\b\"\n")
                .expect("esc")
                .field("name"),
            Some(&RawField::Line {
                name: "name".to_string(),
                values: vec!["a\n\t\r\\b".to_string()],
            })
        );
    }

    #[test]
    fn a_record_refuses_malformed_lines_and_shapes() {
        assert!(parse(b"bad line\n").is_err());
        assert!(parse(b"_unknown: \"x\"\n").is_err());
        assert!(parse(b"a ::\n  one\na: \"two\"\n").is_err());
        assert!(parse(b"a ::\n  one\na ::\n  two\n").is_err());
    }

    #[test]
    fn declarations_parse_and_emit_in_their_field_order() {
        let text = b"module: \"ideas\"\nparent: \"\"\nname: \"idea\"\ndescription: \"one idea\"\nminting: \"given\"\nfields: \"what: required block\"\nfields: \"status: optional line one-of OPEN|PICKED|DROPPED default OPEN\"\nfields: \"dumped: optional line default today never\"\nmoves: \"pick from OPEN to PICKED needs picked_by\"\nremove: \"never\"\n_born: \"2026-12-20T08:00:00.000000Z\"\n_changed: \"2026-12-20T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
        let decl = Decl::parse(text).expect("decl");
        assert_eq!(decl.emit(), text);
        assert!(decl.remove_never());
        assert!(!decl.remove_free());
        let free = String::from_utf8_lossy(text)
            .replacen("remove: \"never\"", "remove: \"free\"", 1)
            .into_bytes();
        let free_decl = Decl::parse(&free).expect("free decl");
        assert_eq!(free_decl.emit(), free);
        assert!(free_decl.remove_free());
        assert!(!free_decl.remove_never());
        assert_eq!(decl.fields[0].shape, FieldShape::Block);
        assert_eq!(decl.fields[1].one_of.len(), 3);
        assert!(decl.fields[2].never);
    }

    #[test]
    fn list_lines_render_core_compatible_and_parse_both_forms() {
        let core = DeclField::parse("sources: optional line list").expect("core form");
        let table = DeclField::parse("sources: optional list").expect("table form");
        assert_eq!(core, table);
        assert_eq!(core.render(), "sources: optional line list");
        assert_eq!(
            DeclField::parse("kind: required line one-of a|b never")
                .expect("never one-of")
                .render(),
            "kind: required line one-of a|b never"
        );
    }
}
