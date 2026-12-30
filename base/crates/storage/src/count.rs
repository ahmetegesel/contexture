//! The test-only counting channel: the standing storage-call record, the census trace, and the
//! child-start record, each appended only when the environment names its file.

use std::io::Write;

#[cfg(test)]
use std::cell::RefCell;

use crate::sys::{env_bytes, path_of};

/// The three files of one test thread's counting channel.
#[cfg(test)]
#[derive(Default)]
struct Channels {
    log: Vec<u8>,
    trace: Vec<u8>,
    child: Vec<u8>,
}

#[cfg(test)]
thread_local! {
    static CHANNELS: RefCell<Option<Channels>> = const { RefCell::new(None) };
}

/// The file a counting channel names: the test thread's installed channel when there is one,
/// the environment otherwise.
#[cfg(test)]
fn channel_bytes(name: &str) -> Vec<u8> {
    let channel = CHANNELS.with(|cell| {
        let borrow = cell.borrow();
        let channels = borrow.as_ref()?;
        Some(match name {
            "CTX_TEST_STORAGE_LOG" => channels.log.clone(),
            "CTX_TEST_STORAGE_TRACE" => channels.trace.clone(),
            "CTX_TEST_CHILD_LOG" => channels.child.clone(),
            _ => Vec::new(),
        })
    });
    channel.unwrap_or_else(|| env_bytes(name))
}

/// The file a counting channel names: the environment.
#[cfg(not(test))]
fn channel_bytes(name: &str) -> Vec<u8> {
    env_bytes(name)
}

/// The number of raw lines whose first seven bytes are `action=`.
pub fn action_lines(bytes: &[u8]) -> usize {
    bytes
        .split(|&c| c == b'\n')
        .filter(|line| line.starts_with(b"action="))
        .count()
}

/// One storage call: the standing line and, when its file is named, the trace line.
pub fn storage_call(op: &[u8], args: &[Vec<u8>], writes: Option<usize>) {
    let log = channel_bytes("CTX_TEST_STORAGE_LOG");
    if !log.is_empty() {
        let mut line = op.to_vec();
        if let Some(w) = writes {
            line.push(b' ');
            line.extend_from_slice(w.to_string().as_bytes());
        }
        line.push(b'\n');
        let _ = append(&log, &line);
    }
    let trace = channel_bytes("CTX_TEST_STORAGE_TRACE");
    if !trace.is_empty() {
        let mut line = Vec::new();
        line.extend_from_slice(b"{\"op\":\"");
        escape(&mut line, op);
        line.extend_from_slice(b"\",\"args\":[");
        for (i, arg) in args.iter().enumerate() {
            if i > 0 {
                line.push(b',');
            }
            line.push(b'"');
            escape(&mut line, arg);
            line.push(b'"');
        }
        line.push(b']');
        if let Some(w) = writes {
            line.extend_from_slice(b",\"writes\":");
            line.extend_from_slice(w.to_string().as_bytes());
        }
        line.extend_from_slice(b"}\n");
        let _ = append(&trace, &line);
    }
}

/// One child start: the five bytes `child\n`.
pub fn child_start() {
    let log = channel_bytes("CTX_TEST_CHILD_LOG");
    if !log.is_empty() {
        let _ = append(&log, b"child\n");
    }
}

fn append(path: &[u8], bytes: &[u8]) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path_of(path))?;
    f.write_all(bytes)
}

fn escape(out: &mut Vec<u8>, bytes: &[u8]) {
    let text = String::from_utf8_lossy(bytes);
    for ch in text.chars() {
        match ch {
            '\\' => out.extend_from_slice(b"\\\\"),
            '"' => out.extend_from_slice(b"\\\""),
            '\n' => out.extend_from_slice(b"\\n"),
            '\r' => out.extend_from_slice(b"\\r"),
            '\t' => out.extend_from_slice(b"\\t"),
            c if (c as u32) < 0x20 => {
                out.extend_from_slice(format!("\\u{:04x}", c as u32).as_bytes());
            }
            c => {
                let mut buf = [0u8; 4];
                out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{action_lines, child_start, storage_call, Channels, CHANNELS};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    struct Scratch {
        dir: PathBuf,
    }

    impl Scratch {
        fn new(label: &str) -> Scratch {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("ctx-count-{}-{label}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("test scratch");
            CHANNELS.with(|cell| *cell.borrow_mut() = Some(Channels::default()));
            Scratch { dir }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.dir.join(name)
        }

        fn set_log(&self, path: &Path) {
            self.set_channel(path, |channels| &mut channels.log);
        }

        fn set_trace(&self, path: &Path) {
            self.set_channel(path, |channels| &mut channels.trace);
        }

        fn set_child(&self, path: &Path) {
            self.set_channel(path, |channels| &mut channels.child);
        }

        fn set_channel(&self, path: &Path, field: fn(&mut Channels) -> &mut Vec<u8>) {
            let bytes = path.to_string_lossy().as_bytes().to_vec();
            CHANNELS.with(|cell| {
                let mut borrow = cell.borrow_mut();
                if let Some(channels) = borrow.as_mut() {
                    *field(channels) = bytes;
                }
            });
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            CHANNELS.with(|cell| *cell.borrow_mut() = None);
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn args(items: &[&str]) -> Vec<Vec<u8>> {
        items.iter().map(|s| s.as_bytes().to_vec()).collect()
    }

    fn foreign_storage_call() {
        let foreign = std::thread::spawn(|| {
            storage_call(b"store.get", &args(&["note", "a"]), None);
        });
        foreign.join().expect("foreign thread");
    }

    #[test]
    fn env_unset_is_inert() {
        let s = Scratch::new("unset");
        storage_call(b"store.get", &args(&["unit", "u/state"]), None);
        storage_call(b"store.batch", &args(&["unit"]), Some(3));
        child_start();
        let entries: Vec<_> = std::fs::read_dir(&s.dir)
            .expect("test scratch")
            .map(|e| e.expect("test entry").file_name())
            .collect();
        assert!(entries.is_empty(), "unset channel wrote {entries:?}");

        s.set_log(Path::new(""));
        s.set_trace(Path::new(""));
        s.set_child(Path::new(""));
        storage_call(b"store.list", &args(&["unit", "scope/"]), None);
        child_start();
        let entries: Vec<_> = std::fs::read_dir(&s.dir)
            .expect("test scratch")
            .map(|e| e.expect("test entry").file_name())
            .collect();
        assert!(entries.is_empty(), "empty channel wrote {entries:?}");
    }

    #[test]
    fn standing_lines_are_exact() {
        let s = Scratch::new("standing");
        let log = s.path("storage.log");
        s.set_log(&log);
        foreign_storage_call();
        storage_call(b"store.get", &args(&["unit", "u/state"]), None);
        storage_call(b"store.list", &args(&["unit", "scope/"]), None);
        storage_call(b"store.batch", &args(&["unit"]), Some(3));
        storage_call(b"record.batch", &args(&["unit"]), None);
        assert_eq!(
            std::fs::read(&log).expect("standing log"),
            b"store.get\nstore.list\nstore.batch 3\nrecord.batch\n"
        );
    }

    #[test]
    fn action_lines_count_raw_lines() {
        assert_eq!(action_lines(b""), 0);
        assert_eq!(
            action_lines(b"action=put\nkey=a\nvalue_b64=QQ==\naction=delete\nkey=b\n"),
            2
        );
        assert_eq!(action_lines(b"action=put"), 1);
        assert_eq!(action_lines(b"xaction=put\naction=put\n\naction=delete"), 2);
        assert_eq!(action_lines(b"\naction=put\r\naction=\n"), 2);
        assert_eq!(action_lines(b"noise\naction=put\r\n"), 1);
    }

    #[test]
    fn trace_lines_are_exact_and_escaped() {
        let s = Scratch::new("trace");
        let trace = s.path("trace.jsonl");
        s.set_trace(&trace);
        foreign_storage_call();
        storage_call(b"store.get", &args(&["unit", "u/state"]), None);
        storage_call(b"record.list", &args(&["unit", ""]), None);
        storage_call(b"store.batch", &args(&["unit"]), Some(3));
        let raw = vec![
            b'a', b'"', b'b', b'\\', b'c', b'\n', b'd', b'\r', b'e', b'\t', b'f', 0x01, 0xff, 0xfe,
        ];
        storage_call(b"weird\"op", &[raw], None);
        let expected = [
            "{\"op\":\"store.get\",\"args\":[\"unit\",\"u/state\"]}\n",
            "{\"op\":\"record.list\",\"args\":[\"unit\",\"\"]}\n",
            "{\"op\":\"store.batch\",\"args\":[\"unit\"],\"writes\":3}\n",
            "{\"op\":\"weird\\\"op\",\"args\":[\"a\\\"b\\\\c\\nd\\re\\tf\\u0001\u{fffd}\u{fffd}\"]}\n",
        ]
        .concat();
        assert_eq!(
            String::from_utf8(std::fs::read(&trace).expect("trace file")).expect("utf8 trace"),
            expected
        );
    }

    #[test]
    fn child_lines_are_exact() {
        let s = Scratch::new("child");
        let log = s.path("children.log");
        s.set_child(&log);
        let mut c = Command::new("ctx-test-never-started");
        crate::entry::child(&mut c);
        drop(c);
        assert_eq!(std::fs::read(&log).expect("child log"), b"child\n");
        child_start();
        assert_eq!(std::fs::read(&log).expect("child log"), b"child\nchild\n");
    }

    #[test]
    fn env_probe_helper() {
        if std::env::var_os("CTX_COUNT_ENV_PROBE").is_none() {
            return;
        }
        storage_call(b"store.get", &args(&["unit", "u/state"]), None);
        storage_call(b"store.batch", &args(&["unit"]), Some(3));
        child_start();
    }

    fn probe_command(exe: &Path) -> Command {
        let mut command = Command::new(exe);
        command
            .args([
                "--exact",
                "count::tests::env_probe_helper",
                "--quiet",
                "--nocapture",
            ])
            .env("CTX_COUNT_ENV_PROBE", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }

    fn run_probe(mut command: Command) {
        let mut helper = command.spawn().expect("the env probe helper starts");
        let deadline = Instant::now() + Duration::from_secs(20);
        let status = loop {
            if let Some(status) = helper.try_wait().expect("the env probe status") {
                break status;
            }
            if Instant::now() >= deadline {
                crate::sys::stop_child(helper.id() as i32);
                let _ = helper.kill();
                panic!("the env probe helper did not end");
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(status.success(), "the env probe helper passed: {status:?}");
    }

    #[test]
    fn environment_names_the_files_in_a_child_process() {
        let exe = std::env::current_exe().expect("the test executable");
        let set = Scratch::new("probe-set");
        let log = set.path("storage.log");
        let trace = set.path("trace.jsonl");
        let children = set.path("children.log");
        let mut command = probe_command(&exe);
        command
            .env("CTX_TEST_STORAGE_LOG", &log)
            .env("CTX_TEST_STORAGE_TRACE", &trace)
            .env("CTX_TEST_CHILD_LOG", &children);
        run_probe(command);
        assert_eq!(
            std::fs::read(&log).expect("standing log"),
            b"store.get\nstore.batch 3\n"
        );
        assert_eq!(
            String::from_utf8(std::fs::read(&trace).expect("trace file")).expect("utf8 trace"),
            concat!(
                "{\"op\":\"store.get\",\"args\":[\"unit\",\"u/state\"]}\n",
                "{\"op\":\"store.batch\",\"args\":[\"unit\"],\"writes\":3}\n"
            )
        );
        assert_eq!(std::fs::read(&children).expect("child log"), b"child\n");

        let empty = Scratch::new("probe-empty");
        let log = empty.path("storage.log");
        let trace = empty.path("trace.jsonl");
        let children = empty.path("children.log");
        let mut command = probe_command(&exe);
        command
            .env("CTX_TEST_STORAGE_LOG", "")
            .env("CTX_TEST_STORAGE_TRACE", "")
            .env("CTX_TEST_CHILD_LOG", "");
        run_probe(command);
        assert!(
            !log.exists() && !trace.exists() && !children.exists(),
            "empty env wrote files"
        );

        let removed = Scratch::new("probe-removed");
        let log = removed.path("storage.log");
        let trace = removed.path("trace.jsonl");
        let children = removed.path("children.log");
        let mut command = probe_command(&exe);
        command
            .env_remove("CTX_TEST_STORAGE_LOG")
            .env_remove("CTX_TEST_STORAGE_TRACE")
            .env_remove("CTX_TEST_CHILD_LOG");
        run_probe(command);
        assert!(
            !log.exists() && !trace.exists() && !children.exists(),
            "removed env wrote files"
        );
    }
}
