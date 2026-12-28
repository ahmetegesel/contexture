//! Whether a child started on one thread inherits an inheritable handle created on another
//! thread on Windows, with explicit controls: an inheritable handle must print
//! `windows_thread_handles: inherited=true`, a non-inheritable one and a handle opened by
//! `std::fs` must print `windows_thread_handles: inherited=false`. On non-Windows the test
//! prints a skipped line and passes.
#![cfg(test)]

#[test]
fn windows_thread_handles() {
    #[cfg(windows)]
    {
        windows::run();
    }
    #[cfg(not(windows))]
    {
        use std::io::Write as _;
        let _ = std::io::stdout().write_all(b"windows_thread_handles: skipped (non-Windows)\n");
    }
}

#[cfg(windows)]
#[test]
#[ignore]
fn child_write_handle() {
    windows::child();
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::io::Write as _;
    use std::os::windows::io::AsRawHandle;
    use std::path::PathBuf;
    use std::process::{Command, Output, Stdio};
    use std::sync::mpsc;
    use std::thread;

    // windows-sys is a dependency of the storage and engine crates, not this package's test
    // target, so the three kernel32 calls the probe needs are declared textually.
    #[link(name = "kernel32")]
    extern "system" {
        fn CreatePipe(
            read_pipe: *mut Handle,
            write_pipe: *mut Handle,
            pipe_attributes: *mut c_void,
            size: u32,
        ) -> i32;
        fn SetHandleInformation(object: Handle, mask: u32, flags: u32) -> i32;
        fn WriteFile(
            file: Handle,
            buffer: *const c_void,
            bytes_to_write: u32,
            bytes_written: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        fn CloseHandle(object: Handle) -> i32;
    }

    type Handle = *mut c_void;

    const HANDLE_FLAG_INHERIT: u32 = 0x0000_0001;

    pub fn run() {
        let (handle_tx, handle_rx) = mpsc::channel::<usize>();
        let (close_tx, close_rx) = mpsc::channel::<()>();
        let creator = thread::spawn(move || {
            let (read, write) = inheritable_pipe();
            handle_tx
                .send(write as usize)
                .expect("thread B takes the pipe handle");
            let _ = close_rx.recv();
            close(read);
            close(write);
        });
        let spawner = thread::spawn(move || {
            let raw: usize = handle_rx.recv().expect("thread A creates the pipe");
            probe(raw as Handle)
        });
        let cross_thread = spawner.join().expect("thread B ends");
        report("thread A pipe, child started on thread B", cross_thread);
        let _ = close_tx.send(());
        creator.join().expect("thread A ends");

        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("windows-thread-handles");
        std::fs::create_dir_all(&dir).expect("the scratch folder");
        let path = dir.join(format!("file-{}.txt", std::process::id()));
        let file = std::fs::File::create(&path).expect("the scratch file");
        let std_inherited = probe(file.as_raw_handle());
        report("std::fs file handle", std_inherited);
        assert!(
            !std_inherited,
            "a handle opened by std::fs must not be inherited by the child"
        );
        assert_eq!(
            file.metadata().expect("the scratch file metadata").len(),
            0,
            "the child wrote nothing through the inherited handle"
        );
        drop(file);
        let _ = std::fs::remove_file(&path);

        let (read, write) = inheritable_pipe();
        let inheritable = probe(write);
        report("control: handle marked inheritable", inheritable);
        close(read);
        close(write);
        assert!(
            inheritable,
            "the explicit inheritable control must print inherited=true"
        );

        let (read, write) = non_inheritable_pipe();
        let non_inheritable = probe(write);
        report("control: handle marked non-inheritable", non_inheritable);
        close(read);
        close(write);
        assert!(
            !non_inheritable,
            "the explicit non-inheritable control must print inherited=false"
        );
    }

    pub fn child() {
        let args: Vec<String> = std::env::args().collect();
        let raw = args
            .iter()
            .position(|arg| arg == "--")
            .and_then(|at| args.get(at + 1))
            .expect("the child mode takes the decimal handle after --");
        let handle: usize = raw.parse().expect("the child handle is a decimal");
        let written = write_handle(handle as Handle);
        std::process::exit(if written { 0 } else { 3 });
    }

    fn pipe() -> (Handle, Handle) {
        let mut read: Handle = std::ptr::null_mut();
        let mut write: Handle = std::ptr::null_mut();
        // SAFETY: both pointers name live local slots and the attributes pointer is null
        let created = unsafe { CreatePipe(&mut read, &mut write, std::ptr::null_mut(), 0) };
        assert_ne!(created, 0, "CreatePipe failed");
        (read, write)
    }

    fn inheritable_pipe() -> (Handle, Handle) {
        let (read, write) = pipe();
        // SAFETY: write is an open pipe handle returned by CreatePipe
        let marked =
            unsafe { SetHandleInformation(write, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) };
        assert_ne!(marked, 0, "SetHandleInformation to inherit failed");
        (read, write)
    }

    fn non_inheritable_pipe() -> (Handle, Handle) {
        let (read, write) = pipe();
        // SAFETY: write is an open pipe handle returned by CreatePipe
        let cleared = unsafe { SetHandleInformation(write, HANDLE_FLAG_INHERIT, 0) };
        assert_ne!(cleared, 0, "SetHandleInformation to clear inherit failed");
        (read, write)
    }

    fn close(handle: Handle) {
        // SAFETY: handle is an open kernel handle owned by this test and closed once
        let _ = unsafe { CloseHandle(handle) };
    }

    fn write_handle(handle: Handle) -> bool {
        let byte = b"x";
        let mut written: u32 = 0;
        // SAFETY: handle is the raw value the child was handed, byte is live for the call,
        // and the overlapped pointer is null
        let ok = unsafe {
            WriteFile(
                handle,
                byte.as_ptr().cast::<c_void>(),
                1,
                &mut written,
                std::ptr::null_mut(),
            )
        };
        ok != 0
    }

    fn probe(handle: Handle) -> bool {
        let out = run_child(handle);
        match out.status.code() {
            Some(0) => true,
            Some(3) => false,
            other => panic!(
                "the child mode exited with {other:?}, stdout: {}, stderr: {}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        }
    }

    fn run_child(handle: Handle) -> Output {
        let exe = std::env::current_exe().expect("the test binary path");
        let raw = (handle as usize).to_string();
        Command::new(exe)
            .arg("--ignored")
            .arg("--exact")
            .arg("child_write_handle")
            .arg("--")
            .arg(raw)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .expect("the child test binary runs")
    }

    fn report(label: &str, inherited: bool) {
        let mut out = std::io::stdout();
        let _ = writeln!(out, "windows_thread_handles: {label}");
        let _ = writeln!(out, "windows_thread_handles: inherited={inherited}");
    }
}
