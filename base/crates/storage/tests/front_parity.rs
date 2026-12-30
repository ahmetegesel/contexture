//! The front door function against the started resolver shell: every operation, admission, gate
//! refusal, stream edge, format and driver re-read, freeze form, extension child, and data reader
//! answers the same bytes, exit code, and tree through both.

#![cfg(test)]

use std::ffi::OsString;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

use ctx_storage::drawer::LookupError;
use ctx_storage::front::{call as front_call, Admission, EnvPaths, FrontCall, FrontWorkspace};
use ctx_storage::posix::{Answer, Nonce, Sink, Waits};
use ctx_storage::sys::os_bytes;

static NEXT: AtomicUsize = AtomicUsize::new(0);

const START: &[u8] = b"\x1eFRONT_PARITY_START\x1e\n";
const END: &[u8] = b"\x1eFRONT_PARITY_END\x1e\n";
const POSIX_CARD: &str = "{\"driver\":\"posix\",\"version\":\"6.0.0\",\"contract\":\"6\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{\"name\":\"exact\",\"description\":\"a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\"}],\"optional\":[\"store\",\"store.promote\",\"store.cond\"]}\n";
const EXACT_MODES: &str = "exact\ta case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\n";
const PAST_SECS: u64 = 1_600_000_000;

fn parity_root() -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("front-parity")
}

fn bytes(p: &Path) -> Vec<u8> {
    os_bytes(p.as_os_str())
}

fn append(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut v = a.to_vec();
    v.extend_from_slice(b);
    v
}

fn s(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn past() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(PAST_SECS)
}

#[cfg(unix)]
fn future() -> SystemTime {
    SystemTime::now() + Duration::from_secs(86_400 * 365)
}

fn set_mtime(path: &Path, t: SystemTime) {
    let f = fs::OpenOptions::new()
        .write(true)
        .open(path)
        .expect("open for mtime");
    f.set_modified(t).expect("set mtime");
}

fn plant(root: &Path, rel: &str, content: &[u8]) {
    let at = root.join(rel);
    if let Some(parent) = at.parent() {
        fs::create_dir_all(parent).expect("the plant parent");
    }
    fs::write(at, content).expect("the plant");
}

fn module(root: &Path, ns: &str, data: &str) {
    let dir = root.join(".contexture/modules").join(ns);
    fs::create_dir_all(&dir).expect("the module folder");
    fs::write(
        dir.join("module"),
        format!("# summary: {ns}\n# data-format: 1\n"),
    )
    .expect("the module manifest");
    fs::write(dir.join("data"), data).expect("the data file");
}

fn prepare_base(root: &Path) {
    for dir in [
        ".contexture/tmp",
        ".contexture/storage/drivers/posix",
        ".contexture/notes",
        ".contexture/extra",
        ".contexture/docs/u1",
        ".contexture/probe",
        ".contexture/new-root/a",
        ".contexture/old-root/a",
        ".contexture/old-root/b",
        ".contexture/searchdoc/u1",
        ".contexture/pair",
        ".contexture/pair_old",
    ] {
        fs::create_dir_all(root.join(dir)).expect("test setup");
    }
    fs::write(root.join(".contexture/config"), "record.format: 2\n").expect("test setup");
    module(root, "notes", "root: .contexture/notes\nkey: <id>\n");
    module(root, "extra", "root: .contexture/extra\nkey: <id>\n");
    module(
        root,
        "docs",
        "root: .contexture/docs\nsuffix: .md\nkey: <u>/<path...>\nsearch: documents\ndocument: <u>/state state session -\n",
    );
    module(root, "probe", "root: .contexture/probe\nkey: <a>/<b>\n");
    module(
        root,
        "legacy",
        "root: .contexture/new-root\nfallback_root: .contexture/old-root\nsuffix: .md\nkey: <u>/<path...>\n",
    );
    module(
        root,
        "searchdoc",
        "root: .contexture/searchdoc\nsuffix: .txt\nkey: <unit>/<path...>\nsearch: documents\ndocument: <unit>/state state session -\ndocument: <unit>/backlog backlog task @task\ndocument: <unit>/journal journal entry @entry\ndocument: <unit>/journal journal session @anchor\n",
    );
    module(
        root,
        "pair",
        "root: .contexture/pair\nfallback_root: .contexture/pair_old\nkey: <a>/<b>\n",
    );
    fs::write(root.join(".contexture/notes/k1"), "one\n").expect("test setup");
    fs::write(root.join(".contexture/notes/k2"), "two\n").expect("test setup");
    fs::write(
        root.join(".contexture/docs/u1/state.md"),
        "needle in state\n",
    )
    .expect("test setup");
    fs::write(root.join(".contexture/new-root/a/state.md"), "new a\n").expect("test setup");
    fs::write(root.join(".contexture/old-root/a/state.md"), "old a\n").expect("test setup");
    fs::write(root.join(".contexture/old-root/b/state.md"), "old b\n").expect("test setup");
    fs::write(
        root.join(".contexture/searchdoc/u1/state.txt"),
        "status: ACTIVE\n\nneedle in state\n",
    )
    .expect("test setup");
    fs::write(
        root.join(".contexture/searchdoc/u1/backlog.txt"),
        "# period note\n\n@task alpha\n  STATUS: TODO\n  OBJECTIVE: \"First thing\"\n\n@task beta\n  STATUS: TODO\n  OBJECTIVE: \"Second needle\"\n",
    )
    .expect("test setup");
    fs::write(
        root.join(".contexture/searchdoc/u1/journal.txt"),
        "@anchor A1 2026-11-02\n\n@entry 2026-11-02-event-1\n  ANCHOR: A1\n  WHAT: \"needle in the journal\"\n  THREAD: none\n",
    )
    .expect("test setup");
    let driver = root
        .join(".contexture/storage/drivers/posix")
        .join(format!("driver{}", std::env::consts::EXE_SUFFIX));
    fs::write(&driver, b"").expect("test setup");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&driver, fs::Permissions::from_mode(0o755)).expect("test setup");
    }
    fs::write(root.join("me"), b"").expect("test setup");
    set_mtime(&root.join("me"), past());
}

fn make_root(label: &str, prepare: &dyn Fn(&Path)) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = parity_root().join(format!("{label}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("test scratch root");
    prepare_base(&root);
    prepare(&root);
    root
}

#[derive(Clone, Default)]
struct Opts {
    env_driver: Vec<u8>,
    move_token: Vec<u8>,
    help: bool,
    admission: Admission,
}

fn workspace(root: &Path) -> FrontWorkspace {
    let r = bytes(root);
    FrontWorkspace {
        drawer: append(&r, b"/.contexture"),
        root: r,
        fallback_tmp: append(&bytes(root), b"/.contexture/tmp/contexture-parity"),
        waits: Waits::product(),
        place: Vec::new(),
    }
}

fn me_bytes(root: &Path) -> Vec<u8> {
    #[cfg(unix)]
    {
        bytes(&root.join("me"))
    }
    #[cfg(not(unix))]
    {
        let _ = root;
        std::env::current_exe()
            .map(|p| os_bytes(p.as_os_str()))
            .unwrap_or_default()
    }
}

fn env_paths() -> EnvPaths {
    let opt = |name: &str| std::env::var_os(name).map(|v| os_bytes(&v));
    EnvPaths {
        path: opt("PATH"),
        pathext: opt("PATHEXT"),
        system_root: opt("SystemRoot"),
    }
}

fn direct_reader(
    workspace: Result<FrontWorkspace, LookupError>,
    root: &Path,
    pwd: &[u8],
    args: &[&str],
    input: &mut dyn Read,
    opts: &Opts,
) -> Answer {
    let a: Vec<Vec<u8>> = args.iter().map(|x| x.as_bytes().to_vec()).collect();
    let fc = FrontCall {
        workspace,
        pwd: pwd.to_vec(),
        me: me_bytes(root),
        admission: opts.admission,
        args: &a,
        input,
        help: opts.help,
        move_token: opts.move_token.clone(),
        env_driver: opts.env_driver.clone(),
        scratch_root: append(&bytes(root), b"/.contexture/tmp"),
        stop: ctx_storage::stop::Stop::none(),
        pid: b"4242".to_vec(),
        start_token: None,
        nonce: Nonce::fixed(1),
        local_time: fixed_time,
        env_paths: env_paths(),
        arm: None,
        driver: None,
        out: Sink::capture(),
        err: Sink::capture(),
    };
    front_call(fc)
}

fn direct(root: &Path, args: &[&str], input: &[u8], opts: &Opts) -> Answer {
    let pwd = bytes(root);
    let mut cursor = Cursor::new(input.to_vec());
    direct_reader(Ok(workspace(root)), root, &pwd, args, &mut cursor, opts)
}

struct ShellResult {
    rc: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn between(out: &[u8]) -> Vec<u8> {
    let Some(at) = out.windows(START.len()).position(|w| w == START) else {
        return out.to_vec();
    };
    let rest = &out[at + START.len()..];
    if let Some(e) = rest.windows(END.len()).position(|w| w == END) {
        rest[..e].to_vec()
    } else {
        rest.to_vec()
    }
}

fn resolver_command(root: &Path, args: &[&str], opts: &Opts) -> Command {
    let exe = std::env::current_exe().expect("test executable");
    let mut cmd = Command::new(exe);
    cmd.args(["--exact", "front_parity_child", "--quiet", "--nocapture"])
        .current_dir(root)
        .env("CTX_FRONT_PARITY_TOOL", "resolver")
        .env("CTX_FRONT_PARITY_ARGS", args.join("\n"))
        .env("CTX_FRONT_PARITY_ARGV0", root.join("me"))
        .env("PWD", root)
        .env("TMPDIR", root.join(".contexture/tmp"))
        .env("USER", "parity")
        .env("CTX_CEILING_DIRECTORIES", parity_root())
        .env("CTX_SCRATCH_ROOT", root.join(".contexture/tmp"))
        .env_remove("CTX_DIR")
        .env_remove("CTX_ROOT")
        .env_remove("CTX_STORE_WORKSPACE")
        .env_remove("CTX_STORAGE_DRIVER")
        .env_remove("CTX_HELP")
        .env_remove("CTX_STORAGE_MOVE")
        .env_remove("CTX_BATCH_TEST_STOP")
        .env_remove("CTX_FRONT_PARITY_CLOSED_STDOUT")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if !opts.env_driver.is_empty() {
        cmd.env(
            "CTX_STORAGE_DRIVER",
            std::str::from_utf8(&opts.env_driver).expect("utf8 env"),
        );
    }
    if !opts.move_token.is_empty() {
        cmd.env(
            "CTX_STORAGE_MOVE",
            std::str::from_utf8(&opts.move_token).expect("utf8 env"),
        );
    }
    if opts.help {
        cmd.env("CTX_HELP", "1");
    }
    cmd
}

fn shell(root: &Path, args: &[&str], input: &[u8], opts: &Opts) -> ShellResult {
    let mut cmd = resolver_command(root, args, opts);
    let mut child = cmd.spawn().expect("the front parity child");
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

fn shell_answer(sh: ShellResult) -> Answer {
    Answer {
        rc: sh.rc,
        stdout: sh.stdout,
        stderr: sh.stderr,
    }
}

fn replace_bytes(hay: &[u8], needle: &[u8], with: &[u8]) -> Vec<u8> {
    if needle.is_empty() {
        return hay.to_vec();
    }
    let mut out = Vec::with_capacity(hay.len());
    let mut i = 0;
    while i + needle.len() <= hay.len() {
        if &hay[i..i + needle.len()] == needle {
            out.extend_from_slice(with);
            i += needle.len();
        } else {
            out.push(hay[i]);
            i += 1;
        }
    }
    out.extend_from_slice(&hay[i..]);
    out
}

fn normalize(mut answer: Answer, root: &Path) -> Answer {
    let r = bytes(root);
    answer.stdout = replace_bytes(&answer.stdout, &r, b"<root>");
    answer.stderr = replace_bytes(&answer.stderr, &r, b"<root>");
    answer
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

fn normalize_verdict_fingerprint(name: &str) -> String {
    let Some(i) = name.find("v2-") else {
        return name.to_string();
    };
    let after = &name[i + 3..];
    let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
    if after.len() >= 64 && after.as_bytes()[..64].iter().all(|&b| hex(b)) {
        format!("{}v2-<fingerprint>{}", &name[..i], &after[64..])
    } else {
        name.to_string()
    }
}

fn normalized_tree(root: &Path) -> Vec<(String, Vec<u8>)> {
    let r = bytes(root);
    let rs = s(&r);
    tree_snapshot(root)
        .into_iter()
        .map(|(name, content)| {
            let name = name.replace(&rs, "<root>");
            (
                normalize_verdict_fingerprint(&name),
                replace_bytes(&content, &r, b"<root>"),
            )
        })
        .collect()
}

fn assert_same(label: &str, direct: &Answer, shell: &Answer) {
    assert_eq!(direct, shell, "{label}");
}

fn pair(
    label: &str,
    prepare: &dyn Fn(&Path),
    args: &[&str],
    input: &[u8],
    opts: &Opts,
) -> (Answer, PathBuf) {
    let rd = make_root(&format!("{label}-d"), prepare);
    let rs = make_root(&format!("{label}-s"), prepare);
    let direct = normalize(direct(&rd, args, input, opts), &rd);
    let shell = normalize(shell_answer(shell(&rs, args, input, opts)), &rs);
    assert_same(&format!("{label} {args:?}"), &direct, &shell);
    assert_eq!(
        normalized_tree(&rd),
        normalized_tree(&rs),
        "tree {label} {args:?}"
    );
    (direct, rd)
}

fn expect_answer(label: &str, got: &Answer, rc: i32, stdout: &[u8], stderr: &[u8]) {
    assert_eq!(got.rc, rc, "{label} rc; stderr {}", s(&got.stderr));
    assert_eq!(got.stdout, stdout, "{label} stdout ({})", s(&got.stdout));
    assert_eq!(got.stderr, stderr, "{label} stderr ({})", s(&got.stderr));
}

fn no_prepare(_: &Path) {}

fn opts_env_driver(name: &str) -> Opts {
    Opts {
        env_driver: name.as_bytes().to_vec(),
        ..Opts::default()
    }
}

fn opts_move_token(token: &str) -> Opts {
    Opts {
        move_token: token.as_bytes().to_vec(),
        ..Opts::default()
    }
}

fn opts_help() -> Opts {
    Opts {
        help: true,
        ..Opts::default()
    }
}

fn os_args(raw: &str) -> Vec<OsString> {
    if raw.is_empty() {
        Vec::new()
    } else {
        raw.split('\n').map(OsString::from).collect()
    }
}

#[test]
fn front_parity_child() {
    let Some(tool) = std::env::var_os("CTX_FRONT_PARITY_TOOL") else {
        return;
    };
    let tool = tool.to_string_lossy().into_owned();
    let raw = std::env::var_os("CTX_FRONT_PARITY_ARGS").unwrap_or_default();
    let args = os_args(&raw.to_string_lossy());
    if tool == "direct" {
        let root = PathBuf::from(std::env::var_os("CTX_FRONT_PARITY_ROOT").expect("root"));
        let a: Vec<Vec<u8>> = args.iter().map(|x| os_bytes(x.as_os_str())).collect();
        let pwd = bytes(&root);
        let workspace = if std::env::var_os("CTX_FRONT_PARITY_NODRAWER").is_some() {
            let cwd = std::env::var_os("CTX_FRONT_PARITY_PWD")
                .map(|v| os_bytes(&v))
                .unwrap_or_else(|| pwd.clone());
            let ceilings: Vec<Vec<u8>> = std::env::var_os("CTX_FRONT_PARITY_CEILING")
                .map(|v| {
                    os_bytes(&v)
                        .split(|&c| c == 0x1f)
                        .map(|x| x.to_vec())
                        .collect()
                })
                .unwrap_or_default();
            Err(LookupError::NoDrawer { cwd, ceilings })
        } else {
            Ok(workspace(&root))
        };
        let mut input = std::io::stdin();
        let fc = FrontCall {
            workspace,
            pwd,
            me: me_bytes(&root),
            admission: Admission::Module,
            args: &a,
            input: &mut input,
            help: false,
            move_token: Vec::new(),
            env_driver: Vec::new(),
            scratch_root: append(&bytes(&root), b"/.contexture/tmp"),
            stop: ctx_storage::stop::Stop::none(),
            pid: b"4242".to_vec(),
            start_token: None,
            nonce: Nonce::fixed(1),
            local_time: fixed_time,
            env_paths: env_paths(),
            arm: None,
            driver: None,
            out: Sink::capture(),
            err: Sink::capture(),
        };
        std::process::exit(front_call(fc).rc);
    }
    let mut out = std::io::stdout();
    let _ = out.write_all(START);
    let _ = out.flush();
    #[cfg(unix)]
    let closed_restore = if std::env::var_os("CTX_FRONT_PARITY_CLOSED_STDOUT").is_some() {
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
    let rc = if tool == "store-data" {
        ctx_storage::store_data::main(&args)
    } else {
        let argv0 = std::env::var_os("CTX_FRONT_PARITY_ARGV0")
            .unwrap_or_else(|| OsString::from("driver-resolver"));
        ctx_storage::resolver::main(&argv0, &args)
    };
    #[cfg(unix)]
    if let Some(saved) = closed_restore {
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
fn own_commands_answer_same_bytes_through_function_and_shell() {
    let driver_line = |root: &Path| {
        append(
            &append(
                &bytes(root),
                format!(
                    "/.contexture/storage/drivers/posix/driver{}\n",
                    std::env::consts::EXE_SUFFIX
                )
                .as_bytes(),
            ),
            b"",
        )
    };
    let root_probe = make_root("own-probe", &no_prepare);
    let norm_path = normalize(
        Answer {
            rc: 0,
            stdout: driver_line(&root_probe),
            stderr: Vec::new(),
        },
        &root_probe,
    )
    .stdout;
    let _ = fs::remove_dir_all(&root_probe);
    let (ans, _) = pair("own-resolve", &no_prepare, &[], b"", &Opts::default());
    expect_answer("resolve empty", &ans, 0, &norm_path, b"");
    for args in [
        &["resolve"][..],
        &["--resolve"][..],
        &["resolve", "posix"][..],
    ] {
        let (ans, _) = pair("own-resolve", &no_prepare, args, b"", &Opts::default());
        expect_answer("resolve", &ans, 0, &norm_path, b"");
    }
    let (ans, _) = pair(
        "own-capability",
        &no_prepare,
        &["capability"],
        b"",
        &Opts::default(),
    );
    expect_answer("capability", &ans, 0, POSIX_CARD.as_bytes(), b"");
    for args in [
        &["--capability"][..],
        &["capabilities"][..],
        &["--capabilities"][..],
    ] {
        let (ans, _) = pair("own-capability", &no_prepare, args, b"", &Opts::default());
        expect_answer("capability", &ans, 0, POSIX_CARD.as_bytes(), b"");
    }
    let check_line = append(b"OK: storage driver 'posix' verified at ", &norm_path);
    for args in [&["check"][..], &["verify"][..]] {
        let (ans, _) = pair("own-check", &no_prepare, args, b"", &Opts::default());
        expect_answer("check", &ans, 0, &check_line, b"");
    }
    let (ans, _) = pair("own-modes", &no_prepare, &["modes"], b"", &Opts::default());
    expect_answer("modes", &ans, 0, EXACT_MODES.as_bytes(), b"");
    let (ans, _) = pair(
        "own-modes-extra",
        &no_prepare,
        &["modes", "posix", "extra"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "modes extra",
        &ans,
        1,
        b"",
        b"driver-resolver: ERROR: modes takes at most a driver name (ERR_INVALID_ARGUMENT)\n",
    );

    for args in [
        &["has", "store"][..],
        &["has", "search.mode.exact"][..],
        &["require", "store", "store.promote"][..],
    ] {
        let (ans, _) = pair("own-require", &no_prepare, args, b"", &Opts::default());
        expect_answer("require/has present", &ans, 0, b"", b"");
    }
    let (ans, _) = pair(
        "own-has-miss",
        &no_prepare,
        &["has", "store.changelog"],
        b"",
        &Opts::default(),
    );
    expect_answer("has miss", &ans, 1, b"", b"");
    let (ans, _) = pair(
        "own-require-miss",
        &no_prepare,
        &["require", "store.changelog", "store.missing"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "require miss",
        &ans,
        2,
        b"",
        b"driver-resolver: ERROR: driver 'posix' lacks capability: store.changelog store.missing (ERR_CAPABILITY_UNSUPPORTED)\n",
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
        let (ans, _) = pair("own-shape", &no_prepare, args, b"", &Opts::default());
        expect_answer("require/has shape", &ans, 1, b"", line.as_bytes());
    }

    let (ans, _) = pair(
        "own-move-state",
        &no_prepare,
        &["move-state"],
        b"",
        &Opts::default(),
    );
    expect_answer("move-state free", &ans, 0, b"free\n", b"");
    let live = std::process::id().to_string();
    let dead = "4294967295";
    let (ans, _) = pair(
        "own-held",
        &|r| marker(r, &live, "posix", "other"),
        &["move-state"],
        b"",
        &Opts::default(),
    );
    expect_answer("move-state held", &ans, 0, b"held posix\n", b"");
    let held_no_target = |r: &Path| {
        marker(r, &live, "posix", "other");
        fs::remove_file(r.join(".contexture/tmp/locks/storage-moving/target")).expect("target");
    };
    let (ans, _) = pair(
        "own-held-no-target",
        &held_no_target,
        &["move-state"],
        b"",
        &Opts::default(),
    );
    expect_answer("move-state held no target", &ans, 0, b"held\n", b"");
    let (ans, _) = pair(
        "own-stale",
        &|r| marker(r, dead, "posix", "other"),
        &["move-state"],
        b"",
        &Opts::default(),
    );
    expect_answer("move-state stale", &ans, 0, b"stale posix\n", b"");
    let (ans, _) = pair(
        "own-move-state-arg",
        &no_prepare,
        &["move-state", "extra"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "move-state arg",
        &ans,
        1,
        b"",
        b"driver-resolver: ERROR: move-state takes no argument (ERR_INVALID_ARGUMENT)\n",
    );

    for (args, rc, line) in [
        (
            &["resolve", "../nosuch"][..],
            1,
            "driver-resolver: ERROR: malformed storage driver name '../nosuch' (letters, digits, dot, underscore, hyphen; not opening with a dot) (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["resolve", "ghost"][..],
            2,
            "driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n",
        ),
        (
            &["--driver=ghost", "resolve"][..],
            2,
            "driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n",
        ),
        (
            &["bogus", "extra"][..],
            1,
            "driver-resolver: ERROR: unknown command or invalid method: 'bogus' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["-d"][..],
            1,
            "driver-resolver: ERROR: -d requires driver name (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["exec"][..],
            1,
            "driver-resolver: ERROR: exec requires <subsystem>.<method> argument (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["dispatch"][..],
            1,
            "driver-resolver: ERROR: exec requires <subsystem>.<method> argument (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["bogus"][..],
            2,
            "driver-resolver: ERROR: storage driver 'bogus' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n",
        ),
    ] {
        let (ans, _) = pair("own-name", &no_prepare, args, b"", &Opts::default());
        expect_answer("own name refusal", &ans, rc, b"", line.as_bytes());
    }
    for args in [
        &["bogus.method", "notes"][..],
        &["store.bogus", "notes"][..],
    ] {
        let method = args[0].as_bytes();
        let mut line = method.to_vec();
        line.extend_from_slice(b": error: unknown function '");
        line.extend_from_slice(method);
        line.extend_from_slice(b"' (ERR_CAPABILITY_UNSUPPORTED)\n");
        let (ans, _) = pair("own-unknown", &no_prepare, args, b"", &Opts::default());
        expect_answer("unknown function", &ans, 2, b"", &line);
    }
}

fn marker(root: &Path, pid: &str, target: &str, source: &str) {
    let m = root.join(".contexture/tmp/locks/storage-moving");
    let _ = fs::remove_dir_all(&m);
    fs::create_dir_all(&m).expect("test setup");
    fs::write(m.join("pid"), format!("{pid}\n")).expect("test setup");
    fs::write(m.join("target"), format!("{target}\n")).expect("test setup");
    fs::write(m.join("source"), format!("{source}\n")).expect("test setup");
}

#[test]
fn store_read_matrix_answers_same_bytes_and_tree() {
    let cases: &[(&[&str], i32, &str, &str)] = &[
        (
            &["store.list", "notes"],
            0,
            "{\"namespace\":\"notes\",\"keys\":[\"k1\",\"k2\"]}\n",
            "",
        ),
        (
            &["store.list", "notes", "k"],
            0,
            "{\"namespace\":\"notes\",\"keys\":[\"k1\",\"k2\"]}\n",
            "",
        ),
        (
            &["store.list", "notes", "k1"],
            0,
            "{\"namespace\":\"notes\",\"keys\":[\"k1\"]}\n",
            "",
        ),
        (
            &["store.get", "notes", "k1"],
            0,
            "one\n",
            "",
        ),
        (
            &["store.get", "notes", "k1", "k2"],
            0,
            "{\"namespace\":\"notes\",\"items\":[{\"key\":\"k1\",\"value\":\"one\\n\"},{\"key\":\"k2\",\"value\":\"two\\n\"}]}\n",
            "",
        ),
        (
            &["store.get", "notes", "k1", "k9"],
            0,
            "{\"namespace\":\"notes\",\"items\":[{\"key\":\"k1\",\"value\":\"one\\n\"},{\"key\":\"k9\",\"missing\":true}]}\n",
            "",
        ),
        (
            &["store.get", "notes", "k9"],
            1,
            "",
            "store.get: error: key 'k9' not found in namespace 'notes' (ERR_ENTITY_NOT_FOUND)\n",
        ),
        (
            &["store.scan", "notes"],
            0,
            "{\"namespace\":\"notes\",\"items\":[{\"key\":\"k1\",\"value_b64\":\"b25lCg==\"},{\"key\":\"k2\",\"value_b64\":\"dHdvCg==\"}]}\n",
            "",
        ),
        (
            &["storage.health", "notes"],
            0,
            "{\"driver\":\"posix\",\"health\":\"ok\",\"detail\":\"the storage layer is writable and unlocked for the namespace\",\"store\":\"present\"}\n",
            "",
        ),
        (
            &["storage.place", "notes"],
            0,
            "{\"namespace\":\"notes\",\"root\":\".contexture/notes\"}\n",
            "",
        ),
        (
            &["storage.healths", "notes", "extra"],
            0,
            "{\"driver\":\"posix\",\"namespace\":\"notes\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":true,\"locked\":false}\n{\"driver\":\"posix\",\"namespace\":\"extra\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":false,\"locked\":false}\n",
            "",
        ),
    ];
    for (args, rc, out, err) in cases {
        let (ans, _) = pair("read", &no_prepare, args, b"", &Opts::default());
        expect_answer(
            &format!("read {args:?}"),
            &ans,
            *rc,
            out.as_bytes(),
            err.as_bytes(),
        );
    }
    let usage: &[(&[&str], &str)] = &[
        (
            &["store.list"],
            "store.list: error: store.list takes the namespace and an optional key prefix (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.list", "notes", "k", "extra"],
            "store.list: error: store.list takes the namespace and an optional key prefix (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.get", "notes"],
            "store.get: error: store.get takes the namespace and the key (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.scan"],
            "store.scan: error: store.scan takes one argument, the namespace (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.scan", "notes", "extra"],
            "store.scan: error: store.scan takes one argument, the namespace (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["storage.health"],
            "storage.health: error: storage.health takes the namespace (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["storage.health", "notes", "extra"],
            "storage.health: error: unexpected argument 'extra' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["storage.healths"],
            "storage.healths: error: storage.healths takes the namespaces (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["storage.place"],
            "storage.place: error: storage.place takes the namespace (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["storage.leftovers"],
            "storage.leftovers: error: storage.leftovers takes the namespace (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["storage.leftovers", "notes", "extra"],
            "storage.leftovers: error: unexpected argument 'extra' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.list", "nosuch"],
            "store.list: error: namespace 'nosuch' is declared by no module data file (ERR_ENTITY_NOT_FOUND)\n",
        ),
    ];
    for (args, line) in usage {
        let (ans, _) = pair("read-usage", &no_prepare, args, b"", &Opts::default());
        expect_answer(
            &format!("read usage {args:?}"),
            &ans,
            1,
            b"",
            line.as_bytes(),
        );
    }
}

#[test]
fn search_exact_and_nonexact_refusals_answer_same_bytes() {
    let (ans, _) = pair(
        "search-doc",
        &no_prepare,
        &["store.search", "searchdoc", "exact", "20"],
        b"query=needle\n",
        &Opts::default(),
    );
    assert_eq!(ans.rc, 0, "{}", s(&ans.stderr));
    assert_eq!(ans.stderr, b"");
    expect_answer(
        "exact search searchdoc",
        &ans,
        0,
        b"{\"namespace\":\"searchdoc\",\"query\":\"needle\",\"mode\":\"exact\",\"total_matches\":3,\"results\":[{\"key\":\"u1/backlog\",\"entity_type\":\"task\",\"entity_id\":\"u1/backlog\",\"section\":\"backlog\",\"snippet\":\"Second needle\",\"score\":0},{\"key\":\"u1/journal\",\"entity_type\":\"entry\",\"entity_id\":\"u1/journal\",\"section\":\"journal\",\"snippet\":\"needle in the journal\",\"score\":0},{\"key\":\"u1/state\",\"entity_type\":\"session\",\"entity_id\":\"u1/state\",\"section\":\"state\",\"snippet\":\"needle in state\",\"score\":0}]}\n",
        b"",
    );

    let (ans, _) = pair(
        "search-fallback",
        &no_prepare,
        &["store.search", "legacy", "exact", "0"],
        b"query=old\n",
        &Opts::default(),
    );
    assert_eq!(ans.rc, 0, "{}", s(&ans.stderr));
    assert_eq!(
        s(&ans.stderr),
        "store.search: notice: namespace 'legacy' was read from its deprecated fallback root\n"
    );
    let out = s(&ans.stdout);
    assert!(
        out.contains("\"namespace\":\"legacy\",\"query\":\"old\""),
        "{out}"
    );
    assert!(out.contains("\"key\":\"b/state\""), "{out}");

    let refusals: &[(&[&str], i32, &[u8], &str)] = &[
        (
            &["store.search", "docs", "hybrid", "5"],
            1,
            b"query=x\n",
            "store.search: error: mode 'hybrid' is not registered; registered modes: exact (ERR_CAPABILITY_UNSUPPORTED)\n",
        ),
        (
            &["store.search", "docs", "BOGUS", "20"],
            1,
            b"query=x\n",
            "store.search: error: malformed mode 'BOGUS' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.search", "docs", "exact", "abc"],
            1,
            b"query=x\n",
            "store.search: error: --limit takes a number, 0 for every result: 'abc' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.search", "docs", "exact", "20"],
            1,
            b"",
            "store.search: error: missing the query payload (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.search", "docs"],
            1,
            b"",
            "store.search: error: store.search takes the namespace, the mode, and an optional limit (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.search", "docs", "exact", "20", "extra"],
            1,
            b"",
            "store.search: error: store.search takes the namespace, the mode, and an optional limit (ERR_INVALID_ARGUMENT)\n",
        ),
    ];
    for (args, rc, input, line) in refusals {
        let (ans, _) = pair("search-refuse", &no_prepare, args, input, &Opts::default());
        expect_answer(
            &format!("search refusal {args:?}"),
            &ans,
            *rc,
            b"",
            line.as_bytes(),
        );
    }
}

#[test]
fn store_write_operations_answer_same_bytes_and_tree() {
    let sha_one = s(&ctx_storage::sha256::hex(b"one\n"));
    let sha_old = s(&ctx_storage::sha256::hex(b"old\n"));
    let landed = |ns: &str, key: &str| format!("{{\"namespace\":\"{ns}\",\"key\":\"{key}\"}}\n");

    let (ans, rd) = pair(
        "put-new",
        &no_prepare,
        &["store.put", "notes", "k3"],
        b"three\n",
        &Opts::default(),
    );
    expect_answer("put new", &ans, 0, landed("notes", "k3").as_bytes(), b"");
    assert_eq!(
        fs::read(rd.join(".contexture/notes/k3")).expect("k3"),
        b"three\n"
    );

    let (ans, rd) = pair(
        "put-over",
        &no_prepare,
        &["store.put", "notes", "k1"],
        b"updated\n",
        &Opts::default(),
    );
    expect_answer("put over", &ans, 0, landed("notes", "k1").as_bytes(), b"");
    assert_eq!(
        fs::read(rd.join(".contexture/notes/k1")).expect("k1"),
        b"updated\n"
    );

    let (ans, rd) = pair(
        "delete",
        &no_prepare,
        &["store.delete", "notes", "k1"],
        b"",
        &Opts::default(),
    );
    expect_answer("delete", &ans, 0, landed("notes", "k1").as_bytes(), b"");
    assert!(!rd.join(".contexture/notes/k1").exists());

    let (ans, _) = pair(
        "delete-missing",
        &no_prepare,
        &["store.delete", "notes", "k9"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "delete missing",
        &ans,
        1,
        b"",
        b"store.delete: error: key 'k9' not found in namespace 'notes' (ERR_ENTITY_NOT_FOUND)\n",
    );

    let (ans, rd) = pair(
        "cond-put",
        &no_prepare,
        &["store.cond", "notes", "put", "k3", "absent"],
        b"new\n",
        &Opts::default(),
    );
    expect_answer(
        "cond put absent",
        &ans,
        0,
        landed("notes", "k3").as_bytes(),
        b"",
    );
    assert_eq!(
        fs::read(rd.join(".contexture/notes/k3")).expect("k3"),
        b"new\n"
    );

    let (ans, _) = pair(
        "cond-put-exists",
        &no_prepare,
        &["store.cond", "notes", "put", "k1", "absent"],
        b"new\n",
        &Opts::default(),
    );
    expect_answer(
        "cond put exists",
        &ans,
        1,
        b"",
        b"store.cond: error: key 'k1' already exists in namespace 'notes' (ERR_ENTITY_EXISTS)\n",
    );

    let (ans, rd) = pair(
        "cond-put-match",
        &no_prepare,
        &["store.cond", "notes", "put", "k1", sha_one.as_str()],
        b"changed\n",
        &Opts::default(),
    );
    expect_answer(
        "cond put match",
        &ans,
        0,
        landed("notes", "k1").as_bytes(),
        b"",
    );
    assert_eq!(
        fs::read(rd.join(".contexture/notes/k1")).expect("k1"),
        b"changed\n"
    );

    let (ans, rd) = pair(
        "cond-put-conflict",
        &no_prepare,
        &["store.cond", "notes", "put", "k1", sha_old.as_str()],
        b"changed\n",
        &Opts::default(),
    );
    expect_answer(
        "cond put conflict",
        &ans,
        1,
        b"",
        b"store.cond: error: key 'k1' changed since the read (ERR_CONFLICT)\n",
    );
    assert_eq!(
        fs::read(rd.join(".contexture/notes/k1")).expect("k1"),
        b"one\n"
    );

    let (ans, rd) = pair(
        "cond-delete-match",
        &no_prepare,
        &["store.cond", "notes", "delete", "k1", sha_one.as_str()],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "cond delete match",
        &ans,
        0,
        landed("notes", "k1").as_bytes(),
        b"",
    );
    assert!(!rd.join(".contexture/notes/k1").exists());

    let (ans, rd) = pair(
        "cond-delete-conflict",
        &no_prepare,
        &["store.cond", "notes", "delete", "k1", sha_old.as_str()],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "cond delete conflict",
        &ans,
        1,
        b"",
        b"store.cond: error: key 'k1' changed since the read (ERR_CONFLICT)\n",
    );
    assert_eq!(
        fs::read(rd.join(".contexture/notes/k1")).expect("k1"),
        b"one\n"
    );

    let (ans, _) = pair(
        "cond-delete-absent",
        &no_prepare,
        &["store.cond", "notes", "delete", "k3", "absent"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "cond delete absent missing",
        &ans,
        1,
        b"",
        b"store.cond: error: key 'k3' not found in namespace 'notes' (ERR_ENTITY_NOT_FOUND)\n",
    );

    let promote_prepare = |r: &Path| plant(r, ".contexture/pair_old/a/k1", b"old a\n");
    let (ans, rd) = pair(
        "promote-moved",
        &promote_prepare,
        &["store.promote", "pair", "a/"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "promote moved",
        &ans,
        0,
        b"{\"namespace\":\"pair\",\"prefix\":\"a/\",\"state\":\"moved\"}\n",
        b"",
    );
    assert_eq!(
        fs::read(rd.join(".contexture/pair/a/k1")).expect("moved key"),
        b"old a\n"
    );

    let (ans, _) = pair(
        "promote-none",
        &no_prepare,
        &["store.promote", "pair", "a/"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "promote none",
        &ans,
        0,
        b"{\"namespace\":\"pair\",\"prefix\":\"a/\",\"state\":\"none\"}\n",
        b"",
    );

    let (ans, _) = pair(
        "promote-no-fallback",
        &no_prepare,
        &["store.promote", "notes", "a/"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "promote no fallback",
        &ans,
        0,
        b"{\"namespace\":\"notes\",\"prefix\":\"a/\",\"state\":\"none\"}\n",
        b"",
    );

    let write_refusals: &[(&[&str], &str, &str)] = &[
        (
            &["store.put"],
            "v\n",
            "store.put: error: store.put takes the namespace and the key (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.put", "notes"],
            "v\n",
            "store.put: error: store.put takes the namespace and the key (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.put", "notes", "k3", "extra"],
            "v\n",
            "store.put: error: unknown argument 'extra' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.put", "notes", "bad key"],
            "v\n",
            "store.put: error: malformed key 'bad key' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.put", "probe", "a"],
            "v\n",
            "store.put: error: key 'a' does not match the namespace pattern '<a>/<b>' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.delete"],
            "",
            "store.delete: error: store.delete takes the namespace and the key (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.delete", "notes", "k1", "extra"],
            "",
            "store.delete: error: unknown argument 'extra' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.delete", "notes", "bad key"],
            "",
            "store.delete: error: malformed key 'bad key' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.cond", "notes", "put", "k1"],
            "v\n",
            "store.cond: error: store.cond takes the namespace, put or delete, the key, and the expected fingerprint (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.cond", "notes", "drop", "k1", "absent"],
            "",
            "store.cond: error: unknown condition action 'drop' (put or delete) (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.cond", "notes", "put", "bad key", "absent"],
            "v\n",
            "store.cond: error: malformed key 'bad key' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.promote", "pair"],
            "",
            "store.promote: error: store.promote takes the namespace and a key prefix ending in a slash (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.promote", "pair", "a/", "extra"],
            "",
            "store.promote: error: store.promote takes the namespace and a key prefix ending in a slash (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.promote", "pair", "abc"],
            "",
            "store.promote: error: malformed key prefix 'abc' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.promote", "pair", "a/b"],
            "",
            "store.promote: error: malformed key prefix 'a/b' (ERR_INVALID_ARGUMENT)\n",
        ),
    ];
    for (args, input, line) in write_refusals {
        let (ans, _) = pair(
            "write-refuse",
            &no_prepare,
            args,
            input.as_bytes(),
            &Opts::default(),
        );
        expect_answer(
            &format!("write refusal {args:?}"),
            &ans,
            1,
            b"",
            line.as_bytes(),
        );
    }
}

#[test]
fn store_batch_success_and_refusal_family_answer_same_bytes_and_tree() {
    let (ans, rd) = pair(
        "batch-ok",
        &no_prepare,
        &["store.batch", "notes"],
        b"action=put\nkey=k3\nif-match=absent\nvalue_b64=dGhyZWUK\naction=delete\nkey=k2\n",
        &Opts::default(),
    );
    expect_answer(
        "batch success",
        &ans,
        0,
        b"{\"namespace\":\"notes\",\"actions\":2}\n",
        b"",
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

    let (ans, rd) = pair(
        "batch-conflict",
        &no_prepare,
        &["store.batch", "notes"],
        b"action=put\nkey=k1\nif-match=absent\nvalue_b64=YQ==\n",
        &Opts::default(),
    );
    expect_answer(
        "batch if-match conflict",
        &ans,
        1,
        b"",
        b"store.batch: error: action 1 (put 'k1'): key 'k1' already exists in namespace 'notes' (ERR_ENTITY_EXISTS)\n",
    );
    assert_eq!(
        fs::read(rd.join(".contexture/notes/k1")).expect("k1"),
        b"one\n"
    );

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
        (
            &["store.batch", "probe"],
            "action=put\nkey=a\nvalue_b64=YQ==\n",
            "store.batch: error: action 1 (put 'a'): key 'a' does not match the namespace pattern '<a>/<b>' (ERR_INVALID_ARGUMENT)\n",
        ),
    ];
    for (args, input, line) in refusals {
        let (ans, _) = pair(
            "batch-refuse",
            &no_prepare,
            args,
            input.as_bytes(),
            &Opts::default(),
        );
        expect_answer(
            &format!("batch refusal {args:?} {input:?}"),
            &ans,
            1,
            b"",
            line.as_bytes(),
        );
    }
}

#[test]
fn record_admission_and_strict_module_answer_same_bytes_and_tree() {
    let wire = b"action=put\nkey=_trace/a/b\nvalue_b64=QQ==\nif-match=absent\naction=put\nkey=_decl/x\nvalue_b64=QQ==\nif-match=absent\n";

    let (ans, _) = pair(
        "rec-strict-put",
        &no_prepare,
        &["store.put", "probe", "_decl/x"],
        b"v\n",
        &Opts::default(),
    );
    expect_answer(
        "strict put reserved",
        &ans,
        1,
        b"",
        b"store.put: error: malformed key '_decl/x' (ERR_INVALID_ARGUMENT)\n",
    );
    for (args, key) in [
        (&["record.put", "probe", "_decl/x"][..], "_decl/x"),
        (&["record.put", "probe", "_trace/a/b"][..], "_trace/a/b"),
    ] {
        let (ans, rd) = pair("rec-put", &no_prepare, args, b"v\n", &Opts::default());
        assert_eq!(ans.rc, 0, "{args:?}: {}", s(&ans.stderr));
        assert_eq!(ans.stderr, b"", "{args:?}");
        assert_eq!(
            fs::read(rd.join(".contexture/probe").join(key)).expect("reserved file"),
            b"v\n"
        );
    }
    let long = format!("_trace/{}", "a".repeat(600));
    let long_line = format!("store.put: error: malformed key '{long}' (ERR_INVALID_ARGUMENT)\n");
    let (ans, _) = pair(
        "rec-double-slash",
        &no_prepare,
        &["record.put", "probe", "_decl//x"],
        b"v\n",
        &Opts::default(),
    );
    expect_answer(
        "record put empty segment",
        &ans,
        1,
        b"",
        b"store.put: error: malformed key '_decl//x' (ERR_INVALID_ARGUMENT)\n",
    );
    let (ans, _) = pair(
        "rec-long",
        &no_prepare,
        &["record.put", "probe", &long],
        b"v\n",
        &Opts::default(),
    );
    expect_answer(
        "record put long reserved",
        &ans,
        1,
        b"",
        long_line.as_bytes(),
    );
    let (ans, _) = pair(
        "rec-pattern",
        &no_prepare,
        &["record.put", "probe", "a"],
        b"v\n",
        &Opts::default(),
    );
    expect_answer(
        "record put pattern",
        &ans,
        1,
        b"",
        b"store.put: error: key 'a' does not match the namespace pattern '<a>/<b>' (ERR_INVALID_ARGUMENT)\n",
    );
    let (ans, _) = pair(
        "rec-strict-get",
        &no_prepare,
        &["store.get", "probe", "_decl/x"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "strict get reserved",
        &ans,
        1,
        b"",
        b"store.get: error: malformed key '_decl/x' (ERR_INVALID_ARGUMENT)\n",
    );
    let (ans, _) = pair(
        "rec-get",
        &no_prepare,
        &["record.get", "probe", "_trace/a/b"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "record get reserved missing",
        &ans,
        1,
        b"",
        b"store.get: error: key '_trace/a/b' not found in namespace 'probe' (ERR_ENTITY_NOT_FOUND)\n",
    );
    let (ans, _) = pair(
        "rec-get-pattern",
        &no_prepare,
        &["record.get", "probe", "a"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "record get pattern",
        &ans,
        1,
        b"",
        b"store.get: error: key 'a' does not match the namespace pattern '<a>/<b>' (ERR_INVALID_ARGUMENT)\n",
    );
    let (ans, _) = pair(
        "rec-strict-batch",
        &no_prepare,
        &["store.batch", "probe"],
        wire,
        &Opts::default(),
    );
    expect_answer(
        "strict batch reserved",
        &ans,
        1,
        b"",
        b"store.batch: error: action 1 (put '_trace/a/b'): malformed key '_trace/a/b' (ERR_INVALID_ARGUMENT)\n",
    );
    let (ans, rd) = pair(
        "rec-batch",
        &no_prepare,
        &["record.batch", "probe"],
        wire,
        &Opts::default(),
    );
    assert_eq!(ans.rc, 0, "{}", s(&ans.stderr));
    assert_eq!(ans.stderr, b"");
    assert_eq!(
        fs::read(rd.join(".contexture/probe/_trace/a/b")).expect("trace file"),
        b"A"
    );
    assert_eq!(
        fs::read(rd.join(".contexture/probe/_decl/x")).expect("decl file"),
        b"A"
    );
    let (ans, _) = pair(
        "rec-batch-bad",
        &no_prepare,
        &["record.batch", "probe"],
        b"action=put\nkey=_decl//x\nvalue_b64=QQ==\n",
        &Opts::default(),
    );
    expect_answer(
        "record batch empty segment",
        &ans,
        1,
        b"",
        b"store.batch: error: action 1 (put '_decl//x'): malformed key '_decl//x' (ERR_INVALID_ARGUMENT)\n",
    );
    let (ans, _) = pair(
        "rec-batch-miss",
        &no_prepare,
        &["record.batch", "probe"],
        b"action=put\nkey=a\nvalue_b64=QQ==\n",
        &Opts::default(),
    );
    expect_answer(
        "record batch pattern",
        &ans,
        1,
        b"",
        b"store.batch: error: action 1 (put 'a'): key 'a' does not match the namespace pattern '<a>/<b>' (ERR_INVALID_ARGUMENT)\n",
    );

    let plant_listed = |r: &Path| {
        plant(r, ".contexture/probe/a/b", b"v1\n");
        plant(r, ".contexture/probe/_decl/x", b"d1\n");
        plant(r, ".contexture/probe/_trace/a/b", b"t1\n");
    };
    let (ans, _) = pair(
        "rec-list-strict",
        &plant_listed,
        &["store.list", "probe"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "strict list probe",
        &ans,
        0,
        b"{\"namespace\":\"probe\",\"keys\":[\"a/b\"]}\n",
        b"",
    );
    let (ans, _) = pair(
        "rec-list-strict-reserved",
        &plant_listed,
        &["store.list", "probe", "_decl/"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "strict list reserved prefix",
        &ans,
        1,
        b"",
        b"store.list: error: malformed key prefix '_decl/' (ERR_INVALID_ARGUMENT)\n",
    );
    let (ans, _) = pair(
        "rec-list-decl",
        &plant_listed,
        &["record.list", "probe", "_decl/"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "record list reserved prefix",
        &ans,
        0,
        b"{\"namespace\":\"probe\",\"keys\":[\"_decl/x\"]}\n",
        b"",
    );
    let (ans, _) = pair(
        "rec-list-trace",
        &plant_listed,
        &["record.list", "probe", "_trace/"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "record list trace prefix",
        &ans,
        0,
        b"{\"namespace\":\"probe\",\"keys\":[\"_trace/a/b\"]}\n",
        b"",
    );
    let (ans, rd) = pair(
        "rec-delete",
        &|r| plant(r, ".contexture/probe/_trace/a/b", b"v\n"),
        &["record.delete", "probe", "_trace/a/b"],
        b"",
        &Opts::default(),
    );
    assert_eq!(ans.rc, 0, "{}", s(&ans.stderr));
    assert_eq!(ans.stderr, b"");
    assert!(!rd.join(".contexture/probe/_trace/a/b").exists());

    let rd = make_root("rec-admission-d", &no_prepare);
    let rs = make_root("rec-admission-s", &no_prepare);
    let direct_opts = Opts {
        admission: Admission::RecordPath,
        ..Opts::default()
    };
    let d = normalize(
        direct(
            &rd,
            &["store.put", "probe", "_decl/x"],
            b"v\n",
            &direct_opts,
        ),
        &rd,
    );
    let sh = normalize(
        shell_answer(shell(
            &rs,
            &["record.put", "probe", "_decl/x"],
            b"v\n",
            &Opts::default(),
        )),
        &rs,
    );
    assert_same("direct RecordPath admission vs shell record route", &d, &sh);
    assert_eq!(d.rc, 0, "{}", s(&d.stderr));
    assert_eq!(
        fs::read(rd.join(".contexture/probe/_decl/x")).expect("direct reserved file"),
        b"v\n"
    );
    assert_eq!(
        fs::read(rs.join(".contexture/probe/_decl/x")).expect("shell reserved file"),
        b"v\n"
    );
    assert_eq!(normalized_tree(&rd), normalized_tree(&rs));
}

#[test]
fn gate_order_refusals_answer_same_bytes_through_function_and_shell() {
    let broken = |r: &Path| module(r, "broken", "key: <id>\nbogus: x\n");
    let (ans, _) = pair(
        "gate-key-first",
        &broken,
        &["store.put", "broken", "bad key"],
        b"v\n",
        &Opts::default(),
    );
    expect_answer(
        "key rule precedes declaration gate",
        &ans,
        1,
        b"",
        b"store.put: error: malformed key 'bad key' (ERR_INVALID_ARGUMENT)\n",
    );
    let broken_pair = |r: &Path| module(r, "brokenpair", "key: <a>/<b>\nbogus: x\n");
    let (ans, _) = pair(
        "gate-decl-pattern",
        &broken_pair,
        &["store.put", "brokenpair", "a"],
        b"v\n",
        &Opts::default(),
    );
    expect_answer(
        "declaration gate precedes pattern",
        &ans,
        1,
        b"",
        b"store.put: error: unknown field 'bogus' in the data file (ERR_INVALID_ARGUMENT)\n",
    );
    let (ans, _) = pair(
        "gate-batch-check",
        &broken,
        &["store.batch", "broken"],
        b"action=put\nkey=bad key\nvalue_b64=QQ==\n",
        &Opts::default(),
    );
    expect_answer(
        "batch check precedes declaration",
        &ans,
        1,
        b"",
        b"store.batch: error: action 1 (put 'bad key'): malformed key 'bad key' (ERR_INVALID_ARGUMENT)\n",
    );
}

#[test]
fn sweep_leftovers_and_guards_answer_same_bytes_and_tree() {
    let strays = |r: &Path| {
        plant(r, ".contexture/docs/u1/stray.txt", b"stray");
        plant(r, ".contexture/docs/u1/out.md", b"out");
    };
    let (ans, _) = pair(
        "leftovers",
        &strays,
        &["storage.leftovers", "docs"],
        b"",
        &Opts::default(),
    );
    assert_eq!(ans.rc, 0, "{}", s(&ans.stderr));
    assert_eq!(ans.stderr, b"");
    let out = s(&ans.stdout);
    assert!(
        out.contains("\"stray_files\":{\"count\":1,\"bytes\":5}"),
        "{out}"
    );
    assert!(
        out.contains("\"outside_keys\":{\"count\":1,\"bytes\":3}"),
        "{out}"
    );

    let (ans, rd) = pair(
        "sweep-dry",
        &strays,
        &["storage.sweep", "docs", "--dry-run"],
        b"",
        &Opts::default(),
    );
    assert_eq!(ans.rc, 0, "{}", s(&ans.stderr));
    assert!(s(&ans.stdout).contains("\"mode\":\"move\",\"dry_run\":true,\"stamp\":null"));
    assert!(rd.join(".contexture/docs/u1/stray.txt").exists());
    assert!(!rd.join(".contexture/backups").exists());

    let (ans, rd) = pair(
        "sweep-move",
        &strays,
        &["storage.sweep", "docs", "--stamp=s1"],
        b"",
        &Opts::default(),
    );
    assert_eq!(ans.rc, 0, "{}", s(&ans.stderr));
    assert!(s(&ans.stdout).contains("\"mode\":\"move\",\"dry_run\":false,\"stamp\":\"s1\""));
    assert_eq!(
        fs::read(rd.join(".contexture/backups/sweep-s1/docs/root/u1/stray.txt"))
            .expect("moved stray"),
        b"stray"
    );
    assert_eq!(
        fs::read(rd.join(".contexture/backups/sweep-s1/docs/root/u1/out.md")).expect("moved out"),
        b"out"
    );
    assert_eq!(
        fs::read(rd.join(".contexture/docs/u1/state.md")).expect("document stays"),
        b"needle in state\n"
    );

    let (ans, rd) = pair(
        "sweep-delete",
        &strays,
        &["storage.sweep", "docs", "--delete"],
        b"",
        &Opts::default(),
    );
    assert_eq!(ans.rc, 0, "{}", s(&ans.stderr));
    assert!(s(&ans.stdout).contains("\"mode\":\"delete\",\"dry_run\":false,\"stamp\":null"));
    assert!(!rd.join(".contexture/docs/u1/stray.txt").exists());
    assert!(!rd.join(".contexture/backups").exists());
    assert_eq!(
        fs::read(rd.join(".contexture/docs/u1/state.md")).expect("document stays"),
        b"needle in state\n"
    );

    let guards: &[(&[&str], &str, &str)] = &[
        (
            &["storage.sweep"],
            "storage.sweep: error: storage.sweep takes the namespace (ERR_INVALID_ARGUMENT)\n",
            "",
        ),
        (
            &["storage.sweep", "docs", "--bogus"],
            "storage.sweep: error: unknown argument '--bogus' (ERR_INVALID_ARGUMENT)\n",
            "",
        ),
        (
            &["storage.sweep", "docs", "--dry-run", "--dry-run"],
            "storage.sweep: error: the flag '--dry-run' is given twice (ERR_INVALID_ARGUMENT)\n",
            "",
        ),
        (
            &["storage.sweep", "docs", "--stamp=-x"],
            "storage.sweep: error: malformed stamp '-x' (letters, digits, underscore, and dash, not starting with a dash) (ERR_INVALID_ARGUMENT)\n",
            "",
        ),
        (
            &["storage.sweep", "docs", "--prefix=abc"],
            "storage.sweep: error: malformed key prefix 'abc' (ERR_INVALID_ARGUMENT)\n",
            "",
        ),
        (
            &["storage.sweep", "docs", "--prefix=a/", "--loose"],
            "storage.sweep: error: --prefix and --loose name two scopes; give one or neither (ERR_INVALID_ARGUMENT)\n",
            "",
        ),
        (
            &["storage.leftovers"],
            "storage.leftovers: error: storage.leftovers takes the namespace (ERR_INVALID_ARGUMENT)\n",
            "",
        ),
        (
            &["storage.leftovers", "docs", "extra"],
            "storage.leftovers: error: unexpected argument 'extra' (ERR_INVALID_ARGUMENT)\n",
            "",
        ),
    ];
    for (args, line, _) in guards {
        let (ans, _) = pair("sweep-guard", &no_prepare, args, b"", &Opts::default());
        expect_answer(
            &format!("sweep guard {args:?}"),
            &ans,
            1,
            b"",
            line.as_bytes(),
        );
    }
    let in_backups = |r: &Path| {
        module(
            r,
            "docs",
            "root: .contexture/backups/old\nsuffix: .md\nkey: <u>/<path...>\n",
        )
    };
    let (ans, _) = pair(
        "sweep-backups-root",
        &in_backups,
        &["storage.sweep", "docs", "--dry-run"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "sweep root in backups",
        &ans,
        1,
        b"",
        b"storage.sweep: error: a root of namespace 'docs' lies in the drawer's backups folder, so it cannot be swept (ERR_INVALID_ARGUMENT)\n",
    );
    let holds_inner = |r: &Path| {
        module(r, "inner", "root: .contexture/docs/inner\nkey: <id>\n");
    };
    let (ans, _) = pair(
        "sweep-holds-inner",
        &holds_inner,
        &["storage.sweep", "docs", "--dry-run"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "sweep root holds another namespace",
        &ans,
        1,
        b"",
        b"storage.sweep: error: a root of namespace 'docs' holds the storage of namespace 'inner', so it cannot be swept (ERR_INVALID_ARGUMENT)\n",
    );
}

#[test]
fn fallback_notices_answer_same_bytes_through_function_and_shell() {
    let notice = |method: &str| {
        format!("{method}: notice: namespace 'legacy' was read from its deprecated fallback root\n")
    };
    let cases: &[(&[&str], i32, &str, &str, &str)] = &[
        (&["store.get", "legacy", "a/state"], 0, "new a\n", "", ""),
        (
            &["store.get", "legacy", "b/state"],
            0,
            "old b\n",
            "",
            "store.get",
        ),
        (
            &["store.list", "legacy"],
            0,
            "{\"namespace\":\"legacy\",\"keys\":[\"a/state\",\"b/state\"]}\n",
            "",
            "store.list",
        ),
        (
            &["store.list", "legacy", "a/"],
            0,
            "{\"namespace\":\"legacy\",\"keys\":[\"a/state\"]}\n",
            "",
            "",
        ),
        (
            &["store.list", "legacy", "b/"],
            0,
            "{\"namespace\":\"legacy\",\"keys\":[\"b/state\"]}\n",
            "",
            "store.list",
        ),
        (
            &["move-list", "legacy"],
            0,
            "{\"namespace\":\"legacy\",\"keys\":[\"a/state\",\"b/state\"]}\n",
            "",
            "store.list",
        ),
    ];
    for (args, rc, out, err, notice_method) in cases {
        let expected_err = if notice_method.is_empty() {
            String::new()
        } else {
            notice(notice_method)
        };
        let expected_err = err.to_string() + &expected_err;
        let (ans, _) = pair("fallback", &no_prepare, args, b"", &Opts::default());
        expect_answer(
            &format!("fallback {args:?}"),
            &ans,
            *rc,
            out.as_bytes(),
            expected_err.as_bytes(),
        );
    }
    let (ans, _) = pair(
        "fallback-scan",
        &no_prepare,
        &["store.scan", "legacy"],
        b"",
        &Opts::default(),
    );
    assert_eq!(ans.rc, 0, "{}", s(&ans.stderr));
    assert_eq!(s(&ans.stderr), notice("store.scan"));
    let out = s(&ans.stdout);
    assert!(out.contains("\"namespace\":\"legacy\""), "{out}");
    assert!(out.contains("\"key\":\"a/state\""), "{out}");
    assert!(out.contains("\"key\":\"b/state\""), "{out}");
    assert!(out.contains("\"value_b64\":\"bmV3IGEK\""), "{out}");
    assert!(out.contains("\"value_b64\":\"b2xkIGIK\""), "{out}");
}

#[cfg(unix)]
struct FailingWriter;

#[cfg(unix)]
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

#[cfg(unix)]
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

fn shell_closed_stdin(root: &Path, args: &[&str], opts: &Opts) -> ShellResult {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = parity_root().join(format!("write-only-in-{}-{n}", std::process::id()));
    let file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .expect("the write-only input file");
    let mut cmd = resolver_command(root, args, opts);
    cmd.stdin(Stdio::from(file));
    let child = cmd.spawn().expect("the front parity child");
    let out = child.wait_with_output().expect("the child answer");
    let _ = fs::remove_file(&path);
    ShellResult {
        rc: out.status.code().unwrap_or(-1),
        stdout: between(&out.stdout),
        stderr: out.stderr,
    }
}

#[cfg(unix)]
fn direct_with_out(root: &Path, args: &[&str], input: &[u8], out: Sink) -> Answer {
    let a: Vec<Vec<u8>> = args.iter().map(|x| x.as_bytes().to_vec()).collect();
    let pwd = bytes(root);
    let mut cursor = Cursor::new(input.to_vec());
    let fc = FrontCall {
        workspace: Ok(workspace(root)),
        pwd,
        me: me_bytes(root),
        admission: Admission::Module,
        args: &a,
        input: &mut cursor,
        help: false,
        move_token: Vec::new(),
        env_driver: Vec::new(),
        scratch_root: append(&bytes(root), b"/.contexture/tmp"),
        stop: ctx_storage::stop::Stop::none(),
        pid: b"4242".to_vec(),
        start_token: None,
        nonce: Nonce::fixed(1),
        local_time: fixed_time,
        env_paths: env_paths(),
        arm: None,
        driver: None,
        out,
        err: Sink::capture(),
    };
    front_call(fc)
}

#[cfg(unix)]
fn shell_closed_stdout(root: &Path, args: &[&str], opts: &Opts) -> ShellResult {
    let mut cmd = resolver_command(root, args, opts);
    cmd.env("CTX_FRONT_PARITY_CLOSED_STDOUT", "1");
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

#[test]
fn closed_stdin_put_and_batch_answer_same_refusals() {
    let cases: &[(&[&str], i32, &str)] = &[
        (
            &["store.put", "notes", "k3"],
            2,
            "store.put: error: cannot stage the payload (ERR_STORAGE_WRITE)\n",
        ),
        (
            &["store.batch", "notes"],
            2,
            "store.batch: error: cannot stage the payload (ERR_STORAGE_WRITE)\n",
        ),
        (
            &["store.put", "notes", "bad key"],
            1,
            "store.put: error: malformed key 'bad key' (ERR_INVALID_ARGUMENT)\n",
        ),
    ];
    for (args, rc, line) in cases {
        let rd = make_root("closed-in-d", &no_prepare);
        let rs = make_root("closed-in-s", &no_prepare);
        let pwd = bytes(&rd);
        let d = normalize(
            direct_reader(
                Ok(workspace(&rd)),
                &rd,
                &pwd,
                args,
                &mut ClosedRead,
                &Opts::default(),
            ),
            &rd,
        );
        let sh = normalize(
            shell_answer(shell_closed_stdin(&rs, args, &Opts::default())),
            &rs,
        );
        assert_same(&format!("closed stdin {args:?}"), &d, &sh);
        expect_answer(
            &format!("closed stdin {args:?}"),
            &d,
            *rc,
            b"",
            line.as_bytes(),
        );
        assert_eq!(normalized_tree(&rd), normalized_tree(&rs));
        assert!(!rd.join(".contexture/tmp/locks/store-notes.lock").exists());
    }
}

#[cfg(unix)]
#[test]
fn closed_stdout_list_get_and_own_commands_answer_same_refusals() {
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
            "driver-resolver: ERROR: the answer cannot be written (ERR_STORAGE_WRITE)\n",
        ),
        (
            &["resolve"],
            "driver-resolver: ERROR: the answer cannot be written (ERR_STORAGE_WRITE)\n",
        ),
    ];
    for (args, line) in cases {
        let rd = make_root("closed-out-d", &no_prepare);
        let rs = make_root("closed-out-s", &no_prepare);
        let d = normalize(direct_with_out(&rd, args, b"", failing_sink()), &rd);
        let sh = normalize(
            shell_answer(shell_closed_stdout(&rs, args, &Opts::default())),
            &rs,
        );
        assert_same(&format!("closed stdout {args:?}"), &d, &sh);
        expect_answer(
            &format!("closed stdout {args:?}"),
            &d,
            2,
            b"",
            line.as_bytes(),
        );
        assert_eq!(normalized_tree(&rd), normalized_tree(&rs));
    }
}

#[test]
fn format_gate_and_own_commands_under_unreadable_config_answer_same_bytes() {
    let newer = || {
        "driver-resolver: error: this drawer's record.format is 3, written by ctx 9.9.9, newer than this ctx reads (2); update ctx to a version that reads it (ERR_INVALID_TRANSITION)\n".to_string()
    };
    let malformed = || {
        "driver-resolver: error: the workspace configuration at <root>/.contexture/config holds a malformed record.format 'x'; set it to 1 or run ctx init in a fresh workspace (ERR_INVALID_ARGUMENT)\n".to_string()
    };
    let unreadable = || {
        "driver-resolver: error: cannot read the workspace configuration at <root>/.contexture/config; fix its permissions or contents (ERR_STORAGE_READ)\n".to_string()
    };
    let newer_prepare = |r: &Path| {
        fs::write(
            r.join(".contexture/config"),
            "record.format: 3\nrecord.written-by: 9.9.9\n",
        )
        .expect("test setup");
    };
    let malformed_prepare = |r: &Path| {
        fs::write(r.join(".contexture/config"), "record.format: x\n").expect("test setup");
    };
    let unreadable_prepare = |r: &Path| {
        fs::write(r.join(".contexture/config"), b"# \xff a note\n").expect("test setup");
    };
    type FormatCase<'a> = (&'a str, &'a dyn Fn(&Path), i32, String);
    let formats: [FormatCase<'_>; 3] = [
        ("newer", &newer_prepare, 1, newer()),
        ("malformed", &malformed_prepare, 1, malformed()),
        ("unreadable", &unreadable_prepare, 2, unreadable()),
    ];
    for (label, prepare, rc, line) in &formats {
        for args in [
            &["store.get", "notes", "k1"][..],
            &["store.put", "notes", "k3"][..],
            &["record.put", "probe", "a/b"][..],
        ] {
            let (ans, _) = pair("format-refuse", *prepare, args, b"v\n", &Opts::default());
            expect_answer(
                &format!("format {label} {args:?}"),
                &ans,
                *rc,
                b"",
                line.as_bytes(),
            );
        }
    }

    let (ans, _) = pair(
        "format-newer-move-list",
        &newer_prepare,
        &["move-list", "notes"],
        b"",
        &Opts::default(),
    );
    expect_answer(
        "move-list skips format gate under newer",
        &ans,
        0,
        b"{\"namespace\":\"notes\",\"keys\":[\"k1\",\"k2\"]}\n",
        b"",
    );

    let root_probe = make_root("format-probe", &no_prepare);
    let norm = |a: Answer, r: &Path| normalize(a, r).stdout;
    let driver_line = norm(
        Answer {
            rc: 0,
            stdout: append(
                &append(
                    &bytes(&root_probe),
                    format!(
                        "/.contexture/storage/drivers/posix/driver{}\n",
                        std::env::consts::EXE_SUFFIX
                    )
                    .as_bytes(),
                ),
                b"",
            ),
            stderr: Vec::new(),
        },
        &root_probe,
    );
    let _ = fs::remove_dir_all(&root_probe);
    let own_cases: &[(&[&str], i32, Vec<u8>, &str)] = &[
        (&["resolve"], 0, driver_line.clone(), ""),
        (&["capability"], 0, POSIX_CARD.as_bytes().to_vec(), ""),
        (&["modes"], 0, EXACT_MODES.as_bytes().to_vec(), ""),
        (
            &["check"],
            0,
            append(b"OK: storage driver 'posix' verified at ", &driver_line),
            "",
        ),
        (&["has", "store"], 0, Vec::new(), ""),
        (&["has", "store.changelog"], 1, Vec::new(), ""),
        (&["require", "store"], 0, Vec::new(), ""),
        (
            &["require", "store.changelog"],
            2,
            Vec::new(),
            "driver-resolver: ERROR: driver 'posix' lacks capability: store.changelog (ERR_CAPABILITY_UNSUPPORTED)\n",
        ),
        (&["move-state"], 0, b"free\n".to_vec(), ""),
        (
            &["move-list", "notes"],
            0,
            b"{\"namespace\":\"notes\",\"keys\":[\"k1\",\"k2\"]}\n".to_vec(),
            "",
        ),
    ];
    for (args, rc, out, err) in own_cases {
        let (ans, _) = pair(
            "format-own",
            &unreadable_prepare,
            args,
            b"",
            &Opts::default(),
        );
        expect_answer(
            &format!("own under unreadable {args:?}"),
            &ans,
            *rc,
            out,
            err.as_bytes(),
        );
    }
    let one_put = |r: &Path| {
        fs::write(r.join(".contexture/config"), "record.format: 1\n").expect("test setup");
    };
    let (ans, rd) = pair(
        "format-one-put",
        &one_put,
        &["store.put", "notes", "k3"],
        b"one\n",
        &Opts::default(),
    );
    expect_answer(
        "format one put",
        &ans,
        0,
        b"{\"namespace\":\"notes\",\"key\":\"k3\"}\n",
        b"",
    );
    assert_eq!(
        fs::read(rd.join(".contexture/notes/k3")).expect("k3"),
        b"one\n"
    );
    let (ans, _) = pair(
        "format-one-get",
        &one_put,
        &["store.get", "notes", "k1"],
        b"",
        &Opts::default(),
    );
    expect_answer("format one get", &ans, 0, b"one\n", b"");

    let rd = make_root("format-reread-d", &no_prepare);
    let rs = make_root("format-reread-s", &no_prepare);
    let d1 = normalize(
        direct(&rd, &["store.get", "notes", "k1"], b"", &Opts::default()),
        &rd,
    );
    let s1 = normalize(
        shell_answer(shell(
            &rs,
            &["store.get", "notes", "k1"],
            b"",
            &Opts::default(),
        )),
        &rs,
    );
    assert_same("format reread first", &d1, &s1);
    expect_answer("format reread first", &d1, 0, b"one\n", b"");
    for root in [&rd, &rs] {
        fs::write(
            root.join(".contexture/config"),
            "record.format: 3\nrecord.written-by: 9.9.9\n",
        )
        .expect("test setup");
    }
    let d2 = normalize(
        direct(&rd, &["store.get", "notes", "k1"], b"", &Opts::default()),
        &rd,
    );
    let s2 = normalize(
        shell_answer(shell(
            &rs,
            &["store.get", "notes", "k1"],
            b"",
            &Opts::default(),
        )),
        &rs,
    );
    assert_same("format reread second", &d2, &s2);
    expect_answer("format reread second", &d2, 1, b"", newer().as_bytes());
}

fn staged_entries(root: &Path) -> Vec<String> {
    fs::read_dir(root.join(".contexture/tmp"))
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with("store-gate."))
                .collect()
        })
        .unwrap_or_default()
}

struct MarkerOnRead<'a> {
    root: &'a Path,
    pid: &'a str,
    sent: bool,
}

impl Read for MarkerOnRead<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.sent {
            return Ok(0);
        }
        marker(self.root, self.pid, "other", "posix");
        self.sent = true;
        let data = b"late\n";
        buf[..data.len()].copy_from_slice(data);
        Ok(data.len())
    }
}

fn shell_late_writer(root: &Path, args: &[&str], opts: &Opts, pid: &str) -> ShellResult {
    let mut cmd = resolver_command(root, args, opts);
    let mut child = cmd.spawn().expect("the late writer child");
    let mut stdin = child.stdin.take().expect("the child stdin pipe");
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut seen = false;
    while Instant::now() < deadline {
        if !staged_entries(root).is_empty() {
            seen = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    if !seen {
        let _ = child.kill();
        let _ = child.wait();
        panic!("the late writer never staged its payload");
    }
    marker(root, pid, "other", "posix");
    let _ = stdin.write_all(b"late\n");
    drop(stdin);
    let out = child.wait_with_output().expect("the late writer answer");
    ShellResult {
        rc: out.status.code().unwrap_or(-1),
        stdout: between(&out.stdout),
        stderr: out.stderr,
    }
}

#[test]
fn freeze_override_help_and_late_writer_answer_same_bytes() {
    let live = std::process::id().to_string();
    let dead = "4294967295";
    let freeze_write = "store.put: error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n";
    let freeze_batch = "store.batch: error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n";
    let json_key = |ns: &str, key: &str| format!("{{\"namespace\":\"{ns}\",\"key\":\"{key}\"}}\n");

    let (ans, _) = pair(
        "freeze-read",
        &|r| marker(r, &live, "other", "posix"),
        &["store.get", "notes", "k1"],
        b"",
        &Opts::default(),
    );
    expect_answer("read under live holder", &ans, 0, b"one\n", b"");

    let (ans, rd) = pair(
        "freeze-write",
        &|r| marker(r, &live, "other", "posix"),
        &["store.put", "notes", "k3"],
        b"payload\n",
        &Opts::default(),
    );
    expect_answer("frozen write", &ans, 2, b"", freeze_write.as_bytes());
    assert!(!rd.join(".contexture/notes/k3").exists());
    assert!(staged_entries(&rd).is_empty());

    let (ans, rd) = pair(
        "freeze-dead",
        &|r| marker(r, dead, "other", "posix"),
        &["store.put", "notes", "k3"],
        b"dead-passes\n",
        &Opts::default(),
    );
    expect_answer(
        "dead holder passes",
        &ans,
        0,
        json_key("notes", "k3").as_bytes(),
        b"",
    );
    assert_eq!(
        fs::read(rd.join(".contexture/notes/k3")).expect("k3"),
        b"dead-passes\n"
    );

    let token = opts_move_token(&live);
    let (ans, rd) = pair(
        "freeze-own",
        &|r| marker(r, &live, "posix", "other"),
        &["store.put", "notes", "t"],
        b"token\n",
        &token,
    );
    expect_answer(
        "holder write",
        &ans,
        0,
        json_key("notes", "t").as_bytes(),
        b"",
    );
    assert_eq!(
        fs::read(rd.join(".contexture/notes/t")).expect("t"),
        b"token\n"
    );

    let wrong = opts_move_token("1");
    let (ans, _) = pair(
        "freeze-wrong-token",
        &|r| marker(r, &live, "posix", "other"),
        &["store.put", "notes", "w"],
        b"wrong\n",
        &wrong,
    );
    expect_answer("wrong token", &ans, 2, b"", freeze_write.as_bytes());

    let (ans, _) = pair(
        "freeze-wrong-target",
        &|r| marker(r, &live, "posix", "other"),
        &["--driver=other", "store.put", "notes", "x"],
        b"wrong\n",
        &token,
    );
    expect_answer("wrong target", &ans, 2, b"", freeze_write.as_bytes());

    let (ans, rd) = pair(
        "freeze-batch-delete",
        &|r| marker(r, &live, "other", "posix"),
        &["store.batch", "notes"],
        b"action=delete\nkey=k2\n",
        &token,
    );
    expect_answer(
        "holder delete batch",
        &ans,
        0,
        b"{\"namespace\":\"notes\",\"actions\":1}\n",
        b"",
    );
    assert!(!rd.join(".contexture/notes/k2").exists());

    let (ans, rd) = pair(
        "freeze-batch-put",
        &|r| marker(r, &live, "other", "posix"),
        &["store.batch", "notes"],
        b"action=put\nkey=z\nvalue_b64=YQ==\n",
        &token,
    );
    expect_answer("holder put batch", &ans, 2, b"", freeze_batch.as_bytes());
    assert!(!rd.join(".contexture/notes/z").exists());
    assert!(staged_entries(&rd).is_empty());

    let (ans, _) = pair(
        "freeze-help",
        &|r| marker(r, &live, "other", "posix"),
        &["store.put", "notes", "z"],
        b"v\n",
        &opts_help(),
    );
    expect_answer(
        "help precedes freeze",
        &ans,
        1,
        b"",
        b"driver-resolver: ERROR: store.put refused in help mode: help writes nothing (ERR_INVALID_ARGUMENT)\n",
    );

    let help_methods: &[&[&str]] = &[
        &["store.put", "notes", "k3"],
        &["store.delete", "notes", "k1"],
        &["store.cond", "notes", "put", "k1", "absent"],
        &["store.batch", "notes"],
        &["store.promote", "notes", "a/"],
        &["storage.sweep", "notes", "--dry-run"],
        &["record.put", "probe", "a/b"],
        &["record.delete", "probe", "a/b"],
        &["record.batch", "probe"],
    ];
    for args in help_methods {
        let method = args[0];
        let line = format!(
            "driver-resolver: ERROR: {method} refused in help mode: help writes nothing (ERR_INVALID_ARGUMENT)\n"
        );
        let (ans, _) = pair("help-mode", &no_prepare, args, b"", &opts_help());
        expect_answer(
            &format!("help mode {method}"),
            &ans,
            1,
            b"",
            line.as_bytes(),
        );
    }

    let config_posix = |r: &Path| {
        fs::write(
            r.join(".contexture/config"),
            "record.format: 2\nstorage.driver: posix\n",
        )
        .expect("test setup");
    };
    let override_line = "store.put: error: the driver override 'rec' reads only; writes go through the configured driver 'posix' (ERR_INVALID_ARGUMENT)\n";
    let (ans, _) = pair(
        "override-env-write",
        &config_posix,
        &["store.put", "notes", "k1"],
        b"x\n",
        &opts_env_driver("rec"),
    );
    expect_answer("override env write", &ans, 1, b"", override_line.as_bytes());
    let (ans, _) = pair(
        "override-cli-write",
        &config_posix,
        &["--driver=rec", "store.put", "notes", "k1"],
        b"x\n",
        &Opts::default(),
    );
    expect_answer("override cli write", &ans, 1, b"", override_line.as_bytes());
    let (ans, _) = pair(
        "override-read",
        &config_posix,
        &["store.get", "notes", "k1"],
        b"",
        &opts_env_driver("posix"),
    );
    expect_answer("override read allowed", &ans, 0, b"one\n", b"");
    let (ans, rd) = pair(
        "override-match-put",
        &config_posix,
        &["store.put", "notes", "k3"],
        b"ok\n",
        &opts_env_driver("posix"),
    );
    expect_answer(
        "override matches configured",
        &ans,
        0,
        json_key("notes", "k3").as_bytes(),
        b"",
    );
    assert_eq!(
        fs::read(rd.join(".contexture/notes/k3")).expect("k3"),
        b"ok\n"
    );

    let (ans, _) = pair(
        "freeze-before-override",
        &|r| {
            config_posix(r);
            marker(r, &live, "other", "posix");
        },
        &["store.put", "notes", "z"],
        b"v\n",
        &opts_env_driver("rec"),
    );
    expect_answer(
        "freeze precedes override",
        &ans,
        2,
        b"",
        freeze_write.as_bytes(),
    );
    let (ans, _) = pair(
        "freeze-before-key",
        &|r| marker(r, &live, "other", "posix"),
        &["store.put", "notes", "bad key"],
        b"v\n",
        &Opts::default(),
    );
    expect_answer(
        "freeze precedes key gate",
        &ans,
        2,
        b"",
        freeze_write.as_bytes(),
    );
    let (ans, _) = pair(
        "override-before-key",
        &config_posix,
        &["store.put", "notes", "bad key"],
        b"v\n",
        &opts_env_driver("rec"),
    );
    expect_answer(
        "override precedes key gate",
        &ans,
        1,
        b"",
        override_line.as_bytes(),
    );

    let rd = make_root("override-fresh-d", &config_posix);
    let rs = make_root("override-fresh-s", &config_posix);
    let d1 = normalize(
        direct(
            &rd,
            &["--driver=posix", "store.put", "notes", "a"],
            b"first\n",
            &Opts::default(),
        ),
        &rd,
    );
    let s1 = normalize(
        shell_answer(shell(
            &rs,
            &["--driver=posix", "store.put", "notes", "a"],
            b"first\n",
            &Opts::default(),
        )),
        &rs,
    );
    assert_same("override fresh first", &d1, &s1);
    assert_eq!(d1.rc, 0, "{}", s(&d1.stderr));
    for root in [&rd, &rs] {
        fs::write(
            root.join(".contexture/config"),
            "record.format: 2\nstorage.driver: ghost\n",
        )
        .expect("test setup");
    }
    let pwd = bytes(&rd);
    let d2 = normalize(
        direct_reader(
            Ok(workspace(&rd)),
            &rd,
            &pwd,
            &["--driver=posix", "store.put", "notes", "b"],
            &mut ClosedRead,
            &Opts::default(),
        ),
        &rd,
    );
    let s2 = normalize(
        shell_answer(shell(
            &rs,
            &["--driver=posix", "store.put", "notes", "b"],
            b"second\n",
            &Opts::default(),
        )),
        &rs,
    );
    assert_same("override fresh second", &d2, &s2);
    expect_answer(
        "override compares fresh configuration",
        &d2,
        1,
        b"",
        b"store.put: error: the driver override 'posix' reads only; writes go through the configured driver 'ghost' (ERR_INVALID_ARGUMENT)\n",
    );
    assert!(!rd.join(".contexture/notes/b").exists());

    let rd = make_root("late-d", &no_prepare);
    let rs = make_root("late-s", &no_prepare);
    let pwd = bytes(&rd);
    let mut late = MarkerOnRead {
        root: &rd,
        pid: &live,
        sent: false,
    };
    let d = normalize(
        direct_reader(
            Ok(workspace(&rd)),
            &rd,
            &pwd,
            &["store.put", "notes", "late"],
            &mut late,
            &Opts::default(),
        ),
        &rd,
    );
    let sh = normalize(
        shell_answer(shell_late_writer(
            &rs,
            &["store.put", "notes", "late"],
            &Opts::default(),
            &live,
        )),
        &rs,
    );
    assert_same("late writer", &d, &sh);
    expect_answer("late writer", &d, 2, b"", freeze_write.as_bytes());
    assert!(!rd.join(".contexture/notes/late").exists());
    assert!(!rs.join(".contexture/notes/late").exists());
    assert!(staged_entries(&rd).is_empty());
    assert!(staged_entries(&rs).is_empty());
    assert_eq!(normalized_tree(&rd), normalized_tree(&rs));
}

fn empty_dir(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = parity_root().join(format!("{label}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("tmp")).expect("the empty scratch dir");
    dir
}

#[test]
fn no_drawer_refusal_answers_same_bytes_through_function_and_shell() {
    let ceiling = parity_root();
    let dir = empty_dir("no-drawer");
    let pwd = bytes(&dir);
    let before = tree_snapshot(&dir);
    let cases: &[(&[&str], &[u8])] = &[
        (&["store.list", "notes"], b""),
        (&["store.get", "notes", "k1"], b""),
        (
            &["store.batch", "notes"],
            b"action=put\nkey=a\nvalue_b64=YQ==\naction=delete\nkey=b\n",
        ),
        (&["capability"], b""),
        (&["bogus.method", "notes"], b""),
        (&["resolve"], b""),
    ];
    for (args, input) in cases {
        let sh = shell(&dir, args, input, &Opts::default());
        let mut cursor = Cursor::new(input.to_vec());
        let d = direct_reader(
            Err(LookupError::NoDrawer {
                cwd: pwd.clone(),
                ceilings: vec![bytes(&ceiling)],
            }),
            &dir,
            &pwd,
            args,
            &mut cursor,
            &Opts::default(),
        );
        assert_same(&format!("no drawer {args:?}"), &d, &shell_answer(sh));
        let line = append(
            &append(
                &append(b"driver-resolver: error: no drawer found from ", &pwd),
                b" up to ",
            ),
            &append(
                &bytes(&ceiling),
                b"; run ctx init to set up a workspace (ERR_ENTITY_NOT_FOUND)\n",
            ),
        );
        expect_answer(&format!("no drawer {args:?}"), &d, 1, b"", &line);
        assert_eq!(
            tree_snapshot(&dir),
            before,
            "no drawer leaves the tree unchanged"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

fn store_data_command(root: &Path, args: &[&str], given_ws: bool) -> Command {
    let exe = std::env::current_exe().expect("test executable");
    let mut cmd = Command::new(exe);
    cmd.args(["--exact", "front_parity_child", "--quiet", "--nocapture"])
        .current_dir(root)
        .env("CTX_FRONT_PARITY_TOOL", "store-data")
        .env("CTX_FRONT_PARITY_ARGS", args.join("\n"))
        .env("PWD", root)
        .env("TMPDIR", root.join(".contexture/tmp"))
        .env("USER", "parity")
        .env("CTX_CEILING_DIRECTORIES", parity_root())
        .env_remove("CTX_DIR")
        .env_remove("CTX_ROOT")
        .env_remove("CTX_STORE_WORKSPACE")
        .env_remove("CTX_STORAGE_DRIVER")
        .env_remove("CTX_HELP")
        .env_remove("CTX_STORAGE_MOVE")
        .env_remove("CTX_BATCH_TEST_STOP")
        .env_remove("CTX_FRONT_PARITY_CLOSED_STDOUT")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if given_ws {
        cmd.env("CTX_STORE_WORKSPACE", root);
    }
    cmd
}

fn shell_store_data(root: &Path, args: &[&str], given_ws: bool) -> ShellResult {
    let mut cmd = store_data_command(root, args, given_ws);
    let child = cmd.spawn().expect("the store-data parity child");
    let out = child.wait_with_output().expect("the store-data answer");
    ShellResult {
        rc: out.status.code().unwrap_or(-1),
        stdout: between(&out.stdout),
        stderr: out.stderr,
    }
}

fn store_data_direct(root: &Path, args: &[&[u8]], given_ws: bool) -> Answer {
    let r = bytes(root);
    let ws = if given_ws { Some(r.as_slice()) } else { None };
    ctx_storage::store_data::answer(ws, &r, args)
}

fn store_data_pair(
    label: &str,
    prepare: &dyn Fn(&Path),
    args: &[&[u8]],
    shell_args: &[&str],
    given_ws: bool,
) -> (Answer, PathBuf) {
    let rd = make_root(&format!("{label}-d"), prepare);
    let rs = make_root(&format!("{label}-s"), prepare);
    let d = normalize(store_data_direct(&rd, args, given_ws), &rd);
    let sh = normalize(
        shell_answer(shell_store_data(&rs, shell_args, given_ws)),
        &rs,
    );
    assert_same(&format!("store-data {label}"), &d, &sh);
    assert_eq!(normalized_tree(&rd), normalized_tree(&rs), "tree {label}");
    (d, rd)
}

#[test]
fn store_data_reader_answers_same_bytes_through_value_and_shell() {
    let (ans, rd) = store_data_pair("list", &no_prepare, &[b"--list"], &["--list"], true);
    expect_answer(
        "store-data --list",
        &ans,
        0,
        b"docs\t.contexture/docs\nextra\t.contexture/extra\nlegacy\t.contexture/new-root\t.contexture/old-root\nnotes\t.contexture/notes\npair\t.contexture/pair\t.contexture/pair_old\nprobe\t.contexture/probe\nsearchdoc\t.contexture/searchdoc\n",
        b"",
    );
    let rd_b = bytes(&rd);
    assert_eq!(
        ctx_storage::store_data::list(&rd_b),
        Answer {
            rc: 0,
            stdout: ans.stdout.clone(),
            stderr: Vec::new(),
        }
    );
    let (ans, rs) = store_data_pair(
        "retained",
        &no_prepare,
        &[b"--retained"],
        &["--retained"],
        true,
    );
    assert_eq!(ans.rc, 0, "{}", s(&ans.stderr));
    let rs_b = bytes(&rs);
    assert_eq!(ctx_storage::store_data::retained(&rs_b), ans);

    let (ans, _) = store_data_pair("docs", &no_prepare, &[b"docs"], &["docs"], true);
    assert_eq!(ans.rc, 0, "{}", s(&ans.stderr));
    assert_eq!(ans.stderr, b"");
    let out = s(&ans.stdout);
    assert!(
        out.starts_with("docs\n.contexture/docs\n.md\n<u>/<path...>\n"),
        "{out}"
    );
    assert!(
        out.contains("<root>/.contexture/modules/docs/data\n"),
        "{out}"
    );
    assert!(out.contains("documents\n"), "{out}");

    let (ans, _) = store_data_pair(
        "fallback",
        &no_prepare,
        &[b"legacy", b"--with-fallback"],
        &["legacy", "--with-fallback"],
        true,
    );
    assert_eq!(ans.rc, 0, "{}", s(&ans.stderr));
    let out = s(&ans.stdout);
    assert!(out.contains("\n.contexture/old-root\n"), "{out}");

    let (ans, _) = store_data_pair("walk", &no_prepare, &[b"docs"], &["docs"], false);
    assert_eq!(ans.rc, 0, "{}", s(&ans.stderr));
    assert_eq!(ans.stderr, b"");

    let bad_prepare = |r: &Path| module(r, "bad", "namespace: bad\nkey: <a>\n");
    let (ans, _) = store_data_pair("malformed", &bad_prepare, &[b"bad"], &["bad"], true);
    expect_answer(
        "store-data malformed",
        &ans,
        1,
        b"",
        b"store-data: unknown field 'namespace' in the data file: the namespace is the module folder's name, so remove the namespace line\n",
    );
    let (ans, _) = store_data_pair("undeclared", &no_prepare, &[b"nosuch"], &["nosuch"], true);
    expect_answer(
        "store-data undeclared",
        &ans,
        3,
        b"",
        b"store-data: namespace 'nosuch' is declared by no module data file\n",
    );
    let (ans, _) = store_data_pair(
        "unexpected",
        &no_prepare,
        &[b"--list", b"extra"],
        &["--list", "extra"],
        true,
    );
    expect_answer(
        "store-data unexpected argument",
        &ans,
        1,
        b"",
        b"store-data: unexpected argument 'extra' (store-data --list takes no argument)\n",
    );
    let no_drawer = |r: &Path| {
        fs::remove_dir_all(r.join(".contexture")).expect("test setup");
    };
    let (ans, _) = store_data_pair("no-drawer", &no_drawer, &[b"notes"], &["notes"], true);
    expect_answer(
        "store-data no drawer",
        &ans,
        2,
        b"",
        b"store-data: no module drawer at the workspace root\n",
    );
}

#[cfg(unix)]
#[test]
fn store_data_closed_stdout_answers_same_refusal() {
    for (label, args_u8, args_str, expected_rc, expected_err) in [
        (
            "docs",
            &[b"docs".as_slice()][..],
            &["docs"][..],
            2,
            b"store-data: the answer cannot be written\n".as_slice(),
        ),
        (
            "list",
            &[b"--list".as_slice()][..],
            &["--list"][..],
            2,
            b"store-data: the answer cannot be written\n".as_slice(),
        ),
        (
            "undeclared",
            &[b"nosuch".as_slice()][..],
            &["nosuch"][..],
            3,
            b"store-data: namespace 'nosuch' is declared by no module data file\n".as_slice(),
        ),
    ] {
        let rd = make_root(&format!("sd-closed-d-{label}"), &no_prepare);
        let rs = make_root(&format!("sd-closed-s-{label}"), &no_prepare);
        let r = bytes(&rd);
        let ans = ctx_storage::store_data::answer(Some(&r), &r, args_u8);
        let mut errbuf = Vec::new();
        let rc = ctx_storage::store_data::present(
            ans,
            Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "closed",
            )),
            &mut errbuf,
        );
        let d = normalize(
            Answer {
                rc,
                stdout: Vec::new(),
                stderr: errbuf,
            },
            &rd,
        );
        let mut cmd = store_data_command(&rs, args_str, true);
        cmd.env("CTX_FRONT_PARITY_CLOSED_STDOUT", "1");
        let child = cmd.spawn().expect("the closed stdout store-data child");
        let out = child
            .wait_with_output()
            .expect("the store-data closed answer");
        let sh = normalize(
            Answer {
                rc: out.status.code().unwrap_or(-1),
                stdout: between(&out.stdout),
                stderr: out.stderr,
            },
            &rs,
        );
        assert_same(&format!("store-data closed stdout {label}"), &d, &sh);
        expect_answer(
            &format!("store-data closed stdout {label}"),
            &d,
            expected_rc,
            b"",
            expected_err,
        );
        assert_eq!(normalized_tree(&rd), normalized_tree(&rs));
    }
}

fn run_counter_direct(
    root: &Path,
    args: &[&str],
    input: &[u8],
    log: &Path,
    trace: &Path,
    nodrawer: bool,
    ceiling: &Path,
) -> i32 {
    let exe = std::env::current_exe().expect("test executable");
    let mut cmd = Command::new(exe);
    cmd.args(["--exact", "front_parity_child", "--quiet", "--nocapture"])
        .current_dir(root)
        .env("CTX_FRONT_PARITY_TOOL", "direct")
        .env("CTX_FRONT_PARITY_ROOT", root)
        .env("CTX_FRONT_PARITY_ARGS", args.join("\n"))
        .env("PWD", root)
        .env(
            "TMPDIR",
            if nodrawer {
                root.join("tmp")
            } else {
                root.join(".contexture/tmp")
            },
        )
        .env("USER", "parity")
        .env("CTX_TEST_STORAGE_LOG", log)
        .env("CTX_TEST_STORAGE_TRACE", trace)
        .env_remove("CTX_DIR")
        .env_remove("CTX_ROOT")
        .env_remove("CTX_STORE_WORKSPACE")
        .env_remove("CTX_STORAGE_DRIVER")
        .env_remove("CTX_HELP")
        .env_remove("CTX_STORAGE_MOVE")
        .env_remove("CTX_BATCH_TEST_STOP")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if nodrawer {
        cmd.env("CTX_FRONT_PARITY_NODRAWER", "1")
            .env("CTX_FRONT_PARITY_PWD", root)
            .env("CTX_FRONT_PARITY_CEILING", ceiling);
    }
    let mut child = cmd.spawn().expect("the direct counter child");
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input);
    }
    let out = child.wait_with_output().expect("the direct counter answer");
    out.status.code().unwrap_or(-1)
}

fn run_counter_shell(root: &Path, args: &[&str], input: &[u8], log: &Path, trace: &Path) -> i32 {
    let mut cmd = resolver_command(root, args, &Opts::default());
    cmd.env("CTX_TEST_STORAGE_LOG", log)
        .env("CTX_TEST_STORAGE_TRACE", trace);
    let mut child = cmd.spawn().expect("the shell counter child");
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input);
    }
    let out = child.wait_with_output().expect("the shell counter answer");
    out.status.code().unwrap_or(-1)
}

#[test]
fn counter_logs_once_per_storage_call_through_direct_and_shell() {
    let ceiling = parity_root();
    let batch3 = b"action=put\nkey=k3\nvalue_b64=YQ==\naction=delete\nkey=k2\naction=put\nkey=k4\nvalue_b64=Yg==\n";
    let batch2 = b"action=put\nkey=a\nvalue_b64=YQ==\naction=delete\nkey=b\n";
    type CounterCase<'a> = (&'a str, &'a [&'a str], &'a [u8], bool, &'a str, &'a str);
    let cases: &[CounterCase<'_>] = &[
        (
            "get",
            &["store.get", "notes", "k1"],
            b"",
            false,
            "store.get\n",
            "{\"op\":\"store.get\",\"args\":[\"notes\",\"k1\"]}\n",
        ),
        (
            "batch",
            &["store.batch", "notes"],
            batch3,
            false,
            "store.batch 3\n",
            "{\"op\":\"store.batch\",\"args\":[\"notes\"],\"writes\":3}\n",
        ),
        (
            "no-drawer",
            &["store.batch", "notes"],
            batch2,
            true,
            "store.batch 2\n",
            "{\"op\":\"store.batch\",\"args\":[\"notes\"],\"writes\":2}\n",
        ),
        (
            "flag-op",
            &["--driver=fixture"],
            b"",
            false,
            "--driver=fixture\n",
            "{\"op\":\"--driver=fixture\",\"args\":[]}\n",
        ),
    ];
    for (label, args, input, nodrawer, expected_log, expected_trace) in cases {
        let (rd, rs) = if *nodrawer {
            (empty_dir("cnt-d"), empty_dir("cnt-s"))
        } else {
            (
                make_root("cnt-d", &no_prepare),
                make_root("cnt-s", &no_prepare),
            )
        };
        let logs = empty_dir(&format!("cnt-logs-{label}"));
        let log_d = logs.join("storage-d.log");
        let trace_d = logs.join("trace-d.jsonl");
        let log_s = logs.join("storage-s.log");
        let trace_s = logs.join("trace-s.jsonl");
        let rc_d = run_counter_direct(&rd, args, input, &log_d, &trace_d, *nodrawer, &ceiling);
        let rc_s = run_counter_shell(&rs, args, input, &log_s, &trace_s);
        assert_eq!(rc_d, rc_s, "counter rc {label}");
        assert_eq!(
            s(&fs::read(&log_d).expect("direct log")),
            *expected_log,
            "direct log {label}"
        );
        assert_eq!(
            s(&fs::read(&log_s).expect("shell log")),
            *expected_log,
            "shell log {label}"
        );
        assert_eq!(
            s(&fs::read(&trace_d).expect("direct trace")),
            *expected_trace,
            "direct trace {label}"
        );
        assert_eq!(
            s(&fs::read(&trace_s).expect("shell trace")),
            *expected_trace,
            "shell trace {label}"
        );
    }
}

#[cfg(unix)]
mod extension_child {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const OTHER_CARD: &str = r#"{"driver":"other","version":"6.0.0","contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"exact mode"},{"name":"hybrid","description":"a staged mode"}],"optional":["store","store.promote","store.cond"]}"#;
    const OTHER_SCRIPT: &str = r#"#!/bin/sh
case "$1" in
  capability)
    printf 'cap\n' >> 'ROOT/cap.log'
    printf '%s\n' 'CARD'
    ;;
  store.get) printf 'from-other:%s\n' "$3" ;;
  store.put) cat > 'ROOT/put.seen'; printf 'put-ok\n' ;;
  store.list) printf '{"namespace":"%s","keys":["_decl/x","_trace/a/b","a","a/b","bad key","b"]}\n' "$2" ;;
  store.scan)
    case "$2" in
      probe) printf '%s\n' '{"namespace":"probe","items":[{"key":"_decl/x","value_b64":"eA=="},{"key":"a/b","value_b64":"YQ=="},{"key":"a/c","value_b64":"bmVlZGxlIGxpbmUK"},{"key":"bad key","value_b64":"Yg=="}]}' ;;
      docs) printf '%s\n' '{"namespace":"docs","items":[{"key":"u1/state","value_b64":"bmVlZGxlIGluIHN0YXRlCg=="},{"key":"u1/other","value_b64":"bmVlZGxlIGluIG90aGVyCg=="}]}' ;;
    esac
    ;;
  store.search) cat > 'ROOT/search.seen'; printf '{"namespace":"%s","query":"needle","mode":"hybrid","total_matches":0,"results":[]}\n' "$2" ;;
  store.delete) printf 'out-line\n'; printf 'err-line\n' >&2; exit 3 ;;
  *) printf 'other:%s\n' "$1" ;;
esac
"#;

    fn write_driver(root: &Path, name: &str, body: &str) -> PathBuf {
        let dir = root
            .join(".contexture/extensions/storage/drivers")
            .join(name);
        fs::create_dir_all(&dir).expect("driver folder");
        let path = dir.join("driver");
        fs::write(&path, body).expect("driver script");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("driver mode");
        path
    }

    fn set_config(root: &Path, text: &str) {
        let p = root.join(".contexture/config");
        fs::write(&p, text).expect("config");
        set_mtime(&p, past());
    }

    fn stage_other(root: &Path) -> PathBuf {
        let body = OTHER_SCRIPT
            .replace("ROOT", &root.to_string_lossy())
            .replace("CARD", OTHER_CARD);
        let driver = write_driver(root, "other", &body);
        set_mtime(&driver, past());
        driver
    }

    fn prepare_other(root: &Path) {
        stage_other(root);
        set_config(root, "record.format: 2\nstorage.driver: other\n");
    }

    fn cap_calls(root: &Path) -> usize {
        fs::read_to_string(root.join("cap.log"))
            .map(|t| t.lines().count())
            .unwrap_or(0)
    }

    #[test]
    fn extension_child_operations_answer_same_bytes_through_function_and_shell() {
        let (ans, rd) = pair(
            "child-capability",
            &prepare_other,
            &["capability"],
            b"",
            &Opts::default(),
        );
        let card = format!("{OTHER_CARD}\n");
        expect_answer("child capability", &ans, 0, card.as_bytes(), b"");
        assert_eq!(cap_calls(&rd), 1);

        let check_line = "OK: storage driver 'other' verified at <root>/.contexture/extensions/storage/drivers/other/driver\n";
        let (ans, _) = pair(
            "child-check",
            &prepare_other,
            &["check"],
            b"",
            &Opts::default(),
        );
        expect_answer("child check", &ans, 0, check_line.as_bytes(), b"");

        let (ans, _) = pair(
            "child-get",
            &prepare_other,
            &["store.get", "probe", "a/b"],
            b"",
            &Opts::default(),
        );
        expect_answer("child get", &ans, 0, b"from-other:a/b\n", b"");

        let (ans, rd) = pair(
            "child-put",
            &prepare_other,
            &["store.put", "probe", "a/b"],
            b"child-payload\n",
            &Opts::default(),
        );
        expect_answer("child put", &ans, 0, b"put-ok\n", b"");
        assert_eq!(
            fs::read(rd.join("put.seen")).expect("the child read its stdin pipe"),
            b"child-payload\n"
        );

        let (ans, _) = pair(
            "child-list",
            &prepare_other,
            &["store.list", "notes"],
            b"",
            &Opts::default(),
        );
        expect_answer(
            "child list strict",
            &ans,
            0,
            b"{\"namespace\":\"notes\",\"keys\":[\"a\",\"b\"]}\n",
            b"",
        );
        let (ans, _) = pair(
            "child-record-list",
            &prepare_other,
            &["record.list", "probe"],
            b"",
            &Opts::default(),
        );
        expect_answer(
            "child record list",
            &ans,
            0,
            b"{\"namespace\":\"probe\",\"keys\":[\"_decl/x\",\"_trace/a/b\",\"a/b\"]}\n",
            b"",
        );

        let (ans, _) = pair(
            "child-scan",
            &prepare_other,
            &["store.scan", "probe"],
            b"",
            &Opts::default(),
        );
        expect_answer(
            "child scan",
            &ans,
            0,
            b"{\"namespace\":\"probe\",\"items\":[{\"key\":\"a/b\",\"value_b64\":\"YQ==\"},{\"key\":\"a/c\",\"value_b64\":\"bmVlZGxlIGxpbmUK\"}]}\n",
            b"",
        );

        let (ans, _) = pair(
            "child-search-exact",
            &prepare_other,
            &["store.search", "docs", "exact", "20"],
            b"query=needle\n",
            &Opts::default(),
        );
        assert_eq!(ans.rc, 0, "{}", s(&ans.stderr));
        assert_eq!(ans.stderr, b"");
        let out = s(&ans.stdout);
        assert!(
            out.starts_with("{\"namespace\":\"docs\",\"query\":\"needle\",\"mode\":\"exact\""),
            "{out}"
        );
        assert!(out.contains("\"key\":\"u1/state\""), "{out}");

        let raw = b"query=needle\nextra\n";
        let (ans, rd) = pair(
            "child-search-hybrid",
            &prepare_other,
            &["store.search", "notes", "hybrid", "5"],
            raw,
            &Opts::default(),
        );
        expect_answer(
            "child search hybrid",
            &ans,
            0,
            b"{\"namespace\":\"notes\",\"query\":\"needle\",\"mode\":\"hybrid\",\"total_matches\":0,\"results\":[]}\n",
            b"",
        );
        assert_eq!(
            fs::read(rd.join("search.seen")).expect("the child read raw stdin"),
            raw.as_slice()
        );

        let (ans, _) = pair(
            "child-streams",
            &prepare_other,
            &["store.delete", "probe", "a/b"],
            b"",
            &Opts::default(),
        );
        expect_answer("child streams", &ans, 3, b"out-line\n", b"err-line\n");
    }

    #[test]
    fn extension_child_enoexec_fallback_answers_same_bytes() {
        let plain_card = OTHER_CARD.replace("\"driver\":\"other\"", "\"driver\":\"plain\"");
        let script = format!(
            "case \"$1\" in\n  capability) printf '%s\\n' '{plain_card}' ;;\n  store.get) printf 'from-plain:%s\\n' \"$3\" ;;\n  *) printf 'plain:%s\\n' \"$1\" ;;\nesac\n"
        );
        let prepare_plain = move |r: &Path| {
            let driver = write_driver(r, "plain", &script);
            set_mtime(&driver, past());
            set_config(r, "record.format: 2\nstorage.driver: plain\n");
        };
        let (ans, _) = pair(
            "child-enoexec",
            &prepare_plain,
            &["store.get", "probe", "a/b"],
            b"",
            &Opts::default(),
        );
        expect_answer("enoexec fallback", &ans, 0, b"from-plain:a/b\n", b"");
    }

    #[test]
    fn driver_config_switch_answers_same_bytes_through_direct_and_shell() {
        let rd = make_root("switch-d", &no_prepare);
        let rs = make_root("switch-s", &no_prepare);
        stage_other(&rd);
        stage_other(&rs);
        let compare = |label: &str, args: &[&str], rc: i32, out: &str, err: &str| {
            let d = normalize(direct(&rd, args, b"", &Opts::default()), &rd);
            let sh = normalize(shell_answer(shell(&rs, args, b"", &Opts::default())), &rs);
            assert_same(label, &d, &sh);
            expect_answer(label, &d, rc, out.as_bytes(), err.as_bytes());
        };
        compare(
            "switch posix",
            &["store.get", "notes", "k1"],
            0,
            "one\n",
            "",
        );
        for root in [&rd, &rs] {
            set_config(root, "record.format: 2\nstorage.driver: other\n");
        }
        compare(
            "switch other",
            &["store.get", "notes", "k1"],
            0,
            "from-other:k1\n",
            "",
        );
        for root in [&rd, &rs] {
            set_config(root, "record.format: 2\nstorage.driver: posix\n");
        }
        compare(
            "switch back posix",
            &["store.get", "notes", "k1"],
            0,
            "one\n",
            "",
        );
        for root in [&rd, &rs] {
            set_config(root, "record.format: 2\nstorage.driver: ghost\n");
        }
        compare(
            "switch ghost",
            &["store.get", "notes", "k1"],
            2,
            "",
            "driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n",
        );
        for root in [&rd, &rs] {
            set_config(root, "record.format: 2\nstorage.driver: ../nosuch\n");
        }
        compare(
            "switch malformed",
            &["store.get", "notes", "k1"],
            1,
            "",
            "driver-resolver: ERROR: malformed storage driver name '../nosuch' (letters, digits, dot, underscore, hyphen; not opening with a dot) (ERR_INVALID_ARGUMENT)\n",
        );
        for root in [&rd, &rs] {
            set_config(root, "record.format: 2\n");
        }
        compare(
            "switch absent follows posix",
            &["store.get", "notes", "k1"],
            0,
            "one\n",
            "",
        );
    }

    #[test]
    fn verdict_freshness_follows_me_config_and_driver_through_function_and_shell() {
        let rd = make_root("verdict-d", &prepare_other);
        let rs = make_root("verdict-s", &prepare_other);
        let driver_d = rd.join(".contexture/extensions/storage/drivers/other/driver");
        let driver_s = rs.join(".contexture/extensions/storage/drivers/other/driver");
        let conf_d = rd.join(".contexture/config");
        let conf_s = rs.join(".contexture/config");
        let me_d = rd.join("me");
        let me_s = rs.join("me");
        let mut counts = Vec::new();
        let mut step = |touched: &str| {
            let d = normalize(
                direct(&rd, &["store.get", "probe", "a/b"], b"", &Opts::default()),
                &rd,
            );
            let sh = normalize(
                shell_answer(shell(
                    &rs,
                    &["store.get", "probe", "a/b"],
                    b"",
                    &Opts::default(),
                )),
                &rs,
            );
            assert_same(&format!("verdict {touched}"), &d, &sh);
            expect_answer(
                &format!("verdict {touched}"),
                &d,
                0,
                b"from-other:a/b\n",
                b"",
            );
            let cd = cap_calls(&rd);
            let cs = cap_calls(&rs);
            assert_eq!(cd, cs, "capability log counts {touched}");
            counts.push(cd);
        };
        step("first");
        step("fresh");
        for p in [&me_d, &me_s] {
            set_mtime(p, future());
        }
        step("me stale");
        for p in [&me_d, &me_s] {
            set_mtime(p, past());
        }
        step("me fresh");
        for p in [&conf_d, &conf_s] {
            set_mtime(p, future());
        }
        step("config stale");
        for p in [&conf_d, &conf_s] {
            set_mtime(p, past());
        }
        step("config fresh");
        for p in [&driver_d, &driver_s] {
            set_mtime(p, future());
        }
        step("driver stale");
        for p in [&driver_d, &driver_s] {
            set_mtime(p, past());
        }
        step("driver fresh");
        assert_eq!(counts, vec![1, 1, 2, 2, 3, 3, 4, 4]);
        assert_eq!(normalized_tree(&rd), normalized_tree(&rs));
    }
}
