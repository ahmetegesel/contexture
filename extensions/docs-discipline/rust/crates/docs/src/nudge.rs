//! `ctx docs nudge <unit> [--task=<slug>]... [<repo>...]` or `ctx docs nudge <backlog-file>
//! <repo>...`: the unit form reads its scopes in hand as JSON data through the kept
//! `ctx unit task list <unit> --status=progress --json` read and each scope through
//! `ctx unit get ... --json`, parsing no printed text, and prints one nudge block per scope,
//! behind one conventions line when the corpus holds `workspace/conventions`; the backlog-file
//! form reads a backlog outside the record and refuses the task flag.

use std::ffi::OsString;
use std::io::Write;
use std::process::{Command, Stdio};

use docs_core::json::{self, Json};
use docs_core::nudge::{self, Scope, Spec};

use crate::env;
use crate::select;

const USAGE: &[&str] = &[
    "Usage: ctx docs nudge <unit> [--task=<slug>]... [<repo>...] (or: ctx docs nudge <backlog-file> <repo>...)",
    "help: ctx docs help nudge",
];

const CONVENTIONS_LINE: &[u8] = b"The workspace conventions bind: read them with ctx docs query workspace conventions; the summary of the rules is there.\n";

pub fn run(argv: &[OsString]) -> i32 {
    let verb_name = env::verb("nudge");
    if argv.is_empty() {
        for line in USAGE {
            write_err(format!("{line}\n").as_bytes());
        }
        return 1;
    }
    let args = argv
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let first = args[0].clone();
    let rest = &args[1..];
    let required = match env::require("nudge") {
        Ok(required) => required,
        Err(rc) => return rc,
    };
    let state = match required.open() {
        Ok(state) => state,
        Err(rc) => return rc,
    };
    if file_form(&first) {
        for arg in rest {
            if arg == "--task" || arg.starts_with("--task=") {
                return env::refuse_line(
                    &verb_name,
                    1,
                    "--task is the unit form's; the backlog-file form names repos alone",
                );
            }
        }
        let docs = match select::select(&verb_name, &state, false, rest) {
            Ok(docs) => docs,
            Err(rc) => return rc,
        };
        let task = match std::fs::read(&first) {
            Ok(bytes) => bytes,
            Err(_) => {
                return env::refuse_line(
                    &verb_name,
                    2,
                    &format!("cannot read the backlog file {first} (ERR_STORAGE_READ)"),
                )
            }
        };
        let scopes = nudge::scopes_from_backlog(&task, false);
        let out = nudge::run(&Spec {
            scopes: &scopes,
            docs: &docs,
            force: false,
        });
        env::out(&out);
        return 0;
    }

    let mut tasks: Vec<String> = Vec::new();
    let mut repos: Vec<String> = Vec::new();
    for arg in rest {
        if let Some(slug) = arg.strip_prefix("--task=") {
            if slug.is_empty() {
                return env::refuse_line(&verb_name, 1, "--task=<slug> needs a task slug");
            }
            tasks.push(slug.to_string());
        } else if arg == "--task" {
            return env::refuse_line(&verb_name, 1, "--task=<slug> needs a task slug");
        } else if arg.starts_with('-') {
            return env::refuse_line(&verb_name, 1, &format!("unknown option: {arg}"));
        } else {
            repos.push(arg.clone());
        }
    }
    let mut scopes = match read_scopes(&state, &first, b"progress") {
        Ok(scopes) => scopes,
        Err(rc) => return rc,
    };
    if !tasks.is_empty() {
        let missing = tasks
            .iter()
            .any(|t| !scopes.iter().any(|s| s.slug == t.as_bytes()));
        if missing {
            if let Ok(all) = read_scopes(&state, &first, b"all") {
                for scope in all {
                    if !scopes.iter().any(|s| s.slug == scope.slug) {
                        scopes.push(scope);
                    }
                }
            }
        }
        for slug in &tasks {
            if !scopes.iter().any(|s| s.slug == slug.as_bytes()) {
                let path = format!("{first}/task/{slug}");
                match unit_output(&state, &["unit", "get", &path, "--json"]) {
                    Ok(_) => {}
                    Err(rc) => return rc,
                }
                return env::refuse_line(
                    &verb_name,
                    1,
                    &format!("no such task: {first}/{slug} (ERR_ENTITY_NOT_FOUND)"),
                );
            }
        }
        scopes.retain(|s| tasks.iter().any(|t| t.as_bytes() == s.slug.as_slice()));
    }
    for scope in &mut scopes {
        let slug = String::from_utf8_lossy(&scope.slug).into_owned();
        if let Ok(bytes) = get_scope_json(&state, &first, &slug) {
            enrich(scope, &bytes);
        }
    }
    if scopes.is_empty() {
        return 0;
    }
    let docs = match select::select(&verb_name, &state, true, &repos) {
        Ok(docs) => docs,
        Err(rc) => return rc,
    };
    if docs.iter().any(|item| item.key == b"workspace/conventions") {
        env::out(CONVENTIONS_LINE);
    }
    let out = nudge::run(&Spec {
        scopes: &scopes,
        docs: &docs,
        force: !tasks.is_empty(),
    });
    env::out(&out);
    0
}

/// The shell's `docs_file_form`: a first argument holding a slash or ending in `.md` is a file.
fn file_form(arg: &str) -> bool {
    arg.contains('/') || arg.ends_with(".md")
}

fn unit_output(state: &env::Env, args: &[&str]) -> Result<Vec<u8>, i32> {
    let mut command = Command::new(state.doorway.ctx());
    for arg in args {
        command.arg(arg);
    }
    let output = command
        .current_dir(state.doorway.root())
        .env_remove("CTX_DIR")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();
    match output {
        Ok(output) => {
            if !output.stderr.is_empty() {
                write_err(&output.stderr);
            }
            if output.status.success() {
                Ok(output.stdout)
            } else {
                Err(output.status.code().unwrap_or(1))
            }
        }
        Err(_) => Err(env::refuse_line(
            &env::verb("nudge"),
            2,
            "no ctx runtime serves the module (need: ctx on the PATH) (ERR_DRIVER_NOT_FOUND)",
        )),
    }
}

fn read_scopes(state: &env::Env, unit: &str, status: &[u8]) -> Result<Vec<Scope>, i32> {
    let status = String::from_utf8_lossy(status).into_owned();
    let arg = format!("--status={status}");
    let bytes = unit_output(state, &["unit", "task", "list", unit, &arg, "--json"])?;
    parse_scopes(&bytes)
}

fn unit_output_quiet(state: &env::Env, args: &[&str]) -> Result<Vec<u8>, (i32, Vec<u8>)> {
    let mut command = Command::new(state.doorway.ctx());
    for arg in args {
        command.arg(arg);
    }
    let output = command
        .current_dir(state.doorway.root())
        .env_remove("CTX_DIR")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();
    match output {
        Ok(output) => {
            if output.status.success() {
                Ok(output.stdout)
            } else {
                Err((output.status.code().unwrap_or(1), output.stderr))
            }
        }
        Err(_) => Err((
            2,
            b"no ctx runtime serves the module (need: ctx on the PATH) (ERR_DRIVER_NOT_FOUND)\n"
                .to_vec(),
        )),
    }
}

fn get_scope_json(state: &env::Env, unit: &str, slug: &str) -> Result<Vec<u8>, i32> {
    let candidates = [
        format!("{unit}/task/{slug}"),
        format!("{unit}/scope/{slug}"),
        format!("unit#{unit}/scope/{slug}"),
    ];
    let mut last = (1, Vec::new());
    for path in candidates {
        match unit_output_quiet(state, &["unit", "get", &path, "--json"]) {
            Ok(bytes) => return Ok(bytes),
            Err((rc, stderr)) => last = (rc, stderr),
        }
    }
    let _ = last;
    Err(1)
}

fn parse_scopes(bytes: &[u8]) -> Result<Vec<Scope>, i32> {
    let value = json::parse_bytes(bytes).map_err(|_| 1)?;
    let array = value
        .get("scopes")
        .and_then(Json::as_array)
        .or_else(|| value.get("tasks").and_then(Json::as_array))
        .or_else(|| value.as_array())
        .ok_or(1)?;
    let mut out = Vec::new();
    for item in array {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let slug = get_str(obj, &["slug", "name", "id", "scope"]).unwrap_or_default();
        if slug.is_empty() && obj.iter().all(|(k, _)| k != "slug") {
            continue;
        }
        let status = get_str(obj, &["status"]).unwrap_or_default();
        let objective = get_str(obj, &["objective", "title"]).unwrap_or_default();
        let refs = get_refs(obj);
        let mut body = String::new();
        for key in ["description", "criteria", "details", "body"] {
            if let Some(text) = get_str(obj, &[key]) {
                if !text.is_empty() {
                    if !body.is_empty() {
                        body.push(' ');
                    }
                    body.push_str(&text);
                }
            }
        }
        if body.is_empty() {
            body = get_str(obj, &["what"]).unwrap_or_default();
        }
        out.push(Scope {
            slug: slug.into_bytes(),
            objective: objective.into_bytes(),
            refs: refs.into_bytes(),
            body: body.into_bytes(),
            status: status.into_bytes(),
        });
    }
    Ok(out)
}

fn get_str(obj: &[(String, Json)], keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(value) = obj.iter().find(|(k, _)| k == key).map(|(_, v)| v) {
            match value {
                Json::String(s) => return Some(s.clone()),
                Json::Null => {}
                Json::Number(n) => return Some(n.clone()),
                Json::Bool(b) => return Some(b.to_string()),
                _ => {}
            }
        }
    }
    None
}

fn get_refs(obj: &[(String, Json)]) -> String {
    // the load scope object names the refs field "refs"; the core get record object keeps the
    // stored built-in field name "ref"
    let Some(value) = obj
        .iter()
        .find(|(k, _)| k == "refs" || k == "ref")
        .map(|(_, v)| v)
    else {
        return String::new();
    };
    match value {
        Json::Array(items) => items
            .iter()
            .filter_map(Json::as_str)
            .collect::<Vec<_>>()
            .join(" "),
        Json::String(s) => s.clone(),
        _ => String::new(),
    }
}

fn enrich(scope: &mut Scope, bytes: &[u8]) {
    let Ok(value) = json::parse_bytes(bytes) else {
        return;
    };
    let obj = value
        .get("task")
        .or_else(|| value.get("scope"))
        .or(Some(&value));
    let Some(obj) = obj.and_then(Json::as_object) else {
        return;
    };
    if let Some(objective) = get_str(obj, &["objective", "title"]) {
        if !objective.is_empty() {
            scope.objective = objective.into_bytes();
        }
    }
    let refs = get_refs(obj);
    if !refs.is_empty() {
        scope.refs = refs.into_bytes();
    }
    let mut body = String::new();
    for key in ["description", "criteria", "details", "body"] {
        if let Some(text) = get_str(obj, &[key]) {
            if !text.is_empty() {
                if !body.is_empty() {
                    body.push(' ');
                }
                body.push_str(&text);
            }
        }
    }
    if !body.is_empty() {
        scope.body = body.into_bytes();
    }
    if let Some(status) = get_str(obj, &["status"]) {
        if !status.is_empty() {
            scope.status = status.into_bytes();
        }
    }
}

fn write_err(bytes: &[u8]) {
    let _ = std::io::stderr().write_all(bytes);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slash_or_md_first_argument_is_the_file_form() {
        assert!(file_form("backlog.md"));
        assert!(file_form("notes/backlog"));
        assert!(!file_form("nudge-demo"));
    }

    #[test]
    fn scopes_parse_both_legacy_tasks_and_new_scopes_as_json_data() {
        let legacy = br#"{"unit":"u","tasks":[{"slug":"t1","status":"IN_PROGRESS","objective":"Install it","refs":["r1"],"description":"body"}]}"#;
        let scopes = parse_scopes(legacy).expect("legacy");
        assert_eq!(scopes.len(), 1);
        assert_eq!(scopes[0].slug, b"t1");
        assert_eq!(scopes[0].status, b"IN_PROGRESS");
        assert_eq!(scopes[0].refs, b"r1");
        let modern = br#"{"unit":"u","scopes":[{"slug":"s1","status":"in_hand","objective":"Run it","refs":["a","b"],"description":"desc","criteria":"crit","details":"more"}]}"#;
        let scopes = parse_scopes(modern).expect("modern");
        assert_eq!(scopes[0].slug, b"s1");
        assert_eq!(scopes[0].refs, b"a b");
        assert_eq!(scopes[0].body, b"desc crit more");
    }

    #[test]
    fn enrich_reads_the_core_get_record_json_with_the_stored_ref_field() {
        let mut scope = Scope {
            slug: b"s1".to_vec(),
            objective: b"old".to_vec(),
            refs: Vec::new(),
            body: Vec::new(),
            status: b"in_hand".to_vec(),
        };
        let get = br#"{"address":"unit#u/scope/s1","container":"scope","name":"s1","objective":"Run it","criteria":"crit","description":"desc","details":"more","status":"in_hand","ref":["r1","r2"]}"#;
        enrich(&mut scope, get);
        assert_eq!(scope.objective, b"Run it");
        assert_eq!(scope.refs, b"r1 r2");
        assert_eq!(scope.body, b"desc crit more");
        assert_eq!(scope.status, b"in_hand");
    }
}
