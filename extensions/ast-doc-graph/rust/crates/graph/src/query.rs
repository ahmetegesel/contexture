//! The graph queries that resolve a symbol and walk the store: `symbol`,
//! `callers`, `callees`, `rules`, `pitfalls` and `stats`.
//!
//! The lookups, the CALLS traversal, the slash-path cycle guard and the
//! governing-row joins are the shell `graph-query`'s, kept over the derived JSON
//! store instead of SQLite. The search scans live in `search`.

use std::collections::BTreeMap;

use crate::model::{Doc, DocPitfall, DocRule, Graph, Symbol};

/// The default call-graph depth, as the shell's usage named it.
pub const DEFAULT_DEPTH: usize = 5;

/// One call-graph row: the depth, the displayed name, and the symbol's
/// location when the target resolved to a symbol row.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Call {
    pub depth: usize,
    pub qname: String,
    pub file: Option<String>,
    pub line: Option<u32>,
}

/// The `symbol` answer: the row and every section below it.
#[derive(Debug)]
pub struct SymbolAnswer<'a> {
    pub symbol: &'a Symbol,
    pub callers: Vec<Call>,
    pub callees: Vec<Call>,
    pub docs: Vec<&'a Doc>,
    pub rules: Vec<&'a DocRule>,
    pub pitfalls: Vec<&'a DocPitfall>,
}

/// The `callers` and `callees` answer: the displayed target and its rows.
#[derive(Debug)]
pub struct TraversalAnswer {
    pub target: String,
    pub calls: Vec<Call>,
}

/// The `rules` answer: the displayed target and the governing rules.
#[derive(Debug)]
pub struct RulesAnswer<'a> {
    pub target: String,
    pub rules: Vec<&'a DocRule>,
}

/// The `pitfalls` answer: the displayed target and the warning pitfalls.
#[derive(Debug)]
pub struct PitfallsAnswer<'a> {
    pub target: String,
    pub pitfalls: Vec<&'a DocPitfall>,
}

/// The `stats` answer: each table's count and each edge kind's count.
#[derive(Debug)]
pub struct Stats {
    pub symbols: usize,
    pub edges: usize,
    pub edge_kinds: BTreeMap<String, usize>,
    pub docs: usize,
    pub rules: usize,
    pub pitfalls: usize,
}

impl Stats {
    pub fn of(graph: &Graph) -> Self {
        let mut edge_kinds = BTreeMap::new();
        for edge in &graph.edges {
            *edge_kinds.entry(edge.kind.clone()).or_insert(0) += 1;
        }
        Self {
            symbols: graph.symbols.len(),
            edges: graph.edges.len(),
            edge_kinds,
            docs: graph.docs.len(),
            rules: graph.rules.len(),
            pitfalls: graph.pitfalls.len(),
        }
    }
}

/// Find a symbol the way `symbol` did: exact qualified name, then exact id,
/// then exact bare name, the first row in store order for each.
pub fn find_symbol<'a>(graph: &'a Graph, target: &str) -> Option<&'a Symbol> {
    if let Some(symbol) = graph.symbols.iter().find(|symbol| symbol.qname == target) {
        return Some(symbol);
    }
    if let Some(symbol) = graph.symbols.iter().find(|symbol| symbol.id == target) {
        return Some(symbol);
    }
    graph.symbols.iter().find(|symbol| symbol.name == target)
}

/// Find a symbol the way `callers`, `callees`, `rules` and `pitfalls` did:
/// the first symbol in store order whose qualified name, id or bare name is
/// the target.
pub fn find_symbol_any<'a>(graph: &'a Graph, target: &str) -> Option<&'a Symbol> {
    graph
        .symbols
        .iter()
        .find(|symbol| symbol.qname == target || symbol.id == target || symbol.name == target)
}

/// The `symbol` answer, or none when the target names no symbol.
pub fn symbol<'a>(graph: &'a Graph, target: &str, depth: usize) -> Option<SymbolAnswer<'a>> {
    let found = find_symbol(graph, target)?;
    Some(SymbolAnswer {
        symbol: found,
        callers: traverse(graph, found, depth, true),
        callees: traverse(graph, found, depth, false),
        docs: governing_docs(graph, found),
        rules: governing_rules(graph, found),
        pitfalls: associated_pitfalls(graph, found),
    })
}

/// The `callers` answer; a mistyped name answers none rather than refusing.
pub fn callers(graph: &Graph, target: &str, depth: usize) -> TraversalAnswer {
    match find_symbol_any(graph, target) {
        Some(found) => TraversalAnswer {
            target: found.qname.clone(),
            calls: traverse(graph, found, depth, true),
        },
        None => TraversalAnswer {
            target: target.to_string(),
            calls: Vec::new(),
        },
    }
}

/// The `callees` answer.
pub fn callees(graph: &Graph, target: &str, depth: usize) -> TraversalAnswer {
    match find_symbol_any(graph, target) {
        Some(found) => TraversalAnswer {
            target: found.qname.clone(),
            calls: traverse(graph, found, depth, false),
        },
        None => TraversalAnswer {
            target: target.to_string(),
            calls: Vec::new(),
        },
    }
}

/// The `rules` answer; without a symbol the target text is matched literally
/// against edge targets, as the shell's fallback did.
pub fn rules<'a>(graph: &'a Graph, target: &str) -> RulesAnswer<'a> {
    let found = find_symbol_any(graph, target);
    let (id, qname) = match found {
        Some(found) => (found.id.as_str(), found.qname.as_str()),
        None => (target, target),
    };
    let mut rows = graph
        .rules
        .iter()
        .filter(|rule| {
            graph.edges.iter().any(|edge| {
                edge.source == rule.id
                    && edge.kind == "GOVERNS"
                    && (edge.target == id || edge.target == qname)
            })
        })
        .collect::<Vec<_>>();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    rows.dedup_by(|a, b| a.id == b.id);
    RulesAnswer {
        target: qname.to_string(),
        rules: rows,
    }
}

/// The `pitfalls` answer.
pub fn pitfalls<'a>(graph: &'a Graph, target: &str) -> PitfallsAnswer<'a> {
    let found = find_symbol_any(graph, target);
    let (id, qname) = match found {
        Some(found) => (found.id.as_str(), found.qname.as_str()),
        None => (target, target),
    };
    let mut rows = graph
        .pitfalls
        .iter()
        .filter(|pitfall| {
            graph.edges.iter().any(|edge| {
                edge.source == pitfall.id
                    && edge.kind == "WARNS"
                    && (edge.target == id || edge.target == qname)
            })
        })
        .collect::<Vec<_>>();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    rows.dedup_by(|a, b| a.id == b.id);
    PitfallsAnswer {
        target: qname.to_string(),
        pitfalls: rows,
    }
}

// --- traversal -----------------------------------------------------------

/// Walk CALLS edges up or down from a symbol, bounded by `depth`, with the
/// shell's slash-path cycle guard: a path never revisits an identifier it
/// already holds, and the path matches with a substring test, exactly as
/// `INSTR(path, '/' || id || '/')` did.
fn traverse(graph: &Graph, root: &Symbol, depth: usize, upstream: bool) -> Vec<Call> {
    let mut rows = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut frontier = vec![(
        root.id.clone(),
        root.qname.clone(),
        format!("/{}/", root.id),
    )];
    for level in 1..=depth {
        let mut next = Vec::new();
        for (id, qname, path) in &frontier {
            for edge in &graph.edges {
                if edge.kind != "CALLS" {
                    continue;
                }
                let joins = if upstream {
                    edge.target == *id || edge.target == *qname
                } else {
                    edge.source == *id || edge.source == *qname
                };
                if !joins {
                    continue;
                }
                let text = if upstream {
                    edge.source.clone()
                } else {
                    edge.target.clone()
                };
                let matches = graph
                    .symbols
                    .iter()
                    .filter(|symbol| symbol.id == text || symbol.qname == text)
                    .collect::<Vec<_>>();
                if matches.is_empty() {
                    let guard = format!("/{text}/");
                    if path.contains(&guard) {
                        continue;
                    }
                    let new_path = format!("{path}{text}/");
                    let call = Call {
                        depth: level,
                        qname: text.clone(),
                        file: None,
                        line: None,
                    };
                    if seen.insert((call.depth, call.qname.clone(), call.file.clone(), call.line)) {
                        rows.push(call);
                    }
                    next.push((text.clone(), text, new_path));
                } else {
                    for symbol in matches {
                        let guard = format!("/{}/", symbol.id);
                        if path.contains(&guard) {
                            continue;
                        }
                        let new_path = format!("{path}{}/", symbol.id);
                        let call = Call {
                            depth: level,
                            qname: symbol.qname.clone(),
                            file: Some(symbol.file.clone()),
                            line: Some(symbol.line_start),
                        };
                        if seen.insert((
                            call.depth,
                            call.qname.clone(),
                            call.file.clone(),
                            call.line,
                        )) {
                            rows.push(call);
                        }
                        next.push((symbol.id.clone(), symbol.qname.clone(), new_path));
                    }
                }
            }
        }
        frontier = next;
        if frontier.is_empty() {
            break;
        }
    }
    rows.sort();
    rows
}

// --- governing rows ------------------------------------------------------

fn governing_docs<'a>(graph: &'a Graph, symbol: &Symbol) -> Vec<&'a Doc> {
    let mut rows = graph
        .docs
        .iter()
        .filter(|doc| {
            graph.edges.iter().any(|edge| {
                edge.source == doc.id
                    && edge.kind == "COVERS"
                    && (edge.target == symbol.id
                        || edge.target == symbol.qname
                        || edge.target == symbol.file)
            })
        })
        .collect::<Vec<_>>();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    rows.dedup_by(|a, b| a.id == b.id);
    rows
}

fn governing_rules<'a>(graph: &'a Graph, symbol: &Symbol) -> Vec<&'a DocRule> {
    let mut rows = graph
        .rules
        .iter()
        .filter(|rule| {
            graph.edges.iter().any(|edge| {
                edge.source == rule.id
                    && edge.kind == "GOVERNS"
                    && (edge.target == symbol.id || edge.target == symbol.qname)
            })
        })
        .collect::<Vec<_>>();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    rows.dedup_by(|a, b| a.id == b.id);
    rows
}

fn associated_pitfalls<'a>(graph: &'a Graph, symbol: &Symbol) -> Vec<&'a DocPitfall> {
    let mut rows = graph
        .pitfalls
        .iter()
        .filter(|pitfall| {
            graph.edges.iter().any(|edge| {
                edge.source == pitfall.id
                    && edge.kind == "WARNS"
                    && (edge.target == symbol.id || edge.target == symbol.qname)
            })
        })
        .collect::<Vec<_>>();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    rows.dedup_by(|a, b| a.id == b.id);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Doc, DocPitfall, DocRule, Edge};

    fn make_symbol(id: &str, name: &str, qname: &str, file: &str) -> Symbol {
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
            vec!["a.ts".to_string(), "b.ts".to_string()],
            vec![
                make_symbol("sym:a", "a", "A.a", "a.ts"),
                make_symbol("sym:b", "b", "B.b", "b.ts"),
            ],
            vec![
                Edge {
                    source: "sym:a".to_string(),
                    target: "sym:b".to_string(),
                    kind: "CALLS".to_string(),
                },
                Edge {
                    source: "sym:b".to_string(),
                    target: "sym:a".to_string(),
                    kind: "CALLS".to_string(),
                },
            ],
        )
    }

    #[test]
    fn symbol_prefers_qname_then_id_then_name() {
        let graph = sample();
        assert_eq!(find_symbol(&graph, "A.a").unwrap().id, "sym:a");
        assert_eq!(find_symbol(&graph, "sym:b").unwrap().id, "sym:b");
        assert_eq!(find_symbol(&graph, "b").unwrap().id, "sym:b");
        assert!(find_symbol(&graph, "missing").is_none());
    }

    #[test]
    fn callers_and_callees_stop_at_a_cycle() {
        let graph = sample();
        let up = callers(&graph, "A.a", 5);
        assert_eq!(
            up.calls,
            vec![Call {
                depth: 1,
                qname: "B.b".to_string(),
                file: Some("b.ts".to_string()),
                line: Some(1),
            }]
        );
        let down = callees(&graph, "A.a", 5);
        assert_eq!(down.calls, up.calls);
    }

    #[test]
    fn a_depth_bound_stops_the_walk() {
        let graph = sample();
        assert_eq!(callers(&graph, "A.a", 1).calls.len(), 1);
    }

    #[test]
    fn a_mistyped_name_answers_none_for_traversals_and_rules() {
        let graph = sample();
        assert!(callers(&graph, "missing", 5).calls.is_empty());
        assert!(rules(&graph, "missing").rules.is_empty());
        assert!(pitfalls(&graph, "missing").pitfalls.is_empty());
        assert!(symbol(&graph, "missing", 5).is_none());
    }

    #[test]
    fn stats_count_every_table_and_edge_kind() {
        let stats = Stats::of(&sample());
        assert_eq!(stats.symbols, 2);
        assert_eq!(stats.edges, 2);
        assert_eq!(stats.edge_kinds.get("CALLS"), Some(&2));
        assert_eq!(stats.docs, 0);
    }

    #[test]
    fn a_lookup_tie_keeps_the_first_store_row() {
        let by_name = Graph::new(
            vec!["a.ts".to_string(), "b.ts".to_string()],
            vec![
                make_symbol("sym:a", "dup", "A.dup", "a.ts"),
                make_symbol("sym:b", "dup", "B.dup", "b.ts"),
            ],
            vec![],
        );
        // The shell's ORDER BY CASE left a same-class tie to the scan order;
        // the port pins the first store row.
        assert_eq!(find_symbol(&by_name, "dup").unwrap().id, "sym:a");
        let by_qname = Graph::new(
            vec!["a.ts".to_string(), "b.ts".to_string()],
            vec![
                make_symbol("sym:a", "a", "Shared.name", "a.ts"),
                make_symbol("sym:b", "b", "Shared.name", "b.ts"),
            ],
            vec![],
        );
        assert_eq!(find_symbol(&by_qname, "Shared.name").unwrap().id, "sym:a");
    }

    #[test]
    fn the_two_lookups_keep_the_shells_different_precedence() {
        let graph = Graph::new(
            vec!["a.ts".to_string(), "b.ts".to_string()],
            vec![
                make_symbol("sym:a", "target", "A.a", "a.ts"),
                make_symbol("sym:b", "b", "target", "b.ts"),
            ],
            vec![],
        );
        // `symbol` prefers the qualified-name match; `callers` takes the first
        // row whose qname, id or bare name matches, as its ORDER-less LIMIT 1.
        assert_eq!(find_symbol(&graph, "target").unwrap().id, "sym:b");
        assert_eq!(find_symbol_any(&graph, "target").unwrap().id, "sym:a");
    }

    #[test]
    fn a_symbol_reached_by_two_routes_answers_at_both_depths() {
        let graph = Graph::new(
            vec!["a.ts".to_string(), "b.ts".to_string(), "d.ts".to_string()],
            vec![
                make_symbol("sym:a", "a", "A.a", "a.ts"),
                make_symbol("sym:b", "b", "B.b", "b.ts"),
                make_symbol("sym:d", "d", "D.d", "d.ts"),
            ],
            vec![
                Edge {
                    source: "sym:a".to_string(),
                    target: "sym:d".to_string(),
                    kind: "CALLS".to_string(),
                },
                Edge {
                    source: "sym:a".to_string(),
                    target: "sym:b".to_string(),
                    kind: "CALLS".to_string(),
                },
                Edge {
                    source: "sym:b".to_string(),
                    target: "sym:d".to_string(),
                    kind: "CALLS".to_string(),
                },
            ],
        );
        let down = callees(&graph, "A.a", 2);
        assert_eq!(
            down.calls
                .iter()
                .map(|call| (call.depth, call.qname.as_str()))
                .collect::<Vec<_>>(),
            vec![(1, "B.b"), (1, "D.d"), (2, "D.d")]
        );
        let up = callers(&graph, "D.d", 2);
        assert_eq!(
            up.calls
                .iter()
                .map(|call| (call.depth, call.qname.as_str()))
                .collect::<Vec<_>>(),
            vec![(1, "A.a"), (1, "B.b"), (2, "A.a")]
        );
    }

    fn make_doc(id: &str, file: &str) -> Doc {
        Doc {
            id: id.to_string(),
            repo: "r".to_string(),
            kind: "k".to_string(),
            summary: "s".to_string(),
            sources: vec![],
            keywords: vec![],
            file: file.to_string(),
        }
    }

    fn make_rule(id: &str) -> DocRule {
        DocRule {
            id: id.to_string(),
            doc_id: "doc:one".to_string(),
            statement: "s".to_string(),
            evidence_symbols: vec![],
            evidence_raw: None,
            detail: None,
            anti: None,
            good: None,
        }
    }

    fn make_pitfall(id: &str) -> DocPitfall {
        DocPitfall {
            id: id.to_string(),
            doc_id: "doc:one".to_string(),
            severity: "medium".to_string(),
            pitfall_type: "bug".to_string(),
            statement: "s".to_string(),
            trigger: None,
            evidence_symbols: vec![],
            evidence_raw: None,
            detail: None,
        }
    }

    fn governing_sample() -> Graph {
        Graph::new(
            vec!["a.ts".to_string()],
            vec![make_symbol("sym:a", "a", "A.a", "a.ts")],
            vec![
                Edge {
                    source: "rule:zeta".to_string(),
                    target: "sym:a".to_string(),
                    kind: "GOVERNS".to_string(),
                },
                Edge {
                    source: "rule:alpha".to_string(),
                    target: "sym:a".to_string(),
                    kind: "GOVERNS".to_string(),
                },
                Edge {
                    source: "rule:alpha".to_string(),
                    target: "sym:a".to_string(),
                    kind: "GOVERNS".to_string(),
                },
                Edge {
                    source: "pitfall:zeta".to_string(),
                    target: "sym:a".to_string(),
                    kind: "WARNS".to_string(),
                },
                Edge {
                    source: "pitfall:alpha".to_string(),
                    target: "sym:a".to_string(),
                    kind: "WARNS".to_string(),
                },
                Edge {
                    source: "doc:one".to_string(),
                    target: "a.ts".to_string(),
                    kind: "COVERS".to_string(),
                },
                Edge {
                    source: "doc:one".to_string(),
                    target: "sym:a".to_string(),
                    kind: "COVERS".to_string(),
                },
                Edge {
                    source: "rule:alpha".to_string(),
                    target: "raw-target".to_string(),
                    kind: "GOVERNS".to_string(),
                },
            ],
        )
        .with_docs(
            vec![make_doc("doc:one", "a.ts")],
            vec![make_rule("rule:zeta"), make_rule("rule:alpha")],
            vec![make_pitfall("pitfall:zeta"), make_pitfall("pitfall:alpha")],
        )
    }

    #[test]
    fn governing_rows_are_sorted_by_id_and_deduped() {
        let graph = governing_sample();
        let answer = symbol(&graph, "A.a", 5).unwrap();
        // The doc answers through both its symbol and its file COVERS edge,
        // once; the rules and pitfalls order by id and collapse the repeated
        // governing edge.
        assert_eq!(
            answer
                .docs
                .iter()
                .map(|doc| doc.id.as_str())
                .collect::<Vec<_>>(),
            vec!["doc:one"]
        );
        assert_eq!(
            answer
                .rules
                .iter()
                .map(|rule| rule.id.as_str())
                .collect::<Vec<_>>(),
            vec!["rule:alpha", "rule:zeta"]
        );
        assert_eq!(
            answer
                .pitfalls
                .iter()
                .map(|pitfall| pitfall.id.as_str())
                .collect::<Vec<_>>(),
            vec!["pitfall:alpha", "pitfall:zeta"]
        );
    }

    #[test]
    fn a_rules_target_with_no_symbol_matches_edges_literally() {
        let graph = governing_sample();
        let answer = rules(&graph, "raw-target");
        assert_eq!(answer.target, "raw-target");
        assert_eq!(answer.rules.len(), 1);
        assert_eq!(answer.rules[0].id, "rule:alpha");
        assert!(pitfalls(&graph, "raw-target").pitfalls.is_empty());
    }
}
