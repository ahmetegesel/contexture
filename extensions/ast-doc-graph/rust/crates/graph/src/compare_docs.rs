//! The exact docs comparator: every reference doc, rule, and pitfall row has a
//! candidate row at the same occurrence of its id, every field is equal, and no
//! row is left over on either side.
//!
//! Docs ids are unique within a corpus, rule ids are unique within a doc by the
//! slug dedupe, and pitfall ids can repeat (two pitfalls may share an id in one
//! doc), so rows compare by occurrence exactly as symbols do.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::extract_docs::DocsExtraction;
use crate::model::{Doc, DocPitfall, DocRule};
use crate::store::StoreError;

/// The reference rows the current docs extractor emitted.
#[derive(Debug, Clone, Default)]
pub struct DocsReference {
    pub docs: Vec<Doc>,
    pub rules: Vec<DocRule>,
    pub pitfalls: Vec<DocPitfall>,
}

/// The field order the comparator reports for each entity kind.
pub const DOC_FIELDS: [&str; 6] = ["repo", "kind", "summary", "sources", "keywords", "file"];
pub const RULE_FIELDS: [&str; 7] = [
    "doc_id",
    "statement",
    "evidence_symbols",
    "evidence_raw",
    "detail",
    "anti",
    "good",
];
pub const PITFALL_FIELDS: [&str; 8] = [
    "doc_id",
    "severity",
    "type",
    "statement",
    "trigger",
    "evidence_symbols",
    "evidence_raw",
    "detail",
];

/// One entity kind's comparison.
#[derive(Debug, Clone, Default)]
pub struct EntityComparison {
    pub reference_rows: usize,
    pub candidate_rows: usize,
    pub exact_rows: usize,
    pub field_matches: Vec<(&'static str, usize)>,
    pub missing: Vec<String>,
    pub extra: Vec<String>,
}

impl EntityComparison {
    fn exact(&self) -> bool {
        self.reference_rows == self.candidate_rows
            && self.exact_rows == self.reference_rows
            && self.missing.is_empty()
            && self.extra.is_empty()
    }
}

/// The comparison of one candidate docs side against the reference.
#[derive(Debug, Clone)]
pub struct DocsComparison {
    pub docs: EntityComparison,
    pub rules: EntityComparison,
    pub pitfalls: EntityComparison,
}

impl DocsComparison {
    /// Exact means every kind's rows pair up occurrence by occurrence with every
    /// field equal, and no row is left over on either side.
    pub fn exact(&self) -> bool {
        self.docs.exact() && self.rules.exact() && self.pitfalls.exact()
    }

    pub fn summary(&self) -> String {
        let mut out = String::new();
        for (name, entity) in [
            ("DOCS", &self.docs),
            ("RULES", &self.rules),
            ("PITFALLS", &self.pitfalls),
        ] {
            out.push_str(&format!(
                "{name}: reference={} candidate={} exact={}\n",
                entity.reference_rows, entity.candidate_rows, entity.exact_rows
            ));
            let fields = entity
                .field_matches
                .iter()
                .map(|(field, count)| format!("{field}={count}"))
                .collect::<Vec<_>>()
                .join(" ");
            out.push_str(&format!("FIELDS {name}: {fields}\n"));
            for row in entity.missing.iter().take(10) {
                out.push_str(&format!("MISSING {name}: {row}\n"));
            }
            for row in entity.extra.iter().take(10) {
                out.push_str(&format!("EXTRA {name}: {row}\n"));
            }
        }
        out.push_str(&format!(
            "RESULT: {}\n",
            if self.exact() { "EXACT" } else { "DIFFERENT" }
        ));
        out
    }
}

/// Load the reference docs, rules, and pitfalls from their JSONL files.
pub fn load_docs_reference(
    docs_path: &Path,
    rules_path: &Path,
    pitfalls_path: &Path,
) -> Result<DocsReference, StoreError> {
    Ok(DocsReference {
        docs: read_jsonl(docs_path)?,
        rules: read_jsonl(rules_path)?,
        pitfalls: read_jsonl(pitfalls_path)?,
    })
}

fn read_jsonl<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Vec<T>, StoreError> {
    let text = std::fs::read_to_string(path).map_err(|error| StoreError::Io {
        path: path.to_path_buf(),
        error,
    })?;
    let mut rows = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let row = serde_json::from_str(line).map_err(|error| StoreError::Json {
            path: PathBuf::from(path),
            error,
        })?;
        rows.push(row);
    }
    Ok(rows)
}

fn group_ids(ids: impl Iterator<Item = String>) -> BTreeMap<String, Vec<usize>> {
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, id) in ids.enumerate() {
        groups.entry(id).or_default().push(index);
    }
    groups
}

fn occurrence_label(id: &str, occurrence: usize, total: usize) -> String {
    format!("{id} (occurrence {occurrence} of {total})")
}

/// Pair reference and candidate rows by id occurrence and count exact rows.
fn compare_rows<'a, T: 'a>(
    reference: &'a [T],
    candidate: &'a [T],
    id: impl Fn(&T) -> String,
    fields: &'static [&'static str],
    equal: impl Fn(&T, &T, &str) -> bool,
) -> EntityComparison {
    let reference_groups = group_ids(reference.iter().map(&id));
    let candidate_groups = group_ids(candidate.iter().map(&id));
    let mut exact_rows = 0;
    let mut field_matches = fields.iter().map(|field| (*field, 0)).collect::<Vec<_>>();
    let mut missing = Vec::new();
    let mut extra = Vec::new();
    for (key, reference_indices) in &reference_groups {
        let candidate_indices = candidate_groups.get(key);
        for (occurrence, reference_index) in reference_indices.iter().enumerate() {
            let expected = &reference[*reference_index];
            let Some(candidate_index) =
                candidate_indices.and_then(|indices| indices.get(occurrence))
            else {
                missing.push(occurrence_label(
                    key,
                    occurrence + 1,
                    reference_indices.len(),
                ));
                continue;
            };
            let actual = &candidate[*candidate_index];
            let mut same = true;
            for (field_index, field) in fields.iter().enumerate() {
                if equal(expected, actual, field) {
                    field_matches[field_index].1 += 1;
                } else {
                    same = false;
                }
            }
            if same {
                exact_rows += 1;
            }
        }
    }
    for (key, candidate_indices) in &candidate_groups {
        let reference_count = reference_groups.get(key).map_or(0, Vec::len);
        for occurrence in reference_count..candidate_indices.len() {
            extra.push(occurrence_label(
                key,
                occurrence + 1,
                candidate_indices.len(),
            ));
        }
    }
    EntityComparison {
        reference_rows: reference.len(),
        candidate_rows: candidate.len(),
        exact_rows,
        field_matches,
        missing,
        extra,
    }
}

fn doc_field_equal(expected: &Doc, actual: &Doc, field: &str) -> bool {
    match field {
        "repo" => expected.repo == actual.repo,
        "kind" => expected.kind == actual.kind,
        "summary" => expected.summary == actual.summary,
        "sources" => expected.sources == actual.sources,
        "keywords" => expected.keywords == actual.keywords,
        "file" => expected.file == actual.file,
        _ => false,
    }
}

fn rule_field_equal(expected: &DocRule, actual: &DocRule, field: &str) -> bool {
    match field {
        "doc_id" => expected.doc_id == actual.doc_id,
        "statement" => expected.statement == actual.statement,
        "evidence_symbols" => expected.evidence_symbols == actual.evidence_symbols,
        "evidence_raw" => expected.evidence_raw == actual.evidence_raw,
        "detail" => expected.detail == actual.detail,
        "anti" => expected.anti == actual.anti,
        "good" => expected.good == actual.good,
        _ => false,
    }
}

fn pitfall_field_equal(expected: &DocPitfall, actual: &DocPitfall, field: &str) -> bool {
    match field {
        "doc_id" => expected.doc_id == actual.doc_id,
        "severity" => expected.severity == actual.severity,
        "type" => expected.pitfall_type == actual.pitfall_type,
        "statement" => expected.statement == actual.statement,
        "trigger" => expected.trigger == actual.trigger,
        "evidence_symbols" => expected.evidence_symbols == actual.evidence_symbols,
        "evidence_raw" => expected.evidence_raw == actual.evidence_raw,
        "detail" => expected.detail == actual.detail,
        _ => false,
    }
}

/// Compare one candidate docs side against the reference, row by row.
pub fn compare_docs(reference: &DocsReference, candidate: &DocsExtraction) -> DocsComparison {
    DocsComparison {
        docs: compare_rows(
            &reference.docs,
            &candidate.docs,
            |doc| doc.id.clone(),
            &DOC_FIELDS,
            doc_field_equal,
        ),
        rules: compare_rows(
            &reference.rules,
            &candidate.rules,
            |rule| rule.id.clone(),
            &RULE_FIELDS,
            rule_field_equal,
        ),
        pitfalls: compare_rows(
            &reference.pitfalls,
            &candidate.pitfalls,
            |pitfall| pitfall.id.clone(),
            &PITFALL_FIELDS,
            pitfall_field_equal,
        ),
    }
}
