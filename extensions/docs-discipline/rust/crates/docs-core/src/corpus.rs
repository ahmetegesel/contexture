//! The corpus as the verbs read it from declared records: one `_data list`, batched `_data get`
//! reads under the argument budget, docs assembled in grammar block order with entries by name,
//! one `_data record-get` for a removed answer, and one `_data record-write` call for a write
//! list. The doorway (`wire`) is the only module that starts `ctx _data`; this module owns the
//! record shapes the verbs share, including the doc key and staging behind the audit engines.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::address;
use crate::assembly::{self, PieceRecord};
use crate::declarations;
use crate::grammar::Grammar;
use crate::json;
use crate::model::{key_valid, KeySpec};
use crate::records::{self, FieldValue, Validated};
use crate::scratch::Scratch;
use crate::sha256;
use crate::split::StoredPiece;
use crate::wire::{self, Doorway, Refusal};

/// The batched get's key budget, matching the shared logic's GET_ARGV_BUDGET with room for the
/// call's own words.
pub const GET_ARGV_BUDGET: usize = 16 * 1024;
const GET_HEADROOM: usize = 512;

/// One assembled doc: its logical doc key `<repo>/<slug>` and printed markdown bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The doc key, `<repo>/<slug>`.
    pub key: Vec<u8>,
    /// The assembled (printed) doc bytes.
    pub bytes: Vec<u8>,
}

/// Why a corpus read stopped short.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// The doorway or driver refused: its exit code and line.
    Refusal(Refusal),
    /// The answer did not carry the shape it promised, or a value would not decode.
    Read,
    /// A key or record cannot be staged or parsed.
    Stage,
}

impl From<Refusal> for LoadError {
    fn from(refusal: Refusal) -> Self {
        Self::Refusal(refusal)
    }
}

/// One loaded doc: its doc record, its pieces, and its assembled markdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredDoc {
    /// The logical doc key `<repo>/<slug>`.
    pub key: String,
    /// The repo segment.
    pub repo: String,
    /// The slug segment.
    pub slug: String,
    /// The doc record.
    pub record: Validated,
    /// The piece records.
    pub pieces: Vec<StoredPiece>,
    /// The assembled markdown bytes.
    pub markdown: Vec<u8>,
}

/// The repo's guard record: its key, `version` field, and `_version`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoVersion {
    /// The stored key `repo_version/<repo>/version`.
    pub key: String,
    /// The record.
    pub record: Validated,
    /// The declared `version` field.
    pub version: u64,
    /// The mechanical `_version`.
    pub state_version: u64,
}

/// One repo's standing docs and guard record.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RepoSnapshot {
    /// The repo.
    pub repo: String,
    /// The docs in key order.
    pub docs: Vec<StoredDoc>,
    /// The repo version record when one stands.
    pub repo_version: Option<RepoVersion>,
}

/// A removed record's answer from `record-get`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    /// The record key.
    pub key: String,
    /// The removal reason.
    pub why: String,
    /// When the record was removed.
    pub at: String,
}

/// What a doc read found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GetDoc {
    /// The assembled doc bytes.
    Doc(Vec<u8>),
    /// The doc was removed; record-get named why and when.
    Removed(Removed),
    /// No doc and no removal record stand.
    Missing,
}

/// One answer line of a record-write request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteAnswer {
    /// The record key the item named.
    pub key: String,
    /// created, updated, removed, or unchanged.
    pub state: String,
    /// The version after the write.
    pub version: u64,
    /// The sha256 of the bytes the item leaves.
    pub fingerprint: String,
    /// The trace key (empty for create/unchanged).
    pub trace: String,
}

fn key_text(key: &[u8]) -> String {
    String::from_utf8_lossy(key).into_owned()
}

/// Every key in the store's order through one `_data list [<prefix>]`.
///
/// # Errors
///
/// The doorway's or driver's refusal, or an answer with no keys array.
pub fn list_prefix(doorway: &Doorway, prefix: Option<&str>) -> Result<Vec<String>, LoadError> {
    let answer = match prefix {
        Some(prefix) if !prefix.is_empty() => doorway.call(&[b"list", prefix.as_bytes()], b"")?,
        _ => doorway.call(&[b"list"], b"")?,
    };
    let keys = wire::list_keys(&answer).map_err(|_| LoadError::Read)?;
    Ok(keys.into_iter().map(|k| key_text(&k)).collect())
}

/// Every stored key and its bytes through one `_data scan`.
///
/// # Errors
///
/// The doorway's or driver's refusal, or a scan answer this client cannot read.
pub fn scan_raw(doorway: &Doorway) -> Result<Vec<(String, Vec<u8>)>, LoadError> {
    let answer = doorway.call(&[b"scan"], b"")?;
    let items = wire::scan_items(&answer).map_err(|_| LoadError::Read)?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let bytes = wire::b64_decode(&item.value_b64).map_err(|_| LoadError::Read)?;
        out.push((key_text(&item.key), bytes));
    }
    Ok(out)
}

/// Several keys' bytes in one batched `_data get`, chunked under the argument budget.
///
/// # Errors
///
/// The doorway's or driver's refusal, or a batched answer this client cannot read.
pub fn get_many(
    doorway: &Doorway,
    keys: &[String],
) -> Result<BTreeMap<String, Vec<u8>>, LoadError> {
    let mut out = BTreeMap::new();
    if keys.is_empty() {
        return Ok(out);
    }
    if keys.len() == 1 {
        let key = &keys[0];
        match doorway.call(&[b"get", key.as_bytes()], b"") {
            Ok(bytes) => {
                out.insert(key.clone(), bytes);
                return Ok(out);
            }
            Err(refusal) if refusal.rc == 1 => return Ok(out),
            Err(refusal) => return Err(LoadError::Refusal(refusal)),
        }
    }
    let budget = GET_ARGV_BUDGET.saturating_sub(GET_HEADROOM);
    let total: usize = keys.iter().map(|k| k.len() + 1).sum();
    if total > budget {
        // one scan answers the whole namespace when the keys outgrow the get argument budget,
        // so a read stays one program start
        let wanted: std::collections::BTreeSet<&str> = keys.iter().map(String::as_str).collect();
        for (key, bytes) in scan_raw(doorway)? {
            if wanted.contains(key.as_str()) {
                out.insert(key, bytes);
            }
        }
        return Ok(out);
    }
    let mut args: Vec<&[u8]> = Vec::with_capacity(keys.len() + 1);
    args.push(b"get");
    for key in keys {
        args.push(key.as_bytes());
    }
    let answer = doorway.call(&args, b"")?;
    parse_get_answer(&answer, keys, &mut out)?;
    Ok(out)
}

fn parse_get_answer(
    answer: &[u8],
    asked: &[String],
    out: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), LoadError> {
    let value = json::parse_bytes(answer).map_err(|_| LoadError::Read)?;
    let items = value
        .get("items")
        .and_then(json::Json::as_array)
        .ok_or(LoadError::Read)?;
    if items.len() != asked.len() {
        return Err(LoadError::Read);
    }
    for (item, want) in items.iter().zip(asked.iter()) {
        let key = item
            .get("key")
            .and_then(json::Json::as_str)
            .ok_or(LoadError::Read)?;
        if key != want {
            return Err(LoadError::Read);
        }
        if item.get("missing").and_then(json::Json::as_bool) == Some(true) {
            continue;
        }
        let bytes = if let Some(value) = item.get("value").and_then(json::Json::as_str) {
            value.as_bytes().to_vec()
        } else if let Some(b64) = item.get("value_b64").and_then(json::Json::as_str) {
            wire::b64_decode(b64.as_bytes()).map_err(|_| LoadError::Read)?
        } else {
            return Err(LoadError::Read);
        };
        out.insert(want.clone(), bytes);
    }
    Ok(())
}

/// One key's stored bytes or its removed answer through `_data record-get`.
///
/// # Errors
///
/// A doorway or driver failure other than absence.
pub fn record_get(doorway: &Doorway, key: &str) -> Result<GetDoc, Refusal> {
    match doorway.call(&[b"record-get", key.as_bytes()], b"") {
        Ok(bytes) => {
            if let Ok(parsed) = json::parse_bytes(&bytes) {
                if parsed.get("state").and_then(json::Json::as_str) == Some("removed") {
                    let removed = Removed {
                        key: parsed
                            .get("key")
                            .and_then(json::Json::as_str)
                            .unwrap_or(key)
                            .to_string(),
                        why: parsed
                            .get("why")
                            .and_then(json::Json::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        at: parsed
                            .get("at")
                            .and_then(json::Json::as_str)
                            .unwrap_or_default()
                            .to_string(),
                    };
                    return Ok(GetDoc::Removed(removed));
                }
            }
            Ok(GetDoc::Doc(bytes))
        }
        Err(refusal) if refusal.rc == 1 => Ok(GetDoc::Missing),
        Err(refusal) => Err(refusal),
    }
}

/// One record-write request's answer lines.
///
/// # Errors
///
/// The doorway's semantic or storage refusal, or an answer this client cannot read.
pub fn write_records(doorway: &Doorway, wire_bytes: &[u8]) -> Result<Vec<WriteAnswer>, Refusal> {
    let answer = doorway.call(&[b"record-write"], wire_bytes)?;
    let mut out = Vec::new();
    for line in answer.split(|&b| b == b'\n') {
        if line.is_empty() {
            continue;
        }
        let parsed = json::parse_bytes(line).map_err(|_| Refusal {
            rc: 2,
            stderr: b"ctx _data: error: cannot read the record-write answer (ERR_STORAGE_READ)\n"
                .to_vec(),
        })?;
        let key = parsed
            .get("key")
            .and_then(json::Json::as_str)
            .unwrap_or_default()
            .to_string();
        let state = parsed
            .get("state")
            .and_then(json::Json::as_str)
            .unwrap_or_default()
            .to_string();
        let version = parsed
            .get("version")
            .and_then(json::Json::as_u64)
            .unwrap_or(0);
        let fingerprint = parsed
            .get("fingerprint")
            .and_then(json::Json::as_str)
            .unwrap_or_default()
            .to_string();
        let trace = parsed
            .get("trace")
            .and_then(json::Json::as_str)
            .unwrap_or_default()
            .to_string();
        out.push(WriteAnswer {
            key,
            state,
            version,
            fingerprint,
            trace,
        });
    }
    Ok(out)
}

fn split_doc_key(key: &str) -> Option<(String, String)> {
    let mut parts = key.split('/');
    let repo = parts.next()?;
    let slug = parts.next()?;
    if parts.next().is_some() || repo.is_empty() || slug.is_empty() {
        return None;
    }
    if repo == "repo_version" {
        return None;
    }
    if !key_valid(repo.as_bytes()) || !key_valid(slug.as_bytes()) {
        return None;
    }
    Some((repo.to_string(), slug.to_string()))
}

fn repo_version_key(repo: &str) -> String {
    format!("repo_version/{repo}/version")
}

fn parse_piece_key(key: &str) -> Option<(String, String, String)> {
    let parts: Vec<&str> = key.split('/').collect();
    if parts.len() < 4 {
        return None;
    }
    let doc_key = format!("{}/{}", parts[0], parts[1]);
    let container = parts[2].to_string();
    if declarations::by_name(&container).is_none()
        || container == "doc"
        || container == "repo_version"
    {
        return None;
    }
    Some((doc_key, container, key.to_string()))
}

fn parse_doc_record(bytes: &[u8], decl: &records::Decl) -> Result<Validated, LoadError> {
    let parsed = records::parse(bytes).map_err(|_| LoadError::Stage)?;
    parsed
        .validate_lenient(decl)
        .map(|checked| checked.validated)
        .map_err(|_| LoadError::Stage)
}

fn assemble_doc(
    doc_record: Validated,
    pieces: &[StoredPiece],
    grammar: &Grammar,
) -> Result<Vec<u8>, LoadError> {
    let print_pieces: Vec<PieceRecord> = pieces
        .iter()
        .map(|p| PieceRecord {
            container: p.container.clone(),
            record_name: p.key.clone(),
            record: p.record.clone(),
        })
        .collect();
    let printed = assembly::print_doc_or_lenient(&doc_record, &print_pieces, grammar);
    Ok(printed.into_bytes())
}

fn load_docs_from(
    keys: &[String],
    values: &BTreeMap<String, Vec<u8>>,
    grammar: &Grammar,
) -> Result<Vec<StoredDoc>, LoadError> {
    let doc_decl = declarations::by_name("doc").ok_or(LoadError::Stage)?;
    let mut doc_keys: Vec<String> = Vec::new();
    let mut pieces_by_doc: BTreeMap<String, Vec<StoredPiece>> = BTreeMap::new();
    for key in keys {
        if key.starts_with("repo_version/") {
            continue;
        }
        if let Some((_, _)) = split_doc_key(key) {
            doc_keys.push(key.clone());
        } else if let Some((doc_key, container, _)) = parse_piece_key(key) {
            pieces_by_doc.entry(doc_key).or_default();
            let _ = container;
        }
    }
    let mut docs = Vec::with_capacity(doc_keys.len());
    for doc_key in doc_keys {
        let Some((repo, slug)) = split_doc_key(&doc_key) else {
            continue;
        };
        let Some(bytes) = values.get(&doc_key) else {
            continue;
        };
        let record = match parse_doc_record(bytes, &doc_decl) {
            Ok(record) => record,
            Err(_) => {
                // a non-doc file kept untouched under the corpus root is not a doc record
                continue;
            }
        };
        let mut pieces: Vec<StoredPiece> = Vec::new();
        let prefix = format!("{doc_key}/");
        for key in keys {
            if !key.starts_with(&prefix) {
                continue;
            }
            let Some((_, container, _)) = parse_piece_key(key) else {
                continue;
            };
            let decl = declarations::by_name(&container).ok_or(LoadError::Stage)?;
            let Some(bytes) = values.get(key) else {
                continue;
            };
            let parsed = records::parse(bytes).map_err(|_| LoadError::Stage)?;
            let validated = parsed
                .validate_lenient(&decl)
                .map(|checked| checked.validated)
                .map_err(|_| LoadError::Stage)?;
            pieces.push(StoredPiece {
                container,
                key: key.clone(),
                record: validated,
            });
        }
        let markdown = assemble_doc(record.clone(), &pieces, grammar)?;
        docs.push(StoredDoc {
            key: doc_key,
            repo,
            slug,
            record,
            pieces,
            markdown,
        });
    }
    let _ = &pieces_by_doc;
    Ok(docs)
}

/// Load every doc (or one repo's docs) assembled from its records: one listing and batched reads.
///
/// # Errors
///
/// A doorway or driver refusal, an unreadable answer, or a record that does not validate.
pub fn load_docs(
    doorway: &Doorway,
    grammar: &Grammar,
    repo: Option<&str>,
) -> Result<Vec<StoredDoc>, LoadError> {
    let keys = match repo {
        Some(repo) => list_prefix(doorway, Some(&format!("{repo}/")))?,
        None => list_prefix(doorway, None)?,
    };
    let wanted: Vec<String> = keys.clone();
    let values = get_many(doorway, &wanted)?;
    load_docs_from(&keys, &values, grammar)
}

/// Build one repo's snapshot from keys and already-read values.
///
/// # Errors
///
/// An unreadable answer, or a record that does not validate.
pub fn snapshot_from(
    repo: &str,
    keys: &[String],
    values: &BTreeMap<String, Vec<u8>>,
    grammar: &Grammar,
) -> Result<RepoSnapshot, LoadError> {
    let docs = load_docs_from(keys, values, grammar)?;
    let version_key = repo_version_key(repo);
    let repo_version = if let Some(bytes) = values.get(&version_key) {
        let decl = declarations::by_name("repo_version").ok_or(LoadError::Stage)?;
        let record = parse_doc_record(bytes, &decl)?;
        let version = record
            .line("version")
            .parse::<u64>()
            .map_err(|_| LoadError::Stage)?;
        let state_version = record.mechanical.version;
        Some(RepoVersion {
            key: version_key.clone(),
            record,
            version,
            state_version,
        })
    } else {
        None
    };
    Ok(RepoSnapshot {
        repo: repo.to_string(),
        docs,
        repo_version,
    })
}

/// A repo's `repo_version` key.
#[must_use]
pub fn repo_version_key_of(repo: &str) -> String {
    repo_version_key(repo)
}

/// Load one repo's docs and repo_version record in one listing and one batched read.
///
/// # Errors
///
/// A doorway or driver refusal, an unreadable answer, or a record that does not validate.
pub fn load_repo(
    doorway: &Doorway,
    grammar: &Grammar,
    repo: &str,
) -> Result<RepoSnapshot, LoadError> {
    let prefix = format!("{repo}/");
    let mut keys = list_prefix(doorway, Some(&prefix))?;
    let version_key = repo_version_key(repo);
    keys.push(version_key);
    let values = get_many(doorway, &keys)?;
    snapshot_from(repo, &keys, &values, grammar)
}

/// Every assembled doc in the store's order.
///
/// # Errors
///
/// A doorway or driver refusal, an unreadable answer, or a record that does not validate.
pub fn scan(doorway: &Doorway, grammar: &Grammar) -> Result<Vec<Item>, LoadError> {
    let docs = load_docs(doorway, grammar, None)?;
    Ok(docs
        .into_iter()
        .map(|d| Item {
            key: d.key.into_bytes(),
            bytes: d.markdown,
        })
        .collect())
}

/// Every doc key in the store's order through one listing.
///
/// # Errors
///
/// The doorway's or driver's refusal, or an answer with no keys array.
pub fn list(doorway: &Doorway) -> Result<Vec<Vec<u8>>, LoadError> {
    let keys = list_prefix(doorway, None)?;
    Ok(keys
        .into_iter()
        .filter(|k| split_doc_key(k).is_some())
        .map(|k| k.into_bytes())
        .collect())
}

/// Whether a stored key belongs in the audit's selection: a doc key or a stray non-doc key
/// under the corpus root, never a piece record, a repo_version record, or a reserved key.
fn audit_key(key: &str) -> bool {
    if split_doc_key(key).is_some() {
        return true;
    }
    if key == "_decl" || key == "_trace" || key.starts_with("_decl/") || key.starts_with("_trace/")
    {
        return false;
    }
    if key == "repo_version" || key.starts_with("repo_version/") {
        return false;
    }
    parse_piece_key(key).is_none()
}

/// Every key the audit selects: the docs plus every stray non-doc file left under the corpus
/// root, in store order.
///
/// # Errors
///
/// The doorway's or driver's refusal, or an answer with no keys array.
pub fn audit_list(doorway: &Doorway) -> Result<Vec<Vec<u8>>, LoadError> {
    let keys = list_prefix(doorway, None)?;
    Ok(keys
        .into_iter()
        .filter(|k| audit_key(k))
        .map(String::into_bytes)
        .collect())
}

/// The shown key field of a piece record under its container's grammar key spec: the record's
/// id for a rule, the declared field value for a natural key, the pair joined for a composite
/// key, or the generated id (the record name's last segment) for a keyless entry.
fn shown_key(
    grammar: &Grammar,
    container: &str,
    record: &Validated,
    record_name: &str,
) -> Option<String> {
    if container == "rule" {
        return record.line_opt("id").map(str::to_string);
    }
    let schema = grammar.block(container.as_bytes())?;
    match KeySpec::parse(&schema.key) {
        KeySpec::None => record_name.rsplit('/').next().map(str::to_string),
        KeySpec::Id => record.line_opt("id").map(str::to_string),
        KeySpec::Field(name) => {
            let name = String::from_utf8_lossy(&name);
            record.line_opt(&name).map(str::to_string)
        }
        KeySpec::Pair(first, second) => {
            let a = record.line(&String::from_utf8_lossy(&first));
            let b = record.line(&String::from_utf8_lossy(&second));
            if a.is_empty() || b.is_empty() {
                return None;
            }
            let sep = if first == b"from" { '>' } else { ':' };
            Some(format!("{a}{sep}{b}"))
        }
    }
}

/// Resolve an old address against loaded repo docs by the doc's shown repo and slug and the
/// entry's shown key field, never by its counter-suffixed record name. A shown key matches the
/// asked key exactly first; when no shown key matches exactly, the asked key in its normalized
/// form (through the same renaming rule, suffix strip included) matches a sole shown key whose
/// normalized form is the same, so the old address and its normalized form resolve alike.
/// Returns the record name of the matching doc or piece, or `None` when nothing holds that key
/// or two colliding shown keys share its normalized form and no exact key settles it.
#[must_use]
pub fn resolve_old_in_docs(
    docs: &[StoredDoc],
    grammar: &Grammar,
    address_text: &str,
) -> Option<String> {
    let old = address::parse_old_address(address_text).ok()?;
    match old {
        address::OldAddress::RepoVersion { .. } => None,
        address::OldAddress::Doc { repo, slug } => docs
            .iter()
            .find(|doc| doc.record.line("repo") == repo && doc.record.line("slug") == slug)
            .map(|doc| doc.key.clone()),
        address::OldAddress::Entry {
            repo,
            slug,
            container,
            key,
        } => {
            let wanted_normalized = address::normalize_segment(&key);
            let mut normalized_match: Option<String> = None;
            let mut normalized_ambiguous = false;
            for doc in docs {
                if doc.record.line("repo") != repo || doc.record.line("slug") != slug {
                    continue;
                }
                for piece in &doc.pieces {
                    if piece.container != container {
                        continue;
                    }
                    let Some(shown) =
                        shown_key(grammar, &piece.container, &piece.record, &piece.key)
                    else {
                        continue;
                    };
                    if shown == key {
                        return Some(piece.key.clone());
                    }
                    if address::normalize_segment(&shown) == wanted_normalized {
                        if normalized_match.is_some() {
                            normalized_ambiguous = true;
                        } else {
                            normalized_match = Some(piece.key.clone());
                        }
                    }
                }
            }
            if normalized_ambiguous {
                None
            } else {
                normalized_match
            }
        }
    }
}

/// Resolve an old logical docs address to its stored record name by scanning the repo's records
/// and matching the doc's shown repo and slug and the entry's shown key field. Never answers with
/// another record sharing the normalized name when a collision took a counter, and returns `None`
/// for an old key no record holds.
///
/// # Errors
///
/// A doorway or driver refusal or an unreadable answer.
pub fn resolve_old_record(
    doorway: &Doorway,
    grammar: &Grammar,
    address_text: &str,
) -> Result<Option<String>, LoadError> {
    let Ok(old) = address::parse_old_address(address_text) else {
        return Ok(None);
    };
    let repo = match &old {
        address::OldAddress::RepoVersion { repo } => {
            return Ok(Some(address::repo_version_record_name(repo)));
        }
        address::OldAddress::Doc { repo, .. } | address::OldAddress::Entry { repo, .. } => {
            repo.clone()
        }
    };
    let keys = list_prefix(doorway, Some(&format!("{repo}/")))?;
    let values = get_many(doorway, &keys)?;
    let docs = load_docs_from(&keys, &values, grammar)?;
    Ok(resolve_old_in_docs(&docs, grammar, address_text))
}

/// Choose the removed answer among the candidate records probed for one old entry address:
/// exactly one removed candidate answers its reason, while two removed candidates are
/// ambiguous and answer none. Present candidates are other records or names still held.
#[must_use]
pub fn select_removed(candidates: &[(String, GetDoc)]) -> Option<Removed> {
    let mut found: Option<Removed> = None;
    for (_, state) in candidates {
        match state {
            GetDoc::Removed(removed) => {
                if found.is_some() {
                    return None;
                }
                found = Some(removed.clone());
            }
            GetDoc::Doc(_) | GetDoc::Missing => {}
        }
    }
    found
}

/// Resolve an old entry address to its removed record's answer: the normalized record name and
/// its lowest free counter names are probed through `_data record-get` until one is absent,
/// then [`select_removed`] answers a sole removed candidate and refuses an ambiguous pair. A
/// doc or repo_version address answers none here, since the doc read handles its own removal.
///
/// # Errors
///
/// A doorway or driver refusal, or an answer this client cannot read.
pub fn resolve_old_removed(
    doorway: &Doorway,
    address_text: &str,
) -> Result<Option<Removed>, LoadError> {
    let Ok(address::OldAddress::Entry { .. }) = address::parse_old_address(address_text) else {
        return Ok(None);
    };
    let Ok(plain) = address::normalize_old_address(address_text) else {
        return Ok(None);
    };
    let mut candidates: Vec<(String, GetDoc)> = Vec::new();
    let mut taken = vec![plain.clone()];
    let mut next = plain.clone();
    loop {
        let state = record_get(doorway, &next).map_err(LoadError::Refusal)?;
        if matches!(state, GetDoc::Missing) {
            break;
        }
        candidates.push((next.clone(), state));
        let following = address::rename_name(&plain, &taken);
        taken.push(following.clone());
        next = following;
    }
    Ok(select_removed(&candidates))
}

/// One doc's assembled bytes, or its removed answer.
///
/// # Errors
///
/// The doorway's or driver's refusal other than absence, or a malformed stored record.
pub fn get_answer(doorway: &Doorway, grammar: &Grammar, key: &[u8]) -> Result<GetDoc, LoadError> {
    let key_text = key_text(key);
    let Some((repo, slug)) = split_doc_key(&key_text) else {
        return Err(LoadError::Stage);
    };
    let snapshot = load_repo(doorway, grammar, &repo)?;
    if let Some(doc) = snapshot.docs.into_iter().find(|d| d.slug == slug) {
        return Ok(GetDoc::Doc(doc.markdown));
    }
    match record_get(doorway, &key_text) {
        Ok(GetDoc::Removed(removed)) => Ok(GetDoc::Removed(removed)),
        Ok(_) => Ok(GetDoc::Missing),
        Err(refusal) => Err(LoadError::Refusal(refusal)),
    }
}

/// One doc's assembled bytes; `None` when absent.
///
/// # Errors
///
/// The doorway's or driver's refusal other than absence.
pub fn get(doorway: &Doorway, grammar: &Grammar, key: &[u8]) -> Result<Option<Vec<u8>>, LoadError> {
    match get_answer(doorway, grammar, key)? {
        GetDoc::Doc(bytes) => Ok(Some(bytes)),
        _ => Ok(None),
    }
}

/// One doc key and the sha256 of its printed doc, as the hash form prints them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamped {
    /// The doc key.
    pub key: Vec<u8>,
    /// The sha256 hex of the printed doc.
    pub fingerprint: Vec<u8>,
}

/// The docs' printed-doc fingerprints in answer order; absent docs left out.
///
/// # Errors
///
/// The doorway's or driver's refusal, or a record that does not validate.
pub fn fingerprints(
    doorway: &Doorway,
    grammar: &Grammar,
    keys: &[Vec<u8>],
) -> Result<Vec<Stamped>, LoadError> {
    let wanted: Vec<String> = keys.iter().map(|k| key_text(k)).collect();
    let mut repos: Vec<String> = Vec::new();
    for key in &wanted {
        if let Some((repo, _)) = split_doc_key(key) {
            if !repos.iter().any(|r| r == &repo) {
                repos.push(repo);
            }
        }
    }
    let mut docs_by_key: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for repo in &repos {
        for doc in load_docs(doorway, grammar, Some(repo))? {
            docs_by_key.insert(doc.key.clone(), doc.markdown);
        }
    }
    let mut out = Vec::new();
    for key in &wanted {
        if let Some(markdown) = docs_by_key.get(key) {
            out.push(Stamped {
                key: key.clone().into_bytes(),
                fingerprint: sha256::hex_str(markdown).into_bytes(),
            });
        }
    }
    Ok(out)
}

/// Split a stored key into its repo and slug, or `None` when it is not one doc address.
#[must_use]
pub fn split_key(key: &[u8]) -> Option<(&[u8], &[u8])> {
    let text = key_text(key);
    let (repo, slug) = split_doc_key(&text)?;
    let _ = (repo, slug);
    let at = key.iter().position(|&b| b == b'/')?;
    let (repo, slug) = (&key[..at], &key[at + 1..]);
    if repo.is_empty() || slug.is_empty() || slug.contains(&b'/') {
        return None;
    }
    if !key_valid(repo) || !key_valid(slug) {
        return None;
    }
    Some((repo, slug))
}

/// Whether a key belongs to a repo.
#[must_use]
pub fn in_repo(key: &[u8], repo: &[u8]) -> bool {
    key.len() > repo.len() && key.starts_with(repo) && key[repo.len()] == b'/'
}

/// Stage the named docs as `docs/<key>.md` under a fresh corpus root in the verb's scratch,
/// the relative addresses the audit and the shell engines read.
///
/// # Errors
///
/// A folder or file cannot be made or written.
pub fn stage(scratch: &Scratch, items: &[Item], selected: &[Vec<u8>]) -> std::io::Result<PathBuf> {
    let root = scratch.path().join("corpus");
    fs::create_dir_all(root.join("docs"))?;
    for key in selected {
        let Some((repo, slug)) = split_key(key) else {
            return Err(std::io::Error::other("a staged key is not a doc address"));
        };
        let dir = root
            .join("docs")
            .join(String::from_utf8_lossy(repo).as_ref());
        fs::create_dir_all(&dir)?;
        let item = items
            .iter()
            .find(|item| item.key == *key)
            .ok_or_else(|| std::io::Error::other("a selected key is not in the corpus"))?;
        fs::write(
            dir.join(format!("{}.md", String::from_utf8_lossy(slug))),
            &item.bytes,
        )?;
    }
    Ok(root)
}

/// The relative logical address of a key: `docs/<repo>/<slug>.md`.
#[must_use]
pub fn address(key: &[u8]) -> String {
    format!("docs/{}.md", String::from_utf8_lossy(key))
}

/// One doc's lines, opened as awk reads them.
#[must_use]
pub fn lines(bytes: &[u8]) -> Vec<Vec<u8>> {
    crate::model::Doc::open(bytes).lines
}

/// The path a staged doc's address names under a corpus root.
#[must_use]
pub fn staged_path(root: &Path, key: &[u8]) -> PathBuf {
    root.join(address(key))
}

/// The logical doc key from a doc's repo and slug.
#[must_use]
pub fn doc_key(repo: &str, slug: &str) -> String {
    format!("{repo}/{slug}")
}

/// The canonical record name for a doc address (`<repo>/<slug>` through the renaming rule).
#[must_use]
pub fn doc_record_key(repo: &str, slug: &str) -> String {
    address::doc_record_name(repo, slug)
}

/// A repo version record's declared field value as a decimal.
#[must_use]
pub fn repo_version_field(version: &RepoVersion) -> u64 {
    version.version
}

/// The current version in a validated record.
#[must_use]
pub fn state_version(record: &Validated) -> u64 {
    record.mechanical.version
}

/// Set a line field on a validated record.
pub fn set_line(record: &mut Validated, name: &str, value: &str) {
    record.set_value(name, FieldValue::Line(value.to_string()));
}
