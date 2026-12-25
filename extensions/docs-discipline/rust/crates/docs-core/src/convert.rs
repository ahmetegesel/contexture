//! The pure conversion of an old format-1 markdown corpus into declared records: each old doc
//! parsed, audited, split into its doc record, member_source, rule, and list-entry records, its
//! repo_version record created once per repo, and one record-write request list emitted per doc.
//! The result carries the counts of every piece kind, the renames, the drops by design, the
//! non-doc files left untouched, and every failure naming its doc and the command that fixes it.

use std::collections::{BTreeMap, BTreeSet};

use crate::address::Renamer;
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

fn old_doc_edit_fix(action: &str, repo: &str, slug: &str) -> String {
    format!("edit the old doc {repo}/{slug} to remove the duplicate {action}, then run ctx migrate again")
}

fn fix_for(message: &str, repo: &str, slug: &str) -> String {
    if let Some(rest) = message.strip_prefix("duplicate block name '@") {
        if let Some(block) = rest.strip_suffix("' (ERR_SCHEMA_VIOLATION)") {
            return format!(
                "{}; after migration, ctx docs section {repo} {slug} {block} --remove --reason=\"duplicate block\" removes one block",
                old_doc_edit_fix(&format!("block '@{block}'"), repo, slug)
            );
        }
    }
    if let Some(rest) = message.strip_prefix("rule '") {
        if let Some(id) = rest.strip_suffix("' appears twice (ERR_ENTITY_EXISTS)") {
            return format!(
                "{}; after migration, ctx docs rule {repo} {slug} {id} --remove --reason=\"duplicate rule\" removes one rule",
                old_doc_edit_fix(&format!("rule '{id}'"), repo, slug)
            );
        }
    }
    if message.contains("appears twice") {
        return format!(
            "{}; after migration, ctx docs write {repo} {slug} --replace --reason=\"fix duplicate entry\" < <doc> rewrites the doc",
            old_doc_edit_fix("duplicate entry", repo, slug)
        );
    }
    format!("edit the old doc {repo}/{slug} to fix the defect above, then run ctx migrate again")
}

fn duplicate_fix(repo: &str, slug: &str, container: &str, id: &str) -> String {
    if container == "rule" {
        format!(
            "{}; after migration, ctx docs rule {repo} {slug} {id} --remove --reason=\"duplicate rule\" removes one rule",
            old_doc_edit_fix(&format!("rule '{id}'"), repo, slug)
        )
    } else {
        format!(
            "{}; after migration, ctx docs entry {repo} {slug} {container} {id} --remove --reason=\"duplicate id\" removes one entry",
            old_doc_edit_fix(&format!("{container} id '{id}'"), repo, slug)
        )
    }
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
    let mut renamers: BTreeMap<String, Renamer> = BTreeMap::new();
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
        let mut renamer = renamers.get(&repo).cloned().unwrap_or_default();
        let split_doc = match split::parse_doc_with_renamer(
            &repo,
            &slug,
            bytes,
            grammar,
            &[],
            None,
            true,
            &mut renamer,
        ) {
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
        if let Some((container, id)) = duplicate {
            let message = format!("id '{id}' appears twice in repo '{repo}' (ERR_ENTITY_EXISTS)");
            out.failures.push(ConvertFailure {
                doc_key: key.clone(),
                fix: duplicate_fix(&repo, &slug, &container, &id),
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
        renamers.insert(repo.clone(), renamer);
        let doc_stored = split_doc.doc_key.clone();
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
        count_drops(bytes, grammar, &canonical, &split_doc, &mut out.counts);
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
