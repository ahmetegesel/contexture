//! The task nudge: the unit's scopes in hand read as JSON data and scored against the corpus
//! headers, the owning operational doc's setup targets forced on a setup-shaped scope, and up to
//! three pitfalls from the top three matched docs. The docs binary supplies the structured scope
//! fields and the selected docs, and this engine prints one block per scope with no printed-text
//! parse.

use std::collections::HashMap;

use crate::corpus::Item;
use crate::model::{fields, Doc};

/// One scope's structured fields read as JSON data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    /// The scope slug.
    pub slug: Vec<u8>,
    /// The objective text.
    pub objective: Vec<u8>,
    /// The refs joined for keyword matching.
    pub refs: Vec<u8>,
    /// The description, criteria, details and body text.
    pub body: Vec<u8>,
    /// The scope's status (in_hand or IN_PROGRESS when in hand).
    pub status: Vec<u8>,
}

/// One nudge run: the scopes in hand as structured data and the selected corpus docs.
pub struct Spec<'a> {
    /// The scopes, each nudged in order.
    pub scopes: &'a [Scope],
    /// The selected docs, in the store's order.
    pub docs: &'a [Item],
    /// Whether a named scope nudges whatever its status.
    pub force: bool,
}

/// One task's blocking words.
#[derive(Debug, Clone, Default)]
struct Task {
    slug: Vec<u8>,
    objective: Vec<u8>,
    refs: Vec<u8>,
    body: Vec<u8>,
    status: Vec<u8>,
}

struct Matched {
    entry: Vec<u8>,
    score: i32,
    pitfalls: Vec<Pitfall>,
}

/// One forced operational doc's setup targets.
struct Forced {
    entry: Vec<u8>,
    run: Vec<Vec<u8>>,
    build: Vec<Vec<u8>>,
    test: Vec<Vec<u8>>,
    toolchain: Vec<u8>,
}

struct Pitfall {
    id: Vec<u8>,
    summary: Vec<u8>,
}

/// Run the nudge engine over the scopes; a scope not in hand prints nothing unless forced.
#[must_use]
pub fn run(spec: &Spec<'_>) -> Vec<u8> {
    let mut out = Vec::new();
    for scope in spec.scopes {
        let in_hand = matches!(
            scope.status.as_slice(),
            b"IN_PROGRESS" | b"in_hand" | b"progress"
        );
        if !in_hand && !spec.force {
            continue;
        }
        if scope.slug.is_empty() {
            continue;
        }
        let task = Task {
            slug: scope.slug.clone(),
            objective: scope.objective.clone(),
            refs: scope.refs.clone(),
            body: scope.body.clone(),
            status: scope.status.clone(),
        };
        out.extend_from_slice(&run_one(&task, spec.docs));
    }
    out
}

fn run_one(task: &Task, docs: &[Item]) -> Vec<u8> {
    let mut keywords: Vec<Vec<u8>> = Vec::new();
    for text in [&task.slug, &task.objective, &task.refs, &task.body] {
        add_keywords(text, &mut keywords);
    }
    let setup_intent = has_setup_verbs(
        &[
            task.slug.as_slice(),
            task.objective.as_slice(),
            task.refs.as_slice(),
            task.body.as_slice(),
        ]
        .concat(),
    );
    let body_clean = clean_text(&task.body);
    let refs_clean = clean_text(&task.refs);

    let mut matched: Vec<Matched> = Vec::new();
    // the shell reads its matched_docs array after the bubble sort, so the setup blocks follow
    // the sorted match order; the map lets the output run that order while the scan collects
    let mut setup: HashMap<Vec<u8>, Forced> = HashMap::new();
    for item in docs {
        let doc = Doc::open(&item.bytes);
        let Some(header) = doc.header() else {
            continue;
        };
        let mut repo: Vec<u8> = Vec::new();
        let mut desc: Vec<u8> = Vec::new();
        let mut doc_keywords: Vec<u8> = Vec::new();
        let mut header_checked = false;
        let mut forced = false;
        let mut section: Vec<u8> = Vec::new();
        let mut run_steps: Vec<Vec<u8>> = Vec::new();
        let mut build_steps: Vec<Vec<u8>> = Vec::new();
        let mut test_steps: Vec<Vec<u8>> = Vec::new();
        let mut toolchain: Vec<u8> = Vec::new();
        let mut toolchain_indent = 0usize;
        let mut entry = Vec::new();
        let mut score = 0i32;
        let mut matched_here = false;
        let mut in_pitfalls = false;
        let mut pending_id: Vec<u8> = Vec::new();
        let mut doc_pitfalls: Vec<Pitfall> = Vec::new();
        for (i, line) in doc.lines.iter().enumerate() {
            if i == 0 {
                continue;
            }
            if line.starts_with(b"  repo:") {
                repo = first_word_field(line, b"  repo:");
                continue;
            }
            if line.starts_with(b"  description:") {
                desc = description_value(line);
                continue;
            }
            if line.starts_with(b"  keywords:") {
                doc_keywords = bracket_value(line, b"  keywords:");
                continue;
            }
            if !header_checked && starts_block(line) {
                header_checked = true;
                forced = setup_intent
                    && header.kind == b"operational"
                    && repo_in_task(&repo, &keywords, &refs_clean, &body_clean);
                score = compute_score(
                    header.slug,
                    &repo,
                    &doc_keywords,
                    &desc,
                    &keywords,
                    &refs_clean,
                    &body_clean,
                );
                if forced {
                    score += 1000;
                } else if score < 3 {
                    break;
                }
                entry.clear();
                entry.extend_from_slice(&repo);
                entry.push(b'/');
                entry.extend_from_slice(header.slug);
                matched_here = true;
            }
            if !header_checked {
                continue;
            }
            if forced {
                if line == b"@run" || line == b"@build" || line == b"@test" {
                    section = line[1..].to_vec();
                    continue;
                }
                if starts_block(line) {
                    section.clear();
                }
                if !section.is_empty() {
                    let steps = match section.as_slice() {
                        b"run" => &mut run_steps,
                        b"build" => &mut build_steps,
                        _ => &mut test_steps,
                    };
                    if let Some(step) = step_value(line) {
                        steps.push(step);
                    } else if contains_any_ci(line, &[b"engines", b"packagemanager", b"nvmrc"]) {
                        let indent = leading_spaces(line);
                        let mut text = trim_start(line).to_vec();
                        if let Some(rest) = text.strip_prefix(b"detail: ") {
                            text = rest.to_vec();
                            if text.first() == Some(&b'"')
                                && text.last() == Some(&b'"')
                                && text.len() >= 2
                            {
                                text = text[1..text.len() - 1].to_vec();
                            }
                        }
                        collapse_spaces(&mut text);
                        trim_end(&mut text);
                        if !text.is_empty() && (toolchain.is_empty() || indent > toolchain_indent) {
                            toolchain = text;
                            toolchain_indent = indent;
                        }
                    }
                }
            }
            if line.starts_with(b"@pitfalls") {
                in_pitfalls = true;
                continue;
            }
            if starts_block(line) && !line.starts_with(b"@pitfalls") && in_pitfalls {
                break;
            }
            if in_pitfalls {
                if let Some(id) = pitfall_id(line) {
                    pending_id = id;
                } else if let Some(summary) = pitfall_summary(line) {
                    if !pending_id.is_empty() {
                        doc_pitfalls.push(Pitfall {
                            id: pending_id.clone(),
                            summary,
                        });
                        pending_id.clear();
                    }
                }
            }
        }
        if matched_here {
            let entry = entry;
            matched.push(Matched {
                entry: entry.clone(),
                score,
                pitfalls: doc_pitfalls,
            });
            if forced {
                setup.insert(
                    entry.clone(),
                    Forced {
                        entry,
                        run: run_steps,
                        build: build_steps,
                        test: test_steps,
                        toolchain,
                    },
                );
            }
        }
    }

    // the shell's bubble sort: the higher score first, ties staying in corpus order
    let mut order: Vec<usize> = (0..matched.len()).collect();
    let mut i = 0;
    while i < order.len() {
        let mut j = i + 1;
        while j < order.len() {
            if matched[order[j]].score > matched[order[i]].score {
                order.swap(i, j);
            }
            j += 1;
        }
        i += 1;
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"[CONTEXT NUDGE: Scope '");
    out.extend_from_slice(&task.slug);
    out.extend_from_slice(b"']\n");
    if matched.is_empty() {
        out.extend_from_slice(b"Matched Docs: none\n");
    } else {
        let limit = matched.len().min(3);
        out.extend_from_slice(b"Matched Docs: ");
        for (k, &at) in order.iter().take(limit).enumerate() {
            if k > 0 {
                out.extend_from_slice(b", ");
            }
            out.extend_from_slice(&matched[at].entry);
        }
        out.push(b'\n');
    }
    if setup_intent {
        for &at in &order {
            let Some(forced) = setup.get(matched[at].entry.as_slice()) else {
                continue;
            };
            let total = forced.run.len() + forced.build.len() + forced.test.len();
            if total == 0 && forced.toolchain.is_empty() {
                continue;
            }
            out.extend_from_slice(b"Setup (");
            out.extend_from_slice(&forced.entry);
            out.extend_from_slice(b"):\n");
            for (name, steps) in [
                (b"run".as_slice(), &forced.run),
                (b"build".as_slice(), &forced.build),
                (b"test".as_slice(), &forced.test),
            ] {
                if steps.is_empty() {
                    continue;
                }
                out.extend_from_slice(b"  ");
                out.extend_from_slice(name);
                out.extend_from_slice(b": ");
                join_into(&mut out, steps, b"; ");
                out.push(b'\n');
            }
            if !forced.toolchain.is_empty() {
                out.extend_from_slice(b"  toolchain: ");
                out.extend_from_slice(&forced.toolchain);
                out.push(b'\n');
            }
        }
    }
    // the pitfalls of the top three matched docs, at most three in all
    let mut shown: Vec<&Pitfall> = Vec::new();
    for &at in order.iter().take(3) {
        for pitfall in &matched[at].pitfalls {
            if shown.len() >= 3 {
                break;
            }
            shown.push(pitfall);
        }
    }
    if shown.is_empty() {
        out.extend_from_slice(b"Pitfalls: none\n");
    } else {
        out.extend_from_slice(b"Pitfalls: ");
        for (k, pitfall) in shown.iter().enumerate() {
            if k > 0 {
                out.extend_from_slice(b"; ");
            }
            out.extend_from_slice(&pitfall.id);
            out.extend_from_slice(b": ");
            out.extend_from_slice(&pitfall.summary);
        }
        out.push(b'\n');
    }
    out
}

fn join_into(out: &mut Vec<u8>, parts: &[Vec<u8>], sep: &[u8]) {
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(sep);
        }
        out.extend_from_slice(part);
    }
}

/// Parse a backlog markdown block's tasks into scopes, for the backlog-file form and tests.
#[must_use]
pub fn scopes_from_backlog(bytes: &[u8], force: bool) -> Vec<Scope> {
    let mut out = Vec::new();
    let mut current: Option<Task> = None;
    let push = |task: Task, out: &mut Vec<Scope>| {
        if !task.slug.is_empty() && (force || task.status == b"IN_PROGRESS") {
            out.push(Scope {
                slug: task.slug,
                objective: task.objective,
                refs: task.refs,
                body: task.body,
                status: task.status,
            });
        }
    };
    for line in Doc::open(bytes).lines {
        let words = fields(&line);
        let first = words.first().copied().unwrap_or_default();
        if first == b"@task" {
            if let Some(prev) = current.take() {
                push(prev, &mut out);
            }
            current = Some(Task {
                slug: words.get(1).map_or_else(Vec::new, |w| w.to_vec()),
                ..Task::default()
            });
            continue;
        }
        let Some(task) = current.as_mut() else {
            continue;
        };
        if first == b"STATUS:" {
            task.status = words.get(1).map_or_else(Vec::new, |w| w.to_vec());
            continue;
        }
        if first == b"OBJECTIVE:" {
            task.objective = objective_value(&line);
            continue;
        }
        if first == b"REFS:" {
            task.refs = bracket_value(&line, b"REFS:");
            continue;
        }
        task.body.push(b' ');
        task.body.extend_from_slice(&line);
    }
    if let Some(last) = current {
        push(last, &mut out);
    }
    out
}

#[cfg(test)]
fn active_task(bytes: &[u8], force: bool) -> Option<Task> {
    let mut active: Option<Task> = None;
    let mut current = Task::default();
    for line in Doc::open(bytes).lines {
        let words = fields(&line);
        let first = words.first().copied().unwrap_or_default();
        if first == b"@task" {
            if current.status == b"IN_PROGRESS" && active.is_none() {
                active = Some(current.clone());
            }
            current = Task {
                slug: words.get(1).map_or_else(Vec::new, |w| w.to_vec()),
                ..Task::default()
            };
            continue;
        }
        if first == b"STATUS:" {
            current.status = words.get(1).map_or_else(Vec::new, |w| w.to_vec());
            continue;
        }
        if first == b"OBJECTIVE:" {
            current.objective = objective_value(&line);
            continue;
        }
        if first == b"REFS:" {
            current.refs = bracket_value(&line, b"REFS:");
            continue;
        }
        current.body.push(b' ');
        current.body.extend_from_slice(&line);
    }
    if active.is_none() && (force || current.status == b"IN_PROGRESS") {
        active = Some(current);
    }
    active.filter(|task| !task.slug.is_empty())
}

fn objective_value(line: &[u8]) -> Vec<u8> {
    let rest = line.strip_prefix(b"OBJECTIVE:").unwrap_or(line);
    let rest = trim_start(rest);
    let rest = rest.strip_prefix(b"\"").unwrap_or(rest);
    let mut value = rest.to_vec();
    if let Some(at) = value.iter().rposition(|&b| b == b'"') {
        if value[at + 1..].iter().all(|&b| b == b' ') {
            value.truncate(at);
        }
    }
    value
}

fn bracket_value(line: &[u8], marker: &[u8]) -> Vec<u8> {
    let rest = line.strip_prefix(marker).unwrap_or(line);
    let rest = trim_start(rest);
    let rest = rest.strip_prefix(b"[").unwrap_or(rest);
    let mut value = rest.to_vec();
    if let Some(at) = value.iter().rposition(|&b| b == b']') {
        if value[at + 1..].iter().all(|&b| b == b' ') {
            value.truncate(at);
        }
    }
    value
}

fn first_word_field(line: &[u8], marker: &[u8]) -> Vec<u8> {
    let rest = trim_start(line.strip_prefix(marker).unwrap_or(line));
    rest.split(|&b| b == b' ' || b == b'\t')
        .find(|word| !word.is_empty())
        .map_or_else(Vec::new, <[u8]>::to_vec)
}

fn description_value(line: &[u8]) -> Vec<u8> {
    let rest = line.strip_prefix(b"  description:").unwrap_or(line);
    let rest = trim_start(rest);
    let rest = rest.strip_prefix(b"\"").unwrap_or(rest);
    let mut value = rest.to_vec();
    if let Some(at) = value.iter().rposition(|&b| b == b'"') {
        if value[at + 1..].iter().all(|&b| b == b' ') {
            value.truncate(at);
        }
    }
    value
}

fn starts_block(line: &[u8]) -> bool {
    line.len() >= 2 && line[0] == b'@' && (line[1].is_ascii_lowercase() || line[1] == b'_')
}

fn step_value(line: &[u8]) -> Option<Vec<u8>> {
    let rest = line.strip_prefix(b"  - step:")?;
    let rest = trim_start(rest);
    let rest = rest.strip_prefix(b"\"").unwrap_or(rest);
    let mut value = rest.to_vec();
    if let Some(at) = value.iter().rposition(|&b| b == b'"') {
        if value[at + 1..].iter().all(|&b| b == b' ') {
            value.truncate(at);
        }
    }
    Some(value)
}

fn pitfall_id(line: &[u8]) -> Option<Vec<u8>> {
    if !line.starts_with(b"  - id:") {
        return None;
    }
    let words = fields(line);
    words.get(2).map(|w| w.to_vec())
}

fn pitfall_summary(line: &[u8]) -> Option<Vec<u8>> {
    let rest = line.strip_prefix(b"    summary:")?;
    let mut value = trim_start(rest).to_vec();
    value.retain(|&b| b != b'"');
    Some(value)
}

fn contains_any_ci(line: &[u8], needles: &[&[u8]]) -> bool {
    let lower: Vec<u8> = line.iter().map(|b| b.to_ascii_lowercase()).collect();
    needles
        .iter()
        .any(|needle| lower.windows(needle.len()).any(|w| w == *needle))
}

fn leading_spaces(line: &[u8]) -> usize {
    line.iter().take_while(|&&b| b == b' ').count()
}

fn trim_start(line: &[u8]) -> &[u8] {
    let start = line
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(line.len());
    &line[start..]
}

fn trim_end(line: &mut Vec<u8>) {
    while line.last().is_some_and(|b| b.is_ascii_whitespace()) {
        line.pop();
    }
}

fn collapse_spaces(line: &mut Vec<u8>) {
    let mut out = Vec::with_capacity(line.len());
    let mut spaces = false;
    for &b in line.iter() {
        if b == b' ' {
            if !spaces {
                out.push(b);
            }
            spaces = true;
        } else {
            out.push(b);
            spaces = false;
        }
    }
    *line = out;
}

/// The engine's `clean_text`: lower-case ASCII, every other byte but `a-z0-9_.-` a space.
fn clean_text(text: &[u8]) -> Vec<u8> {
    text.iter()
        .map(|&b| {
            let lower = b.to_ascii_lowercase();
            if lower.is_ascii_lowercase()
                || lower.is_ascii_digit()
                || matches!(lower, b'_' | b'.' | b'-')
            {
                lower
            } else {
                b' '
            }
        })
        .collect()
}

/// The engine's stop words.
fn stop_word(word: &[u8]) -> bool {
    matches!(
        word,
        b"the"
            | b"and"
            | b"for"
            | b"with"
            | b"that"
            | b"this"
            | b"from"
            | b"into"
            | b"task"
            | b"status"
            | b"refs"
            | b"done"
            | b"todo"
            | b"progress"
            | b"objective"
            | b"description"
            | b"details"
            | b"acceptance"
            | b"criteria"
            | b"implementation"
            | b"develop"
            | b"prototype"
            | b"scripts"
            | b"using"
    )
}

fn add_keywords(text: &[u8], out: &mut Vec<Vec<u8>>) {
    for word in clean_text(text).split(|&b| b == b' ') {
        let mut word = word;
        while word
            .first()
            .is_some_and(|&b| matches!(b, b'-' | b'_' | b'.'))
        {
            word = &word[1..];
        }
        while word
            .last()
            .is_some_and(|&b| matches!(b, b'-' | b'_' | b'.'))
        {
            word = &word[..word.len() - 1];
        }
        if word.len() >= 3 && !stop_word(word) && !out.iter().any(|w| w == word) {
            out.push(word.to_vec());
        }
    }
}

fn has_setup_verbs(text: &[u8]) -> bool {
    clean_text(text).split(|&b| b == b' ').any(|word| {
        [
            b"install".as_slice(),
            b"run",
            b"build",
            b"test",
            b"env",
            b"toolchain",
        ]
        .iter()
        .any(|prefix| word.starts_with(prefix))
    })
}

fn repo_in_task(repo: &[u8], keywords: &[Vec<u8>], refs_clean: &[u8], body_clean: &[u8]) -> bool {
    if repo.is_empty() {
        return false;
    }
    let lower = repo
        .iter()
        .map(|b| b.to_ascii_lowercase())
        .collect::<Vec<u8>>();
    keywords.contains(&lower)
        || contains_bytes(refs_clean, &lower)
        || contains_bytes(body_clean, &lower)
}

fn compute_score(
    slug: &[u8],
    repo: &[u8],
    doc_keywords: &[u8],
    desc: &[u8],
    keywords: &[Vec<u8>],
    refs_clean: &[u8],
    body_clean: &[u8],
) -> i32 {
    if slug.is_empty() || repo.is_empty() {
        return 0;
    }
    let slug_lower = slug
        .iter()
        .map(|b| b.to_ascii_lowercase())
        .collect::<Vec<u8>>();
    let repo_lower = repo
        .iter()
        .map(|b| b.to_ascii_lowercase())
        .collect::<Vec<u8>>();
    let mut score = 0;
    if keywords.contains(&slug_lower) || contains_bytes(refs_clean, &slug_lower) {
        score += 10;
    }
    if keywords.contains(&repo_lower) || contains_bytes(body_clean, &repo_lower) {
        score += 5;
    }
    for word in clean_text(doc_keywords).split(|&b| b == b' ') {
        if keywords.iter().any(|w| w.as_slice() == word) {
            score += 3;
        }
    }
    for word in clean_text(desc).split(|&b| b == b' ') {
        if keywords.iter().any(|w| w.as_slice() == word) {
            score += 1;
        }
    }
    score
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: &str, text: &str) -> Item {
        Item {
            key: key.as_bytes().to_vec(),
            bytes: text.as_bytes().to_vec(),
        }
    }

    #[test]
    fn the_first_in_progress_task_wins_and_the_force_takes_a_named_done_one() {
        let block = b"@task one\n  STATUS: DONE\n  OBJECTIVE: \"Tidy the notes\"\n@task two\n  STATUS: IN_PROGRESS\n  OBJECTIVE: \"Install and run\"\n";
        let task = active_task(block, false).expect("active");
        assert_eq!(task.slug, b"two");
        assert_eq!(active_task(block, true).expect("forced").slug, b"two");
        let done = b"@task three\n  STATUS: DONE\n  OBJECTIVE: \"Tidy\"\n";
        assert!(active_task(done, false).is_none());
        assert_eq!(active_task(done, true).expect("forced").slug, b"three");
    }

    #[test]
    fn a_setup_task_forces_its_operational_doc_and_its_steps() {
        let docs = vec![item(
            "demo/operational",
            "@doc operational operational\n  repo: demo\n  description: \"Run it\"\n@run\n  - step: \"Install it\"\n@test\n  - step: \"Run the suite\"\n",
        )];
        let scopes = scopes_from_backlog(
            b"@task setup\n  STATUS: IN_PROGRESS\n  OBJECTIVE: \"Install and run the demo\"\n",
            false,
        );
        let out = run(&Spec {
            scopes: &scopes,
            docs: &docs,
            force: false,
        });
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("Matched Docs: demo/operational"), "{text}");
        assert!(text.contains("Setup (demo/operational):"), "{text}");
        assert!(text.contains("  run: Install it"), "{text}");
        assert!(text.contains("  test: Run the suite"), "{text}");
    }

    #[test]
    fn a_setup_block_follows_the_sorted_match_order_not_the_corpus_order() {
        // the shell reads its matched_docs array after the bubble sort, so two forced
        // operational docs print in score order even when the corpus lists them the other way
        let docs = vec![
            item(
                "demo-a/beta",
                "@doc operational beta\n  repo: demo-a\n  description: \"A\"\n  keywords: [run]\n@run\n  - step: \"A step\"\n",
            ),
            item(
                "demo-b/alpha",
                "@doc operational alpha\n  repo: demo-b\n  description: \"B\"\n  keywords: [install]\n@run\n  - step: \"B step\"\n",
            ),
        ];
        let scopes = scopes_from_backlog(
            b"@task two\n  STATUS: IN_PROGRESS\n  OBJECTIVE: \"Install and run alpha on demo-a and demo-b\"\n",
            false,
        );
        let out = run(&Spec {
            scopes: &scopes,
            docs: &docs,
            force: false,
        });
        let text = String::from_utf8_lossy(&out);
        let high = text.find("Setup (demo-b/alpha)").expect("the higher score");
        let low = text.find("Setup (demo-a/beta)").expect("the lower score");
        assert!(high < low, "{text}");
    }

    #[test]
    fn a_task_naming_nothing_the_corpus_owns_matches_none() {
        let docs = vec![item(
            "demo/order-flow",
            "@doc capability order-flow\n  repo: demo\n  description: \"Orders\"\n  keywords: [orders]\n",
        )];
        let scopes = scopes_from_backlog(
            b"@task tidy\n  STATUS: IN_PROGRESS\n  OBJECTIVE: \"Tidy the meeting notes\"\n",
            true,
        );
        let out = run(&Spec {
            scopes: &scopes,
            docs: &docs,
            force: true,
        });
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("Matched Docs: none"), "{text}");
        assert!(!text.contains("order-flow"), "{text}");
    }
}
