//! The version race proof: two writers plan one change in place of the same record from the same
//! old bytes, the same version condition, and the same old fingerprint, and land as one
//! conditional batch each through the resolver's record path. The driver checks every `if-match`
//! under its lock before anything lands: exactly one batch lands, the other refuses ERR_CONFLICT
//! with its line, the landed bytes are one complete record, and exactly one trace stands at
//! `_trace/<record-name>/<version-replaced>`.

#![cfg(test)]

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use ctx_core::contract::{Expect, Key, Write as ContractWrite};
use ctx_core::record_write::mechanical::Change;
use ctx_core::record_write::plan::{plan_record, Outcome, Proposal, RecordWrite, VersionCondition};
use ctx_core::store_text::{Action, Decl};

static NEXT: AtomicUsize = AtomicUsize::new(0);
const START: &[u8] = b"\x1eRACE_START\x1e\n";
const END: &[u8] = b"\x1eRACE_END\x1e\n";

const OLD_MEMO: &[u8] = b"text ::\n  the old memo text\nsaid_by: \"human\"\n_born: \"2026-12-25T08:30:00.000000Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
const AT: &[u8] = b"2026-12-25T09:40:03.120544Z";

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("version-race-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".contexture/modules/probe")).expect("test setup or child");
    std::fs::create_dir_all(root.join(".contexture/tmp")).expect("test setup or child");
    std::fs::create_dir_all(root.join(".contexture/storage/drivers/posix"))
        .expect("test setup or child");
    std::fs::write(root.join(".contexture/config"), "record.format: 1\n")
        .expect("test setup or child");
    std::fs::write(
        root.join(".contexture/modules/probe/data"),
        "key: <a>/<b>\n",
    )
    .expect("test setup or child");
    root
}

const PLANTED_DRIVER: &str = r#"use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut s = String::new();
    for v in h {
        s.push_str(&format!("{:08x}", v));
    }
    s
}

fn b64d(s: &str) -> Vec<u8> {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    for chunk in s.as_bytes().chunks(4) {
        let mut n = 0u32;
        let mut pad = 0usize;
        for &c in chunk {
            if c == b'=' {
                pad += 1;
                continue;
            }
            let v = T.iter().position(|&x| x == c).unwrap_or(0) as u32;
            n = (n << 6) | v;
        }
        n <<= 6 * pad as u32;
        let arr = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&arr[..3 - pad]);
    }
    out
}

struct Act {
    op: String,
    key: String,
    value: Option<String>,
    cond: String,
}

fn parse(wire: &[u8]) -> Vec<Act> {
    let text = String::from_utf8_lossy(wire);
    let mut out: Vec<Act> = Vec::new();
    for raw in text.split('\n') {
        let line = raw.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        if let Some(op) = line.strip_prefix("action=") {
            out.push(Act {
                op: op.to_string(),
                key: String::new(),
                value: None,
                cond: String::new(),
            });
        } else if let Some(k) = line.strip_prefix("key=") {
            if let Some(a) = out.last_mut() {
                a.key = k.to_string();
            }
        } else if let Some(v) = line.strip_prefix("value_b64=") {
            if let Some(a) = out.last_mut() {
                a.value = Some(v.to_string());
            }
        } else if let Some(c) = line.strip_prefix("if-match=") {
            if let Some(a) = out.last_mut() {
                a.cond = c.to_string();
            }
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let method = args.first().cloned().unwrap_or_default();
    if method != "store.batch" {
        let _ = writeln!(io::stderr(), "unexpected {method}");
        std::process::exit(2);
    }
    let ns = args.get(1).cloned().unwrap_or_default();
    let mut wire = Vec::new();
    if io::stdin().read_to_end(&mut wire).is_err() {
        std::process::exit(2);
    }
    let acts = parse(&wire);
    let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let store = root.join(".contexture/tmp/race-store").join(&ns);
    let lock = root.join(".contexture/tmp/race-store.lock");
    let mut attempts = 0usize;
    while fs::create_dir(&lock).is_err() {
        attempts += 1;
        if attempts > 5000 {
            let _ = fs::remove_dir_all(&lock);
            let _ = fs::create_dir(&lock);
            break;
        }
        thread::sleep(Duration::from_millis(2));
    }
    let mut conflict: Option<(usize, String, String)> = None;
    for (i, a) in acts.iter().enumerate() {
        let path = store.join(&a.key);
        let existing = fs::read(&path).ok();
        let ok = if a.cond == "absent" {
            existing.is_none()
        } else {
            existing
                .as_ref()
                .map(|b| sha256_hex(b) == a.cond)
                .unwrap_or(false)
        };
        if !ok {
            conflict = Some((i + 1, a.op.clone(), a.key.clone()));
            break;
        }
    }
    if let Some((n, op, key)) = conflict {
        let _ = fs::remove_dir(&lock);
        let _ = writeln!(
            io::stderr(),
            "store.batch: error: action {n} ({op} '{key}'): key '{key}' changed since the read (ERR_CONFLICT)"
        );
        std::process::exit(1);
    }
    for a in &acts {
        let path = store.join(&a.key);
        if a.op == "put" {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let bytes = b64d(a.value.as_deref().unwrap_or(""));
            if fs::write(&path, &bytes).is_err() {
                let _ = fs::remove_dir(&lock);
                std::process::exit(2);
            }
        } else if a.op == "delete" {
            let _ = fs::remove_file(&path);
        }
    }
    let _ = fs::remove_dir(&lock);
    std::process::exit(0);
}
"#;

fn planted_driver() -> PathBuf {
    static HELPER: Mutex<Option<PathBuf>> = Mutex::new(None);
    let mut guard = HELPER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = guard.as_ref() {
        return p.clone();
    }
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("version-race-driver-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("test setup or child");
    let out = dir.join(format!("driver{}", ctx_storage::sys::EXE_SUFFIX));
    let src = dir.join("driver.rs");
    std::fs::write(&src, PLANTED_DRIVER).expect("test setup or child");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| OsString::from("rustc"));
    let status = Command::new(rustc)
        .arg("--edition=2021")
        .arg("-o")
        .arg(&out)
        .arg(&src)
        .status()
        .expect("test setup or child");
    assert!(status.success(), "the planted driver compiled");
    *guard = Some(out.clone());
    out
}

fn place_driver(sb: &Path) {
    let dir = sb.join(".contexture/storage/drivers/posix");
    let p = dir.join(format!("driver{}", ctx_storage::sys::EXE_SUFFIX));
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".driver.tmp.{}.{n}", std::process::id()));
    std::fs::copy(planted_driver(), &tmp).expect("test setup or child");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))
            .expect("test setup or child");
    }
    #[cfg(windows)]
    {
        let _ = std::fs::remove_file(&p);
    }
    std::fs::rename(&tmp, &p).expect("test setup or child");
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
    let mut out = std::io::stdout();
    let _ = out.write_all(START);
    let _ = out.flush();
    let rc = ctx_storage::resolver::main(&OsString::from("driver-resolver"), &args);
    let _ = out.write_all(END);
    let _ = out.flush();
    std::process::exit(rc);
}

fn between(out: &[u8]) -> Vec<u8> {
    let Some(s) = out.windows(START.len()).position(|w| w == START) else {
        return out.to_vec();
    };
    let rest = &out[s + START.len()..];
    if let Some(e) = rest.windows(END.len()).position(|w| w == END) {
        rest[..e].to_vec()
    } else {
        rest.to_vec()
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
        .stdout(Stdio::piped())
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
    place_driver(&sb);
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
    let path = sb.join(".contexture/tmp/race-store/probe/memo/m1");
    let trace_path = sb.join(".contexture/tmp/race-store/probe/_trace/memo/m1/1");

    // the record as it stood before either writer read it: both read the same bytes, version 1
    std::fs::create_dir_all(path.parent().expect("the record folder")).expect("test setup");
    std::fs::write(&path, OLD_MEMO).expect("the old record");
    // two writers start together with the same plan, the same if-version, and the same old
    // fingerprint: one batch lands and the other refuses ERR_CONFLICT
    let first = spawn_writer(&sb, &["record.batch", "probe"], &wire);
    let second = spawn_writer(&sb, &["record.batch", "probe"], &wire);
    let out1 = first.wait_with_output().expect("writer 1");
    let out2 = second.wait_with_output().expect("writer 2");
    let results = [
        (
            out1.status.code().unwrap_or(-1),
            between(&out1.stdout),
            out1.stderr,
        ),
        (
            out2.status.code().unwrap_or(-1),
            between(&out2.stdout),
            out2.stderr,
        ),
    ];
    let mut landed = 0usize;
    let mut refused = 0usize;
    for (rc, _out, err) in &results {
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
    let trace_dir = sb.join(".contexture/tmp/race-store/probe/_trace/memo/m1");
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
