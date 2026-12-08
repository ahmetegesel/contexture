//! The installer's console: the prompts on one stream, stdout, and the answers read from the
//! console itself, `CONIN$` on Windows and `/dev/tty` under unix, with `CTX_INSTALL_TTY` naming a
//! planted file for tests and scripted runs. On Windows an interrupt handler owns Ctrl+C,
//! Ctrl+Break and a console close: it removes the init stage and exits 130, where the system's
//! default ends the process with 0xC000013A and leaves the stage behind. Under unix the default
//! action already ends the process with 130, so nothing is installed and the seam is unchanged.

use std::io::{BufRead, BufReader};

use ctx_storage::sys::{env_bytes, path_of};

/// The installer's terminal: the planted `CTX_INSTALL_TTY` file when set, else the console.
pub(crate) struct Tty {
    kind: Kind,
}

enum Kind {
    File(BufReader<std::fs::File>),
    #[cfg(windows)]
    Console(*mut std::ffi::c_void),
}

impl Drop for Tty {
    fn drop(&mut self) {
        #[cfg(windows)]
        if let Kind::Console(h) = &self.kind {
            // SAFETY: the handle is the console this module opened and closes once here
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(*h);
            }
        }
    }
}

/// Opens the installer's terminal: the `CTX_INSTALL_TTY` file when the variable names one, else
/// the console, and none when neither opens (a service, a CI shell, a container).
pub(crate) fn open() -> Option<Tty> {
    let planted = env_bytes("CTX_INSTALL_TTY");
    if !planted.is_empty() {
        return open_file(&planted);
    }
    #[cfg(unix)]
    {
        open_file(b"/dev/tty")
    }
    #[cfg(windows)]
    {
        open_console()
    }
    #[cfg(not(any(unix, windows)))]
    {
        None
    }
}

/// Opens one file as the terminal seam.
fn open_file(p: &[u8]) -> Option<Tty> {
    std::fs::File::open(path_of(p)).ok().map(|f| Tty {
        kind: Kind::File(BufReader::new(f)),
    })
}

/// Reads one answer, trimmed of blanks and line endings; none at end of input, a closed console,
/// or a read error, which the caller reads as a cancelled prompt.
pub(crate) fn read_answer(tty: &mut Tty) -> Option<Vec<u8>> {
    match &mut tty.kind {
        Kind::File(reader) => {
            let mut raw = String::new();
            match reader.read_line(&mut raw) {
                Ok(0) | Err(_) => None,
                Ok(_) => Some(trim(raw.as_bytes())),
            }
        }
        #[cfg(windows)]
        Kind::Console(h) => read_console(*h),
    }
}

/// The blanks and line endings an answer's ends drop.
fn trim(b: &[u8]) -> Vec<u8> {
    let start = b
        .iter()
        .position(|&c| c != b' ' && c != b'\t')
        .unwrap_or(b.len());
    let end = b
        .iter()
        .rposition(|&c| c != b' ' && c != b'\t' && c != b'\r' && c != b'\n')
        .map(|i| i + 1)
        .unwrap_or(start);
    b[start..end].to_vec()
}

/// The console opened through `CONIN$`, so the answer comes from the console even when stdin is
/// redirected; none when the process has no console.
#[cfg(windows)]
fn open_console() -> Option<Tty> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::GENERIC_READ;
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    let wide: Vec<u16> = std::ffi::OsStr::new("CONIN$")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: wide is a NUL terminated name that outlives the call; a null or invalid handle is
    // checked before it is stored
    let h = unsafe {
        CreateFileW(
            wide.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null_mut(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if h.is_null() || h == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
        return None;
    }
    Some(Tty {
        kind: Kind::Console(h),
    })
}

/// Reads one answer through `ReadConsoleW`; none at a closed console or a read failure, which
/// reads as end of input.
#[cfg(windows)]
fn read_console(h: *mut std::ffi::c_void) -> Option<Vec<u8>> {
    use windows_sys::Win32::System::Console::ReadConsoleW;
    let mut buf = [0u16; 4096];
    let mut read = 0u32;
    // SAFETY: the handle is the console opened for read and buf is a writable array of that many
    // UTF-16 units; read is written with the count taken
    let ok = unsafe {
        ReadConsoleW(
            h,
            buf.as_mut_ptr() as *mut std::ffi::c_void,
            buf.len() as u32,
            &mut read,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || read == 0 {
        return None;
    }
    let text = String::from_utf16_lossy(&buf[..read as usize]);
    Some(trim(text.as_bytes()))
}

/// The init stage an interrupt cleans, when one is armed.
#[cfg(windows)]
static STAGE: std::sync::Mutex<Option<Vec<u8>>> = std::sync::Mutex::new(None);

/// Arms the interrupt handler with the stage to remove. On Windows Ctrl+C, Ctrl+Break and a
/// console close remove the stage and exit 130 within the console's five second close budget; a
/// failed install leaves the system's default behavior. Under unix the default action already
/// ends the process with 130 and no handler is installed.
pub(crate) fn install(stage: &[u8]) {
    #[cfg(windows)]
    {
        if let Ok(mut held) = STAGE.lock() {
            *held = Some(stage.to_vec());
        }
        // SAFETY: the handler carries the system's own signature; a failed install leaves the
        // default console behavior
        unsafe {
            windows_sys::Win32::System::Console::SetConsoleCtrlHandler(Some(handler), 1);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = stage;
    }
}

/// Clears the handler and the stage once the workspace has landed, so a late interrupt runs the
/// console's default behavior instead of exiting 130 after a successful install.
pub(crate) fn disarm() {
    #[cfg(windows)]
    {
        // SAFETY: removes the one handler this module installed; a failed remove is harmless
        unsafe {
            windows_sys::Win32::System::Console::SetConsoleCtrlHandler(Some(handler), 0);
        }
        if let Ok(mut held) = STAGE.lock() {
            *held = None;
        }
    }
    #[cfg(not(windows))]
    {}
}

/// The console control handler: a close, interrupt or break removes the stage within the console's
/// close budget and exits 130. A stage too large to remove inside the budget is cut short and leaves
/// what it did not reach, which the next init's dead-stage sweep clears.
#[cfg(windows)]
unsafe extern "system" fn handler(ctrl: u32) -> i32 {
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_CLOSE_EVENT, CTRL_C_EVENT};
    if ctrl == CTRL_C_EVENT || ctrl == CTRL_BREAK_EVENT || ctrl == CTRL_CLOSE_EVENT {
        if let Ok(held) = STAGE.lock() {
            if let Some(p) = held.as_ref() {
                // the system gives a close handler about five seconds; four leaves room to exit 130
                remove_within(p, std::time::Duration::from_secs(4));
            }
        }
        ctx_storage::sys::exit_now(130);
    }
    0
}

/// Removes a stage within a budget, so the handler exits 130 before the system ends it: the removal
/// runs on its own thread and the handler waits at most the budget for it. A thread the system
/// refuses leaves the stage for the next init's sweep and still exits at the budget.
#[cfg(windows)]
fn remove_within(p: &[u8], budget: std::time::Duration) {
    let stage = p.to_vec();
    let (tx, rx) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("ctx-init-cleanup".to_string())
        .spawn(move || {
            let _ = ctx_storage::sys::remove_tree(&stage);
            let _ = tx.send(());
        });
    if spawned.is_ok() {
        let _ = rx.recv_timeout(budget);
    }
}

#[cfg(test)]
mod tests {
    use super::{disarm, install, open, read_answer};
    use std::io::Write;

    #[test]
    fn the_file_seam_reads_a_planted_answer_and_its_end() {
        let at = std::env::temp_dir().join(format!("ctx-console-{}-answer", std::process::id()));
        let _ = std::fs::remove_file(&at);
        {
            let mut f = std::fs::File::create(&at).expect("the answer file is writable");
            f.write_all(b"  yes \r\n").expect("the answer is written");
        }
        std::env::set_var(
            "CTX_INSTALL_TTY",
            ctx_storage::sys::path_of(&ctx_storage::sys::os_bytes(at.as_os_str())),
        );
        let mut tty = open().expect("the seam opens the planted file");
        assert_eq!(read_answer(&mut tty), Some(b"yes".to_vec()));
        assert_eq!(read_answer(&mut tty), None);
        std::env::remove_var("CTX_INSTALL_TTY");
        let _ = std::fs::remove_file(&at);
    }

    #[test]
    fn the_handler_arms_and_clears() {
        install(b"/ctx-stage-with-no-workspace");
        disarm();
    }

    #[cfg(windows)]
    #[test]
    fn the_bounded_cleanup_removes_a_stage() {
        let at = std::env::temp_dir().join(format!("ctx-console-{}-stage", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(at.join("drawer/laws")).expect("the stage is creatable");
        std::fs::write(at.join("drawer/laws/core.md"), b"x\n").expect("the file is writable");
        let bytes = ctx_storage::sys::os_bytes(at.as_os_str());
        super::remove_within(&bytes, std::time::Duration::from_secs(4));
        assert!(!at.exists(), "the bounded cleanup removes the stage");
    }
}
