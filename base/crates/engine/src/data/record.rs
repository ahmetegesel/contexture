//! The private doorway's typed record read: a record of the caller's own namespace keyed by its
//! data file's pattern. record-get answers the stored record bytes, or the removed address's
//! answer line from its fixed removal record. The operation is the core's own record decision,
//! carried by the shared loop: the app keeps the arguments and today's bytes.

use ctx_core::contract::{Answer, DataAnswer, Key};
use ctx_core::job::{Caller, DataJob, DataOp, Job};
use ctx_core::store_text::{list_names, parse as parse_record};
use ctx_loop::store::Store;
use ctx_record::data_door;
use ctx_storage::records;
use ctx_storage::sys::q;

use crate::stream::Output;

use super::{fail, out, Call};

fn label(verb: &[u8]) -> Vec<u8> {
    q(&[b"record-", verb])
}

/// One operation through the pure core and the shared loop, its answer as data; a refusal prints
/// byte for byte as the storage or the one renderer worded it.
fn run(c: &Call, op: DataOp, sink: &mut Output) -> Result<DataAnswer, i32> {
    let job = Job::Data(DataJob {
        caller: Caller::module(c.ns.clone()),
        namespace: c.ns.clone(),
        op,
    });
    let store = Store::open(&c.inputs.opened, &c.inputs.edge, &c.ns);
    match data_door::run(store, c.inputs.who, &[], &job) {
        Ok(done) => match done.answer {
            Answer::Data(data) => Ok(data),
            _ => Err(2),
        },
        Err(f) => {
            sink.err(&f.stderr);
            Err(f.rc)
        }
    }
}

pub fn get(c: &Call, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let lbl = label(b"get");
    let (mut json, mut key) = (false, None);
    for a in args {
        match a.as_slice() {
            b"--json" => json = true,
            _ if a.first() == Some(&b'-') => {
                return fail(
                    1,
                    &q(&[&lbl, b": unknown argument '", a, b"' (--json)"]),
                    sink,
                )
            }
            _ if key.is_some() => return fail(1, &q(&[&lbl, b": reads one key"]), sink),
            _ => key = Some(a.clone()),
        }
    }
    let Some(key) = key else {
        return fail(1, &q(&[&lbl, b" takes the key"]), sink);
    };
    match run(
        c,
        DataOp::RecordGet {
            key: Key::new(key.clone()),
        },
        sink,
    ) {
        Ok(DataAnswer::RecordGot {
            namespace,
            key: stored,
            record,
        }) => {
            if !json {
                out(&record, sink);
                return 0;
            }
            let parsed = parse_record(&record).unwrap_or_default();
            let mut line = q(&[
                b"{\"namespace\":",
                &records::jesc(&namespace),
                b",\"key\":",
                &records::jesc(stored.as_bytes()),
                b",\"record\":",
            ]);
            line.extend_from_slice(&parsed.json(&list_names(&c.fields)));
            line.extend_from_slice(b"}\n");
            out(&line, sink);
            0
        }
        Ok(DataAnswer::RecordRemoved { line }) => {
            out(&line, sink);
            0
        }
        Ok(_) => 2,
        Err(rc) => rc,
    }
}
