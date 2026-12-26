//! The store module's read verbs decided from the data handed in: the declaration the app read at
//! its edge, the container's state, its retired ids, its field lines, the list's filter shape, and
//! the search's mode and live narrowing. The app keeps the declaration's grammar and its refusal
//! words, the record's effective form and its filters' matching, and every line it prints; this
//! module reads only the bytes it is handed, asks the shared loop for the store's keys and rows,
//! and answers raw records or typed rows. Nothing here reads a file, the clock, the environment, or
//! a stream, and nothing starts a program.

use crate::contract::{
    Answer, Bytes, Code, Data, Decision, Fetched, Function, GroupAnswer, Key, Lacked, Landing,
    ListAnswer, Plan, ReadCall, ReadFailed, Refusal, RefusalKind, SearchAnswer, StoreRow,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};
use crate::job::{StoreGet, StoreList, StoreSearch};
use crate::store_text::Record;
use crate::text::unescape_keep;

const CONTAINERS: &[u8] = b"containers";

fn refused(function: Function, code: Code, kind: RefusalKind) -> Decision {
    Decision::refused(Refusal::new(function, code, kind))
}

/// A read the storage failed, the call's word and its line carried as values.
fn unreadable(function: Function, call: ReadCall, failed: ReadFailed) -> Decision {
    Decision::refused(Refusal::unreadable(function, call, failed))
}

/// One line field's values as the declaration record stores them: the record read with the
/// store grammar, its value back with the store's own escape. An unreadable declaration is
/// passed over here, since the app reads the declaration whole before it hands it in.
fn line_values(record: &[u8], name: &[u8]) -> Vec<Bytes> {
    crate::store_text::parse(record)
        .map(|rec: Record| rec.values(name))
        .unwrap_or_default()
}

/// Whether one declaration record carries the dropped state.
fn dropped(record: &[u8]) -> bool {
    line_values(record, b"state")
        .first()
        .is_some_and(|v| v.as_slice() == b"dropped")
}

/// Whether the declaration retired this id, whatever its case.
fn retired(record: &[u8], id: &[u8]) -> bool {
    let want = id.to_ascii_lowercase();
    line_values(record, b"retired")
        .iter()
        .any(|v| v.to_ascii_lowercase() == want)
}

/// Whether a declaration the app handed is a migrated `_decl/<name>` declaration record: its
/// shape carries the module line an old `containers/<name>` declaration never has.
fn migrated_decl(declaration: &[u8]) -> bool {
    crate::store_text::parse(declaration)
        .map(|rec: Record| rec.field(b"module").is_some())
        .unwrap_or(false)
}

fn removal_key(container: &[u8], id: &[u8]) -> Key {
    Key::new(join(&[b"_trace/", container, b"/", id, b"/removed"]))
}

/// A container's live state, as the read verbs read it: the app's declaration, absent when the
/// container has none, dropped when its state says so.
fn live(function: Function, container: &[u8], declaration: &Option<Bytes>) -> Result<(), Decision> {
    let Some(decl) = declaration else {
        return Err(refused(
            function,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::StoreContainerAbsent {
                container: container.to_vec(),
            },
        ));
    };
    if dropped(decl) {
        return Err(refused(
            function,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::StoreContainerDropped {
                container: container.to_vec(),
            },
        ));
    }
    Ok(())
}

fn record_key(container: &[u8], id: &[u8]) -> Key {
    Key::new(join(&[container, b"/", id]))
}

fn container_prefix(container: &[u8]) -> Key {
    Key::new(join(&[container, b"/"]))
}

pub(crate) fn join(parts: &[&[u8]]) -> Bytes {
    let mut out = Vec::new();
    for p in parts {
        out.extend_from_slice(p);
    }
    out
}

// ---------------------------------------------------------------- get

/// store get: the declaration's own read, or the container's state, the id's shape, the record's
/// read, and the retired id when the record is absent.
pub fn decide_store_get(job: &StoreGet, data: &Data) -> Decision {
    let function = Function::StoreGet;
    if job.container == CONTAINERS {
        if job.declaration.is_none() {
            return refused(
                function,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::StoreContainerAbsent {
                    container: job.id.clone(),
                },
            );
        }
        return Decision::Planned(Plan::read());
    }
    if let Err(d) = live(function, &job.container, &job.declaration) {
        return d;
    }
    if !job.id.is_empty() && !crate::contract::ident_valid(&job.id) {
        return refused(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::StoreMalformedId { id: job.id.clone() },
        );
    }
    let keys = vec![record_key(&job.container, &job.id)];
    match data.group(&keys) {
        None => Decision::Lacked(Lacked::Group { keys }),
        Some(GroupAnswer::Failed(f)) => unreadable(function, ReadCall::StoreGet, f.clone()),
        Some(GroupAnswer::Keys(values)) => {
            if values.first().and_then(|v| v.as_ref()).is_some() {
                return Decision::Planned(Plan::read());
            }
            let decl = job.declaration.as_deref().unwrap_or_default();
            if retired(decl, &job.id) {
                return refused(
                    function,
                    ERR_ENTITY_NOT_FOUND,
                    RefusalKind::StoreRecordRetired {
                        container: job.container.clone(),
                        id: job.id.clone(),
                    },
                );
            }
            if migrated_decl(decl) {
                let rk = removal_key(&job.container, &job.id);
                let keys = vec![rk.clone()];
                match data.group(&keys) {
                    None => return Decision::Lacked(Lacked::Group { keys }),
                    Some(GroupAnswer::Failed(f)) => {
                        return unreadable(function, ReadCall::StoreGet, f.clone());
                    }
                    Some(GroupAnswer::Keys(values)) => {
                        if values.first().and_then(|v| v.as_ref()).is_some() {
                            return refused(
                                function,
                                ERR_ENTITY_NOT_FOUND,
                                RefusalKind::StoreRecordRetired {
                                    container: job.container.clone(),
                                    id: job.id.clone(),
                                },
                            );
                        }
                    }
                }
            }
            refused(
                function,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::StoreRecordMissing {
                    container: job.container.clone(),
                    id: job.id.clone(),
                },
            )
        }
    }
}

/// store get's answer: the declaration the app handed, or the record the one read answered.
pub fn answer_store_get(
    job: &StoreGet,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    if job.container == CONTAINERS {
        return Some(Answer::StoreGot {
            container: job.container.clone(),
            id: job.id.clone(),
            record: job.declaration.clone()?,
        });
    }
    let key = record_key(&job.container, &job.id);
    match data.value(&key)? {
        Fetched::Value(v) => Some(Answer::StoreGot {
            container: job.container.clone(),
            id: job.id.clone(),
            record: v.to_vec(),
        }),
        Fetched::Absent => None,
    }
}

// ---------------------------------------------------------------- list

/// The list's filter shape checks in today's order: an empty value, then the ref list's pass,
/// then the declaration's field lines (undeclared, block, one-of set).
fn filters_check(
    function: Function,
    container: &[u8],
    field_lines: &[Bytes],
    filters: &[(Bytes, Bytes)],
) -> Option<Decision> {
    for (f, v) in filters {
        if v.is_empty() {
            return Some(refused(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreFilterEmpty { field: f.clone() },
            ));
        }
        if f.as_slice() == b"ref" {
            continue;
        }
        let Some(line) = field_lines
            .iter()
            .find(|line| line.split(|&c| c == b':').next() == Some(f.as_slice()))
        else {
            return Some(refused(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreFilterUndeclared {
                    field: f.clone(),
                    container: container.to_vec(),
                },
            ));
        };
        let rest = match line.iter().position(|&c| c == b':') {
            Some(p) => &line[p + 1..],
            None => &[],
        };
        let words: Vec<&[u8]> = rest
            .split(|&c| c == b' ')
            .filter(|w| !w.is_empty())
            .collect();
        if words.get(1).is_some_and(|w| *w == b"block") {
            return Some(refused(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreFilterBlock { field: f.clone() },
            ));
        }
        let text = String::from_utf8_lossy(rest).into_owned();
        if let Some(p) = text.find(" one-of ") {
            let tail = &text[p + 8..];
            let set = match tail.find(" default") {
                Some(q) if tail.as_bytes().get(q + 8) == Some(&b' ') => &tail[..q],
                _ => tail,
            };
            if !set.split('|').any(|x| x.as_bytes() == v.as_slice()) {
                return Some(refused(
                    function,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::StoreFilterSet {
                        field: f.clone(),
                        value: v.clone(),
                        set: set.as_bytes().to_vec(),
                    },
                ));
            }
        }
    }
    None
}

/// store list: the container's state and filter shape, then the prefix's whole listing and one
/// group of its records; `containers` lists the declarations with no state or filter check.
pub fn decide_store_list(job: &StoreList, data: &Data) -> Decision {
    let function = Function::StoreList;
    if job.container != CONTAINERS {
        if let Err(d) = live(function, &job.container, &job.declaration) {
            return d;
        }
        let decl = job.declaration.as_deref().unwrap_or_default();
        let field_lines = line_values(decl, b"fields");
        if let Some(d) = filters_check(function, &job.container, &field_lines, &job.filters) {
            return d;
        }
    }
    let prefix = container_prefix(&job.container);
    match data.prefix_checked(&prefix) {
        None => Decision::Lacked(Lacked::PrefixChecked { prefix }),
        Some(ListAnswer::Failed(f)) => unreadable(function, ReadCall::StoreList, f.clone()),
        Some(ListAnswer::Keys(listed)) => {
            let keys: Vec<Key> = listed.iter().cloned().map(Key::new).collect();
            match data.group(&keys) {
                None => Decision::Lacked(Lacked::Group { keys }),
                Some(GroupAnswer::Failed(f)) => unreadable(function, ReadCall::StoreGet, f.clone()),
                Some(GroupAnswer::Keys(_)) => Decision::Planned(Plan::read()),
            }
        }
    }
}

/// store list's answer: the listing's keys and their values, raw, for the app's effective form,
/// matching, and lines.
pub fn answer_store_list(
    job: &StoreList,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let prefix = container_prefix(&job.container);
    let listed = match data.prefix_checked(&prefix)? {
        ListAnswer::Keys(keys) => keys.clone(),
        ListAnswer::Failed(_) => return None,
    };
    let keys: Vec<Key> = listed.iter().cloned().map(Key::new).collect();
    let values = match data.group(&keys)? {
        GroupAnswer::Keys(values) => values.clone(),
        GroupAnswer::Failed(_) => return None,
    };
    if job.container == CONTAINERS {
        Some(Answer::StoreContainers {
            keys: listed,
            values,
        })
    } else {
        Some(Answer::StoreListed {
            container: job.container.clone(),
            keys: listed,
            values,
        })
    }
}

// ---------------------------------------------------------------- search

/// The mode names the registry declares, one name per line before its tab and description.
fn mode_names(registry: &[u8]) -> Vec<Bytes> {
    registry
        .split(|&c| c == b'\n')
        .filter(|l| !l.is_empty())
        .map(|l| l.split(|&c| c == b'\t').next().unwrap_or_default().to_vec())
        .collect()
}

/// The live containers the declarations name, in the listing's order: every name whose state is
/// not dropped, an absent or unreadable declaration reading live as today's parse read it.
fn live_names(keys: &[Bytes], values: &[Option<Bytes>]) -> Vec<Bytes> {
    let mut live = Vec::new();
    for (i, k) in keys.iter().enumerate() {
        let raw = values.get(i).cloned().flatten().unwrap_or_default();
        if !dropped(&raw) {
            live.push(k.strip_prefix(b"containers/").unwrap_or(k).to_vec());
        }
    }
    live
}

/// The containers a search keeps: the live names, then the two narrowing words in today's order.
fn allow_for(job: &StoreSearch, live: &[Bytes]) -> Result<Vec<Bytes>, Decision> {
    let function = Function::StoreSearch;
    let mut allow: Vec<Bytes> = live.to_vec();
    for narrow in [&job.container, &job.etype] {
        if narrow.is_empty() {
            continue;
        }
        if !live.iter().any(|l| l == narrow) {
            if job.fanout {
                allow.clear();
                continue;
            }
            if narrow == &job.container {
                return Err(refused(
                    function,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::StoreNoLiveContainer {
                        container: narrow.clone(),
                        live: live.to_vec(),
                    },
                ));
            }
            return Err(refused(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreNoLiveType {
                    etype: narrow.clone(),
                    live: live.to_vec(),
                },
            ));
        }
        if allow.iter().any(|l| l == narrow) {
            allow = vec![narrow.clone()];
        } else {
            allow.clear();
        }
    }
    Ok(allow)
}

/// store search: the store's own mode registry and its check, then the declarations' listing and
/// one group of them, the live names and the two narrowing words, then the one search call when
/// some container survives the narrowing.
pub fn decide_store_search(job: &StoreSearch, data: &Data) -> Decision {
    let function = Function::StoreSearch;
    let registry = match data.store_modes() {
        None => return Decision::Lacked(Lacked::StoreModes),
        Some(Err(f)) => return unreadable(function, ReadCall::StoreSearch, f.clone()),
        Some(Ok(registry)) => registry.clone(),
    };
    let names = mode_names(&registry);
    if !names.iter().any(|n| n == &job.mode) && !job.fanout {
        return refused(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::StoreModeCannot {
                mode: job.mode.clone(),
                names,
            },
        );
    }
    let prefix = Key::new(b"containers/".to_vec());
    let listed = match data.prefix_checked(&prefix) {
        None => return Decision::Lacked(Lacked::PrefixChecked { prefix }),
        Some(ListAnswer::Failed(f)) => return unreadable(function, ReadCall::StoreList, f.clone()),
        Some(ListAnswer::Keys(keys)) => keys.clone(),
    };
    let keys: Vec<Key> = listed.iter().cloned().map(Key::new).collect();
    let values = match data.group(&keys) {
        None => return Decision::Lacked(Lacked::Group { keys }),
        Some(GroupAnswer::Failed(f)) => return unreadable(function, ReadCall::StoreGet, f.clone()),
        Some(GroupAnswer::Keys(values)) => values.clone(),
    };
    let mut live = live_names(&listed, &values);
    for name in &job.migrated_live {
        if !live.iter().any(|n| n == name) {
            live.push(name.clone());
        }
    }
    let allow = match allow_for(job, &live) {
        Ok(allow) => allow,
        Err(d) => return d,
    };
    if allow.is_empty() {
        return Decision::Planned(Plan::read());
    }
    match data.search() {
        None => Decision::Lacked(Lacked::Search {
            mode: b"exact".to_vec(),
            limit: Some(b"0".to_vec()),
            query: job.query.clone(),
        }),
        Some(SearchAnswer::Failed(f)) => unreadable(function, ReadCall::StoreSearch, f.clone()),
        Some(SearchAnswer::Malformed) => refused(
            function,
            crate::contract::ERR_STORAGE_READ,
            RefusalKind::StoreSearchMalformed,
        ),
        Some(SearchAnswer::Lines(_)) => Decision::Planned(Plan::read()),
    }
}

/// The typed rows a flattened search answer holds, in the driver's order, filtered to the allowed
/// containers: each result's key and snippet, one leading space of the snippet dropped.
fn rows(flat: &[u8], allow: &[Bytes]) -> Vec<StoreRow> {
    let mut found: Vec<(Bytes, Bytes)> = Vec::new();
    let mut key: Bytes = Vec::new();
    let mut snip: Bytes = Vec::new();
    let mut have = false;
    for line in flat.split(|&c| c == b'\n') {
        let Some(eq) = line.iter().position(|&c| c == b'=') else {
            continue;
        };
        let path = &line[..eq];
        let value = unescape_keep(&line[eq + 1..]);
        let Some(rest) = path.strip_prefix(b"results.") else {
            continue;
        };
        let Some(dot) = rest.iter().position(|&c| c == b'.') else {
            continue;
        };
        if rest[..dot].iter().any(|c| !c.is_ascii_digit()) {
            continue;
        }
        match &rest[dot + 1..] {
            b"key" => {
                if have {
                    push_row(&mut found, &key, &snip, allow);
                }
                key = value;
                snip.clear();
                have = true;
            }
            b"snippet" => {
                snip = value
                    .strip_prefix(b" ")
                    .map(<[u8]>::to_vec)
                    .unwrap_or(value);
            }
            _ => {}
        }
    }
    if have {
        push_row(&mut found, &key, &snip, allow);
    }
    found
        .into_iter()
        .map(|(key, snippet)| {
            let (container, id) = split_key(&key);
            StoreRow {
                container: container.to_vec(),
                id: id.to_vec(),
                snippet,
            }
        })
        .collect()
}

fn push_row(found: &mut Vec<(Bytes, Bytes)>, key: &[u8], snip: &[u8], allow: &[Bytes]) {
    let (container, _) = split_key(key);
    if !allow.iter().any(|a| a.as_slice() == container) {
        return;
    }
    found.push((key.to_vec(), snip.to_vec()));
}

fn split_key(key: &[u8]) -> (&[u8], &[u8]) {
    match key.iter().position(|&c| c == b'/') {
        Some(p) => (&key[..p], &key[p + 1..]),
        None => (key, b""),
    }
}

/// store search's answer: every matching row the driver answered, before the app's limit, or
/// none when the narrowing left no live container to search.
pub fn answer_store_search(
    job: &StoreSearch,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let registry = match data.store_modes()? {
        Ok(registry) => registry.clone(),
        Err(_) => return None,
    };
    let names = mode_names(&registry);
    if !names.iter().any(|n| n == &job.mode) && !job.fanout {
        return None;
    }
    let prefix = Key::new(b"containers/".to_vec());
    let listed = match data.prefix_checked(&prefix)? {
        ListAnswer::Keys(keys) => keys.clone(),
        ListAnswer::Failed(_) => return None,
    };
    let keys: Vec<Key> = listed.iter().cloned().map(Key::new).collect();
    let values = match data.group(&keys)? {
        GroupAnswer::Keys(values) => values.clone(),
        GroupAnswer::Failed(_) => return None,
    };
    let mut live = live_names(&listed, &values);
    for name in &job.migrated_live {
        if !live.iter().any(|n| n == name) {
            live.push(name.clone());
        }
    }
    let allow = allow_for(job, &live).ok()?;
    if allow.is_empty() {
        return Some(Answer::StoreSearched { rows: Vec::new() });
    }
    let flat = match data.search()? {
        SearchAnswer::Lines(flat) => flat.clone(),
        SearchAnswer::Malformed | SearchAnswer::Failed(_) => return None,
    };
    Some(Answer::StoreSearched {
        rows: rows(&flat, &allow),
    })
}

#[cfg(test)]
mod tests {
    use super::{dropped, line_values, retired};

    fn declaration() -> Vec<u8> {
        b"description: \"ideas\"\nminting: \"given\"\nfields: \"status: optional line one-of OPEN|PICKED default OPEN\"\nretired: \"gone\"\nstate: \"dropped\"\n".to_vec()
    }

    #[test]
    fn a_declarations_lines_read_their_values_back() {
        let d = declaration();
        assert!(dropped(&d));
        assert!(retired(&d, b"GONE"));
        assert!(!retired(&d, b"kept"));
        assert_eq!(
            line_values(&d, b"fields"),
            vec![b"status: optional line one-of OPEN|PICKED default OPEN".to_vec()]
        );
        assert_eq!(line_values(&d, b"missing"), Vec::<Vec<u8>>::new());
    }
}
