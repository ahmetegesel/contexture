//! The test-only counting channel: the standing storage-call record, the census trace, and the
//! child-start record, each appended only when the environment names its file.

use std::io::Write;

use crate::sys::{env_bytes, path_of};

/// The number of raw lines whose first seven bytes are `action=`.
pub fn action_lines(bytes: &[u8]) -> usize {
    bytes
        .split(|&c| c == b'\n')
        .filter(|line| line.starts_with(b"action="))
        .count()
}

/// One storage call: the standing line and, when its file is named, the trace line.
pub fn storage_call(op: &[u8], args: &[Vec<u8>], writes: Option<usize>) {
    let log = env_bytes("CTX_TEST_STORAGE_LOG");
    if !log.is_empty() {
        let mut line = op.to_vec();
        if let Some(w) = writes {
            line.push(b' ');
            line.extend_from_slice(w.to_string().as_bytes());
        }
        line.push(b'\n');
        let _ = append(&log, &line);
    }
    let trace = env_bytes("CTX_TEST_STORAGE_TRACE");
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
    let log = env_bytes("CTX_TEST_CHILD_LOG");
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
    use super::{action_lines, child_start, storage_call};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Mutex, MutexGuard};

    static ENV: Mutex<()> = Mutex::new(());
    static NEXT: AtomicUsize = AtomicUsize::new(0);

    const VARS: [&str; 3] = [
        "CTX_TEST_STORAGE_LOG",
        "CTX_TEST_STORAGE_TRACE",
        "CTX_TEST_CHILD_LOG",
    ];

    struct Scratch {
        _lock: MutexGuard<'static, ()>,
        dir: PathBuf,
        cwd: Option<PathBuf>,
    }

    impl Scratch {
        fn new(label: &str) -> Scratch {
            let lock = ENV.lock().unwrap_or_else(|e| e.into_inner());
            for key in VARS {
                std::env::remove_var(key);
            }
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("ctx-count-{}-{label}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("test scratch");
            Scratch {
                _lock: lock,
                dir,
                cwd: None,
            }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.dir.join(name)
        }

        fn enter(&mut self) {
            self.cwd = Some(std::env::current_dir().expect("test cwd"));
            std::env::set_current_dir(&self.dir).expect("test cwd");
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            for key in VARS {
                std::env::remove_var(key);
            }
            if let Some(cwd) = self.cwd.take() {
                let _ = std::env::set_current_dir(cwd);
            }
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn args(items: &[&str]) -> Vec<Vec<u8>> {
        items.iter().map(|s| s.as_bytes().to_vec()).collect()
    }

    #[test]
    fn env_unset_is_inert() {
        let mut s = Scratch::new("unset");
        s.enter();
        storage_call(b"store.get", &args(&["unit", "u/state"]), None);
        storage_call(b"store.batch", &args(&["unit"]), Some(3));
        child_start();
        let entries: Vec<_> = std::fs::read_dir(&s.dir)
            .expect("test scratch")
            .map(|e| e.expect("test entry").file_name())
            .collect();
        assert!(entries.is_empty(), "unset env wrote {entries:?}");

        for key in VARS {
            std::env::set_var(key, "");
        }
        storage_call(b"store.list", &args(&["unit", "scope/"]), None);
        child_start();
        let entries: Vec<_> = std::fs::read_dir(&s.dir)
            .expect("test scratch")
            .map(|e| e.expect("test entry").file_name())
            .collect();
        assert!(entries.is_empty(), "empty env wrote {entries:?}");
    }

    #[test]
    fn standing_lines_are_exact() {
        let s = Scratch::new("standing");
        let log = s.path("storage.log");
        std::env::set_var("CTX_TEST_STORAGE_LOG", &log);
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
        std::env::set_var("CTX_TEST_STORAGE_TRACE", &trace);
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
        std::env::set_var("CTX_TEST_CHILD_LOG", &log);
        let mut c = std::process::Command::new("ctx-test-never-started");
        crate::entry::child(&mut c);
        drop(c);
        assert_eq!(std::fs::read(&log).expect("child log"), b"child\n");
        child_start();
        assert_eq!(std::fs::read(&log).expect("child log"), b"child\nchild\n");
    }
}
