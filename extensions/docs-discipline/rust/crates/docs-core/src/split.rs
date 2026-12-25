//! Splitting a doc's markdown into its record fields: the doc record and its `member_source`,
//! `rule`, and list-entry piece records, in the stored record grammar checked against the
//! declarations. A keyed entry's record name comes from its grammar key; a keyless or legacy
//! entry keeps the record name an old record with the same fields held, else draws a generated
//! id (`<slug>-<letter>-<token>`) with a deterministic seed for conversion or the supplied seed
//! at runtime.

use std::collections::BTreeSet;

use crate::address;
use crate::declarations;
use crate::edit;
use crate::grammar::Grammar;
use crate::model::{self, Doc, KeySpec, Unit};
use crate::records::{self, Decl, FieldValue, Mechanical, Validated};
use crate::sha256;

/// One piece record parsed from a doc's markdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPiece {
    /// The container name.
    pub container: String,
    /// The stored key, the record name.
    pub key: String,
    /// The record checked against its declaration.
    pub record: Validated,
}

/// One doc split into its record and pieces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitDoc {
    /// The doc record's stored name (its key, after renaming and any collision counter).
    pub doc_key: String,
    /// The doc record.
    pub record: Validated,
    /// The piece records.
    pub pieces: Vec<StoredPiece>,
    /// Renames the one widening rule made: (old name, stored name).
    pub renames: Vec<(String, String)>,
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn trim_bytes(mut bytes: Vec<u8>) -> Vec<u8> {
    while bytes.last().is_some_and(|b| b.is_ascii_whitespace()) {
        bytes.pop();
    }
    while bytes.first().is_some_and(|b| b.is_ascii_whitespace()) {
        bytes.remove(0);
    }
    bytes
}

fn unquote_item(item: &[u8]) -> String {
    let trimmed = trim_bytes(item.to_vec());
    let unquoted = model::unquote(&trimmed);
    text(unquoted)
}

fn parse_list(raw: &[u8], field: &str) -> Result<Vec<String>, String> {
    let mut value = trim_bytes(raw.to_vec());
    if value.first() == Some(&b'[') {
        value.remove(0);
    }
    if value.last() == Some(&b']') {
        value.pop();
    }
    if value.iter().all(|b| b.is_ascii_whitespace()) {
        return Ok(Vec::new());
    }
    let items = edit::split_items(&value, field.as_bytes()).map_err(|e| e.message)?;
    Ok(items.iter().map(|i| unquote_item(i)).collect())
}

fn field_value(decl: &Decl, name: &str, unit: &Unit) -> Result<Option<FieldValue>, String> {
    let Some(declared) = decl.field(name) else {
        return Ok(None);
    };
    let Some(at) = unit.find(name) else {
        return Ok(None);
    };
    let raw = unit.value(at);
    let value = match declared.shape {
        records::FieldShape::List => FieldValue::List(parse_list(&raw, name)?),
        records::FieldShape::Block => FieldValue::Block(text(&raw)),
        records::FieldShape::Line => FieldValue::Line(text(&raw)),
    };
    Ok(Some(value))
}

fn fill_unit_fields(decl: &Decl, unit: &Unit) -> Result<Validated, String> {
    let mut fields = Vec::new();
    for declared in &decl.fields {
        if let Some(value) = field_value(decl, &declared.name, unit)? {
            fields.push((declared.name.clone(), value));
        }
    }
    Ok(Validated {
        fields,
        refs: Vec::new(),
        mechanical: Mechanical::at_birth("2026-12-25T00:00:00.000000Z"),
    })
}

fn validate(decl: &Decl, record: &Validated) -> Result<Validated, String> {
    let emitted = record.emit(decl);
    let parsed = records::parse(&emitted).map_err(|e| e.message)?;
    parsed.validate(decl).map_err(|e| e.message)
}

fn id_letter(block: &str) -> char {
    match block {
        "contract" => 'r',
        "responsibilities" => 'o',
        "pitfalls" => 'p',
        "caveats" => 'c',
        "dependency_rules" => 'd',
        "patterns" => 'a',
        "components" => 'm',
        "layers" => 'l',
        "stages" => 's',
        "deployables" => 'e',
        "data_flow" => 'f',
        "run" => 'u',
        "build" => 'b',
        "test" => 't',
        "debug" => 'g',
        "observability" => 'v',
        "areas" => 'y',
        "members" => 'n',
        "edges" => 'i',
        _ => 'x',
    }
}

fn seed_number(seed: &str) -> u64 {
    if !seed.is_empty() && seed.bytes().all(|b| b.is_ascii_digit()) {
        return seed.parse::<u64>().map_or(0, |v| v % 2_147_483_646);
    }
    let hex = sha256::hex_str(seed.as_bytes());
    u64::from_str_radix(&hex[..16], 16).unwrap_or(0) % 2_147_483_646
}

fn draw_id(slug: &str, block: &str, seed: &str, taken: &BTreeSet<String>) -> String {
    let letter = id_letter(block);
    let prefix = format!("{slug}-{letter}-");
    let mut state = seed_number(seed).wrapping_add(1) % 2_147_483_647;
    loop {
        let mut token = String::new();
        for _ in 0..5 {
            state = state * 16_807 % 2_147_483_647;
            let index = (state * 36 / 2_147_483_647) as usize;
            let ch = b"0123456789abcdefghijklmnopqrstuvwxyz"[index.min(35)] as char;
            token.push(ch);
        }
        let id = format!("{prefix}{token}");
        if !taken.contains(&id) {
            return id;
        }
    }
}

/// Split one doc's markdown into records. `old` holds the doc's standing pieces for keeping
/// keyless record names; `seed` seeds generated ids and `deterministic` derives each seed from
/// the doc key, block, and entry position instead (conversion).
///
/// # Errors
///
/// A markdown shape outside the grammar, a duplicate block name or exact duplicate input key,
/// or a record refused by its declaration.
pub fn parse_doc(
    repo: &str,
    slug: &str,
    bytes: &[u8],
    grammar: &Grammar,
    old: &[StoredPiece],
    seed: Option<&str>,
    deterministic: bool,
) -> Result<SplitDoc, String> {
    let mut renamer = address::Renamer::new(Vec::new());
    parse_doc_with_renamer(
        repo,
        slug,
        bytes,
        grammar,
        old,
        seed,
        deterministic,
        &mut renamer,
    )
}

/// Split one doc's markdown into records with a shared renamer so a repo's docs in store order
/// take the lowest free counter when their record names collide, case-fold twins included.
///
/// # Errors
///
/// As [`parse_doc`].
#[expect(
    clippy::too_many_arguments,
    reason = "the split keeps its seven arguments and adds the shared renamer"
)]
pub fn parse_doc_with_renamer(
    repo: &str,
    slug: &str,
    bytes: &[u8],
    grammar: &Grammar,
    old: &[StoredPiece],
    seed: Option<&str>,
    deterministic: bool,
    renamer: &mut address::Renamer,
) -> Result<SplitDoc, String> {
    let doc = Doc::open(bytes);
    if doc.lines.is_empty() {
        return Err("the doc is empty (ERR_SCHEMA_VIOLATION)".to_string());
    }
    let header = doc.header().ok_or_else(|| {
        "the doc on stdin must open with its @doc line naming the slug (ERR_SCHEMA_VIOLATION)"
            .to_string()
    })?;
    let kind = text(header.kind);
    let shown_slug = text(header.slug);
    if shown_slug != slug {
        return Err(format!(
            "the @doc line names slug '{shown_slug}', the address names '{slug}' (ERR_SCHEMA_VIOLATION)"
        ));
    }
    if !grammar.kinds.iter().any(|k| k == header.kind) {
        return Err(format!("unknown doc kind '{kind}' (ERR_SCHEMA_VIOLATION)"));
    }
    let all_blocks = model::blocks(&doc);
    let mut blocks = Vec::new();
    let mut seen_blocks = BTreeSet::new();
    for block in all_blocks {
        if block.name == b"doc" && block.start == 0 {
            continue;
        }
        let name = text(&block.name);
        if name != "rule" && !seen_blocks.insert(name.clone()) {
            return Err(format!(
                "duplicate block name '@{name}' (ERR_SCHEMA_VIOLATION)"
            ));
        }
        blocks.push(block);
    }
    let header_end = if let Some(first) = blocks.first() {
        first.start.saturating_sub(1)
    } else {
        doc.lines.len().saturating_sub(1)
    };
    let mut header_last = header_end;
    while header_last > 0
        && doc
            .lines
            .get(header_last)
            .is_none_or(|l| model::is_structural_blank(l))
    {
        header_last -= 1;
    }
    let header_unit = Unit::load(&doc, 1, header_last, 2, false, None);
    let doc_decl =
        declarations::by_name("doc").ok_or_else(|| "the doc declaration is missing".to_string())?;
    let mut doc_fields: Vec<(String, FieldValue)> = Vec::new();
    doc_fields.push(("kind".to_string(), FieldValue::Line(kind)));
    doc_fields.push(("slug".to_string(), FieldValue::Line(shown_slug)));
    let header_repo = header_unit
        .find("repo")
        .map(|at| text(&header_unit.value(at)))
        .unwrap_or_default();
    if header_repo != repo {
        return Err(format!(
            "the header names repo '{header_repo}', the address names '{repo}' (ERR_SCHEMA_VIOLATION)"
        ));
    }
    doc_fields.push(("repo".to_string(), FieldValue::Line(header_repo)));
    for hfield in &grammar.header {
        let name = text(&hfield.name);
        if name == "repo" {
            continue;
        }
        if let Some(value) = field_value(&doc_decl, &name, &header_unit)? {
            doc_fields.push((name, value));
        }
    }
    // declaration order first
    let mut ordered = Vec::new();
    for declared in &doc_decl.fields {
        if let Some((_, value)) = doc_fields.iter().find(|(n, _)| n == &declared.name) {
            ordered.push((declared.name.clone(), value.clone()));
        }
    }
    let doc_record = validate(
        &doc_decl,
        &Validated {
            fields: ordered,
            refs: Vec::new(),
            mechanical: Mechanical::at_birth("2026-12-25T00:00:00.000000Z"),
        },
    )?;

    let mut pieces: Vec<StoredPiece> = Vec::new();
    let mut renames: Vec<(String, String)> = Vec::new();
    let doc_old = format!("{repo}/{slug}");
    let doc_plain = address::doc_record_name(repo, slug);
    let doc_stored = renamer.assign(&doc_plain);
    if doc_stored != doc_old {
        renames.push((doc_old.clone(), doc_stored.clone()));
    }
    let mut raw_rules: BTreeSet<String> = BTreeSet::new();
    let mut raw_entries: BTreeSet<(String, String)> = BTreeSet::new();
    let mut old_used = vec![false; old.len()];
    let mut keyless_counter = 0usize;
    let mut keyless_seq: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();

    for block in &blocks {
        let block_name = text(&block.name);
        if block_name == "member_source" {
            let decl = declarations::by_name("member_source")
                .ok_or_else(|| "the member_source declaration is missing".to_string())?;
            let unit = Unit::load(&doc, block.start + 1, block.end, 2, false, None);
            let record = validate(&decl, &fill_unit_fields(&decl, &unit)?)?;
            let plain = address::member_source_record_name(repo, slug);
            let key = renamer.assign(&plain);
            let old = format!("{repo}/{slug}/member_source/member_source");
            if key != plain || plain != old {
                renames.push((old, key.clone()));
            }
            pieces.push(StoredPiece {
                container: block_name,
                key,
                record,
            });
            continue;
        }
        if block_name == "rule" {
            let decl = declarations::by_name("rule")
                .ok_or_else(|| "the rule declaration is missing".to_string())?;
            let id = text(&block.id);
            if id.is_empty() {
                return Err("a @rule block names no id (ERR_SCHEMA_VIOLATION)".to_string());
            }
            let unit = Unit::load(&doc, block.start + 1, block.end, 2, false, None);
            let mut validated = fill_unit_fields(&decl, &unit)?;
            validated.set_value("id", FieldValue::Line(id.clone()));
            let mut ordered = Vec::new();
            for declared in &decl.fields {
                if let Some(value) = validated.field(&declared.name) {
                    ordered.push((declared.name.clone(), value.clone()));
                }
            }
            validated.fields = ordered;
            let record = validate(&decl, &validated)?;
            if !raw_rules.insert(id.clone()) {
                return Err(format!("rule '{id}' appears twice (ERR_ENTITY_EXISTS)"));
            }
            let plain = address::rule_record_name(repo, slug, &id);
            let key = renamer.assign(&plain);
            if address::normalize_segment(&id) != id || key != plain {
                renames.push((format!("docs#{repo}/{slug}/rule/{id}"), key.clone()));
            }
            pieces.push(StoredPiece {
                container: block_name,
                key,
                record,
            });
            continue;
        }
        let schema = grammar.block(block_name.as_bytes()).ok_or_else(|| {
            format!("unknown block header '@{block_name}' (ERR_SCHEMA_VIOLATION)")
        })?;
        if schema.shape != b"list" {
            return Err(format!(
                "unknown map block '@{block_name}' (ERR_SCHEMA_VIOLATION)"
            ));
        }
        let decl = declarations::by_name(&block_name)
            .ok_or_else(|| format!("no declaration for container '{block_name}'"))?;
        let first_name = text(&schema.first);
        let first_ty = grammar
            .fields
            .iter()
            .find(|f| f.block == schema.name && text(&f.name) == first_name)
            .map(|f| text(&f.ty))
            .unwrap_or_default();
        let entries = model::entries(&doc, block);
        for entry in entries {
            let bare = (first_ty == "bare").then_some(first_name.as_bytes());
            let unit = Unit::load(&doc, entry.start, entry.end, 4, true, bare);
            let record = validate(&decl, &fill_unit_fields(&decl, &unit)?)?;
            let spec = KeySpec::parse(&schema.key);
            let key_value = match &spec {
                KeySpec::None => String::new(),
                KeySpec::Id => match unit.find("id").map(|at| text(&unit.value(at))) {
                    Some(id) if !id.is_empty() => id,
                    _ => String::new(),
                },
                KeySpec::Field(name) => match unit.find(&text(name)) {
                    Some(at) => text(&unit.value(at)),
                    None => String::new(),
                },
                KeySpec::Pair(a, b) => {
                    let av = unit
                        .find(&text(a))
                        .map(|at| text(&unit.value(at)))
                        .unwrap_or_default();
                    let bv = unit
                        .find(&text(b))
                        .map(|at| text(&unit.value(at)))
                        .unwrap_or_default();
                    let sep = if a == b"from" { '>' } else { ':' };
                    format!("{av}{sep}{bv}")
                }
            };
            let key = if key_value.is_empty() {
                // keyless or legacy entry: reuse an old same-content record name, else the old
                // keyless record at the same position among the block's keyless entries (so an
                // edited entry keeps its generated name), else draw one
                let seq = keyless_seq.entry(block_name.clone()).or_insert(0);
                let position = *seq;
                *seq += 1;
                let old_keyless: Vec<(usize, &StoredPiece)> = old
                    .iter()
                    .enumerate()
                    .filter(|(i, p)| {
                        if *i >= old_used.len() || p.container != block_name {
                            return false;
                        }
                        let Some(old_schema) = grammar.block(block_name.as_bytes()) else {
                            return false;
                        };
                        match KeySpec::parse(&old_schema.key) {
                            KeySpec::None => true,
                            KeySpec::Id => p.record.line_opt("id").is_none_or(str::is_empty),
                            _ => false,
                        }
                    })
                    .collect();
                let matched = old_keyless
                    .iter()
                    .find(|(i, p)| !old_used[*i] && p.record.fields == record.fields)
                    .or_else(|| old_keyless.get(position).filter(|(i, _)| !old_used[*i]))
                    .map(|(i, p)| {
                        old_used[*i] = true;
                        p.key.clone()
                    });
                match matched {
                    Some(key) => renamer.assign(&key),
                    None => loop {
                        keyless_counter += 1;
                        let seed_text = if deterministic {
                            format!("{repo}/{slug}/{block_name}/{}", entry.start)
                        } else if let Some(seed) = seed {
                            format!("{seed}:{keyless_counter}")
                        } else {
                            format!(
                                "{repo}/{slug}/{block_name}/{}/{keyless_counter}",
                                entry.start
                            )
                        };
                        let taken: BTreeSet<String> = renamer
                            .taken()
                            .iter()
                            .map(|k| k.rsplit('/').next().unwrap_or(k).to_string())
                            .collect();
                        let id = draw_id(slug, &block_name, &seed_text, &taken);
                        let candidate = address::entry_record_name(repo, slug, &block_name, &id);
                        if address::rename_name(&candidate, renamer.taken()) == candidate {
                            break renamer.assign(&candidate);
                        }
                    },
                }
            } else {
                if !raw_entries.insert((block_name.clone(), key_value.clone())) {
                    let plain = address::entry_record_name(repo, slug, &block_name, &key_value);
                    return Err(format!(
                        "record '{plain}' appears twice in container '{block_name}' (ERR_ENTITY_EXISTS)"
                    ));
                }
                let plain = address::entry_record_name(repo, slug, &block_name, &key_value);
                let key = renamer.assign(&plain);
                if address::normalize_segment(&key_value) != key_value || key != plain {
                    renames.push((
                        format!("docs#{repo}/{slug}/{block_name}/{key_value}"),
                        key.clone(),
                    ));
                }
                key
            };
            pieces.push(StoredPiece {
                container: block_name.clone(),
                key,
                record,
            });
        }
    }
    Ok(SplitDoc {
        doc_key: doc_stored,
        record: doc_record,
        pieces,
        renames,
    })
}

/// The content equality of two records: declared fields and refs, ignoring mechanical fields.
#[must_use]
pub fn same_content(a: &Validated, b: &Validated) -> bool {
    a.fields == b.fields && a.refs == b.refs
}

/// Compare a split doc with the standing doc record and pieces: the changed and new records,
/// the removed old pieces, and whether anything differs at all.
pub struct Diff {
    /// Whether the doc record is new or changed.
    pub doc_changed: bool,
    /// New or changed piece records.
    pub changed_pieces: Vec<StoredPiece>,
    /// Old pieces absent from the new doc.
    pub removed_pieces: Vec<StoredPiece>,
}

/// Diff a split doc against the standing doc record and pieces.
#[must_use]
pub fn diff(old_doc: Option<&Validated>, old_pieces: &[StoredPiece], new_doc: &SplitDoc) -> Diff {
    let doc_changed = match old_doc {
        None => true,
        Some(old) => !same_content(old, &new_doc.record),
    };
    let mut changed_pieces = Vec::new();
    for piece in &new_doc.pieces {
        match old_pieces.iter().find(|p| p.key == piece.key) {
            Some(old) if same_content(&old.record, &piece.record) => {}
            _ => changed_pieces.push(piece.clone()),
        }
    }
    let removed_pieces: Vec<StoredPiece> = old_pieces
        .iter()
        .filter(|old| !new_doc.pieces.iter().any(|p| p.key == old.key))
        .cloned()
        .collect();
    Diff {
        doc_changed,
        changed_pieces,
        removed_pieces,
    }
}
