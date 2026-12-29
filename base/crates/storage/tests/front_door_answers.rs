//! Direct front-door door answer proofs: list and scan filtering, exact and registered search,
//! the health verdict table, parse fallbacks, and the capability, health, leftovers, and modes
//! answers diagnose maps.

#![cfg(test)]

use std::cell::{Cell, RefCell};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ctx_storage::front::{
    call as front_call, Admission, DriverCall, DriverValue, EnvPaths, FrontCall, FrontWorkspace,
};
use ctx_storage::posix::{Answer, Nonce, Sink, Waits};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("front-answers-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for dir in [
        ".contexture/modules/pair",
        ".contexture/modules/note",
        ".contexture/modules/docs",
        ".contexture/tmp",
        ".contexture/storage/drivers/posix",
    ] {
        std::fs::create_dir_all(root.join(dir)).expect("test setup");
    }
    std::fs::write(root.join(".contexture/config"), "record.format: 2\n").expect("test setup");
    std::fs::write(root.join(".contexture/modules/pair/data"), "key: <a>/<b>\n")
        .expect("test setup");
    std::fs::write(root.join(".contexture/modules/note/data"), "key: <id>\n").expect("test setup");
    std::fs::write(
        root.join(".contexture/modules/docs/data"),
        "root: docs\nsuffix: .md\nkey: <repo>/<slug>\n",
    )
    .expect("test setup");
    let driver = root.join(format!(
        ".contexture/storage/drivers/posix/driver{}",
        ctx_storage::sys::EXE_SUFFIX
    ));
    std::fs::write(&driver, b"").expect("test setup");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&driver, std::fs::Permissions::from_mode(0o755))
            .expect("test setup");
    }
    root
}

fn bytes(p: &Path) -> Vec<u8> {
    p.to_string_lossy().as_bytes().to_vec()
}

fn append(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut v = a.to_vec();
    v.extend_from_slice(b);
    v
}

fn ws(root: &Path) -> FrontWorkspace {
    let r = bytes(root);
    FrontWorkspace {
        drawer: append(&r, b"/.contexture"),
        root: r,
        fallback_tmp: append(&bytes(root), b"/.contexture/tmp"),
        waits: Waits::product(),
        place: Vec::new(),
    }
}

struct Recorded {
    args: Vec<Vec<u8>>,
    input: Vec<u8>,
}

struct ProbeDriver {
    answers: RefCell<Vec<Answer>>,
    calls: RefCell<Vec<Recorded>>,
}

impl ProbeDriver {
    fn new(answers: Vec<Answer>) -> ProbeDriver {
        ProbeDriver {
            answers: RefCell::new(answers),
            calls: RefCell::new(Vec::new()),
        }
    }

    fn one(ans: Answer) -> ProbeDriver {
        ProbeDriver::new(vec![ans])
    }

    fn calls(&self) -> Vec<Vec<Vec<u8>>> {
        self.calls.borrow().iter().map(|c| c.args.clone()).collect()
    }

    fn inputs(&self) -> Vec<Vec<u8>> {
        self.calls
            .borrow()
            .iter()
            .map(|c| c.input.clone())
            .collect()
    }
}

impl DriverValue for ProbeDriver {
    fn call(&self, call: DriverCall<'_>) -> Answer {
        self.calls.borrow_mut().push(Recorded {
            args: call.args.to_vec(),
            input: call.input.to_vec(),
        });
        let mut answers = self.answers.borrow_mut();
        if answers.is_empty() {
            Answer::default()
        } else if answers.len() == 1 {
            answers[0].clone()
        } else {
            answers.remove(0)
        }
    }
}

fn invoke(
    root: &Path,
    args: &[&str],
    input: &[u8],
    admission: Admission,
    driver: &dyn DriverValue,
) -> Answer {
    let a: Vec<Vec<u8>> = args.iter().map(|s| s.as_bytes().to_vec()).collect();
    let p = bytes(root);
    let me = append(&p, b"/driver-resolver");
    let scratch_root = append(&p, b"/.contexture/tmp");
    let mut reader: &[u8] = input;
    let fc = FrontCall {
        workspace: Ok(ws(root)),
        pwd: p,
        me,
        admission,
        args: &a,
        input: &mut reader,
        help: false,
        move_token: Vec::new(),
        env_driver: Vec::new(),
        scratch_root,
        stop: ctx_storage::stop::Stop::none(),
        pid: b"4242".to_vec(),
        start_token: None,
        nonce: Nonce::fixed(7),
        local_time: fixed_time,
        env_paths: EnvPaths::default(),
        arm: None,
        driver: Some(driver),
        out: Sink::capture(),
        err: Sink::capture(),
    };
    front_call(fc)
}

fn answer(rc: i32, out: &[u8], err: &[u8]) -> Answer {
    Answer {
        rc,
        stdout: out.to_vec(),
        stderr: err.to_vec(),
    }
}

fn b64(v: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in v.chunks(3) {
        let a = u32::from(chunk[0]);
        let b = u32::from(*chunk.get(1).unwrap_or(&0));
        let c = u32::from(*chunk.get(2).unwrap_or(&0));
        let n = (a << 16) | (b << 8) | c;
        out.push(ABC[((n >> 18) & 63) as usize] as char);
        out.push(ABC[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            ABC[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ABC[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

struct CountingRead {
    data: Vec<u8>,
    at: usize,
    read: Rc<Cell<bool>>,
}

impl Read for CountingRead {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.read.set(true);
        if self.at >= self.data.len() {
            return Ok(0);
        }
        let n = (self.data.len() - self.at).min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

const POSIX_CARD: &[u8] = br#"{"driver":"posix","version":"6.0.0","contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver"}],"optional":["store","store.promote","store.cond"]}"#;

#[test]
fn door_list_filters_keys_and_admits_reserved_only_on_the_record_path() {
    let root = scratch("list");
    let raw = b"{\"namespace\":\"pair\",\"keys\":[\"x/y\",\"single\",\"x/y/z\",\"bad key\",\"_decl/a\",\"_trace/b\",\"_decl//x\"]}\n";
    let notice =
        b"store.list: notice: namespace 'pair' was read from its deprecated fallback root\n";
    let module_driver = ProbeDriver::one(answer(0, raw, notice));
    let got = invoke(
        &root,
        &["store.list", "pair"],
        b"",
        Admission::Module,
        &module_driver,
    );
    assert_eq!(got.rc, 0);
    assert_eq!(
        String::from_utf8_lossy(&got.stdout),
        "{\"namespace\":\"pair\",\"keys\":[\"x/y\"]}\n"
    );
    assert_eq!(got.stderr, notice);
    assert_eq!(
        module_driver.calls(),
        vec![vec![b"store.list".to_vec(), b"pair".to_vec()]]
    );

    let record_driver = ProbeDriver::one(answer(0, raw, b""));
    let got = invoke(
        &root,
        &["store.list", "pair"],
        b"",
        Admission::RecordPath,
        &record_driver,
    );
    assert_eq!(got.rc, 0);
    assert_eq!(
        String::from_utf8_lossy(&got.stdout),
        "{\"namespace\":\"pair\",\"keys\":[\"x/y\",\"_decl/a\",\"_trace/b\"]}\n"
    );
    assert!(got.stderr.is_empty());

    let raw_driver = ProbeDriver::one(answer(0, b"not json\n", b"store.list: notice: raw\n"));
    let got = invoke(
        &root,
        &["store.list", "pair"],
        b"",
        Admission::Module,
        &raw_driver,
    );
    assert_eq!(got.rc, 0);
    assert_eq!(got.stdout, b"not json\n");
    assert_eq!(got.stderr, b"store.list: notice: raw\n");

    let fail_driver = ProbeDriver::one(answer(
        1,
        b"partial\n",
        b"store.list: error: driver refused (ERR_STORAGE_READ)\n",
    ));
    let got = invoke(
        &root,
        &["store.list", "pair"],
        b"",
        Admission::Module,
        &fail_driver,
    );
    assert_eq!(got.rc, 1);
    assert_eq!(got.stdout, b"partial\n");
    assert_eq!(
        got.stderr,
        b"store.list: error: driver refused (ERR_STORAGE_READ)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn door_scan_filters_items_in_driver_order_and_forwards_parse_failures() {
    let root = scratch("scan");
    let raw = format!(
        "{{\"namespace\":\"pair\",\"items\":[{{\"key\":\"z/a\",\"value_b64\":\"{}\"}},{{\"key\":\"single\",\"value_b64\":\"eA==\"}},{{\"key\":\"a/b\",\"value_b64\":\"{}\"}},{{\"key\":\"x/bad z\",\"value_b64\":\"eA==\"}},{{\"key\":\"_decl/x\",\"value_b64\":\"eA==\"}}]}}\n",
        b64(b"one\n"),
        b64(b"two")
    );
    let driver = ProbeDriver::one(answer(0, raw.as_bytes(), b""));
    let got = invoke(
        &root,
        &["store.scan", "pair"],
        b"",
        Admission::Module,
        &driver,
    );
    assert_eq!(got.rc, 0);
    assert!(got.stderr.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&got.stdout),
        format!(
            "{{\"namespace\":\"pair\",\"items\":[{{\"key\":\"z/a\",\"value_b64\":\"{}\"}},{{\"key\":\"a/b\",\"value_b64\":\"{}\"}}]}}\n",
            b64(b"one\n"),
            b64(b"two")
        )
    );
    assert_eq!(
        driver.calls(),
        vec![vec![b"store.scan".to_vec(), b"pair".to_vec()]]
    );

    let record_driver = ProbeDriver::one(answer(0, raw.as_bytes(), b""));
    let got = invoke(
        &root,
        &["store.scan", "pair"],
        b"",
        Admission::RecordPath,
        &record_driver,
    );
    assert_eq!(got.rc, 0);
    assert_eq!(
        String::from_utf8_lossy(&got.stdout),
        format!(
            "{{\"namespace\":\"pair\",\"items\":[{{\"key\":\"z/a\",\"value_b64\":\"{}\"}},{{\"key\":\"a/b\",\"value_b64\":\"{}\"}}]}}\n",
            b64(b"one\n"),
            b64(b"two")
        )
    );

    let raw_driver = ProbeDriver::one(answer(0, b"not json\n", b"store.scan: notice: raw\n"));
    let got = invoke(
        &root,
        &["store.scan", "pair"],
        b"",
        Admission::Module,
        &raw_driver,
    );
    assert_eq!(got.rc, 0);
    assert_eq!(got.stdout, b"not json\n");
    assert_eq!(got.stderr, b"store.scan: notice: raw\n");

    let fail_driver = ProbeDriver::one(answer(
        2,
        b"",
        b"store.scan: error: driver refused (ERR_STORAGE_READ)\n",
    ));
    let got = invoke(
        &root,
        &["store.scan", "pair"],
        b"",
        Admission::Module,
        &fail_driver,
    );
    assert_eq!(got.rc, 2);
    assert!(got.stdout.is_empty());
    assert_eq!(
        got.stderr,
        b"store.scan: error: driver refused (ERR_STORAGE_READ)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn search_exact_runs_over_filtered_scan_and_rewrites_scan_errors() {
    let root = scratch("search-exact");
    let scan = format!(
        "{{\"namespace\":\"docs\",\"items\":[{{\"key\":\"badkey\",\"value_b64\":\"{}\"}},{{\"key\":\"workspace/x\",\"value_b64\":\"{}\"}},{{\"key\":\"workspace/y\",\"value_b64\":\"{}\"}}]}}\n",
        b64(b"needle hidden\n"),
        b64(b"a line\n  NEEDLE  line  \n"),
        b64(b"nothing here\n")
    );
    let notice =
        b"store.scan: notice: namespace 'docs' was read from its deprecated fallback root\n";
    let driver = ProbeDriver::one(answer(0, scan.as_bytes(), notice));
    let got = invoke(
        &root,
        &["store.search", "docs", "exact", "20"],
        b"query=needle\n",
        Admission::Module,
        &driver,
    );
    assert_eq!(got.rc, 0);
    assert_eq!(
        String::from_utf8_lossy(&got.stderr),
        "store.search: notice: namespace 'docs' was read from its deprecated fallback root\n"
    );
    assert_eq!(
        String::from_utf8_lossy(&got.stdout),
        "{\"namespace\":\"docs\",\"query\":\"needle\",\"mode\":\"exact\",\"total_matches\":1,\"results\":[{\"key\":\"workspace/x\",\"entity_type\":\"document\",\"entity_id\":\"workspace/x\",\"section\":\"body\",\"snippet\":\"NEEDLE  line\",\"score\":0}]}\n"
    );
    assert_eq!(
        driver.calls(),
        vec![vec![b"store.scan".to_vec(), b"docs".to_vec()]]
    );
    assert_eq!(driver.inputs(), vec![Vec::<u8>::new()]);

    let fail_driver = ProbeDriver::one(answer(1, b"", b"store.scan: error: boom\n"));
    let got = invoke(
        &root,
        &["store.search", "docs", "exact", "20"],
        b"query=needle\n",
        Admission::Module,
        &fail_driver,
    );
    assert_eq!(got.rc, 1);
    assert!(got.stdout.is_empty());
    assert_eq!(got.stderr, b"store.search: error: boom\n");

    let bad_scan = ProbeDriver::one(answer(0, b"not json\n", b"store.scan: notice: bad\n"));
    let got = invoke(
        &root,
        &["store.search", "docs", "exact", "20"],
        b"query=needle\n",
        Admission::Module,
        &bad_scan,
    );
    assert_eq!(got.rc, 0);
    assert_eq!(got.stdout, b"not json\n");
    assert_eq!(got.stderr, b"store.search: notice: bad\n");

    let empty_driver = ProbeDriver::one(answer(0, b"", b""));
    let got = invoke(
        &root,
        &["store.search", "docs", "exact", "20"],
        b"",
        Admission::Module,
        &empty_driver,
    );
    assert_eq!(got.rc, 1);
    assert!(got.stdout.is_empty());
    assert_eq!(
        got.stderr,
        b"store.search: error: missing the query payload (ERR_INVALID_ARGUMENT)\n"
    );
    assert!(empty_driver.calls().is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn search_non_exact_checks_the_mode_before_reading_input_and_forwards_raw_stdin() {
    let root = scratch("search-mode");
    let card = String::from_utf8_lossy(POSIX_CARD).replace(
        "{\"name\":\"exact\",\"description\":\"a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\"}",
        "{\"name\":\"exact\",\"description\":\"d\"},{\"name\":\"hybrid\",\"description\":\"faster\"}",
    );
    let card = format!("{card}\n");
    let answer_bytes =
        b"{\"namespace\":\"docs\",\"query\":\"needle\",\"mode\":\"hybrid\",\"total_matches\":1,\"results\":[]}\n";
    let notice = b"store.search: notice: faster mode answered\n";
    let driver = ProbeDriver::new(vec![
        answer(0, card.as_bytes(), b""),
        answer(0, answer_bytes, notice),
    ]);
    let raw = b"query=needle\n\x00trailing\n";
    let got = invoke(
        &root,
        &["store.search", "docs", "hybrid", "5"],
        raw,
        Admission::Module,
        &driver,
    );
    assert_eq!(got.rc, 0, "{}", String::from_utf8_lossy(&got.stderr));
    assert_eq!(got.stdout, answer_bytes);
    assert_eq!(got.stderr, notice);
    assert_eq!(
        driver.calls(),
        vec![
            vec![b"capability".to_vec()],
            vec![
                b"store.search".to_vec(),
                b"docs".to_vec(),
                b"hybrid".to_vec(),
                b"5".to_vec()
            ]
        ]
    );
    assert_eq!(driver.inputs(), vec![Vec::<u8>::new(), raw.to_vec()]);

    let exact_only = format!(
        "{}\n",
        String::from_utf8_lossy(POSIX_CARD).replace(
            "\"a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\"",
            "\"d\""
        )
    );
    let refused_driver = ProbeDriver::new(vec![answer(0, exact_only.as_bytes(), b"")]);
    let read = Rc::new(Cell::new(false));
    let mut counting = CountingRead {
        data: b"query=needle\n".to_vec(),
        at: 0,
        read: Rc::clone(&read),
    };
    let a: Vec<Vec<u8>> = ["store.search", "docs", "hybrid", "5"]
        .iter()
        .map(|s| s.as_bytes().to_vec())
        .collect();
    let p = bytes(&root);
    let fc = FrontCall {
        workspace: Ok(ws(&root)),
        pwd: p.clone(),
        me: append(&p, b"/driver-resolver"),
        admission: Admission::Module,
        args: &a,
        input: &mut counting,
        help: false,
        move_token: Vec::new(),
        env_driver: Vec::new(),
        scratch_root: append(&p, b"/.contexture/tmp"),
        stop: ctx_storage::stop::Stop::none(),
        pid: b"4242".to_vec(),
        start_token: None,
        nonce: Nonce::fixed(7),
        local_time: fixed_time,
        env_paths: EnvPaths::default(),
        arm: None,
        driver: Some(&refused_driver),
        out: Sink::capture(),
        err: Sink::capture(),
    };
    let got = front_call(fc);
    assert_eq!(got.rc, 1);
    assert!(got.stdout.is_empty());
    assert_eq!(
        got.stderr,
        b"store.search: error: mode 'hybrid' is not registered; registered modes: exact (ERR_CAPABILITY_UNSUPPORTED)\n"
    );
    assert_eq!(refused_driver.calls(), vec![vec![b"capability".to_vec()]]);
    assert!(!read.get(), "the mode refusal read stdin before the card");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn health_turns_facts_into_exact_verdicts_and_forwards_bad_facts() {
    let root = scratch("health");
    let cases: &[(&str, &str)] = &[
        (
            "{\"driver\":\"posix\",\"namespace\":\"docs\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":true,\"locked\":false}\n",
            "{\"driver\":\"posix\",\"health\":\"ok\",\"detail\":\"the storage layer is writable and unlocked for the namespace\",\"store\":\"present\"}\n",
        ),
        (
            "{\"driver\":\"posix\",\"namespace\":\"docs\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":false,\"locked\":false}\n",
            "{\"driver\":\"posix\",\"health\":\"ok\",\"detail\":\"the storage layer is writable and holds no key of the namespace yet\",\"store\":\"absent\"}\n",
        ),
        (
            "{\"driver\":\"posix\",\"namespace\":\"docs\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":true,\"locked\":true}\n",
            "{\"driver\":\"posix\",\"health\":\"locked\",\"detail\":\"the storage layer's namespace 'docs' is locked by a writer\",\"store\":\"present\"}\n",
        ),
        (
            "{\"driver\":\"posix\",\"namespace\":\"docs\",\"made\":false,\"readable\":false,\"writable\":false,\"present\":false,\"locked\":false}\n",
            "{\"driver\":\"posix\",\"health\":\"degraded\",\"detail\":\"the storage layer is not made yet for the namespace (the first write makes it)\",\"store\":\"absent\"}\n",
        ),
        (
            "{\"driver\":\"posix\",\"namespace\":\"docs\",\"made\":true,\"readable\":false,\"writable\":false,\"present\":false,\"locked\":false}\n",
            "{\"driver\":\"posix\",\"health\":\"error\",\"detail\":\"the storage layer is not readable for the namespace\",\"store\":\"absent\"}\n",
        ),
        (
            "{\"driver\":\"posix\",\"namespace\":\"docs\",\"made\":true,\"readable\":true,\"writable\":false,\"present\":true,\"locked\":false}\n",
            "{\"driver\":\"posix\",\"health\":\"error\",\"detail\":\"the storage layer is not writable for the namespace\",\"store\":\"present\"}\n",
        ),
    ];
    for (facts, expected) in cases {
        let driver = ProbeDriver::one(answer(0, facts.as_bytes(), b""));
        let got = invoke(
            &root,
            &["storage.health", "docs"],
            b"",
            Admission::Module,
            &driver,
        );
        assert_eq!(got.rc, 0, "{facts}");
        assert!(got.stderr.is_empty(), "{facts}");
        assert_eq!(String::from_utf8_lossy(&got.stdout), *expected, "{facts}");
    }

    let raw_driver = ProbeDriver::one(answer(0, b"garbage\n", b"storage.health: notice: raw\n"));
    let got = invoke(
        &root,
        &["storage.health", "docs"],
        b"",
        Admission::Module,
        &raw_driver,
    );
    assert_eq!(got.rc, 0);
    assert_eq!(got.stdout, b"garbage\n");
    assert_eq!(got.stderr, b"storage.health: notice: raw\n");

    let fail_driver = ProbeDriver::one(answer(
        2,
        b"",
        b"storage.health: error: driver refused (ERR_STORAGE_READ)\n",
    ));
    let got = invoke(
        &root,
        &["storage.health", "docs"],
        b"",
        Admission::Module,
        &fail_driver,
    );
    assert_eq!(got.rc, 2);
    assert!(got.stdout.is_empty());
    assert_eq!(
        got.stderr,
        b"storage.health: error: driver refused (ERR_STORAGE_READ)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn diagnose_methods_answer_the_values_diagnose_maps() {
    let root = scratch("diagnose");
    let card = ProbeDriver::one(answer(0, POSIX_CARD, b""));
    let got = invoke(&root, &["capability"], b"", Admission::Module, &card);
    assert_eq!(got.rc, 0);
    assert!(got.stderr.is_empty());
    assert_eq!(got.stdout, append(POSIX_CARD, b"\n"));

    let modes_driver = ProbeDriver::one(answer(0, POSIX_CARD, b""));
    let got = invoke(&root, &["modes"], b"", Admission::Module, &modes_driver);
    assert_eq!(got.rc, 0);
    assert!(got.stderr.is_empty());
    assert_eq!(
        got.stdout,
        b"exact\ta case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\n"
    );

    let facts = b"{\"driver\":\"posix\",\"namespace\":\"docs\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":true,\"locked\":false}\n";
    let health_driver = ProbeDriver::one(answer(0, facts, b""));
    let got = invoke(
        &root,
        &["storage.health", "docs"],
        b"",
        Admission::Module,
        &health_driver,
    );
    assert_eq!(got.rc, 0);
    assert!(got.stderr.is_empty());
    assert_eq!(
        got.stdout,
        b"{\"driver\":\"posix\",\"health\":\"ok\",\"detail\":\"the storage layer is writable and unlocked for the namespace\",\"store\":\"present\"}\n"
    );

    let leftovers = b"{\"namespace\":\"docs\",\"leftovers\":[]}\n";
    let leftovers_driver = ProbeDriver::one(answer(0, leftovers, b""));
    let got = invoke(
        &root,
        &["storage.leftovers", "docs"],
        b"",
        Admission::Module,
        &leftovers_driver,
    );
    assert_eq!(got.rc, 0);
    assert!(got.stderr.is_empty());
    assert_eq!(got.stdout, leftovers);
    let _ = std::fs::remove_dir_all(&root);
}

const DOOR: &str = include_str!("../src/resolver/door.rs");
const MOD: &str = include_str!("../src/resolver/mod.rs");

fn production(src: &str) -> &str {
    src.split("#[cfg(test)]").next().unwrap_or(src)
}

#[test]
fn door_and_resolver_production_use_values_not_process_io() {
    let door = production(DOOR);
    for forbidden in [
        "std::io::stdin",
        "stdin()",
        "bail!(",
        "process::exit",
        "env_bytes",
        "std::env",
    ] {
        assert!(!door.contains(forbidden), "door.rs names {forbidden}");
    }
    assert!(door.contains("self.reader.read_to_end(&mut raw)"));
    assert!(door.contains("self.out.write_all"));
    let resolver = production(MOD);
    assert!(!resolver.contains("bail("));
    assert!(!resolver.contains("std::io::stdin"));
}
