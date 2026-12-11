//! ctx unit bootstrap: the unit created whole at A1 with its first anchor, an empty backlog and
//! knowledge, its state printed, and the first task declared next. The app parses today's
//! arguments, the core decides and asks the version-control question and the unit's keys as
//! lacks, the shared loop answers by git's status and the storage layer, lands the four fresh
//! artifacts, and the core answers the state; this file makes today's text and exit code.

use std::io::Write;

use ctx_core::contract::{Refusal, ERR_ENTITY_EXISTS};
use ctx_core::job::{Attention, Bootstrap, Caller, Job, Repos};
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::text::trimb as trim;
use ctx_record::views::Inputs as ViewInputs;

use super::wire::{self, cat, line, out};
use super::write_wire;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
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
    let repos = match repos_arg(args.get(2)) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    // today's payload built its first key before the call, making the verb's scratch; the values
    // keep their UTF-8 checks under the payload keys this verb wrote them as
    if let Some(rc) = write_wire::scratch(root) {
        return rc;
    }
    if !wire::utf8_ok(objective) {
        return field_utf8(b"objective");
    }
    for (i, name) in repos.iter().enumerate() {
        if !wire::utf8_ok(name) {
            return field_utf8(&cat(&[b"repos.", (i + 1).to_string().as_bytes()]));
        }
    }
    let job = Job::Bootstrap(Bootstrap {
        caller: Caller::default(),
        unit: slug.clone(),
        objective: Some(objective.clone()),
        attention: Attention::Derived,
        repos: Repos::Handed(repos),
    });
    // the moved path owns the signal cleanup: the loop registers the turn it holds and this
    // handler removes it before the process ends by the signal, as the record engine's Work did
    crate::signals::arm();
    let store = Store::open(root, b"unit");
    let bin = ctx_storage::drawer::engine_bin(&inputs.drawer);
    match Loop::new(store, inputs.who, bin).run(&job) {
        Outcome::Answered {
            answer, landing, ..
        } => {
            // today's state view over the record's data protocol, then the verb's next line, then
            // the notice the storage relayed
            let view = ViewInputs {
                view: b"state".to_vec(),
                path: b"state".to_vec(),
                ..ViewInputs::default()
            };
            match wire::view(&answer.wire(), &view) {
                Ok(r) => {
                    out(&r.out);
                    let _ = std::io::stderr().write_all(&r.err);
                    if r.rc != 0 {
                        return r.rc;
                    }
                }
                Err(rc) => return rc,
            }
            out(b"next: declare the first task\n");
            if landing.notice.is_some() {
                let _ = std::io::stderr().write_all(wire::DEPRECATED_WARNING);
            }
            0
        }
        Outcome::Refused(r) => {
            // today's rewrite of the record's exists refusal, the one failure the verb words
            if r.code == ERR_ENTITY_EXISTS {
                line(&cat(&[b"ERROR: already exists: unit ", slug]));
                return 1;
            }
            // a failed read ends with the storage's own code and today's store_fail line
            if let Some(f) = &r.read {
                let (rc, err) = store_fail(
                    b"session.create",
                    f.code,
                    &f.line,
                    b"store.list",
                    b"the storage layer list failed (ERR_STORAGE_READ)",
                );
                let _ = std::io::stderr().write_all(&err);
                return rc;
            }
            let _ = std::io::stderr().write_all(&refusal_line(&r));
            code_class(r.code.as_bytes())
        }
        Outcome::LandingRefused { refusal, .. } => {
            let _ = std::io::stderr().write_all(&landing_line(&refusal));
            landing_class(&refusal)
        }
        Outcome::TurnFailed(f) => {
            let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
            let _ = std::io::stderr().write_all(&cat(&[b"session.create: error: ", msg]));
            f.rc
        }
        // the verb asks for nothing this build refuses to carry out, and a landed plan always
        // brings its answer; a run that answers otherwise is a contract breach, not a refusal
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => {
            line(b"session.create: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)");
            2
        }
    }
}

fn usage() -> i32 {
    wire::usage(&[
        b"Usage: ctx unit bootstrap <slug> \"<objective>\" [<repos>]",
        b"help: ctx unit help",
    ])
}

/// Today's optional repos argument: the two one-line refusals, the bracket and quote refusals,
/// then the comma split with its blanks trimmed; an empty or blank value is no list.
fn repos_arg(given: Option<&Vec<u8>>) -> Result<Vec<Vec<u8>>, i32> {
    let Some(given) = given else {
        return Ok(Vec::new());
    };
    if let Some(rc) = write_wire::no_nl(b"repos", given) {
        return Err(rc);
    }
    if let Some(rc) = write_wire::no_cr(given, b"repos") {
        return Err(rc);
    }
    if !given.iter().any(|&c| !matches!(c, b' ' | b'\t')) {
        return Ok(Vec::new());
    }
    if let Some(c) = given.iter().find(|c| matches!(c, b'[' | b']')) {
        line(&cat(&[b"ERROR: bracket in repos: ", &[*c]]));
        return Err(1);
    }
    if let Some(c) = given.iter().find(|c| matches!(c, b'"' | b'\'')) {
        line(&cat(&[b"ERROR: quote in repos: ", &[*c]]));
        return Err(1);
    }
    let mut repos = Vec::new();
    for name in given.split(|&c| c == b',') {
        let name = trim(name);
        if !name.is_empty() {
            repos.push(name.to_vec());
        }
    }
    Ok(repos)
}

/// Today's payload UTF-8 refusal, its key named exactly as the payload key was.
fn field_utf8(key: &[u8]) -> i32 {
    line(&cat(&[
        b"bootstrap: error: ",
        key,
        b" is not valid UTF-8 (ERR_INVALID_ARGUMENT)",
    ]));
    1
}

/// A refusal's one line: `<label>: error: <reason> (<code>)`.
fn refusal_line(r: &Refusal) -> Vec<u8> {
    cat(&[
        &r.label.bytes(),
        b": error: ",
        &r.reason,
        b" (",
        r.code.as_bytes(),
        b")\n",
    ])
}

/// A landing refusal's one line, today's store_fail shape: the driver's message body exactly as
/// it printed it, its own trailing code included, under the verb's function label.
fn landing_line(r: &Refusal) -> Vec<u8> {
    cat(&[&r.label.bytes(), b": error: ", &r.reason, b"\n"])
}

/// The exit class of a landing refusal: the driver's own trailing code when its message carries
/// one, else the storage write class.
fn landing_class(r: &Refusal) -> i32 {
    trailing_code(&r.reason).map_or_else(|| code_class(r.code.as_bytes()), code_class)
}

/// The `(ERR_...)` code a driver's message ends with.
fn trailing_code(msg: &[u8]) -> Option<&[u8]> {
    let body = msg.strip_suffix(b")")?;
    let open = body.iter().rposition(|&c| c == b'(')?;
    if open > 0 && body[open - 1] == b' ' && body[open + 1..].starts_with(b"ERR_") {
        Some(&body[open + 1..])
    } else {
        None
    }
}

/// The exit class a code names: the storage, driver, and capability failures are 2, the rest 1.
fn code_class(code: &[u8]) -> i32 {
    if code.starts_with(b"ERR_STORAGE_")
        || code.starts_with(b"ERR_DRIVER_")
        || code.starts_with(b"ERR_CAPABILITY_")
    {
        2
    } else {
        1
    }
}

/// Today's store_fail: the store call's own message, the driver resolver's line, or the fixed
/// fallback, under the function's label, with the storage's own exit code.
fn store_fail(
    label: &[u8],
    rc: i32,
    stderr: &[u8],
    store_fn: &[u8],
    fallback: &[u8],
) -> (i32, Vec<u8>) {
    let mut msg: Vec<u8> = Vec::new();
    let prefix = cat(&[store_fn, b": error: "]);
    for line in stderr.split(|&c| c == b'\n') {
        if let Some(m) = line.strip_prefix(prefix.as_slice()) {
            msg = m.to_vec();
            break;
        }
    }
    if msg.is_empty() {
        if let Some(first) = stderr.split(|&c| c == b'\n').next() {
            if first.starts_with(b"driver-resolver: ") {
                msg = first.to_vec();
            }
        }
    }
    if msg.is_empty() {
        msg = fallback.to_vec();
    }
    (rc, cat(&[label, b": error: ", &msg, b"\n"]))
}
