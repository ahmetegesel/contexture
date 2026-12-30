//! Direct front-door proofs for a failing driver answer: store.batch, store.get, and store.list
//! returning rc 2 with empty or foreign stderr pass the driver's refusal through unchanged, land
//! nothing, leave no stage or lock behind, and call the driver exactly once.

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
        .join(format!("front-faults-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for dir in [
        ".contexture/modules/note",
        ".contexture/tmp",
        ".contexture/storage/drivers/posix",
        ".contexture/notes",
    ] {
        std::fs::create_dir_all(root.join(dir)).expect("test setup");
    }
    std::fs::write(root.join(".contexture/config"), "record.format: 2\n").expect("test setup");
    std::fs::write(
        root.join(".contexture/modules/note/data"),
        "root: .contexture/notes\nkey: <id>\n",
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

fn tree(dir: &Path) -> Vec<String> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .expect("the tree walk")
            .filter_map(Result::ok)
            .collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            let rel = path
                .strip_prefix(base)
                .expect("path inside the tree")
                .to_string_lossy()
                .into_owned();
            let st = entry.metadata().expect("the entry metadata");
            if st.is_dir() {
                out.push(format!("{rel}/"));
                walk(base, &path, out);
            } else {
                let data = std::fs::read(&path).expect("the file bytes");
                out.push(format!("{rel}={data:?}"));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out
}

fn no_scratch(root: &Path) {
    let entries: Vec<String> = std::fs::read_dir(root.join(".contexture/tmp"))
        .expect("the scratch folder")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        entries.is_empty(),
        "no stage, temp, or lock is left in the scratch: {entries:?}"
    );
}

struct Recorded {
    name: Vec<u8>,
    args: Vec<Vec<u8>>,
    input: Vec<u8>,
}

type CallRecord = (Vec<u8>, Vec<Vec<u8>>, Vec<u8>);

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

    fn calls(&self) -> Vec<CallRecord> {
        self.calls
            .borrow()
            .iter()
            .map(|c| (c.name.clone(), c.args.clone(), c.input.clone()))
            .collect()
    }
}

impl DriverValue for ProbeDriver {
    fn call(&self, call: DriverCall<'_>) -> Answer {
        self.calls.borrow_mut().push(Recorded {
            name: call.name.to_vec(),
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

fn invoke(root: &Path, args: &[&str], input: &[u8], driver: &dyn DriverValue) -> Answer {
    let a: Vec<Vec<u8>> = args.iter().map(|s| s.as_bytes().to_vec()).collect();
    let p = bytes(root);
    let me = append(&p, b"/driver-resolver");
    let scratch_root = append(&p, b"/.contexture/tmp");
    let mut reader: &[u8] = input;
    let fc = FrontCall {
        workspace: Ok(ws(root)),
        pwd: p,
        me,
        admission: Admission::Module,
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

fn answer(rc: i32, err: &[u8]) -> Answer {
    Answer {
        rc,
        stdout: Vec::new(),
        stderr: err.to_vec(),
    }
}

fn failing_answers() -> Vec<Answer> {
    vec![
        answer(2, b""),
        answer(
            2,
            b"probe: a foreign line naming /workspace/path\nprobe: a second foreign line\n",
        ),
        answer(
            2,
            b"store.get: error: driver refused (ERR_STORAGE_READ)\nprobe: a foreign line naming /workspace/path\n",
        ),
    ]
}

fn expected_calls(args: &[&str]) -> Vec<CallRecord> {
    let owned: Vec<Vec<u8>> = args.iter().map(|s| s.as_bytes().to_vec()).collect();
    vec![(b"posix".to_vec(), owned, Vec::new())]
}

#[test]
fn failing_store_get_passes_the_driver_answer_through_unchanged() {
    let root = scratch("get");
    std::fs::write(root.join(".contexture/notes/k"), b"old\n").expect("old key");
    let before = tree(&root);
    for (i, want) in failing_answers().into_iter().enumerate() {
        let driver = ProbeDriver::new(vec![want.clone()]);
        let got = invoke(&root, &["store.get", "note", "k"], b"", &driver);
        assert_eq!(got, want, "case {i}: the driver's refusal passes through");
        assert_eq!(
            driver.calls(),
            expected_calls(&["store.get", "note", "k"]),
            "case {i}: the driver is called exactly once with the method and key"
        );
        assert_eq!(
            tree(&root),
            before,
            "case {i}: the namespace tree is unchanged"
        );
        no_scratch(&root);
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn failing_store_list_passes_the_driver_answer_through_unchanged() {
    let root = scratch("list");
    std::fs::write(root.join(".contexture/notes/k"), b"old\n").expect("old key");
    let before = tree(&root);
    for (i, want) in failing_answers().into_iter().enumerate() {
        let driver = ProbeDriver::new(vec![want.clone()]);
        let got = invoke(&root, &["store.list", "note"], b"", &driver);
        assert_eq!(got, want, "case {i}: the driver's refusal passes through");
        assert_eq!(
            driver.calls(),
            expected_calls(&["store.list", "note"]),
            "case {i}: the driver is called exactly once with the method and namespace"
        );
        assert_eq!(
            tree(&root),
            before,
            "case {i}: the namespace tree is unchanged"
        );
        no_scratch(&root);
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn failing_store_batch_carries_the_wire_through_and_leaves_no_stage_or_landing() {
    let root = scratch("batch");
    std::fs::write(root.join(".contexture/notes/k"), b"old\n").expect("old key");
    let before = tree(&root);
    let wire = b"action=put\nkey=a1\nvalue_b64=YQ==\naction=put\nkey=a2\nvalue_b64=Yg==\n";
    for (i, want) in failing_answers().into_iter().enumerate() {
        let driver = ProbeDriver::new(vec![want.clone()]);
        let got = invoke(&root, &["store.batch", "note"], wire, &driver);
        assert_eq!(got, want, "case {i}: the driver's refusal passes through");
        let owned = vec![b"store.batch".to_vec(), b"note".to_vec()];
        assert_eq!(
            driver.calls(),
            vec![(b"posix".to_vec(), owned, wire.to_vec())],
            "case {i}: the driver is called once with the staged wire"
        );
        assert!(
            !root.join(".contexture/notes/a1").exists()
                && !root.join(".contexture/notes/a2").exists(),
            "case {i}: no action landed"
        );
        assert_eq!(
            tree(&root),
            before,
            "case {i}: the namespace tree is unchanged"
        );
        no_scratch(&root);
    }
    let _ = std::fs::remove_dir_all(&root);
}
