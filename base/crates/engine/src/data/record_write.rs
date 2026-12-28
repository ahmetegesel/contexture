//! The private doorway's record-write operation: the whole request on standard input, the clock
//! reading and date the door lands with, and the shared loop's checked, no-hooks record door.
//! The app reads the request whole and prints the door's answer lines in request order.

use std::io::Read;

use ctx_core::contract::{Answer, DataAnswer};
use ctx_core::job::{Caller, DataJob, DataOp, Job};
use ctx_loop::store::Store;
use ctx_record::data_door;

use crate::stream::Output;

use super::{fail, out, Call};

pub fn write(c: &Call, dir: &[u8], args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if !args.is_empty() {
        return fail(
            1,
            b"record-write takes no argument (the request is on stdin)",
            sink,
        );
    }
    let mut wire = Vec::new();
    if std::io::stdin().read_to_end(&mut wire).is_err() {
        return fail(2, b"record-write cannot read the request on stdin", sink);
    }
    let job = Job::RecordWrite(DataJob {
        caller: Caller::given(c.ns.clone()),
        namespace: c.ns.clone(),
        op: DataOp::RecordWrite {
            wire,
            now: c.inputs.now.clone(),
            date: c.inputs.date.clone(),
        },
    });
    let store = Store::open(&c.inputs.root, &c.ns);
    let bin = ctx_storage::drawer::engine_bin(dir);
    match data_door::run(store, c.inputs.who, &bin, &job) {
        Ok(done) => match done.answer {
            Answer::Data(DataAnswer::RecordWrote { lines }) => {
                out(&lines, sink);
                0
            }
            _ => 2,
        },
        Err(f) => {
            sink.err(&f.stderr);
            f.rc
        }
    }
}
