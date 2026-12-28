//! The corpus argument selection the check and nudge wrappers share: the one rule
//! `docs_core::args` carries (the read verbs read the same selection) plus the bare form the
//! nudge's file shape needs (no argument selects the whole corpus only when the verb allows
//! it). Every view prints the logical address; a selection that resolves to nothing refuses.

use docs_core::args;
use docs_core::corpus::{self, Item};

use crate::env::{self, Env};

/// Select the docs a verb was handed. `bare` is the shell's first argument: whether no
/// argument selects the whole corpus.
///
/// # Errors
///
/// The refusal's exit code, its line already printed.
pub fn select(verb_name: &str, state: &Env, bare: bool, argv: &[String]) -> Result<Vec<Item>, i32> {
    let grammar = env::grammar(verb_name, &state.module)?;
    let items = match corpus::scan(&state.doorway, &grammar) {
        Ok(items) => items,
        Err(e) => return Err(env::load_error(verb_name, &e)),
    };
    // the nudge's backlog-file form names no corpus and reads none, as the shell returned
    // before the empty check when its bare rule was off
    if argv.is_empty() && !bare {
        return Ok(Vec::new());
    }
    let keys: Vec<Vec<u8>> = items.iter().map(|item| item.key.clone()).collect();
    let chosen = match args::select(&keys, argv) {
        Ok(chosen) => chosen,
        Err(e) => return Err(env::refuse_line(verb_name, e.rc, &e.message)),
    };
    Ok(chosen
        .into_iter()
        .filter_map(|key| items.iter().find(|item| item.key == key).cloned())
        .collect())
}
