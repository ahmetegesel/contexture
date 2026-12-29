//! The docs extension's logical addresses mapped to record names, and the one widened renaming
//! rule of table 5 section 4: a refused byte becomes a dash, a leading dash or underscore
//! becomes `x`, a trailing namespace suffix `.md` is stripped repeatedly so no record-name
//! segment ever ends with it (a record's trace key makes every segment interior and ctx-core's
//! reserved key rule refuses an interior segment ending with the suffix), a trailing dot
//! becomes a dash after that strip, a Windows reserved base gets a trailing dash, a segment is
//! capped at 200 bytes and a record name at 484 bytes shortened as prefix, dash, and the first
//! 12 hex digits of sha256(original), a taken name takes the lowest free counter with case-fold
//! twins counted as taken, and old addresses normalize through the same rule. Stored key and
//! ref fields keep the shown text; only the record name changes.
//!
//! docs-core is a std-only workspace with no ctx-core dependency, so the rule carries its own
//! copy here; the docs extension owns it.

use crate::sha256;

/// The whole record-name cap: 512-byte key cap less `_trace/` (7) and the longest version
/// suffix `/18446744073709551615` (21) leaves 484.
pub const RECORD_NAME_CAP: usize = 484;
/// The per-segment cap.
pub const SEGMENT_CAP: usize = 200;
/// The short hash's length in hex characters.
const SHORT_HASH: usize = 12;
/// The namespace suffix the docs data file declares (`suffix: .md`). A record-name segment
/// never ends with it, because `_trace/<record-name>/<version>` makes every segment interior
/// and ctx-core's reserved key rule refuses an interior segment ending with the suffix.
const NAMESPACE_SUFFIX: &[u8] = b".md";

fn allowed(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')
}

fn windows_reserved_base(base: &[u8]) -> bool {
    let lower: Vec<u8> = base.iter().map(u8::to_ascii_lowercase).collect();
    if matches!(lower.as_slice(), b"con" | b"prn" | b"aux" | b"nul") {
        return true;
    }
    lower.len() == 4
        && (lower.starts_with(b"com") || lower.starts_with(b"lpt"))
        && lower.get(3).is_some_and(u8::is_ascii_digit)
}

fn base_before_dot(seg: &[u8]) -> &[u8] {
    seg.iter()
        .position(|&byte| byte == b'.')
        .map_or(seg, |at| &seg[..at])
}

fn short_hash(original: &[u8]) -> Vec<u8> {
    let mut hex = sha256::hex(original);
    hex.truncate(SHORT_HASH);
    hex
}

fn shorten(original: &[u8], source: &[u8], max: usize) -> Vec<u8> {
    let hash = short_hash(original);
    let tail = 1 + hash.len();
    if max <= tail {
        return source
            .get(..source.len().min(max))
            .unwrap_or_default()
            .to_vec();
    }
    let mut head = source
        .get(..source.len().min(max - tail))
        .unwrap_or_default()
        .to_vec();
    while head.last() == Some(&b'/') {
        head.pop();
    }
    let mut out = head;
    out.push(b'-');
    out.extend_from_slice(&hash);
    out
}

fn normalize_segment_bytes(seg: &[u8]) -> Vec<u8> {
    let original = seg;
    let mut out: Vec<u8> = seg
        .iter()
        .map(|&byte| if allowed(byte) { byte } else { b'-' })
        .collect();
    if out.is_empty() {
        out.push(b'x');
    }
    match out.first_mut() {
        Some(first) if !first.is_ascii_alphanumeric() => *first = b'x',
        _ => {}
    }
    while out.ends_with(NAMESPACE_SUFFIX) {
        out.truncate(out.len() - NAMESPACE_SUFFIX.len());
    }
    if out.is_empty() {
        out.push(b'x');
    }
    if out.last() == Some(&b'.') {
        if let Some(last) = out.last_mut() {
            *last = b'-';
        }
    }
    let base_len = base_before_dot(&out).len();
    if windows_reserved_base(out.get(..base_len).unwrap_or_default()) {
        out.insert(base_len, b'-');
    }
    if out.len() > SEGMENT_CAP {
        out = shorten(original, &out, SEGMENT_CAP);
    }
    out
}

fn normalize_name_bytes(asked: &[u8]) -> Vec<u8> {
    let segs: Vec<&[u8]> = asked.split(|&byte| byte == b'/').collect();
    let parts: Vec<Vec<u8>> = segs
        .iter()
        .map(|seg| normalize_segment_bytes(seg))
        .collect();
    let joined = join_parts(&parts);
    if joined.len() > RECORD_NAME_CAP {
        shorten(asked, &joined, RECORD_NAME_CAP)
    } else {
        joined
    }
}

fn join_parts(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            out.push(b'/');
        }
        out.extend_from_slice(part);
    }
    out
}

fn bytes_to_string(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Normalize one record-name segment without collision handling.
#[must_use]
pub fn normalize_segment(segment: &str) -> String {
    bytes_to_string(normalize_segment_bytes(segment.as_bytes()))
}

/// Normalize an asked record name to the name storage admits, applying every clause and the two
/// caps, without collision handling.
#[must_use]
pub fn normalize_name(asked: &str) -> String {
    bytes_to_string(normalize_name_bytes(asked.as_bytes()))
}

fn base_ok(seg: &[u8]) -> bool {
    !seg.is_empty()
        && seg.len() <= SEGMENT_CAP
        && seg.first().is_some_and(|c| c.is_ascii_alphanumeric())
        && seg
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
        && seg.last() != Some(&b'.')
        && !seg.ends_with(NAMESPACE_SUFFIX)
        && !windows_reserved_base(base_before_dot(seg))
}

/// Whether a name storage admits as written under the renaming rule's own clauses. No segment
/// ends with the namespace suffix `.md`, so the trace key `_trace/<name>/<version>` built from
/// an admitted name is admissible on ctx-core's reserved key path too.
#[must_use]
pub fn name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= RECORD_NAME_CAP
        && name.split('/').all(|seg| base_ok(seg.as_bytes()))
}

fn fold(name: &[u8]) -> Vec<u8> {
    name.iter().map(u8::to_ascii_lowercase).collect()
}

fn taken(taken_names: &[String], candidate: &[u8]) -> bool {
    let folded = fold(candidate);
    taken_names
        .iter()
        .any(|name| fold(name.as_bytes()) == folded)
}

fn counter_candidate(asked: &[u8], suffix: &[u8]) -> Vec<u8> {
    let segs_in: Vec<&[u8]> = asked.split(|&byte| byte == b'/').collect();
    let mut parts: Vec<Vec<u8>> = segs_in
        .iter()
        .map(|seg| normalize_segment_bytes(seg))
        .collect();
    let max_last = SEGMENT_CAP.saturating_sub(suffix.len());
    if let Some(last) = parts.last_mut() {
        if last.len() > max_last {
            let original_last = segs_in.last().copied().unwrap_or_default();
            *last = shorten(original_last, last, max_last);
        }
    }
    let mut joined = join_parts(&parts);
    let max_total = RECORD_NAME_CAP.saturating_sub(suffix.len());
    if joined.len() > max_total {
        joined = shorten(asked, &joined, max_total);
    }
    joined.extend_from_slice(suffix);
    joined
}

/// The name to store for an asked name given the names already taken: the normalized asked name
/// when free (case-fold twins count as taken), otherwise the same name with the lowest free
/// counter `-2`, `-3`, ... fitted under the caps.
#[must_use]
pub fn rename_name(asked: &str, taken_names: &[String]) -> String {
    let base = normalize_name_bytes(asked.as_bytes());
    if !taken(taken_names, &base) {
        return bytes_to_string(base);
    }
    let mut n: u64 = 2;
    loop {
        let suffix = format!("-{n}");
        let candidate = counter_candidate(asked.as_bytes(), suffix.as_bytes());
        if !taken(taken_names, &candidate) {
            return bytes_to_string(candidate);
        }
        n += 1;
    }
}

/// A list of assigned names that counts case-fold twins as taken.
#[derive(Debug, Clone, Default)]
pub struct Renamer {
    taken: Vec<String>,
}

impl Renamer {
    /// Start from an existing taken list.
    #[must_use]
    pub fn new(taken_names: Vec<String>) -> Self {
        Renamer { taken: taken_names }
    }

    /// Assign one asked name and remember it as taken.
    pub fn assign(&mut self, asked: &str) -> String {
        let name = rename_name(asked, &self.taken);
        self.taken.push(name.clone());
        name
    }

    /// Assign one asked name forcing the lowest free counter even when the plain name is free:
    /// the one renaming rule applied to a duplicate key or id, the first keeping the plain name.
    pub fn assign_distinct(&mut self, asked: &str) -> String {
        let mut with_asked = self.taken.clone();
        with_asked.push(normalize_name(asked));
        let name = rename_name(asked, &with_asked);
        self.taken.push(name.clone());
        name
    }

    /// The names assigned or already taken.
    #[must_use]
    pub fn taken(&self) -> &[String] {
        &self.taken
    }
}

fn assemble(original: &str, parts: &[String]) -> String {
    let joined = parts.join("/");
    if joined.len() > RECORD_NAME_CAP {
        bytes_to_string(shorten(
            original.as_bytes(),
            joined.as_bytes(),
            RECORD_NAME_CAP,
        ))
    } else {
        joined
    }
}

/// A doc's record name: `<repo>/<slug>` with each segment through the rule and the whole cap.
#[must_use]
pub fn doc_record_name(repo: &str, slug: &str) -> String {
    normalize_name(&format!("{repo}/{slug}"))
}

/// A doc's `member_source` record name.
#[must_use]
pub fn member_source_record_name(repo: &str, slug: &str) -> String {
    let original = format!("{repo}/{slug}/member_source/member_source");
    assemble(
        &original,
        &[
            normalize_segment(repo),
            normalize_segment(slug),
            "member_source".to_string(),
            "member_source".to_string(),
        ],
    )
}

/// A `@rule` record name: the two-part id's slash becomes a dash.
#[must_use]
pub fn rule_record_name(repo: &str, slug: &str, id: &str) -> String {
    let original = format!("{repo}/{slug}/rule/{id}");
    assemble(
        &original,
        &[
            normalize_segment(repo),
            normalize_segment(slug),
            "rule".to_string(),
            normalize_segment(id),
        ],
    )
}

/// A list-block entry's record name: the entry key value becomes one renamed segment.
#[must_use]
pub fn entry_record_name(repo: &str, slug: &str, block: &str, key: &str) -> String {
    let original = format!("{repo}/{slug}/{block}/{key}");
    assemble(
        &original,
        &[
            normalize_segment(repo),
            normalize_segment(slug),
            normalize_segment(block),
            normalize_segment(key),
        ],
    )
}

/// A repo version record's name: `repo_version/<repo>/version`.
#[must_use]
pub fn repo_version_record_name(repo: &str) -> String {
    let original = format!("repo_version/{repo}/version");
    assemble(
        &original,
        &[
            "repo_version".to_string(),
            normalize_segment(repo),
            "version".to_string(),
        ],
    )
}

const LIST_BLOCKS: [&str; 21] = [
    "responsibilities",
    "contract",
    "dependencies",
    "edges",
    "pitfalls",
    "patterns",
    "see_also",
    "members",
    "components",
    "layers",
    "stages",
    "deployables",
    "data_flow",
    "dependency_rules",
    "run",
    "build",
    "test",
    "debug",
    "observability",
    "areas",
    "caveats",
];

fn decode_percent(segment: &str) -> String {
    let bytes = segment.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes.get(i) == Some(&b'%') {
            let hi = bytes.get(i + 1).and_then(|b| hex_value(*b));
            let lo = bytes.get(i + 2).and_then(|b| hex_value(*b));
            if let (Some(hi), Some(lo)) = (hi, lo) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        if let Some(byte) = bytes.get(i) {
            out.push(*byte);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn letter_block(letter: char) -> Option<&'static str> {
    match letter {
        'r' => Some("contract"),
        'o' => Some("responsibilities"),
        'p' => Some("pitfalls"),
        'c' => Some("caveats"),
        'd' => Some("dependency_rules"),
        'a' => Some("patterns"),
        'm' => Some("components"),
        'l' => Some("layers"),
        's' => Some("stages"),
        'e' => Some("deployables"),
        'f' => Some("data_flow"),
        'u' => Some("run"),
        'b' => Some("build"),
        't' => Some("test"),
        'g' => Some("debug"),
        'v' => Some("observability"),
        'y' => Some("areas"),
        'n' => Some("members"),
        'i' => Some("edges"),
        _ => None,
    }
}

/// The block an id-keyed generated id names, when its suffix carries the docs id grammar's
/// letter (`<slug>-<letter>-<token>` or `<slug>-<letter><N>`).
#[must_use]
pub fn id_block(id: &str) -> Option<&'static str> {
    let parts: Vec<&str> = id.split('-').collect();
    let last = parts.last().copied()?;
    if last.len() > 1 {
        let mut chars = last.chars();
        if let Some(first) = chars.next() {
            if chars.all(|c| c.is_ascii_digit()) {
                if let Some(block) = letter_block(first) {
                    return Some(block);
                }
            }
        }
    }
    if last.len() == 5
        && last
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    {
        if let Some(prev) = parts.get(parts.len().saturating_sub(2)) {
            let mut chars = prev.chars();
            if let Some(first) = chars.next() {
                if chars.next().is_none() {
                    return letter_block(first);
                }
            }
        }
    }
    None
}

/// An old logical docs address parsed into its shown parts: a doc by shown repo and slug, a repo
/// version, or a piece by its shown container and key (rule id, entry key, or generated id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OldAddress {
    /// A doc read by its shown repo and slug.
    Doc {
        /// The shown repo field.
        repo: String,
        /// The shown slug field.
        slug: String,
    },
    /// A repo version record.
    RepoVersion {
        /// The shown repo field.
        repo: String,
    },
    /// A piece inside a doc: a rule, member_source, or list entry, by its shown container and key.
    Entry {
        /// The shown repo field.
        repo: String,
        /// The shown slug field.
        slug: String,
        /// The container/block name.
        container: String,
        /// The old key as shown in the entry's key field (or generated id).
        key: String,
    },
}

/// Parse an old logical docs address into its shown parts. Accepts the bare path after `docs#`,
/// the CLI `docs/<repo>/<slug>.md` spelling, and the encoded surface spelling (percent escapes
/// decoded once before the rule applies); an id-keyed entry given by its older three-segment
/// surface address resolves its block from the generated id's letter.
///
/// # Errors
///
/// A path shape that names no doc, rule, entry, member_source, or repo_version record.
pub fn parse_old_address(address: &str) -> Result<OldAddress, String> {
    let mut text = address.trim();
    if let Some(rest) = text.strip_prefix("docs#") {
        text = rest;
    } else if let Some(rest) = text.strip_prefix("docs/") {
        text = rest.strip_suffix(".md").unwrap_or(rest);
    }
    let raw: Vec<&str> = text.split('/').collect();
    if raw.iter().any(|seg| seg.is_empty()) {
        return Err(format!("old address '{address}' has an empty segment"));
    }
    let segments: Vec<String> = raw.iter().map(|seg| decode_percent(seg)).collect();
    match segments.len() {
        0 => Err(format!("old address '{address}' is empty")),
        1 => {
            let only = segments.first().map(String::as_str).unwrap_or_default();
            let Some((repo, slug)) = only.split_once(' ') else {
                return Err(format!("old address '{address}' is not a docs address"));
            };
            Ok(OldAddress::Doc {
                repo: repo.to_string(),
                slug: slug.to_string(),
            })
        }
        2 => Ok(OldAddress::Doc {
            repo: segments.first().cloned().unwrap_or_default(),
            slug: segments.get(1).cloned().unwrap_or_default(),
        }),
        _ => {
            let repo = segments.first().cloned().unwrap_or_default();
            let slug = segments.get(1).cloned().unwrap_or_default();
            let container = segments.get(2).cloned().unwrap_or_default();
            if repo == "repo_version" && segments.len() == 3 && container == "version" {
                return Ok(OldAddress::RepoVersion { repo: slug });
            }
            if container == "member_source" {
                return Ok(OldAddress::Entry {
                    repo,
                    slug,
                    container,
                    key: "member_source".to_string(),
                });
            }
            if container == "rule" {
                let id = segments.get(3..).unwrap_or_default().join("/");
                if id.is_empty() {
                    return Err(format!("old address '{address}' names no rule id"));
                }
                return Ok(OldAddress::Entry {
                    repo,
                    slug,
                    container,
                    key: id,
                });
            }
            if segments.len() == 3 {
                let id = container;
                let Some(block) = id_block(&id) else {
                    return Err(format!(
                        "old address '{address}' names no known id-keyed block"
                    ));
                };
                return Ok(OldAddress::Entry {
                    repo,
                    slug,
                    container: block.to_string(),
                    key: id,
                });
            }
            if !LIST_BLOCKS.contains(&container.as_str()) {
                return Err(format!(
                    "old address '{address}' names unknown block '{container}'"
                ));
            }
            let key = segments.get(3..).unwrap_or_default().join("/");
            if key.is_empty() {
                return Err(format!("old address '{address}' names no entry key"));
            }
            Ok(OldAddress::Entry {
                repo,
                slug,
                container,
                key,
            })
        }
    }
}

/// Normalize an old logical docs address to the record name the same rule gives without collision
/// counters. Callers that read stored records resolve through their shown key fields instead.
///
/// # Errors
///
/// A path shape that names no doc, rule, entry, member_source, or repo_version record.
pub fn normalize_old_address(address: &str) -> Result<String, String> {
    match parse_old_address(address)? {
        OldAddress::Doc { repo, slug } => Ok(doc_record_name(&repo, &slug)),
        OldAddress::RepoVersion { repo } => Ok(repo_version_record_name(&repo)),
        OldAddress::Entry {
            repo,
            slug,
            container,
            key,
        } => {
            if container == "rule" {
                Ok(rule_record_name(&repo, &slug, &key))
            } else if container == "member_source" {
                Ok(member_source_record_name(&repo, &slug))
            } else {
                Ok(entry_record_name(&repo, &slug, &container, &key))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refused_bytes_and_widening_clauses_normalize() {
        assert_eq!(
            normalize_segment("Install an extension"),
            "Install-an-extension"
        );
        assert_eq!(normalize_segment("rust/tests"), "rust-tests");
        assert_eq!(
            normalize_segment("consumes:the status"),
            "consumes-the-status"
        );
        assert_eq!(
            normalize_segment("Run an extension's tests"),
            "Run-an-extension-s-tests"
        );
        assert_eq!(normalize_segment("-leading"), "xleading");
        assert_eq!(normalize_segment("_leading"), "xleading");
        assert_eq!(normalize_segment("trailing."), "trailing-");
        assert_eq!(normalize_segment("CON"), "CON-");
        assert_eq!(normalize_segment("com1.txt"), "com1-.txt");
        assert_eq!(normalize_segment(""), "x");
        assert!(normalize_segment(&"a".repeat(300)).len() <= SEGMENT_CAP);
        assert_eq!(
            normalize_segment(&"a".repeat(300)),
            format!(
                "{}-{}",
                "a".repeat(SEGMENT_CAP - 13),
                &sha256::hex_str(&vec![b'a'; 300])[..12]
            )
        );
    }

    #[test]
    fn caps_and_collisions_follow_the_rule() {
        let long = vec!["b"; 500].join("");
        assert!(normalize_name(&long).len() <= RECORD_NAME_CAP);
        assert!(name_ok(&normalize_name(&long)));
        let taken = vec!["Store".to_string()];
        assert_eq!(rename_name("store", &taken), "store-2");
        assert_eq!(
            rename_name("store", &["store".to_string(), "store-2".to_string()]),
            "store-3"
        );
        assert_eq!(rename_name("fresh", &taken), "fresh");
        let mut renamer = Renamer::new(Vec::new());
        assert_eq!(renamer.assign("a"), "a");
        assert_eq!(renamer.assign("A"), "A-2");
    }

    #[test]
    fn addresses_map_to_record_names() {
        assert_eq!(
            doc_record_name("workspace", "operations"),
            "workspace/operations"
        );
        assert_eq!(
            member_source_record_name("workspace", "family-catalog"),
            "workspace/family-catalog/member_source/member_source"
        );
        assert_eq!(
            rule_record_name("workspace", "conventions", "rust/tests"),
            "workspace/conventions/rule/rust-tests"
        );
        assert_eq!(
            entry_record_name(
                "workspace",
                "operations",
                "run",
                "Install an extension from a catalog"
            ),
            "workspace/operations/run/Install-an-extension-from-a-catalog"
        );
        assert_eq!(
            entry_record_name(
                "workspace",
                "docs-module",
                "edges",
                "consumes:the status-prefixed change delta"
            ),
            "workspace/docs-module/edges/consumes-the-status-prefixed-change-delta"
        );
        assert_eq!(
            repo_version_record_name("workspace"),
            "repo_version/workspace/version"
        );
    }

    #[test]
    fn old_addresses_resolve_through_the_same_normalizer() {
        assert_eq!(
            normalize_old_address("docs#workspace/operations").expect("doc"),
            "workspace/operations"
        );
        assert_eq!(
            normalize_old_address("docs/workspace/operations.md").expect("cli doc"),
            "workspace/operations"
        );
        assert_eq!(
            normalize_old_address("docs#workspace/conventions/rule/rust/tests").expect("rule"),
            "workspace/conventions/rule/rust-tests"
        );
        assert_eq!(
            normalize_old_address(
                "docs#workspace/operations/run/Install%20an%20extension%20from%20a%20catalog"
            )
            .expect("encoded step"),
            "workspace/operations/run/Install-an-extension-from-a-catalog"
        );
        assert_eq!(
            normalize_old_address(
                "docs#workspace/docs-module/edges/consumes:the%20status-prefixed%20change%20delta"
            )
            .expect("edge"),
            "workspace/docs-module/edges/consumes-the-status-prefixed-change-delta"
        );
        assert_eq!(
            normalize_old_address("docs#workspace/operations/test/Run an extension's tests")
                .expect("apostrophe"),
            "workspace/operations/test/Run-an-extension-s-tests"
        );
        assert_eq!(
            normalize_old_address("docs#workspace/store/store-p1").expect("pitfall"),
            "workspace/store/pitfalls/store-p1"
        );
        assert_eq!(
            normalize_old_address("docs#workspace/docs-module/docs-module-o1")
                .expect("responsibility"),
            "workspace/docs-module/responsibilities/docs-module-o1"
        );
        assert_eq!(
            normalize_old_address("repo_version/workspace/version").expect("repo version"),
            "repo_version/workspace/version"
        );
        assert_eq!(
            normalize_old_address("docs#workspace/family-catalog/member_source/member_source")
                .expect("member source"),
            "workspace/family-catalog/member_source/member_source"
        );
        assert!(normalize_old_address("docs#workspace/store/header").is_err());
    }
}
