//! The rhythm module's verbs answered from the pure core and the shared loop over the rhythm
//! module's own records: list, show, and current read the effective copies and the unit's
//! rhythm_stamp field; write and remove write the workspace's own copy through the shared record
//! write plan.

pub mod current;
pub mod list;
pub mod remove;
pub mod show;
pub mod write;

use ctx_core::contract::Answer as CoreAnswer;
use ctx_core::job::Job;
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};

use crate::stream::Output;
use crate::unit_verbs::wire::{self, cat, line};

pub(crate) const MISSING_UNIT: &[u8] = b"refused: current: unit ";

/// Print `ctx rhythm current`'s missing-unit refusal.
pub(crate) fn current_missing(unit: &[u8], sink: &mut Output) -> i32 {
    sink.err(&cat(&[
        MISSING_UNIT,
        unit,
        b" names nothing; check the name (ctx unit list)\n",
    ]));
    1
}

/// The show verb's missing-name refusal.
pub(crate) fn show_missing(name: &[u8], sink: &mut Output) -> i32 {
    sink.err(&cat(&[
        b"refused: rhythm show: ",
        name,
        b" names no rhythm; see the rhythms (ctx rhythm list)\n",
    ]));
    1
}

/// Run one `ctx rhythm write` or `ctx rhythm remove` record job through the shared loop in the
/// rhythm module's own namespace, printing the core's answer bytes, the refusal's refused form,
/// or the loop's failure.
pub(crate) fn run_record_job(inputs: &crate::inputs::Inputs, job: &Job, sink: &mut Output) -> i32 {
    crate::signals::arm();
    let store = Store::open(
        &inputs.opened,
        &inputs.edge,
        ctx_core::rhythm_records::RHYTHM_NS,
    );
    let bin = inputs.ctx_bin.clone();
    match Loop::new(store, inputs.who, bin, ctx_storage::LOCK_WAIT).run(job) {
        Outcome::Answered {
            answer, landing, ..
        } => match answer {
            CoreAnswer::RecordVerb { out, err, .. } => {
                if !err.is_empty() {
                    sink.err(&err);
                }
                sink.out(&out);
                if landing.notice.is_some() {
                    sink.err(&wire::warning(landing.notice));
                }
                0
            }
            _ => {
                line(
                    b"rhythm: error: the shared loop answered another verb (ERR_CAPABILITY_UNSUPPORTED)",
                    sink,
                );
                2
            }
        },
        Outcome::Refused(r) => {
            sink.err(&refusal::line(&r, Form::Refused));
            refusal::exit_class(&r)
        }
        Outcome::LandingRefused { refusal: r, .. } => {
            sink.err(&refusal::line(&r, Form::Refused));
            refusal::exit_class(&r)
        }
        Outcome::TurnFailed(f) => {
            let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
            sink.err(&cat(&[job.function().name(), b": error: ", msg]));
            f.rc
        }
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => {
            line(
                b"rhythm: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)",
                sink,
            );
            2
        }
    }
}
