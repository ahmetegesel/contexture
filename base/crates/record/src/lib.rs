//! The unit module's data script: the unit's record operations answered by the pure core and the
//! shared loop through the doors, and the record's data protocol rendered by the one refusal
//! renderer. The document model and the record's text live in the pure core crate; this crate
//! holds the entry, the doors, the renderer, and the store handle the entry opens.

pub use ctx_core::audit;
pub mod data_door;
mod door;
pub mod engine;
pub mod entries_door;
pub mod findings_door;
pub mod lanes_door;
pub mod refusal;
pub mod sessions_door;
pub mod store;
pub mod tasks_door;
pub mod transfer_door;

use std::ffi::OsString;
use std::io::{Read, Write};

use ctx_storage::front::{EnvPaths, FrontEdge, Opened};
use ctx_storage::posix::{fallback_tmp_value, Waits};
use ctx_storage::sys::{env_bytes, local_time, os_bytes, own_start_token, q, shell_pwd};

pub use ctx_core::{model, text};

use crate::store::{Fail, Store};

fn store_root() -> Vec<u8> {
    let r = env_bytes("CTX_STORE_ROOT");
    if !r.is_empty() {
        return r;
    }
    match ctx_storage::drawer::find(&shell_pwd()) {
        Ok(dir) => ctx_storage::drawer::workspace_root(&dir),
        Err(_) => ctx_storage::drawer::locate(&shell_pwd())
            .map(|dir| ctx_storage::drawer::workspace_root(&dir))
            .unwrap_or_else(shell_pwd),
    }
}

/// The record data entry's edge values, built once at entry: the storage opened for the
/// workspace found from CTX_STORE_ROOT or the drawer walk, and the option values read once.
fn app_edge() -> (Opened, FrontEdge) {
    let root = store_root();
    let drawer = q(&[&root, b"/.contexture"]);
    let fallback_tmp = fallback_tmp_value(&env_bytes("TMPDIR"), &env_bytes("USER"));
    let ctx_bin = ctx_storage::drawer::engine_bin(&drawer);
    let opened = Opened::new(
        root.clone(),
        drawer,
        fallback_tmp,
        Waits::product(),
        Vec::new(),
    );
    let opt = |name: &str| {
        let v = env_bytes(name);
        if v.is_empty() {
            None
        } else {
            Some(v)
        }
    };
    let pid_num = std::process::id();
    let pid = pid_num.to_string().into_bytes();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let stop = env_bytes("CTX_BATCH_TEST_STOP");
    let test_stop = stop
        .strip_prefix(b"action:")
        .and_then(|r| std::str::from_utf8(r).ok())
        .and_then(|r| r.parse::<usize>().ok());
    let me = std::env::current_exe()
        .map(|p| os_bytes(p.as_os_str()))
        .unwrap_or_else(|_| ctx_bin.clone());
    let edge = FrontEdge {
        pwd: root,
        me,
        help: env_bytes("CTX_HELP") == b"1",
        env_driver: env_bytes("CTX_STORAGE_DRIVER"),
        scratch_root: env_bytes("CTX_SCRATCH_ROOT"),
        test_stop,
        move_token: env_bytes("CTX_STORAGE_MOVE"),
        pid,
        start_token: own_start_token(),
        local_time,
        env_paths: EnvPaths {
            path: opt("PATH"),
            pathext: opt("PATHEXT"),
            system_root: opt("SystemRoot"),
        },
        nonce_seed: nanos ^ (u64::from(pid_num) << 32),
    };
    (opened, edge)
}

/// The data script's entry: one function and its bounded arguments, a payload on stdin, and the
/// answer on stdout.
pub fn main(argv0: &OsString, args: &[OsString]) -> i32 {
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    let cmd = a.first().cloned().unwrap_or_default();
    if cmd == b"capability" || cmd == b"storage.health" {
        eprintln!(
            "{}: error: unknown function '{}' (ERR_CAPABILITY_UNSUPPORTED)",
            lossy(&cmd),
            lossy(&cmd)
        );
        return 2;
    }
    if !known(&cmd) {
        eprintln!(
            "{}: error: unknown function '{}' (ERR_CAPABILITY_UNSUPPORTED)",
            lossy(&cmd),
            lossy(&cmd)
        );
        return 2;
    }
    let (opened, edge) = app_edge();
    let store = match Store::new(&opened, &edge, argv0) {
        Ok(s) => s,
        Err(f) => {
            let _ = std::io::stderr().write_all(&f.stderr);
            return f.rc;
        }
    };
    let unit = a.get(1).cloned().unwrap_or_default();
    let cargs = a.get(2..).unwrap_or_default().to_vec();
    let doc = cmd == b"lane.create" || cmd == b"lane.write_report";
    let mut payload = std::collections::HashMap::new();
    let mut docbytes = Vec::new();
    let mut raw = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut raw);
    if doc {
        docbytes = raw;
    } else if !raw.is_empty() {
        // the payload is bytes: the escape carries any content exactly, so a byte that is not
        // UTF-8 reaches the field as itself and is never rewritten to a replacement character
        for line in raw.split(|&c| c == b'\n') {
            if line.is_empty() {
                continue;
            }
            let Some(eq) = line.iter().position(|&c| c == b'=') else {
                eprintln!(
                    "{}: error: malformed payload line (want key=value) (ERR_INVALID_ARGUMENT)",
                    lossy(&cmd)
                );
                return 1;
            };
            if eq < 1 {
                eprintln!(
                    "{}: error: malformed payload line (want key=value) (ERR_INVALID_ARGUMENT)",
                    lossy(&cmd)
                );
                return 1;
            }
            payload.insert(line[..eq].to_vec(), text::unescape(&line[eq + 1..]));
        }
    }
    if tasks_door::is_task(&cmd) {
        // the eight task functions answer from the pure core and the shared loop; the door lands
        // a caller-supplied address unchecked and tells no hook, as this program did before
        return finish(tasks_door::task_call(store, &cmd, &unit, &cargs, &payload));
    }
    if cmd == b"entry.record" {
        // the journal's append answers from the same core and loop; a rhythm value rides as
        // today's data program stored it, unchecked
        return finish(entries_door::record_call(store, &unit, &cargs, &payload));
    }
    if cmd == b"entry.get" || cmd == b"entry.list" || cmd == b"entry.closure" {
        // the journal's three reads answer from the same core and loop, no turn taken and no hook
        // told, and a list takes its filters whole
        let read = if cmd == b"entry.get" {
            entries_door::get_call(store, &unit, &cargs)
        } else if cmd == b"entry.list" {
            entries_door::list_call(store, &unit, &cargs)
        } else {
            entries_door::closure_call(store, &unit, &cargs)
        };
        return finish(read);
    }
    if cmd == b"finding.add"
        || cmd == b"finding.update"
        || cmd == b"finding.supersede"
        || cmd == b"finding.drop"
    {
        // the knowledge's four writes answer from the same core and loop; the door lands a
        // caller-supplied address unchecked and tells no hook, as this program always did
        let wrote = if cmd == b"finding.add" {
            findings_door::add_call(store, &unit, &cargs, &payload)
        } else if cmd == b"finding.update" {
            findings_door::update_call(store, &unit, &cargs, &payload)
        } else if cmd == b"finding.supersede" {
            findings_door::supersede_call(store, &unit, &cargs, &payload)
        } else {
            findings_door::drop_call(store, &unit, &cargs, &payload)
        };
        return finish(wrote);
    }
    if cmd == b"finding.get" || cmd == b"finding.list" {
        // the knowledge's two reads answer from the same core and loop, no turn taken and no
        // hook told
        let read = if cmd == b"finding.get" {
            findings_door::get_call(store, &unit, &cargs)
        } else {
            findings_door::list_call(store, &unit, &cargs)
        };
        return finish(read);
    }
    if cmd == b"session.create" {
        // the unit's first write answers from the same core and loop; the attention's branch
        // line is the loop's version-control answer, as bootstrap's old path read it
        return finish(sessions_door::create_call(store, &unit, &cargs, &payload));
    }
    if cmd == b"session.stamp" {
        // the stamp answers from the same core and loop; the door tells no hook, as the data
        // program never did
        return finish(sessions_door::stamp_call(store, &unit, &cargs, &payload));
    }
    if cmd == b"session.objective" {
        return finish(sessions_door::objective_call(
            store, &unit, &cargs, &payload,
        ));
    }
    if cmd == b"session.refs" {
        return finish(sessions_door::refs_call(store, &unit, &cargs, &payload));
    }
    if cmd == b"session.close" {
        // the close answers from the same core and loop; the door tells no hook, as the data
        // program never did
        return finish(sessions_door::close_call(store, &unit, &cargs, &payload));
    }
    if cmd == b"session.reopen" {
        return finish(sessions_door::reopen_call(store, &unit, &cargs, &payload));
    }
    if cmd == b"session.load" {
        // the load answers from the same core and loop as the command line; the door reads no
        // hook, as the data program never did
        return finish(sessions_door::load_call(store, &unit, &cargs));
    }
    if cmd == b"session.refload" {
        return finish(sessions_door::refload_call(store, &unit, &cargs));
    }
    if cmd == b"session.board" {
        // the board answers from the same core and loop as the command line; the door reads no
        // hook, as the data program never did
        return finish(sessions_door::board_call(store, &unit, &cargs));
    }
    if cmd == b"session.audit" {
        // the audit answers from the same core and loop; its exit code is the command line's own
        return finish(sessions_door::audit_call(store, &unit, &cargs));
    }
    if cmd == b"session.list" {
        // the listing answers from the same core and loop as the command line
        return finish(sessions_door::list_call(store, &unit, &cargs));
    }
    if cmd == b"session.active" {
        // the active listing answers from the same core and loop as the command line
        return finish(sessions_door::active_call(store, &unit, &cargs));
    }
    if cmd == b"session.units" {
        // the by-repo listing answers from the same core and loop as the command line
        return finish(sessions_door::units_call(store, &unit, &cargs));
    }
    if cmd == b"session.refs_to" {
        // the referrers answer from the same core and loop as the command line
        return finish(sessions_door::refs_to_call(store, &unit, &cargs));
    }
    if cmd == b"lane.create" {
        // a lane's recipe and empty journal answer from the same core and loop; the door stores
        // its raw recipe byte for byte and lands a caller-supplied address unchecked
        return finish(lanes_door::create_call(store, &unit, &cargs, &docbytes));
    }
    if cmd == b"lane.record" {
        // a lane journal's append answers from the same core and loop; the door's raw refs list is
        // shape-checked and its addresses left unchecked
        return finish(lanes_door::record_call(store, &unit, &cargs, &payload));
    }
    if cmd == b"lane.get" {
        // the lane read answers from the same core and loop as the command line
        return finish(lanes_door::get_call(store, &unit, &cargs));
    }
    if cmd == b"lane.write_report" {
        // the report's write answers from the same core and loop; its document rides whole, as
        // the data program always handed it over
        return finish(lanes_door::write_report_call(
            store, &unit, &cargs, &docbytes,
        ));
    }
    if cmd == b"unit.transfer" {
        // the move answers from the same core and loop as the command line, its two units' turn
        // taken in name order and none on a dry run
        return finish(transfer_door::transfer_call(store, &unit, &cargs, &payload));
    }
    // every known function above answers; a name reached here is none of the record's
    eprintln!(
        "{}: error: unknown function '{}' (ERR_CAPABILITY_UNSUPPORTED)",
        lossy(&cmd),
        lossy(&cmd)
    );
    2
}

/// One moved function's answer: its data protocol bytes and one newline, then the deprecated
/// root warning the storage relayed; a refusal prints its one line and exits with its code.
fn finish(a: Result<door::Answered, Fail>) -> i32 {
    match a {
        Ok(a) => {
            let mut ans = a.out;
            ans.push(b'\n');
            let mut out = std::io::stdout();
            let _ = out.write_all(&ans);
            let _ = out.flush();
            if a.warning {
                let _ = std::io::stderr().write_all(
                    b"WARNING: the record was read from its deprecated root; each unit moves at its next write, and ctx migrate moves the rest when the human chooses\n",
                );
            }
            0
        }
        Err(f) => {
            let _ = std::io::stderr().write_all(&f.stderr);
            f.rc
        }
    }
}

fn lossy(b: &[u8]) -> String {
    String::from_utf8_lossy(b).to_string()
}
/// The functions the record engine answers; any other name refuses before a payload is read.
fn known(c: &[u8]) -> bool {
    matches!(
        c,
        b"session.create"
            | b"session.list"
            | b"session.active"
            | b"session.load"
            | b"session.refload"
            | b"session.board"
            | b"session.audit"
            | b"session.stamp"
            | b"session.objective"
            | b"session.refs"
            | b"session.close"
            | b"session.reopen"
            | b"session.units"
            | b"session.refs_to"
            | b"task.add"
            | b"task.update"
            | b"task.start"
            | b"task.complete"
            | b"task.reopen"
            | b"task.drop"
            | b"task.list"
            | b"task.get"
            | b"entry.record"
            | b"entry.get"
            | b"entry.list"
            | b"entry.closure"
            | b"finding.add"
            | b"finding.update"
            | b"finding.supersede"
            | b"finding.drop"
            | b"finding.get"
            | b"finding.list"
            | b"lane.create"
            | b"lane.record"
            | b"lane.write_report"
            | b"lane.get"
            | b"unit.transfer"
    )
}
