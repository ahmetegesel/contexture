//! The pure conversion of an old format-1 markdown corpus into declared records: each old doc
//! parsed, audited, split into its doc record, member_source, rule, and list-entry records, its
//! repo_version record created once per repo, and one record-write request list emitted per doc.
//! The result carries the counts of every piece kind, the renames, the drops by design, the
//! non-doc files left untouched, and every issue a doc lands with: what is off and the docs
//! command that puts it right once the migration has run.

use std::collections::{BTreeMap, BTreeSet};

use crate::address::Renamer;
use crate::declarations;
use crate::grammar::Grammar;
use crate::records::{FieldValue, Issue, Mechanical, Validated};
use crate::split;
use crate::write;

/// One doc's hand-back list in the private door wire form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocWire {
    /// The old doc key `<repo>/<slug>`.
    pub doc_key: String,
    /// The record-write request bytes for this doc.
    pub wire: Vec<u8>,
}

/// Counts of every piece kind, renames, and drops by design.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts {
    /// Every container's record count (`doc`, `rule`, each entry container, `repo_version`).
    pub containers: BTreeMap<String, u64>,
    /// Comment lines inside docs.
    pub comments: u64,
    /// Blank lines inside docs, structural separators included.
    pub blank_lines: u64,
    /// Bare empty list block markers.
    pub bare_markers: u64,
    /// Author order differences (blocks out of grammar order, entries out of name order).
    pub author_order: u64,
    /// Source field syntax that was not canonical.
    pub non_canonical: u64,
}

impl Counts {
    /// The count of one container kind.
    #[must_use]
    pub fn of(&self, container: &str) -> u64 {
        self.containers.get(container).copied().unwrap_or(0)
    }
}

/// The conversion's whole answer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Conversion {
    /// One wire list per doc, in store order.
    pub wires: Vec<DocWire>,
    /// Counts of every piece kind and drop.
    pub counts: Counts,
    /// Renames made by the one widening rule: (old name, stored name).
    pub renames: Vec<(String, String)>,
    /// Non-doc files under the corpus root, left untouched.
    pub untouched: Vec<String>,
    /// Pieces that do not fit, landed as they stand and named with what is off and the fix.
    pub issues: Vec<Issue>,
}

fn doc_parts(key: &str) -> Option<(String, String)> {
    let mut parts = key.split('/');
    let repo = parts.next()?;
    let slug = parts.next()?;
    if parts.next().is_some() || repo.is_empty() || slug.is_empty() {
        return None;
    }
    Some((repo.to_string(), slug.to_string()))
}

fn looks_like_doc(bytes: &[u8]) -> bool {
    let line = bytes.split(|&b| b == b'\n').next().unwrap_or_default();
    let words: Vec<&[u8]> = line
        .split(|&b| b == b' ' || b == b'\t')
        .filter(|w| !w.is_empty())
        .collect();
    words.len() >= 3 && words[0] == b"@doc"
}

fn is_content_line(line: &[u8]) -> bool {
    line.first() != Some(&b'#')
        && line.first() != Some(&b'@')
        && !line.iter().all(|b| matches!(b, b' ' | b'\t' | b'\r'))
}

fn count_drops(
    bytes: &[u8],
    grammar: &Grammar,
    canonical: &[u8],
    split_doc: &split::SplitDoc,
    counts: &mut Counts,
) {
    let doc = crate::model::Doc::open(bytes);
    for line in &doc.lines {
        if line.first() == Some(&b'#') {
            counts.comments += 1;
        }
        if line.iter().all(|b| matches!(b, b' ' | b'\t' | b'\r')) {
            counts.blank_lines += 1;
        }
    }
    let blocks = crate::model::blocks(&doc);
    let mut last_order = 0u32;
    for block in &blocks {
        if block.name == b"doc" && block.start == 0 {
            continue;
        }
        let name = String::from_utf8_lossy(&block.name).into_owned();
        if let Some(schema) = grammar.block(&block.name) {
            if schema.shape == b"list" && crate::model::entries(&doc, block).is_empty() {
                counts.bare_markers += 1;
            }
            if let Some(order) = schema.order {
                if order < last_order {
                    counts.author_order += 1;
                }
                last_order = order;
            }
            if schema.shape == b"list" {
                let keys: Vec<&str> = split_doc
                    .pieces
                    .iter()
                    .filter(|piece| piece.container == name)
                    .map(|piece| piece.key.as_str())
                    .collect();
                let mut sorted = keys.clone();
                sorted.sort_unstable();
                if sorted != keys {
                    counts.author_order += 1;
                }
            }
        }
    }
    // non-canonical source syntax: every content line of the old doc absent from the canonical
    // printed doc, counted as a multiset so equal lines pair off
    let canonical_doc = crate::model::Doc::open(canonical);
    let mut remaining: Vec<&[u8]> = canonical_doc
        .lines
        .iter()
        .map(Vec::as_slice)
        .filter(|line| is_content_line(line))
        .collect();
    for line in doc
        .lines
        .iter()
        .map(Vec::as_slice)
        .filter(|line| is_content_line(line))
    {
        if let Some(at) = remaining.iter().position(|candidate| *candidate == line) {
            remaining.swap_remove(at);
        } else {
            counts.non_canonical += 1;
        }
    }
}

fn repo_version_item(repo: &str) -> Vec<u8> {
    let Some(decl) = declarations::by_name("repo_version") else {
        return Vec::new();
    };
    let key = format!("repo_version/{repo}/version");
    let record = Validated {
        fields: vec![
            ("repo".to_string(), FieldValue::Line(repo.to_string())),
            ("version".to_string(), FieldValue::Line("1".to_string())),
        ],
        refs: Vec::new(),
        mechanical: Mechanical::unknown(),
    };
    let mut out = Vec::new();
    write::emit_record_item(
        &mut out,
        "repo_version",
        &key,
        Some("absent"),
        &record.emit_content(&decl),
    );
    out
}

/// Convert an old format-1 corpus (its stored keys and bytes) with the grammar.
#[must_use]
pub fn convert(grammar: &Grammar, items: &[(String, Vec<u8>)]) -> Conversion {
    let mut out = Conversion::default();
    let doc_decl = decls("doc");
    let mut repos_seen: BTreeSet<String> = BTreeSet::new();
    let mut repo_rules: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut repo_ids: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut renamers: BTreeMap<String, Renamer> = BTreeMap::new();
    for (key, bytes) in items {
        let Some((repo, slug)) = doc_parts(key) else {
            out.untouched.push(key.clone());
            out.issues.push(Issue {
                piece: format!("docs#{key}"),
                what: "file under the corpus root is not a doc; left in place".to_string(),
                fix: String::new(),
            });
            continue;
        };
        if !looks_like_doc(bytes) {
            out.untouched.push(key.clone());
            out.issues.push(Issue {
                piece: format!("docs#{key}"),
                what: "file under the corpus root is not a doc; left in place".to_string(),
                fix: String::new(),
            });
            continue;
        }
        let mut renamer = renamers.get(&repo).cloned().unwrap_or_default();
        let rules = repo_rules.entry(repo.clone()).or_default();
        let ids = repo_ids.entry(repo.clone()).or_default();
        let split_doc =
            split::parse_doc_conversion(&repo, &slug, bytes, grammar, &mut renamer, rules, ids);
        renamers.insert(repo.clone(), renamer);
        let doc_stored = split_doc.doc_key.clone();
        let canonical = crate::assembly::print_doc_or_lenient(
            &split_doc.record,
            &split_doc
                .pieces
                .iter()
                .map(|p| crate::assembly::PieceRecord {
                    container: p.container.clone(),
                    record_name: p.key.clone(),
                    record: p.record.clone(),
                })
                .collect::<Vec<_>>(),
            grammar,
        )
        .into_bytes();
        count_drops(bytes, grammar, &canonical, &split_doc, &mut out.counts);
        out.renames.extend(split_doc.renames.clone());
        out.issues.extend(split_doc.issues.clone());
        let mut wire = Vec::new();
        write::emit_record_item(
            &mut wire,
            "doc",
            &doc_stored,
            None,
            &split_doc.record.emit_content(&doc_decl),
        );
        *out.counts.containers.entry("doc".to_string()).or_insert(0) += 1;
        for piece in &split_doc.pieces {
            let decl = decls(&piece.container);
            write::emit_record_item(
                &mut wire,
                &write::wire_container(&piece.container),
                &piece.key,
                None,
                &piece.record.emit_content(&decl),
            );
            *out.counts
                .containers
                .entry(piece.container.clone())
                .or_insert(0) += 1;
        }
        if repos_seen.insert(repo.clone()) {
            wire.extend_from_slice(&repo_version_item(&repo));
            *out.counts
                .containers
                .entry("repo_version".to_string())
                .or_insert(0) += 1;
        }
        out.wires.push(DocWire {
            doc_key: key.clone(),
            wire,
        });
    }
    out
}

fn decls(container: &str) -> crate::records::Decl {
    declarations::by_name(container).unwrap_or_else(|| crate::records::Decl {
        module: "docs".to_string(),
        parent: "doc".to_string(),
        name: container.to_string(),
        description: String::new(),
        minting: "given".to_string(),
        fields: Vec::new(),
        moves: Vec::new(),
        remove: None,
        mechanical: Mechanical::unknown(),
    })
}

/// Count the record items of one converted wire buffer.
#[must_use]
pub fn piece_count_in_wire(wire: &[u8]) -> usize {
    wire.split(|&b| b == b'\n')
        .filter(|line| *line == b"item=record")
        .count()
}
