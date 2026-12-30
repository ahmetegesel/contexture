//! The sweep and leftovers over the call values: argument and usage refusals, the root and
//! document guards, newline names, the stamp from the call's local time and pid, the wait
//! between batches, and leftovers, dry-run, move, and delete answers equal through the
//! function and the started shell.

#![cfg(test)]

use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use ctx_storage::drawer::LookupError;
use ctx_storage::posix::{call, Answer, Call, Nonce, Sink, Waits, Workspace};
use ctx_storage::sys::{os_bytes, q};

static NEXT: AtomicUsize = AtomicUsize::new(0);

const START: &[u8] = b"\x1eSWEEP_VALUES_START\x1e\n";
const END: &[u8] = b"\x1eSWEEP_VALUES_END\x1e\n";
const DOCS_DATA: &str = "root: .contexture/notes\nfallback_root: .contexture/legacy\nsuffix: .md\nkey: <u>/<path...>\ndocument: <u>/state state entry -\nunsearched: <u>/journal\n";

fn base() -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("sweep-values")
}

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = base().join(format!("{label}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join(".contexture/modules/notes")).expect("the module folder");
    fs::create_dir_all(root.join(".contexture/notes")).expect("the notes root");
    fs::create_dir_all(root.join(".contexture/tmp")).expect("the scratch folder");
    fs::write(root.join(".contexture/config"), "record.format: 1\n").expect("the config");
    fs::write(
        root.join(".contexture/modules/notes/module"),
        "# summary: notes\n# data-format: 1\n",
    )
    .expect("the module manifest");
    fs::write(root.join(".contexture/modules/notes/data"), DOCS_DATA).expect("the data file");
    root
}

fn module_data(root: &Path, ns: &str, data: &str) {
    let dir = root.join(".contexture/modules").join(ns);
    fs::create_dir_all(&dir).expect("the module folder");
    fs::write(
        dir.join("module"),
        format!("# summary: {ns}\n# data-format: 1\n"),
    )
    .expect("the module manifest");
    fs::write(dir.join("data"), data).expect("the data file");
}

fn plant(root: &Path, rel: &str, bytes: &[u8]) {
    let at = root.join(rel);
    if let Some(parent) = at.parent() {
        fs::create_dir_all(parent).expect("the plant parent");
    }
    fs::write(at, bytes).expect("the plant");
}

fn workspace_value(root: &Path, waits: Waits) -> Workspace {
    let root_b = os_bytes(root.as_os_str());
    Workspace {
        root: root_b.clone(),
        drawer: q(&[&root_b, b"/.contexture"]),
        fallback_tmp: q(&[&root_b, b"/.contexture/tmp/contexture-sweep-values"]),
        waits,
    }
}

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn stamp_clock(format: &str) -> Vec<u8> {
    assert_eq!(format, "%Y%m%d-%H%M%S");
    b"20260102-030405".to_vec()
}

fn forbidden_clock(_format: &str) -> Vec<u8> {
    panic!("the clock was read where no default stamp is made");
}

fn direct_ws(
    ws: Result<Workspace, LookupError>,
    args: &[&str],
    local_time: fn(&str) -> Vec<u8>,
    pid: &[u8],
) -> Answer {
    let args: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    let mut input: &[u8] = b"";
    call(Call {
        workspace: ws,
        name: b"posix".to_vec(),
        place: Vec::new(),
        args: &args,
        input: &mut input,
        help: false,
        move_token: Vec::new(),
        scratch_root: Vec::new(),
        stop: ctx_storage::stop::Stop::none(),
        pid: pid.to_vec(),
        start_token: None,
        nonce: Nonce::fixed(7),
        local_time,
        arm: None,
        out: Sink::capture(),
        err: Sink::capture(),
    })
}

fn direct(ws: Workspace, args: &[&str]) -> Answer {
    direct_ws(Ok(ws), args, fixed_time, b"4242")
}

fn s(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn refused_line(ans: &Answer, rc: i32, line: &str) {
    assert_eq!(ans.rc, rc, "stderr: {}", s(&ans.stderr));
    assert!(ans.stdout.is_empty(), "stdout: {}", s(&ans.stdout));
    assert_eq!(
        s(&ans.stderr),
        format!("{line}\n"),
        "stderr: {}",
        s(&ans.stderr)
    );
}

#[test]
fn sweep_argument_and_usage_refusals_answer_exact_lines() {
    let root = scratch("args");
    let ws = workspace_value(&root, Waits::product());
    let cases: &[(&[&str], i32, &str)] = &[
        (
            &["storage.sweep"],
            1,
            "storage.sweep: error: storage.sweep takes the namespace (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.sweep", "notes", "--bogus"],
            1,
            "storage.sweep: error: unknown argument '--bogus' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.sweep", "notes", "--dry-run", "--dry-run"],
            1,
            "storage.sweep: error: the flag '--dry-run' is given twice (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.sweep", "notes", "--stamp=-x"],
            1,
            "storage.sweep: error: malformed stamp '-x' (letters, digits, underscore, and dash, not starting with a dash) (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.sweep", "notes", "--prefix=abc"],
            1,
            "storage.sweep: error: malformed key prefix 'abc' (whole key segments ending in a slash) (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.sweep", "notes", "--prefix=a/", "--loose"],
            1,
            "storage.sweep: error: --prefix and --loose name two scopes; give one or neither (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.leftovers"],
            1,
            "storage.leftovers: error: storage.leftovers takes the namespace (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.leftovers", "notes", "extra"],
            1,
            "storage.leftovers: error: unexpected argument 'extra' (ERR_INVALID_ARGUMENT)",
        ),
    ];
    for (args, rc, line) in cases {
        let ans = direct(ws.clone(), args);
        refused_line(&ans, *rc, line);
    }
    let closed = LookupError::NoDrawer {
        cwd: b"<cwd>".to_vec(),
        ceilings: Vec::new(),
    };
    let usage_first = direct_ws(Err(closed.clone()), &["storage.sweep"], fixed_time, b"4242");
    refused_line(
        &usage_first,
        1,
        "storage.sweep: error: storage.sweep takes the namespace (ERR_INVALID_ARGUMENT)",
    );
    let lookup = direct_ws(
        Err(closed),
        &["storage.sweep", "notes", "--dry-run"],
        fixed_time,
        b"4242",
    );
    refused_line(
        &lookup,
        1,
        "storage.sweep: error: no drawer found from <cwd> to the filesystem root (CTX_CEILING_DIRECTORIES is unset); run ctx init to set up a workspace (ERR_ENTITY_NOT_FOUND)",
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn sweep_root_and_declaration_guards_refuse_exact_lines() {
    let cases: &[(&str, &str, i32, &str)] = &[
        (
            "inside-backups",
            "root: .contexture/backups/old\nsuffix: .md\nkey: <u>/<path...>\n",
            1,
            "storage.sweep: error: a root of namespace 'notes' lies in the drawer's backups folder, so it cannot be swept (ERR_INVALID_ARGUMENT)",
        ),
        (
            "holds-backups",
            "root: .contexture\nsuffix: .md\nkey: <u>/<path...>\n",
            1,
            "storage.sweep: error: a root of namespace 'notes' holds the drawer's backups or scratch folder, so it cannot be swept (ERR_INVALID_ARGUMENT)",
        ),
        (
            "holds-backups-equal",
            "root: .contexture/backups\nsuffix: .md\nkey: <u>/<path...>\n",
            1,
            "storage.sweep: error: a root of namespace 'notes' holds the drawer's backups or scratch folder, so it cannot be swept (ERR_INVALID_ARGUMENT)",
        ),
    ];
    for (label, data, rc, line) in cases {
        let root = scratch(label);
        module_data(&root, "notes", data);
        let ans = direct(
            workspace_value(&root, Waits::product()),
            &["storage.sweep", "notes", "--dry-run"],
        );
        refused_line(&ans, *rc, line);
        let _ = fs::remove_dir_all(&root);
    }

    let root = scratch("holds-other");
    module_data(
        &root,
        "notes",
        "root: .contexture/notes\nsuffix: .md\nkey: <u>/<path...>\n",
    );
    module_data(
        &root,
        "inner",
        "root: .contexture/notes/sub\nsuffix: .md\nkey: <u>/<path...>\n",
    );
    let ans = direct(
        workspace_value(&root, Waits::product()),
        &["storage.sweep", "notes", "--dry-run"],
    );
    refused_line(
        &ans,
        1,
        "storage.sweep: error: a root of namespace 'notes' holds the storage of namespace 'inner', so it cannot be swept (ERR_INVALID_ARGUMENT)",
    );
    let _ = fs::remove_dir_all(&root);

    let root = scratch("holds-other-fallback");
    module_data(
        &root,
        "notes",
        "root: .contexture/notes\nsuffix: .md\nkey: <u>/<path...>\n",
    );
    module_data(
        &root,
        "other",
        "root: .contexture/other\nfallback_root: .contexture/notes/fb\nsuffix: .md\nkey: <u>/<path...>\n",
    );
    let ans = direct(
        workspace_value(&root, Waits::product()),
        &["storage.sweep", "notes", "--dry-run"],
    );
    refused_line(
        &ans,
        1,
        "storage.sweep: error: a root of namespace 'notes' holds the storage of namespace 'other', so it cannot be swept (ERR_INVALID_ARGUMENT)",
    );
    let _ = fs::remove_dir_all(&root);

    let root = scratch("decl-list");
    module_data(&root, "bad", "key: <a...>\n");
    let ans = direct(
        workspace_value(&root, Waits::product()),
        &["storage.sweep", "notes", "--dry-run"],
    );
    refused_line(
        &ans,
        2,
        "storage.sweep: error: the module declarations cannot be listed whole, so the sweep cannot rule out another namespace's root inside a root of namespace 'notes' (ERR_STORAGE_READ)",
    );
    let _ = fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn sweep_newline_name_refuses_and_leftovers_counts_it() {
    let root = scratch("newline");
    plant(&root, ".contexture/notes/u1/state.md", b"state\n");
    plant(&root, ".contexture/notes/u1/a\nb.txt", b"ab");
    let ws = workspace_value(&root, Waits::product());
    let leftovers = direct(ws.clone(), &["storage.leftovers", "notes"]);
    assert_eq!(leftovers.stderr, b"", "stderr: {}", s(&leftovers.stderr));
    assert_eq!(leftovers.rc, 0);
    let text = s(&leftovers.stdout);
    assert!(
        text.contains("\"newline_names\":{\"count\":1,\"bytes\":2}"),
        "{text}"
    );
    let line = "storage.sweep: error: 1 entry whose name holds a newline lies in the sweep's reach, and the sweep never parses such a name, so it swept nothing (rename or remove each one first) (ERR_STORAGE_READ)";
    for args in [
        &["storage.sweep", "notes", "--dry-run"][..],
        &["storage.sweep", "notes"][..],
    ] {
        let ans = direct(ws.clone(), args);
        refused_line(&ans, 2, line);
        assert!(!root.join(".contexture/backups").exists());
        assert_eq!(
            fs::read(root.join(".contexture/notes/u1/a\nb.txt")).expect("the newline file"),
            b"ab"
        );
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn sweep_document_declaration_keeps_documents_and_moves_leftovers() {
    let root = scratch("docs");
    plant(&root, ".contexture/notes/u1/state.md", b"state\n");
    plant(&root, ".contexture/notes/u1/journal.md", b"journal\n");
    plant(&root, ".contexture/notes/u1/stray.txt", b"stray");
    plant(&root, ".contexture/notes/u1/outside.md", b"out");
    fs::create_dir_all(root.join(".contexture/notes/u1/empty")).expect("the empty folder");
    let ws = workspace_value(&root, Waits::product());
    let leftovers = direct(ws.clone(), &["storage.leftovers", "notes"]);
    assert_eq!(leftovers.rc, 0, "stderr: {}", s(&leftovers.stderr));
    let text = s(&leftovers.stdout);
    assert!(text.contains("\"documents\":2"), "{text}");
    assert!(
        text.contains("\"stray_files\":{\"count\":1,\"bytes\":5}"),
        "{text}"
    );
    assert!(
        text.contains("\"outside_keys\":{\"count\":1,\"bytes\":3}"),
        "{text}"
    );
    let ans = direct(ws, &["storage.sweep", "notes", "--stamp=doc"]);
    assert_eq!(ans.rc, 0, "stderr: {}", s(&ans.stderr));
    assert_eq!(ans.stderr, b"");
    let text = s(&ans.stdout);
    assert!(
        text.contains("\"mode\":\"move\",\"dry_run\":false,\"stamp\":\"doc\""),
        "{text}"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/u1/state.md")).expect("the document"),
        b"state\n"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/u1/journal.md")).expect("the unsearched document"),
        b"journal\n"
    );
    assert!(!root.join(".contexture/notes/u1/stray.txt").exists());
    assert!(!root.join(".contexture/notes/u1/outside.md").exists());
    assert!(!root.join(".contexture/notes/u1/empty").exists());
    assert_eq!(
        fs::read(root.join(".contexture/backups/sweep-doc/notes/root/u1/stray.txt"))
            .expect("the moved stray"),
        b"stray"
    );
    assert_eq!(
        fs::read(root.join(".contexture/backups/sweep-doc/notes/root/u1/outside.md"))
            .expect("the moved outside key"),
        b"out"
    );
    let _ = fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn sweep_refuses_a_symlink_at_a_document_key_path() {
    let root = scratch("doclink");
    plant(&root, "elsewhere.md", b"held\n");
    fs::create_dir_all(root.join(".contexture/notes/u1")).expect("the notes folder");
    std::os::unix::fs::symlink(
        root.join("elsewhere.md"),
        root.join(".contexture/notes/u1/state.md"),
    )
    .expect("the document path link");
    plant(&root, ".contexture/notes/u1/stray.txt", b"stray");
    let ws = workspace_value(&root, Waits::product());
    let line = "storage.sweep: error: an entry the sweep would take is, or holds, a symbolic link at a document's key path 'u1/state.md', which a read follows as the document, so it swept nothing (put the document in place of the link or remove the link first) (ERR_STORAGE_WRITE)";
    for args in [
        &["storage.sweep", "notes", "--dry-run"][..],
        &["storage.sweep", "notes"][..],
        &["storage.sweep", "notes", "--delete"][..],
    ] {
        let ans = direct(ws.clone(), args);
        refused_line(&ans, 2, line);
        assert!(!root.join(".contexture/backups").exists());
        assert!(root.join(".contexture/notes/u1/stray.txt").exists());
        assert!(root.join(".contexture/notes/u1/state.md").exists());
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn sweep_stamp_uses_the_calls_local_time_and_pid() {
    let root = scratch("stamp");
    plant(&root, ".contexture/notes/u1/stray.txt", b"stray");
    let ws = workspace_value(&root, Waits::product());
    let ans = direct_ws(Ok(ws), &["storage.sweep", "notes"], stamp_clock, b"7777");
    assert_eq!(ans.rc, 0, "stderr: {}", s(&ans.stderr));
    assert_eq!(ans.stderr, b"");
    let text = s(&ans.stdout);
    assert!(
        text.contains("\"stamp\":\"20260102-030405-7777\""),
        "{text}"
    );
    assert_eq!(
        fs::read(
            root.join(".contexture/backups/sweep-20260102-030405-7777/notes/root/u1/stray.txt")
        )
        .expect("the stamped backup"),
        b"stray"
    );
    let _ = fs::remove_dir_all(&root);

    let root = scratch("explicit");
    plant(&root, ".contexture/notes/u1/stray.txt", b"stray");
    let ws = workspace_value(&root, Waits::product());
    let ans = direct_ws(
        Ok(ws.clone()),
        &["storage.sweep", "notes", "--stamp=explicit"],
        forbidden_clock,
        b"4242",
    );
    assert_eq!(ans.rc, 0, "stderr: {}", s(&ans.stderr));
    let text = s(&ans.stdout);
    assert!(
        text.contains("\"mode\":\"move\",\"dry_run\":false,\"stamp\":\"explicit\""),
        "{text}"
    );
    assert_eq!(
        fs::read(root.join(".contexture/backups/sweep-explicit/notes/root/u1/stray.txt"))
            .expect("the explicit backup"),
        b"stray"
    );
    let _ = fs::remove_dir_all(&root);

    let root = scratch("dry-clock");
    plant(&root, ".contexture/notes/u1/stray.txt", b"stray");
    let ws = workspace_value(&root, Waits::product());
    let ans = direct_ws(
        Ok(ws.clone()),
        &["storage.sweep", "notes", "--dry-run"],
        forbidden_clock,
        b"4242",
    );
    assert_eq!(ans.rc, 0, "stderr: {}", s(&ans.stderr));
    assert!(
        s(&ans.stdout).contains("\"dry_run\":true,\"stamp\":null"),
        "{}",
        s(&ans.stdout)
    );
    assert!(!root.join(".contexture/backups").exists());
    let ans = direct_ws(
        Ok(ws),
        &["storage.sweep", "notes", "--delete"],
        forbidden_clock,
        b"4242",
    );
    assert_eq!(ans.rc, 0, "stderr: {}", s(&ans.stderr));
    let text = s(&ans.stdout);
    assert!(
        text.contains("\"mode\":\"delete\",\"dry_run\":false,\"stamp\":null"),
        "{text}"
    );
    assert!(!root.join(".contexture/notes/u1/stray.txt").exists());
    assert!(!root.join(".contexture/backups").exists());
    let _ = fs::remove_dir_all(&root);
}

fn many_strays(label: &str) -> PathBuf {
    let root = scratch(label);
    for i in 0..1001 {
        plant(&root, &format!(".contexture/notes/f{i}.txt"), b"x");
    }
    root
}

#[test]
fn sweep_pause_is_the_waits_value() {
    let short_root = many_strays("pause-short");
    let long_root = many_strays("pause-long");
    let short_waits = Waits {
        sweep_pause: Duration::ZERO,
        ..Waits::product()
    };
    let long_waits = Waits {
        sweep_pause: Duration::from_millis(400),
        ..Waits::product()
    };
    let t0 = Instant::now();
    let short = direct(
        workspace_value(&short_root, short_waits),
        &["storage.sweep", "notes", "--stamp=p0"],
    );
    let short_elapsed = t0.elapsed();
    assert_eq!(short.rc, 0, "stderr: {}", s(&short.stderr));
    let t1 = Instant::now();
    let long = direct(
        workspace_value(&long_root, long_waits),
        &["storage.sweep", "notes", "--stamp=p1"],
    );
    let long_elapsed = t1.elapsed();
    assert_eq!(long.rc, 0, "stderr: {}", s(&long.stderr));
    assert!(
        s(&short.stdout).contains("\"stray_files\":{\"count\":1001,\"bytes\":1001}"),
        "{}",
        s(&short.stdout)
    );
    assert!(
        s(&long.stdout).contains("\"stray_files\":{\"count\":1001,\"bytes\":1001}"),
        "{}",
        s(&long.stdout)
    );
    assert!(
        long_elapsed >= Duration::from_millis(350),
        "the handed pause ran: long {long_elapsed:?}, short {short_elapsed:?}"
    );
    assert!(
        long_elapsed >= short_elapsed + Duration::from_millis(300),
        "the handed pause is the wait spent: long {long_elapsed:?}, short {short_elapsed:?}"
    );
    let _ = fs::remove_dir_all(&short_root);
    let _ = fs::remove_dir_all(&long_root);
}

struct ShellResult {
    rc: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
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

fn shell_at(root: &Path, args: &[&str]) -> ShellResult {
    let mut cmd = Command::new(std::env::current_exe().expect("the test executable"));
    cmd.args([
        "--exact",
        "sweep_values_child_helper",
        "--quiet",
        "--nocapture",
    ])
    .current_dir(root)
    .env("CTX_SWEEP_VALUES_ARGS", args.join("\n"))
    .env("PWD", root)
    .env("TMPDIR", root.join(".contexture/tmp"))
    .env("USER", "sweep-values")
    .env("CTX_CEILING_DIRECTORIES", base())
    .env_remove("CTX_DIR")
    .env_remove("CTX_ROOT")
    .env_remove("CTX_HELP")
    .env_remove("CTX_STORAGE_MOVE")
    .env_remove("CTX_SCRATCH_ROOT")
    .env_remove("CTX_BATCH_TEST_STOP")
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("the sweep values child");
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(b"");
    }
    let out = child.wait_with_output().expect("the child answer");
    ShellResult {
        rc: out.status.code().unwrap_or(-1),
        stdout: between(&out.stdout),
        stderr: out.stderr,
    }
}

#[test]
fn sweep_values_child_helper() {
    let Some(raw) = std::env::var_os("CTX_SWEEP_VALUES_ARGS") else {
        return;
    };
    let text = raw.to_string_lossy().into_owned();
    let args: Vec<OsString> = if text.is_empty() {
        Vec::new()
    } else {
        text.split('\n').map(OsString::from).collect()
    };
    let mut out = std::io::stdout();
    let _ = out.write_all(START);
    let _ = out.flush();
    let rc = ctx_storage::posix::main(&args);
    let _ = out.write_all(END);
    let _ = out.flush();
    std::process::exit(rc);
}

fn tree(dir: &Path) -> Vec<String> {
    fn walk(base: &Path, p: &Path, out: &mut Vec<String>) {
        let Ok(rd) = fs::read_dir(p) else { return };
        for e in rd.filter_map(|e| e.ok()) {
            let path = e.path();
            let rel = path
                .strip_prefix(base)
                .expect("inside the tree")
                .to_string_lossy()
                .replace('\\', "/");
            if path.is_dir() {
                out.push(format!("{rel}/"));
                walk(base, &path, out);
            } else {
                let bytes = fs::read(&path).unwrap_or_default();
                out.push(format!("{rel}={}", String::from_utf8_lossy(&bytes)));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

fn twin(label: &str) -> PathBuf {
    let root = scratch(label);
    plant(&root, ".contexture/notes/u1/state.md", b"state\n");
    plant(&root, ".contexture/notes/u1/journal.md", b"journal\n");
    plant(&root, ".contexture/notes/u1/stray.txt", b"stray");
    plant(&root, ".contexture/notes/u1/outside.md", b"out");
    fs::create_dir_all(root.join(".contexture/notes/u1/empty")).expect("the empty folder");
    plant(&root, ".contexture/legacy/u1/state.md", b"old state\n");
    plant(&root, ".contexture/legacy/fb-old/x.txt", b"old");
    root
}

fn guard_pair(label: &str, setup: impl Fn(&Path), args: &[&str]) -> (Answer, PathBuf, PathBuf) {
    let rd = scratch(&format!("guard-d-{label}"));
    let rs = scratch(&format!("guard-s-{label}"));
    setup(&rd);
    setup(&rs);
    let direct_ans = direct(workspace_value(&rd, Waits::product()), args);
    let shell_ans = shell_at(&rs, args);
    assert_eq!(
        (
            direct_ans.rc,
            direct_ans.stdout.as_slice(),
            direct_ans.stderr.as_slice()
        ),
        (
            shell_ans.rc,
            shell_ans.stdout.as_slice(),
            shell_ans.stderr.as_slice()
        ),
        "{label}: stderr {}",
        s(&shell_ans.stderr)
    );
    assert_eq!(tree(&rd), tree(&rs), "{label}: the workspace trees");
    (direct_ans, rd, rs)
}

#[test]
fn sweep_usage_and_guards_answer_same_bytes_and_tree_through_function_and_shell() {
    let usage: &[(&str, &[&str], i32)] = &[
        ("no-namespace", &["storage.sweep"], 1),
        ("unknown-flag", &["storage.sweep", "notes", "--bogus"], 1),
        (
            "duplicate-flag",
            &["storage.sweep", "notes", "--dry-run", "--dry-run"],
            1,
        ),
        (
            "malformed-stamp",
            &["storage.sweep", "notes", "--stamp=-x"],
            1,
        ),
        (
            "malformed-prefix",
            &["storage.sweep", "notes", "--prefix=abc"],
            1,
        ),
        (
            "prefix-loose",
            &["storage.sweep", "notes", "--prefix=a/", "--loose"],
            1,
        ),
        ("leftovers-none", &["storage.leftovers"], 1),
        (
            "leftovers-extra",
            &["storage.leftovers", "notes", "extra"],
            1,
        ),
    ];
    for (label, args, rc) in usage {
        let (ans, _, _) = guard_pair(label, |_| {}, args);
        assert_eq!(ans.rc, *rc, "{label}: {}", s(&ans.stderr));
    }

    let root_guards: &[(&str, &str, &str, &str, i32)] = &[
        (
            "inside-backups",
            "root: .contexture/backups/old\nsuffix: .md\nkey: <u>/<path...>\n",
            "",
            "",
            1,
        ),
        (
            "holds-backups",
            "root: .contexture\nsuffix: .md\nkey: <u>/<path...>\n",
            "",
            "",
            1,
        ),
        (
            "holds-backups-equal",
            "root: .contexture/backups\nsuffix: .md\nkey: <u>/<path...>\n",
            "",
            "",
            1,
        ),
        (
            "holds-other",
            "root: .contexture/notes\nsuffix: .md\nkey: <u>/<path...>\n",
            "inner",
            "root: .contexture/notes/sub\nsuffix: .md\nkey: <u>/<path...>\n",
            1,
        ),
        (
            "holds-other-fallback",
            "root: .contexture/notes\nsuffix: .md\nkey: <u>/<path...>\n",
            "other",
            "root: .contexture/other\nfallback_root: .contexture/notes/fb\nsuffix: .md\nkey: <u>/<path...>\n",
            1,
        ),
        (
            "declaration-list",
            DOCS_DATA,
            "bad",
            "key: <a...>\n",
            2,
        ),
    ];
    for (label, notes, other_ns, other_data, rc) in root_guards {
        let setup = |r: &Path| {
            module_data(r, "notes", notes);
            if !other_ns.is_empty() {
                module_data(r, other_ns, other_data);
            }
        };
        let (ans, _, _) = guard_pair(label, setup, &["storage.sweep", "notes", "--dry-run"]);
        assert_eq!(ans.rc, *rc, "{label}: {}", s(&ans.stderr));
    }

    #[cfg(unix)]
    {
        let newline_setup = |r: &Path| {
            plant(r, ".contexture/notes/u1/state.md", b"state\n");
            plant(r, ".contexture/notes/u1/a\nb.txt", b"ab");
        };
        for args in [
            &["storage.sweep", "notes", "--dry-run"][..],
            &["storage.sweep", "notes"][..],
        ] {
            let (ans, _, _) = guard_pair("newline", newline_setup, args);
            assert_eq!(ans.rc, 2, "newline {args:?}: {}", s(&ans.stderr));
        }
    }

    #[cfg(unix)]
    {
        let link_setup = |r: &Path| {
            plant(r, "elsewhere.md", b"held\n");
            fs::create_dir_all(r.join(".contexture/notes/u1")).expect("the notes folder");
            std::os::unix::fs::symlink(
                r.join("elsewhere.md"),
                r.join(".contexture/notes/u1/state.md"),
            )
            .expect("the document path link");
            plant(r, ".contexture/notes/u1/stray.txt", b"stray");
        };
        for args in [
            &["storage.sweep", "notes", "--dry-run"][..],
            &["storage.sweep", "notes"][..],
            &["storage.sweep", "notes", "--delete"][..],
        ] {
            let (ans, _, _) = guard_pair("doclink", link_setup, args);
            assert_eq!(ans.rc, 2, "doclink {args:?}: {}", s(&ans.stderr));
        }
    }
}

#[test]
fn sweep_answers_equal_through_function_and_shell() {
    let cases: &[(&str, &[&str])] = &[
        ("leftovers", &["storage.leftovers", "notes"]),
        ("dry-run", &["storage.sweep", "notes", "--dry-run"]),
        ("move", &["storage.sweep", "notes", "--stamp=par1"]),
        (
            "delete",
            &["storage.sweep", "notes", "--stamp=par2", "--delete"],
        ),
    ];
    for (i, (label, args)) in cases.iter().enumerate() {
        let a = twin(&format!("par-a-{i}"));
        let b = twin(&format!("par-b-{i}"));
        let direct_ans = direct(workspace_value(&a, Waits::product()), args);
        let shell_ans = shell_at(&b, args);
        assert_eq!(
            (
                direct_ans.rc,
                direct_ans.stdout.as_slice(),
                direct_ans.stderr.as_slice()
            ),
            (
                shell_ans.rc,
                shell_ans.stdout.as_slice(),
                shell_ans.stderr.as_slice()
            ),
            "{label}: stderr {}",
            s(&shell_ans.stderr)
        );
        let text = s(&direct_ans.stdout);
        let tree_a = tree(&a);
        let tree_b = tree(&b);
        assert_eq!(tree_a, tree_b, "{label}: the workspace trees");
        assert_eq!(direct_ans.rc, 0, "{label}: {text}");
        assert_eq!(direct_ans.stderr, b"", "{label}");
        match *label {
            "leftovers" => {
                assert!(text.contains("\"state\":\"walked\""), "{label}: {text}");
                assert!(text.contains("\"documents\":2"), "{label}: {text}");
                assert!(
                    text.contains("\"shadowed_keys\":{\"count\":1,\"bytes\":10}"),
                    "{label}: {text}"
                );
            }
            "dry-run" => {
                assert!(
                    text.contains("\"dry_run\":true,\"stamp\":null"),
                    "{label}: {text}"
                );
                assert!(
                    !tree_a.iter().any(|p| p.starts_with(".contexture/backups")),
                    "{label}: the dry run writes no backup"
                );
            }
            "move" => {
                assert!(text.contains("\"mode\":\"move\""), "{label}: {text}");
                assert!(text.contains("\"stamp\":\"par1\""), "{label}: {text}");
                assert!(
                    tree_a.contains(&".contexture/notes/u1/state.md=state\n".to_string()),
                    "{label}: the document stays"
                );
                assert!(
                    !tree_a.contains(&".contexture/notes/u1/stray.txt=stray".to_string()),
                    "{label}: the stray moved"
                );
                assert!(
                    tree_a.contains(
                        &".contexture/backups/sweep-par1/notes/root/u1/stray.txt=stray".to_string()
                    ),
                    "{label}: the moved stray is in the backup: {tree_a:?}"
                );
                assert!(
                    tree_a.contains(
                        &".contexture/backups/sweep-par1/notes/fallback/u1/state.md=old state\n"
                            .to_string()
                    ),
                    "{label}: the shadowed fallback document moved: {tree_a:?}"
                );
            }
            "delete" => {
                assert!(text.contains("\"mode\":\"delete\""), "{label}: {text}");
                assert!(text.contains("\"stamp\":null"), "{label}: {text}");
                assert!(
                    tree_a.contains(&".contexture/notes/u1/state.md=state\n".to_string()),
                    "{label}: the document stays"
                );
                assert!(
                    !tree_a.contains(&".contexture/notes/u1/stray.txt=stray".to_string()),
                    "{label}: the stray removed"
                );
                assert!(
                    !tree_a.iter().any(|p| p.starts_with(".contexture/backups")),
                    "{label}: delete writes no backup"
                );
            }
            _ => {}
        }
        let _ = fs::remove_dir_all(&a);
        let _ = fs::remove_dir_all(&b);
    }
}
