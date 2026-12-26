//! The upgrade hook's returned record lists: split the hook's standard output at blank lines,
//! trim each list, and land every list through the shared record door as migrated records under
//! the migration's freeze token (the token travels as a value to the resolver child alone). A
//! landing refusal prints the pinned migration line and leaves the step unstamped.

use ctx_core::contract::Answer;
use ctx_core::record_write::wire::{parse_request, ItemKind, RecordRequest};
use ctx_core::store_rule::key::seg_ok;
use ctx_record::store::Store;
use ctx_storage::sys::{is_file, path_of, q};

use crate::listing::Drawer;
use crate::stream::{Output, To};

/// Whether stored bytes already carry the migrated record's mechanical lines (a record landed by
/// an earlier attempt): a migrated record keeps `_change: "not_said"` and `_version: "1"` at the
/// end, while an old format-1 document has neither. A standing migrated record is left for the
/// door to compare (identical answers unchanged, different refuses); an old document at the same
/// key collides with the incoming record and is moved out of the way (the backup holds it).
fn is_migrated_record(bytes: &[u8]) -> bool {
    bytes.split(|&c| c == b'\n').any(|raw| {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        line.starts_with(b"_version:") || line.starts_with(b"_change:")
    })
}

/// One address's safe segments: every slash-separated piece passes the shared key segment rule,
/// so a wire address can never name a path outside the module's root.
fn address_segments_ok(address: &[u8]) -> bool {
    !address.is_empty() && address.split(|&c| c == b'/').all(seg_ok)
}

/// Remove the old format-1 documents sitting at the incoming record keys of one upgrade hook
/// list, before the migrated landing: the module's primary root and fallback root (when it
/// declares one) map a key to `<workspace>/<root>/<address><suffix>`. Only a regular file that
/// is not already a migrated record is removed; the caller already backed the namespace up.
fn clear_colliding_documents(
    d: &Drawer,
    module: &[u8],
    request: &RecordRequest,
) -> Result<(), Vec<u8>> {
    let (decl, _) =
        ctx_storage::store_data::read_declaration(&d.root, module).map_err(|(_, line)| line)?;
    let mut roots: Vec<&[u8]> = vec![decl.root.as_slice()];
    if !decl.fallback.is_empty() && decl.fallback.as_slice() != decl.root.as_slice() {
        roots.push(decl.fallback.as_slice());
    }
    for item in &request.items {
        if item.kind != ItemKind::Record || !address_segments_ok(&item.address) {
            continue;
        }
        for root in &roots {
            let at = q(&[&d.root, b"/", root, b"/", &item.address, &decl.suffix]);
            if !is_file(&at) {
                continue;
            }
            let Ok(bytes) = std::fs::read(path_of(&at)) else {
                continue;
            };
            if is_migrated_record(&bytes) {
                continue;
            }
            if std::fs::remove_file(path_of(&at)).is_err() {
                return Err(q(&[
                    b"cannot remove the old document '",
                    &item.address,
                    b"' before landing it",
                ]));
            }
        }
    }
    Ok(())
}

/// Split one upgrade hook's standard output into record-write lists at truly empty lines (the
/// separator between lists). An indented blank line belongs to the record it sits in, a block
/// field's empty line carries its two-space indent, so only a zero-byte line separates lists;
/// each list keeps its lines byte for byte. An empty standard output answers no lists; bytes
/// holding no line at all leave one empty list so the record door's own empty-request refusal
/// names it.
pub(crate) fn split_lists(stdout: &[u8]) -> Vec<Vec<u8>> {
    let mut lists: Vec<Vec<u8>> = Vec::new();
    let mut cur: Vec<u8> = Vec::new();
    for raw in stdout.split(|&c| c == b'\n') {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if line.is_empty() {
            if !cur.is_empty() {
                lists.push(cur);
                cur = Vec::new();
            }
        } else {
            if !cur.is_empty() {
                cur.push(b'\n');
            }
            cur.extend_from_slice(line);
        }
    }
    if !cur.is_empty() {
        lists.push(cur);
    }
    if !stdout.is_empty() && lists.is_empty() {
        let blank: Vec<u8> = stdout
            .iter()
            .copied()
            .filter(|&c| !c.is_ascii_whitespace())
            .collect();
        lists.push(blank);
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
        if let Ok(request) = parse_request(&wire) {
            if let Err(line) = clear_colliding_documents(d, module, &request) {
                return Err(landing_refusal(module, &line, sink));
            }
        }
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
