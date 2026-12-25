//! The native implementations of the builtin verbs, apart from the builtin tables: a function
//! pointer from the dispatch layer to the verb module, so the table a listing or the help reads
//! stays a leaf with no verb module under it.

use crate::builtin::Run;

/// The in-process implementation of one builtin verb, when the binary carries one.
pub fn verb(module: &[u8], verb: &[u8]) -> Option<Run> {
    Some(match (module, verb) {
        (b"unit", b"audit") => crate::unit_verbs::audit::run,
        (b"unit", b"begin") => crate::unit_verbs::begin::run,
        (b"unit", b"board") => crate::unit_verbs::board::run,
        (b"unit", b"bootstrap") => crate::unit_verbs::bootstrap::run,
        (b"unit", b"close") => crate::unit_verbs::close::run,
        (b"unit", b"diagnose") => crate::unit_verbs::diagnose::run,
        (b"unit", b"entry") => crate::unit_verbs::entry::run,
        (b"unit", b"finding") => crate::unit_verbs::finding::run,
        (b"unit", b"get") => crate::unit_verbs::get::run,
        (b"unit", b"list") => crate::unit_verbs::list::run,
        (b"unit", b"load") => crate::unit_verbs::load::run,
        (b"unit", b"migrate") => crate::unit_verbs::migrate::run,
        (b"unit", b"objective") => crate::unit_verbs::objective::run,
        (b"unit", b"plan") => crate::unit_verbs::plan::run,
        (b"unit", b"record") => crate::unit_verbs::record::run,
        (b"unit", b"refresh") => crate::unit_verbs::refresh::run,
        (b"unit", b"refs") => crate::unit_verbs::refs::run,
        (b"unit", b"refs-to") => crate::unit_verbs::refs_to::run,
        (b"unit", b"reopen") => crate::unit_verbs::reopen::run,
        (b"unit", b"scope") => crate::unit_verbs::scope::run,
        (b"unit", b"search") => crate::unit_verbs::search::run,
        (b"unit", b"stamp") => crate::unit_verbs::stamp::run,
        (b"unit", b"task") => crate::unit_verbs::task::run,
        (b"unit", b"transfer") => crate::unit_verbs::transfer::run,
        (b"unit", b"update") => crate::unit_verbs::update::run,
        (b"lane", b"create") => crate::lane_verbs::create::run,
        (b"lane", b"record") => crate::lane_verbs::record::run,
        (b"lane", b"report") => crate::lane_verbs::report::run,
        (b"lane", b"show") => crate::lane_verbs::show::run,
        (b"rhythm", b"current") => crate::rhythm_verbs::current::run,
        (b"rhythm", b"list") => crate::rhythm_verbs::list::run,
        (b"rhythm", b"remove") => crate::rhythm_verbs::remove::run,
        (b"rhythm", b"show") => crate::rhythm_verbs::show::run,
        (b"rhythm", b"write") => crate::rhythm_verbs::write::run,
        (b"store", b"check") => crate::store_verbs::check::run,
        (b"store", b"config") => crate::store_verbs::config::run,
        (b"store", b"delete") => crate::store_verbs::records::delete,
        (b"store", b"get") => crate::store_verbs::records::get,
        (b"store", b"list") => crate::store_verbs::records::list,
        (b"store", b"put") => crate::store_verbs::records::put,
        (b"store", b"search") => crate::store_verbs::search::run,
        (b"store", b"set") => crate::store_verbs::records::set,
        _ => return None,
    })
}
