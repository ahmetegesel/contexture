//! The core posix driver called by name with no placed file consulted: a drawer holding no
//! placed entry answers reads, writes, and a batch the same as with entries in place, a script
//! at the placed posix path is neither opened nor started, a storage folder that is a file or a
//! non-executable driver never blocks posix, posix own commands answer with no verdict cache, and
//! a removed extension driver refuses rc 2 with a path-free line.

#![cfg(test)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use ctx_storage::front::{Admission, EnvPaths, FrontEdge, Opened, OpenedCall};
use ctx_storage::posix::{Answer, Nonce, Sink, Waits};
use ctx_storage::stop::Stop;

static NEXT: AtomicUsize = AtomicUsize::new(0);

const POSIX_CARD: &str = "{\"driver\":\"posix\",\"version\":\"6.0.0\",\"contract\":\"6\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{\"name\":\"exact\",\"description\":\"a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\"}],\"optional\":[\"store\",\"store.promote\",\"store.cond\"]}\n";

const EXACT_MODES: &str = "exact\ta case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\n";

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn bytes(p: &Path) -> Vec<u8> {
    p.to_string_lossy().as_bytes().to_vec()
}

fn append(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut v = a.to_vec();
    v.extend_from_slice(b);
    v
}

fn scratch(label: &str, placed: bool) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "posix-no-placed-{label}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    for dir in [".contexture/modules/note", ".contexture/tmp"] {
        std::fs::create_dir_all(root.join(dir)).expect("test setup");
    }
    std::fs::write(root.join(".contexture/config"), "record.format: 2\n").expect("test setup");
    std::fs::write(
        root.join(".contexture/modules/note/data"),
        "root: .contexture/notes\nkey: <id>\n",
    )
    .expect("test setup");
    if placed {
        let dir = root.join(".contexture/storage/drivers/posix");
        std::fs::create_dir_all(&dir).expect("test setup");
        let driver = dir.join(format!("driver{}", ctx_storage::sys::EXE_SUFFIX));
        std::fs::write(&driver, b"").expect("test setup");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&driver, std::fs::Permissions::from_mode(0o755))
                .expect("test setup");
        }
    }
    root
}

fn invoke(root: &Path, args: &[&str], input: &[u8]) -> Answer {
    let r = bytes(root);
    let drawer = append(&r, b"/.contexture");
    let fallback = append(&r, b"/.contexture/tmp");
    let opened = Opened::new(r.clone(), drawer, fallback, Waits::product(), Vec::new());
    let edge = FrontEdge {
        pwd: r.clone(),
        me: append(&r, b"/driver-resolver"),
        help: false,
        env_driver: Vec::new(),
        scratch_root: append(&r, b"/.contexture/tmp"),
        stop: Stop::none(),
        move_token: Vec::new(),
        pid: b"4242".to_vec(),
        start_token: None,
        local_time: fixed_time,
        env_paths: EnvPaths::default(),
        nonce_seed: 7,
        driver: None,
    };
    let a: Vec<Vec<u8>> = args.iter().map(|s| s.as_bytes().to_vec()).collect();
    let mut reader: &[u8] = input;
    opened.call(
        &edge,
        OpenedCall {
            admission: Admission::Module,
            args: &a,
            input: &mut reader,
            move_token: Vec::new(),
            help: None,
            env_driver: None,
            nonce: Nonce::fixed(7),
            arm: None,
            driver: None,
            out: Sink::capture(),
            err: Sink::capture(),
        },
    )
}

fn replace(hay: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    if from.is_empty() {
        return hay.to_vec();
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < hay.len() {
        if hay[i..].starts_with(from) {
            out.extend_from_slice(to);
            i += from.len();
        } else {
            out.push(hay[i]);
            i += 1;
        }
    }
    out
}

fn masked(a: &Answer, root: &Path) -> Answer {
    let r = bytes(root);
    let m = |v: &[u8]| replace(v, &r, b"<ROOT>");
    Answer {
        rc: a.rc,
        stdout: m(&a.stdout),
        stderr: m(&a.stderr),
    }
}

fn tree(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn visit(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for p in paths {
            if p.is_dir() {
                visit(base, &p, out);
            } else {
                let rel = p
                    .strip_prefix(base)
                    .unwrap_or(&p)
                    .to_string_lossy()
                    .into_owned();
                out.push((rel, std::fs::read(&p).unwrap_or_default()));
            }
        }
    }
    let mut out = Vec::new();
    let notes = root.join(".contexture/notes");
    if notes.is_dir() {
        visit(&notes, &notes, &mut out);
    }
    out
}

fn exercise(root: &Path) -> Vec<(&'static str, Answer)> {
    let steps: Vec<(&'static str, Vec<&'static str>, Vec<u8>)> = vec![
        (
            "store.put a",
            vec!["store.put", "note", "a"],
            b"one\n".to_vec(),
        ),
        (
            "store.put b",
            vec!["store.put", "note", "b"],
            b"two\n".to_vec(),
        ),
        (
            "store.put c",
            vec!["store.put", "note", "c"],
            b"three\n".to_vec(),
        ),
        ("store.get a", vec!["store.get", "note", "a"], Vec::new()),
        ("store.list", vec!["store.list", "note"], Vec::new()),
        (
            "store.batch",
            vec!["store.batch", "note"],
            b"action=put\nkey=d\nif-match=absent\nvalue_b64=Zm91cg==\naction=delete\nkey=b\n"
                .to_vec(),
        ),
        ("store.get d", vec!["store.get", "note", "d"], Vec::new()),
        ("store.scan", vec!["store.scan", "note"], Vec::new()),
        (
            "store.search",
            vec!["store.search", "note", "exact", "20"],
            b"query=four\n".to_vec(),
        ),
        (
            "store.delete",
            vec!["store.delete", "note", "a"],
            Vec::new(),
        ),
    ];
    steps
        .iter()
        .map(|(name, args, input)| (*name, invoke(root, args, input)))
        .collect()
}

fn assert_same_answers(label: &str, base: &Path, base_answers: &[(&str, Answer)], other: &Path) {
    let got = exercise(other);
    for ((name, a), (_, b)) in base_answers.iter().zip(got.iter()) {
        let (ma, mb) = (masked(a, base), masked(b, other));
        assert_eq!(
            (mb.rc, &mb.stdout, &mb.stderr),
            (ma.rc, &ma.stdout, &ma.stderr),
            "{label}: {name} differs"
        );
    }
    assert_eq!(tree(other), tree(base), "{label}: the notes tree differs");
}

#[test]
fn posix_answers_reads_writes_and_batch_the_same_with_no_placed_entries() {
    let base = scratch("bare-base", true);
    let bare = scratch("bare-none", false);
    let base_answers = exercise(&base);
    for (name, a) in &base_answers {
        assert_eq!(
            a.rc,
            0,
            "baseline {name}: {}",
            String::from_utf8_lossy(&a.stderr)
        );
        assert!(a.stderr.is_empty(), "baseline {name} stderr");
    }
    assert_same_answers("bare drawer", &base, &base_answers, &bare);
    assert!(
        !bare.join(".contexture/storage").exists(),
        "the bare drawer has no placed storage entry"
    );
    assert!(!bare.join(".contexture/runtime").exists());
    assert!(!bare.join(".contexture/tmp/driver-verdicts").exists());
    assert!(!base.join(".contexture/tmp/driver-verdicts").exists());
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&bare);
}

#[test]
fn a_script_at_the_placed_posix_driver_is_not_opened_or_started() {
    let base = scratch("script-base", true);
    let scripted = scratch("script-placed", false);
    let base_answers = exercise(&base);

    let marker = scripted.join(".contexture/tmp/script-started.txt");
    let dir = scripted.join(".contexture/storage/drivers/posix");
    std::fs::create_dir_all(&dir).expect("test setup");
    let script = format!(
        "#!/bin/sh\nprintf started > '{}'\nprintf 'poisoned out\\n'\nprintf 'poisoned err\\n' >&2\nexit 7\n",
        marker.to_string_lossy()
    );
    let driver = dir.join(format!("driver{}", ctx_storage::sys::EXE_SUFFIX));
    std::fs::write(&driver, script.as_bytes()).expect("test setup");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&driver, std::fs::Permissions::from_mode(0o755))
            .expect("test setup");
    }

    assert_same_answers("scripted placed driver", &base, &base_answers, &scripted);
    assert!(
        !marker.exists(),
        "the script at the placed posix path was started"
    );
    assert!(!scripted.join(".contexture/tmp/driver-verdicts").exists());
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&scripted);
}

#[test]
fn posix_answers_when_the_storage_folder_is_a_regular_file_and_the_driver_is_unusable() {
    let base = scratch("unusable-base", true);
    let base_answers = exercise(&base);

    let storage_file = scratch("storage-file", false);
    std::fs::write(storage_file.join(".contexture/storage"), b"not a folder\n")
        .expect("test setup");
    assert_same_answers(
        "storage as a regular file",
        &base,
        &base_answers,
        &storage_file,
    );

    let nonexec = scratch("nonexec-driver", false);
    let dir = nonexec.join(".contexture/storage/drivers/posix");
    std::fs::create_dir_all(&dir).expect("test setup");
    let driver = dir.join(format!("driver{}", ctx_storage::sys::EXE_SUFFIX));
    std::fs::write(&driver, b"#!/bin/sh\nexit 7\n").expect("test setup");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&driver, std::fs::Permissions::from_mode(0o644))
            .expect("test setup");
    }
    assert_same_answers(
        "non-executable placed driver",
        &base,
        &base_answers,
        &nonexec,
    );

    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&storage_file);
    let _ = std::fs::remove_dir_all(&nonexec);
}

#[test]
fn posix_own_commands_answer_without_a_placed_driver() {
    let base = scratch("own-base", true);
    let bare = scratch("own-bare", false);
    let cases: &[(&[&str], i32)] = &[
        (&[], 0),
        (&["resolve"], 0),
        (&["resolve", "posix"], 0),
        (&["--resolve"], 0),
        (&["capability"], 0),
        (&["modes"], 0),
        (&["check"], 0),
        (&["verify"], 0),
        (&["require", "store"], 0),
        (&["has", "store.cond"], 0),
        (&["require", "store.changelog"], 2),
    ];
    let nominal = |root: &Path| {
        append(
            &bytes(root),
            format!(
                "/.contexture/storage/drivers/posix/driver{}",
                ctx_storage::sys::EXE_SUFFIX
            )
            .as_bytes(),
        )
    };
    for (args, rc) in cases {
        let a = invoke(&base, args, b"");
        let b = invoke(&bare, args, b"");
        assert_eq!(
            a.rc,
            *rc,
            "baseline {args:?}: {}",
            String::from_utf8_lossy(&a.stderr)
        );
        assert_eq!(
            b.rc,
            *rc,
            "bare {args:?}: {}",
            String::from_utf8_lossy(&b.stderr)
        );
        let (ma, mb) = (masked(&a, &base), masked(&b, &bare));
        assert_eq!(
            (mb.rc, &mb.stdout, &mb.stderr),
            (ma.rc, &ma.stdout, &ma.stderr),
            "{args:?} differs with no placed driver"
        );
        let path = nominal(&bare);
        match *args {
            [] | ["resolve", ..] | ["--resolve"] => {
                assert_eq!(b.stdout, append(&path, b"\n"), "{args:?}");
            }
            ["capability", ..] => assert_eq!(String::from_utf8_lossy(&b.stdout), POSIX_CARD),
            ["modes", ..] => assert_eq!(String::from_utf8_lossy(&b.stdout), EXACT_MODES),
            ["check", ..] | ["verify", ..] => assert_eq!(
                String::from_utf8_lossy(&b.stdout),
                format!(
                    "OK: storage driver 'posix' verified at {}\n",
                    String::from_utf8_lossy(&path)
                ),
                "{args:?}"
            ),
            ["require", "store.changelog"] => assert_eq!(
                String::from_utf8_lossy(&b.stderr),
                "driver-resolver: ERROR: driver 'posix' lacks capability: store.changelog (ERR_CAPABILITY_UNSUPPORTED)\n"
            ),
            _ => {
                assert!(b.stdout.is_empty(), "{args:?}");
                assert!(b.stderr.is_empty(), "{args:?}");
            }
        }
    }
    assert!(!bare.join(".contexture/storage").exists());
    assert!(!bare.join(".contexture/tmp/driver-verdicts").exists());
    assert!(!base.join(".contexture/tmp/driver-verdicts").exists());
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&bare);
}

#[test]
fn a_removed_extension_driver_refuses_rc2_and_names_no_drawer_path() {
    let root = scratch("ext-gone", false);
    let root_text = String::from_utf8_lossy(&bytes(&root)).into_owned();
    let gone_line = b"driver-resolver: ERROR: storage driver 'gone' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n";
    let assert_path_free = |label: &str, ans: &Answer| {
        assert_eq!(
            ans.rc,
            2,
            "{label}: {}",
            String::from_utf8_lossy(&ans.stderr)
        );
        assert!(ans.stdout.is_empty(), "{label}");
        assert_eq!(ans.stderr.as_slice(), gone_line, "{label}");
        assert!(
            !ans.stderr
                .windows(root_text.len())
                .any(|w| w == root_text.as_bytes()),
            "{label}"
        );
        assert!(!ans.stderr.windows(12).any(|w| w == b".contexture"));
    };

    for (args, label) in [
        (&["resolve", "gone"][..], "missing resolve"),
        (&["--driver=gone", "store.list", "note"][..], "missing list"),
        (
            &["--driver=gone", "require", "store"][..],
            "missing require",
        ),
        (&["--driver=gone", "has", "store"][..], "missing has"),
    ] {
        let ans = invoke(&root, args, b"");
        assert_path_free(label, &ans);
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = root.join(".contexture/extensions/storage/drivers/gone");
        std::fs::create_dir_all(&dir).expect("test setup");
        let driver = dir.join(format!("driver{}", ctx_storage::sys::EXE_SUFFIX));
        let card = r#"{"driver":"gone","version":"6.0.0","contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"d"}],"optional":["store","store.promote","store.cond"]}"#;
        let script = format!(
            "#!/bin/sh\ncase \"$1\" in\n  capability) printf '%s\\n' '{card}' ;;\n  store.list) printf '%s\\n' '{{\"namespace\":\"note\",\"keys\":[]}}' ;;\n  *) exit 2 ;;\nesac\n"
        );
        std::fs::write(&driver, script.as_bytes()).expect("test setup");
        std::fs::set_permissions(&driver, std::fs::Permissions::from_mode(0o755))
            .expect("test setup");
        let ans = invoke(&root, &["--driver=gone", "store.list", "note"], b"");
        assert_eq!(ans.rc, 0, "{}", String::from_utf8_lossy(&ans.stderr));
        assert_eq!(ans.stdout, b"{\"namespace\":\"note\",\"keys\":[]}\n");
        assert!(ans.stderr.is_empty());
        let verdicts = root.join(".contexture/tmp/driver-verdicts");
        assert!(
            verdicts.is_dir()
                && std::fs::read_dir(&verdicts)
                    .map(|mut e| e.next().is_some())
                    .unwrap_or(false),
            "the extension handshake caches its verdict"
        );

        std::fs::remove_file(&driver).expect("test setup");
        for (args, label) in [
            (&["resolve", "gone"][..], "removed resolve"),
            (&["--driver=gone", "store.list", "note"][..], "removed list"),
            (
                &["--driver=gone", "require", "store"][..],
                "removed require",
            ),
            (&["--driver=gone", "has", "store"][..], "removed has"),
        ] {
            let ans = invoke(&root, args, b"");
            assert_path_free(label, &ans);
        }

        std::fs::write(&driver, b"#!/bin/sh\nexit 0\n").expect("test setup");
        std::fs::set_permissions(&driver, std::fs::Permissions::from_mode(0o644))
            .expect("test setup");
        for (args, label) in [
            (&["resolve", "gone"][..], "nonexec resolve"),
            (&["--driver=gone", "store.list", "note"][..], "nonexec list"),
            (
                &["--driver=gone", "require", "store"][..],
                "nonexec require",
            ),
            (&["--driver=gone", "has", "store"][..], "nonexec has"),
        ] {
            let ans = invoke(&root, args, b"");
            assert_path_free(label, &ans);
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}
