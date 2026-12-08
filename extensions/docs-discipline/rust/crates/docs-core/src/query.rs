//! The retrieval projection engine: the corpus down to one answer, the index, one doc's
//! projection or section, the owner of a code path, the rules, the pitfalls, or the edges. It
//! reads the docs as the shell engine read them, so `query` prints the same bytes from the
//! native program as its awk engine did.

use crate::corpus::Item;
use crate::glob;
use crate::model::{fields, Doc};

/// The query a verb was handed.
#[derive(Debug, Clone, Default)]
pub struct Spec {
    /// The mode: empty for one doc's projection, or index, file, rules, pitfalls, edge.
    pub mode: Vec<u8>,
    /// The repo the corpus was limited to, or empty.
    pub repo: Vec<u8>,
    /// The slug a projection names, or empty.
    pub slug: Vec<u8>,
    /// The section a projection slices, or empty.
    pub section: Vec<u8>,
    /// The code path the owner lookup names, or empty.
    pub file: Vec<u8>,
    /// The rules category, or empty.
    pub category: Vec<u8>,
    /// The pitfalls severity, or empty.
    pub severity: Vec<u8>,
    /// The edges channel, or empty.
    pub channel: Vec<u8>,
}

/// The doc metadata the engine reads from the header's first lines.
#[derive(Debug, Clone, Default)]
struct Meta {
    kind: Vec<u8>,
    slug: Vec<u8>,
    repo: Vec<u8>,
    role: Vec<u8>,
    desc: Vec<u8>,
    sources: Vec<u8>,
    keywords: Vec<u8>,
}

/// One pending pitfall, printed when its entry or block closes.
#[derive(Debug, Clone, Default)]
struct Pitfall {
    id: Vec<u8>,
    class: Vec<u8>,
    severity: Vec<u8>,
    summary: Vec<u8>,
    trigger: Vec<u8>,
    consequence: Vec<u8>,
    evidence: Vec<u8>,
}

/// One pending rule.
#[derive(Debug, Clone, Default)]
struct Rule {
    id: Vec<u8>,
    directive: Vec<u8>,
    statement: Vec<u8>,
    prevalence: Vec<u8>,
    layer: Vec<u8>,
    evidence: Vec<u8>,
    anti: Vec<u8>,
    good: Vec<u8>,
}

/// The winning owner of a code path.
#[derive(Debug, Clone, Default)]
struct Owner {
    slug: Vec<u8>,
    kind: Vec<u8>,
    role: Vec<u8>,
    repo: Vec<u8>,
    desc: Vec<u8>,
    doc: Vec<u8>,
    source: Vec<u8>,
}

/// Run the query over the corpus, in the store's doc order.
#[must_use]
pub fn run(docs: &[Item], spec: &Spec) -> Vec<u8> {
    let mut out = Vec::new();
    let mut meta = Meta::default();
    let mut pending_pitfall: Option<Pitfall> = None;
    let mut pitfall_block: Vec<u8> = Vec::new();
    let mut in_rule = false;
    let mut rule = Rule::default();
    let mut in_section = false;
    let mut in_edges = false;
    let mut owner: Option<Owner> = None;
    let mut index_count: usize = 0;
    for item in docs {
        let lines = Doc::open(&item.bytes).lines;
        let mut index_seen = false;
        let mut file_seen = false;
        let mut edge_seen = false;
        for (i, line) in lines.iter().enumerate() {
            if i == 0 {
                if let Some(pitfall) = pending_pitfall.take() {
                    print_pitfall(&mut out, &pitfall, &meta.slug, &spec.severity);
                }
                meta = Meta::default();
                let words = fields(line);
                if words.first() == Some(&b"@doc".as_slice()) {
                    meta.kind = words.get(1).map_or_else(Vec::new, |w| w.to_vec());
                    meta.slug = words.get(2).map_or_else(Vec::new, |w| w.to_vec());
                }
            }
            if i < 15 {
                if let Some(v) = strip_prefix(line, b"  repo:") {
                    meta.repo = v.to_vec();
                } else if let Some(v) = strip_prefix(line, b"  role:") {
                    meta.role = v.to_vec();
                } else if line.starts_with(b"  description:") {
                    meta.desc = line.to_vec();
                    strip_after(&mut meta.desc, b"  description:", true);
                    strip_tail_quote(&mut meta.desc);
                }
            }
            if i < 20 {
                // the shell strips the prefix only when a '[' follows it; without the bracket
                // the whole line is the value, its prefix included
                if let Some(v) = strip_prefix(line, b"  sources:") {
                    if v.starts_with(b"[") {
                        meta.sources = v.to_vec();
                        strip_brackets(&mut meta.sources);
                    } else {
                        meta.sources = line.to_vec();
                    }
                } else if let Some(v) = strip_prefix(line, b"  keywords:") {
                    if v.starts_with(b"[") {
                        meta.keywords = v.to_vec();
                        strip_brackets(&mut meta.keywords);
                    } else {
                        meta.keywords = line.to_vec();
                    }
                }
            }
            match spec.mode.as_slice() {
                b"index" => {
                    if !meta.desc.is_empty() && !index_seen {
                        index_seen = true;
                        index_count += 1;
                        out.extend_from_slice(&index_row(&meta));
                    }
                }
                b"file" => {
                    if !meta.sources.is_empty() && !file_seen {
                        file_seen = true;
                        claim(&mut owner, &meta, item, &spec.file);
                    }
                }
                b"edge" => edge(
                    &mut out,
                    line,
                    &mut edge_seen,
                    &mut in_edges,
                    &meta,
                    &spec.channel,
                ),
                b"rules" => {
                    if spec.repo.is_empty() || meta.repo == spec.repo || meta.repo.is_empty() {
                        rules_line(&mut out, &mut in_rule, &mut rule, line, &spec.category);
                    }
                }
                b"pitfalls" => {
                    if spec.repo.is_empty() || meta.repo == spec.repo || meta.repo.is_empty() {
                        pitfalls_line(
                            &mut out,
                            &mut pending_pitfall,
                            &mut pitfall_block,
                            line,
                            &meta.slug,
                            &spec.severity,
                        );
                    }
                }
                _ => {
                    if !spec.slug.is_empty() && meta.slug == spec.slug {
                        projection(&mut out, &meta, line, i, &spec.section, &mut in_section);
                    }
                }
            }
        }
    }
    if let Some(pitfall) = pending_pitfall.take() {
        print_pitfall(&mut out, &pitfall, &meta.slug, &spec.severity);
    }
    if in_rule {
        print_rule(&mut out, &rule);
    }
    if let Some(owner) = owner.take() {
        out.extend_from_slice(b"OWNER: ");
        out.extend_from_slice(&owner.slug);
        out.extend_from_slice(b" (");
        out.extend_from_slice(&owner.kind);
        if !owner.role.is_empty() {
            out.extend_from_slice(b", ");
            out.extend_from_slice(&owner.role);
        }
        out.extend_from_slice(b") [");
        out.extend_from_slice(&owner.repo);
        out.extend_from_slice(b"]\nSUMMARY: ");
        out.extend_from_slice(&owner.desc);
        out.extend_from_slice(b"\nDOC: ");
        out.extend_from_slice(&owner.doc);
        out.push(b'\n');
    }
    if spec.mode == b"index" {
        out.extend_from_slice(b"index complete: ");
        out.extend_from_slice(index_count.to_string().as_bytes());
        out.extend_from_slice(b" entries\n");
    }
    out
}

/// A metadata value after its two-space prefix, the prefix's trailing spaces dropped.
fn strip_prefix<'a>(line: &'a [u8], prefix: &[u8]) -> Option<&'a [u8]> {
    let rest = line.strip_prefix(prefix)?;
    let mut at = 0;
    while rest.get(at) == Some(&b' ') {
        at += 1;
    }
    Some(&rest[at..])
}

/// Remove a description's opening quote when the line carries the anchored prefix.
fn strip_after(text: &mut Vec<u8>, prefix: &[u8], quote: bool) {
    if !text.starts_with(prefix) {
        return;
    }
    let mut at = prefix.len();
    while text.get(at) == Some(&b' ') {
        at += 1;
    }
    if quote && text.get(at) != Some(&b'"') {
        return;
    }
    if quote {
        at += 1;
    }
    text.drain(..at);
}

/// Remove a closing quote and the spaces after it, never a space before it: the shell's
/// `sub(/"[ ]*$/, "", value)` leaves an unquoted value, trailing spaces and all, alone.
fn strip_tail_quote(text: &mut Vec<u8>) {
    let mut end = text.len();
    while end > 0 && text[end - 1] == b' ' {
        end -= 1;
    }
    if end > 0 && text[end - 1] == b'"' {
        text.truncate(end - 1);
    }
}

/// Remove a list value's outer brackets.
fn strip_brackets(text: &mut Vec<u8>) {
    if text.first() == Some(&b'[') {
        text.remove(0);
    }
    let mut end = text.len();
    while end > 0 && text[end - 1] == b' ' {
        end -= 1;
    }
    if end > 0 && text[end - 1] == b']' {
        end -= 1;
    }
    text.truncate(end);
}

/// One index row, the shell's five padded columns.
fn index_row(meta: &Meta) -> Vec<u8> {
    let mut out = Vec::new();
    pad(&mut out, &meta.repo, 25);
    out.push(b' ');
    pad(&mut out, &meta.slug, 28);
    out.push(b' ');
    pad(&mut out, &meta.kind, 14);
    out.push(b' ');
    pad(&mut out, &meta.role, 16);
    out.push(b' ');
    let desc = &meta.desc[..meta.desc.len().min(60)];
    out.extend_from_slice(desc);
    out.push(b'\n');
    out
}

fn pad(out: &mut Vec<u8>, text: &[u8], width: usize) {
    out.extend_from_slice(text);
    for _ in text.len()..width {
        out.push(b' ');
    }
}

/// Record a doc as the owner of the path when its best source claims it most specifically.
fn claim(owner: &mut Option<Owner>, meta: &Meta, item: &Item, file: &[u8]) {
    let mut stripped: Vec<u8> = Vec::new();
    if meta.repo != b"workspace" {
        let mut project = b"projects/".to_vec();
        project.extend_from_slice(&meta.repo);
        project.push(b'/');
        let mut plain = meta.repo.clone();
        plain.push(b'/');
        if file.starts_with(&project) {
            stripped = project;
        } else if file.starts_with(&plain) {
            stripped = plain;
        }
    }
    let norm = &file[stripped.len()..];
    let mut best: Option<Vec<u8>> = None;
    for source in glob::split_sources(&meta.sources) {
        if glob::source_matches(norm, &source)
            && best
                .as_ref()
                .is_none_or(|current| glob::source_beats(&source, current))
        {
            best = Some(source);
        }
    }
    let Some(best) = best else { return };
    let mut candidate = stripped;
    candidate.extend_from_slice(&best);
    if owner
        .as_ref()
        .is_none_or(|current| glob::source_beats(&candidate, &current.source))
    {
        *owner = Some(Owner {
            slug: meta.slug.clone(),
            kind: meta.kind.clone(),
            role: meta.role.clone(),
            repo: meta.repo.clone(),
            desc: meta.desc.clone(),
            doc: crate::corpus::address(&item.key).into_bytes(),
            source: candidate,
        });
    }
}

/// One edge line: the doc's group header once, then the line, when the channel matches.
fn edge(
    out: &mut Vec<u8>,
    line: &[u8],
    seen: &mut bool,
    in_edges: &mut bool,
    meta: &Meta,
    channel: &[u8],
) {
    if line.starts_with(b"@edges") {
        *in_edges = true;
        return;
    }
    if is_block_marker(line) {
        *in_edges = false;
    }
    if !*in_edges || (!channel.is_empty() && !contains_lower(line, channel)) {
        return;
    }
    if !*seen {
        *seen = true;
        out.push(b'[');
        out.extend_from_slice(&meta.repo);
        out.extend_from_slice(b" > ");
        out.extend_from_slice(&meta.slug);
        out.extend_from_slice(b"]\n");
    }
    out.extend_from_slice(b"  ");
    out.extend_from_slice(line);
    out.push(b'\n');
}

/// One line of the rules mode.
fn rules_line(
    out: &mut Vec<u8>,
    in_rule: &mut bool,
    rule: &mut Rule,
    line: &[u8],
    category: &[u8],
) {
    if line.starts_with(b"@rule ") {
        if *in_rule {
            print_rule(out, rule);
        }
        *in_rule = true;
        *rule = Rule::default();
        let words = fields(line);
        rule.id = words.get(1).map_or_else(Vec::new, |w| w.to_vec());
        if !category.is_empty() && !rule.id.starts_with(category) {
            *in_rule = false;
        }
        return;
    }
    if is_block_marker(line) && !line.starts_with(b"@rule") {
        if *in_rule {
            print_rule(out, rule);
        }
        *in_rule = false;
        return;
    }
    if *in_rule {
        rule_field(rule, line);
    }
}

fn rule_field(rule: &mut Rule, line: &[u8]) {
    let words = fields(line);
    if line.starts_with(b"  directive:") {
        rule.directive = words
            .get(1)
            .map_or_else(Vec::new, |w| w.to_ascii_uppercase());
    } else if line.starts_with(b"  statement:") {
        rule.statement = line.to_vec();
        strip_after(&mut rule.statement, b"  statement:", true);
        strip_tail_quote(&mut rule.statement);
    } else if line.starts_with(b"  prevalence:") {
        rule.prevalence = words.get(1).map_or_else(Vec::new, |w| w.to_vec());
    } else if line.starts_with(b"  layer:") {
        rule.layer = words.get(1).map_or_else(Vec::new, |w| w.to_vec());
    } else if line.starts_with(b"  evidence:") {
        rule.evidence = line.to_vec();
        strip_after(&mut rule.evidence, b"  evidence:", true);
        strip_tail_quote(&mut rule.evidence);
    } else if line.starts_with(b"  anti:") {
        rule.anti = line.to_vec();
        strip_after(&mut rule.anti, b"  anti:", true);
        strip_tail_quote(&mut rule.anti);
    } else if line.starts_with(b"  good:") {
        rule.good = line.to_vec();
        strip_after(&mut rule.good, b"  good:", true);
        strip_tail_quote(&mut rule.good);
    }
}

fn print_rule(out: &mut Vec<u8>, rule: &Rule) {
    out.extend_from_slice(if rule.directive.is_empty() {
        &b"RULE"[..]
    } else {
        &rule.directive
    });
    out.push(b' ');
    out.extend_from_slice(&rule.id);
    if !rule.prevalence.is_empty() || !rule.layer.is_empty() {
        out.extend_from_slice(b" (");
        out.extend_from_slice(&rule.prevalence);
        if !rule.layer.is_empty() {
            out.extend_from_slice(b", ");
            out.extend_from_slice(&rule.layer);
        }
        out.push(b')');
    }
    out.push(b'\n');
    if !rule.statement.is_empty() {
        out.extend_from_slice(b"  ");
        out.extend_from_slice(&rule.statement);
        out.push(b'\n');
    }
    if !rule.evidence.is_empty() {
        out.extend_from_slice(b"  evidence: ");
        out.extend_from_slice(&rule.evidence);
        out.push(b'\n');
    }
    if !rule.anti.is_empty() {
        out.extend_from_slice(b"  anti: ");
        out.extend_from_slice(&rule.anti);
        out.push(b'\n');
    }
    if !rule.good.is_empty() {
        out.extend_from_slice(b"  good: ");
        out.extend_from_slice(&rule.good);
        out.push(b'\n');
    }
    out.push(b'\n');
}

/// One line of the pitfalls mode: entries count only inside `@pitfalls`, their fields read by
/// the shell's loose patterns.
fn pitfalls_line(
    out: &mut Vec<u8>,
    pending: &mut Option<Pitfall>,
    block: &mut Vec<u8>,
    line: &[u8],
    slug: &[u8],
    severity: &[u8],
) {
    if is_block_marker(line) {
        *block = fields(line).first().map_or_else(Vec::new, |w| w.to_vec());
    }
    let spaces = line.iter().take_while(|&&b| b == b' ').count();
    if *block == b"@pitfalls" && (2..=4).contains(&spaces) && line[spaces..].starts_with(b"- id:") {
        if let Some(pitfall) = pending.take() {
            print_pitfall(out, &pitfall, slug, severity);
        }
        *pending = Some(Pitfall {
            id: last_field(line),
            ..Pitfall::default()
        });
        return;
    }
    if is_block_marker(line) {
        if let Some(pitfall) = pending.take() {
            print_pitfall(out, &pitfall, slug, severity);
        }
        return;
    }
    let Some(pitfall) = pending.as_mut() else {
        return;
    };
    if contains(line, b"class:") {
        pitfall.class = last_field(line);
    } else if contains(line, b"severity:") {
        pitfall.severity = last_field(line);
    } else if contains(line, b"summary:") {
        pitfall.summary = line.to_vec();
        strip_any_after(&mut pitfall.summary, b"summary:", true);
        strip_tail_quote(&mut pitfall.summary);
    } else if contains(line, b"trigger:") {
        pitfall.trigger = line.to_vec();
        strip_any_after(&mut pitfall.trigger, b"trigger:", true);
        strip_tail_quote(&mut pitfall.trigger);
    } else if contains(line, b"consequence:") {
        pitfall.consequence = line.to_vec();
        strip_any_after(&mut pitfall.consequence, b"consequence:", true);
        strip_tail_quote(&mut pitfall.consequence);
    } else if contains(line, b"evidence:") {
        pitfall.evidence = line.to_vec();
        strip_any_after(&mut pitfall.evidence, b"evidence:", true);
        strip_tail_quote(&mut pitfall.evidence);
    }
}

/// Remove an unanchored field's prefix when the line begins with spaces, the name, a colon,
/// spaces and (for a quoted value) the opening quote.
fn strip_any_after(text: &mut Vec<u8>, name: &[u8], quote: bool) {
    let mut at = 0;
    while text.get(at) == Some(&b' ') {
        at += 1;
    }
    if !text[at..].starts_with(name) {
        return;
    }
    at += name.len();
    while text.get(at) == Some(&b' ') {
        at += 1;
    }
    if quote && text.get(at) != Some(&b'"') {
        return;
    }
    if quote {
        at += 1;
    }
    text.drain(..at);
}

fn print_pitfall(out: &mut Vec<u8>, pitfall: &Pitfall, slug: &[u8], severity: &[u8]) {
    if !severity.is_empty() && !eq_ignore_case(&pitfall.severity, severity) {
        return;
    }
    out.extend_from_slice(b"! [");
    out.extend_from_slice(&pitfall.severity.to_ascii_uppercase());
    if !pitfall.class.is_empty() {
        out.push(b'/');
        out.extend_from_slice(&pitfall.class);
    }
    out.extend_from_slice(b"] ");
    out.extend_from_slice(&pitfall.id);
    out.extend_from_slice(b": ");
    out.extend_from_slice(&pitfall.summary);
    out.extend_from_slice(b" (");
    out.extend_from_slice(slug);
    out.extend_from_slice(b".md)\n");
    if !pitfall.trigger.is_empty() {
        out.extend_from_slice(b"  Trigger: ");
        out.extend_from_slice(&pitfall.trigger);
        out.push(b'\n');
    }
    if !pitfall.consequence.is_empty() {
        out.extend_from_slice(b"  Consequence: ");
        out.extend_from_slice(&pitfall.consequence);
        out.push(b'\n');
    }
    if !pitfall.evidence.is_empty() {
        out.extend_from_slice(b"  Evidence: ");
        out.extend_from_slice(&pitfall.evidence);
        out.push(b'\n');
    }
    out.push(b'\n');
}

/// One line of a one-doc projection or its section slice.
fn projection(
    out: &mut Vec<u8>,
    meta: &Meta,
    line: &[u8],
    at: usize,
    section: &[u8],
    in_section: &mut bool,
) {
    if !section.is_empty() {
        let mut target = b"@".to_vec();
        target.extend_from_slice(section);
        let first = fields(line).first().copied().unwrap_or_default();
        if first == target.as_slice() {
            *in_section = true;
            out.push(b'[');
            out.extend_from_slice(&meta.slug);
            out.extend_from_slice(b" > ");
            out.extend_from_slice(section);
            out.extend_from_slice(b"]\n");
            return;
        }
        if is_block_marker(line) && first != target.as_slice() {
            *in_section = false;
        }
        if *in_section {
            out.extend_from_slice(line);
            out.push(b'\n');
        }
        return;
    }
    if at == 0 {
        out.push(b'[');
        out.extend_from_slice(&meta.kind);
        out.extend_from_slice(b": ");
        out.extend_from_slice(&meta.slug);
        if !meta.role.is_empty() {
            out.extend_from_slice(b" (");
            out.extend_from_slice(&meta.role);
            out.push(b')');
        }
        out.extend_from_slice(b"] ");
        out.extend_from_slice(&meta.repo);
        out.push(b'\n');
        return;
    }
    if line.starts_with(b"  repo:") || line.starts_with(b"  role:") {
        return;
    }
    if line.starts_with(b"  description:") {
        let mut desc = line.to_vec();
        strip_after(&mut desc, b"  description:", true);
        strip_tail_quote(&mut desc);
        out.extend_from_slice(&desc);
        out.extend_from_slice(b"\n\n");
        return;
    }
    if line.starts_with(b"  sources:") || line.starts_with(b"  keywords:") {
        return;
    }
    if is_block_marker(line) {
        let first = fields(line).first().copied().unwrap_or_default();
        out.extend_from_slice(&first[1..].to_ascii_uppercase());
        out.extend_from_slice(b":\n");
        return;
    }
    for &b in line {
        if b != b'"' {
            out.push(b);
        }
    }
    out.push(b'\n');
}

/// A column-0 `@` line whose name is lowercase or underscores, the block markers the engine
/// prints or ends a slice on.
fn is_block_marker(line: &[u8]) -> bool {
    line.first() == Some(&b'@')
        && line
            .get(1)
            .is_some_and(|b| b.is_ascii_lowercase() || *b == b'_')
}

fn contains(line: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && line.windows(needle.len()).any(|w| w == needle)
}

fn contains_lower(line: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    let lower = needle.to_ascii_lowercase();
    contains(&line.to_ascii_lowercase(), &lower)
}

fn eq_ignore_case(a: &[u8], b: &[u8]) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn last_field(text: &[u8]) -> Vec<u8> {
    fields(text).last().map_or_else(Vec::new, |w| w.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: &[u8], text: &[u8]) -> Item {
        Item {
            key: key.to_vec(),
            bytes: text.to_vec(),
        }
    }

    const ORDER: &[u8] = b"@doc capability order-flow\n  repo: demo-orders\n  description: \"Cart validation\"\n  sources: [src/order/**]\n  keywords: [orders]\n\n@responsibilities\n  - \"Validate every cart\"\n\n@contract\n  - rule: \"A cart naming an unknown id is rejected\"\n    evidence: validateCart\n\n@pitfalls\n  - id: order-flow-p1\n    summary: \"A retried checkout\"\n    class: bug\n    severity: high\n    trigger: \"A retry\"\n    consequence ::\n      Two orders.\n    evidence: validateCart\n";

    #[test]
    fn the_index_lists_every_doc_and_marks_completion() {
        let docs = vec![item(b"demo-orders/order-flow", ORDER)];
        let out = run(
            &docs,
            &Spec {
                mode: b"index".to_vec(),
                ..Spec::default()
            },
        );
        let text = String::from_utf8_lossy(&out);
        assert!(text.starts_with("demo-orders               "), "{text}");
        assert!(text.ends_with("index complete: 1 entries\n"), "{text}");
    }

    #[test]
    fn a_projection_strips_the_boilerplate_and_the_quotes() {
        let docs = vec![item(b"demo-orders/order-flow", ORDER)];
        let out = run(
            &docs,
            &Spec {
                repo: b"demo-orders".to_vec(),
                slug: b"order-flow".to_vec(),
                ..Spec::default()
            },
        );
        let text = String::from_utf8_lossy(&out);
        assert!(
            text.starts_with("[capability: order-flow] \nCart validation\n\n"),
            "{text}"
        );
        assert!(
            text.contains("\nCONTRACT:\n  - rule: A cart naming an unknown id is rejected\n"),
            "{text}"
        );
    }

    #[test]
    fn the_pitfalls_mode_reads_the_summary_trigger_and_evidence() {
        let docs = vec![item(b"demo-orders/order-flow", ORDER)];
        let out = run(
            &docs,
            &Spec {
                mode: b"pitfalls".to_vec(),
                ..Spec::default()
            },
        );
        let text = String::from_utf8_lossy(&out);
        assert!(
            text.contains("! [HIGH/bug] order-flow-p1: A retried checkout (order-flow.md)\n"),
            "{text}"
        );
        assert!(text.contains("  Trigger: A retry\n"), "{text}");
        assert!(!text.contains("Consequence"), "{text}");
    }

    #[test]
    fn the_owner_answers_the_most_specific_source() {
        let docs = vec![item(b"demo-orders/order-flow", ORDER)];
        let out = run(
            &docs,
            &Spec {
                mode: b"file".to_vec(),
                file: b"projects/demo-orders/src/order/x.ts".to_vec(),
                ..Spec::default()
            },
        );
        let text = String::from_utf8_lossy(&out);
        assert_eq!(
            text,
            "OWNER: order-flow (capability) [demo-orders]\nSUMMARY: Cart validation\nDOC: docs/demo-orders/order-flow.md\n"
        );
    }

    #[test]
    fn a_rules_projection_reads_the_block_and_the_badge() {
        let conv = b"@doc conventions conventions\n  repo: workspace\n  description: \"Rules\"\n\n@rule docs/one\n  directive: must\n  statement: \"Do the thing\"\n  status: followed\n  prevalence: universal\n  layer: workspace\n  provenance: ratified\n  evidence: \"ctx docs\"\n";
        let docs = vec![item(b"workspace/conventions", conv)];
        let out = run(
            &docs,
            &Spec {
                mode: b"rules".to_vec(),
                ..Spec::default()
            },
        );
        let text = String::from_utf8_lossy(&out);
        assert!(
            text.contains(
                "MUST docs/one (universal, workspace)\n  Do the thing\n  evidence: ctx docs\n"
            ),
            "{text}"
        );
    }
}
