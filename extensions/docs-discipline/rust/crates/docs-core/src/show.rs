//! The raw entry reader behind `ctx docs query <repo> <slug> --entry <block>/<key>`: the
//! addressed entry's lines exactly as stored, quotes kept, so a write starts from the bytes the
//! doc holds. The addressing is the edit engine's: an id, a natural first field, a composite
//! key, `#N` by place, or a key in its address form.

use crate::entity;
use crate::grammar::Grammar;
use crate::model::{blocks, entries, key_enc, Doc};

/// Why the entry could not be read: the exit code and the line after the verb's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowError {
    /// The refusal's exit code (1 for every entry refusal).
    pub rc: i32,
    /// The message after the verb's name.
    pub message: String,
}

/// The addressed entry's raw lines, newline terminated.
///
/// # Errors
///
/// The doc does not open with its `@doc` line, the block is unknown to the grammar, the doc
/// carries no such block or entry, or a key names more than one entry.
pub fn show(
    repo: &str,
    slug: &str,
    bytes: &[u8],
    grammar: &Grammar,
    block: &[u8],
    key: &[u8],
) -> Result<Vec<u8>, ShowError> {
    let doc = Doc::open(bytes);
    if doc.header().is_none() {
        return Err(ShowError {
            rc: 1,
            message: "the stored doc does not open with its @doc line (ERR_SCHEMA_VIOLATION)"
                .to_string(),
        });
    }
    let found = blocks(&doc);
    if block == b"rule" {
        return match found.iter().find(|b| b.name == b"rule" && b.id == key) {
            Some(rule) => Ok(print(&doc, rule.start, rule.end)),
            None => Err(ShowError {
                rc: 1,
                message: format!(
                    "no rule/{} in {repo}/{slug} (ERR_ENTITY_NOT_FOUND)",
                    String::from_utf8_lossy(key)
                ),
            }),
        };
    }
    let Some(schema) = grammar.blocks.iter().find(|b| b.name == block) else {
        return Err(ShowError {
            rc: 1,
            message: format!(
                "unknown block '{}' (ERR_SCHEMA_VIOLATION)",
                String::from_utf8_lossy(block)
            ),
        });
    };
    let Some(target) = found.iter().find(|b| b.name == block) else {
        return Err(ShowError {
            rc: 1,
            message: format!(
                "the doc carries no @{} block (ERR_ENTITY_NOT_FOUND)",
                String::from_utf8_lossy(block)
            ),
        });
    };
    if schema.shape != b"list" {
        return Ok(print(&doc, target.start, target.end));
    }
    let entries = entries(&doc, target);
    if let Some(ordinal) = ordinal(key) {
        if ordinal == 0 || ordinal > entries.len() {
            return Err(ShowError {
                rc: 1,
                message: format!(
                    "@{} has no entry {} ({} entries) (ERR_ENTITY_NOT_FOUND)",
                    String::from_utf8_lossy(block),
                    String::from_utf8_lossy(key),
                    entries.len()
                ),
            });
        }
        let entry = &entries[ordinal - 1];
        return Ok(print(&doc, entry.start, entry.end));
    }
    let mut hits = 0;
    let mut first: Option<usize> = None;
    for (at, entry) in entries.iter().enumerate() {
        let natural = entity::bare_key(&doc.lines, entry.start, entry.end, &schema.key);
        if natural == key || (!natural.is_empty() && key_enc(&natural) == key) {
            hits += 1;
            if first.is_none() {
                first = Some(at);
            }
        }
    }
    if hits == 0 {
        return Err(ShowError {
            rc: 1,
            message: format!(
                "@{} has no entry '{}' (ERR_ENTITY_NOT_FOUND)",
                String::from_utf8_lossy(block),
                String::from_utf8_lossy(key)
            ),
        });
    }
    if hits > 1 {
        return Err(ShowError {
            rc: 1,
            message: format!(
                "@{} has {hits} entries keyed '{}'; address one by #N (ERR_INVALID_ARGUMENT)",
                String::from_utf8_lossy(block),
                String::from_utf8_lossy(key)
            ),
        });
    }
    let entry = &entries[first.unwrap_or_default()];
    Ok(print(&doc, entry.start, entry.end))
}

/// `#N` as an ordinal, when the key is one.
fn ordinal(key: &[u8]) -> Option<usize> {
    let digits = key.strip_prefix(b"#")?;
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let text = std::str::from_utf8(digits).ok()?;
    Some(text.parse().unwrap_or(usize::MAX))
}

fn print(doc: &Doc, start: usize, end: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for i in start..=end {
        if let Some(line) = doc.line(i) {
            out.extend_from_slice(line);
            out.push(b'\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::Grammar;

    fn grammar() -> Grammar {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../.contexture/extensions/modules/docs/scripts/doc.grammar"
        ))
        .expect("grammar");
        Grammar::parse(&text).expect("schema")
    }

    const DOC: &[u8] = b"@doc capability keys\n  repo: ekeys\n  description: \"d\"\n\n@contract\n  - rule: \"A\"\n    evidence: \"s\"\n  - rule: \"B\"\n    id: keys-r1\n    evidence: \"s2\"\n\n@run\n  - step: \"Install dependencies\"\n    evidence: \"x\"\n";

    #[test]
    fn show_answers_an_entry_by_its_natural_encoded_and_ordinal_key() {
        let doc = DOC;
        let g = grammar();
        let natural = show("ekeys", "keys", doc, &g, b"contract", b"keys-r1").expect("entry");
        assert_eq!(
            natural,
            b"  - rule: \"B\"\n    id: keys-r1\n    evidence: \"s2\"\n"
        );
        let encoded =
            show("ekeys", "keys", doc, &g, b"run", b"Install%20dependencies").expect("entry");
        assert_eq!(
            encoded,
            b"  - step: \"Install dependencies\"\n    evidence: \"x\"\n"
        );
        assert_eq!(
            show("ekeys", "keys", doc, &g, b"contract", b"#1").expect("entry"),
            b"  - rule: \"A\"\n    evidence: \"s\"\n"
        );
    }

    #[test]
    fn show_refuses_an_absent_entry_and_names_the_block() {
        let err = show("ekeys", "keys", DOC, &grammar(), b"contract", b"Z").expect_err("miss");
        assert_eq!(err.rc, 1);
        assert_eq!(
            err.message,
            "@contract has no entry 'Z' (ERR_ENTITY_NOT_FOUND)"
        );
        let err = show("ekeys", "keys", DOC, &grammar(), b"nosuch", b"x").expect_err("block");
        assert_eq!(err.message, "unknown block 'nosuch' (ERR_SCHEMA_VIOLATION)");
        let err = show("ekeys", "keys", DOC, &grammar(), b"contract", b"#3").expect_err("ordinal");
        assert_eq!(
            err.message,
            "@contract has no entry #3 (2 entries) (ERR_ENTITY_NOT_FOUND)"
        );
    }
}
