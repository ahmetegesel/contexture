//! The one-doc write pipeline over declared records: read the repo's records and repo_version
//! in one listing and one batched read, assemble the docs, run the edit engine and the repo
//! audit over the assembled tree, split the edited doc back into records, list only the changed
//! whole records and removals with their reason, condition the list on the repo version, and
//! land it through one `ctx _data record-write` call, retried bounded on a conflict. A refusal
//! writes nothing; `--dry-run` stops before the landing; no lock spans calls.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::audit;
use crate::corpus::{self, LoadError, RepoSnapshot, RepoVersion, StoredDoc};
use crate::declarations;
use crate::edit::{self, EditError, Outcome, Request};
use crate::grammar::Grammar;
use crate::model::KeySpec as ModelKeySpec;
use crate::records::{self, FieldValue, Mechanical, Validated};
use crate::scratch::Scratch;
use crate::split::{self, StoredPiece};
use crate::wire::{self, Doorway};

const RETRIES: usize = 5;

static SEED_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A pipeline refusal: the exit code, any raw stderr to print before the line (the audit's
/// own output), and the line after the verb's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// 1 a semantic refusal, 2 a storage or engine failure.
    pub rc: i32,
    /// Bytes to print before the verb's line, verbatim.
    pub raw: Vec<u8>,
    /// The message after the verb's name, when there is one.
    pub line: Option<String>,
}

pub(crate) fn fail(rc: i32, line: impl Into<String>) -> Failure {
    Failure {
        rc,
        raw: Vec::new(),
        line: Some(line.into()),
    }
}

pub(crate) struct RepoRead {
    pub(crate) keys: Vec<Vec<u8>>,
    pub(crate) tree: PathBuf,
    pub(crate) snapshot: RepoSnapshot,
}

impl RepoRead {
    fn doc(&self, slug: &str) -> Option<&StoredDoc> {
        self.snapshot.docs.iter().find(|d| d.slug == slug)
    }
}

/// Run the one-doc pipeline, retried bounded on a conflict.
///
/// # Errors
///
/// A refusal at any step: the read, the edit, the audit, or the landing.
pub fn run(
    grammar: &Grammar,
    doorway: &Doorway,
    scratch: &Scratch,
    verb_name: &str,
    label: &str,
    request: &Request,
) -> Result<Vec<u8>, Failure> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        match once(grammar, doorway, scratch, verb_name, label, request) {
            Ok(Some(answer)) => return Ok(answer),
            Ok(None) => {
                if attempt >= RETRIES {
                    return Err(fail(1, "the corpus kept changing; retry (ERR_CONFLICT)"));
                }
            }
            Err(failure) => return Err(failure),
        }
    }
}

fn refusal_failure(refusal: &wire::Refusal) -> Failure {
    if let Some(line) = wire::refusal_line(&refusal.stderr) {
        Failure {
            rc: refusal.rc,
            raw: Vec::new(),
            line: Some(String::from_utf8_lossy(&line).into_owned()),
        }
    } else {
        Failure {
            rc: refusal.rc,
            raw: refusal.stderr.clone(),
            line: None,
        }
    }
}

fn retryable(line: &str) -> bool {
    line.contains("(ERR_CONFLICT)")
        || (line.contains("(ERR_ENTITY_EXISTS)") && line.contains("repo_version/"))
}

fn read_repo(
    grammar: &Grammar,
    doorway: &Doorway,
    scratch: &Scratch,
    repo: &str,
) -> Result<RepoRead, Failure> {
    let tree = scratch.path().join("write");
    let _ = fs::remove_dir_all(&tree);
    let dir = tree.join("docs").join(repo);
    fs::create_dir_all(&dir)
        .map_err(|_| fail(2, "cannot make its write scratch (ERR_STORAGE_WRITE)"))?;
    let snapshot = corpus::load_repo(doorway, grammar, repo).map_err(load_failure)?;
    let mut keys = Vec::with_capacity(snapshot.docs.len());
    for doc in &snapshot.docs {
        let key = format!("{}/{}", doc.repo, doc.slug);
        keys.push(key.into_bytes());
        let path = tree
            .join("docs")
            .join(&doc.repo)
            .join(format!("{}.md", doc.slug));
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|_| fail(2, "cannot stage the repo (ERR_STORAGE_WRITE)"))?;
        }
        fs::write(&path, &doc.markdown)
            .map_err(|_| fail(2, "cannot stage the repo (ERR_STORAGE_WRITE)"))?;
    }
    Ok(RepoRead {
        keys,
        tree,
        snapshot,
    })
}

pub(crate) fn load_failure(error: LoadError) -> Failure {
    match error {
        LoadError::Refusal(refusal) => refusal_failure(&refusal),
        LoadError::Read => fail(2, "cannot read the corpus answer (ERR_STORAGE_READ)"),
        LoadError::Stage => fail(
            2,
            "cannot read a stored record of the corpus (ERR_SCHEMA_VIOLATION)",
        ),
    }
}

pub(crate) fn wire_container(container: &str) -> String {
    if container == "doc" || container == "repo_version" {
        container.to_string()
    } else {
        format!("doc/{container}")
    }
}

pub(crate) fn emit_record_item(
    out: &mut Vec<u8>,
    container: &str,
    address: &str,
    condition: Option<&str>,
    content: &[u8],
) {
    out.extend_from_slice(b"item=record\n");
    out.extend_from_slice(format!("container={container}\n").as_bytes());
    out.extend_from_slice(format!("address={address}\n").as_bytes());
    if let Some(condition) = condition {
        out.extend_from_slice(format!("if-version={condition}\n").as_bytes());
    }
    out.extend_from_slice(content);
}

pub(crate) fn emit_remove_item(out: &mut Vec<u8>, container: &str, address: &str, reason: &str) {
    out.extend_from_slice(b"item=remove\n");
    out.extend_from_slice(format!("container={container}\n").as_bytes());
    out.extend_from_slice(format!("address={address}\n").as_bytes());
    out.extend_from_slice(format!("reason={}\n", records::escape(reason)).as_bytes());
}

pub(crate) fn repo_version_item(
    repo: &str,
    version: &Option<RepoVersion>,
) -> Result<Vec<u8>, Failure> {
    let decl = declarations::by_name("repo_version").ok_or_else(|| {
        fail(
            2,
            "the repo_version declaration is missing (ERR_SCHEMA_VIOLATION)",
        )
    })?;
    let key = corpus::doc_key("repo_version", &format!("{repo}/version"));
    let mut out = Vec::new();
    match version {
        None => {
            let record = Validated {
                fields: vec![
                    ("repo".to_string(), FieldValue::Line(repo.to_string())),
                    ("version".to_string(), FieldValue::Line("1".to_string())),
                ],
                refs: Vec::new(),
                mechanical: Mechanical::unknown(),
            };
            let content = record.emit_content(&decl);
            emit_record_item(&mut out, "repo_version", &key, Some("absent"), &content);
        }
        Some(existing) => {
            if existing.version != existing.state_version {
                return Err(fail(
                    1,
                    format!(
                        "the repo version record of '{repo}' has version {} and _version {}; they must agree (ERR_SCHEMA_VIOLATION)",
                        existing.version, existing.state_version
                    ),
                ));
            }
            let next = existing.version.saturating_add(1);
            let record = Validated {
                fields: vec![
                    ("repo".to_string(), FieldValue::Line(repo.to_string())),
                    ("version".to_string(), FieldValue::Line(next.to_string())),
                ],
                refs: Vec::new(),
                mechanical: Mechanical::unknown(),
            };
            let content = record.emit_content(&decl);
            emit_record_item(
                &mut out,
                "repo_version",
                &key,
                Some(&existing.state_version.to_string()),
                &content,
            );
        }
    }
    Ok(out)
}

pub(crate) fn declaration_for(container: &str) -> Result<records::Decl, Failure> {
    declarations::by_name(container).ok_or_else(|| {
        fail(
            2,
            format!("the '{container}' declaration is missing (ERR_SCHEMA_VIOLATION)"),
        )
    })
}

/// Translation of a keyless or legacy entry addressed by its generated record id into the
/// engine's internal place, so the edit engine can find the entry in markdown that carries no id.
fn translate_keyless(
    grammar: &Grammar,
    request: &Request,
    old_doc: Option<&StoredDoc>,
) -> (Request, Option<String>) {
    let mut request = request.clone();
    let Some(doc) = old_doc else {
        return (request, None);
    };
    if request.key.is_empty() || request.op != "entry" && request.op != "pitfall" {
        return (request, None);
    }
    let Some(schema) = grammar.block(request.block.as_bytes()) else {
        return (request, None);
    };
    let keyless_block = schema.key == b"none";
    let id_keyed = schema.key == b"id";
    if !keyless_block && !id_keyed {
        return (request, None);
    }
    let wanted = crate::address::entry_record_name(
        &request.repo,
        &request.slug,
        &request.block,
        &request.key,
    );
    let mut same: Vec<&StoredPiece> = doc
        .pieces
        .iter()
        .filter(|p| p.container == request.block)
        .collect();
    same.sort_by(|a, b| a.key.cmp(&b.key));
    let Some((index, piece)) = same.iter().enumerate().find(|(_, p)| p.key == wanted) else {
        return (request, None);
    };
    if id_keyed && piece.record.line_opt("id").is_some_and(|id| !id.is_empty()) {
        return (request, None);
    }
    let place = format!("#{}", index + 1);
    request.key = place.clone();
    (request, Some(place))
}

fn replace_any_place(note: &mut Vec<u8>, shown: &str) {
    let mut i = 0;
    while i < note.len() {
        if note[i] == b'#' && note.get(i + 1).is_some_and(u8::is_ascii_digit) {
            let mut end = i + 1;
            while end < note.len() && note[end].is_ascii_digit() {
                end += 1;
            }
            let mut replaced = Vec::with_capacity(note.len() + shown.len());
            replaced.extend_from_slice(&note[..i]);
            replaced.extend_from_slice(shown.as_bytes());
            replaced.extend_from_slice(&note[end..]);
            *note = replaced;
            return;
        }
        i += 1;
    }
}

fn clean_note(outcome: &mut Outcome, place: &str, shown: &str) {
    let from = place.as_bytes();
    let to = shown.as_bytes();
    if !outcome.note.windows(from.len()).any(|w| w == from) {
        return;
    }
    let mut replaced = Vec::with_capacity(outcome.note.len());
    let mut i = 0;
    while i < outcome.note.len() {
        if outcome.note.get(i..i + from.len()) == Some(from) {
            replaced.extend_from_slice(to);
            i += from.len();
        } else {
            replaced.push(outcome.note[i]);
            i += 1;
        }
    }
    outcome.note = replaced;
}

/// Whether every record name a doc's diff would write or remove is admissible under the docs
/// record-name rule, so its trace key `_trace/<record-name>/<version>` is admissible on
/// ctx-core's reserved key path too. A dry run validates the planned names the real write would
/// land, refusing a name (for example an old `.md`-suffixed record name) instead of passing.
pub(crate) fn check_planned_names(doc_key: &str, diff: &split::Diff) -> Result<(), Failure> {
    check_planned_name(doc_key)?;
    for piece in diff.changed_pieces.iter().chain(diff.removed_pieces.iter()) {
        check_planned_name(&piece.key)?;
    }
    Ok(())
}

/// One planned record name against the docs record-name rule.
pub(crate) fn check_planned_name(name: &str) -> Result<(), Failure> {
    if crate::address::name_ok(name) {
        Ok(())
    } else {
        Err(fail(
            1,
            format!(
                "record name '{name}' breaks the docs record-name rule; its trace key would be refused (ERR_INVALID_ARGUMENT)"
            ),
        ))
    }
}

fn key_fields(grammar: &Grammar, block: &str) -> Vec<String> {
    let Some(schema) = grammar.block(block.as_bytes()) else {
        return Vec::new();
    };
    match ModelKeySpec::parse(&schema.key) {
        ModelKeySpec::None => Vec::new(),
        ModelKeySpec::Id => vec!["id".to_string()],
        ModelKeySpec::Field(name) => vec![String::from_utf8_lossy(&name).into_owned()],
        ModelKeySpec::Pair(a, b) => vec![
            String::from_utf8_lossy(&a).into_owned(),
            String::from_utf8_lossy(&b).into_owned(),
        ],
    }
}

fn refuse_key_edit(grammar: &Grammar, request: &Request) -> Result<(), Failure> {
    if request.op != "entry" && request.op != "pitfall" && request.op != "rule" {
        return Ok(());
    }
    if request.key.is_empty() || request.remove {
        return Ok(());
    }
    let fields = key_fields(grammar, &request.block);
    if fields.iter().any(|key_field| {
        request
            .actions
            .iter()
            .any(|a| a.field == key_field.as_bytes())
    }) {
        return Err(fail(
            1,
            "a key field never changes in place; create the new entry and remove the old (ERR_INVALID_ARGUMENT)",
        ));
    }
    Ok(())
}

fn once(
    grammar: &Grammar,
    doorway: &Doorway,
    scratch: &Scratch,
    verb_name: &str,
    label: &str,
    request: &Request,
) -> Result<Option<Vec<u8>>, Failure> {
    if request.key.starts_with('#') {
        return Err(fail(
            1,
            format!(
                "addressing an entry by its place '{}' is gone; address it by its id or key (ERR_INVALID_ARGUMENT)",
                request.key
            ),
        ));
    }
    refuse_key_edit(grammar, request)?;
    let repo = request.repo.clone();
    let doc_key = format!("{}/{}", request.repo, request.slug);
    let read = read_repo(grammar, doorway, scratch, &repo)?;
    let old_doc = read.doc(&request.slug).cloned();
    let exists = old_doc.is_some();
    let old_bytes = old_doc
        .as_ref()
        .map_or_else(Vec::new, |d| d.markdown.clone());
    match request.op.as_str() {
        "new" => {
            if exists {
                return Err(fail(
                    1,
                    format!(
                        "{}/{} already exists (ERR_ENTITY_EXISTS)",
                        request.repo, request.slug
                    ),
                ));
            }
        }
        "write" => {
            if exists {
                if !request.replace {
                    return Err(fail(
                        1,
                        format!(
                            "{}/{} already exists; --replace rewrites it whole (ERR_ENTITY_EXISTS)",
                            request.repo, request.slug
                        ),
                    ));
                }
            } else if request.replace {
                return Err(fail(
                    1,
                    format!(
                        "no such doc: {}/{}; --replace rewrites an existing doc (ERR_ENTITY_NOT_FOUND)",
                        request.repo, request.slug
                    ),
                ));
            }
        }
        _ => {
            if !exists {
                return Err(fail(
                    1,
                    format!(
                        "no such doc: {}/{} (ERR_ENTITY_NOT_FOUND)",
                        request.repo, request.slug
                    ),
                ));
            }
        }
    }
    let input = match request.op.as_str() {
        "new" => Vec::new(),
        "write" => request.payload.clone(),
        _ => old_bytes.clone(),
    };
    let (mut attempt, internal_place) = translate_keyless(grammar, request, old_doc.as_ref());
    if request.op == "entry" || request.op == "ids" {
        attempt.seed = Some(id_seed());
    }
    attempt.no_eol = input.last().is_some_and(|&b| b != b'\n');
    let mut outcome = edit::run(&attempt, grammar, &input).map_err(|e| fail(1, e.message))?;
    if let Some(place) = &internal_place {
        clean_note(&mut outcome, place, &request.key);
    }
    // split the edited doc back into records
    let old_pieces: &[StoredPiece] = old_doc.as_ref().map_or(&[], |d| d.pieces.as_slice());
    let split_seed = attempt.seed.clone();
    let split_doc = split::parse_doc(
        &request.repo,
        &request.slug,
        &outcome.stdout,
        grammar,
        old_pieces,
        split_seed.as_deref(),
        false,
    )
    .map_err(|message| fail(1, message))?;
    let diff = split::diff(old_doc.as_ref().map(|d| &d.record), old_pieces, &split_doc);
    if request.op == "entry" && request.key.is_empty() {
        if let Some(piece) = diff.changed_pieces.iter().find(|p| {
            p.container == request.block && !old_pieces.iter().any(|old| old.key == p.key)
        }) {
            if let Some(id) = piece.key.rsplit('/').next() {
                replace_any_place(&mut outcome.note, id);
            }
        }
    }
    let item_changed =
        diff.doc_changed || !diff.changed_pieces.is_empty() || !diff.removed_pieces.is_empty();
    if exists && !item_changed {
        return Ok(Some(
            format!(
                "{label}: {}/{} unchanged (nothing written)\n",
                request.repo, request.slug
            )
            .into_bytes(),
        ));
    }
    let removal_reason = if request.op == "ids" {
        "keyed by ctx docs ids".to_string()
    } else if request.op == "section" && request.reason.trim().is_empty() {
        "replaced by ctx docs section".to_string()
    } else {
        request.reason.clone()
    };
    if !diff.removed_pieces.is_empty() && removal_reason.trim().is_empty() {
        if request.op == "write" {
            return Err(fail(
                1,
                "a replacement that drops a piece needs its reason; say why (--reason=\"...\") (ERR_INVALID_ARGUMENT)",
            ));
        }
        return Err(fail(
            1,
            "a removal needs its reason; say why (--reason=\"...\") (ERR_INVALID_ARGUMENT)",
        ));
    }
    check_planned_names(&split_doc.doc_key, &diff)?;
    if request.dry {
        let mut answer = say(label, &request.repo, &request.slug, &outcome);
        answer.extend_from_slice(format!("{verb_name}: dry run, nothing written\n").as_bytes());
        return Ok(Some(answer));
    }
    let edited = read
        .tree
        .join("docs")
        .join(&request.repo)
        .join(format!("{}.md", request.slug));
    if let Some(parent) = edited.parent() {
        fs::create_dir_all(parent)
            .map_err(|_| fail(2, "cannot make its write scratch (ERR_STORAGE_WRITE)"))?;
    }
    fs::write(&edited, &outcome.stdout)
        .map_err(|_| fail(2, "cannot stage the edited doc (ERR_STORAGE_WRITE)"))?;
    let mut audit_keys = read.keys.clone();
    if !exists {
        audit_keys.push(doc_key.clone().into_bytes());
    }
    let audit_files = audit_paths(&read.tree, &audit_keys, repo.as_bytes());
    let report = audit::audit_named(&audit_files, grammar);
    if !report.clean() {
        return Err(Failure {
            rc: 1,
            raw: report.stderr,
            line: Some(format!(
                "the result fails the grammar audit of repo {}; nothing written (ERR_SCHEMA_VIOLATION)",
                request.repo
            )),
        });
    }
    let mut wire_bytes = Vec::new();
    if diff.doc_changed {
        let decl = declaration_for("doc")?;
        emit_record_item(
            &mut wire_bytes,
            "doc",
            &split_doc.doc_key,
            None,
            &split_doc.record.emit_content(&decl),
        );
    }
    for piece in &diff.changed_pieces {
        let decl = declaration_for(&piece.container)?;
        emit_record_item(
            &mut wire_bytes,
            &wire_container(&piece.container),
            &piece.key,
            None,
            &piece.record.emit_content(&decl),
        );
    }
    for piece in &diff.removed_pieces {
        emit_remove_item(
            &mut wire_bytes,
            &wire_container(&piece.container),
            &piece.key,
            &removal_reason,
        );
    }
    wire_bytes.extend_from_slice(&repo_version_item(&repo, &read.snapshot.repo_version)?);
    match corpus::write_records(doorway, &wire_bytes) {
        Ok(_) => Ok(Some(say(label, &request.repo, &request.slug, &outcome))),
        Err(refusal) => {
            let line = wire::refusal_line(&refusal.stderr)
                .map_or_else(String::new, |l| String::from_utf8_lossy(&l).into_owned());
            if retryable(&line) {
                Ok(None)
            } else if line.contains("(ERR_ENTITY_EXISTS)") && line.contains("was removed") {
                Err(fail(1, line))
            } else if line.contains("(ERR_ENTITY_EXISTS)")
                && (request.op == "new" || request.op == "write")
            {
                Err(fail(
                    1,
                    if request.op == "write" {
                        format!(
                            "{}/{} already exists; --replace rewrites it whole (ERR_ENTITY_EXISTS)",
                            request.repo, request.slug
                        )
                    } else {
                        format!(
                            "{}/{} already exists (ERR_ENTITY_EXISTS)",
                            request.repo, request.slug
                        )
                    },
                ))
            } else if line.is_empty() {
                Err(Failure {
                    rc: refusal.rc,
                    raw: refusal.stderr,
                    line: None,
                })
            } else {
                Err(fail(refusal.rc, line))
            }
        }
    }
}

pub(crate) fn audit_paths(tree: &Path, keys: &[Vec<u8>], repo: &[u8]) -> Vec<(PathBuf, String)> {
    let mut selected: Vec<(PathBuf, String)> = keys
        .iter()
        .filter(|key| corpus::in_repo(key, repo))
        .map(|key| {
            (
                tree.join(corpus::address(key)),
                format!("docs/{}.md", String::from_utf8_lossy(key)),
            )
        })
        .collect();
    selected.sort_by(|a, b| a.1.as_bytes().cmp(b.1.as_bytes()));
    selected
}

pub(crate) fn say(label: &str, repo: &str, slug: &str, outcome: &Outcome) -> Vec<u8> {
    let mut note = outcome.note.clone();
    if let Some(listing) = &outcome.listing {
        note.push(b'\n');
        note.extend_from_slice(listing);
    }
    if let Some(show) = &outcome.show {
        note.push(b'\n');
        note.extend_from_slice(show);
    }
    let mut out = Vec::new();
    for (i, line) in note.split(|&b| b == b'\n').enumerate() {
        if i == 0 {
            out.extend_from_slice(format!("{label}: {repo}/{slug} ").as_bytes());
        }
        out.extend_from_slice(line);
        out.push(b'\n');
    }
    out
}

pub(crate) fn id_seed() -> String {
    if let Ok(seed) = std::env::var("DOCS_ID_SEED") {
        if !seed.is_empty() {
            return seed;
        }
    }
    #[cfg(unix)]
    {
        use std::io::Read;
        if let Ok(mut device) = fs::File::open("/dev/urandom") {
            let mut word = [0u8; 4];
            if device.read_exact(&mut word).is_ok() {
                return u32::from_ne_bytes(word).to_string();
            }
        }
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let n = SEED_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}{nanos}{n}", std::process::id())
}

impl From<EditError> for Failure {
    fn from(error: EditError) -> Self {
        fail(1, error.message)
    }
}

/// The record-write wire of a doc's diff against its standing records: changed and new whole
/// records, removals with the reason, and the repo version update when anything changed.
pub(crate) fn build_diff_wire(
    old_doc: Option<&Validated>,
    old_pieces: &[StoredPiece],
    new_doc: &split::SplitDoc,
    doc_key: &str,
    removal_reason: &str,
) -> Result<(Vec<u8>, bool), Failure> {
    let diff = split::diff(old_doc, old_pieces, new_doc);
    let changed =
        diff.doc_changed || !diff.changed_pieces.is_empty() || !diff.removed_pieces.is_empty();
    if !diff.removed_pieces.is_empty() && removal_reason.trim().is_empty() {
        return Err(fail(
            1,
            "a removal needs its reason; say why (--reason=\"...\") (ERR_INVALID_ARGUMENT)",
        ));
    }
    let mut wire_bytes = Vec::new();
    if diff.doc_changed {
        let decl = declaration_for("doc")?;
        emit_record_item(
            &mut wire_bytes,
            "doc",
            doc_key,
            None,
            &new_doc.record.emit_content(&decl),
        );
    }
    for piece in &diff.changed_pieces {
        let decl = declaration_for(&piece.container)?;
        emit_record_item(
            &mut wire_bytes,
            &wire_container(&piece.container),
            &piece.key,
            None,
            &piece.record.emit_content(&decl),
        );
    }
    for piece in &diff.removed_pieces {
        emit_remove_item(
            &mut wire_bytes,
            &wire_container(&piece.container),
            &piece.key,
            removal_reason,
        );
    }
    Ok((wire_bytes, changed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_prefixes_the_note_and_keeps_its_other_lines() {
        let outcome = Outcome {
            stdout: Vec::new(),
            note: b"header updated (description)".to_vec(),
            listing: None,
            show: None,
        };
        assert_eq!(
            String::from_utf8_lossy(&say("docs header", "r", "s", &outcome)),
            "docs header: r/s header updated (description)\n"
        );
    }

    #[test]
    fn a_dry_show_follows_the_note_line() {
        let outcome = Outcome {
            stdout: Vec::new(),
            note: b"entry/x added at the end".to_vec(),
            listing: None,
            show: Some(b"  - rule: \"x\"".to_vec()),
        };
        assert_eq!(
            String::from_utf8_lossy(&say("docs entry", "r", "s", &outcome)),
            "docs entry: r/s entry/x added at the end\n  - rule: \"x\"\n"
        );
    }

    #[test]
    fn the_audit_labels_order_as_the_shell_glob_does() {
        let keys = vec![b"r/foo".to_vec(), b"r/foo-bar".to_vec()];
        let paths = audit_paths(Path::new("/tree"), &keys, b"r");
        let labels: Vec<&str> = paths.iter().map(|(_, label)| label.as_str()).collect();
        assert_eq!(labels, vec!["docs/r/foo-bar.md", "docs/r/foo.md"]);
    }

    #[test]
    fn planned_old_md_record_names_refuse_and_stripped_names_pass() {
        let record = Validated {
            fields: Vec::new(),
            refs: Vec::new(),
            mechanical: Mechanical::unknown(),
        };
        let old = StoredPiece {
            container: "see_also".to_string(),
            key: "workspace/testing/see_also/docs-testing.md".to_string(),
            record: record.clone(),
        };
        let refused = split::Diff {
            doc_changed: false,
            changed_pieces: Vec::new(),
            removed_pieces: vec![old],
        };
        match check_planned_names("workspace/testing", &refused) {
            Err(failure) => {
                assert_eq!(failure.rc, 1);
                assert!(failure
                    .line
                    .unwrap_or_default()
                    .contains("workspace/testing/see_also/docs-testing.md"));
            }
            Ok(()) => panic!("an old .md-named record refuses"),
        }
        let good = StoredPiece {
            container: "see_also".to_string(),
            key: "workspace/testing/see_also/docs-testing".to_string(),
            record,
        };
        assert!(check_planned_names(
            "workspace/testing",
            &split::Diff {
                doc_changed: false,
                changed_pieces: vec![good],
                removed_pieces: Vec::new(),
            }
        )
        .is_ok());
    }

    #[test]
    fn the_write_wire_carries_no_mechanical_fields() {
        let text =
            include_str!("../../../../.contexture/extensions/modules/docs/scripts/doc.grammar");
        let grammar = Grammar::parse(text).expect("grammar");
        let md = b"@doc capability demo\n  repo: r\n  description: \"A demo\"\n  sources: [src/**]\n  keywords: [demo]\n\n@dependencies\n  - target: core\n    nature: internal\n    why: \"needed\"\n";
        let new_doc = split::parse_doc("r", "demo", md, &grammar, &[], None, false).expect("split");
        let (wire, changed) = build_diff_wire(None, &[], &new_doc, "r/demo", "gone").expect("wire");
        assert!(changed);
        let text = String::from_utf8(wire).expect("utf8");
        for field in ["\n_born:", "\n_changed:", "\n_change:", "\n_version:"] {
            assert!(!text.contains(field), "wire carries {field}:\n{text}");
        }
        assert!(text.contains("container=doc\naddress=r/demo\n"));
        assert!(text.contains("container=doc/dependencies\naddress=r/demo/dependencies/core\n"));
    }
}
