//! ctx unit list: every ACTIVE unit with its derived next move, or every unit, by repo, and the
//! leftovers nudge the day's first listing measures.

use crate::stream::Output;
use crate::views::{Flat, Inputs};
use ctx_core::job::{Caller, Job, ListForm, Units};
use ctx_record::store::Store;

use super::wire::{self, line, out};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let mut form: Option<Vec<u8>> = None;
    let mut repo: Vec<u8> = Vec::new();
    let mut has_repo = false;
    for a in args {
        match a.as_slice() {
            b"--active" | b"--all" => {
                if form.is_some() {
                    return usage(sink);
                }
                form = Some(a[2..].to_vec());
            }
            other if other.starts_with(b"--repo=") => {
                if has_repo {
                    return usage(sink);
                }
                has_repo = true;
                repo = other[7..].to_vec();
                if repo.is_empty() {
                    return usage(sink);
                }
            }
            _ => return usage(sink),
        }
    }
    let form = form.unwrap_or_else(|| b"active".to_vec());
    if has_repo {
        let ok = !repo.is_empty()
            && (repo[0].is_ascii_alphanumeric() || matches!(repo[0], b'.' | b'_' | b'-'))
            && repo
                .iter()
                .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'/' | b'-'));
        if !ok {
            line(
                &wire::cat(&[
                    b"list: error: malformed repo '",
                    &repo,
                    b"' (ERR_INVALID_ARGUMENT)",
                ]),
                sink,
            );
            return 1;
        }
    }
    let view: &[u8] = if form == b"all" {
        b"list_all"
    } else {
        b"active"
    };
    let record = super::records_wire::record_world(inputs);
    let list_form = if record && form == b"all" {
        ListForm::List
    } else {
        ListForm::Active
    };
    let job = Job::Units(Units {
        caller: Caller::default(),
        form: list_form,
        record,
    });
    let (answered, notice) = match wire::job(inputs, &job) {
        wire::Ran::Answered { answer, notice } => (answer.wire(), notice),
        wire::Ran::Refused(r) => return wire::refused(&r, sink),
        wire::Ran::Failed { rc, err } => {
            sink.err(&err);
            return rc;
        }
    };
    let inp = Inputs {
        view: view.to_vec(),
        repo: repo.clone(),
        has_repo,
        ..Inputs::default()
    };
    let r = match wire::view(&answered, &inp, sink) {
        Ok(r) => r,
        Err(rc) => return rc,
    };
    if r.rc != 0 {
        sink.err(&r.err);
        return r.rc;
    }
    out(&r.out, sink);
    sink.err(&r.err);
    let mut relay = wire::warning(notice);
    relay.extend_from_slice(&nudge(inputs));
    sink.err(&relay);
    0
}

fn usage(sink: &mut Output) -> i32 {
    wire::usage(
        &[
            b"Usage: ctx unit list [--active|--all] [--repo=<repo>]",
            b"help: ctx unit help",
        ],
        sink,
    )
}

/// The leftovers nudge: at most one probe a day, its line after the answer. A sweep's mark holds
/// the probe back while its verb lives; a dead or missing pid is no mark and a probe reads again.
/// The day and who is calling are the command's own, taken from the value its edge handed in.
fn nudge(inputs: &crate::inputs::Inputs) -> Vec<u8> {
    let root = &inputs.root[..];
    let stamp = wire::cat(&[root, b"/.contexture/tmp/unit-leftovers.stamp"]);
    let today = &inputs.date[..];
    let mut last: Vec<u8> = Vec::new();
    let mut rest: Vec<u8> = Vec::new();
    if let Ok(t) = std::fs::read(ctx_storage::sys::path_of(&stamp)) {
        let first = t.split(|&c| c == b'\n').next().unwrap_or_default();
        let mut it = first.splitn(2, |&c| c == b' ');
        last = it.next().unwrap_or_default().to_vec();
        rest = it.next().unwrap_or_default().to_vec();
    }
    if let Some(pid) = rest.strip_prefix(b"sweeping") {
        let pid = pid.strip_prefix(b" ").unwrap_or(pid);
        if !pid.is_empty()
            && pid.iter().all(u8::is_ascii_digit)
            && ctx_storage::sys::alive_since(pid, &stamp)
        {
            return Vec::new();
        }
    } else if last == today {
        return Vec::new();
    }
    let claim = wire::cat(&[today, b" probing ", inputs.who.to_string().as_bytes()]);
    if !stamp_put(&stamp, &claim, inputs.who) {
        return Vec::new();
    }
    let mut count: Vec<u8> = Vec::new();
    if let Ok(ans) = Store::open(&inputs.opened, &inputs.edge, b"unit").leftovers() {
        if let Ok(flat) = ctx_storage::json::flatten(&ans) {
            let f = Flat::new(&flat);
            let mut walked = 0u64;
            let mut items = 0u64;
            let mut bytes = 0u64;
            for r in [b"root".as_slice(), b"fallback"] {
                if f.field(&wire::cat(&[r, b".state"])) != b"walked" {
                    continue;
                }
                walked += 1;
                let prefix = wire::cat(&[r, b".kinds."]);
                for (k, v) in f.entries(&prefix) {
                    let n: u64 = String::from_utf8_lossy(&v).parse().unwrap_or(0);
                    if k.ends_with(b".count") {
                        items += n;
                    } else if k.ends_with(b".bytes") {
                        bytes += n;
                    }
                }
            }
            if walked > 0 {
                count = format!("{} {}", items, bytes).into_bytes();
            }
        }
    }
    if std::fs::read(ctx_storage::sys::path_of(&stamp))
        .ok()
        .and_then(|t| t.split(|&c| c == b'\n').next().map(|l| l.to_vec()))
        != Some(claim)
    {
        return Vec::new();
    }
    let counts = count.len() >= 3 && count.iter().all(|&c| c.is_ascii_digit() || c == b' ');
    if !counts {
        let _ = stamp_put(&stamp, &wire::cat(&[today, b" unknown"]), inputs.who);
        return Vec::new();
    }
    let _ = stamp_put(&stamp, &wire::cat(&[today, b" ", &count]), inputs.who);
    let mut w = count.split(|&c| c == b' ');
    let items: i64 = String::from_utf8_lossy(w.next().unwrap_or_default())
        .parse()
        .unwrap_or(0);
    let bytes = String::from_utf8_lossy(w.next().unwrap_or_default()).to_string();
    if items <= 0 {
        return Vec::new();
    }
    let word = if items == 1 { "item" } else { "items" };
    format!(
        "NUDGE: the record's storage holds {} {} ({} bytes) beyond its documents; the human's word comes first: tell them, show them the dry run ctx unit migrate --sweep --dry-run --all, and sweep only on their word, moving the leftovers into a backup or deleting them (--delete)\n",
        items, word, bytes
    )
    .into_bytes()
}

/// The stamp written whole through a temp file beside it; false when the drawer cannot hold it.
fn stamp_put(stamp: &[u8], line: &[u8], who: u32) -> bool {
    let p = ctx_storage::sys::path_of(stamp);
    if p.exists() && (!p.is_file() || p.is_symlink()) {
        return false;
    }
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = ctx_storage::sys::path_of(&wire::cat(&[stamp, b".", who.to_string().as_bytes()]));
    let wrote = std::fs::write(&tmp, wire::cat(&[line, b"\n"])).is_ok();
    if wrote
        && ctx_storage::sys::replace(
            &ctx_storage::sys::os_bytes(tmp.as_os_str()),
            &ctx_storage::sys::os_bytes(p.as_os_str()),
        )
        .is_ok()
    {
        return true;
    }
    let _ = std::fs::remove_file(&tmp);
    false
}
