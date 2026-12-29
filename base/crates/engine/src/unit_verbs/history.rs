//! ctx unit history: the traces of one thing in place, in order of time.

use ctx_core::job::Job;
use ctx_loop::store::Store;
use ctx_record::refusal::{self, Form};
use ctx_storage::flags::Flag;

use crate::stream::Output;

use super::records_wire;
use super::wire;

const USAGE: &[u8] = b"Usage: ctx unit history <address>";

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[];
    let parsed = match records_wire::parse(args, FLAGS, b"history", b"history", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 1 {
        return wire::usage(&[USAGE, b"help: ctx unit help"], sink);
    }
    if parsed.operands[0].starts_with(b"store#") {
        return store_history(inputs, &parsed.operands[0], sink);
    }
    let job = Job::RecordHistory(records_wire::address_job(inputs, parsed, None, false));
    let run = records_wire::run(inputs, &job);
    records_wire::finish(run, inputs, sink)
}

/// The store owner's history: its record, its traces under `_trace/<key>/`, and its fixed removal
/// record, rendered by the core's pure store history answer. The store's own record path is read.
fn store_history(inputs: &crate::inputs::Inputs, raw: &[u8], sink: &mut Output) -> i32 {
    let path = raw.strip_prefix(b"store#").unwrap_or_default();
    let valid = !path.is_empty()
        && path.split(|&c| c == b'/').count() == 2
        && path.split(|&c| c == b'/').all(|s| !s.is_empty());
    let store = Store::open(&inputs.opened, &inputs.edge, b"store");
    let current = if valid {
        match store.record_get(path) {
            Ok(v) => v,
            Err(f) => {
                sink.err(&f.stderr);
                return f.rc;
            }
        }
    } else {
        None
    };
    let mut trace_rows: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    if valid {
        let mut prefix = b"_trace/".to_vec();
        prefix.extend_from_slice(path);
        prefix.push(b'/');
        let keys = match store.record_list(&prefix) {
            Ok(k) => k,
            Err(f) => {
                sink.err(&f.stderr);
                return f.rc;
            }
        };
        let refs: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
        if !refs.is_empty() {
            let vals = match store.record_get_many(&refs) {
                Ok(v) => v,
                Err(f) => {
                    sink.err(&f.stderr);
                    return f.rc;
                }
            };
            for (key, val) in keys.into_iter().zip(vals) {
                if let Some(bytes) = val {
                    trace_rows.push((key, bytes));
                }
            }
        }
    }
    let removed = if valid {
        let removal_key = ctx_core::record_write::plan::removal_read_key(path);
        match store.record_get(&removal_key) {
            Ok(v) => v,
            Err(f) => {
                sink.err(&f.stderr);
                return f.rc;
            }
        }
    } else {
        None
    };
    match ctx_core::unit_records::reads::store_history_lines(
        raw,
        path,
        current.as_deref(),
        &trace_rows,
        removed.as_deref(),
    ) {
        Ok(out) => {
            sink.out(&out);
            0
        }
        Err(r) => {
            sink.err(&refusal::line(&r, Form::Refused));
            refusal::exit_class(&r)
        }
    }
}
