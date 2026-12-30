//! The engine rhythm verbs' failed-read lines under the failing driver seam carried on the edge,
//! and the configuration writer's storage-line relay.

#![cfg(test)]

mod support;

use std::sync::Arc;

use ctx_engine::stream::Output;
use ctx_storage::front::{DriverCall, DriverSeam, DriverValue};
use ctx_storage::posix::Answer;

struct FaultDriver;

impl DriverValue for FaultDriver {
    fn call(&self, call: DriverCall<'_>) -> Answer {
        let method = call.args.first().cloned().unwrap_or_default();
        let mut stderr = method;
        stderr.extend_from_slice(b": error: driver refused (ERR_STORAGE_READ)\n");
        Answer {
            rc: 2,
            stdout: Vec::new(),
            stderr,
        }
    }
}

fn fault_inputs(case: &support::Case) -> ctx_engine::inputs::Inputs {
    let mut inputs = case.inputs();
    inputs.edge.driver = Some(DriverSeam(Arc::new(FaultDriver)));
    inputs
}

#[test]
fn rhythm_verbs_print_the_storage_line_under_their_own_labels() {
    let _serial = support::serial();
    let case = support::case("read-carriers-rhythm");
    case.plant_rhythm_module();
    let inputs = fault_inputs(&case);

    let mut out = Output::capture();
    assert_eq!(
        ctx_engine::rhythm_verbs::list::run(&inputs, &[], &mut out),
        2
    );
    assert_eq!(
        out.err_text(),
        b"rhythm.list: error: driver refused (ERR_STORAGE_READ)\n"
    );

    let mut out = Output::capture();
    assert_eq!(
        ctx_engine::rhythm_verbs::show::run(&inputs, &[b"probe".to_vec()], &mut out),
        2
    );
    assert_eq!(
        out.err_text(),
        b"rhythm show: error: driver refused (ERR_STORAGE_READ)\n"
    );

    let mut out = Output::capture();
    assert_eq!(
        ctx_engine::rhythm_verbs::current::run(&inputs, &[b"u".to_vec()], &mut out),
        2
    );
    assert_eq!(
        out.err_text(),
        b"rhythm.current: error: driver refused (ERR_STORAGE_READ)\n"
    );

    let _ = std::fs::remove_dir_all(&case.root);
}
