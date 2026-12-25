//! The corpus grammar and integrity audit: the line state machine the shell's
//! `docs-audit.awk` ran, ported to the same words, the same order, and the same exit codes.
//!
//! The audit reads one doc at a time as awk reads it: the first line must open the doc, blocks
//! are column-0 headers, blank lines and comments are skipped, a block scalar's body is its
//! opening indent plus two, and the pitfall schema's required fields and enums come from the
//! grammar asset. It is a reader: nothing here writes.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::grammar::Grammar;
use crate::model::{self, Doc};

/// The doc kinds every corpus doc opens with.
pub const VALID_KINDS: &[&str] = &[
    "capability",
    "structural",
    "cross-cutting",
    "catalog",
    "conventions",
    "architecture",
    "operational",
    "overview",
];

/// The block headers the grammar carries, `doc` included; the write side's schema carries
/// every block but the doc header itself.
pub const VALID_BLOCKS: &[&str] = &[
    "doc",
    "rule",
    "responsibilities",
    "contract",
    "dependencies",
    "edges",
    "pitfalls",
    "patterns",
    "see_also",
    "members",
    "member_source",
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

/// One audit run: the stderr the engine printed and its exit code (0 clean, 1 defects,
/// 2 a file it could not read).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The error lines, then the FAILED summary when any defect was found.
    pub stderr: Vec<u8>,
    /// The engine's exit code.
    pub rc: i32,
}

impl Report {
    /// Whether the corpus read clean.
    #[must_use]
    pub fn clean(&self) -> bool {
        self.rc == 0
    }
}

/// Audit every named file in order, as the shell engine did when handed the paths.
#[must_use]
pub fn audit_files(paths: &[&Path], grammar: &Grammar) -> Report {
    let mut run = Run::new(grammar);
    for path in paths {
        let Ok(bytes) = fs::read(path) else {
            return Report {
                stderr: format!("docs-audit: cannot read {}\n", path.display()).into_bytes(),
                rc: 2,
            };
        };
        let doc = Doc::open(&bytes);
        if doc.lines.is_empty() {
            continue;
        }
        let label = path.display().to_string();
        run.file(&label, &doc);
    }
    finish(run)
}

/// Audit every file under the label the caller prints, in the given order: the write pipeline
/// stages a repo in its scratch and names each doc by its logical address.
#[must_use]
pub fn audit_named(files: &[(PathBuf, String)], grammar: &Grammar) -> Report {
    let mut run = Run::new(grammar);
    for (path, label) in files {
        let Ok(bytes) = fs::read(path) else {
            return Report {
                stderr: format!("docs-audit: cannot read {label}\n").into_bytes(),
                rc: 2,
            };
        };
        let doc = Doc::open(&bytes);
        if doc.lines.is_empty() {
            continue;
        }
        run.file(label, &doc);
    }
    finish(run)
}

/// Audit one doc's bytes under a label, without touching the filesystem.
#[must_use]
pub fn audit_bytes(label: &str, bytes: &[u8], grammar: &Grammar) -> Report {
    let mut run = Run::new(grammar);
    let doc = Doc::open(bytes);
    if !doc.lines.is_empty() {
        run.file(label, &doc);
    }
    finish(run)
}

fn finish(mut run: Run<'_>) -> Report {
    if run.errors > 0 {
        run.out.extend_from_slice(
            format!("docs-audit: FAILED with {} error(s)\n", run.errors).as_bytes(),
        );
    }
    Report {
        stderr: run.out,
        rc: if run.errors > 0 { 1 } else { 0 },
    }
}

struct Run<'a> {
    grammar: &'a Grammar,
    out: Vec<u8>,
    errors: usize,
    seen_rules: HashMap<Vec<u8>, Vec<u8>>,
    seen_ids: HashMap<Vec<u8>, Vec<u8>>,
    prev_file: String,
    in_block_scalar: bool,
    block_indent: usize,
    current_block: Vec<u8>,
    has_repo: bool,
    curr_repo: Vec<u8>,
    has_desc: bool,
    current_rule: Vec<u8>,
    rule_line: usize,
    rule_has_directive: bool,
    rule_has_statement: bool,
    rule_has_evidence: bool,
    pf_id: Vec<u8>,
    pf_line: usize,
    pf_seen: HashSet<Vec<u8>>,
    pf_value: HashMap<Vec<u8>, Vec<u8>>,
    pf_fline: HashMap<Vec<u8>, usize>,
}

impl<'a> Run<'a> {
    fn new(grammar: &'a Grammar) -> Self {
        Self {
            grammar,
            out: Vec::new(),
            errors: 0,
            seen_rules: HashMap::new(),
            seen_ids: HashMap::new(),
            prev_file: String::new(),
            in_block_scalar: false,
            block_indent: 0,
            current_block: Vec::new(),
            has_repo: false,
            curr_repo: Vec::new(),
            has_desc: false,
            current_rule: Vec::new(),
            rule_line: 0,
            rule_has_directive: false,
            rule_has_statement: false,
            rule_has_evidence: false,
            pf_id: Vec::new(),
            pf_line: 0,
            pf_seen: HashSet::new(),
            pf_value: HashMap::new(),
            pf_fline: HashMap::new(),
        }
    }

    fn err(&mut self, file: &str, line: usize, msg: &[u8]) {
        self.out
            .extend_from_slice(format!("{file}:{line}: error: ").as_bytes());
        self.out.extend_from_slice(msg);
        self.out.push(b'\n');
        self.errors += 1;
    }

    fn file(&mut self, file: &str, doc: &Doc) {
        self.prev_file = file.to_string();
        self.in_block_scalar = false;
        self.block_indent = 0;
        self.current_block.clear();
        self.has_repo = false;
        self.curr_repo.clear();
        self.has_desc = false;
        self.current_rule.clear();
        self.rule_has_directive = false;
        self.rule_has_statement = false;
        self.rule_has_evidence = false;

        for (i, line) in doc.lines.iter().enumerate() {
            let at = i + 1;
            if i == 0 {
                self.first_line(file, line);
                continue;
            }
            self.line(file, at, line);
        }
        self.end_file();
    }

    fn first_line(&mut self, file: &str, line: &[u8]) {
        let words = model::fields(line);
        if words.first() != Some(&b"@doc".as_slice()) {
            self.err(file, 1, b"first line must be @doc <kind> <slug>");
            return;
        }
        let kind = words.get(1).copied().unwrap_or_default();
        let slug = words.get(2).copied().unwrap_or_default();
        if !VALID_KINDS.iter().any(|k| k.as_bytes() == kind) {
            let mut msg = b"invalid doc kind '".to_vec();
            msg.extend_from_slice(kind);
            msg.push(b'\'');
            self.err(file, 1, &msg);
        }
        if slug.is_empty() {
            self.err(file, 1, b"missing doc slug");
        }
        let file_slug = slug_of(file);
        if slug != file_slug.as_slice() {
            let mut msg = b"slug '".to_vec();
            msg.extend_from_slice(slug);
            msg.extend_from_slice(b"' does not match filename '");
            msg.extend_from_slice(&file_slug);
            msg.push(b'\'');
            self.err(file, 1, &msg);
        }
    }

    fn line(&mut self, file: &str, at: usize, line: &[u8]) {
        // a blank line resets the scalar
        if model::is_blank(line) {
            self.in_block_scalar = false;
            return;
        }
        // a comment line is skipped
        if is_comment(line) {
            return;
        }
        // a column-0 block header
        if starts_block_header(line) {
            self.in_block_scalar = false;
            self.check_rule();
            self.check_pitfall();
            self.current_rule.clear();
            self.current_block = model::fields(line)
                .first()
                .map_or_else(Vec::new, |w| w.to_vec());
            if !VALID_BLOCKS
                .iter()
                .any(|b| self.current_block == format!("@{b}").into_bytes())
            {
                let mut msg = b"unknown block header '".to_vec();
                msg.extend_from_slice(&self.current_block);
                msg.push(b'\'');
                self.err(file, at, &msg);
            }
            if self.current_block == b"@rule" {
                let words = model::fields(line);
                let id = words.get(1).copied().unwrap_or_default();
                self.rule_line = at;
                let mut scope = if self.curr_repo.is_empty() {
                    b"default".to_vec()
                } else {
                    self.curr_repo.clone()
                };
                scope.push(b':');
                scope.extend_from_slice(id);
                if id.is_empty() {
                    self.err(
                        file,
                        at,
                        b"@rule requires an identifier (e.g. category/rule-slug)",
                    );
                } else if let Some(first) = self.seen_rules.get(&scope) {
                    let mut msg = b"duplicate rule identifier '".to_vec();
                    msg.extend_from_slice(id);
                    msg.extend_from_slice(b"' in repo '");
                    msg.extend_from_slice(&self.curr_repo);
                    msg.extend_from_slice(b"' (first seen at ");
                    msg.extend_from_slice(first);
                    msg.push(b')');
                    self.err(file, at, &msg);
                } else {
                    self.seen_rules
                        .insert(scope, format!("{file}:{at}").into_bytes());
                }
                self.current_rule = id.to_vec();
                self.rule_has_directive = false;
                self.rule_has_statement = false;
                self.rule_has_evidence = false;
            }
            return;
        }
        // any other @ at column 0: a malformed header
        if line.first() == Some(&b'@') {
            let mut msg = b"malformed block header '".to_vec();
            msg.extend_from_slice(line);
            msg.push(b'\'');
            self.err(file, at, &msg);
            return;
        }
        // a block scalar's body sits at the opening field's indent plus two
        if self.in_block_scalar {
            if model::indent(line) >= self.block_indent {
                return;
            }
            self.in_block_scalar = false;
        }
        // every other line indents at least two spaces
        if model::indent(line) < 2 {
            let mut msg = b"line must indent at least 2 spaces: '".to_vec();
            msg.extend_from_slice(line);
            msg.push(b'\'');
            self.err(file, at, &msg);
            return;
        }
        // a pitfall entry starts with its id and closes the previous one
        if self.current_block == b"@pitfalls" && pitfall_entry(line) {
            self.check_pitfall();
            if !pitfall_id(line) {
                self.err(file, at, b"pitfall entry must start with 'id:'");
                return;
            }
            self.pf_id = model::fields(line)
                .last()
                .map_or_else(Vec::new, |w| w.to_vec());
            self.pf_line = at;
            self.pf_seen.insert(b"id".to_vec());
        }
        // track a block scalar's opening
        if ends_scalar(line) {
            self.in_block_scalar = true;
            self.block_indent = model::indent(line) + 2;
        }
        // the header fields the audit reads
        if at_two(line, b"repo:") {
            self.has_repo = true;
            self.curr_repo = model::fields(line)
                .get(1)
                .map_or_else(Vec::new, |w| w.to_vec());
        }
        if at_two(line, b"description:") {
            self.has_desc = true;
        }
        if at_two(line, b"directive:") {
            let dir = model::fields(line).get(1).copied().unwrap_or_default();
            if !(dir == b"must" || dir == b"should" || dir == b"never") {
                let mut msg = b"directive must be 'must', 'should', or 'never', got '".to_vec();
                msg.extend_from_slice(dir);
                msg.push(b'\'');
                self.err(file, at, &msg);
            }
            self.rule_has_directive = true;
        }
        if at_two(line, b"statement:") {
            self.rule_has_statement = true;
        }
        if let Some(evidence_at) = find(line, b"evidence:") {
            if self.current_block == b"@rule" {
                self.rule_has_evidence = true;
            }
            let value = &line[evidence_at..];
            if line_number_evidence(value) {
                let mut msg =
                    b"evidence must be greppable code symbols, never line numbers: '".to_vec();
                msg.extend_from_slice(line);
                msg.push(b'\'');
                self.err(file, at, &msg);
            }
        }
        // the pitfall fields: presence, and the class and severity values
        if self.current_block == b"@pitfalls" && !self.pf_id.is_empty() {
            if let Some(name) = pitfall_field(line) {
                self.pf_seen.insert(name.clone());
                if name == b"class" || name == b"severity" {
                    let value = pitfall_value(line, &name);
                    self.pf_value.insert(name.clone(), value);
                    self.pf_fline.insert(name, at);
                }
                return;
            }
        }
        // one id namespace per repo: an entry head or a standalone id line
        if pitfall_id(line) || standalone_id(line) {
            let pid = model::fields(line)
                .last()
                .map_or_else(Vec::new, |w| w.to_vec());
            let mut scope = if self.curr_repo.is_empty() {
                b"default".to_vec()
            } else {
                self.curr_repo.clone()
            };
            scope.push(b':');
            scope.extend_from_slice(&pid);
            if let Some(first) = self.seen_ids.get(&scope) {
                let mut msg = b"duplicate id '".to_vec();
                msg.extend_from_slice(&pid);
                msg.extend_from_slice(b"' in repo '");
                msg.extend_from_slice(&self.curr_repo);
                msg.extend_from_slice(b"' (first seen at ");
                msg.extend_from_slice(first);
                msg.push(b')');
                self.err(file, at, &msg);
            } else {
                self.seen_ids
                    .insert(scope, format!("{file}:{at}").into_bytes());
            }
        }
    }

    fn check_rule(&mut self) {
        if self.current_rule.is_empty() {
            return;
        }
        let id = self.current_rule.clone();
        let file = self.prev_file.clone();
        if !self.rule_has_directive {
            self.err(&file, self.rule_line, &missing_rule(&id, b"directive:"));
        }
        if !self.rule_has_statement {
            self.err(&file, self.rule_line, &missing_rule(&id, b"statement:"));
        }
        if !self.rule_has_evidence {
            self.err(&file, self.rule_line, &missing_rule(&id, b"evidence:"));
        }
    }

    fn check_pitfall(&mut self) {
        if self.pf_id.is_empty() {
            return;
        }
        let id = self.pf_id.clone();
        let line = self.pf_line;
        let file = self.prev_file.clone();
        // The frozen shell engine iterated awk's associative arrays here, so the order of
        // these lines varied by awk; this engine keeps the grammar's field order, a named
        // departure from the shell's bytes with the verdict and the corpus bytes unchanged.
        for field in self.grammar.pitfall_required() {
            if !self.pf_seen.contains(&field) {
                let mut msg = b"pitfall '".to_vec();
                msg.extend_from_slice(&id);
                msg.extend_from_slice(b"' missing '");
                msg.extend_from_slice(&field);
                msg.extend_from_slice(b":'");
                self.err(&file, line, &msg);
            }
        }
        for (field, values) in self.grammar.pitfall_enums() {
            let Some(value) = self.pf_value.get(&field) else {
                continue;
            };
            if !values.iter().any(|v| v == value) {
                let at = self.pf_fline.get(&field).copied().unwrap_or(line);
                let mut msg = b"pitfall '".to_vec();
                msg.extend_from_slice(&id);
                msg.push(b'\'');
                msg.push(b' ');
                msg.extend_from_slice(&field);
                msg.extend_from_slice(b" must be one of: ");
                for (i, v) in values.iter().enumerate() {
                    if i > 0 {
                        msg.push(b' ');
                    }
                    msg.extend_from_slice(v);
                }
                msg.extend_from_slice(b" (got '");
                msg.extend_from_slice(value);
                msg.extend_from_slice(b"')");
                self.err(&file, at, &msg);
            }
        }
        self.pf_id.clear();
        self.pf_seen.clear();
        self.pf_value.clear();
        self.pf_fline.clear();
    }

    fn end_file(&mut self) {
        self.check_rule();
        self.check_pitfall();
        if !self.has_repo {
            self.err(
                &self.prev_file.clone(),
                1,
                b"missing required 'repo:' field in @doc",
            );
        }
        if !self.has_desc {
            self.err(
                &self.prev_file.clone(),
                1,
                b"missing required 'description:' field in @doc",
            );
        }
    }
}

fn missing_rule(id: &[u8], field: &[u8]) -> Vec<u8> {
    let mut msg = b"rule '".to_vec();
    msg.extend_from_slice(id);
    msg.extend_from_slice(b"' missing '");
    msg.extend_from_slice(field);
    msg.push(b'\'');
    msg
}

fn slug_of(file: &str) -> Vec<u8> {
    let base = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let base = base.strip_suffix(".md").unwrap_or(base);
    base.as_bytes().to_vec()
}

fn is_comment(line: &[u8]) -> bool {
    let spaces = model::indent(line);
    line.get(spaces) == Some(&b'#')
}

fn starts_block_header(line: &[u8]) -> bool {
    line.first() == Some(&b'@')
        && line
            .get(1)
            .is_some_and(|b| b.is_ascii_lowercase() || *b == b'_')
}

fn at_two(line: &[u8], marker: &[u8]) -> bool {
    line.starts_with(b"  ") && !line.starts_with(b"   ") && line[2..].starts_with(marker)
}

fn pitfall_entry(line: &[u8]) -> bool {
    let spaces = model::indent(line);
    (2..=4).contains(&spaces) && line[spaces..].starts_with(b"- ")
}

fn pitfall_id(line: &[u8]) -> bool {
    let spaces = model::indent(line);
    (2..=4).contains(&spaces) && line[spaces..].starts_with(b"- id:")
}

fn standalone_id(line: &[u8]) -> bool {
    line.starts_with(b"    id:") && !line.starts_with(b"     ")
}

fn pitfall_field(line: &[u8]) -> Option<Vec<u8>> {
    let spaces = model::indent(line);
    if !(2..=4).contains(&spaces) {
        return None;
    }
    let rest = &line[spaces..];
    for name in [
        &b"summary"[..],
        b"class",
        b"severity",
        b"trigger",
        b"consequence",
        b"evidence",
    ] {
        if rest.starts_with(name) {
            let mut at = name.len();
            while rest.get(at) == Some(&b' ') {
                at += 1;
            }
            if rest.get(at) == Some(&b':') {
                return Some(name.to_vec());
            }
        }
    }
    None
}

fn pitfall_value(line: &[u8], name: &[u8]) -> Vec<u8> {
    let rest = &line[model::indent(line)..];
    let mut at = name.len();
    while rest.get(at) == Some(&b' ') {
        at += 1;
    }
    if rest.get(at) == Some(&b':') {
        at += 1;
    }
    while rest.get(at) == Some(&b' ') {
        at += 1;
    }
    let mut end = rest.len();
    while end > at && rest[end - 1] == b' ' {
        end -= 1;
    }
    rest[at..end].to_vec()
}

fn ends_scalar(line: &[u8]) -> bool {
    let mut end = line.len();
    while end > 0 && line[end - 1] == b' ' {
        end -= 1;
    }
    end >= 2 && &line[end - 2..end] == b"::"
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// The line-number shapes the shell engine refused: `:123`, `:123"`, `:123 `, `line 12`,
/// `lines 12`, and `:L12` or `#L12` (the :L form with no terminator, as the shell's regex
/// read it); a line-number after `evidence:` is a defect outside its symbol form.
fn line_number_evidence(line: &[u8]) -> bool {
    // :<digits> then a quote, a space, or the end
    let mut i = 0;
    while i < line.len() {
        if line[i] == b':' {
            let mut at = i + 1;
            let start = at;
            while line.get(at).is_some_and(u8::is_ascii_digit) {
                at += 1;
            }
            if at > start && (line.get(at).is_none() || matches!(line[at], b'"' | b' ')) {
                return true;
            }
        }
        i += 1;
    }
    // (: or #)L<digits>, with no terminator (the shell engine's own second shape)
    let mut i = 0;
    while i + 2 <= line.len() {
        if (line[i] == b':' || line[i] == b'#') && line[i + 1] == b'L' {
            let mut at = i + 2;
            let start = at;
            while line.get(at).is_some_and(u8::is_ascii_digit) {
                at += 1;
            }
            if at > start {
                return true;
            }
        }
        i += 1;
    }
    // line[s]?<spaces><digits>
    let mut i = 0;
    while i + 4 <= line.len() {
        if line[i..].starts_with(b"line") {
            let mut at = i + 4;
            if line.get(at) == Some(&b's') {
                at += 1;
            }
            let spaces = at;
            while line.get(at) == Some(&b' ') {
                at += 1;
            }
            if at > spaces && line.get(at).is_some_and(u8::is_ascii_digit) {
                return true;
            }
        }
        i += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const GRAMMAR: &str =
        include_str!("../../../../.contexture/extensions/modules/docs/scripts/doc.grammar");

    fn grammar() -> Grammar {
        Grammar::parse(GRAMMAR).expect("schema")
    }

    #[test]
    fn a_clean_doc_reads_silent_and_rc_zero() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-scratch");
        let dir = base.join(format!("audit-clean-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("clean.md");
        fs::write(
            &path,
            b"@doc capability clean\n  repo: demo\n  description: \"x\"\n\n@contract\n  - rule: \"A\"\n    evidence: \"sym\"\n",
        )
        .expect("write");
        let report = audit_files(&[&path], &grammar());
        assert_eq!(
            report,
            Report {
                stderr: Vec::new(),
                rc: 0
            }
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_messages_read_the_shell_engines_words() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-scratch");
        let dir = base.join(format!("audit-bad-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("badpf.md");
        fs::write(
            &path,
            b"@doc structural badpf\n  repo: ebad\n  description: \"A malformed pitfall\"\n\n@pitfalls\n  - id: badpf-p1\n    summary: \"A malformed pitfall\"\n    class: urgent\n    severity: low\n    consequence: \"c\"\n    evidence: \"badSym\"\n",
        )
        .expect("write");
        let report = audit_files(&[&path], &grammar());
        let text = String::from_utf8_lossy(&report.stderr);
        assert_eq!(report.rc, 1);
        assert!(
            text.contains("pitfall 'badpf-p1' missing 'trigger:'"),
            "{text}"
        );
        assert!(
            text.contains("pitfall 'badpf-p1' class must be one of: bug tech-debt gotcha drift-risk (got 'urgent')"),
            "{text}"
        );
        assert!(
            text.ends_with("docs-audit: FAILED with 2 error(s)\n"),
            "{text}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_line_number_shapes_read_as_the_shell_engine_read_them() {
        for line in [
            r#"    evidence: "a:12""#,
            r#"    evidence: "a:12 "#,
            r#"    evidence: "a:12"#,
            r#"    evidence: "a:L12x""#,
            r#"    evidence: "a:L12""#,
            r#"    evidence: "a#L9""#,
            r#"    evidence: "a#L9x""#,
            r#"    evidence: "line 3""#,
            r#"    evidence: "lines 10""#,
            r#"    evidence: "guideline 5""#,
        ] {
            assert!(line_number_evidence(line.as_bytes()), "{line}");
        }
        for line in [
            r#"    evidence: "a:12,""#,
            r#"    evidence: "a:12x""#,
            r#"    evidence: "a#12""#,
            "    evidence: \"line\t3\"",
            r#"    evidence: "a:L""#,
            r#"    evidence: "firstSym""#,
        ] {
            assert!(!line_number_evidence(line.as_bytes()), "{line}");
        }
    }

    #[test]
    fn a_pitfall_with_several_defects_reads_in_the_grammars_field_order() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-scratch");
        let dir = base.join(format!("audit-order-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("order.md");
        fs::write(
            &path,
            b"@doc structural order\n  repo: order\n  description: \"x\"\n\n@pitfalls\n  - id: order-p1\n    class: urgent\n    severity: loud\n",
        )
        .expect("write");
        let report = audit_files(&[&path], &grammar());
        let p = path.display();
        assert_eq!(
            String::from_utf8_lossy(&report.stderr),
            format!(
                "{p}:6: error: pitfall 'order-p1' missing 'summary:'\n\
                 {p}:6: error: pitfall 'order-p1' missing 'trigger:'\n\
                 {p}:6: error: pitfall 'order-p1' missing 'consequence:'\n\
                 {p}:6: error: pitfall 'order-p1' missing 'evidence:'\n\
                 {p}:7: error: pitfall 'order-p1' class must be one of: bug tech-debt gotcha drift-risk (got 'urgent')\n\
                 {p}:8: error: pitfall 'order-p1' severity must be one of: low medium high critical (got 'loud')\n\
                 docs-audit: FAILED with 6 error(s)\n"
            )
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
