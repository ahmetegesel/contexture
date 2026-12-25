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
    if let Some(first) = args.first().map(|a| a.to_string_lossy().into_owned()) {
        if !matches!(first.as_str(), "lifecycle" | "help")
            && args
                .get(1)
                .is_some_and(|a| matches!(a.to_string_lossy().as_ref(), "--help" | "-h"))
        {
            if args.len() > 2 {
                let name = env::module_name();
                let _ = std::io::Write::write_all(
                    &mut std::io::stderr(),
                    format!(
                        "ctx {name} {first}: --help takes no further argument; help is ctx {name} {first} --help alone\n"
                    )
                    .as_bytes(),
                );
                std::process::exit(1);
            }
            std::process::exit(help(&args[..1]));
        }
    }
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
        Some(verb) if verb == "help" => help(&args[1..]),
        Some(verb) if verb == "_engine" => audit::engine(&args[1..]),
        _ => {
            let _ = std::io::Write::write_all(
                &mut std::io::stderr(),
                b"usage: docs audit|check|gate|get|nudge|query|read|search|new|write|header|rule|pitfall|entry|section|replace|ids|remove ... | docs lifecycle scope-in-hand|load-end|install|uninstall|upgrade|probe | docs _engine audit <grammar> <file>...\n",
            );
            1
        }
    };
    std::process::exit(code);
}

fn help(args: &[OsString]) -> i32 {
    let Some(verb) = args.first().map(|a| a.to_string_lossy().into_owned()) else {
        return 1;
    };
    let Some(module) = env::module_path() else {
        return 1;
    };
    let name = env::module_name();
    let path = module.join("help").join(&verb);
    let Ok(text) = std::fs::read_to_string(&path) else {
        let _ = std::io::Write::write_all(
            &mut std::io::stderr(),
            format!("ctx {name}: no help for '{verb}'\n").as_bytes(),
        );
        return 1;
    };
    let mut summary = String::new();
    let mut usage = Vec::new();
    let mut body = Vec::new();
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("summary: ") {
            summary = v.to_string();
        } else if let Some(v) = line.strip_prefix("usage: ") {
            usage.push(v.to_string());
        } else if let Some(v) = line.strip_prefix("help: ") {
            body.push(v.to_string());
        }
    }
    let mut out = format!("ctx {name} {verb}: {summary}\n\nusage:\n");
    for u in &usage {
        out.push_str(&format!("  {u}\n"));
    }
    if !body.is_empty() {
        out.push_str("\nhelp:\n");
        for h in &body {
            out.push_str(&format!("  {h}\n"));
        }
    }
    let _ = std::io::Write::write_all(&mut std::io::stdout(), out.as_bytes());
    0
}
