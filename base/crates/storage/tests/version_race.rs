//! The version race proof: two writers plan one change in place of the same record from the same
//! old bytes, the same version condition, and the same old fingerprint, and land as one
//! conditional batch each through the product posix driver. Both writers reach a start barrier
//! before the parent releases them together. The driver checks every `if-match` under its lock
//! before anything lands: exactly one batch lands, the other refuses ERR_CONFLICT with the
//! product's line, the landed bytes are one complete record, and exactly one trace stands at
//! `_trace/<record-name>/<version-replaced>`.

#![cfg(test)]

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use ctx_core::contract::{Expect, Key, Write as ContractWrite};
use ctx_core::record_write::mechanical::Change;
use ctx_core::record_write::plan::{plan_record, Outcome, Proposal, RecordWrite, VersionCondition};
use ctx_core::store_text::{Action, Decl};

static NEXT: AtomicUsize = AtomicUsize::new(0);

const OLD_MEMO: &[u8] = b"text ::\n  the old memo text\nsaid_by: \"human\"\n_born: \"2026-12-25T08:30:00.000000Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
const AT: &[u8] = b"2026-12-25T09:40:03.120544Z";

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("version-race-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".contexture/modules/probe")).expect("test setup or child");
    std::fs::create_dir_all(root.join(".contexture/tmp")).expect("test setup or child");
    std::fs::write(root.join(".contexture/config"), "record.format: 1\n")
        .expect("test setup or child");
    std::fs::write(
        root.join(".contexture/modules/probe/data"),
        "key: <a>/<b>\n",
    )
    .expect("test setup or child");
    root
}

#[test]
fn race_child() {
    let Ok(raw) = std::env::var("CTX_RACE_ARGS") else {
        return;
    };
    let args: Vec<OsString> = if raw.is_empty() {
        Vec::new()
    } else {
        raw.split('\n').map(OsString::from).collect()
    };
    let tmp = Path::new(".contexture/tmp");
    let ready = tmp.join(format!("race-ready-{}", std::process::id()));
    std::fs::write(&ready, b"").expect("the ready marker");
    let go = tmp.join("race-go");
    let mut waited = 0u32;
    while !go.exists() {
        waited += 1;
        if waited > 10_000 {
            std::process::exit(2);
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let rc = ctx_storage::posix::main(&args);
    std::process::exit(rc);
}

/// Wait until both writers have reached the start barrier, then release them together.
fn wait_ready(sb: &Path, ids: &[u32]) {
    let tmp = sb.join(".contexture/tmp");
    let mut waited = 0u32;
    loop {
        if ids
            .iter()
            .all(|id| tmp.join(format!("race-ready-{id}")).is_file())
        {
            return;
        }
        waited += 1;
        assert!(waited < 10_000, "both writers reached the start barrier");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn spawn_writer(sb: &Path, args: &[&str], input: &[u8]) -> std::process::Child {
    let mut cmd = Command::new(std::env::current_exe().expect("test setup or child"));
    cmd.args(["--exact", "race_child", "--quiet", "--nocapture"])
        .current_dir(sb)
        .env("CTX_RACE_ARGS", args.join("\n"))
        .env("CTX_CEILING_DIRECTORIES", env!("CARGO_TARGET_TMPDIR"))
        .env("TMPDIR", sb.join(".contexture/tmp"))
        .env_remove("CTX_DIR")
        .env_remove("CTX_STORE_WORKSPACE")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("test setup or child");
    if let Some(mut s) = child.stdin.take() {
        let _ = s.write_all(input);
    }
    child
}

fn b64(v: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::new();
    for c in v.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        o.push(if c.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    o
}

fn escape_key(k: &[u8]) -> String {
    let mut s = String::new();
    for &c in k {
        match c {
            b'\\' => s.push_str("\\\\"),
            b'\n' => s.push_str("\\n"),
            b'\t' => s.push_str("\\t"),
            b'\r' => s.push_str("\\r"),
            _ => s.push(c as char),
        }
    }
    s
}

fn encode(actions: &[ContractWrite]) -> Vec<u8> {
    let mut out = String::new();
    for w in actions {
        match w {
            ContractWrite::PutIf { key, value, expect } => {
                out.push_str("action=put\n");
                out.push_str(&format!("key={}\n", escape_key(key.as_bytes())));
                out.push_str(&format!("value_b64={}\n", b64(value)));
                out.push_str(&format!(
                    "if-match={}\n",
                    String::from_utf8_lossy(expect.as_bytes())
                ));
            }
            ContractWrite::DeleteIf { key, expect } => {
                out.push_str("action=delete\n");
                out.push_str(&format!("key={}\n", escape_key(key.as_bytes())));
                out.push_str(&format!(
                    "if-match={}\n",
                    String::from_utf8_lossy(expect.as_bytes())
                ));
            }
            _ => panic!("unexpected non-conditional action"),
        }
    }
    out.into_bytes()
}

fn memo_decl() -> Decl {
    Decl::parse_declaration(
        &["text: required block", "said_by: optional line"],
        &[],
        None,
    )
    .expect("memo declaration")
    .with_container(b"memo")
}

#[test]
fn two_writers_on_one_record_land_one_and_refuse_one_with_err_conflict_and_one_trace() {
    let sb = scratch("memo");
    let decl = memo_decl();
    let actions = vec![Action::Block(
        b"text".to_vec(),
        b"the new memo text".to_vec(),
    )];
    let w = RecordWrite {
        module: b"store",
        record_name: b"memo/m1",
        decl: &decl,
        old: Some(OLD_MEMO),
        removal: None,
        proposal: Proposal::Fields {
            actions: &actions,
            refs: Vec::new(),
        },
        ref_fields: &[],
        how: Some(Change::Changed),
        why: Some(b"the memo was corrected"),
        part: Some(b"text"),
        caller: None,
        unit: None,
        scope: None,
        now: AT,
        today: b"2026-12-25",
        condition: VersionCondition::Version(1),
    };
    let plan = match plan_record(&ctx_core::contract::Data::new(), &w) {
        Outcome::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    };
    assert_eq!(plan.actions.len(), 2);
    let wire = encode(&plan.actions);
    let expected_record = match &plan.actions[0] {
        ContractWrite::PutIf { value, .. } => value.clone(),
        other => panic!("expected the record put, got {other:?}"),
    };
    let expected_trace = match &plan.actions[1] {
        ContractWrite::PutIf { value, .. } => value.clone(),
        other => panic!("expected the trace put, got {other:?}"),
    };
    let path = sb.join("probe/memo/m1");
    let trace_path = sb.join("probe/_trace/memo/m1/1");

    // the record as it stood before either writer read it: both read the same bytes, version 1
    std::fs::create_dir_all(path.parent().expect("the record folder")).expect("test setup");
    std::fs::write(&path, OLD_MEMO).expect("the old record");
    // two writers start together with the same plan, the same if-version, and the same old
    // fingerprint: both reach the start barrier, the parent releases them, one batch lands and
    // the other refuses ERR_CONFLICT with the product posix driver's own line
    let first = spawn_writer(&sb, &["store.batch", "probe"], &wire);
    let second = spawn_writer(&sb, &["store.batch", "probe"], &wire);
    wait_ready(&sb, &[first.id(), second.id()]);
    std::fs::write(sb.join(".contexture/tmp/race-go"), b"").expect("the start release");
    let out1 = first.wait_with_output().expect("writer 1");
    let out2 = second.wait_with_output().expect("writer 2");
    let results = [
        (out1.status.code().unwrap_or(-1), out1.stderr),
        (out2.status.code().unwrap_or(-1), out2.stderr),
    ];
    let mut landed = 0usize;
    let mut refused = 0usize;
    for (rc, err) in &results {
        let text = String::from_utf8_lossy(err).into_owned();
        if *rc == 0 {
            landed += 1;
            assert!(text.is_empty(), "the winner wrote no stderr: {text}");
        } else {
            refused += 1;
            assert_eq!(*rc, 1, "the loser refuses with exit 1: {text}");
            assert_eq!(
                text,
                "store.batch: error: action 1 (put 'memo/m1'): key 'memo/m1' changed since the read (ERR_CONFLICT)\n"
            );
        }
    }
    assert_eq!(landed, 1, "exactly one writer lands: {results:?}");
    assert_eq!(refused, 1, "exactly one writer refuses: {results:?}");

    // the landed bytes are one complete record and there is exactly one trace at version 1
    assert_eq!(
        std::fs::read(&path).expect("the landed record"),
        expected_record
    );
    assert_eq!(
        std::fs::read(&trace_path).expect("the one trace"),
        expected_trace
    );
    let trace_dir = sb.join("probe/_trace/memo/m1");
    let mut entries: Vec<String> = std::fs::read_dir(&trace_dir)
        .expect("the trace folder")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    entries.sort();
    assert_eq!(entries, vec!["1".to_string()], "exactly one trace");
    assert_eq!(
        plan.answer.trace,
        b"_trace/memo/m1/1".to_vec(),
        "the answer names the one trace key"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

#[test]
fn the_conditional_key_expectation_shapes_match_the_plan() {
    // a tiny guard that the test's wire encoder and the contract's Expect agree on both words
    assert_eq!(Expect::Absent.as_bytes(), b"absent");
    let fp = b"9006bca7ae1a90b7b40e3710e323a10604b45897af573cfb1baec4c02418218f";
    let w = ContractWrite::PutIf {
        key: Key::new(b"memo/m1".to_vec()),
        value: b"x".to_vec(),
        expect: Expect::Fingerprint(ctx_core::contract::Fingerprint::new(fp.to_vec())),
    };
    let wire = encode(&[w]);
    assert_eq!(
        String::from_utf8(wire).expect("utf8"),
        format!(
            "action=put\nkey=memo/m1\nvalue_b64=eA==\nif-match={}\n",
            String::from_utf8_lossy(fp)
        )
    );
}
