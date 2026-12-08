//! The docs module's one program: `bin/docs <verb>`, dispatching the read verbs, the change
//! aware verbs, the ten write verbs, and the private engine path the suite drives.

#![forbid(unsafe_code)]

mod audit;
mod check;
mod env;
mod gate;
mod get;
mod lifecycle;
mod nudge;
mod query;
mod read;
mod search;
mod select;
mod writes;

use std::ffi::OsString;

fn main() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let code = match args.first().map(|a| a.to_string_lossy().into_owned()) {
        Some(verb) if verb == "audit" => audit::run(&args[1..]),
        Some(verb) if verb == "check" => check::run(&args[1..]),
        Some(verb) if verb == "gate" => gate::run(&args[1..]),
        Some(verb) if verb == "get" => get::run(&args[1..]),
        Some(verb) if verb == "lifecycle" => lifecycle::run(&args[1..]),
        Some(verb) if verb == "nudge" => nudge::run(&args[1..]),
        Some(verb) if verb == "query" => query::run(&args[1..]),
        Some(verb) if verb == "read" => read::run(&args[1..]),
        Some(verb) if verb == "search" => search::run(&args[1..]),
        Some(verb)
            if matches!(
                verb.as_str(),
                "new"
                    | "write"
                    | "header"
                    | "rule"
                    | "pitfall"
                    | "entry"
                    | "section"
                    | "replace"
                    | "ids"
                    | "remove"
            ) =>
        {
            writes::run(&verb, &args[1..])
        }
        Some(verb) if verb == "_engine" => audit::engine(&args[1..]),
        _ => {
            let _ = std::io::Write::write_all(
                &mut std::io::stderr(),
                b"usage: docs audit|check|gate|get|nudge|query|read|search|new|write|header|rule|pitfall|entry|section|replace|ids|remove ... | docs lifecycle task-landing|load-end|install|uninstall|probe | docs _engine audit <grammar> <file>...\n",
            );
            1
        }
    };
    std::process::exit(code);
}
