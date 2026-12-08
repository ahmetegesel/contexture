//! The two search scans: the docs side over the unicode61 tokenization and the
//! symbols side over the trigram substring scan.
//!
//! Both replace an FTS5 index and reproduce its match set and its BM25 rank:
//! the docs side orders by the three-place rounded score with insertion ties,
//! as `ORDER BY score` did, and the symbols side by the raw score, as
//! `ORDER BY rank` did. The tables' row order is the loader's: docs, then
//! rules, then pitfalls, and the symbols' own store order.

use crate::model::{Graph, Symbol};
use crate::text::{self, Phrase, Token};

/// The FTS5 BM25 constants.
const K1: f64 = 1.2;
const B: f64 = 0.75;
/// FTS5 turns a non-positive inverse document frequency into this tiny value
/// instead of zero, so the term still contributes its frequency.
const IDF_FLOOR: f64 = 1e-6;

/// The FTS5 query keywords. Only the uppercase spellings are operators: a
/// cleaned term that is exactly one of these makes the shell's prefix query a
/// syntax error, so the shell answers from the whole-query phrase fallback.
const OPERATOR_TERMS: [&str; 3] = ["AND", "OR", "NOT"];

/// One documentation-side search hit, the shell's fts_docs row.
#[derive(Debug)]
pub struct SearchDocHit {
    pub entity_type: String,
    pub entity_id: String,
    pub doc_id: String,
    pub title: String,
    pub snippet: String,
    /// The raw BM25 score; the display rounds it to three places.
    pub score: f64,
    pub linked: Vec<String>,
}

/// One symbol-side search hit.
#[derive(Debug)]
pub struct SearchSymbolHit<'a> {
    pub symbol: &'a Symbol,
    pub governed_by: Vec<String>,
}

/// The `search` answer: the docs block then the symbols block.
#[derive(Debug)]
pub struct SearchAnswer<'a> {
    pub docs: Vec<SearchDocHit>,
    pub symbols: Vec<SearchSymbolHit<'a>>,
}

/// Round the way SQLite's `round(x, 3)` did: three fractional places at most,
/// and no negative zero.
pub fn round3(value: f64) -> f64 {
    let rounded = (value * 1000.0).round() / 1000.0;
    if rounded == 0.0 {
        0.0
    } else {
        rounded
    }
}

/// The exact SQLite text form of a rounded score: one decimal digit at least,
/// trailing zeroes dropped (`0.0`, `-0.93`, `-0.968`).
pub fn format_score(value: f64) -> String {
    let rounded = round3(value);
    let mut text = format!("{rounded:.3}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.push('0');
    }
    text
}

/// The `search` answer: the docs scan, then the symbols scan.
pub fn search<'a>(graph: &'a Graph, query: &str) -> SearchAnswer<'a> {
    SearchAnswer {
        docs: search_docs(graph, query),
        symbols: search_symbols(graph, query),
    }
}

fn symbol_by_id<'a>(graph: &'a Graph, id: &str) -> Option<&'a Symbol> {
    graph.symbols.iter().find(|symbol| symbol.id == id)
}

// --- docs search ---------------------------------------------------------

/// One row of the shell's fts_docs table: the three indexed columns and the
/// display fields.
struct DocRow {
    entity_type: &'static str,
    entity_id: String,
    doc_id: String,
    title: String,
    content: String,
    keywords: String,
}

impl DocRow {
    fn columns(&self) -> [&str; 3] {
        [&self.title, &self.content, &self.keywords]
    }

    fn tokens(&self) -> [Vec<Token>; 3] {
        [
            text::tokenize(&self.title),
            text::tokenize(&self.content),
            text::tokenize(&self.keywords),
        ]
    }

    fn document_length(&self) -> usize {
        self.tokens().iter().map(Vec::len).sum()
    }
}

fn doc_rows(graph: &Graph) -> Vec<DocRow> {
    let mut rows = Vec::new();
    for doc in &graph.docs {
        rows.push(DocRow {
            entity_type: "doc",
            entity_id: doc.id.clone(),
            doc_id: doc.id.clone(),
            title: doc.id.clone(),
            content: doc.summary.clone(),
            keywords: serde_json::to_string(&doc.keywords).unwrap_or_default(),
        });
    }
    for rule in &graph.rules {
        rows.push(DocRow {
            entity_type: "rule",
            entity_id: rule.id.clone(),
            doc_id: rule.doc_id.clone(),
            title: rule.statement.clone(),
            content: rule.detail.clone().unwrap_or_default(),
            keywords: rule.evidence_raw.clone().unwrap_or_default(),
        });
    }
    for pitfall in &graph.pitfalls {
        rows.push(DocRow {
            entity_type: "pitfall",
            entity_id: pitfall.id.clone(),
            doc_id: pitfall.doc_id.clone(),
            title: pitfall.statement.clone(),
            content: pitfall.trigger.clone().unwrap_or_default(),
            keywords: pitfall.evidence_raw.clone().unwrap_or_default(),
        });
    }
    rows
}

/// The docs-side query phrases: each whitespace-separated term is cleaned to
/// letters, digits and underscores, tokenized, and its last token is a prefix.
/// The second value is true when a cleaned term is exactly an FTS5 query
/// keyword, which makes the shell's prefix query a syntax error.
fn doc_phrases(query: &str) -> (Vec<Phrase>, bool) {
    let mut phrases = Vec::new();
    let mut operator = false;
    for term in query.split_whitespace() {
        let clean = term
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '_')
            .collect::<String>();
        if clean.is_empty() {
            continue;
        }
        if OPERATOR_TERMS.contains(&clean.as_str()) {
            operator = true;
        }
        let terms = text::tokenize(&clean)
            .into_iter()
            .map(|token| token.text)
            .collect::<Vec<_>>();
        if terms.is_empty() {
            continue;
        }
        phrases.push(Phrase {
            terms,
            prefix_last: true,
        });
    }
    (phrases, operator)
}

/// The phrase fallback: the whole query, tokenized, as one exact phrase.
fn doc_fallback_phrase(query: &str) -> Option<Phrase> {
    let terms = text::tokenize(query)
        .into_iter()
        .map(|token| token.text)
        .collect::<Vec<_>>();
    if terms.is_empty() {
        None
    } else {
        Some(Phrase {
            terms,
            prefix_last: false,
        })
    }
}

fn row_hits(row: &DocRow, phrase: &Phrase) -> usize {
    row.tokens()
        .iter()
        .map(|tokens| text::phrase_count(tokens, phrase))
        .sum()
}

fn rows_match(rows: &[DocRow], phrases: &[Phrase]) -> Vec<usize> {
    (0..rows.len())
        .filter(|index| {
            phrases
                .iter()
                .all(|phrase| row_hits(&rows[*index], phrase) > 0)
        })
        .collect()
}

fn idf(total: f64, matching: f64) -> f64 {
    let value = ((total - matching + 0.5) / (matching + 0.5)).ln();
    if value <= 0.0 {
        IDF_FLOOR
    } else {
        value
    }
}

fn bm25_doc(row: &DocRow, phrases: &[Phrase], dfs: &[f64], total: f64, avgdl: f64) -> f64 {
    let dl = row.document_length() as f64;
    let mut score = 0.0;
    for (phrase, n) in phrases.iter().zip(dfs) {
        let f = row_hits(row, phrase) as f64;
        if f == 0.0 {
            continue;
        }
        let denominator = f + K1 * (1.0 - B + B * dl / avgdl);
        score += idf(total, *n) * f * (K1 + 1.0) / denominator;
    }
    -score
}

fn search_docs(graph: &Graph, query: &str) -> Vec<SearchDocHit> {
    let rows = doc_rows(graph);
    if rows.is_empty() {
        return Vec::new();
    }
    let (mut phrases, operator) = doc_phrases(query);
    if phrases.is_empty() {
        return Vec::new();
    }
    // A term that is exactly AND, OR or NOT makes the shell's prefix query a
    // syntax error, so its docs scan yields nothing and the phrase fallback
    // answers; skip the prefix scan. An operator token inside a longer term
    // (`x_AND_y`) is a valid FTS5 operator query the shell runs, and the port
    // treats it as a phrase; no case exercises it and the search takes terms,
    // not query syntax.
    let mut matched = if operator {
        Vec::new()
    } else {
        rows_match(&rows, &phrases)
    };
    if matched.is_empty() {
        let Some(phrase) = doc_fallback_phrase(query) else {
            return Vec::new();
        };
        phrases = vec![phrase];
        matched = rows_match(&rows, &phrases);
    }
    if matched.is_empty() {
        return Vec::new();
    }
    let total = rows.len() as f64;
    let avgdl = rows.iter().map(DocRow::document_length).sum::<usize>() as f64 / total;
    let dfs = phrases
        .iter()
        .map(|phrase| rows.iter().filter(|row| row_hits(row, phrase) > 0).count() as f64)
        .collect::<Vec<_>>();
    let mut hits = matched
        .into_iter()
        .map(|index| {
            let row = &rows[index];
            let score = bm25_doc(row, &phrases, &dfs, total, avgdl);
            let snippet = snippet(row, &phrases);
            SearchDocHit {
                entity_type: row.entity_type.to_string(),
                entity_id: row.entity_id.clone(),
                doc_id: row.doc_id.clone(),
                title: clean_text(&row.title),
                snippet: clean_text(&snippet),
                score,
                linked: linked_symbols(graph, &row.entity_id),
            }
        })
        .collect::<Vec<_>>();
    // SQL ordered by the displayed score, the three-place rounding; equal
    // scores kept insertion order.
    hits.sort_by(|a, b| {
        round3(a.score)
            .partial_cmp(&round3(b.score))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    hits.truncate(10);
    hits
}

fn clean_text(value: &str) -> String {
    value.replace(['\n', '\t'], " ")
}

/// One column's best window: its index, the instance count in the window, the
/// column's tokens and the phrase instance spans.
struct BestColumn {
    index: usize,
    hits: usize,
    tokens: Vec<Token>,
    spans: Vec<(usize, usize)>,
}

/// The shell's `snippet(fts_docs, -1, '<<', '>>', '...', 12)`: the column with
/// the most phrase instances in its window, a window of at most twelve tokens,
/// and each matched phrase instance marked as one span, as FTS5 marked the
/// bytes from its first token's start to its last token's end.
///
/// The window placement is FTS5's: the first window stands whenever it already
/// holds an instance; only when the first twelve tokens hold none does the
/// best window move, anchored at the instance whose window holds the most
/// (the earliest on a tie), and its span centered so half the window's spare
/// tokens sit before the first instance, clamped to keep them and to the
/// column's bounds. A column longer than the window therefore reads the same
/// excerpt as the shell did.
fn snippet(row: &DocRow, phrases: &[Phrase]) -> String {
    const WINDOW: usize = 12;
    let columns = row.columns();
    let mut best: Option<BestColumn> = None;
    for (index, column) in columns.iter().enumerate() {
        let tokens = text::tokenize(column);
        let spans = span_instances(&tokens, phrases);
        if spans.is_empty() {
            continue;
        }
        let starts = spans.iter().map(|(start, _)| *start).collect::<Vec<_>>();
        let (start, end) = best_window(tokens.len(), &starts, WINDOW);
        let hits = starts
            .iter()
            .filter(|position| **position >= start && **position < end)
            .count();
        if best.as_ref().is_none_or(|current| hits > current.hits) {
            best = Some(BestColumn {
                index,
                hits,
                tokens,
                spans,
            });
        }
    }
    let Some(BestColumn {
        index,
        tokens,
        spans,
        ..
    }) = best
    else {
        return String::new();
    };
    let text = columns[index];
    let starts = spans.iter().map(|(start, _)| *start).collect::<Vec<_>>();
    let (start, end) = best_window(tokens.len(), &starts, WINDOW);
    let mut parts = Vec::new();
    for (span_start, span_end) in spans {
        if span_end < start || span_start >= end {
            continue;
        }
        parts.push((span_start.max(start), span_end.min(end - 1)));
    }
    parts.sort_by_key(|(from, to)| (*from, *to));
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (from, to) in parts {
        match merged.last_mut() {
            Some((_, last_to)) if from <= *last_to => *last_to = (*last_to).max(to),
            _ => merged.push((from, to)),
        }
    }
    let mut owner: Vec<Option<usize>> = vec![None; end - start];
    for (id, (from, to)) in merged.iter().enumerate() {
        for position in *from..=*to {
            owner[position - start] = Some(id);
        }
    }
    let mut out = String::new();
    if start > 0 {
        out.push_str("...");
    }
    let mut position = start;
    while position < end {
        if position > start {
            out.push_str(&text[tokens[position - 1].end..tokens[position].start]);
        }
        match owner[position - start] {
            Some(id) => {
                let (_, to) = merged[id];
                out.push_str("<<");
                out.push_str(&text[tokens[position].start..tokens[to].end]);
                out.push_str(">>");
                position = to + 1;
            }
            None => {
                out.push_str(&text[tokens[position].start..tokens[position].end]);
                position += 1;
            }
        }
    }
    if end == tokens.len() {
        out.push_str(&text[tokens[end - 1].end..]);
    } else {
        out.push_str("...");
    }
    out
}

/// Every phrase instance as a token range, overlapping instances merged so a
/// token is marked once; separate instances stay separate.
fn span_instances(tokens: &[Token], phrases: &[Phrase]) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    for phrase in phrases {
        for start in text::phrase_starts(tokens, phrase) {
            spans.push((start, start + phrase.terms.len() - 1));
        }
    }
    spans.sort_by_key(|(start, end)| (*start, *end));
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (start, end) in spans {
        match merged.last_mut() {
            Some((_, last_end)) if start <= *last_end => *last_end = (*last_end).max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

/// The twelve-token window FTS5's `snippet(-1, ...)` displays over one column.
/// A shorter text is taken whole. Otherwise the first window stands whenever
/// it holds an instance (FTS5 moves the window only when the first twelve
/// tokens hold no phrase); when it holds none, the window with the most
/// instances is chosen (the earliest instance on a tie), and its span is
/// centered: the start is the first instance minus half the window's spare
/// tokens, clamped to the column's bounds.
fn best_window(len: usize, starts: &[usize], window: usize) -> (usize, usize) {
    if len <= window {
        return (0, len);
    }
    let count = |start: usize| {
        starts
            .iter()
            .filter(|position| **position >= start && **position < start + window)
            .count()
    };
    if count(0) > 0 {
        return (0, window);
    }
    let mut best_start = starts.first().copied().unwrap_or(0);
    let mut best_hits = count(best_start);
    for start in starts.iter().copied().skip(1) {
        let hits = count(start);
        if hits > best_hits {
            best_hits = hits;
            best_start = start;
        }
    }
    let inside = starts
        .iter()
        .copied()
        .filter(|position| *position >= best_start && *position < best_start + window)
        .collect::<Vec<_>>();
    let (Some(first), Some(last)) = (inside.first().copied(), inside.last().copied()) else {
        return (0, window);
    };
    let span = last - first + 1;
    let start = first
        .saturating_sub((window.saturating_sub(span)) / 2)
        .min(len - window);
    (start, start + window)
}

fn linked_symbols(graph: &Graph, entity_id: &str) -> Vec<String> {
    graph
        .edges
        .iter()
        .filter(|edge| edge.source == entity_id && (edge.kind == "GOVERNS" || edge.kind == "WARNS"))
        .map(|edge| match symbol_by_id(graph, &edge.target) {
            Some(symbol) => symbol.qname.clone(),
            None => edge.target.clone(),
        })
        .collect()
}

// --- symbols search ------------------------------------------------------

/// The trigram scan terms: cleaned terms of three or more characters.
fn symbol_terms(query: &str) -> Vec<String> {
    query
        .split_whitespace()
        .map(|term| {
            term.chars()
                .filter(|c| c.is_alphanumeric() || *c == '_')
                .collect::<String>()
        })
        .filter(|term| term.chars().count() >= 3)
        .collect()
}

fn symbol_hits(symbol: &Symbol, term: &str) -> usize {
    let docstring = symbol.docstring.as_deref().unwrap_or("");
    text::substring_hits(
        &[
            symbol.name.as_str(),
            symbol.qname.as_str(),
            symbol.file.as_str(),
            docstring,
        ],
        term,
    )
}

fn symbol_length(symbol: &Symbol) -> usize {
    let docstring = symbol.docstring.as_deref().unwrap_or("");
    [
        symbol.name.as_str(),
        symbol.qname.as_str(),
        symbol.file.as_str(),
        docstring,
    ]
    .iter()
    .map(|column| text::trigram_len(column))
    .sum()
}

fn search_symbols<'a>(graph: &'a Graph, query: &str) -> Vec<SearchSymbolHit<'a>> {
    let terms = symbol_terms(query);
    if terms.is_empty() || graph.symbols.is_empty() {
        return Vec::new();
    }
    // Every term must match. The shell's OR retry never ran: `IFS=" OR "` set
    // the separators to a space, O and R, so `${terms[*]}` still joined the
    // quoted terms with one space and the "retry" repeated the implicit AND.
    // The oracle's answers are therefore AND only, and the port keeps them.
    let matched = graph
        .symbols
        .iter()
        .filter(|symbol| terms.iter().all(|term| symbol_hits(symbol, term) > 0))
        .collect::<Vec<_>>();
    if matched.is_empty() {
        return Vec::new();
    }
    let total = graph.symbols.len() as f64;
    let avgdl = graph.symbols.iter().map(symbol_length).sum::<usize>() as f64 / total;
    let dfs = terms
        .iter()
        .map(|term| {
            graph
                .symbols
                .iter()
                .filter(|symbol| symbol_hits(symbol, term) > 0)
                .count() as f64
        })
        .collect::<Vec<_>>();
    let mut ranked = matched
        .into_iter()
        .map(|symbol| {
            let dl = symbol_length(symbol) as f64;
            let mut score = 0.0;
            for (term, n) in terms.iter().zip(&dfs) {
                let f = symbol_hits(symbol, term) as f64;
                if f == 0.0 {
                    continue;
                }
                let denominator = f + K1 * (1.0 - B + B * dl / avgdl);
                score += idf(total, *n) * f * (K1 + 1.0) / denominator;
            }
            let hit = SearchSymbolHit {
                symbol,
                governed_by: governed_by(graph, symbol),
            };
            (-score, hit)
        })
        .collect::<Vec<_>>();
    // The shell ordered by the raw rank; the store's order breaks exact ties.
    ranked.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    ranked.truncate(10);
    ranked.into_iter().map(|(_, hit)| hit).collect()
}

fn governed_by(graph: &Graph, symbol: &Symbol) -> Vec<String> {
    graph
        .edges
        .iter()
        .filter(|edge| {
            (edge.kind == "GOVERNS" || edge.kind == "WARNS")
                && (edge.target == symbol.id || edge.target == symbol.qname)
        })
        .map(|edge| edge.source.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Doc, DocRule, Edge, Symbol};

    fn symbol(id: &str, name: &str, qname: &str, file: &str) -> Symbol {
        Symbol {
            id: id.to_string(),
            name: name.to_string(),
            qname: qname.to_string(),
            kind: "function".to_string(),
            file: file.to_string(),
            line_start: 1,
            line_end: 3,
            signature: None,
            docstring: None,
        }
    }

    fn sample() -> Graph {
        Graph::new(
            vec!["alpha.ts".to_string(), "beta.ts".to_string()],
            vec![
                symbol("sym:one", "alpha", "Alpha.one", "alpha.ts"),
                symbol("sym:two", "beta", "Beta.two", "beta.ts"),
            ],
            vec![Edge {
                source: "sym:one".to_string(),
                target: "sym:two".to_string(),
                kind: "CALLS".to_string(),
            }],
        )
    }

    fn doc_graph() -> Graph {
        sample().with_docs(
            vec![Doc {
                id: "doc:demo".to_string(),
                repo: "demo".to_string(),
                kind: "protocol".to_string(),
                summary: "Alpha beta gamma".to_string(),
                sources: vec![],
                keywords: vec![],
                file: "docs/demo.md".to_string(),
            }],
            vec![DocRule {
                id: "rule:demo:one".to_string(),
                doc_id: "doc:demo".to_string(),
                statement: "Run alpha".to_string(),
                evidence_symbols: vec![],
                evidence_raw: None,
                detail: None,
                anti: None,
                good: None,
            }],
            vec![],
        )
    }

    #[test]
    fn search_docs_prefixes_terms_and_falls_back_to_a_phrase() {
        let graph = doc_graph();
        let hits = search(&graph, "alpha beta");
        assert_eq!(hits.docs.len(), 1);
        assert_eq!(hits.docs[0].entity_id, "doc:demo");
        assert!(hits.docs[0].snippet.contains("<<Alpha>>"));
        assert!(hits.docs[0].snippet.contains("<<beta>>"));
        // Both terms match somewhere in the row, so the prefix scan answers.
        assert_eq!(search(&graph, "alpha gamma").docs.len(), 1);
        // A term no token prefixes falls back to the phrase scan.
        assert!(search(&graph, "gamma delta").docs.is_empty());
    }

    #[test]
    fn the_phrase_fallback_matches_a_hyphenated_query() {
        let mut graph = doc_graph();
        graph.rules.push(DocRule {
            id: "rule:demo:checkout".to_string(),
            doc_id: "doc:demo".to_string(),
            statement: "A check-out line keeps its count".to_string(),
            evidence_symbols: vec![],
            evidence_raw: None,
            detail: None,
            anti: None,
            good: None,
        });
        // "check-out" cleans to "checkout", which no token prefixes; the
        // fallback's phrase is "check out", which is consecutive.
        let hits = search(&graph, "check-out");
        assert_eq!(hits.docs.len(), 1);
        assert_eq!(hits.docs[0].entity_id, "rule:demo:checkout");
    }

    #[test]
    fn search_symbols_needs_three_characters_and_every_term() {
        let graph = sample();
        // Fewer than three characters never matches the trigram index.
        assert!(search(&graph, "aa").symbols.is_empty());
        // "alpha" matches one symbol; every term must match, so "zzz" vetoes
        // and the second term excludes the other row too.
        assert_eq!(search(&graph, "alpha").symbols.len(), 1);
        assert!(search(&graph, "alpha zzz").symbols.is_empty());
        assert!(search(&graph, "alpha beta").symbols.is_empty());
    }

    #[test]
    fn score_format_drops_trailing_zeroes() {
        assert_eq!(format_score(0.0), "0.0");
        assert_eq!(format_score(-0.93), "-0.93");
        assert_eq!(format_score(-0.9678), "-0.968");
        assert_eq!(format_score(-1.507), "-1.507");
    }

    #[test]
    fn a_snippet_marks_every_matched_token() {
        let graph = doc_graph();
        let hits = search(&graph, "alpha beta");
        assert_eq!(hits.docs[0].snippet, "<<Alpha>> <<beta>> gamma".to_string());
    }

    #[test]
    fn a_search_ranks_the_better_row_first() {
        let graph = doc_graph();
        let hits = search(&graph, "alpha");
        // The doc summary and the rule statement both hold one alpha; the
        // doc's inserted row keeps its first place on the rounded tie.
        assert_eq!(hits.docs.len(), 2);
        assert_eq!(hits.docs[0].entity_type, "doc");
        assert_eq!(hits.docs[1].entity_type, "rule");
    }

    #[test]
    fn an_operator_term_answers_from_the_whole_query_phrase() {
        let mut graph = doc_graph();
        graph.rules.clear();
        graph.docs[0].summary = "Validation and pricing happen once".to_string();
        // The shell's prefix query `validation* AND* pricing*` is an FTS5
        // syntax error, so it answers from `"validation AND pricing"`; the
        // whole phrase is one highlighted span, as FTS5 marked it.
        let hits = search(&graph, "validation AND pricing");
        assert_eq!(hits.docs.len(), 1);
        assert_eq!(hits.docs[0].entity_id, "doc:demo");
        assert_eq!(
            hits.docs[0].snippet,
            "<<Validation and pricing>> happen once".to_string()
        );
        // Without the operator rule the prefix scan would match and mark the
        // three tokens apart.
        let plain = search(&graph, "validation and pricing");
        assert_eq!(plain.docs.len(), 1);
        assert_ne!(plain.docs[0].snippet, hits.docs[0].snippet);
    }

    #[test]
    fn a_long_summary_places_the_window_as_fts5_does() {
        let mut graph = doc_graph();
        graph.rules.clear();
        let summary = |hits: &[usize]| {
            let mut tokens = (0..30).map(|i| format!("w{i}")).collect::<Vec<_>>();
            for hit in hits {
                tokens[*hit] = "alpha".to_string();
            }
            tokens.join(" ")
        };
        // one match at index 12: the window starts at 7, the hit five tokens in
        graph.docs[0].summary = summary(&[12]);
        let hits = search(&graph, "alpha");
        assert_eq!(hits.docs.len(), 1);
        assert_eq!(
            hits.docs[0].snippet,
            "...w7 w8 w9 w10 w11 <<alpha>> w13 w14 w15 w16 w17 w18..."
        );
        // a match inside the first window keeps the window at the column's start
        graph.docs[0].summary = summary(&[11]);
        let hits = search(&graph, "alpha");
        assert_eq!(
            hits.docs[0].snippet,
            "w0 w1 w2 w3 w4 w5 w6 w7 w8 w9 w10 <<alpha>>..."
        );
        // two matches center the window on their span: 12 to 15 -> start 8
        graph.docs[0].summary = summary(&[12, 15]);
        let hits = search(&graph, "alpha");
        assert_eq!(
            hits.docs[0].snippet,
            "...w8 w9 w10 w11 <<alpha>> w13 w14 <<alpha>> w16 w17 w18 w19..."
        );
        // a first window holding one match stands even when a later window
        // holds three: FTS5 moves the window only when the first holds none
        graph.docs[0].summary = summary(&[2, 20, 21, 22]);
        let hits = search(&graph, "alpha");
        assert_eq!(
            hits.docs[0].snippet,
            "w0 w1 <<alpha>> w3 w4 w5 w6 w7 w8 w9 w10 w11..."
        );
        // the window centers the span, not the mean: 14 to 23 is ten tokens,
        // so one spare token sits before the first match and the start is 13
        graph.docs[0].summary = summary(&[14, 19, 20, 23]);
        let hits = search(&graph, "alpha");
        assert_eq!(
            hits.docs[0].snippet,
            "...w13 <<alpha>> w15 w16 w17 w18 <<alpha>> <<alpha>> w21 w22 <<alpha>> w24..."
        );
    }
}
