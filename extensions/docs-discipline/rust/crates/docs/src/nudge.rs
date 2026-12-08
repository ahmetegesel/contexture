//! `ctx docs nudge <unit> [--task=<slug>]... [<repo>...]` or `ctx docs nudge <backlog-file>
//! <repo>...`: the unit form reads its tasks through `ctx unit` and prints one nudge block per
//! task, behind one conventions line when the corpus holds `workspace/conventions`; the
//! backlog-file form reads a backlog outside the record and refuses the task flag.

use std::ffi::OsString;
use std::io::Write;
use std::process::{Command, Stdio};

use docs_core::nudge::{self, Spec};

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
        let out = nudge::run(&Spec {
            task: &task,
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
    let docs = match select::select(&verb_name, &state, true, &repos) {
        Ok(docs) => docs,
        Err(rc) => return rc,
    };
    if tasks.is_empty() {
        match unit_output(
            &state,
            &[
                b"unit",
                b"task",
                b"list",
                first.as_bytes(),
                b"--status=progress",
            ],
        ) {
            Ok(out) => {
                for line in String::from_utf8_lossy(&out).lines() {
                    let trimmed = line.trim_start();
                    let Some(rest) = trimmed.strip_prefix("[IN_PROGRESS] ") else {
                        continue;
                    };
                    let Some(slug) = rest.split(':').next() else {
                        continue;
                    };
                    let slug = slug.trim();
                    if !slug.is_empty() {
                        tasks.push(slug.to_string());
                    }
                }
            }
            Err(rc) => return rc,
        }
    }
    if tasks.is_empty() {
        return 0;
    }
    let mut task_blocks: Vec<Vec<u8>> = Vec::new();
    for slug in &tasks {
        let mut address = first.clone();
        address.push_str("/task/");
        address.push_str(slug);
        match unit_output(&state, &[b"unit", b"get", address.as_bytes()]) {
            Ok(out) => task_blocks.push(out),
            Err(rc) => return rc,
        }
    }
    if docs.iter().any(|item| item.key == b"workspace/conventions") {
        env::out(CONVENTIONS_LINE);
    }
    for task in &task_blocks {
        let out = nudge::run(&Spec {
            task,
            docs: &docs,
            force: true,
        });
        env::out(&out);
    }
    0
}

/// The shell's `docs_file_form`: a first argument holding a slash or ending in `.md` is a file.
fn file_form(arg: &str) -> bool {
    arg.contains('/') || arg.ends_with(".md")
}

/// One `ctx unit` call, its stderr passed through on a refusal.
fn unit_output(state: &env::Env, args: &[&[u8]]) -> Result<Vec<u8>, i32> {
    let mut command = Command::new(state.doorway.ctx());
    for arg in args {
        command.arg(os_arg(arg));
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
            // the shell let the unit verb's stderr pass whether it succeeded or refused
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

fn os_arg(arg: &[u8]) -> OsString {
    #[cfg(unix)]
    {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        OsStr::from_bytes(arg).to_os_string()
    }
    #[cfg(not(unix))]
    {
        OsString::from(String::from_utf8_lossy(arg).into_owned())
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
}
