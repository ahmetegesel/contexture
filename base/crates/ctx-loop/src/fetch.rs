//! The fetch: one lack answered by one of today's reads, in the store contract's words. A group
//! of keys is one storage call answered whole, every key found or absent in the asked order, or
//! the group failed with the storage's exit code and its line as values; a prefix is one listing;
//! an address and the version-control state are the questions their owners answer. The loop knows
//! no module's layout: it reads keys, never a state or a part, and no fallback here names one.

use ctx_core::contract::{
    Ask, DataReadAnswer, GroupAnswer, Key, Lacked, ListAnswer, ReadFailed, SearchAnswer,
};

use crate::run::Unsupported;
use crate::store::{Fail, Store};

/// Answer one lack: the storage read for a group or a prefix, the walk for an address, and the
/// repository's branch line for the version-control question.
///
/// # Errors
///
/// Returns [`Unsupported`] for a lack this build does not answer yet.
pub fn answer(store: &Store, bin: &[u8], lack: &Lacked) -> Result<Ask, Unsupported> {
    match lack {
        Lacked::Data { call } => Ok(Ask::Data {
            call: call.clone(),
            answer: match store.data(call) {
                Ok(bytes) => DataReadAnswer::Bytes(bytes),
                Err(f) => DataReadAnswer::Failed(failed(f.rc, &f.stderr)),
            },
        }),
        Lacked::Group { keys } => Ok(answer_group(keys, |refs| {
            if refs.iter().any(|k| reserved_key(k)) {
                store.record_get_many(refs)
            } else {
                store.get_many(refs)
            }
        })),
        Lacked::Groups { .. } => Err(Unsupported::Lack),
        Lacked::Prefix { prefix } => Ok(answer_prefix(prefix, |p| {
            if reserved_key(p) {
                store.record_list(p)
            } else {
                store.list(p)
            }
        })),
        Lacked::PrefixChecked { prefix } => Ok(answer_prefix_checked(prefix, |p| {
            if reserved_key(p) {
                store.record_list(p)
            } else {
                store.list_checked(p)
            }
        })),
        Lacked::Address { address } => Ok(crate::address::answer(store, bin, address)),
        Lacked::RefFull { value } => Ok(crate::reference::answer(store, bin, value)),
        Lacked::VersionControl => Ok(Ask::VersionControl {
            branch: crate::vcs::branch(&store.root),
        }),
        Lacked::Rhythm { name } => Ok(Ask::Rhythm {
            name: name.clone(),
            answer: crate::rhythm::steps(&store.root, name),
        }),
        Lacked::RhythmInForce { name } => Ok(Ask::RhythmInForce {
            name: name.clone(),
            answer: crate::rhythm::in_force(&store.root, name.as_deref()),
        }),
        Lacked::RhythmText { name } => Ok(Ask::RhythmText {
            name: name.clone(),
            text: crate::rhythm::text(&store.root, name),
        }),
        Lacked::RhythmCatalog => Ok(Ask::RhythmCatalog {
            catalog: crate::rhythm::catalog(&store.root),
        }),
        Lacked::Descriptor => Ok(Ask::Descriptor {
            answer: crate::diagnose::call(&store.root, b"capability", &[]),
        }),
        Lacked::Health { namespace } => Ok(Ask::Health {
            namespace: namespace.clone(),
            answer: crate::diagnose::call(&store.root, b"storage.health", &[namespace]),
        }),
        Lacked::Leftovers { namespace } => Ok(Ask::Leftovers {
            namespace: namespace.clone(),
            answer: crate::diagnose::call(&store.root, b"storage.leftovers", &[namespace]),
        }),
        Lacked::Modes => Ok(Ask::Modes {
            registry: crate::diagnose::modes(&store.root),
        }),
        Lacked::StoreModes => Ok(Ask::StoreModes {
            answer: match store.modes() {
                Ok(registry) => Ok(registry),
                Err(f) => Err(failed(f.rc, &f.stderr)),
            },
        }),
        Lacked::Search { mode, limit, query } => Ok(Ask::Search {
            mode: mode.clone(),
            limit: limit.clone(),
            query: query.clone(),
            answer: match store.search_with(mode, limit.as_deref().unwrap_or(b"0"), query) {
                Ok(raw) => match ctx_storage::json::flatten(&raw) {
                    Ok(flat) => SearchAnswer::Lines(flat),
                    Err(_) => SearchAnswer::Malformed,
                },
                Err(f) => SearchAnswer::Failed(failed(f.rc, &f.stderr)),
            },
        }),
        Lacked::File { path } => Ok(Ask::File {
            path: path.clone(),
            answer: crate::file::read(&store.root, path),
        }),
        Lacked::Resolved { driver } => Ok(Ask::Resolved {
            driver: driver.clone(),
            answer: store.resolve_driver(driver),
        }),
        Lacked::MoveState => Ok(Ask::MoveState {
            answer: store.move_state(),
        }),
        Lacked::Declarations => Ok(Ask::Declarations {
            answer: store.declaration_list(),
        }),
        Lacked::DriverKeys { driver, namespace } => Ok(Ask::DriverKeys {
            driver: driver.clone(),
            namespace: namespace.clone(),
            answer: store.driver_keys(driver, namespace),
        }),
        Lacked::Scan | Lacked::Capability { .. } | Lacked::Stdin | Lacked::Fingerprint { .. } => {
            Err(Unsupported::Lack)
        }
    }
}

/// Every answer one lack takes: a set of groups answered one group a call, in order, up to and
/// with the first that fails; any other lack its one answer.
pub fn answers(store: &Store, bin: &[u8], lack: &Lacked) -> Result<Vec<Ask>, Unsupported> {
    match lack {
        Lacked::Groups { groups } => Ok(answer_groups(groups, |refs| {
            if refs.iter().any(|k| reserved_key(k)) {
                store.record_get_many(refs)
            } else {
                store.get_many(refs)
            }
        })),
        _ => answer(store, bin, lack).map(|ask| vec![ask]),
    }
}

/// Each group as its own call through `get_many`, in order, each answered as a lone group is; the
/// calls stop after the first group that fails, whose failure is the last answer.
pub fn answer_groups<G>(groups: &[Vec<Key>], get_many: G) -> Vec<Ask>
where
    G: Fn(&[&[u8]]) -> Result<Vec<Option<Vec<u8>>>, Fail>,
{
    let mut asks = Vec::new();
    for keys in groups {
        let ask = answer_group(keys, &get_many);
        let failed = matches!(
            ask,
            Ask::Group {
                answer: GroupAnswer::Failed(_),
                ..
            }
        );
        asks.push(ask);
        if failed {
            break;
        }
    }
    asks
}

/// A group of keys as today's one batched get: the values in the asked order with absence
/// recorded, or the call's exit code and line when it failed. A failed read is never read as an
/// absent key: the failure is the group's whole answer.
pub fn answer_group<G>(keys: &[Key], get_many: G) -> Ask
where
    G: Fn(&[&[u8]]) -> Result<Vec<Option<Vec<u8>>>, Fail>,
{
    let refs: Vec<&[u8]> = keys.iter().map(Key::as_bytes).collect();
    let answer = match get_many(&refs) {
        Ok(values) => GroupAnswer::Keys(values),
        Err(f) => GroupAnswer::Failed(failed(f.rc, &f.stderr)),
    };
    Ask::Group {
        keys: keys.to_vec(),
        answer,
    }
}

/// A prefix's keys as today's listing: the keys in the store's order, or the call's failure.
pub fn answer_prefix<L>(prefix: &Key, list: L) -> Ask
where
    L: Fn(&[u8]) -> Result<Vec<Vec<u8>>, Fail>,
{
    let answer = match list(prefix.as_bytes()) {
        Ok(keys) => ListAnswer::Keys(keys),
        Err(f) => ListAnswer::Failed(failed(f.rc, &f.stderr)),
    };
    Ask::Prefix {
        prefix: prefix.clone(),
        answer,
    }
}

/// A prefix's whole listing: the same one call, its answer a failure when the flattener cannot
/// read it completely, never a short list.
pub fn answer_prefix_checked<L>(prefix: &Key, list: L) -> Ask
where
    L: Fn(&[u8]) -> Result<Vec<Vec<u8>>, Fail>,
{
    let answer = match list(prefix.as_bytes()) {
        Ok(keys) => ListAnswer::Keys(keys),
        Err(f) => ListAnswer::Failed(failed(f.rc, &f.stderr)),
    };
    Ask::PrefixChecked {
        prefix: prefix.clone(),
        answer,
    }
}

/// Whether a key lies in a reserved area admitted only on the shared logic's record path.
fn reserved_key(key: &[u8]) -> bool {
    key.starts_with(b"_decl/") || key.starts_with(b"_trace/")
}

/// A failed call's read failure: the exit code it ended with and its line, as values.
fn failed(code: i32, line: &[u8]) -> ReadFailed {
    ReadFailed {
        code,
        line: line.to_vec(),
    }
}
