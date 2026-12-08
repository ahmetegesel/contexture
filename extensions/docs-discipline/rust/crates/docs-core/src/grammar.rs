//! The corpus grammar: the `#%` machine-readable schema the write verbs and the audit read,
//! and the agreement check that keeps the schema, the prose shapes above it, and the audit's
//! own kind and block lists saying one thing.

use std::collections::{BTreeMap, BTreeSet};

/// One header field the schema declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderField {
    /// The field name.
    pub name: Vec<u8>,
    /// `word`, `text`, `list`, `enum`, `int`, `id`, or `bare`.
    pub ty: Vec<u8>,
    /// `required`, `optional`, or `new`.
    pub presence: Vec<u8>,
}

/// One block the schema declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockSchema {
    /// The block's name without `@`.
    pub name: Vec<u8>,
    /// `map` or `list`.
    pub shape: Vec<u8>,
    /// A list block's head field.
    pub first: Vec<u8>,
    /// `id`, a field name, `<f1>+<f2>`, or `none`.
    pub key: Vec<u8>,
    /// The block's creation position.
    pub order: Option<u32>,
}

/// One field the schema declares, expanded per block a `|` line names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldSchema {
    /// The block the field belongs to.
    pub block: Vec<u8>,
    /// The field name.
    pub name: Vec<u8>,
    /// `word`, `text`, `list`, `enum`, `int`, `id`, or `bare`.
    pub ty: Vec<u8>,
    /// `required`, `optional`, or `new`.
    pub presence: Vec<u8>,
    /// An enum's values, in schema order.
    pub values: Vec<Vec<u8>>,
}

/// One `requires` line: the kinds, and the header field they require.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requires {
    /// The doc kinds the requirement names.
    pub kinds: Vec<Vec<u8>>,
    /// The header field they require.
    pub field: Vec<u8>,
}

/// One `allows` line: the kinds, and the blocks they carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allows {
    /// The doc kinds the line names.
    pub kinds: Vec<Vec<u8>>,
    /// The blocks they carry.
    pub blocks: Vec<Vec<u8>>,
}

/// The parsed `#%` schema, every line kept in its file order where that order means
/// something (a field's position, a block's creation order).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Grammar {
    /// The doc kinds.
    pub kinds: BTreeSet<Vec<u8>>,
    /// The header fields, in schema order.
    pub header: Vec<HeaderField>,
    /// Every schema field, in schema order.
    pub fields: Vec<FieldSchema>,
    /// Every schema block, in schema order.
    pub blocks: Vec<BlockSchema>,
    /// `requires` lines: the kinds, then the header field they require.
    pub requires: Vec<Requires>,
    /// `allows` lines: the kinds, then the blocks they carry.
    pub allows: Vec<Allows>,
}

impl Grammar {
    /// Read the schema's `#%` lines out of the grammar asset; prose and comment lines are
    /// left to the agreement check.
    ///
    /// # Errors
    ///
    /// A malformed schema line: the line itself, so a broken asset names itself.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut g = Self::default();
        for line in text.lines() {
            let Some(rest) = line.strip_prefix("#% ") else {
                continue;
            };
            let words: Vec<&str> = rest.split_whitespace().collect();
            let Some(directive) = words.first() else {
                continue;
            };
            match *directive {
                "kinds" => {
                    for k in &words[1..] {
                        g.kinds.insert(k.as_bytes().to_vec());
                    }
                }
                "header" => {
                    if words.len() < 4 {
                        return Err(format!("schema header line malformed: {line}"));
                    }
                    g.header.push(HeaderField {
                        name: words[1].as_bytes().to_vec(),
                        ty: words[2].as_bytes().to_vec(),
                        presence: words[3].as_bytes().to_vec(),
                    });
                }
                "requires" => {
                    let Some(at) = words.iter().position(|w| *w == "header") else {
                        return Err(format!(
                            "schema requires line names no header field: {line}"
                        ));
                    };
                    let kinds = words[1..at].iter().map(|w| w.as_bytes().to_vec()).collect();
                    let Some(field) = words.get(at + 1) else {
                        return Err(format!(
                            "schema requires line names no header field: {line}"
                        ));
                    };
                    g.requires.push(Requires {
                        kinds,
                        field: field.as_bytes().to_vec(),
                    });
                }
                "block" => {
                    if words.len() < 3 {
                        return Err(format!("schema block line malformed: {line}"));
                    }
                    let mut block = BlockSchema {
                        name: words[1].as_bytes().to_vec(),
                        shape: words[2].as_bytes().to_vec(),
                        first: Vec::new(),
                        key: Vec::new(),
                        order: None,
                    };
                    for word in &words[3..] {
                        if let Some(v) = word.strip_prefix("first=") {
                            block.first = v.as_bytes().to_vec();
                        } else if let Some(v) = word.strip_prefix("key=") {
                            block.key = v.as_bytes().to_vec();
                        } else if let Some(v) = word.strip_prefix("order=") {
                            block.order = v.parse().ok();
                        }
                    }
                    g.blocks.push(block);
                }
                "field" => {
                    if words.len() < 5 {
                        return Err(format!("schema field line malformed: {line}"));
                    }
                    let mut values = Vec::new();
                    if words[3] == "enum" {
                        values = words[5..].iter().map(|w| w.as_bytes().to_vec()).collect();
                        if values.is_empty() {
                            return Err(format!("schema enum line lists no values: {line}"));
                        }
                    }
                    for block in words[1].split('|') {
                        g.fields.push(FieldSchema {
                            block: block.as_bytes().to_vec(),
                            name: words[2].as_bytes().to_vec(),
                            ty: words[3].as_bytes().to_vec(),
                            presence: words[4].as_bytes().to_vec(),
                            values: values.clone(),
                        });
                    }
                }
                "allows" => {
                    let Some(at) = words.iter().position(|w| *w == "blocks") else {
                        return Err(format!("schema allows line names no blocks: {line}"));
                    };
                    let kinds = words[1..at].iter().map(|w| w.as_bytes().to_vec()).collect();
                    let blocks = words[at + 1..]
                        .iter()
                        .map(|w| w.as_bytes().to_vec())
                        .collect();
                    g.allows.push(Allows { kinds, blocks });
                }
                other => return Err(format!("schema directive unknown: {other}")),
            }
        }
        Ok(g)
    }

    /// The pitfall fields the audit requires, in schema order (the id comes from the entry
    /// head and is present by definition).
    #[must_use]
    pub fn pitfall_required(&self) -> Vec<Vec<u8>> {
        self.fields
            .iter()
            .filter(|f| f.block == b"pitfalls" && f.presence == b"required")
            .map(|f| f.name.clone())
            .collect()
    }

    /// The pitfall enums and their value sets, in schema order.
    #[must_use]
    pub fn pitfall_enums(&self) -> Vec<(Vec<u8>, Vec<Vec<u8>>)> {
        self.fields
            .iter()
            .filter(|f| f.block == b"pitfalls" && f.ty == b"enum")
            .map(|f| (f.name.clone(), f.values.clone()))
            .collect()
    }

    /// The block schema a name addresses.
    #[must_use]
    pub fn block(&self, name: &[u8]) -> Option<&BlockSchema> {
        self.blocks.iter().find(|b| b.name == name)
    }
}

/// The prose shapes above the schema, parsed just far enough to compare them.
#[derive(Debug, Clone, Default)]
struct Prose {
    kinds: BTreeSet<Vec<u8>>,
    header: BTreeSet<Vec<u8>>,
    blocks: BTreeSet<Vec<u8>>,
    fields: BTreeMap<(Vec<u8>, Vec<u8>), ()>,
    enums: BTreeMap<(Vec<u8>, Vec<u8>), Vec<u8>>,
    bares: BTreeSet<Vec<u8>>,
}

fn kinds_from(text: &str, out: &mut BTreeSet<Vec<u8>>) {
    let text = text.replace(['<', '>'], "");
    for kind in text.split('|').filter(|k| !k.is_empty()) {
        out.insert(kind.as_bytes().to_vec());
    }
}

fn prose_line(line: &str, cur: &mut Vec<u8>, prose: &mut Prose) {
    if line.starts_with('@') || line.starts_with("[@") {
        let t = line.strip_prefix('[').unwrap_or(line);
        let mut words = t.split_whitespace();
        let word = words.next().unwrap_or_default();
        let name = word[1..].trim_end_matches(']');
        if name == "doc" {
            *cur = b"doc".to_vec();
            if let Some(kinds) = words.next() {
                kinds_from(kinds, &mut prose.kinds);
            }
            return;
        }
        *cur = name.as_bytes().to_vec();
        prose.blocks.insert(cur.clone());
        return;
    }
    if !line.starts_with([' ', '\t']) {
        *cur = Vec::new();
        return;
    }
    if cur.is_empty() || line.trim_start_matches([' ', '\t']).starts_with('#') {
        return;
    }
    if line.starts_with("  - \"") {
        prose.bares.insert(cur.clone());
        return;
    }
    let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
    if indent != 2 && indent != 4 {
        return;
    }
    let t = line.trim_start_matches([' ', '\t']);
    let t = t.strip_prefix("- ").unwrap_or(t);
    let t = t.strip_prefix('[').unwrap_or(t);
    let Some(colon) = t.find(':') else {
        return;
    };
    let head = &t[..colon];
    let key = head.split_whitespace().next().unwrap_or_default();
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
        return;
    }
    let field = key.as_bytes().to_vec();
    if cur == b"doc" {
        prose.header.insert(field);
        return;
    }
    prose.fields.insert((cur.clone(), field.clone()), ());
    let mut value = &t[colon + 1..];
    if t.as_bytes().get(colon.wrapping_sub(1)) == Some(&b' ')
        && t.as_bytes().get(colon + 1) == Some(&b':')
    {
        return;
    }
    if value.starts_with(' ') {
        value = &value[1..];
    }
    let value = value.trim_end_matches(']').trim();
    if is_prose_enum(value) {
        let mut words: Vec<&str> = value.split(" | ").collect();
        words.sort_unstable();
        prose
            .enums
            .insert((cur.clone(), field), words.join(" ").into_bytes());
    }
}

fn is_prose_enum(value: &str) -> bool {
    let mut parts = 0;
    for part in value.split(" | ") {
        if part.is_empty()
            || !part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return false;
        }
        parts += 1;
    }
    parts >= 2
}

/// The schema's field types the prose and the verbs read.
const TYPES: &[&str] = &["word", "text", "list", "enum", "int", "id", "bare"];

/// The schema's presence words.
const PRESENCES: &[&str] = &["required", "optional", "new"];

fn known_type(ty: &[u8]) -> bool {
    TYPES.iter().any(|t| t.as_bytes() == ty)
}

fn known_presence(presence: &[u8]) -> bool {
    PRESENCES.iter().any(|p| p.as_bytes() == presence)
}

/// The agreement between the grammar's schema, its prose shapes, and the audit's own kind and
/// block lists; the checks mirror the shell instrument's, and the messages are this crate's
/// own (the shell instrument retires with the shell).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Agreement {
    /// One line per difference; empty when the three sides agree.
    pub disagreements: Vec<String>,
    /// The counts the AGREE line reports.
    pub kinds: usize,
    /// The header fields.
    pub header: usize,
    /// The blocks.
    pub blocks: usize,
    /// The (block, field) pairs.
    pub block_fields: usize,
    /// The enums.
    pub enums: usize,
}

impl Agreement {
    /// The one AGREE line when nothing disagrees.
    #[must_use]
    pub fn line(&self) -> String {
        format!(
            "AGREE: {} kinds, {} header fields, {} blocks, {} block fields, {} enums; the prose and the audit lists agree",
            self.kinds, self.header, self.blocks, self.block_fields, self.enums
        )
    }
}

/// Compare the grammar text's schema and prose against the audit's kind and block lists
/// (block names without `@`).
///
/// # Errors
///
/// A schema line that cannot be read; the agreement then cannot be judged.
pub fn agreement(
    text: &str,
    audit_kinds: &[&str],
    audit_blocks: &[&str],
) -> Result<Agreement, String> {
    let schema = Grammar::parse(text)?;
    let mut prose = Prose::default();
    let mut cur = Vec::new();
    for line in text.lines() {
        if line.starts_with("#% ") || line.starts_with('#') {
            continue;
        }
        prose_line(line, &mut cur, &mut prose);
    }
    let mut out = Agreement {
        kinds: schema.kinds.len(),
        header: schema.header.len(),
        blocks: schema.blocks.len(),
        ..Agreement::default()
    };
    let bad = &mut out.disagreements;
    if schema.kinds.is_empty() || schema.blocks.is_empty() {
        bad.push("the grammar carries no schema (no #% kinds or block lines)".to_string());
    }
    if prose.blocks.is_empty() {
        bad.push("the grammar carries no prose blocks".to_string());
    }
    if audit_kinds.is_empty() || audit_blocks.is_empty() {
        bad.push("the audit engine carries no valid_kinds or valid_blocks lists".to_string());
    }

    // the schema's own vocabulary and order: a token outside the vocabulary, or one order on
    // two blocks, is a schema defect the prose cannot show
    for h in &schema.header {
        if !known_type(&h.ty) {
            bad.push(format!(
                "schema type '{}' unknown: header field {}",
                String::from_utf8_lossy(&h.ty),
                String::from_utf8_lossy(&h.name)
            ));
        }
        if !known_presence(&h.presence) {
            bad.push(format!(
                "schema presence '{}' unknown: header field {}",
                String::from_utf8_lossy(&h.presence),
                String::from_utf8_lossy(&h.name)
            ));
        }
    }
    for b in &schema.blocks {
        if b.shape != b"map" && b.shape != b"list" {
            bad.push(format!(
                "schema block shape '{}' unknown: {}",
                String::from_utf8_lossy(&b.shape),
                String::from_utf8_lossy(&b.name)
            ));
        }
    }
    for f in &schema.fields {
        if !known_type(&f.ty) {
            bad.push(format!(
                "schema type '{}' unknown: field {}.{}",
                String::from_utf8_lossy(&f.ty),
                String::from_utf8_lossy(&f.block),
                String::from_utf8_lossy(&f.name)
            ));
        }
        if !known_presence(&f.presence) {
            bad.push(format!(
                "schema presence '{}' unknown: field {}.{}",
                String::from_utf8_lossy(&f.presence),
                String::from_utf8_lossy(&f.block),
                String::from_utf8_lossy(&f.name)
            ));
        }
        if f.ty == b"enum" && f.values.is_empty() {
            bad.push(format!(
                "schema enum {}.{} lists no values",
                String::from_utf8_lossy(&f.block),
                String::from_utf8_lossy(&f.name)
            ));
        }
    }
    let mut orders: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
    for b in &schema.blocks {
        if let Some(order) = b.order {
            if let Some(prev) = orders.insert(order, b.name.clone()) {
                bad.push(format!(
                    "schema order {order} given to both {} and {}",
                    String::from_utf8_lossy(&prev),
                    String::from_utf8_lossy(&b.name)
                ));
            }
        }
    }

    // kinds: the schema, the prose @doc lines, the audit
    let au_kinds: BTreeSet<&str> = audit_kinds.iter().copied().collect();
    let au_blocks: BTreeSet<&str> = audit_blocks.iter().copied().collect();
    for k in &schema.kinds {
        let name = String::from_utf8_lossy(k).into_owned();
        if !prose.kinds.contains(k) {
            bad.push(format!("kind {name}: in the schema, not in the prose"));
        }
        if !au_kinds.contains(name.as_str()) {
            bad.push(format!("kind {name}: in the schema, not in the audit"));
        }
    }
    for k in &prose.kinds {
        if !schema.kinds.contains(k) {
            bad.push(format!(
                "kind {}: in the prose, not in the schema",
                String::from_utf8_lossy(k)
            ));
        }
    }
    for k in &au_kinds {
        if !schema.kinds.iter().any(|s| s == k.as_bytes()) {
            bad.push(format!("kind {k}: in the audit, not in the schema"));
        }
    }

    // header fields
    let schema_header: BTreeSet<&Vec<u8>> = schema.header.iter().map(|h| &h.name).collect();
    for h in &schema_header {
        if !prose.header.contains(*h) {
            bad.push(format!(
                "header field {}: in the schema, not in the prose",
                String::from_utf8_lossy(h)
            ));
        }
    }
    for h in &prose.header {
        if !schema_header.contains(h) {
            bad.push(format!(
                "header field {}: in the prose, not in the schema",
                String::from_utf8_lossy(h)
            ));
        }
    }

    // blocks: the schema, the prose, the audit minus @doc
    let mut field_blocks: BTreeSet<&Vec<u8>> = BTreeSet::new();
    let mut allowed_blocks: BTreeSet<&Vec<u8>> = BTreeSet::new();
    for f in &schema.fields {
        field_blocks.insert(&f.block);
    }
    for Allows { blocks, .. } in &schema.allows {
        for b in blocks {
            allowed_blocks.insert(b);
        }
    }
    for b in &schema.blocks {
        let name = String::from_utf8_lossy(&b.name).into_owned();
        if !prose.blocks.contains(&b.name) {
            bad.push(format!("block {name}: in the schema, not in the prose"));
        }
        if !au_blocks.contains(name.as_str()) {
            bad.push(format!("block {name}: in the schema, not in the audit"));
        }
        if !field_blocks.contains(&b.name) {
            bad.push(format!("block {name}: no schema field lines"));
        }
        if !allowed_blocks.contains(&b.name) {
            bad.push(format!("block {name}: no allows line carries it"));
        }
    }
    for b in &prose.blocks {
        if !schema.blocks.iter().any(|s| &s.name == b) {
            bad.push(format!(
                "block {}: in the prose, not in the schema",
                String::from_utf8_lossy(b)
            ));
        }
    }
    for b in &au_blocks {
        if *b != "doc" && !schema.blocks.iter().any(|s| s.name == b.as_bytes()) {
            bad.push(format!("block {b}: in the audit, not in the schema"));
        }
    }

    // fields per block, both ways (a bare field is the prose's quoted item line)
    let mut has_bare: BTreeSet<&Vec<u8>> = BTreeSet::new();
    for f in &schema.fields {
        out.block_fields += 1;
        if !schema.blocks.iter().any(|b| b.name == f.block) {
            bad.push(format!(
                "field {}.{}: its block has no schema block line",
                String::from_utf8_lossy(&f.block),
                String::from_utf8_lossy(&f.name)
            ));
        }
        if f.ty == b"bare" {
            has_bare.insert(&f.block);
            if !prose.bares.contains(&f.block) {
                bad.push(format!(
                    "field {}.{}: a bare item in the schema, none in the prose",
                    String::from_utf8_lossy(&f.block),
                    String::from_utf8_lossy(&f.name)
                ));
            }
        } else if !prose
            .fields
            .contains_key(&(f.block.clone(), f.name.clone()))
        {
            bad.push(format!(
                "field {}.{}: in the schema, not in the prose",
                String::from_utf8_lossy(&f.block),
                String::from_utf8_lossy(&f.name)
            ));
        }
    }
    for (block, field) in prose.fields.keys() {
        if !schema
            .fields
            .iter()
            .any(|f| &f.block == block && &f.name == field)
        {
            bad.push(format!(
                "field {}.{}: in the prose, not in the schema",
                String::from_utf8_lossy(block),
                String::from_utf8_lossy(field)
            ));
        }
    }
    for block in &prose.bares {
        if !has_bare.contains(block) {
            bad.push(format!(
                "field {}: a bare item in the prose, no bare field in the schema",
                String::from_utf8_lossy(block)
            ));
        }
    }

    // enums: equal value sets on both sides
    let mut schema_enums: BTreeMap<(Vec<u8>, Vec<u8>), Vec<u8>> = BTreeMap::new();
    for f in &schema.fields {
        if f.ty == b"enum" {
            let mut values: Vec<String> = f
                .values
                .iter()
                .map(|v| String::from_utf8_lossy(v).into_owned())
                .collect();
            values.sort_unstable();
            schema_enums.insert(
                (f.block.clone(), f.name.clone()),
                values.join(" ").into_bytes(),
            );
        }
    }
    out.enums = schema_enums.len();
    for (key, values) in &schema_enums {
        let (block, field) = key;
        match prose.enums.get(key) {
            None => bad.push(format!(
                "enum {}.{}: in the schema, not an enum in the prose",
                String::from_utf8_lossy(block),
                String::from_utf8_lossy(field)
            )),
            Some(prose_values) if prose_values != values => bad.push(format!(
                "enum {}.{}: schema [{}] differs from prose [{}]",
                String::from_utf8_lossy(block),
                String::from_utf8_lossy(field),
                String::from_utf8_lossy(values),
                String::from_utf8_lossy(prose_values)
            )),
            Some(_) => {}
        }
    }
    for key in prose.enums.keys() {
        if !schema_enums.contains_key(key) {
            bad.push(format!(
                "enum {}.{}: an enum in the prose, not in the schema",
                String::from_utf8_lossy(&key.0),
                String::from_utf8_lossy(&key.1)
            ));
        }
    }

    // requires and allows name what exists; every kind is allowed some block
    let schema_kinds = &schema.kinds;
    let schema_headers: BTreeSet<&Vec<u8>> = schema.header.iter().map(|h| &h.name).collect();
    let schema_blocks: BTreeSet<&Vec<u8>> = schema.blocks.iter().map(|b| &b.name).collect();
    for Requires { kinds, field } in &schema.requires {
        for k in kinds {
            if !schema_kinds.contains(k) {
                bad.push(format!(
                    "requires names unknown kind {}",
                    String::from_utf8_lossy(k)
                ));
            }
        }
        if !schema_headers.contains(field) {
            bad.push(format!(
                "requires names unknown header field {}",
                String::from_utf8_lossy(field)
            ));
        }
    }
    let mut allowed_kinds: BTreeSet<&Vec<u8>> = BTreeSet::new();
    for Allows { kinds, blocks } in &schema.allows {
        for k in kinds {
            allowed_kinds.insert(k);
            if !schema_kinds.contains(k) {
                bad.push(format!(
                    "allows names unknown kind {}",
                    String::from_utf8_lossy(k)
                ));
            }
        }
        for b in blocks {
            if !schema_blocks.contains(b) {
                bad.push(format!(
                    "allows names unknown block {}",
                    String::from_utf8_lossy(b)
                ));
            }
        }
    }
    for k in schema_kinds {
        if !allowed_kinds.contains(k) {
            bad.push(format!(
                "kind {}: no allows line carries it",
                String::from_utf8_lossy(k)
            ));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRAMMAR: &str =
        include_str!("../../../../.contexture/extensions/modules/docs/scripts/doc.grammar");

    #[test]
    fn the_schema_parses_the_grammar_asset() {
        let g = Grammar::parse(GRAMMAR).expect("schema");
        assert_eq!(g.kinds.len(), 8);
        assert_eq!(g.header.len(), 8);
        assert_eq!(g.blocks.len(), 23);
        assert_eq!(g.block(b"pitfalls").expect("pitfalls").key, b"id");
        let required = g.pitfall_required();
        assert!(required.contains(&b"trigger".to_vec()));
        assert!(required.contains(&b"id".to_vec()));
        let enums = g.pitfall_enums();
        assert_eq!(enums[0].0, b"class");
        assert_eq!(enums[0].1.len(), 4);
        assert!(enums.iter().any(|(f, v)| f == b"severity" && v.len() == 4));
    }

    #[test]
    fn the_schema_the_prose_and_the_audit_agree() {
        let a = agreement(
            GRAMMAR,
            crate::audit::VALID_KINDS,
            crate::audit::VALID_BLOCKS,
        )
        .expect("agreement");
        assert!(a.disagreements.is_empty(), "{:?}", a.disagreements);
        assert_eq!(
            a.line(),
            "AGREE: 8 kinds, 8 header fields, 23 blocks, 95 block fields, 11 enums; the prose and the audit lists agree"
        );
    }

    fn planted(edit: (String, &str)) -> Agreement {
        let text = GRAMMAR.replace(edit.0.as_str(), edit.1);
        agreement(&text, crate::audit::VALID_KINDS, crate::audit::VALID_BLOCKS).expect("agreement")
    }

    #[test]
    fn a_planted_bad_type_or_presence_reads_as_a_disagreement() {
        let ty = planted((
            "#% field dependencies nature enum required internal external".to_string(),
            "#% field dependencies nature enumm required internal external",
        ));
        assert!(
            ty.disagreements
                .iter()
                .any(|d| d == "schema type 'enumm' unknown: field dependencies.nature"),
            "{:?}",
            ty.disagreements
        );
        let presence = planted((
            "#% field pitfalls trigger text required".to_string(),
            "#% field pitfalls trigger text requird",
        ));
        assert!(
            presence
                .disagreements
                .iter()
                .any(|d| d == "schema presence 'requird' unknown: field pitfalls.trigger"),
            "{:?}",
            presence.disagreements
        );
    }

    #[test]
    fn a_planted_block_shape_or_shared_order_reads_as_a_disagreement() {
        let shape = planted((
            "#% block contract list first=rule key=id order=2".to_string(),
            "#% block contract lst first=rule key=id order=2",
        ));
        assert!(
            shape
                .disagreements
                .iter()
                .any(|d| d == "schema block shape 'lst' unknown: contract"),
            "{:?}",
            shape.disagreements
        );
        let order = planted((
            "#% block caveats list first=id key=id order=23".to_string(),
            "#% block caveats list first=id key=id order=1",
        ));
        assert!(
            order
                .disagreements
                .iter()
                .any(|d| d == "schema order 1 given to both responsibilities and caveats"),
            "{:?}",
            order.disagreements
        );
    }

    #[test]
    fn a_planted_schema_enum_reads_as_a_disagreement() {
        let planted = GRAMMAR.replace(
            "#% field dependencies nature enum required internal external",
            "#% field dependencies nature enum required internal external planted",
        );
        let a = agreement(
            &planted,
            crate::audit::VALID_KINDS,
            crate::audit::VALID_BLOCKS,
        )
        .expect("agreement");
        assert!(a
            .disagreements
            .iter()
            .any(|d| d.starts_with("enum dependencies.nature: schema [")));
    }

    #[test]
    fn a_planted_prose_field_reads_as_a_disagreement() {
        let planted = GRAMMAR.replace(
            "    nature: internal | external",
            "    nature: internal | external\n    planted_field: \"x\"",
        );
        let a = agreement(
            &planted,
            crate::audit::VALID_KINDS,
            crate::audit::VALID_BLOCKS,
        )
        .expect("agreement");
        assert!(a
            .disagreements
            .iter()
            .any(|d| d.starts_with("field dependencies.planted_field")));
    }
}
