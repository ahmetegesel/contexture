//! The upgrade hook's returned record lists: split the hook's standard output at blank lines,
//! trim each list, and land every list through the shared record door as migrated records under
//! the migration's freeze token (the token travels as a value to the resolver child alone). A
//! landing refusal prints the pinned migration line and leaves the step unstamped.

use ctx_core::contract::Answer;
use ctx_record::store::Store;
use ctx_storage::sys::q;

use crate::listing::Drawer;
use crate::stream::{Output, To};

/// Split one upgrade hook's standard output into record-write lists at blank lines. Each list is
/// trimmed of surrounding blank space; a blank line separates lists. An empty standard output
/// answers no lists; bytes holding no non-blank line leave one empty list so the record door's
/// own empty-request refusal names it.
pub(crate) fn split_lists(stdout: &[u8]) -> Vec<Vec<u8>> {
    let mut lists: Vec<Vec<u8>> = Vec::new();
    let mut cur: Vec<u8> = Vec::new();
    for raw in stdout.split(|&c| c == b'\n') {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if line.trim_ascii().is_empty() {
            if !cur.is_empty() {
                lists.push(cur.trim_ascii().to_vec());
                cur.clear();
            }
        } else {
            if !cur.is_empty() {
                cur.push(b'\n');
            }
            cur.extend_from_slice(line);
        }
    }
    if !cur.is_empty() {
        lists.push(cur.trim_ascii().to_vec());
    }
    if !stdout.is_empty() && lists.is_empty() {
        lists.push(stdout.trim_ascii().to_vec());
    }
    lists
}

fn landing_refusal(module: &[u8], line: &[u8], sink: &mut Output) -> i32 {
    super::refuse_now(
        1,
        super::TRANSITION,
        &q(&[
            b"landing the converted records of module '",
            module,
            b"' refused: ",
            line,
            b"; the step is not stamped, so a rerun resumes",
        ]),
        sink,
    )
}

/// Land every record list a module's upgrade hook returned, in order, through the shared record
/// door as migrated records in the module's own namespace, with the freeze token a value of the
/// store. The door's answer lines print to standard output; a refusal stops the landing with the
/// pinned migration line and returns its exit code. Answers the number of lists landed.
pub(crate) fn land_lists(
    d: &Drawer,
    module: &[u8],
    token: Option<&[u8]>,
    stdout: &[u8],
    sink: &mut Output,
) -> Result<usize, i32> {
    let lists = split_lists(stdout);
    let bin = ctx_storage::drawer::engine_bin(&d.dir);
    let who = std::process::id();
    let mut landed = 0usize;
    for wire in lists {
        let store = Store::open(&d.root, module).with_freeze(token.map(|t| t.to_vec()));
        match ctx_record::data_door::migrate(store, who, &bin, module, wire) {
            Ok(done) => match done.answer {
                Answer::RecordVerb { out, err, .. } => {
                    if !err.is_empty() {
                        let line = err.split(|&c| c == b'\n').next().unwrap_or_default();
                        return Err(landing_refusal(module, line, sink));
                    }
                    sink.put(To::Out, &out);
                    landed += 1;
                }
                _ => {
                    return Err(landing_refusal(
                        module,
                        b"the shared loop left no record answer",
                        sink,
                    ))
                }
            },
            Err(f) => {
                let line = f.stderr.split(|&c| c == b'\n').next().unwrap_or_default();
                return Err(landing_refusal(module, line, sink));
            }
        }
    }
    Ok(landed)
}
