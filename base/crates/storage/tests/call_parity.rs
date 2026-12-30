//! The call value and the shell over it: every read operation and the dispatch refusals answer
//! the same exit code, stdout bytes, and stderr bytes through a direct call and through the
//! started shell, with the pinned byte forms; a closed stream keeps the direct live sink's
//! refusal line; a direct call reads no environment value; and the lookup refusal follows the
//! argument checks.

#![cfg(test)]

use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use ctx_storage::drawer::LookupError;
use ctx_storage::posix::{call, Answer, Call, Nonce, Sink, Waits, Workspace};
use ctx_storage::sys::{enter, os_bytes, q};

static NEXT: AtomicUsize = AtomicUsize::new(0);

const START: &[u8] = b"\x1eCALL_PARITY_START\x1e\n";
const END: &[u8] = b"\x1eCALL_PARITY_END\x1e\n";
const NOTES: &str = "root: .contexture/notes\nkey: <id>\n";
const POSIX_CARD: &str = "{\"driver\":\"posix\",\"version\":\"6.0.0\",\"contract\":\"6\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{\"name\":\"exact\",\"description\":\"a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\"}],\"optional\":[\"store\",\"store.promote\",\"store.cond\"]}\n";

fn parity_root() -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("call-parity")
}

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = parity_root().join(format!("{label}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let c = root.join(".contexture");
    fs::create_dir_all(c.join("modules/notes")).expect("the module folder");
    fs::create_dir_all(c.join("notes")).expect("the notes root");
    fs::create_dir_all(c.join("tmp")).expect("the scratch folder");
    fs::write(c.join("config"), "record.format: 1\n").expect("the drawer config");
    fs::write(
        c.join("modules/notes/module"),
        "# summary: notes\n# data-format: 1\n",
    )
    .expect("the module manifest");
    fs::write(c.join("modules/notes/data"), NOTES).expect("the data file");
    fs::write(c.join("notes/k1"), "one\n").expect("the first key");
    fs::write(c.join("notes/k2"), "two\n").expect("the second key");
    root
}

fn fallback_scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = parity_root().join(format!("{label}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let c = root.join(".contexture");
    fs::create_dir_all(c.join("modules/notes")).expect("the module folder");
    fs::create_dir_all(c.join("notes")).expect("the notes root");
    fs::create_dir_all(c.join("legacy")).expect("the fallback root");
    fs::create_dir_all(c.join("tmp")).expect("the scratch folder");
    fs::write(c.join("config"), "record.format: 1\n").expect("the drawer config");
    fs::write(
        c.join("modules/notes/module"),
        "# summary: notes\n# data-format: 1\n",
    )
    .expect("the module manifest");
    fs::write(
        c.join("modules/notes/data"),
        "root: .contexture/notes\nfallback_root: .contexture/legacy\nkey: <id>\n",
    )
    .expect("the data file");
    fs::write(c.join("legacy/k2"), "old\n").expect("the fallback value");
    root
}

fn plant(root: &Path, rel: &str, bytes: &[u8]) {
    let at = root.join(rel);
    if let Some(parent) = at.parent() {
        fs::create_dir_all(parent).expect("the plant parent");
    }
    fs::write(at, bytes).expect("the plant");
}

fn add_namespace(root: &Path, ns: &str, data: &str) {
    let c = root.join(".contexture");
    fs::create_dir_all(c.join("modules").join(ns)).expect("the module folder");
    fs::create_dir_all(c.join(ns)).expect("the namespace root");
    fs::write(
        c.join("modules").join(ns).join("module"),
        format!("# summary: {ns}\n# data-format: 1\n"),
    )
    .expect("the module manifest");
    fs::write(c.join("modules").join(ns).join("data"), data).expect("the data file");
}

fn rich_scratch(label: &str) -> PathBuf {
    let root = scratch(label);
    plant(&root, ".contexture/notes/folder/k3", b"three\n");
    plant(&root, ".contexture/notes/other/k4", b"four\n");
    add_namespace(&root, "extra", "root: .contexture/extra\nkey: <id>\n");
    plant(&root, ".contexture/extra/x1", b"ex\n");
    root
}

fn workspace_value(root: &Path) -> Workspace {
    let root_b = os_bytes(root.as_os_str());
    let drawer = q(&[&root_b, b"/.contexture"]);
    let fallback_tmp = q(&[&root_b, b"/.contexture/tmp/contexture-parity"]);
    Workspace {
        root: root_b,
        drawer,
        fallback_tmp,
        waits: Waits::product(),
    }
}

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn direct_full(
    workspace: Result<Workspace, LookupError>,
    args: &[&str],
    input: &mut dyn Read,
    name: &[u8],
    place: &[u8],
    out: Sink,
    err: Sink,
) -> Answer {
    let args: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    call(Call {
        workspace,
        name: name.to_vec(),
        place: place.to_vec(),
        args: &args,
        input,
        help: false,
        move_token: Vec::new(),
        scratch_root: Vec::new(),
        stop: ctx_storage::stop::Stop::none(),
        pid: b"4242".to_vec(),
        start_token: None,
        nonce: Nonce::fixed(1),
        local_time: fixed_time,
        arm: None,
        out,
        err,
    })
}

fn direct(workspace: Result<Workspace, LookupError>, args: &[&str], input: &[u8]) -> Answer {
    let mut cursor = Cursor::new(input.to_vec());
    direct_full(
        workspace,
        args,
        &mut cursor,
        b"posix",
        b"",
        Sink::capture(),
        Sink::capture(),
    )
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

struct ShellResult {
    rc: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn command_at(
    cwd: &Path,
    ceiling: &Path,
    tmp: &Path,
    args: &[&str],
    named: Option<(&str, &str)>,
) -> Command {
    let mut cmd = Command::new(std::env::current_exe().expect("the test executable"));
    cmd.args([
        "--exact",
        "call_parity_child_helper",
        "--quiet",
        "--nocapture",
    ])
    .current_dir(cwd)
    .env("CTX_CALL_PARITY_ARGS", args.join("\n"))
    .env("PWD", cwd)
    .env("TMPDIR", tmp)
    .env("USER", "parity")
    .env("CTX_CEILING_DIRECTORIES", ceiling)
    .env_remove("CTX_DIR")
    .env_remove("CTX_ROOT")
    .env_remove("CTX_HELP")
    .env_remove("CTX_STORAGE_MOVE")
    .env_remove("CTX_SCRATCH_ROOT")
    .env_remove("CTX_BATCH_TEST_STOP")
    .env_remove("CTX_CALL_PARITY_NAMED")
    .env_remove("CTX_CALL_PARITY_NAME")
    .env_remove("CTX_CALL_PARITY_PLACE")
    .env_remove("CTX_CALL_PARITY_CLOSED_STDOUT")
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    if let Some((name, place)) = named {
        cmd.env("CTX_CALL_PARITY_NAMED", "1")
            .env("CTX_CALL_PARITY_NAME", name)
            .env("CTX_CALL_PARITY_PLACE", place);
    }
    cmd
}

fn shell_at(
    cwd: &Path,
    ceiling: &Path,
    tmp: &Path,
    args: &[&str],
    input: &[u8],
    named: Option<(&str, &str)>,
) -> ShellResult {
    let mut cmd = command_at(cwd, ceiling, tmp, args, named);
    let mut child = cmd.spawn().expect("the call parity child");
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input);
    }
    let out = child.wait_with_output().expect("the child answer");
    ShellResult {
        rc: out.status.code().unwrap_or(-1),
        stdout: between(&out.stdout),
        stderr: out.stderr,
    }
}

fn shell_normal(
    root: &Path,
    ceiling: &Path,
    args: &[&str],
    input: &[u8],
    named: Option<(&str, &str)>,
) -> ShellResult {
    shell_at(
        root,
        ceiling,
        &root.join(".contexture/tmp"),
        args,
        input,
        named,
    )
}

fn shell_unreadable_stdin(root: &Path, ceiling: &Path, args: &[&str], label: &str) -> ShellResult {
    let path = root.join(label);
    let file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .expect("the write-only input file");
    let mut cmd = command_at(root, ceiling, &root.join(".contexture/tmp"), args, None);
    cmd.stdin(Stdio::from(file));
    let child = cmd.spawn().expect("the call parity child");
    let out = child.wait_with_output().expect("the child answer");
    ShellResult {
        rc: out.status.code().unwrap_or(-1),
        stdout: between(&out.stdout),
        stderr: out.stderr,
    }
}

#[cfg(unix)]
fn shell_closed_stdout(root: &Path, ceiling: &Path, args: &[&str]) -> ShellResult {
    let mut cmd = command_at(root, ceiling, &root.join(".contexture/tmp"), args, None);
    cmd.env("CTX_CALL_PARITY_CLOSED_STDOUT", "1");
    let mut child = cmd.spawn().expect("the closed stdout child");
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(b"");
    }
    let out = child.wait_with_output().expect("the closed stdout answer");
    ShellResult {
        rc: out.status.code().unwrap_or(-1),
        stdout: between(&out.stdout),
        stderr: out.stderr,
    }
}

fn parity_one(
    root: &Path,
    ceiling: &Path,
    ws: Result<Workspace, LookupError>,
    args: &[&str],
    input: &[u8],
    named: Option<(&str, &str)>,
) -> (Answer, ShellResult) {
    let (name, place): (&[u8], &[u8]) = match named {
        Some((n, p)) => (n.as_bytes(), p.as_bytes()),
        None => (b"posix", b""),
    };
    let mut cursor = Cursor::new(input.to_vec());
    let direct = direct_full(
        ws,
        args,
        &mut cursor,
        name,
        place,
        Sink::capture(),
        Sink::capture(),
    );
    let shell = shell_normal(root, ceiling, args, input, named);
    (direct, shell)
}

fn assert_same(direct: &Answer, shell: &ShellResult, label: &str) {
    assert_eq!(
        (
            direct.rc,
            direct.stdout.as_slice(),
            direct.stderr.as_slice()
        ),
        (shell.rc, shell.stdout.as_slice(), shell.stderr.as_slice()),
        "{label}"
    );
}

#[test]
fn call_parity_child_helper() {
    let Some(raw) = std::env::var_os("CTX_CALL_PARITY_ARGS") else {
        return;
    };
    let text = raw.to_string_lossy().into_owned();
    let args: Vec<std::ffi::OsString> = if text.is_empty() {
        Vec::new()
    } else {
        text.split('\n').map(std::ffi::OsString::from).collect()
    };
    let mut out = std::io::stdout();
    let _ = out.write_all(START);
    let _ = out.flush();
    #[cfg(unix)]
    let closed_restore = if std::env::var_os("CTX_CALL_PARITY_CLOSED_STDOUT").is_some() {
        extern "C" {
            fn dup(fd: i32) -> i32;
            fn close(fd: i32) -> i32;
        }
        // SAFETY: the stub duplicates its own standard output to keep the END marker, then
        // closes descriptor 1 so the shell call runs with a closed standard output
        let saved = unsafe { dup(1) };
        if saved >= 0 {
            // SAFETY: descriptor 1 is this stub's standard output
            unsafe { close(1) };
            Some(saved)
        } else {
            None
        }
    } else {
        None
    };
    let rc = if std::env::var_os("CTX_CALL_PARITY_NAMED").is_some() {
        let name = std::env::var_os("CTX_CALL_PARITY_NAME")
            .map(|v| v.to_string_lossy().into_owned().into_bytes())
            .unwrap_or_default();
        let place = std::env::var_os("CTX_CALL_PARITY_PLACE")
            .map(|v| v.to_string_lossy().into_owned().into_bytes())
            .unwrap_or_default();
        ctx_storage::posix::main_named(&args, &name, &place)
    } else {
        ctx_storage::posix::main(&args)
    };
    #[cfg(unix)]
    if let Some(saved) = closed_restore {
        use std::io::Write as _;
        use std::os::fd::FromRawFd;
        // SAFETY: saved is the duplicate descriptor this stub made before closing descriptor 1
        let mut f = unsafe { fs::File::from_raw_fd(saved) };
        let _ = f.write_all(END);
        let _ = f.flush();
        std::process::exit(rc);
    }
    let _ = out.write_all(END);
    let _ = out.flush();
    std::process::exit(rc);
}

#[test]
fn read_operations_answer_same_bytes_through_function_and_shell() {
    let root = scratch("ops");
    let ws = workspace_value(&root);
    let ceiling = parity_root();
    let cases: &[(&[&str], &str)] = &[
        (&["capability"], ""),
        (&["store.list", "notes"], ""),
        (&["store.list", "notes", "k1"], ""),
        (&["store.get", "notes", "k1"], ""),
        (&["store.get", "notes", "k1", "k2"], ""),
        (&["store.get", "notes", "k3"], ""),
        (&["store.scan", "notes"], ""),
        (&["storage.health", "notes"], ""),
        (&["storage.healths", "notes"], ""),
        (&["storage.place", "notes"], ""),
        (&["bogus"], ""),
        (&["store.list"], ""),
        (&["storage.health"], ""),
        (&["storage.health", "notes", "extra"], ""),
        (&["storage.healths"], ""),
    ];
    let mut answers = Vec::new();
    for (args, input) in cases {
        let (direct, shell) = parity_one(
            &root,
            &ceiling,
            Ok(ws.clone()),
            args,
            input.as_bytes(),
            None,
        );
        assert_same(&direct, &shell, &format!("{args:?}"));
        answers.push((*args, direct));
    }
    let answer = |args: &[&str]| -> Answer {
        answers
            .iter()
            .find(|(a, _)| *a == args)
            .map(|(_, ans)| ans.clone())
            .expect("the case ran")
    };
    assert_eq!(
        answer(&["capability"]),
        Answer {
            rc: 0,
            stdout: POSIX_CARD.as_bytes().to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        answer(&["store.list", "notes"]),
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"keys\":[\"k1\",\"k2\"]}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        answer(&["store.get", "notes", "k1"]),
        Answer {
            rc: 0,
            stdout: b"one\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        answer(&["store.get", "notes", "k1", "k2"]),
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"items\":[{\"key\":\"k1\",\"value\":\"one\\n\"},{\"key\":\"k2\",\"value\":\"two\\n\"}]}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        answer(&["store.get", "notes", "k3"]),
        Answer {
            rc: 1,
            stdout: Vec::new(),
            stderr: b"store.get: error: key 'k3' not found in namespace 'notes' (ERR_ENTITY_NOT_FOUND)\n".to_vec(),
        }
    );
    assert_eq!(
        answer(&["storage.health", "notes"]),
        Answer {
            rc: 0,
            stdout: b"{\"driver\":\"posix\",\"namespace\":\"notes\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":true,\"locked\":false}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        answer(&["storage.place", "notes"]),
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"root\":\".contexture/notes\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        answer(&["bogus"]),
        Answer {
            rc: 2,
            stdout: Vec::new(),
            stderr: b"bogus: error: unknown function 'bogus' (ERR_CAPABILITY_UNSUPPORTED)\n"
                .to_vec(),
        }
    );
    assert_eq!(
        answer(&["store.list"]),
        Answer {
            rc: 1,
            stdout: Vec::new(),
            stderr: b"store.list: error: store.list takes the namespace and an optional key prefix (ERR_INVALID_ARGUMENT)\n".to_vec(),
        }
    );
    assert_eq!(
        answer(&["storage.health"]),
        Answer {
            rc: 1,
            stdout: Vec::new(),
            stderr: b"storage.health: error: storage.health takes the namespace (ERR_INVALID_ARGUMENT)\n".to_vec(),
        }
    );
    assert_eq!(
        answer(&["storage.health", "notes", "extra"]),
        Answer {
            rc: 1,
            stdout: Vec::new(),
            stderr: b"storage.health: error: unexpected argument 'extra' (ERR_INVALID_ARGUMENT)\n"
                .to_vec(),
        }
    );

    let named = Some(("alt", "custom/alt"));
    let (direct, shell) = parity_one(&root, &ceiling, Ok(ws.clone()), &["capability"], b"", named);
    assert_same(&direct, &shell, "named capability");
    let named_card = POSIX_CARD.replace("\"driver\":\"posix\"", "\"driver\":\"alt\"");
    assert_eq!(direct.stdout, named_card.as_bytes());

    let froot = fallback_scratch("fallback");
    let fws = workspace_value(&froot);
    let (direct, shell) = parity_one(
        &froot,
        &ceiling,
        Ok(fws),
        &["store.get", "notes", "k2"],
        b"",
        None,
    );
    assert_same(&direct, &shell, "fallback notice");
    assert_eq!(
        direct,
        Answer {
            rc: 0,
            stdout: b"old\n".to_vec(),
            stderr:
                b"store.get: notice: namespace 'notes' was read from its deprecated fallback root\n"
                    .to_vec(),
        }
    );
}

fn read_pair_case(
    ceiling: &Path,
    args: &[&str],
    input: &[u8],
    fallback: bool,
    prepare: impl Fn(&Path),
) -> (Answer, PathBuf, PathBuf) {
    let rd = if fallback {
        fallback_scratch("read-matrix-d")
    } else {
        rich_scratch("read-matrix-d")
    };
    let rs = if fallback {
        fallback_scratch("read-matrix-s")
    } else {
        rich_scratch("read-matrix-s")
    };
    prepare(&rd);
    prepare(&rs);
    let direct = direct_full(
        Ok(workspace_value(&rd)),
        args,
        &mut Cursor::new(input.to_vec()),
        b"posix",
        b"",
        Sink::capture(),
        Sink::capture(),
    );
    let shell = shell_normal(&rs, ceiling, args, input, None);
    assert_same(&direct, &shell, &format!("read matrix {args:?}"));
    assert_eq!(
        tree_snapshot(&rd),
        tree_snapshot(&rs),
        "read matrix tree {args:?}"
    );
    (direct, rd, rs)
}

#[test]
fn read_operation_matrix_answers_same_bytes_and_tree_through_function_and_shell() {
    let ceiling = parity_root();
    let content = |_r: &Path| {};
    let cases: &[(&[&str], &str)] = &[
        (&["capability"], ""),
        (&["store.list", "notes"], ""),
        (&["store.list", "notes", "folder/"], ""),
        (&["store.list", "notes", "k"], ""),
        (&["store.get", "notes", "k1"], ""),
        (&["store.get", "notes", "k1", "k2"], ""),
        (&["store.get", "notes", "k1", "k2", "k9"], ""),
        (&["store.get", "notes", "k9"], ""),
        (&["store.scan", "notes"], ""),
        (&["storage.health", "notes"], ""),
        (&["storage.healths", "notes", "extra"], ""),
        (&["storage.place", "notes"], ""),
        (&["bogus"], ""),
        (&["store.list"], ""),
        (&["store.list", "notes", "k", "extra"], ""),
        (&["store.get", "notes"], ""),
        (&["store.scan"], ""),
        (&["store.scan", "notes", "extra"], ""),
        (&["storage.health"], ""),
        (&["storage.health", "notes", "extra"], ""),
        (&["storage.healths"], ""),
        (&["storage.place"], ""),
        (&["storage.place", "notes", "extra"], ""),
    ];
    let mut answers = Vec::new();
    for (args, input) in cases {
        let (direct, _, _) = read_pair_case(&ceiling, args, input.as_bytes(), false, content);
        answers.push((*args, direct));
    }
    let answer = |args: &[&str]| -> Answer {
        answers
            .iter()
            .find(|(a, _)| *a == args)
            .map(|(_, ans)| ans.clone())
            .expect("the read matrix case ran")
    };
    assert_eq!(
        answer(&["capability"]),
        Answer {
            rc: 0,
            stdout: POSIX_CARD.as_bytes().to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        answer(&["store.list", "notes"]),
        Answer {
            rc: 0,
            stdout:
                b"{\"namespace\":\"notes\",\"keys\":[\"folder/k3\",\"k1\",\"k2\",\"other/k4\"]}\n"
                    .to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        answer(&["store.list", "notes", "folder/"]),
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"keys\":[\"folder/k3\"]}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        answer(&["store.get", "notes", "k1", "k2", "k9"]),
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"items\":[{\"key\":\"k1\",\"value\":\"one\\n\"},{\"key\":\"k2\",\"value\":\"two\\n\"},{\"key\":\"k9\",\"missing\":true}]}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        answer(&["store.get", "notes", "k9"]),
        Answer {
            rc: 1,
            stdout: Vec::new(),
            stderr: b"store.get: error: key 'k9' not found in namespace 'notes' (ERR_ENTITY_NOT_FOUND)\n".to_vec(),
        }
    );
    assert_eq!(
        answer(&["storage.healths", "notes", "extra"]),
        Answer {
            rc: 0,
            stdout: b"{\"driver\":\"posix\",\"namespace\":\"notes\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":true,\"locked\":false}\n{\"driver\":\"posix\",\"namespace\":\"extra\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":true,\"locked\":false}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        answer(&["storage.place", "notes"]),
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"root\":\".contexture/notes\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(answer(&["bogus"]).rc, 2);
    for usage in [
        &["store.list"][..],
        &["store.list", "notes", "k", "extra"][..],
        &["store.get", "notes"][..],
        &["store.scan"][..],
        &["store.scan", "notes", "extra"][..],
        &["storage.health"][..],
        &["storage.health", "notes", "extra"][..],
        &["storage.healths"][..],
        &["storage.place"][..],
        &["storage.place", "notes", "extra"][..],
    ] {
        assert_eq!(answer(usage).rc, 1, "{usage:?}");
    }

    let fallback_cases: &[(&[&str], i32, &str)] = &[
        (
            &["store.get", "notes", "k2"],
            0,
            "store.get: notice: namespace 'notes' was read from its deprecated fallback root\n",
        ),
        (
            &["store.list", "notes"],
            0,
            "store.list: notice: namespace 'notes' was read from its deprecated fallback root\n",
        ),
        (
            &["store.scan", "notes"],
            0,
            "store.scan: notice: namespace 'notes' was read from its deprecated fallback root\n",
        ),
    ];
    for (args, rc, notice) in fallback_cases {
        let (direct, _, _) = read_pair_case(&ceiling, args, b"", true, |_| {});
        assert_eq!(direct.rc, *rc, "{args:?}");
        assert_eq!(direct.stderr.as_slice(), notice.as_bytes(), "{args:?}");
    }
}

#[test]
fn lookup_refusal_precedence_and_closed_drawer_line() {
    let err = LookupError::NoDrawer {
        cwd: b"<cwd>".to_vec(),
        ceilings: Vec::new(),
    };
    assert_eq!(
        direct(Err(err.clone()), &["store.list", "notes"], b""),
        Answer {
            rc: 1,
            stdout: Vec::new(),
            stderr: b"store.list: error: no drawer found from <cwd> to the filesystem root (CTX_CEILING_DIRECTORIES is unset); run ctx init to set up a workspace (ERR_ENTITY_NOT_FOUND)\n".to_vec(),
        }
    );
    assert_eq!(
        direct(Err(err.clone()), &["store.get", "notes"], b""),
        Answer {
            rc: 1,
            stdout: Vec::new(),
            stderr: b"store.get: error: store.get takes the namespace and the key (ERR_INVALID_ARGUMENT)\n".to_vec(),
        }
    );
    assert_eq!(
        direct(Err(err.clone()), &["store.list"], b""),
        Answer {
            rc: 1,
            stdout: Vec::new(),
            stderr: b"store.list: error: store.list takes the namespace and an optional key prefix (ERR_INVALID_ARGUMENT)\n".to_vec(),
        }
    );
    assert_eq!(
        direct(Err(err.clone()), &["store.list", "notes", "p", "extra"], b""),
        Answer {
            rc: 1,
            stdout: Vec::new(),
            stderr: b"store.list: error: store.list takes the namespace and an optional key prefix (ERR_INVALID_ARGUMENT)\n".to_vec(),
        }
    );
    assert_eq!(
        direct(Err(err.clone()), &["storage.health"], b""),
        Answer {
            rc: 1,
            stdout: Vec::new(),
            stderr: b"storage.health: error: storage.health takes the namespace (ERR_INVALID_ARGUMENT)\n".to_vec(),
        }
    );
    assert_eq!(
        direct(Err(err.clone()), &["storage.healths"], b""),
        Answer {
            rc: 1,
            stdout: Vec::new(),
            stderr: b"storage.healths: error: storage.healths takes the namespaces (ERR_INVALID_ARGUMENT)\n".to_vec(),
        }
    );
    assert_eq!(
        direct(Err(err.clone()), &["bogus"], b""),
        Answer {
            rc: 2,
            stdout: Vec::new(),
            stderr: b"bogus: error: unknown function 'bogus' (ERR_CAPABILITY_UNSUPPORTED)\n"
                .to_vec(),
        }
    );
    assert_eq!(
        direct(Err(err), &["capability"], b""),
        Answer {
            rc: 0,
            stdout: POSIX_CARD.as_bytes().to_vec(),
            stderr: Vec::new(),
        }
    );

    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = parity_root().join(format!("no-drawer-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("tmp")).expect("the no-drawer scratch");
    let ceiling = parity_root();
    let cwd_b = os_bytes(dir.as_os_str());
    let cwd = enter(&cwd_b).unwrap_or_else(|| cwd_b.clone());
    let ceil_b = os_bytes(ceiling.as_os_str());
    let ceil = enter(&ceil_b).unwrap_or_else(|| ceil_b.clone());
    let shell = shell_at(
        &dir,
        &ceiling,
        &dir.join("tmp"),
        &["store.list", "notes"],
        b"",
        None,
    );
    let direct_first = direct(
        Err(LookupError::NoDrawer {
            cwd: cwd.clone(),
            ceilings: vec![ceil.clone()],
        }),
        &["store.list", "notes"],
        b"",
    );
    assert_same(&direct_first, &shell, "closed drawer from the shell");

    let closed_cases: &[(&[&str], &str)] = &[
        (&["store.list", "notes"], ""),
        (&["store.list"], ""),
        (&["store.get", "notes", "k1"], ""),
        (&["store.get", "notes"], ""),
        (&["store.put", "notes", "k1"], "payload\n"),
        (&["store.put"], ""),
        (&["store.delete", "notes", "k1"], ""),
        (&["store.cond", "notes", "put", "k1", "absent"], "payload\n"),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\nvalue_b64=YQ==\n",
        ),
        (&["store.scan", "notes"], ""),
        (&["store.promote", "notes", "a/"], ""),
        (&["storage.health", "notes"], ""),
        (&["storage.healths", "notes"], ""),
        (&["storage.place", "notes"], ""),
        (&["storage.leftovers", "notes"], ""),
        (&["storage.sweep", "notes", "--dry-run"], ""),
        (&["bogus"], ""),
    ];
    for (args, input) in closed_cases {
        let before = tree_snapshot(&dir);
        let shell = shell_at(
            &dir,
            &ceiling,
            &dir.join("tmp"),
            args,
            input.as_bytes(),
            None,
        );
        let direct_answer = direct(
            Err(LookupError::NoDrawer {
                cwd: cwd.clone(),
                ceilings: vec![ceil.clone()],
            }),
            args,
            input.as_bytes(),
        );
        assert_same(&direct_answer, &shell, &format!("closed drawer {args:?}"));
        assert_eq!(
            tree_snapshot(&dir),
            before,
            "closed drawer leaves the tree unchanged for {args:?}"
        );
    }
}

struct FailingWriter;

impl Write for FailingWriter {
    fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::new(
            std::io::ErrorKind::BrokenPipe,
            "closed output",
        ))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn failing_sink() -> Sink {
    let writer: Box<dyn Write + Send> = Box::new(FailingWriter);
    Sink::live(Ok(writer))
}

struct ClosedRead;

impl Read for ClosedRead {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::new(
            std::io::ErrorKind::BrokenPipe,
            "closed input",
        ))
    }
}

#[test]
fn closed_streams_and_live_sinks_answer_same_refusals() {
    let root = scratch("streams");
    let ceiling = parity_root();
    let ws = workspace_value(&root);
    let live_fail = failing_sink;

    let list_direct = direct_full(
        Ok(ws.clone()),
        &["store.list", "notes"],
        &mut Cursor::new(Vec::new()),
        b"posix",
        b"",
        live_fail(),
        Sink::capture(),
    );
    assert_eq!(
        list_direct,
        Answer {
            rc: 2,
            stdout: Vec::new(),
            stderr: b"store.list: error: the answer cannot be written (ERR_STORAGE_WRITE)\n"
                .to_vec(),
        }
    );
    let get_direct = direct_full(
        Ok(ws.clone()),
        &["store.get", "notes", "k1"],
        &mut Cursor::new(Vec::new()),
        b"posix",
        b"",
        live_fail(),
        Sink::capture(),
    );
    assert_eq!(
        get_direct,
        Answer {
            rc: 2,
            stdout: Vec::new(),
            stderr:
                b"store.get: error: cannot read key 'k1' in namespace 'notes' (ERR_STORAGE_READ)\n"
                    .to_vec(),
        }
    );
    let card_direct = direct_full(
        Ok(ws.clone()),
        &["capability"],
        &mut Cursor::new(Vec::new()),
        b"posix",
        b"",
        live_fail(),
        Sink::capture(),
    );
    assert_eq!(
        card_direct,
        Answer {
            rc: 2,
            stdout: Vec::new(),
            stderr: b"capability: error: the answer cannot be written (ERR_STORAGE_WRITE)\n"
                .to_vec(),
        }
    );

    let put_direct = direct_full(
        Ok(ws.clone()),
        &["store.put", "notes", "k3"],
        &mut ClosedRead,
        b"posix",
        b"",
        Sink::capture(),
        Sink::capture(),
    );
    assert_eq!(
        put_direct,
        Answer {
            rc: 2,
            stdout: Vec::new(),
            stderr: b"store.put: error: the storage write of key 'k3' failed (ERR_STORAGE_WRITE)\n"
                .to_vec(),
        }
    );
    assert!(!root.join(".contexture/tmp/locks/store-notes.lock").exists());
    assert!(!root.join("notes/k3").exists());
    let batch_direct = direct_full(
        Ok(ws),
        &["store.batch", "notes"],
        &mut ClosedRead,
        b"posix",
        b"",
        Sink::capture(),
        Sink::capture(),
    );
    assert_eq!(
        batch_direct,
        Answer {
            rc: 1,
            stdout: Vec::new(),
            stderr: b"store.batch: error: action 1 (? '?'): the batch carries no actions (ERR_INVALID_ARGUMENT)\n".to_vec(),
        }
    );

    let put_shell =
        shell_unreadable_stdin(&root, &ceiling, &["store.put", "notes", "k4"], "bad-in-put");
    assert_eq!(
        (
            put_shell.rc,
            put_shell.stdout.as_slice(),
            put_shell.stderr.as_slice()
        ),
        (
            put_direct.rc,
            put_direct.stdout.as_slice(),
            b"store.put: error: the storage write of key 'k4' failed (ERR_STORAGE_WRITE)\n"
                .as_slice()
        ),
        "unreadable stdin put"
    );
    let batch_shell =
        shell_unreadable_stdin(&root, &ceiling, &["store.batch", "notes"], "bad-in-batch");
    assert_eq!(
        (
            batch_shell.rc,
            batch_shell.stdout.as_slice(),
            batch_shell.stderr.as_slice()
        ),
        (
            batch_direct.rc,
            batch_direct.stdout.as_slice(),
            batch_direct.stderr.as_slice()
        ),
        "unreadable stdin batch"
    );
}

#[cfg(unix)]
#[test]
fn closed_stdout_list_and_get_refusal_matches_function_and_shell() {
    let root = scratch("closed-stdout-shell");
    let ceiling = parity_root();
    let ws = workspace_value(&root);
    let before = tree_snapshot(&root);
    let cases: &[(&[&str], &str)] = &[
        (
            &["store.list", "notes"],
            "store.list: error: the answer cannot be written (ERR_STORAGE_WRITE)\n",
        ),
        (
            &["store.get", "notes", "k1"],
            "store.get: error: cannot read key 'k1' in namespace 'notes' (ERR_STORAGE_READ)\n",
        ),
        (
            &["capability"],
            "capability: error: the answer cannot be written (ERR_STORAGE_WRITE)\n",
        ),
    ];
    for (args, line) in cases {
        let direct = direct_full(
            Ok(ws.clone()),
            args,
            &mut Cursor::new(Vec::new()),
            b"posix",
            b"",
            failing_sink(),
            Sink::capture(),
        );
        assert_eq!(direct, answer_fail(2, line), "{args:?}");
        let shell = shell_closed_stdout(&root, &ceiling, args);
        assert_same(&direct, &shell, &format!("closed stdout {args:?}"));
    }
    assert_eq!(
        tree_snapshot(&root),
        before,
        "closed stdout changes no file"
    );
}

#[cfg(unix)]
extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

#[cfg(unix)]
fn block_signals_child() -> std::io::Result<()> {
    extern "C" {
        fn sigemptyset(set: *mut [u64; 16]) -> i32;
        fn sigaddset(set: *mut [u64; 16], sig: i32) -> i32;
        fn pthread_sigmask(how: i32, set: *const [u64; 16], old: *mut [u64; 16]) -> i32;
    }
    #[cfg(target_os = "linux")]
    const SIG_BLOCK: i32 = 0;
    #[cfg(not(target_os = "linux"))]
    const SIG_BLOCK: i32 = 1;
    let mut s = [0u64; 16];
    // SAFETY: s is a zeroed buffer larger than any platform's sigset_t
    unsafe { sigemptyset(&mut s) };
    for sig in [1, 2, 15] {
        // SAFETY: s was emptied just above and holds the standard signal names
        unsafe { sigaddset(&mut s, sig) };
    }
    // SAFETY: s is filled just above and the child blocks it with a null old set
    unsafe { pthread_sigmask(SIG_BLOCK, &s, std::ptr::null_mut()) };
    Ok(())
}

#[cfg(unix)]
#[test]
fn signal_guard_settle_cleans_lock_and_temp_on_a_started_shell_term() {
    use std::os::unix::process::CommandExt;
    let root = scratch("signal-term");
    let ceiling = parity_root();
    let notes = root.join(".contexture/notes");
    let before = tree_snapshot(&notes);
    let lock = root.join(".contexture/tmp/locks/store-notes.lock");
    let mut cmd = command_at(
        &root,
        &ceiling,
        &root.join(".contexture/tmp"),
        &["store.put", "notes", "held"],
        None,
    );
    // libtest runs the helper on a worker thread while its main thread stays unblocked, so the
    // shell stub blocks the standard signals before exec; the shell arm hook runs on the worker.
    // SAFETY: pre_exec runs the closure in the forked child; block_signals_child only sets the
    // child's signal mask over a set made inside the closure
    unsafe {
        cmd.pre_exec(block_signals_child);
    }
    let mut child = cmd.spawn().expect("the signal shell child");
    let stdin = child.stdin.take().expect("the held stdin");
    let mut out_pipe = child.stdout.take().expect("the child stdout");
    let mut err_pipe = child.stderr.take().expect("the child stderr");
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut ready = false;
    while Instant::now() < deadline {
        let temp = fs::read_dir(&notes)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .any(|e| e.file_name().to_string_lossy().starts_with(".held"))
            })
            .unwrap_or(false);
        if lock.is_dir() && temp {
            ready = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    if !ready {
        // SAFETY: the pid is this test's child and has not been reaped
        unsafe { kill(child.id() as i32, 9) };
        let _ = child.wait();
        panic!("the shell never held the lock and its temp");
    }
    // SAFETY: the pid is this test's child and has not been reaped
    unsafe { kill(child.id() as i32, 15) };
    let wait_deadline = Instant::now() + Duration::from_secs(5);
    let status = loop {
        match child.try_wait().expect("the child state") {
            Some(status) => break status,
            None if Instant::now() < wait_deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            None => {
                // SAFETY: the pid is this test's child, still unreaped after the bound
                unsafe { kill(child.id() as i32, 9) };
                let _ = child.wait();
                panic!("the signalled shell did not end within its bound");
            }
        }
    };
    drop(stdin);
    let mut out_bytes = Vec::new();
    let _ = out_pipe.read_to_end(&mut out_bytes);
    let mut err_bytes = Vec::new();
    let _ = err_pipe.read_to_end(&mut err_bytes);
    assert_eq!(status.code(), Some(143), "stderr: {err_bytes:?}");
    assert_eq!(err_bytes, b"", "the signal cleanup prints nothing");
    assert!(!lock.exists(), "the signal guard released the lock");
    assert!(
        !root.join(".contexture/notes/held").exists(),
        "the signalled put landed nothing"
    );
    assert_eq!(
        tree_snapshot(&notes),
        before,
        "the signal guard removed its temp and left the keys"
    );
    let stages: Vec<String> = fs::read_dir(root.join(".contexture/tmp"))
        .expect("the scratch folder")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("store-batch."))
        .collect();
    assert!(stages.is_empty(), "no stage is left: {stages:?}");
}

#[test]
fn batch_refusal_matches_function_and_shell() {
    let root = scratch("batch");
    let ceiling = parity_root();
    let ws = workspace_value(&root);
    let input = b"action=put\nkey=a\nvalue_b64=***\n";
    let (direct, shell) = parity_one(
        &root,
        &ceiling,
        Ok(ws),
        &["store.batch", "notes"],
        input,
        None,
    );
    assert_same(&direct, &shell, "batch malformed base64");
    assert_eq!(
        direct,
        Answer {
            rc: 1,
            stdout: Vec::new(),
            stderr: b"store.batch: error: action 1 (put 'a'): malformed base64 value (ERR_INVALID_ARGUMENT)\n".to_vec(),
        }
    );
}

struct EnvGuard {
    saved: Vec<(String, Option<std::ffi::OsString>)>,
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (key, value) in &self.saved {
            match value {
                Some(v) => std::env::set_var(key, v),
                None => std::env::remove_var(key),
            }
        }
    }
}

static ENV_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn poisoned_env_direct_call_reads_no_environment() {
    let _serial = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let keys = [
        "TMPDIR",
        "USER",
        "CTX_DIR",
        "CTX_ROOT",
        "CTX_HELP",
        "CTX_STORAGE_MOVE",
        "CTX_BATCH_TEST_STOP",
    ];
    let _guard = EnvGuard {
        saved: keys
            .iter()
            .map(|k| ((*k).to_string(), std::env::var_os(k)))
            .collect(),
    };
    let root = scratch("poison");
    fs::remove_dir_all(root.join(".contexture/tmp")).expect("no drawer scratch folder");
    let explicit_fallback = root.join("explicit-fallback");
    fs::create_dir_all(&explicit_fallback).expect("the explicit fallback folder");
    let poison_base = root.join("poison-env");
    let poison_fallback = poison_base.join("contexture-poisoned");
    let lock = poison_fallback.join("locks/store-notes.lock");
    fs::create_dir_all(&lock).expect("the poison lock folder");
    let own_pid = std::process::id().to_string();
    fs::write(lock.join("pid"), format!("{own_pid}\n")).expect("the poison lock pid");
    std::env::set_var("TMPDIR", &poison_base);
    std::env::set_var("USER", "poisoned");
    std::env::set_var("CTX_DIR", poison_base.join("other-drawer"));
    std::env::set_var("CTX_ROOT", poison_base.join("other-root"));
    std::env::set_var("CTX_HELP", "1");
    std::env::set_var("CTX_STORAGE_MOVE", &own_pid);
    std::env::set_var("CTX_BATCH_TEST_STOP", "action:1");
    let root_b = os_bytes(root.as_os_str());
    let ws = Workspace {
        root: root_b.clone(),
        drawer: q(&[&root_b, b"/.contexture"]),
        fallback_tmp: os_bytes(explicit_fallback.as_os_str()),
        waits: Waits::product(),
    };
    let health = direct(Ok(ws.clone()), &["storage.health", "notes"], b"");
    assert_eq!(
        health,
        Answer {
            rc: 0,
            stdout: b"{\"driver\":\"posix\",\"namespace\":\"notes\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":true,\"locked\":false}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    let get = direct(Ok(ws), &["store.get", "notes", "k1"], b"");
    assert_eq!(
        get,
        Answer {
            rc: 0,
            stdout: b"one\n".to_vec(),
            stderr: Vec::new(),
        }
    );
}

fn direct_with(
    workspace: Result<Workspace, LookupError>,
    args: &[&str],
    input: &mut dyn Read,
    pid: &[u8],
    start_token: Option<u64>,
) -> Answer {
    let args: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    call(Call {
        workspace,
        name: b"posix".to_vec(),
        place: Vec::new(),
        args: &args,
        input,
        help: false,
        move_token: Vec::new(),
        scratch_root: Vec::new(),
        stop: ctx_storage::stop::Stop::none(),
        pid: pid.to_vec(),
        start_token,
        nonce: Nonce::fixed(1),
        local_time: fixed_time,
        arm: None,
        out: Sink::capture(),
        err: Sink::capture(),
    })
}

fn direct_write(workspace: Result<Workspace, LookupError>, args: &[&str], input: &[u8]) -> Answer {
    let mut cursor = Cursor::new(input.to_vec());
    direct_with(workspace, args, &mut cursor, b"4242", None)
}

fn workspace_waits(root: &Path, waits: Waits) -> Workspace {
    let mut ws = workspace_value(root);
    ws.waits = waits;
    ws
}

fn answer_fail(rc: i32, line: &str) -> Answer {
    Answer {
        rc,
        stdout: Vec::new(),
        stderr: line.as_bytes().to_vec(),
    }
}

fn tree_snapshot(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .expect("the scratch folder")
            .map(|e| e.expect("a scratch entry"))
            .collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            let rel = p
                .strip_prefix(base)
                .expect("a path under the root")
                .to_string_lossy()
                .replace('\\', "/");
            if p.is_dir() {
                out.push((format!("{rel}/"), Vec::new()));
                walk(&p, base, out);
            } else {
                out.push((rel, fs::read(&p).expect("a tree file")));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

#[test]
fn write_argument_refusals_direct() {
    let root = scratch("write-args");
    let ws = workspace_value(&root);
    let cases: &[(&[&str], &str)] = &[
        (
            &["store.put"],
            "store.put: error: store.put takes the namespace and the key (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.put", "notes"],
            "store.put: error: store.put takes the namespace and the key (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.put", "notes", "k3", "extra"],
            "store.put: error: unknown argument 'extra' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.delete"],
            "store.delete: error: store.delete takes the namespace and the key (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.delete", "notes", "k3", "extra"],
            "store.delete: error: unknown argument 'extra' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.cond", "notes", "put", "k1"],
            "store.cond: error: store.cond takes the namespace, put or delete, the key, and the expected fingerprint (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.cond", "notes", "drop", "k1", "absent"],
            "store.cond: error: unknown condition action 'drop' (put or delete) (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.promote", "notes"],
            "store.promote: error: store.promote takes the namespace and a key prefix ending in a slash (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.promote", "notes", "a/", "extra"],
            "store.promote: error: store.promote takes the namespace and a key prefix ending in a slash (ERR_INVALID_ARGUMENT)\n",
        ),
    ];
    for (args, line) in cases {
        assert_eq!(
            direct_write(Ok(ws.clone()), args, b"v\n"),
            answer_fail(1, line),
            "{args:?}"
        );
    }
    assert!(
        !root.join(".contexture/tmp/locks").exists(),
        "argument refusals take no lock and read no data"
    );
}

#[test]
fn key_exists_not_found_and_conflict_refusals_direct() {
    let root = scratch("write-keys");
    let ws = workspace_value(&root);
    let lock = root.join(".contexture/tmp/locks/store-notes.lock");
    let sha_one = String::from_utf8(ctx_storage::sha256::hex(b"one\n")).expect("hex");
    let sha_old = String::from_utf8(ctx_storage::sha256::hex(b"old\n")).expect("hex");

    assert_eq!(
        direct_write(Ok(ws.clone()), &["store.delete", "notes", "k3"], b""),
        answer_fail(
            1,
            "store.delete: error: key 'k3' not found in namespace 'notes' (ERR_ENTITY_NOT_FOUND)\n"
        )
    );
    assert!(!lock.exists());

    assert_eq!(
        direct_write(
            Ok(ws.clone()),
            &["store.cond", "notes", "put", "k1", "absent"],
            b"new\n"
        ),
        answer_fail(
            1,
            "store.cond: error: key 'k1' already exists in namespace 'notes' (ERR_ENTITY_EXISTS)\n"
        )
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/k1")).expect("k1"),
        b"one\n"
    );
    assert!(!lock.exists());

    let conflict = answer_fail(
        1,
        "store.cond: error: key 'k1' changed since the read (ERR_CONFLICT)\n",
    );
    assert_eq!(
        direct_write(
            Ok(ws.clone()),
            &["store.cond", "notes", "put", "k1", sha_old.as_str()],
            b"new\n"
        ),
        conflict
    );
    assert_eq!(
        direct_write(
            Ok(ws.clone()),
            &["store.cond", "notes", "delete", "k1", sha_old.as_str()],
            b""
        ),
        conflict
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/k1")).expect("k1"),
        b"one\n"
    );
    assert!(!lock.exists());

    assert_eq!(
        direct_write(
            Ok(ws.clone()),
            &["store.cond", "notes", "delete", "k3", "absent"],
            b""
        ),
        answer_fail(
            1,
            "store.cond: error: key 'k3' not found in namespace 'notes' (ERR_ENTITY_NOT_FOUND)\n"
        )
    );
    assert!(!lock.exists());

    let landed = Answer {
        rc: 0,
        stdout: b"{\"namespace\":\"notes\",\"key\":\"k1\"}\n".to_vec(),
        stderr: Vec::new(),
    };
    assert_eq!(
        direct_write(
            Ok(ws.clone()),
            &["store.cond", "notes", "put", "k1", sha_one.as_str()],
            b"changed\n"
        ),
        landed
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/k1")).expect("k1"),
        b"changed\n"
    );
    assert!(!lock.exists());

    let sha_changed = String::from_utf8(ctx_storage::sha256::hex(b"changed\n")).expect("hex");
    assert_eq!(
        direct_write(
            Ok(ws.clone()),
            &["store.cond", "notes", "delete", "k1", sha_changed.as_str()],
            b""
        ),
        landed
    );
    assert!(!root.join(".contexture/notes/k1").exists());
    assert!(!lock.exists());

    assert_eq!(
        direct_write(Ok(ws), &["store.delete", "notes", "k2"], b""),
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"k2\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert!(!root.join(".contexture/notes/k2").exists());
    assert!(!lock.exists());
}

#[test]
fn lock_timeout_short_wait_answers_the_60s_line_rc2() {
    let root = scratch("write-lock-timeout");
    let lock = root.join(".contexture/tmp/locks/store-notes.lock");
    fs::create_dir_all(&lock).expect("the live holder lock");
    let holder = std::process::id().to_string();
    fs::write(lock.join("pid"), format!("{holder}\n")).expect("the holder pid");
    let mut waits = Waits::product();
    waits.lock = Duration::from_millis(150);
    waits.poll = Duration::from_millis(25);
    let ws = workspace_waits(&root, waits);
    let mut cursor = Cursor::new(b"never lands\n".to_vec());
    let t0 = Instant::now();
    let answer = direct_with(
        Ok(ws),
        &["store.put", "notes", "k9"],
        &mut cursor,
        b"4242",
        None,
    );
    let elapsed = t0.elapsed();
    assert_eq!(
        answer,
        answer_fail(
            2,
            "store.put: error: the storage layer's namespace 'notes' is locked (60 s timeout) (ERR_STORAGE_LOCKED)\n"
        )
    );
    assert!(elapsed >= Duration::from_millis(100), "{elapsed:?}");
    assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
    assert!(lock.exists(), "the live holder keeps its lock");
    assert_eq!(
        fs::read_to_string(lock.join("pid"))
            .expect("the holder pid")
            .trim(),
        holder
    );
    assert!(!root.join(".contexture/notes/k9").exists());
    let names: Vec<String> = fs::read_dir(root.join(".contexture/notes"))
        .expect("the notes root")
        .map(|e| {
            e.expect("a notes entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(names.iter().filter(|n| n.starts_with(".k9")).count(), 0);
}

struct LockPidProbe {
    pid_path: PathBuf,
    start_path: PathBuf,
    seen: Option<Vec<u8>>,
    seen_start: Option<Vec<u8>>,
    payload: Vec<u8>,
    pos: usize,
}

impl Read for LockPidProbe {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.seen.is_none() {
            let mut b = fs::read(&self.pid_path).unwrap_or_default();
            while b.last() == Some(&b'\n') {
                b.pop();
            }
            self.seen = Some(b);
            self.seen_start = fs::read(&self.start_path).ok();
        }
        let rest = &self.payload[self.pos..];
        if rest.is_empty() {
            return Ok(0);
        }
        let n = rest.len().min(buf.len());
        buf[..n].copy_from_slice(&rest[..n]);
        self.pos += n;
        Ok(n)
    }
}

#[test]
fn payload_is_read_under_the_namespace_lock_with_call_pid() {
    let root = scratch("write-lock-pid");
    let lock = root.join(".contexture/tmp/locks/store-notes.lock");
    let pid_path = lock.join("pid");
    let start_path = lock.join("start");
    let mut probe = LockPidProbe {
        pid_path,
        start_path,
        seen: None,
        seen_start: None,
        payload: b"probe value\n".to_vec(),
        pos: 0,
    };
    let ws = workspace_value(&root);
    let answer = direct_with(
        Ok(ws),
        &["store.put", "notes", "k3"],
        &mut probe,
        b"777777",
        None,
    );
    assert_eq!(
        answer,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"k3\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        probe.seen,
        Some(b"777777".to_vec()),
        "the lock pid is the call's pid bytes while the payload is read"
    );
    assert_eq!(
        probe.seen_start, None,
        "a direct call with no start token writes no start file"
    );
    assert!(!lock.exists());
    assert_eq!(
        fs::read(root.join(".contexture/notes/k3")).expect("k3"),
        b"probe value\n"
    );
}

#[test]
fn chosen_start_token_is_written_beside_the_direct_call_lock_pid() {
    let root = scratch("write-lock-start");
    let lock = root.join(".contexture/tmp/locks/store-notes.lock");
    let mut probe = LockPidProbe {
        pid_path: lock.join("pid"),
        start_path: lock.join("start"),
        seen: None,
        seen_start: None,
        payload: b"chosen token value\n".to_vec(),
        pos: 0,
    };
    let ws = workspace_value(&root);
    let answer = direct_with(
        Ok(ws),
        &["store.put", "notes", "k4"],
        &mut probe,
        b"777777",
        Some(987_654_321),
    );
    assert_eq!(
        answer,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"k4\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        probe.seen_start,
        Some(b"987654321\n".to_vec()),
        "the lock start file carries the call's chosen start token while the payload is read"
    );
    assert!(!lock.exists());
    assert_eq!(
        fs::read(root.join(".contexture/notes/k4")).expect("k4"),
        b"chosen token value\n"
    );
}

#[test]
fn twin_and_fold_refusals_direct() {
    let root = scratch("write-twin");
    let ws = workspace_value(&root);
    let alpha = root.join(".contexture/notes/Alpha");
    fs::write(&alpha, b"a\n").expect("the stored mixed case key");
    assert_eq!(
        direct_write(Ok(ws.clone()), &["store.put", "notes", "alpha"], b"b\n"),
        answer_fail(
            1,
            "store.put: error: key 'alpha' folds onto 'Alpha' under ASCII case; keys differing only by case never coexist in namespace 'notes' (ERR_ENTITY_EXISTS)\n"
        )
    );
    assert_eq!(fs::read(&alpha).expect("Alpha"), b"a\n");

    let top = root.join(".contexture/notes/top");
    fs::create_dir_all(&top).expect("the stored top folder");
    fs::write(top.join("k1"), b"v\n").expect("the stored top key");
    assert_eq!(
        direct_write(Ok(ws.clone()), &["store.put", "notes", "Top/new"], b"b\n"),
        answer_fail(
            1,
            "store.put: error: key 'Top/new' folds onto 'top' under ASCII case at its leading segments 'Top'; keys whose leading segments differ only by case never coexist in namespace 'notes' (ERR_ENTITY_EXISTS)\n"
        )
    );

    assert_eq!(
        direct_write(Ok(ws.clone()), &["store.put", "notes", "con"], b"v\n"),
        answer_fail(
            1,
            "store.put: error: key 'con' holds segment 'con', which Windows cannot store as a file name (a reserved device name or a trailing dot) (ERR_INVALID_ARGUMENT)\n"
        )
    );

    let fold_root = scratch("write-fold");
    let kelvin = "\u{212a}";
    let stored = fold_root.join(".contexture/notes").join(kelvin);
    fs::write(&stored, b"kelvin\n").expect("the stored folding key");
    if fold_root.join(".contexture/notes/k").exists() {
        let fws = workspace_value(&fold_root);
        assert_eq!(
            direct_write(Ok(fws), &["store.put", "notes", "k"], b"v\n"),
            answer_fail(
                1,
                &format!(
                    "store.put: error: key 'k' cannot be represented exactly beside '{kelvin}' under the filesystem's case folding; the two keys never coexist in namespace 'notes' (ERR_ENTITY_EXISTS)\n"
                )
            )
        );
        assert_eq!(
            fs::read(&stored).expect("the stored Kelvin key"),
            b"kelvin\n"
        );
        assert!(!fold_root
            .join(".contexture/tmp/locks/store-notes.lock")
            .exists());
    }
}

fn write_pair_case(
    ceiling: &Path,
    args: &[&str],
    input: &[u8],
    fallback: bool,
    prepare: impl Fn(&Path),
) -> (Answer, PathBuf, PathBuf) {
    let rd = if fallback {
        fallback_scratch("write-parity-d")
    } else {
        scratch("write-parity-d")
    };
    let rs = if fallback {
        fallback_scratch("write-parity-s")
    } else {
        scratch("write-parity-s")
    };
    prepare(&rd);
    prepare(&rs);
    let direct = direct_full(
        Ok(workspace_value(&rd)),
        args,
        &mut Cursor::new(input.to_vec()),
        b"posix",
        b"",
        Sink::capture(),
        Sink::capture(),
    );
    let shell = shell_normal(&rs, ceiling, args, input, None);
    assert_same(&direct, &shell, &format!("write {args:?}"));
    assert_eq!(tree_snapshot(&rd), tree_snapshot(&rs), "tree {args:?}");
    (direct, rd, rs)
}

#[test]
fn write_operations_answer_same_bytes_through_function_and_shell() {
    let ceiling = parity_root();
    let sha_one = String::from_utf8(ctx_storage::sha256::hex(b"one\n")).expect("hex");
    let sha_old = String::from_utf8(ctx_storage::sha256::hex(b"old\n")).expect("hex");

    let (put_new, rd, _) = write_pair_case(
        &ceiling,
        &["store.put", "notes", "k3"],
        b"three\n",
        false,
        |_| {},
    );
    assert_eq!(
        put_new,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"k3\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        fs::read(rd.join(".contexture/notes/k3")).expect("k3"),
        b"three\n"
    );

    let (put_over, rd, _) = write_pair_case(
        &ceiling,
        &["store.put", "notes", "k1"],
        b"updated\n",
        false,
        |_| {},
    );
    assert_eq!(put_over.rc, 0);
    assert_eq!(
        fs::read(rd.join(".contexture/notes/k1")).expect("k1"),
        b"updated\n"
    );

    let (put_lift, rd, _) = write_pair_case(
        &ceiling,
        &["store.put", "notes", "top/b"],
        b"new\n",
        true,
        |r: &Path| {
            let top = r.join(".contexture/legacy/top");
            fs::create_dir_all(&top).expect("the fallback top folder");
            fs::write(top.join("a"), b"old\n").expect("the fallback top key");
        },
    );
    assert_eq!(
        put_lift,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"top/b\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        fs::read(rd.join(".contexture/notes/top/b")).expect("the lifted put"),
        b"new\n"
    );
    assert_eq!(
        fs::read(rd.join(".contexture/notes/top/a")).expect("the lifted key"),
        b"old\n"
    );

    let (put_args, _, _) = write_pair_case(&ceiling, &["store.put"], b"", false, |_| {});
    assert_eq!(
        put_args,
        answer_fail(
            1,
            "store.put: error: store.put takes the namespace and the key (ERR_INVALID_ARGUMENT)\n"
        )
    );
    let (put_extra, _, _) = write_pair_case(
        &ceiling,
        &["store.put", "notes", "k3", "extra"],
        b"",
        false,
        |_| {},
    );
    assert_eq!(
        put_extra,
        answer_fail(
            1,
            "store.put: error: unknown argument 'extra' (ERR_INVALID_ARGUMENT)\n"
        )
    );

    let (delete_ok, rd, _) = write_pair_case(
        &ceiling,
        &["store.delete", "notes", "k1"],
        b"",
        false,
        |_| {},
    );
    assert_eq!(
        delete_ok,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"k1\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert!(!rd.join(".contexture/notes/k1").exists());

    let (delete_missing, _, _) = write_pair_case(
        &ceiling,
        &["store.delete", "notes", "k3"],
        b"",
        false,
        |_| {},
    );
    assert_eq!(
        delete_missing,
        answer_fail(
            1,
            "store.delete: error: key 'k3' not found in namespace 'notes' (ERR_ENTITY_NOT_FOUND)\n"
        )
    );

    let (delete_fallback, rd, _) = write_pair_case(
        &ceiling,
        &["store.delete", "notes", "k2"],
        b"",
        true,
        |_| {},
    );
    assert_eq!(delete_fallback.rc, 0);
    assert!(!rd.join(".contexture/legacy/k2").exists());

    let (cond_absent, rd, _) = write_pair_case(
        &ceiling,
        &["store.cond", "notes", "put", "k3", "absent"],
        b"cond\n",
        false,
        |_| {},
    );
    assert_eq!(
        cond_absent,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"k3\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        fs::read(rd.join(".contexture/notes/k3")).expect("k3"),
        b"cond\n"
    );

    let (cond_exists, _, _) = write_pair_case(
        &ceiling,
        &["store.cond", "notes", "put", "k1", "absent"],
        b"no\n",
        false,
        |_| {},
    );
    assert_eq!(
        cond_exists,
        answer_fail(
            1,
            "store.cond: error: key 'k1' already exists in namespace 'notes' (ERR_ENTITY_EXISTS)\n"
        )
    );

    let (cond_put, rd, _) = write_pair_case(
        &ceiling,
        &["store.cond", "notes", "put", "k1", sha_one.as_str()],
        b"two-new\n",
        false,
        |_| {},
    );
    assert_eq!(cond_put.rc, 0);
    assert_eq!(
        fs::read(rd.join(".contexture/notes/k1")).expect("k1"),
        b"two-new\n"
    );

    let (cond_conflict, _, _) = write_pair_case(
        &ceiling,
        &["store.cond", "notes", "put", "k1", sha_old.as_str()],
        b"two\n",
        false,
        |_| {},
    );
    assert_eq!(
        cond_conflict,
        answer_fail(
            1,
            "store.cond: error: key 'k1' changed since the read (ERR_CONFLICT)\n"
        )
    );

    let (cond_delete_conflict, _, _) = write_pair_case(
        &ceiling,
        &["store.cond", "notes", "delete", "k1", sha_old.as_str()],
        b"",
        false,
        |_| {},
    );
    assert_eq!(cond_delete_conflict, cond_conflict);

    let (cond_delete, rd, _) = write_pair_case(
        &ceiling,
        &["store.cond", "notes", "delete", "k1", sha_one.as_str()],
        b"",
        false,
        |_| {},
    );
    assert_eq!(
        cond_delete,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"k1\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert!(!rd.join(".contexture/notes/k1").exists());

    let (cond_missing, _, _) = write_pair_case(
        &ceiling,
        &["store.cond", "notes", "delete", "k3", "absent"],
        b"",
        false,
        |_| {},
    );
    assert_eq!(
        cond_missing,
        answer_fail(
            1,
            "store.cond: error: key 'k3' not found in namespace 'notes' (ERR_ENTITY_NOT_FOUND)\n"
        )
    );

    let (cond_op, _, _) = write_pair_case(
        &ceiling,
        &["store.cond", "notes", "drop", "k1", "absent"],
        b"",
        false,
        |_| {},
    );
    assert_eq!(
        cond_op,
        answer_fail(
            1,
            "store.cond: error: unknown condition action 'drop' (put or delete) (ERR_INVALID_ARGUMENT)\n"
        )
    );

    let (cond_args, _, _) = write_pair_case(
        &ceiling,
        &["store.cond", "notes", "put", "k1"],
        b"",
        false,
        |_| {},
    );
    assert_eq!(
        cond_args,
        answer_fail(
            1,
            "store.cond: error: store.cond takes the namespace, put or delete, the key, and the expected fingerprint (ERR_INVALID_ARGUMENT)\n"
        )
    );

    let (promote_none, _, _) = write_pair_case(
        &ceiling,
        &["store.promote", "notes", "foo/"],
        b"",
        false,
        |_| {},
    );
    assert_eq!(
        promote_none,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"prefix\":\"foo/\",\"state\":\"none\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );

    let (promote_moved, rd, _) = write_pair_case(
        &ceiling,
        &["store.promote", "notes", "prefix/"],
        b"",
        true,
        |r: &Path| {
            let top = r.join(".contexture/legacy/prefix");
            fs::create_dir_all(&top).expect("the fallback prefix folder");
            fs::write(top.join("a"), b"moved\n").expect("the fallback prefix key");
        },
    );
    assert_eq!(
        promote_moved,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"prefix\":\"prefix/\",\"state\":\"moved\"}\n"
                .to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        fs::read(rd.join(".contexture/notes/prefix/a")).expect("the moved key"),
        b"moved\n"
    );

    let (promote_args, _, _) =
        write_pair_case(&ceiling, &["store.promote", "notes"], b"", false, |_| {});
    assert_eq!(
        promote_args,
        answer_fail(
            1,
            "store.promote: error: store.promote takes the namespace and a key prefix ending in a slash (ERR_INVALID_ARGUMENT)\n"
        )
    );

    let (twin_whole, rd, _) = write_pair_case(
        &ceiling,
        &["store.put", "notes", "alpha"],
        b"b\n",
        false,
        |r: &Path| {
            fs::write(r.join(".contexture/notes/Alpha"), b"a\n").expect("the mixed case key");
        },
    );
    assert_eq!(
        twin_whole,
        answer_fail(
            1,
            "store.put: error: key 'alpha' folds onto 'Alpha' under ASCII case; keys differing only by case never coexist in namespace 'notes' (ERR_ENTITY_EXISTS)\n"
        )
    );
    assert_eq!(
        fs::read(rd.join(".contexture/notes/Alpha")).expect("Alpha"),
        b"a\n"
    );

    let (twin_partial, _, _) = write_pair_case(
        &ceiling,
        &["store.put", "notes", "Top/new"],
        b"b\n",
        false,
        |r: &Path| {
            let top = r.join(".contexture/notes/top");
            fs::create_dir_all(&top).expect("the stored top folder");
            fs::write(top.join("k1"), b"v\n").expect("the stored top key");
        },
    );
    assert_eq!(
        twin_partial,
        answer_fail(
            1,
            "store.put: error: key 'Top/new' folds onto 'top' under ASCII case at its leading segments 'Top'; keys whose leading segments differ only by case never coexist in namespace 'notes' (ERR_ENTITY_EXISTS)\n"
        )
    );

    let (reserved, _, _) = write_pair_case(
        &ceiling,
        &["store.put", "notes", "con"],
        b"v\n",
        false,
        |_| {},
    );
    assert_eq!(
        reserved,
        answer_fail(
            1,
            "store.put: error: key 'con' holds segment 'con', which Windows cannot store as a file name (a reserved device name or a trailing dot) (ERR_INVALID_ARGUMENT)\n"
        )
    );

    let fold_d = scratch("write-fold-parity-d");
    let fold_s = scratch("write-fold-parity-s");
    let kelvin = "\u{212a}";
    for r in [&fold_d, &fold_s] {
        fs::write(r.join(".contexture/notes").join(kelvin), b"kelvin\n").expect("the folding key");
    }
    if fold_d.join(".contexture/notes/k").exists() {
        let direct = direct_full(
            Ok(workspace_value(&fold_d)),
            &["store.put", "notes", "k"],
            &mut Cursor::new(b"v\n".to_vec()),
            b"posix",
            b"",
            Sink::capture(),
            Sink::capture(),
        );
        let shell = shell_normal(
            &fold_s,
            &ceiling,
            &["store.put", "notes", "k"],
            b"v\n",
            None,
        );
        assert_same(&direct, &shell, "write fold refusal");
        assert_eq!(
            direct,
            answer_fail(
                1,
                &format!(
                    "store.put: error: key 'k' cannot be represented exactly beside '{kelvin}' under the filesystem's case folding; the two keys never coexist in namespace 'notes' (ERR_ENTITY_EXISTS)\n"
                )
            )
        );
        assert_eq!(tree_snapshot(&fold_d), tree_snapshot(&fold_s));
    }
}

#[test]
fn batch_success_and_refusal_family_answer_same_bytes_and_tree_through_function_and_shell() {
    let ceiling = parity_root();
    let (ok, rd, _) = write_pair_case(
        &ceiling,
        &["store.batch", "notes"],
        b"action=put\nkey=k3\nif-match=absent\nvalue_b64=dGhyZWUK\naction=delete\nkey=k2\n",
        false,
        |_| {},
    );
    assert_eq!(
        ok,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"actions\":2}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        fs::read(rd.join(".contexture/notes/k3")).expect("k3"),
        b"three\n"
    );
    assert!(!rd.join(".contexture/notes/k2").exists());
    assert_eq!(
        fs::read(rd.join(".contexture/notes/k1")).expect("k1"),
        b"one\n"
    );
    assert!(!rd.join(".contexture/tmp/locks/store-notes.lock").exists());

    let refusals: &[(&[&str], &str, &str)] = &[
        (
            &["store.batch"],
            "",
            "store.batch: error: store.batch takes one argument, the namespace (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes", "extra"],
            "",
            "store.batch: error: store.batch takes one argument, the namespace (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "",
            "store.batch: error: action 1 (? '?'): the batch carries no actions (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "\n\n",
            "store.batch: error: action 1 (? '?'): the batch carries no actions (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=drop\nkey=a\n",
            "store.batch: error: action 1 (drop '?'): unknown action 'drop' (put or delete) (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "key=a\n",
            "store.batch: error: action 1 (? '?'): a payload line outside an action (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\n",
            "store.batch: error: action 1 (put '?'): the action carries no key (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=delete\n",
            "store.batch: error: action 1 (delete '?'): the action carries no key (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\n",
            "store.batch: error: action 1 (put 'a'): a put carries no value (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\nvalue_b64=***\n",
            "store.batch: error: action 1 (put 'a'): malformed base64 value (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\nvalue_b64=YQ\n",
            "store.batch: error: action 1 (put 'a'): malformed base64 value (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=delete\nkey=a\nvalue_b64=YQ==\n",
            "store.batch: error: action 1 (delete 'a'): a delete carries no value (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\nkey=b\nvalue_b64=YQ==\n",
            "store.batch: error: action 1 (put 'a'): duplicate payload line 'key=' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\nif-match=\nvalue_b64=YQ==\n",
            "store.batch: error: action 1 (put 'a'): an empty if-match (name a fingerprint or absent) (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\nif-match=absent\nif-match=absent\nvalue_b64=YQ==\n",
            "store.batch: error: action 1 (put 'a'): duplicate payload line 'if-match=' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\nvalue_b64=YQ==\nvalue_b64=YQ==\n",
            "store.batch: error: action 1 (put 'a'): duplicate payload line 'value_b64=' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\nbogus=1\n",
            "store.batch: error: action 1 (put 'a'): unknown payload line 'bogus=1' (ERR_INVALID_ARGUMENT)\n",
        ),
    ];
    for (args, input, line) in refusals {
        let (ans, _, _) = write_pair_case(&ceiling, args, input.as_bytes(), false, |_| {});
        assert_eq!(ans, answer_fail(1, line), "{args:?} {input:?}");
    }
}

#[cfg(unix)]
#[test]
fn batch_rollback_and_failed_rollback_match_function_and_shell() {
    use std::os::unix::fs::PermissionsExt;
    let ceiling = parity_root();
    let probe = scratch("rollback-probe");
    let probe_dir = probe.join(".contexture/notes/d");
    fs::create_dir_all(&probe_dir).expect("the probe folder");
    fs::set_permissions(&probe_dir, fs::Permissions::from_mode(0o555)).expect("read-only probe");
    let denies = fs::write(probe_dir.join(".probe"), b"x").is_err();
    fs::set_permissions(&probe_dir, fs::Permissions::from_mode(0o755)).expect("restore probe");
    if !denies {
        return;
    }

    let prepare = |r: &Path| {
        plant(r, ".contexture/notes/c/a", b"c/a\n");
        plant(r, ".contexture/notes/d/x", b"x\n");
        let d = r.join(".contexture/notes/d");
        fs::set_permissions(&d, fs::Permissions::from_mode(0o555)).expect("read-only d");
    };
    let input = b"action=delete\nkey=c/a\naction=put\nkey=d/y\nvalue_b64=cmVmdXNlZAo=\n";
    let (direct, rd, rs) =
        write_pair_case(&ceiling, &["store.batch", "notes"], input, false, prepare);
    for r in [&rd, &rs] {
        fs::set_permissions(
            r.join(".contexture/notes/d"),
            fs::Permissions::from_mode(0o755),
        )
        .expect("restore d");
    }
    assert_eq!(
        direct,
        answer_fail(
            2,
            "store.batch: error: action 2 (put 'd/y'): the storage write of key 'd/y' failed (ERR_STORAGE_WRITE)\n"
        )
    );
    for r in &[&rd, &rs] {
        assert_eq!(
            fs::read(r.join(".contexture/notes/c/a")).expect("c/a"),
            b"c/a\n"
        );
        assert!(!r.join(".contexture/notes/d/y").exists());
        assert_eq!(
            fs::read(r.join(".contexture/notes/d/x")).expect("d/x"),
            b"x\n"
        );
        assert!(!r.join(".contexture/tmp/locks/store-notes.lock").exists());
        let stages: Vec<String> = fs::read_dir(r.join(".contexture/tmp"))
            .expect("the scratch folder")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("store-batch."))
            .collect();
        assert!(stages.is_empty(), "the stage is removed: {stages:?}");
    }

    let prepare_fail = |r: &Path| {
        plant(r, ".contexture/notes/c/a", b"c/a\n");
        plant(r, ".contexture/notes/d/x", b"x\n");
        let d = r.join(".contexture/notes/d");
        fs::set_permissions(&d, fs::Permissions::from_mode(0o555)).expect("read-only d");
    };
    let fd = scratch("rollback-fail-d");
    let fsh = scratch("rollback-fail-s");
    prepare_fail(&fd);
    prepare_fail(&fsh);
    let fail_input =
        b"action=delete\nkey=c/a\naction=put\nkey=c/a/b\nvalue_b64=YQ==\naction=delete\nkey=d/x\n";
    let direct_fail = direct_full(
        Ok(workspace_value(&fd)),
        &["store.batch", "notes"],
        &mut Cursor::new(fail_input.to_vec()),
        b"posix",
        b"",
        Sink::capture(),
        Sink::capture(),
    );
    let shell_fail = shell_normal(&fsh, &ceiling, &["store.batch", "notes"], fail_input, None);
    assert_same(&direct_fail, &shell_fail, "failed rollback");
    assert_eq!(
        direct_fail,
        answer_fail(
            2,
            "store.batch: error: action 3 (delete 'd/x'): the storage remove of key 'd/x' failed (ERR_STORAGE_WRITE)\nstore.batch: error: the batch in namespace 'notes' could not be rolled back; its lock and stage stay held and the next change there tries again (ERR_STORAGE_WRITE)\n"
        )
    );
    let stage_of = |r: &Path| -> String {
        let mut names: Vec<String> = fs::read_dir(r.join(".contexture/tmp"))
            .expect("the scratch folder")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("store-batch."))
            .collect();
        names.sort();
        assert_eq!(names.len(), 1, "one retained stage: {names:?}");
        names.remove(0)
    };
    let stage_d = stage_of(&fd);
    let stage_s = stage_of(&fsh);
    let root_d = String::from_utf8(os_bytes(fd.as_os_str())).expect("fd text");
    let root_s = String::from_utf8(os_bytes(fsh.as_os_str())).expect("fsh text");
    let pid_d = "4242".to_string();
    let pid_s = fs::read_to_string(fsh.join(".contexture/tmp/locks/store-notes.lock/pid"))
        .expect("the shell lock pid")
        .trim()
        .to_string();
    assert!(
        !pid_s.is_empty() && pid_s.bytes().all(|b| b.is_ascii_digit()),
        "the shell lock pid: {pid_s}"
    );
    assert_eq!(
        fs::read_to_string(fd.join(".contexture/tmp/locks/store-notes.lock/pid"))
            .expect("the direct lock pid"),
        "4242\n"
    );
    assert_eq!(
        fs::read_to_string(fd.join(".contexture/tmp").join(&stage_d).join("log"))
            .expect("the direct log"),
        format!(
            "posix-batch 1 4242 notes {root_d}\nx bak.1 .contexture/notes/c/a\nd - .contexture/notes/c/a\np - .contexture/notes/c/a/b\nx bak.2 .contexture/notes/d/x\n"
        )
    );
    assert_eq!(
        fs::read_to_string(fsh.join(".contexture/tmp").join(&stage_s).join("log"))
            .expect("the shell log"),
        format!(
            "posix-batch 1 {pid_s} notes {root_s}\nx bak.1 .contexture/notes/c/a\nd - .contexture/notes/c/a\np - .contexture/notes/c/a/b\nx bak.2 .contexture/notes/d/x\n"
        )
    );
    for (r, stage) in [(&fd, &stage_d), (&fsh, &stage_s)] {
        assert_eq!(
            fs::read(r.join(".contexture/tmp").join(stage).join("bak.1"))
                .expect("the first retained backup"),
            b"c/a\n"
        );
        assert_eq!(
            fs::read(r.join(".contexture/tmp").join(stage).join("bak.2"))
                .expect("the second retained backup"),
            b"x\n"
        );
        assert!(
            !r.join(".contexture/notes/c/a").exists(),
            "the failed restore leaves c/a uncreated"
        );
        assert_eq!(
            fs::read(r.join(".contexture/notes/d/x")).expect("d/x stays"),
            b"x\n"
        );
    }
    let normalize = |r: &Path, root: &str, pid: &str| -> Vec<(String, Vec<u8>)> {
        tree_snapshot(r)
            .into_iter()
            .map(|(mut path, bytes)| {
                if let Some(i) = path.find("store-batch.") {
                    let start = i + "store-batch.".len();
                    let end = (start + 6).min(path.len());
                    if end - start == 6 {
                        path.replace_range(start..end, "<tail>");
                    }
                }
                let text = String::from_utf8_lossy(&bytes)
                    .replace(root, "<ws>")
                    .replace(pid, "<pid>");
                (path, text.into_bytes())
            })
            .collect()
    };
    assert_eq!(
        normalize(&fd, &root_d, &pid_d),
        normalize(&fsh, &root_s, &pid_s),
        "the retained stages and locks match after pid, path, and tail normalization"
    );
    for r in [&fd, &fsh] {
        fs::set_permissions(
            r.join(".contexture/notes/c"),
            fs::Permissions::from_mode(0o755),
        )
        .expect("restore c");
        fs::set_permissions(
            r.join(".contexture/notes/d"),
            fs::Permissions::from_mode(0o755),
        )
        .expect("restore d");
    }
}

#[test]
fn named_alt_name_and_place_operation_matrix_answers_same_bytes_and_tree() {
    let ceiling = parity_root();
    let prepare = |r: &Path| {
        fs::write(
            r.join(".contexture/modules/notes/data"),
            "root: .contexture/notes\nfallback_root: .contexture/legacy\nkey: <id>\n",
        )
        .expect("the placed notes data");
        plant(r, "custom/alt/.contexture/notes/k1", b"one\n");
        plant(r, "custom/alt/.contexture/legacy/k2", b"old\n");
    };
    let cases: &[(&[&str], &str)] = &[
        (&["capability"], ""),
        (&["storage.place", "notes"], ""),
        (&["store.get", "notes", "k1"], ""),
        (&["store.get", "notes", "k2"], ""),
        (&["store.get", "notes", "k9"], ""),
        (&["store.list", "notes"], ""),
        (&["store.put", "notes", "k3"], "three\n"),
        (&["store.delete", "notes", "k1"], ""),
        (&["store.scan", "notes"], ""),
        (&["store.promote", "notes", "foo/"], ""),
        (&["storage.health", "notes"], ""),
        (&["storage.leftovers", "notes"], ""),
        (&["storage.sweep", "notes", "--dry-run"], ""),
    ];
    for (args, input) in cases {
        let rd = scratch("named-matrix-d");
        let rs = scratch("named-matrix-s");
        prepare(&rd);
        prepare(&rs);
        let direct = direct_full(
            Ok(workspace_value(&rd)),
            args,
            &mut Cursor::new(input.as_bytes().to_vec()),
            b"alt",
            b"custom/alt",
            Sink::capture(),
            Sink::capture(),
        );
        let shell = shell_normal(
            &rs,
            &ceiling,
            args,
            input.as_bytes(),
            Some(("alt", "custom/alt")),
        );
        assert_same(&direct, &shell, &format!("named {args:?}"));
        assert_eq!(
            tree_snapshot(&rd),
            tree_snapshot(&rs),
            "named tree {args:?}"
        );
        if *args == ["capability"] {
            let card = POSIX_CARD.replace("\"driver\":\"posix\"", "\"driver\":\"alt\"");
            assert_eq!(direct.stdout, card.as_bytes());
        }
        if *args == ["storage.place", "notes"] {
            assert_eq!(
                direct.stdout,
                b"{\"namespace\":\"notes\",\"root\":\"custom/alt/.contexture/notes\"}\n"
            );
        }
        if *args == ["store.get", "notes", "k2"] {
            assert_eq!(
                direct.stderr,
                b"store.get: notice: namespace 'notes' was read from its deprecated fallback root\n"
            );
        }
    }
}
