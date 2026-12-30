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

type TraceRows = Vec<(Vec<u8>, Vec<u8>)>;

/// The trace rows under one prefix: the listed keys with their stored bytes.
fn read_trace_rows(store: &Store, prefix: &[u8], sink: &mut Output) -> Result<TraceRows, i32> {
    let keys = match store.record_list(prefix) {
        Ok(k) => k,
        Err(f) => {
            sink.err(&f.stderr);
            return Err(f.rc);
        }
    };
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    let vals = {
        let refs: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
        match store.record_get_many(&refs) {
            Ok(v) => v,
            Err(f) => {
                sink.err(&f.stderr);
                return Err(f.rc);
            }
        }
    };
    let mut out = Vec::new();
    for (key, val) in keys.into_iter().zip(vals) {
        if let Some(bytes) = val {
            out.push((key, bytes));
        }
    }
    Ok(out)
}

/// The store declaration's history: `store#containers/<name>` reads the declaration record at
/// `_decl/<name>` (or the legacy declaration when none stands) and its traces under
/// `_trace/_decl/<name>/`, rendered by the core's pure declaration history answer.
fn declaration_history(store: &Store, raw: &[u8], name: &[u8], sink: &mut Output) -> i32 {
    let decl_key = [b"_decl/".as_slice(), name].concat();
    let migrated = match store.record_get(&decl_key) {
        Ok(v) => v,
        Err(f) => {
            sink.err(&f.stderr);
            return f.rc;
        }
    };
    let (current, base) = if migrated.is_some() {
        (migrated, decl_key)
    } else {
        let legacy_key = [b"containers/".as_slice(), name].concat();
        let legacy = match store.get(&legacy_key) {
            Ok(v) => v,
            Err(f) => {
                sink.err(&f.stderr);
                return f.rc;
            }
        };
        (legacy, legacy_key)
    };
    let mut prefix = b"_trace/".to_vec();
    prefix.extend_from_slice(&base);
    prefix.push(b'/');
    let rows = match read_trace_rows(store, &prefix, sink) {
        Ok(r) => r,
        Err(rc) => return rc,
    };
    let removed_key = ctx_core::record_write::trace::removal_key(&base);
    let removed = match store.record_get(&removed_key) {
        Ok(v) => v,
        Err(f) => {
            sink.err(&f.stderr);
            return f.rc;
        }
    };
    match ctx_core::store_decl::declaration_history_lines(
        raw,
        current.as_deref(),
        &rows,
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

/// The store owner's history: its record, its traces under `_trace/<key>/`, and its fixed removal
/// record, rendered by the core's pure store history answer. The store's own record path is read.
fn store_history(inputs: &crate::inputs::Inputs, raw: &[u8], sink: &mut Output) -> i32 {
    let path = raw.strip_prefix(b"store#").unwrap_or_default();
    let segs: Vec<&[u8]> = path.split(|&c| c == b'/').collect();
    let valid = !path.is_empty() && segs.len() == 2 && segs.iter().all(|s| !s.is_empty());
    let store = Store::open(&inputs.opened, &inputs.edge, b"store");
    if valid && segs.first().is_some_and(|s| *s == b"containers") {
        if let Some(name) = segs.get(1) {
            return declaration_history(&store, raw, name, sink);
        }
    }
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
    let mut trace_rows: TraceRows = Vec::new();
    if valid {
        let mut prefix = b"_trace/".to_vec();
        prefix.extend_from_slice(path);
        prefix.push(b'/');
        trace_rows = match read_trace_rows(&store, &prefix, sink) {
            Ok(r) => r,
            Err(rc) => return rc,
        };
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
