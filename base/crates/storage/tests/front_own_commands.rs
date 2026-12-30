//! Direct front-door own-command proofs: resolve, capability, check, modes, require, has,
//! move-state, move-list, their aliases, and their refusal families, with the posix card answered
//! in process and extension-shaped drivers handed in as values.

#![cfg(test)]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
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
        .join(format!("front-own-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for dir in [
        ".contexture/modules/note",
        ".contexture/tmp",
        ".contexture/storage/drivers/posix",
        ".contexture/extensions/storage/drivers/custom",
        ".contexture/extensions/storage/drivers/bad",
    ] {
        std::fs::create_dir_all(root.join(dir)).expect("test setup");
    }
    std::fs::write(root.join(".contexture/config"), "record.format: 2\n").expect("test setup");
    std::fs::write(root.join(".contexture/modules/note/data"), "key: <id>\n").expect("test setup");
    for rel in [
        ".contexture/storage/drivers/posix/driver",
        ".contexture/extensions/storage/drivers/custom/driver",
        ".contexture/extensions/storage/drivers/bad/driver",
    ] {
        let p = root.join(format!("{rel}{}", ctx_storage::sys::EXE_SUFFIX));
        std::fs::write(&p, b"").expect("test setup");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755))
                .expect("test setup");
        }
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
    fn one(ans: Answer) -> ProbeDriver {
        ProbeDriver {
            answers: RefCell::new(vec![ans]),
            calls: RefCell::new(Vec::new()),
        }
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
        let answers = self.answers.borrow();
        answers.first().cloned().unwrap_or_default()
    }
}

fn invoke_sinks(
    root: &Path,
    args: &[&str],
    driver: Option<&dyn DriverValue>,
    out: Sink,
    err: Sink,
) -> Answer {
    let a: Vec<Vec<u8>> = args.iter().map(|s| s.as_bytes().to_vec()).collect();
    let p = bytes(root);
    let mut reader: &[u8] = b"";
    let fc = FrontCall {
        workspace: Ok(ws(root)),
        pwd: p.clone(),
        me: append(&p, b"/driver-resolver"),
        admission: Admission::Module,
        args: &a,
        input: &mut reader,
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
        driver,
        out,
        err,
    };
    front_call(fc)
}

fn invoke(root: &Path, args: &[&str], driver: Option<&dyn DriverValue>) -> Answer {
    invoke_sinks(root, args, driver, Sink::capture(), Sink::capture())
}

fn posix_path(root: &Path) -> Vec<u8> {
    append(
        &bytes(root),
        format!(
            "/.contexture/storage/drivers/posix/driver{}",
            ctx_storage::sys::EXE_SUFFIX
        )
        .as_bytes(),
    )
}

fn custom_path(root: &Path, name: &str) -> Vec<u8> {
    append(
        &bytes(root),
        format!(
            "/.contexture/extensions/storage/drivers/{name}/driver{}",
            ctx_storage::sys::EXE_SUFFIX
        )
        .as_bytes(),
    )
}

const POSIX_CARD: &str = "{\"driver\":\"posix\",\"version\":\"6.0.0\",\"contract\":\"6\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{\"name\":\"exact\",\"description\":\"a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\"}],\"optional\":[\"store\",\"store.promote\",\"store.cond\"]}\n";

const EXACT_MODES: &str = "exact\ta case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\n";

#[test]
fn resolve_capability_check_and_modes_answer_the_exact_posix_bytes() {
    let root = scratch("posix-own");
    let path = posix_path(&root);
    for args in [
        &[][..],
        &["resolve"][..],
        &["--resolve"][..],
        &["resolve", "posix"][..],
    ] {
        let got = invoke(&root, args, None);
        assert_eq!(got.rc, 0, "{args:?}");
        assert!(got.stderr.is_empty(), "{args:?}");
        assert_eq!(got.stdout, append(&path, b"\n"), "resolve {args:?}");
    }
    for args in [
        &["capability"][..],
        &["--capability"][..],
        &["capabilities"][..],
        &["--capabilities"][..],
    ] {
        let got = invoke(&root, args, None);
        assert_eq!(got.rc, 0, "{args:?}");
        assert!(got.stderr.is_empty(), "{args:?}");
        assert_eq!(got.stdout, POSIX_CARD.as_bytes(), "{args:?}");
    }
    for args in [&["check"][..], &["verify"][..]] {
        let got = invoke(&root, args, None);
        assert_eq!(got.rc, 0, "{args:?}");
        assert!(got.stderr.is_empty(), "{args:?}");
        assert_eq!(
            String::from_utf8_lossy(&got.stdout),
            format!(
                "OK: storage driver 'posix' verified at {}\n",
                String::from_utf8_lossy(&path)
            ),
            "{args:?}"
        );
    }
    let got = invoke(&root, &["modes"], None);
    assert_eq!(got.rc, 0);
    assert!(got.stderr.is_empty());
    assert_eq!(good_string(&got.stdout), EXACT_MODES);
    let got = invoke(&root, &["modes", "posix", "extra"], None);
    assert_eq!(got.rc, 1);
    assert!(got.stdout.is_empty());
    assert_eq!(
        good_string(&got.stderr),
        "driver-resolver: ERROR: modes takes at most a driver name (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

fn good_string(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn require_and_has_answer_quietly_when_present_and_name_missing_capabilities() {
    let root = scratch("require-has");
    for args in [
        &["has", "store"][..],
        &["has", "search.mode.exact"][..],
        &["require", "store", "store.promote"][..],
    ] {
        let got = invoke(&root, args, None);
        assert_eq!(got.rc, 0, "{args:?}: {}", good_string(&got.stderr));
        assert!(got.stdout.is_empty(), "{args:?}");
        assert!(got.stderr.is_empty(), "{args:?}");
    }
    let miss = invoke(&root, &["has", "store.changelog"], None);
    assert_eq!(miss.rc, 1);
    assert!(miss.stdout.is_empty());
    assert!(miss.stderr.is_empty());

    let require_miss = invoke(
        &root,
        &["require", "store.changelog", "store.missing"],
        None,
    );
    assert_eq!(require_miss.rc, 2);
    assert!(require_miss.stdout.is_empty());
    assert_eq!(
        good_string(&require_miss.stderr),
        "driver-resolver: ERROR: driver 'posix' lacks capability: store.changelog store.missing (ERR_CAPABILITY_UNSUPPORTED)\n"
    );

    for (args, line) in [
        (
            &["has"][..],
            "driver-resolver: ERROR: has takes exactly one capability (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["has", "store", "extra"][..],
            "driver-resolver: ERROR: has takes exactly one capability (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["require"][..],
            "driver-resolver: ERROR: require takes one or more capabilities (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["has", "Store"][..],
            "driver-resolver: ERROR: malformed capability 'Store' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["require", "store", "bad!"][..],
            "driver-resolver: ERROR: malformed capability 'bad!' (ERR_INVALID_ARGUMENT)\n",
        ),
    ] {
        let got = invoke(&root, args, None);
        assert_eq!(got.rc, 1, "{args:?}");
        assert!(got.stdout.is_empty(), "{args:?}");
        assert_eq!(good_string(&got.stderr), line, "{args:?}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn move_state_answers_free_held_and_stale_bytes_and_refuses_arguments() {
    let root = scratch("move-state");
    let got = invoke(&root, &["move-state"], None);
    assert_eq!(got.rc, 0);
    assert_eq!(got.stdout, b"free\n");
    assert!(got.stderr.is_empty());

    let marker = root.join(".contexture/tmp/locks/storage-moving");
    std::fs::create_dir_all(&marker).expect("test setup");
    let pid = std::process::id().to_string();
    std::fs::write(marker.join("pid"), format!("{pid}\n")).expect("test setup");
    std::fs::write(marker.join("target"), b"posix\n").expect("test setup");
    std::fs::write(marker.join("source"), b"posix\n").expect("test setup");
    let got = invoke(&root, &["move-state"], None);
    assert_eq!(got.rc, 0);
    assert_eq!(got.stdout, b"held posix\n");
    assert!(got.stderr.is_empty());

    std::fs::remove_file(marker.join("target")).expect("test setup");
    let got = invoke(&root, &["move-state"], None);
    assert_eq!(got.rc, 0);
    assert_eq!(got.stdout, b"held\n");
    assert!(got.stderr.is_empty());

    std::fs::write(marker.join("target"), b"posix\n").expect("test setup");
    std::fs::write(marker.join("pid"), b"2147483647\n").expect("test setup");
    let got = invoke(&root, &["move-state"], None);
    assert_eq!(got.rc, 0);
    assert_eq!(got.stdout, b"stale posix\n");
    assert!(got.stderr.is_empty());

    let got = invoke(&root, &["move-state", "extra"], None);
    assert_eq!(got.rc, 1);
    assert!(got.stdout.is_empty());
    assert_eq!(
        good_string(&got.stderr),
        "driver-resolver: ERROR: move-state takes no argument (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn move_list_answers_the_raw_driver_listing_unfiltered_and_keeps_its_rc() {
    let root = scratch("move-list");
    let raw = b"{\"namespace\":\"note\",\"keys\":[\"bad key\",\"a\"]}\n";
    let driver = ProbeDriver::one(Answer {
        rc: 0,
        stdout: raw.to_vec(),
        stderr: Vec::new(),
    });
    let got = invoke(&root, &["move-list", "note"], Some(&driver));
    assert_eq!(got.rc, 0);
    assert_eq!(got.stdout, raw);
    assert!(got.stderr.is_empty());
    assert_eq!(
        driver.calls(),
        vec![vec![b"store.list".to_vec(), b"note".to_vec()]]
    );
    assert_eq!(driver.inputs(), vec![Vec::<u8>::new()]);

    let fail = ProbeDriver::one(Answer {
        rc: 1,
        stdout: b"partial\n".to_vec(),
        stderr: b"store.list: error: driver refused (ERR_STORAGE_READ)\n".to_vec(),
    });
    let got = invoke(&root, &["move-list", "note"], Some(&fail));
    assert_eq!(got.rc, 1);
    assert_eq!(got.stdout, b"partial\n");
    assert_eq!(
        got.stderr,
        b"store.list: error: driver refused (ERR_STORAGE_READ)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn custom_driver_own_commands_answer_their_card_bytes_and_refusals() {
    let root = scratch("custom-own");
    let custom = custom_path(&root, "custom");
    let got = invoke(&root, &["resolve", "custom"], None);
    assert_eq!(got.rc, 0);
    assert_eq!(got.stdout, append(&custom, b"\n"));
    assert!(got.stderr.is_empty());

    let card = "{\"driver\":\"custom\",\"version\":\"9.0.0\",\"contract\":\"6\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{\"name\":\"exact\",\"description\":\"custom note\"}],\"optional\":[\"store\"]}\n";
    let cap_driver = ProbeDriver::one(Answer {
        rc: 0,
        stdout: card.as_bytes().to_vec(),
        stderr: Vec::new(),
    });
    let got = invoke(&root, &["capability", "custom"], Some(&cap_driver));
    assert_eq!(got.rc, 0);
    assert_eq!(good_string(&got.stdout), card);
    assert!(got.stderr.is_empty());

    let check_driver = ProbeDriver::one(Answer {
        rc: 0,
        stdout: card.as_bytes().to_vec(),
        stderr: Vec::new(),
    });
    let got = invoke(&root, &["check", "custom"], Some(&check_driver));
    assert_eq!(got.rc, 0);
    assert_eq!(
        good_string(&got.stdout),
        format!(
            "OK: storage driver 'custom' verified at {}\n",
            good_string(&custom)
        )
    );
    assert!(got.stderr.is_empty());

    let modes_driver = ProbeDriver::one(Answer {
        rc: 0,
        stdout: card.as_bytes().to_vec(),
        stderr: Vec::new(),
    });
    let got = invoke(&root, &["modes", "custom"], Some(&modes_driver));
    assert_eq!(got.rc, 0);
    assert_eq!(got.stdout, b"exact\tcustom note\n");
    assert!(got.stderr.is_empty());

    let bad_card = "{\"driver\":\"bad\",\"version\":\"6.0.0\",\"contract\":\"4\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{\"name\":\"exact\",\"description\":\"d\"}],\"optional\":[\"store\"]}\n";
    let bad_driver = ProbeDriver::one(Answer {
        rc: 0,
        stdout: bad_card.as_bytes().to_vec(),
        stderr: Vec::new(),
    });
    let got = invoke(&root, &["check", "bad"], Some(&bad_driver));
    assert_eq!(got.rc, 2);
    assert!(got.stdout.is_empty());
    assert_eq!(
        good_string(&got.stderr),
        "driver-resolver: ERROR: driver 'bad' declares contract '4', not 6 (ERR_DRIVER_PROTOCOL)\n"
    );

    let handshake = ProbeDriver::one(Answer {
        rc: 2,
        stdout: Vec::new(),
        stderr: b"boom\n".to_vec(),
    });
    let got = invoke(&root, &["capability", "custom"], Some(&handshake));
    assert_eq!(got.rc, 2);
    assert!(got.stdout.is_empty());
    assert_eq!(
        good_string(&got.stderr),
        "driver-resolver: ERROR: capability handshake failed for driver 'custom': boom\n"
    );

    let silent = ProbeDriver::one(Answer {
        rc: 2,
        stdout: Vec::new(),
        stderr: Vec::new(),
    });
    let got = invoke(&root, &["check", "bad"], Some(&silent));
    assert_eq!(got.rc, 2);
    assert!(got.stdout.is_empty());
    assert_eq!(
        good_string(&got.stderr),
        "driver-resolver: ERROR: capability handshake failed for driver 'bad' with exit code 2 (ERR_DRIVER_PROTOCOL)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn own_commands_refuse_malformed_and_unknown_names_and_missing_values() {
    let root = scratch("own-refusals");
    let cases: &[(&[&str], i32, &str)] = &[
        (
            &["resolve", "../nosuch"],
            1,
            "driver-resolver: ERROR: malformed storage driver name '../nosuch' (letters, digits, dot, underscore, hyphen; not opening with a dot) (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["resolve", "ghost"],
            2,
            "driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n",
        ),
        (
            &["--driver=ghost", "resolve"],
            2,
            "driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n",
        ),
        (
            &["bogus", "extra"],
            1,
            "driver-resolver: ERROR: unknown command or invalid method: 'bogus' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["-d"],
            1,
            "driver-resolver: ERROR: -d requires driver name (ERR_INVALID_ARGUMENT)\n",
        ),
    ];
    for (args, rc, line) in cases {
        let got = invoke(&root, args, None);
        assert_eq!(got.rc, *rc, "{args:?}");
        assert!(got.stdout.is_empty(), "{args:?}");
        assert_eq!(good_string(&got.stderr), *line, "{args:?}");
    }

    let closed = Sink::live(Err(std::io::Error::new(
        std::io::ErrorKind::BrokenPipe,
        "closed",
    )));
    let got = invoke_sinks(&root, &["resolve"], None, closed, Sink::capture());
    assert_eq!(got.rc, 2);
    assert!(got.stdout.is_empty());
    assert_eq!(
        good_string(&got.stderr),
        "driver-resolver: ERROR: the answer cannot be written (ERR_STORAGE_WRITE)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}
