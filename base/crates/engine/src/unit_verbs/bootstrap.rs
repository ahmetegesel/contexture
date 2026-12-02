//! ctx unit bootstrap: the unit created whole at A1 with its first anchor, an empty backlog and
//! knowledge, its state printed, and the first task declared next.

use std::io::Write;
use std::process::{Command, Stdio};

use ctx_record::views::Inputs;

use super::wire::{self, cat, line, out};
use super::write_wire::{self, Payload};

pub fn run(root: &[u8], args: &[Vec<u8>]) -> i32 {
    if args.len() < 2 || args.len() > 3 {
        return usage();
    }
    let (slug, objective) = (&args[0], &args[1]);
    if !wire::slug_ok(slug) {
        return usage();
    }
    if let Some(rc) = write_wire::want_objective(objective) {
        return rc;
    }
    let mut repos: Vec<&[u8]> = Vec::new();
    if let Some(given) = args.get(2) {
        if let Some(rc) = write_wire::no_nl(b"repos", given) {
            return rc;
        }
        if let Some(rc) = write_wire::no_cr(given, b"repos") {
            return rc;
        }
        if !given.iter().any(|&c| !matches!(c, b' ' | b'\t')) {
            repos.clear();
        } else {
            if let Some(c) = given.iter().find(|c| matches!(c, b'[' | b']')) {
                line(&cat(&[b"ERROR: bracket in repos: ", &[*c]]));
                return 1;
            }
            if let Some(c) = given.iter().find(|c| matches!(c, b'"' | b'\'')) {
                line(&cat(&[b"ERROR: quote in repos: ", &[*c]]));
                return 1;
            }
            for name in given.split(|&c| c == b',') {
                let name = trim(name);
                if !name.is_empty() {
                    repos.push(name);
                }
            }
        }
    }
    let mut p = Payload::new(b"bootstrap");
    let staged = p
        .kv(root, b"objective", objective)
        .and_then(|_| p.list(root, b"repos", &repos))
        .and_then(|_| {
            let att = cat(&[
                b"fresh unit; objective: ",
                objective,
                b"; git: ",
                &gitstate(root),
            ]);
            p.kv(root, b"attention", &att)
        });
    if let Err(rc) = staged {
        return rc;
    }
    let a = wire::call(root, b"session.create", slug, &[], p.into_map());
    if a.rc == 1 && wire::err_has(&a, b"ERR_ENTITY_EXISTS") {
        line(&cat(&[b"ERROR: already exists: unit ", slug]));
        return 1;
    }
    if a.rc != 0 {
        return wire::through(&a);
    }
    match wire::view(
        &a.out,
        &Inputs {
            view: b"state".to_vec(),
            path: b"state".to_vec(),
            ..Inputs::default()
        },
    ) {
        Ok(r) => {
            wire::out(&r.out);
            let _ = std::io::stderr().write_all(&r.err);
            if r.rc != 0 {
                return r.rc;
            }
        }
        Err(rc) => return rc,
    }
    out(b"next: declare the first task\n");
    let _ = std::io::stderr().write_all(&a.err);
    0
}

fn usage() -> i32 {
    wire::usage(&[
        b"Usage: ctx unit bootstrap <slug> \"<objective>\" [<repos>]",
        b"help: ctx unit help",
    ])
}

/// A repository name's blanks, the script's trim of a space and a tab at either end.
fn trim(v: &[u8]) -> &[u8] {
    let mut a = 0;
    let mut b = v.len();
    while a < b && matches!(v[a], b' ' | b'\t') {
        a += 1;
    }
    while b > a && matches!(v[b - 1], b' ' | b'\t') {
        b -= 1;
    }
    &v[a..b]
}

/// The branch line of git status, "none" outside a repository: the bootstrap help states the
/// attention line's git reading, so the verb starts the machine's git as the script did.
fn gitstate(root: &[u8]) -> Vec<u8> {
    let mut c = Command::new("git");
    c.args(["-C", "."])
        .args(["status", "-sb"])
        .current_dir(ctx_storage::sys::path_of(root))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    ctx_storage::entry::child(&mut c);
    let Ok(o) = c.output() else {
        return b"none".to_vec();
    };
    if !o.status.success() {
        return b"none".to_vec();
    }
    let first = o.stdout.split(|&c| c == b'\n').next().unwrap_or_default();
    let first = first.strip_prefix(b"##").unwrap_or(first);
    let mut a = 0;
    while a < first.len() && matches!(first[a], b' ' | b'\t') {
        a += 1;
    }
    if a == first.len() {
        return b"none".to_vec();
    }
    first[a..].to_vec()
}
