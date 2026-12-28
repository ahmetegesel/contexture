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
        test_stop: None,
        pid: b"4242".to_vec(),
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
    let direct = direct(
        Err(LookupError::NoDrawer {
            cwd,
            ceilings: vec![ceil],
        }),
        &["store.list", "notes"],
        b"",
    );
    assert_same(&direct, &shell, "closed drawer from the shell");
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
