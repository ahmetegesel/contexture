//! The ten write verbs: `new`, `write`, `header`, `rule`, `pitfall`, `entry`, and `section`
//! over the one-doc pipeline, then `replace` and `ids` over the multi-doc pipeline, and
//! `remove` over its one conditioned delete. Each reads its shell wrapper's argument grammar,
//! builds one request, and hands it to its pipeline; the change-aware verbs stay on their shell
//! programs until their phase.

use std::ffi::OsString;
use std::io::{IsTerminal, Read};

use docs_core::edit::{Act, Action, Request};
use docs_core::editargs::{self, Parsed, Spec};
use docs_core::model::key_valid;
use docs_core::multi::{self, Removal, Sweep};
use docs_core::write::{self, Failure};

use crate::env;

/// One verb's argument grammar and usage.
struct Verb {
    name: &'static str,
    op: &'static str,
    flags: &'static str,
    controls: &'static [&'static str],
    fields: bool,
    aliases: &'static [(&'static str, &'static str)],
    min: usize,
    max: usize,
    usage: &'static str,
}

const NEW: Verb = Verb {
    name: "new",
    op: "new",
    flags: "--kind= --description= --sources= --keywords= --role= --upstream= --parent= --children= --dry-run",
    controls: &["kind", "dry-run"],
    fields: true,
    aliases: &[],
    min: 2,
    max: 2,
    usage: "Usage: ctx docs new <repo> <slug> --kind=<kind> --description=\"...\" [header fields]",
};

const WRITE: Verb = Verb {
    name: "write",
    op: "write",
    flags: "--replace --reason= --dry-run",
    controls: &["replace", "reason", "dry-run"],
    fields: false,
    aliases: &[],
    min: 2,
    max: 2,
    usage: "Usage: ctx docs write <repo> <slug> [--replace [--reason=<text>]] [--dry-run] < doc",
};

const HEADER: Verb = Verb {
    name: "header",
    op: "header",
    flags: "--description= --role= --upstream= --parent= --add-source= --remove-source= --add-keyword= --remove-keyword= --add-child= --remove-child= --unset= --dry-run",
    controls: &["dry-run"],
    fields: true,
    aliases: &[
        ("source", "sources"),
        ("keyword", "keywords"),
        ("child", "children"),
    ],
    min: 2,
    max: 2,
    usage: "Usage: ctx docs header <repo> <slug> [--description=...] [--add-source=<glob>] [--remove-source=<glob>] [...]",
};

const RULE: Verb = Verb {
    name: "rule",
    op: "rule",
    flags: "--<field>= --add-enforced-at= --remove-enforced-at= --unset= --stdin= --remove --reason= --dry-run",
    controls: &["remove", "reason", "stdin", "dry-run"],
    fields: true,
    aliases: &[],
    min: 3,
    max: 3,
    usage: "Usage: ctx docs rule <repo> <slug> <category>/<rule-slug> [--<field>=<value>]... [--remove --reason=<text>]",
};

const PITFALL: Verb = Verb {
    name: "pitfall",
    op: "entry",
    flags: "--summary= --class= --severity= --trigger= --consequence= --evidence= --unset= --stdin= --id= --remove --reason= --dry-run",
    controls: &["remove", "reason", "id", "stdin", "dry-run"],
    fields: true,
    aliases: &[],
    min: 2,
    max: 3,
    usage: "Usage: ctx docs pitfall <repo> <slug> [<id>] [--<field>=<value>]... [--remove --reason=<text>]",
};

const ENTRY: Verb = Verb {
    name: "entry",
    op: "entry",
    flags: "--<field>= --add-<field>= --remove-<field>= --unset= --stdin= --id= --remove --reason= --dry-run",
    controls: &["remove", "reason", "id", "stdin", "dry-run"],
    fields: true,
    aliases: &[],
    min: 3,
    max: 4,
    usage: "Usage: ctx docs entry <repo> <slug> <block> [<key>] [--<field>=<value>]... [--remove --reason=<text>]",
};

const SECTION: Verb = Verb {
    name: "section",
    op: "section",
    flags: "--remove --reason= --dry-run",
    controls: &["remove", "reason", "dry-run"],
    fields: false,
    aliases: &[],
    min: 3,
    max: 3,
    usage: "Usage: ctx docs section <repo> <slug> <block> [--remove --reason=<text>] < block",
};

const REPLACE: Verb = Verb {
    name: "replace",
    op: "replace",
    flags: "--old= --new= --count= --dry-run",
    controls: &["old", "new", "count", "dry-run"],
    fields: false,
    aliases: &[],
    min: 0,
    max: 2,
    usage: "Usage: ctx docs replace [<repo> [<slug>]] --old=\"text\" --new=\"text\" --count=<N> [--dry-run]",
};

const IDS: Verb = Verb {
    name: "ids",
    op: "ids",
    flags: "--dry-run",
    controls: &["dry-run"],
    fields: false,
    aliases: &[],
    min: 0,
    max: 1,
    usage: "Usage: ctx docs ids [<repo>] [--dry-run]",
};

const REMOVE: Verb = Verb {
    name: "remove",
    op: "remove",
    flags: "--reason= --dry-run",
    controls: &["reason", "dry-run"],
    fields: false,
    aliases: &[],
    min: 2,
    max: 2,
    usage: "Usage: ctx docs remove <repo> <slug> --reason=<text> [--dry-run]",
};

/// Dispatch one write verb.
pub fn run(name: &str, argv: &[OsString]) -> i32 {
    let args = argv
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    match name {
        "new" => new(&args),
        "write" => write(&args),
        "header" => header(&args),
        "rule" => rule(&args),
        "pitfall" => pitfall(&args),
        "entry" => entry(&args),
        "section" => section(&args),
        "replace" => replace(&args),
        "ids" => ids(&args),
        "remove" => remove(&args),
        _ => 1,
    }
}

fn spec(verb: &'static Verb) -> Spec<'static> {
    Spec {
        controls: verb.controls,
        fields: verb.fields,
        flags: verb.flags,
        aliases: verb.aliases,
    }
}

fn new(args: &[String]) -> i32 {
    let (parsed, mut request) = match prepare(&NEW, args) {
        Ok(pair) => pair,
        Err(rc) => return rc,
    };
    if parsed.controls.kind.is_empty() {
        return env::refuse_line(
            &env::verb("new"),
            1,
            "--kind is required (ERR_INVALID_ARGUMENT)",
        );
    }
    if !keys_ok(&NEW, &request) {
        return 1;
    }
    let opened = match open(&NEW) {
        Ok(opened) => opened,
        Err(rc) => return rc,
    };
    request.op = "new".to_string();
    request.kind = parsed.controls.kind.clone();
    finish(opened, request)
}

fn write(args: &[String]) -> i32 {
    let (parsed, mut request) = match prepare(&WRITE, args) {
        Ok(pair) => pair,
        Err(rc) => return rc,
    };
    if !keys_ok(&WRITE, &request) {
        return 1;
    }
    let opened = match open(&WRITE) {
        Ok(opened) => opened,
        Err(rc) => return rc,
    };
    let Some(payload) = payload(&opened.verb_name) else {
        return 1;
    };
    request.payload = payload;
    request.replace = parsed.controls.replace;
    finish(opened, request)
}

fn header(args: &[String]) -> i32 {
    let (_, request) = match prepare(&HEADER, args) {
        Ok(pair) => pair,
        Err(rc) => return rc,
    };
    if !keys_ok(&HEADER, &request) {
        return 1;
    }
    let opened = match open(&HEADER) {
        Ok(opened) => opened,
        Err(rc) => return rc,
    };
    finish(opened, request)
}

fn rule(args: &[String]) -> i32 {
    let (mut parsed, mut request) = match prepare(&RULE, args) {
        Ok(pair) => pair,
        Err(rc) => return rc,
    };
    if !keys_ok(&RULE, &request) {
        return 1;
    }
    if parsed.controls.remove && parsed.controls.reason.trim().is_empty() {
        return env::refuse_line(
            &env::verb("rule"),
            1,
            "a removal needs its reason; say why (--reason=\"...\") (ERR_INVALID_ARGUMENT)",
        );
    }
    let opened = match open(&RULE) {
        Ok(opened) => opened,
        Err(rc) => return rc,
    };
    if read_stdin_action(&mut parsed, &RULE).is_err() {
        return 1;
    }
    request.payload = parsed.payload.clone();
    request.stdin_action = parsed.stdin_action;
    request.actions = parsed.actions;
    request.block = "rule".to_string();
    request.key = parsed.positionals[2].clone();
    finish(opened, request)
}

fn pitfall(args: &[String]) -> i32 {
    let (mut parsed, mut request) = match prepare(&PITFALL, args) {
        Ok(pair) => pair,
        Err(rc) => return rc,
    };
    if !keys_ok(&PITFALL, &request) {
        return 1;
    }
    if parsed.controls.remove && parsed.controls.reason.trim().is_empty() {
        return env::refuse_line(
            &env::verb("pitfall"),
            1,
            "a removal needs its reason; say why (--reason=\"...\") (ERR_INVALID_ARGUMENT)",
        );
    }
    let opened = match open(&PITFALL) {
        Ok(opened) => opened,
        Err(rc) => return rc,
    };
    if read_stdin_action(&mut parsed, &PITFALL).is_err() {
        return 1;
    }
    request.payload = parsed.payload.clone();
    request.stdin_action = parsed.stdin_action;
    request.actions = parsed.actions;
    request.block = "pitfalls".to_string();
    request.key = parsed.positionals.get(2).cloned().unwrap_or_default();
    finish(opened, request)
}

fn entry(args: &[String]) -> i32 {
    let (mut parsed, mut request) = match prepare(&ENTRY, args) {
        Ok(pair) => pair,
        Err(rc) => return rc,
    };
    if !keys_ok(&ENTRY, &request) {
        return 1;
    }
    if parsed.controls.remove && parsed.controls.reason.trim().is_empty() {
        return env::refuse_line(
            &env::verb("entry"),
            1,
            "a removal needs its reason; say why (--reason=\"...\") (ERR_INVALID_ARGUMENT)",
        );
    }
    let opened = match open(&ENTRY) {
        Ok(opened) => opened,
        Err(rc) => return rc,
    };
    if read_stdin_action(&mut parsed, &ENTRY).is_err() {
        return 1;
    }
    request.payload = parsed.payload.clone();
    request.stdin_action = parsed.stdin_action;
    request.actions = parsed.actions;
    request.block = parsed.positionals[2].clone();
    request.key = parsed.positionals.get(3).cloned().unwrap_or_default();
    finish(opened, request)
}

fn section(args: &[String]) -> i32 {
    let (parsed, mut request) = match prepare(&SECTION, args) {
        Ok(pair) => pair,
        Err(rc) => return rc,
    };
    if !keys_ok(&SECTION, &request) {
        return 1;
    }
    if parsed.controls.remove && parsed.controls.reason.trim().is_empty() {
        return env::refuse_line(
            &env::verb("section"),
            1,
            "a removal needs its reason; say why (--reason=\"...\") (ERR_INVALID_ARGUMENT)",
        );
    }
    let opened = match open(&SECTION) {
        Ok(opened) => opened,
        Err(rc) => return rc,
    };
    let block = parsed.positionals[2].clone();
    if let Some(rest) = block.strip_prefix("rule/") {
        request.block = "rule".to_string();
        request.key = rest.to_string();
    } else {
        request.block = block;
        request.key.clear();
    }
    if !parsed.controls.remove {
        let Some(payload) = payload(&opened.verb_name) else {
            return 1;
        };
        request.payload = payload;
    }
    finish(opened, request)
}

fn replace(args: &[String]) -> i32 {
    let verb_name = env::verb(REPLACE.name);
    let parsed = match parse_args(&REPLACE, args) {
        Ok(parsed) => parsed,
        Err(rc) => return rc,
    };
    let controls = &parsed.controls;
    if !controls.has_old || !controls.has_new || controls.count.is_empty() {
        return usage(&REPLACE);
    }
    if !controls.count.bytes().all(|b| b.is_ascii_digit()) {
        return env::refuse_line(
            &verb_name,
            1,
            &format!(
                "--count takes a whole number (got {}) (ERR_INVALID_ARGUMENT)",
                controls.count
            ),
        );
    }
    if controls.old.is_empty() {
        return env::refuse_line(&verb_name, 1, "--old is empty (ERR_INVALID_ARGUMENT)");
    }
    if controls.old == controls.new {
        return env::refuse_line(
            &verb_name,
            1,
            "--old and --new are the same text (ERR_INVALID_ARGUMENT)",
        );
    }
    let repo = parsed.positionals.first().cloned().unwrap_or_default();
    let slug = parsed.positionals.get(1).cloned().unwrap_or_default();
    let opened = match open(&REPLACE) {
        Ok(opened) => opened,
        Err(rc) => return rc,
    };
    let sweep = Sweep {
        op: "replace",
        repo: &repo,
        slug: &slug,
        old: &controls.old,
        new: &controls.new,
        count: multi::count_value(&controls.count),
        count_text: &controls.count,
        dry: controls.dry,
    };
    let result = multi::run_sweep(
        &opened.grammar,
        &opened.state.doorway,
        &opened.state.scratch,
        &opened.verb_name,
        &opened.label,
        &sweep,
    );
    finish_result(&opened.verb_name, result)
}

fn ids(args: &[String]) -> i32 {
    let parsed = match parse_args(&IDS, args) {
        Ok(parsed) => parsed,
        Err(rc) => return rc,
    };
    let repo = parsed.positionals.first().cloned().unwrap_or_default();
    let opened = match open(&IDS) {
        Ok(opened) => opened,
        Err(rc) => return rc,
    };
    let sweep = Sweep {
        op: "ids",
        repo: &repo,
        slug: "",
        old: &[],
        new: &[],
        count: 0,
        count_text: "",
        dry: parsed.controls.dry,
    };
    let result = multi::run_sweep(
        &opened.grammar,
        &opened.state.doorway,
        &opened.state.scratch,
        &opened.verb_name,
        &opened.label,
        &sweep,
    );
    finish_result(&opened.verb_name, result)
}

fn remove(args: &[String]) -> i32 {
    let verb_name = env::verb(REMOVE.name);
    let parsed = match parse_args(&REMOVE, args) {
        Ok(parsed) => parsed,
        Err(rc) => return rc,
    };
    let repo = parsed.positionals[0].clone();
    let slug = parsed.positionals[1].clone();
    if !key_valid(repo.as_bytes()) {
        return env::refuse_line(
            &verb_name,
            1,
            &format!("malformed repo: {repo} (ERR_INVALID_ARGUMENT)"),
        );
    }
    if !key_valid(slug.as_bytes()) {
        return env::refuse_line(
            &verb_name,
            1,
            &format!("malformed slug: {slug} (ERR_INVALID_ARGUMENT)"),
        );
    }
    if parsed.controls.reason.trim().is_empty() {
        return env::refuse_line(
            &verb_name,
            1,
            "a removal needs its reason; say why (--reason=\"...\") (ERR_INVALID_ARGUMENT)",
        );
    }
    let (verb_name, _label, state) = match open_env(&REMOVE) {
        Ok(opened) => opened,
        Err(rc) => return rc,
    };
    let grammar = match env::grammar(&verb_name, &state.module) {
        Ok(grammar) => grammar,
        Err(rc) => return rc,
    };
    let removal = Removal {
        repo: &repo,
        slug: &slug,
        reason: &parsed.controls.reason,
        dry: parsed.controls.dry,
    };
    let result = multi::run_remove(&grammar, &state.doorway, &verb_name, &removal);
    finish_result(&verb_name, result)
}

fn parse_args(verb: &'static Verb, args: &[String]) -> Result<Parsed, i32> {
    let verb_name = env::verb(verb.name);
    for arg in args {
        if arg == "--first" || arg == "--after" || arg.starts_with("--after=") {
            return Err(env::refuse_line(
                &verb_name,
                1,
                &format!(
                    "unknown option: {arg} (flags: {}) (ERR_INVALID_ARGUMENT)",
                    verb.flags
                ),
            ));
        }
    }
    let parsed = match editargs::parse(args, &spec(verb)) {
        Ok(parsed) => parsed,
        Err(message) => {
            return Err(env::refuse_line(&verb_name, 1, &message));
        }
    };
    if parsed.positionals.len() < verb.min || parsed.positionals.len() > verb.max {
        return Err(usage(verb));
    }
    Ok(parsed)
}

fn usage(verb: &'static Verb) -> i32 {
    let _ = std::io::Write::write_all(
        &mut std::io::stderr(),
        format!("{}\n", verb.usage).as_bytes(),
    );
    1
}

fn prepare(verb: &'static Verb, args: &[String]) -> Result<(Parsed, Request), i32> {
    let parsed = parse_args(verb, args)?;
    let controls = &parsed.controls;
    let request = Request {
        op: verb.op.to_string(),
        repo: parsed.positionals[0].clone(),
        slug: parsed.positionals[1].clone(),
        kind: controls.kind.clone(),
        block: String::new(),
        key: String::new(),
        after: controls.after.clone(),
        first: controls.first,
        remove: controls.remove,
        id: controls.id.clone(),
        dry: controls.dry,
        replace: controls.replace,
        old: controls.old.clone(),
        new: controls.new.clone(),
        actions: parsed.actions.clone(),
        payload: Vec::new(),
        stdin_action: None,
        no_eol: false,
        seed: None,
        reason: controls.reason.clone(),
    };
    Ok((parsed, request))
}

fn keys_ok(verb: &'static Verb, request: &Request) -> bool {
    let verb_name = env::verb(verb.name);
    if !key_valid(request.repo.as_bytes()) {
        env::refuse_line(
            &verb_name,
            1,
            &format!("malformed repo: {} (ERR_INVALID_ARGUMENT)", request.repo),
        );
        return false;
    }
    if !key_valid(request.slug.as_bytes()) {
        env::refuse_line(
            &verb_name,
            1,
            &format!("malformed slug: {} (ERR_INVALID_ARGUMENT)", request.slug),
        );
        return false;
    }
    true
}

struct Opened {
    verb_name: String,
    label: String,
    state: env::Env,
    grammar: docs_core::grammar::Grammar,
}

fn open_env(verb: &'static Verb) -> Result<(String, String, env::Env), i32> {
    let verb_name = env::verb(verb.name);
    let label = verb_name
        .strip_prefix("ctx ")
        .unwrap_or(&verb_name)
        .to_string();
    let required = env::require(verb.name)?;
    let state = required.open()?;
    Ok((verb_name, label, state))
}

fn open(verb: &'static Verb) -> Result<Opened, i32> {
    let (verb_name, label, state) = open_env(verb)?;
    let grammar = env::grammar(&verb_name, &state.module)?;
    Ok(Opened {
        verb_name,
        label,
        state,
        grammar,
    })
}

fn finish(opened: Opened, request: Request) -> i32 {
    let result = write::run(
        &opened.grammar,
        &opened.state.doorway,
        &opened.state.scratch,
        &opened.verb_name,
        &opened.label,
        &request,
    );
    finish_result(&opened.verb_name, result)
}

fn finish_result(verb_name: &str, result: Result<Vec<u8>, Failure>) -> i32 {
    match result {
        Ok(answer) => {
            env::out(&answer);
            0
        }
        Err(Failure { rc, raw, line }) => {
            if !raw.is_empty() {
                let _ = std::io::Write::write_all(&mut std::io::stderr(), &raw);
            }
            if let Some(line) = line {
                let _ = writeln_line(verb_name, &line);
            }
            rc
        }
    }
}

fn writeln_line(verb_name: &str, line: &str) -> std::io::Result<()> {
    use std::io::Write;
    writeln!(std::io::stderr(), "{verb_name}: {line}")
}

fn payload(verb_name: &str) -> Option<Vec<u8>> {
    if std::io::stdin().is_terminal() {
        env::refuse_line(
            verb_name,
            1,
            "the content comes on stdin (ERR_INVALID_ARGUMENT)",
        );
        return None;
    }
    let mut bytes = Vec::new();
    if std::io::stdin().read_to_end(&mut bytes).is_err() {
        env::refuse_line(verb_name, 2, "cannot read its stdin (ERR_STORAGE_READ)");
        return None;
    }
    Some(bytes)
}

fn read_stdin_action(parsed: &mut Parsed, verb: &'static Verb) -> Result<(), i32> {
    let Some(field) = parsed.controls.stdin_field.clone() else {
        return Ok(());
    };
    if !field
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        let verb_name = env::verb(verb.name);
        return Err(env::refuse_line(
            &verb_name,
            1,
            &format!(
                "unknown option: --stdin={field} (flags: {}) (ERR_INVALID_ARGUMENT)",
                verb.flags
            ),
        ));
    }
    let mut bytes = Vec::new();
    if std::io::stdin().read_to_end(&mut bytes).is_err() {
        return Err(env::refuse_line(
            &env::verb(verb.name),
            2,
            "cannot read its stdin (ERR_STORAGE_READ)",
        ));
    }
    parsed.payload = bytes;
    parsed.actions.push(Action {
        kind: Act::Set,
        field: field.into_bytes(),
        value: Vec::new(),
    });
    parsed.stdin_action = Some(parsed.actions.len() - 1);
    Ok(())
}
