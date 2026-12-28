//! `ctx docs read <repo> <slug> | docs/<repo>/<slug>.md [--hash]`: a doc's stored bytes at its
//! logical address, or every selected doc's address with its content hash.

use std::ffi::OsString;

use docs_core::args;
use docs_core::corpus;
use docs_core::model::key_valid;

use crate::env;

pub fn run(argv: &[OsString]) -> i32 {
    let verb_name = env::verb("read");
    let mut hash = false;
    let mut values: Vec<String> = Vec::new();
    for arg in argv.iter().map(|a| a.to_string_lossy().into_owned()) {
        if arg == "--hash" {
            hash = true;
        } else if arg.starts_with('-') {
            return env::refuse_line(
                &verb_name,
                1,
                &format!(
                    "unknown option: {arg} (usage: ctx docs read <repo> <slug> | docs/<repo>/<slug>.md [--hash]) (ERR_INVALID_ARGUMENT)"
                ),
            );
        } else {
            values.push(arg);
        }
    }
    let required = match env::require("read") {
        Ok(required) => required,
        Err(rc) => return rc,
    };
    let state = match required.open() {
        Ok(state) => state,
        Err(rc) => return rc,
    };
    let grammar = match env::grammar(&verb_name, &state.module) {
        Ok(grammar) => grammar,
        Err(rc) => return rc,
    };
    if hash {
        return hash_form(&verb_name, &state, &grammar, &values);
    }
    match values.len() {
        2 => {
            if !key_valid(values[0].as_bytes()) {
                return env::refuse_line(
                    &verb_name,
                    1,
                    &format!("malformed repo: {} (ERR_INVALID_ARGUMENT)", values[0]),
                );
            }
            if !key_valid(values[1].as_bytes()) {
                return env::refuse_line(
                    &verb_name,
                    1,
                    &format!("malformed slug: {} (ERR_INVALID_ARGUMENT)", values[1]),
                );
            }
            read_bytes(&verb_name, &state, &grammar, &values[0], &values[1])
        }
        1 => match args::address(&values[0]) {
            Some((repo, slug)) => read_bytes(&verb_name, &state, &grammar, &repo, &slug),
            None => env::refuse_line(
                &verb_name,
                1,
                &format!(
                    "not a doc address: {} (name <repo> <slug> or docs/<repo>/<slug>.md) (ERR_INVALID_ARGUMENT)",
                    values[0]
                ),
            ),
        },
        _ => env::refuse_line(
            &verb_name,
            1,
            "the read names one doc (<repo> <slug> or docs/<repo>/<slug>.md) or asks --hash (ERR_INVALID_ARGUMENT)",
        ),
    }
}

/// One doc's assembled bytes; an absent doc under the verb's own line.
fn read_bytes(
    verb_name: &str,
    state: &env::Env,
    grammar: &docs_core::grammar::Grammar,
    repo: &str,
    slug: &str,
) -> i32 {
    let key = format!("{repo}/{slug}");
    match corpus::get_answer(&state.doorway, grammar, key.as_bytes()) {
        Ok(corpus::GetDoc::Doc(bytes)) => {
            env::out(&bytes);
            0
        }
        Ok(corpus::GetDoc::Removed(removed)) => env::refuse_line(
            verb_name,
            1,
            &format!(
                "no such doc: {repo}/{slug} (removed: {}) (ERR_ENTITY_NOT_FOUND)",
                removed.why
            ),
        ),
        Ok(corpus::GetDoc::Missing) => env::refuse_line(
            verb_name,
            1,
            &format!("no such doc: {repo}/{slug} (ERR_ENTITY_NOT_FOUND)"),
        ),
        Err(e) => env::load_error(verb_name, &e),
    }
}

/// The hash form: one `docs/<key>.md<TAB><sha256>` line per selected doc, absent docs left out.
fn hash_form(
    verb_name: &str,
    state: &env::Env,
    grammar: &docs_core::grammar::Grammar,
    values: &[String],
) -> i32 {
    let keys: Vec<Vec<u8>> = match values.len() {
        0 => {
            let all = match corpus::list(&state.doorway) {
                Ok(keys) => keys,
                Err(e) => return env::load_error(verb_name, &e),
            };
            if all.is_empty() {
                return env::refuse_line(verb_name, 1, "the corpus is empty");
            }
            all
        }
        1 => {
            if let Some((repo, slug)) = args::address(&values[0]) {
                match exists(verb_name, state, &repo, &slug) {
                    Ok(true) => vec![format!("{repo}/{slug}").into_bytes()],
                    Ok(false) => {
                        return env::refuse_line(
                            verb_name,
                            1,
                            &format!("no such doc: {repo}/{slug} (ERR_ENTITY_NOT_FOUND)"),
                        )
                    }
                    Err(rc) => return rc,
                }
            } else {
                if !key_valid(values[0].as_bytes()) {
                    return env::refuse_line(
                        verb_name,
                        1,
                        &format!(
                            "not a doc address: {} (name docs/<repo>/<slug>.md or a repo) (ERR_INVALID_ARGUMENT)",
                            values[0]
                        ),
                    );
                }
                let all = match corpus::list(&state.doorway) {
                    Ok(keys) => keys,
                    Err(e) => return env::load_error(verb_name, &e),
                };
                let repo = values[0].as_bytes();
                let keys: Vec<Vec<u8>> = all
                    .into_iter()
                    .filter(|key| corpus::in_repo(key, repo))
                    .collect();
                if keys.is_empty() {
                    return env::refuse_line(
                        verb_name,
                        1,
                        &format!("no such repo: {} (ERR_ENTITY_NOT_FOUND)", values[0]),
                    );
                }
                keys
            }
        }
        2 => {
            if !key_valid(values[0].as_bytes()) {
                return env::refuse_line(
                    verb_name,
                    1,
                    &format!("malformed repo: {} (ERR_INVALID_ARGUMENT)", values[0]),
                );
            }
            if !key_valid(values[1].as_bytes()) {
                return env::refuse_line(
                    verb_name,
                    1,
                    &format!("malformed slug: {} (ERR_INVALID_ARGUMENT)", values[1]),
                );
            }
            match exists(verb_name, state, &values[0], &values[1]) {
                Ok(true) => vec![format!("{}/{}", values[0], values[1]).into_bytes()],
                Ok(false) => {
                    return env::refuse_line(
                        verb_name,
                        1,
                        &format!(
                            "no such doc: {}/{} (ERR_ENTITY_NOT_FOUND)",
                            values[0], values[1]
                        ),
                    )
                }
                Err(rc) => return rc,
            }
        }
        n => {
            return env::refuse_line(
                verb_name,
                1,
                &format!("--hash takes a repo or a doc, not {n} arguments (ERR_INVALID_ARGUMENT)"),
            )
        }
    };
    let stamped = match corpus::fingerprints(&state.doorway, grammar, &keys) {
        Ok(stamped) => stamped,
        Err(e) => return env::load_error(verb_name, &e),
    };
    let mut out = Vec::new();
    for stamp in stamped {
        out.extend_from_slice(b"docs/");
        out.extend_from_slice(&stamp.key);
        out.extend_from_slice(b".md\t");
        out.extend_from_slice(&stamp.fingerprint);
        out.push(b'\n');
    }
    env::out(&out);
    0
}

/// Whether the repo's list names the doc; rc 2 on a doorway failure.
fn exists(verb_name: &str, state: &env::Env, repo: &str, slug: &str) -> Result<bool, i32> {
    let all = match corpus::list(&state.doorway) {
        Ok(keys) => keys,
        Err(e) => return Err(env::load_error(verb_name, &e)),
    };
    let key = format!("{repo}/{slug}");
    Ok(all.iter().any(|k| k == key.as_bytes()))
}
