//! The diagnose verb's resolver questions over the opened store in process: the capability
//! handshake, the health probe, the leftovers probe, and the mode registry, answered through
//! the front door with no process started and no environment read per call.

use ctx_core::contract::ResolverAnswer;
use ctx_storage::front::{Admission, OpenedCall};
use ctx_storage::posix::{Answer, Sink};

use crate::store::Store;

/// One front door command from the opened store, its answer as values.
pub fn call(store: &Store, method: &[u8], args: &[&[u8]]) -> ResolverAnswer {
    let mut argv: Vec<Vec<u8>> = Vec::with_capacity(args.len() + 1);
    argv.push(method.to_vec());
    argv.extend(args.iter().map(|a| a.to_vec()));
    let mut reader: &[u8] = b"";
    let answer = store.opened().call(
        store.edge(),
        OpenedCall {
            admission: Admission::Module,
            args: &argv,
            input: &mut reader,
            move_token: store.edge().move_token.clone(),
            help: None,
            env_driver: None,
            nonce: store.next_nonce(),
            arm: None,
            driver: None,
            out: Sink::capture(),
            err: Sink::capture(),
        },
    );
    map_answer(answer)
}

/// The driver's mode registry, empty when the call does not answer, as the app read it today.
pub fn modes(store: &Store) -> Vec<u8> {
    let r = call(store, b"modes", &[]);
    if r.code == 0 {
        r.out
    } else {
        Vec::new()
    }
}

/// A front door answer as the diagnose contract's resolver answer: its exit code, answer bytes,
/// and error bytes.
pub fn map_answer(answer: Answer) -> ResolverAnswer {
    ResolverAnswer {
        code: answer.rc,
        out: answer.stdout,
        err: answer.stderr,
    }
}

#[cfg(test)]
mod tests {
    use super::map_answer;
    use ctx_core::contract::ResolverAnswer;
    use ctx_storage::posix::Answer;

    #[test]
    fn a_front_answer_maps_its_code_out_and_err_in_order() {
        let mapped = map_answer(Answer {
            rc: 2,
            stdout: b"answer bytes\n".to_vec(),
            stderr: b"error bytes\n".to_vec(),
        });
        assert_eq!(
            mapped,
            ResolverAnswer {
                code: 2,
                out: b"answer bytes\n".to_vec(),
                err: b"error bytes\n".to_vec(),
            }
        );
        let zero = map_answer(Answer {
            rc: 0,
            stdout: b"ok\n".to_vec(),
            stderr: Vec::new(),
        });
        assert_eq!(
            zero,
            ResolverAnswer {
                code: 0,
                out: b"ok\n".to_vec(),
                err: Vec::new(),
            }
        );
    }
}
