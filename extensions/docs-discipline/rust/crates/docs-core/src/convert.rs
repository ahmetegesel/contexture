//! The pure conversion of an old format-1 markdown corpus into declared records: each old doc
//! parsed, audited, split into its doc record, member_source, rule, and list-entry records, its
//! repo_version record created once per repo, and one record-write request list emitted per doc.
//! The result carries the counts of every piece kind, the renames, the drops by design, the
//! non-doc files left untouched, and every failure naming its doc and the command that fixes it.

use std::collections::{BTreeMap, BTreeSet};

use crate::audit;
use crate::declarations;
use crate::grammar::Grammar;
use crate::records::{FieldValue, Mechanical, Validated};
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

/// One doc that failed conversion and the docs command that puts it right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertFailure {
    /// The old doc key.
    pub doc_key: String,
    /// What failed.
    pub message: String,
    /// The docs command that fixes it.
    pub fix: String,
}

/// Counts of every piece kind, renames, and drops by design.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts {
    /// Every container's record count (`doc`, `rule`, each entry container, `repo_version`).
    pub containers: BTreeMap<String, u64>,
    /// Comment lines inside docs.
    pub comments: u64,
    /// Blank lines inside docs.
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
    /// Docs that failed conversion.
    pub failures: Vec<ConvertFailure>,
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

fn fix_for(message: &str, repo: &str, slug: &str) -> String {
    if let Some(rest) = message.strip_prefix("duplicate block name '@") {
        if let Some(block) = rest.strip_suffix("' (ERR_SCHEMA_VIOLATION)") {
            return format!(
                "ctx docs section {repo} {slug} {block} --remove --reason=\"duplicate block\""
            );
        }
    }
    if let Some(rest) = message.strip_prefix("rule '") {
        if let Some(id) = rest.strip_suffix("' appears twice (ERR_ENTITY_EXISTS)") {
            return format!(
                "ctx docs rule {repo} {slug} {id} --remove --reason=\"duplicate rule\""
            );
        }
    }
    if message.contains("appears twice") {
        return format!(
            "ctx docs write {repo} {slug} --replace --reason=\"fix duplicate entry\" < <doc>"
        );
    }
    format!("ctx docs write {repo} {slug} --replace --reason=\"fix conversion\" < <doc>")
}

fn count_drops(bytes: &[u8], grammar: &Grammar, canonical: &[u8], counts: &mut Counts) {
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
        }
        if schema_is_list(grammar, name.as_bytes()) {
            let entries = crate::model::entries(&doc, block);
            let mut keys: Vec<Vec<u8>> = Vec::new();
            for entry in &entries {
                let unit = crate::model::Unit::load(&doc, entry.start, entry.end, 4, true, None);
                keys.push(unit.text());
            }
            let mut sorted = keys.clone();
            sorted.sort();
            if sorted != keys {
                counts.author_order += 1;
            }
        }
    }
    if canonical != bytes {
        // any remaining difference beyond the counted drops is non-canonical field syntax
        let old_lines = doc.lines.len() as u64;
        let printed_lines = crate::model::Doc::open(canonical).lines.len() as u64;
        if old_lines != printed_lines {
            counts.non_canonical += 1;
        }
    }
}

fn schema_is_list(grammar: &Grammar, name: &[u8]) -> bool {
    grammar.block(name).is_some_and(|b| b.shape == b"list")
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
        mechanical: Mechanical::at_birth("2026-12-25T00:00:00.000000Z"),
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
    for (key, bytes) in items {
        let Some((repo, slug)) = doc_parts(key) else {
            out.untouched.push(key.clone());
            continue;
        };
        if !looks_like_doc(bytes) {
            out.untouched.push(key.clone());
            continue;
        }
        let report = audit::audit_bytes(&format!("docs/{key}.md"), bytes, grammar);
        let split_doc = match split::parse_doc(&repo, &slug, bytes, grammar, &[], None, true) {
            Ok(doc) => doc,
            Err(message) => {
                out.failures.push(ConvertFailure {
                    doc_key: key.clone(),
                    fix: fix_for(&message, &repo, &slug),
                    message,
                });
                continue;
            }
        };
        if !report.clean() {
            let message = String::from_utf8_lossy(&report.stderr).trim().to_string();
            out.failures.push(ConvertFailure {
                doc_key: key.clone(),
                message,
                fix: fix_for("audit", &repo, &slug),
            });
            continue;
        }
        // duplicate rule ids and id-keyed entry ids across the repo are failures
        let mut duplicate: Option<(String, String)> = None;
        let mut new_rules: Vec<String> = Vec::new();
        let mut new_ids: Vec<String> = Vec::new();
        for piece in &split_doc.pieces {
            if piece.container == "rule" {
                let id = piece.record.line("id").to_string();
                if repo_rules.get(&repo).is_some_and(|set| set.contains(&id))
                    || new_rules.contains(&id)
                {
                    duplicate = Some((piece.container.clone(), id));
                    break;
                }
                new_rules.push(id);
            } else if matches!(
                piece.container.as_str(),
                "contract" | "responsibilities" | "pitfalls" | "caveats"
            ) {
                if let Some(id) = piece.record.line_opt("id") {
                    let tagged = format!("{}:{id}", piece.container);
                    if repo_ids.get(&repo).is_some_and(|set| set.contains(&tagged))
                        || new_ids.contains(&tagged)
                    {
                        duplicate = Some((piece.container.clone(), id.to_string()));
                        break;
                    }
                    new_ids.push(tagged);
                }
            }
        }
        if let Some((_container, id)) = duplicate {
            let message = format!("id '{id}' appears twice in repo '{repo}' (ERR_ENTITY_EXISTS)");
            out.failures.push(ConvertFailure {
                doc_key: key.clone(),
                fix: format!(
                    "ctx docs entry {repo} {slug} {_container} {id} --remove --reason=\"duplicate id\""
                ),
                message,
            });
            continue;
        }
        for id in new_rules {
            repo_rules.entry(repo.clone()).or_default().insert(id);
        }
        for id in new_ids {
            repo_ids.entry(repo.clone()).or_default().insert(id);
        }
        let doc_stored = crate::address::doc_record_name(&repo, &slug);
        // canonical printed markdown for the drop counts
        let canonical = crate::assembly::print_doc(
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
        .unwrap_or_default()
        .into_bytes();
        count_drops(bytes, grammar, &canonical, &mut out.counts);
        out.renames.extend(split_doc.renames.clone());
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
        mechanical: Mechanical::at_birth("2026-12-25T00:00:00.000000Z"),
    })
}

/// Count the record items of one converted wire buffer.
#[must_use]
pub fn piece_count_in_wire(wire: &[u8]) -> usize {
    wire.split(|&b| b == b'\n')
        .filter(|line| *line == b"item=record")
        .count()
}
