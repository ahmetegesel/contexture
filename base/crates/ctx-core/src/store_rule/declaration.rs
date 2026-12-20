//! The module data declaration's pure grammar and validator: the lines of a data file read as
//! its fields, the document and unsearched rules, the defaults and the refusals as kinds with
//! their values. Nothing here reads a file, the environment, the clock, or a process; the
//! storage reader hands in the bytes and renders the refusal sentences.

use crate::store_text::{decl_check, StoreTextKind};
use crate::text::{is_space, q_join, trim};

use super::key::{doc_pattern_ok, ends_multi, key_pattern_ok, namespace_ok, SUFFIX_CAP};

/// One data file's effective declaration: the namespace it serves, the root and fallback it
/// writes and reads, the key and document patterns, and the fields the reader enforces.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Declaration {
    /// The namespace the declaration serves.
    pub namespace: Vec<u8>,
    /// The namespace's primary root under the workspace, where its writes land.
    pub root: Vec<u8>,
    /// The suffix a stored key's file carries after the key.
    pub suffix: Vec<u8>,
    /// The key pattern the data file's key line gives, enforced on every key.
    pub key: Vec<u8>,
    pub form: Vec<u8>,
    pub format: Vec<u8>,
    pub fields: Vec<u8>,
    pub title: Vec<u8>,
    pub snippet: Vec<u8>,
    pub fallback: Vec<u8>,
    /// the document rules, each `<pattern> TAB <section> TAB <entity> TAB <marker>`
    pub documents: Vec<Vec<u8>>,
    /// the unsearched patterns, in declaration order
    pub unsearched: Vec<Vec<u8>>,
    /// the field lines, each with its data file line number
    pub field_lines: Vec<(Vec<u8>, usize)>,
}

/// The refusal of a data file's declaration: each kind carries the values the storage reader's
/// sentence names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclarationRefusal {
    NotFieldLine { line: usize, fname: Vec<u8> },
    DuplicateField { field: Vec<u8> },
    UnknownNamespaceField,
    UnknownChangesField,
    UnknownModesField,
    UnknownField { field: Vec<u8> },
    DocumentRuleArity { line: usize },
    DocumentKeyPattern { line: usize, pattern: Vec<u8> },
    DocumentSection { line: usize, section: Vec<u8> },
    DocumentEntityType { line: usize, entity: Vec<u8> },
    DocumentHeadMarker { line: usize, marker: Vec<u8> },
    UnsearchedArity { line: usize },
    UnsearchedPattern { line: usize, pattern: Vec<u8> },
    EmptyFieldLine { line: usize },
    NoKeyPattern,
    MalformedNamespace { namespace: Vec<u8> },
    MalformedRoot { root: Vec<u8> },
    MalformedFallbackRoot { fallback: Vec<u8> },
    FallbackEqualsRoot { fallback: Vec<u8> },
    NestedRoots { fallback: Vec<u8>, root: Vec<u8> },
    MalformedSuffix { suffix: Vec<u8> },
    MalformedKeyPattern { key: Vec<u8> },
    SuffixTooLong { line: usize, suffix: Vec<u8> },
    EmptySuffixWithMulti { line: usize, key: Vec<u8> },
    MalformedSearchForm { form: Vec<u8> },
    DocumentsWithoutRules,
    DocumentsWithFormatOrFields,
    DocumentsRuleWithoutForm,
    FormatIsFlatField,
    MalformedFormat { format: Vec<u8> },
    FieldsIsFlatField,
    MalformedFields { fields: Vec<u8> },
    MalformedFieldName { name: Vec<u8> },
    MalformedDocumentTitle { title: Vec<u8> },
    MalformedTitle { title: Vec<u8> },
    MalformedSnippet { snippet: Vec<u8> },
}

/// A field line's refusal: its data file line and the shared field grammar's kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldLineRefusal {
    pub line: usize,
    pub kind: StoreTextKind,
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

/// C locale [[:cntrl:]]
fn is_cntrl(c: u8) -> bool {
    c < 0x20 || c == 0x7f
}

fn ltrim_space(s: &[u8]) -> &[u8] {
    let a = s.iter().position(|&c| !is_space(c)).unwrap_or(s.len());
    &s[a..]
}

/// awk's split(s, p, /[[:space:]]+/) over a trimmed value.
fn split_space(s: &[u8]) -> Vec<&[u8]> {
    if s.is_empty() {
        return Vec::new();
    }
    s.split(|&c| is_space(c))
        .filter(|t| !t.is_empty())
        .collect()
}

/// The lines of a file as awk reads its records: split at LF, a last line without its LF
/// still a line.
pub fn records(content: &[u8]) -> Vec<&[u8]> {
    if content.is_empty() {
        return Vec::new();
    }
    let body = content.strip_suffix(b"\n").unwrap_or(content);
    body.split(|&c| c == b'\n').collect()
}

fn root_ok(r: &[u8]) -> bool {
    if r.is_empty() || r == b"." {
        return false;
    }
    if r.first() == Some(&b'/') || r.last() == Some(&b'/') {
        return false;
    }
    if r.iter().any(|&c| is_cntrl(c) || c == b' ' || c == b'\\') {
        return false;
    }
    r.split(|&c| c == b'/')
        .all(|p| !p.is_empty() && p != b"." && p != b"..")
}

fn suffix_ok(s: &[u8]) -> bool {
    if s.is_empty() {
        return true;
    }
    if s == b"." || s == b".." {
        return false;
    }
    !s.iter().any(|&c| c == b'/' || c == b' ' || is_cntrl(c))
}

fn lower_word(s: &[u8]) -> bool {
    match s.first() {
        Some(c) if c.is_ascii_lowercase() => s
            .iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_'),
        _ => false,
    }
}

fn marker_ok(s: &[u8]) -> bool {
    if s == b"-" {
        return true;
    }
    s.len() >= 2
        && s[0] == b'@'
        && s[1].is_ascii_alphabetic()
        && s[2..]
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// Parses one data file of the namespace; `aliased` drops the declared roots (the install
/// record names the module under an alias).
///
/// # Errors
///
/// Returns the first refusal as a kind with its line and values.
pub fn parse_declaration(
    content: &[u8],
    fname: &[u8],
    namespace: &[u8],
    aliased: bool,
) -> Result<Declaration, DeclarationRefusal> {
    let mut d = Declaration::default();
    let (mut seen_root, mut seen_fb, mut seen_suffix, mut seen_key) = (false, false, false, false);
    let (mut seen_search, mut seen_format, mut seen_fields, mut seen_title, mut seen_snippet) =
        (false, false, false, false, false);
    let mut search: Vec<u8> = Vec::new();
    let (mut suffix_line, mut key_line) = (0usize, 0usize);
    let mut doc_count = 0usize;

    for (i, rec) in records(content).iter().enumerate() {
        let lineno = i + 1;
        let line = rec.strip_suffix(b"\r").unwrap_or(rec);
        if line.first() == Some(&b'#') {
            continue;
        }
        if line.iter().all(|&c| is_space(c)) {
            continue;
        }
        let Some(c) = line.iter().position(|&b| b == b':') else {
            return Err(DeclarationRefusal::NotFieldLine {
                line: lineno,
                fname: fname.to_vec(),
            });
        };
        let field = trim(&line[..c]);
        let value = trim(&line[c + 1..]);
        match field {
            b"namespace" => return Err(DeclarationRefusal::UnknownNamespaceField),
            b"root" => {
                if seen_root {
                    return Err(DeclarationRefusal::DuplicateField {
                        field: field.to_vec(),
                    });
                }
                seen_root = true;
                d.root = value.to_vec();
            }
            b"fallback_root" => {
                if seen_fb {
                    return Err(DeclarationRefusal::DuplicateField {
                        field: field.to_vec(),
                    });
                }
                seen_fb = true;
                d.fallback = value.to_vec();
            }
            b"suffix" => {
                if seen_suffix {
                    return Err(DeclarationRefusal::DuplicateField {
                        field: field.to_vec(),
                    });
                }
                seen_suffix = true;
                d.suffix = value.to_vec();
                suffix_line = lineno;
            }
            b"key" => {
                if seen_key {
                    return Err(DeclarationRefusal::DuplicateField {
                        field: field.to_vec(),
                    });
                }
                seen_key = true;
                d.key = value.to_vec();
                key_line = lineno;
            }
            b"changes" => return Err(DeclarationRefusal::UnknownChangesField),
            b"search" => {
                if seen_search {
                    return Err(DeclarationRefusal::DuplicateField {
                        field: field.to_vec(),
                    });
                }
                seen_search = true;
                search = value.to_vec();
            }
            b"format" => {
                if seen_format {
                    return Err(DeclarationRefusal::DuplicateField {
                        field: field.to_vec(),
                    });
                }
                seen_format = true;
                d.format = value.to_vec();
            }
            b"fields" => {
                if seen_fields {
                    return Err(DeclarationRefusal::DuplicateField {
                        field: field.to_vec(),
                    });
                }
                seen_fields = true;
                d.fields = value.to_vec();
            }
            b"title" => {
                if seen_title {
                    return Err(DeclarationRefusal::DuplicateField {
                        field: field.to_vec(),
                    });
                }
                seen_title = true;
                d.title = value.to_vec();
            }
            b"snippet" => {
                if seen_snippet {
                    return Err(DeclarationRefusal::DuplicateField {
                        field: field.to_vec(),
                    });
                }
                seen_snippet = true;
                d.snippet = value.to_vec();
            }
            b"modes" => return Err(DeclarationRefusal::UnknownModesField),
            b"document" => {
                doc_count += 1;
                let p = split_space(value);
                if p.len() != 4 {
                    return Err(DeclarationRefusal::DocumentRuleArity { line: lineno });
                }
                if !doc_pattern_ok(p[0]) {
                    return Err(DeclarationRefusal::DocumentKeyPattern {
                        line: lineno,
                        pattern: p[0].to_vec(),
                    });
                }
                if !lower_word(p[1]) {
                    return Err(DeclarationRefusal::DocumentSection {
                        line: lineno,
                        section: p[1].to_vec(),
                    });
                }
                if !lower_word(p[2]) {
                    return Err(DeclarationRefusal::DocumentEntityType {
                        line: lineno,
                        entity: p[2].to_vec(),
                    });
                }
                if !marker_ok(p[3]) {
                    return Err(DeclarationRefusal::DocumentHeadMarker {
                        line: lineno,
                        marker: p[3].to_vec(),
                    });
                }
                d.documents
                    .push(q_join(&[p[0], b"\t", p[1], b"\t", p[2], b"\t", p[3]]));
            }
            b"unsearched" => {
                let p = split_space(value);
                if p.len() != 1 {
                    return Err(DeclarationRefusal::UnsearchedArity { line: lineno });
                }
                if !doc_pattern_ok(p[0]) {
                    return Err(DeclarationRefusal::UnsearchedPattern {
                        line: lineno,
                        pattern: p[0].to_vec(),
                    });
                }
                d.unsearched.push(p[0].to_vec());
            }
            b"field" => {
                let v = ltrim_space(&line[c + 1..]);
                if v.is_empty() {
                    return Err(DeclarationRefusal::EmptyFieldLine { line: lineno });
                }
                d.field_lines.push((v.to_vec(), lineno));
            }
            _ => {
                return Err(DeclarationRefusal::UnknownField {
                    field: field.to_vec(),
                })
            }
        }
    }

    d.namespace = namespace.to_vec();
    if !seen_key {
        return Err(DeclarationRefusal::NoKeyPattern);
    }
    if !seen_root {
        d.root = namespace.to_vec();
    }
    if !namespace_ok(namespace) {
        return Err(DeclarationRefusal::MalformedNamespace {
            namespace: namespace.to_vec(),
        });
    }
    if !root_ok(&d.root) {
        return Err(DeclarationRefusal::MalformedRoot {
            root: d.root.clone(),
        });
    }
    if seen_fb {
        if !root_ok(&d.fallback) {
            return Err(DeclarationRefusal::MalformedFallbackRoot {
                fallback: d.fallback.clone(),
            });
        }
        if d.fallback == d.root {
            return Err(DeclarationRefusal::FallbackEqualsRoot {
                fallback: d.fallback.clone(),
            });
        }
        if d.fallback.starts_with(&q_join(&[&d.root, b"/"]))
            || d.root.starts_with(&q_join(&[&d.fallback, b"/"]))
        {
            return Err(DeclarationRefusal::NestedRoots {
                fallback: d.fallback.clone(),
                root: d.root.clone(),
            });
        }
    }
    if aliased {
        d.root = namespace.to_vec();
        d.fallback.clear();
    }
    if !suffix_ok(&d.suffix) {
        return Err(DeclarationRefusal::MalformedSuffix {
            suffix: d.suffix.clone(),
        });
    }
    if !key_pattern_ok(&d.key) {
        return Err(DeclarationRefusal::MalformedKeyPattern { key: d.key.clone() });
    }
    if d.suffix.len() > SUFFIX_CAP {
        return Err(DeclarationRefusal::SuffixTooLong {
            line: suffix_line,
            suffix: d.suffix.clone(),
        });
    }
    if d.suffix.is_empty() && ends_multi(&d.key) {
        return Err(DeclarationRefusal::EmptySuffixWithMulti {
            line: key_line,
            key: d.key.clone(),
        });
    }

    let documents = doc_count > 0;
    let form: &[u8] = if seen_search {
        if search != b"flat" && search != b"documents" {
            return Err(DeclarationRefusal::MalformedSearchForm { form: search });
        }
        &search
    } else if documents || seen_format || seen_fields || seen_title || seen_snippet {
        if documents {
            b"documents"
        } else {
            b"flat"
        }
    } else {
        b""
    };
    let form = form.to_vec();
    if form == b"documents" && !documents {
        return Err(DeclarationRefusal::DocumentsWithoutRules);
    }
    if form == b"documents" && (seen_format || seen_fields) {
        return Err(DeclarationRefusal::DocumentsWithFormatOrFields);
    }
    if form != b"documents" && documents {
        return Err(DeclarationRefusal::DocumentsRuleWithoutForm);
    }

    if d.format.is_empty() {
        if form == b"flat" {
            d.format = b"text".to_vec();
        }
    } else if d.format == b"text" || d.format == b"json" {
        if form != b"flat" {
            return Err(DeclarationRefusal::FormatIsFlatField);
        }
    } else {
        return Err(DeclarationRefusal::MalformedFormat {
            format: d.format.clone(),
        });
    }

    if form != b"flat" && seen_fields {
        return Err(DeclarationRefusal::FieldsIsFlatField);
    }
    if seen_fields {
        d.fields.retain(|&c| !is_space(c));
        let f = &d.fields;
        if f.is_empty()
            || f.first() == Some(&b',')
            || f.last() == Some(&b',')
            || find(f, b",,").is_some()
        {
            return Err(DeclarationRefusal::MalformedFields { fields: f.clone() });
        }
        for p in f.split(|&c| c == b',') {
            if !name_token(p) {
                return Err(DeclarationRefusal::MalformedFieldName { name: p.to_vec() });
            }
        }
    }

    if seen_title {
        if form == b"documents" {
            if d.title != b"head" && d.title != b"key" {
                return Err(DeclarationRefusal::MalformedDocumentTitle {
                    title: d.title.clone(),
                });
            }
        } else if !name_token(&d.title) {
            return Err(DeclarationRefusal::MalformedTitle {
                title: d.title.clone(),
            });
        }
    } else {
        d.title = if form == b"documents" {
            b"head".to_vec()
        } else {
            b"key".to_vec()
        };
    }

    if seen_snippet && d.snippet != b"line" {
        return Err(DeclarationRefusal::MalformedSnippet {
            snippet: d.snippet.clone(),
        });
    }
    if !seen_snippet {
        d.snippet = b"line".to_vec();
    }
    d.form = form;
    Ok(d)
}

fn name_token(s: &[u8]) -> bool {
    !s.is_empty()
        && s.iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
}

/// Checks the declaration's field lines in order through the shared field grammar.
///
/// # Errors
///
/// Returns the first malformed field line as its data file line and grammar kind.
pub fn check_declaration_fields(d: &Declaration) -> Result<(), FieldLineRefusal> {
    if d.field_lines.is_empty() {
        return Ok(());
    }
    let lines: Vec<&[u8]> = d.field_lines.iter().map(|(l, _)| l.as_slice()).collect();
    match decl_check(&lines) {
        Ok(()) => Ok(()),
        Err(r) => {
            let idx = r.line.saturating_sub(1);
            let line = d.field_lines.get(idx).map_or(0, |(_, n)| *n);
            Err(FieldLineRefusal { line, kind: r.kind })
        }
    }
}
