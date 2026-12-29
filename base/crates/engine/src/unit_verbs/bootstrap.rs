//! ctx unit bootstrap: the unit created whole at A1 with its first anchor, an empty backlog and
//! knowledge, its state printed, and the first task declared next. The app parses today's
//! arguments, the core decides and asks the version-control question and the unit's keys as
//! lacks, the shared loop answers by git's status and the storage layer, lands the four fresh
//! artifacts, and the core answers the state; this file makes today's text and exit code.

use crate::stream::Output;
use crate::views::Inputs as ViewInputs;
use ctx_core::contract::ERR_ENTITY_EXISTS;
use ctx_core::job::{Attention, Bootstrap, Caller, Job, Repos};
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};
use ctx_record::text::trimb as trim;

use super::records_wire;
use super::wire::{self, cat, line, out};
use super::write_wire;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if let Some(flag) = super::alias::positional_flag(args) {
        return super::alias::refuse_positional_flag(
            b"bootstrap",
            &flag,
            b"write the objective by place: ctx unit bootstrap <slug> \"<objective>\" [<repos>]",
            sink,
        );
    }
    let word = args.first().map(Vec::as_slice).unwrap_or(b"");
    if records_wire::unit_takes_records(inputs, word) {
        return record_run(inputs, args, sink);
    }
    let root = &inputs.root[..];
    if args.len() < 2 || args.len() > 3 {
        return usage(sink);
    }
    let (slug, objective) = (&args[0], &args[1]);
    if !wire::slug_ok(slug) {
        return usage(sink);
    }
    if let Some(rc) = write_wire::want_objective(objective, sink) {
        return rc;
    }
    let repos = match repos_arg(args.get(2), sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    // today's payload built its first key before the call, making the verb's scratch; the values
    // keep their UTF-8 checks under the payload keys this verb wrote them as
    if let Some(rc) = write_wire::scratch(root, sink) {
        return rc;
    }
    if !wire::utf8_ok(objective) {
        return field_utf8(b"objective", sink);
    }
    for (i, name) in repos.iter().enumerate() {
        if !wire::utf8_ok(name) {
            return field_utf8(&cat(&[b"repos.", (i + 1).to_string().as_bytes()]), sink);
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
    match Loop::new(store, inputs.who, bin, ctx_storage::LOCK_WAIT).run(&job) {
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
            match wire::view(&answer.wire(), &view, sink) {
                Ok(r) => {
                    out(&r.out, sink);
                    sink.err(&r.err);
                    if r.rc != 0 {
                        return r.rc;
                    }
                }
                Err(rc) => return rc,
            }
            out(b"next: declare the first task\n", sink);
            if landing.notice.is_some() {
                sink.err(wire::DEPRECATED_WARNING);
            }
            0
        }
        Outcome::Refused(r) => {
            // today's rewrite of the record's exists refusal, the one failure the verb words
            if r.code == ERR_ENTITY_EXISTS {
                line(&cat(&[b"ERROR: already exists: unit ", slug]), sink);
                return 1;
            }
            sink.err(&refusal::line(&r, Form::Line));
            refusal::exit_class(&r)
        }
        Outcome::LandingRefused { refusal, .. } => {
            sink.err(&refusal::line(&refusal, Form::Line));
            refusal::exit_class(&refusal)
        }
        Outcome::TurnFailed(f) => {
            let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
            sink.err(&cat(&[b"session.create: error: ", msg]));
            f.rc
        }
        // the verb asks for nothing this build refuses to carry out, and a landed plan always
        // brings its answer; a run that answers otherwise is a contract breach, not a refusal
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => {
            line(b"session.create: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)", sink);
            2
        }
    }
}

/// The quiet alias on a record-shaped drawer: `ctx unit begin <slug> --objective="..."` with the
/// old repos argument carried at birth into the unit's repos field (a compatibility fill).
fn record_run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if args.len() < 2 || args.len() > 3 {
        return usage(sink);
    }
    let (slug, objective) = (&args[0], &args[1]);
    if !wire::slug_ok(slug) {
        return usage(sink);
    }
    if let Some(rc) = write_wire::want_objective(objective, sink) {
        return rc;
    }
    let repos = match repos_arg(args.get(2), sink) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    if !wire::utf8_ok(objective) {
        return field_utf8(b"objective", sink);
    }
    for (i, name) in repos.iter().enumerate() {
        if !wire::utf8_ok(name) {
            return field_utf8(&cat(&[b"repos.", (i + 1).to_string().as_bytes()]), sink);
        }
    }
    let mut flags = vec![super::alias::value_flag(b"objective", objective)];
    for repo in &repos {
        flags.push(super::alias::value_flag(b"repos", repo));
    }
    let job = Job::RecordUnitBegin(super::alias::job(inputs, vec![slug.clone()], flags, false));
    super::alias::run(inputs, &job, sink)
}

fn usage(sink: &mut Output) -> i32 {
    wire::usage(
        &[
            b"Usage: ctx unit bootstrap <slug> \"<objective>\" [<repos>]",
            b"help: ctx unit help",
        ],
        sink,
    )
}

/// Today's optional repos argument: the two one-line refusals, the bracket and quote refusals,
/// then the comma split with its blanks trimmed; an empty or blank value is no list.
fn repos_arg(given: Option<&Vec<u8>>, sink: &mut Output) -> Result<Vec<Vec<u8>>, i32> {
    let Some(given) = given else {
        return Ok(Vec::new());
    };
    if let Some(rc) = write_wire::no_nl(b"repos", given, sink) {
        return Err(rc);
    }
    if let Some(rc) = write_wire::no_cr(given, b"repos", sink) {
        return Err(rc);
    }
    if !given.iter().any(|&c| !matches!(c, b' ' | b'\t')) {
        return Ok(Vec::new());
    }
    if let Some(c) = given.iter().find(|c| matches!(c, b'[' | b']')) {
        line(&cat(&[b"ERROR: bracket in repos: ", &[*c]]), sink);
        return Err(1);
    }
    if let Some(c) = given.iter().find(|c| matches!(c, b'"' | b'\'')) {
        line(&cat(&[b"ERROR: quote in repos: ", &[*c]]), sink);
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
fn field_utf8(key: &[u8], sink: &mut Output) -> i32 {
    line(
        &cat(&[
            b"bootstrap: error: ",
            key,
            b" is not valid UTF-8 (ERR_INVALID_ARGUMENT)",
        ]),
        sink,
    );
    1
}
