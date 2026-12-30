//! Host helpers: paths as bytes, the shell's file tests, its working folder, and the
//! listing order of a shell glob.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// One system string's bytes, unix's own encoding.
#[cfg(unix)]
pub fn os_bytes(s: &OsStr) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    s.as_bytes().to_vec()
}

/// The host's path bytes as the runtime's one spelling: a verbatim prefix stripped, every
/// backslash a slash, and the drive letter of an argument shaped like a drive root (`x:/`)
/// uppercased. Every other argument keeps its own bytes, so a ref token `a:b#x` reaches its verb
/// as given; the CLI decodes every argument through this one spelling, so a non-path value shaped
/// like a drive root is read as one. The encoded bytes survive; only that drive letter's case
/// changes.
#[cfg(windows)]
pub fn os_bytes(s: &OsStr) -> Vec<u8> {
    spell(s.as_encoded_bytes())
}

/// One path in the runtime's spelling, read from bytes: a verbatim prefix stripped, every
/// backslash a slash, and the drive letter of a drive root uppercased. It never builds an
/// [`OsStr`], so a configuration-sourced path can be decoded through it without first being
/// trusted as encoded bytes; [`path_of`] keeps that trust for the runtime's own paths.
#[cfg(windows)]
fn spell(b: &[u8]) -> Vec<u8> {
    let b = if let Some(rest) = b.strip_prefix(b"\\\\?\\UNC\\") {
        [&b"//"[..], rest].concat()
    } else {
        b.strip_prefix(b"\\\\?\\").unwrap_or(b).to_vec()
    };
    let mut v: Vec<u8> = b
        .iter()
        .map(|&c| if c == b'\\' { b'/' } else { c })
        .collect();
    if v.len() > 2 && v[1] == b':' && v[0].is_ascii_lowercase() && v[2] == b'/' {
        v[0] = v[0].to_ascii_uppercase();
    }
    v
}

/// A path read from data (the workspace configuration, a stored source) as the one spelling
/// reads it: unix keeps its bytes; Windows applies the one spelling with a malformed byte
/// replaced, so a backslash spelling of a drive path compares and installs as the same folder the
/// CLI would enter and the decoded text is always valid.
pub fn decode_path(p: &[u8]) -> Vec<u8> {
    #[cfg(windows)]
    {
        // A configuration file is text, but a malformed byte must never reach the unchecked
        // conversion in path_of; the lossy form is valid UTF-8 and so valid encoded bytes.
        match std::str::from_utf8(p) {
            Ok(_) => spell(p),
            Err(_) => spell(String::from_utf8_lossy(p).as_bytes()),
        }
    }
    #[cfg(not(windows))]
    {
        p.to_vec()
    }
}

/// A path shape the one spelling refuses before any filesystem call: a drive-relative path, which
/// is read against the drive's current folder rather than the one written, and a device path,
/// which names no drive or share at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadPath {
    /// the drive letter and colon are followed by a name, never a separator (`C:work`)
    DriveRelative,
    /// the path names a device (the dot-device, the ?? device prefix, and GLOBALROOT forms)
    Device,
}

impl BadPath {
    /// The refusal message naming the shape and, for a drive-relative path, its absolute form.
    pub fn refusal(self, p: &[u8]) -> Vec<u8> {
        match self {
            BadPath::DriveRelative => q(&[
                b"the path ",
                p,
                b" is drive-relative; write its absolute form ",
                &absolute_form(p),
                b" (a drive letter, a colon, and a separator)",
            ]),
            BadPath::Device => q(&[
                b"the path ",
                p,
                b" names a device; a workspace path names a drive or a UNC share, never the dot-device, the ?? device prefix, or GLOBALROOT form",
            ]),
        }
    }
}

/// The absolute form of a drive-relative path: the separator inserted after the colon and the
/// drive letter uppercased as the one spelling writes it.
fn absolute_form(p: &[u8]) -> Vec<u8> {
    let mut v = p.to_vec();
    if v.len() >= 2 && v[1] == b':' {
        if v[0].is_ascii_lowercase() {
            v[0] = v[0].to_ascii_uppercase();
        }
        v.insert(2, b'/');
    }
    v
}

/// The path's refused shape, if it carries one. The classifier reads bytes, so a unit case can
/// prove it on any host; the callers that enter a path apply it on Windows.
pub fn bad_path(p: &[u8]) -> Option<BadPath> {
    if p.len() >= 2 && p[0].is_ascii_alphabetic() && p[1] == b':' && (p.len() == 2 || p[2] != b'/')
    {
        return Some(BadPath::DriveRelative);
    }
    let device = p.starts_with(b"//./")
        || p == b"//."
        || p.starts_with(b"//?/")
        || p.starts_with(b"//??/")
        || p.starts_with(b"/??/")
        || p.eq_ignore_ascii_case(b"GLOBALROOT")
        || starts_ci(p, b"GLOBALROOT/");
    device.then_some(BadPath::Device)
}

/// Whether the bytes open with the prefix, ignoring ASCII case.
fn starts_ci(p: &[u8], prefix: &[u8]) -> bool {
    p.len() >= prefix.len() && p[..prefix.len()].eq_ignore_ascii_case(prefix)
}

/// The longest workspace path a child can start in on Windows: MAX_PATH holds 260 characters with
/// the terminating NUL, so 259 remain for the folder.
pub const MAX_WORKSPACE: usize = 259;

/// The refusal for a workspace path or its runtime anchor past the child-start limit, none when
/// it fits. The limit is Windows's (CreateProcessW's current folder is a MAX_PATH field even with
/// long paths enabled); every host applies it, so a workspace shared through git reads the same
/// everywhere.
pub fn long_path_refusal(what: &[u8], p: &[u8]) -> Option<Vec<u8>> {
    if p.len() <= MAX_WORKSPACE {
        return None;
    }
    Some(q(&[
        what,
        b" ",
        p,
        b" is ",
        p.len().to_string().as_bytes(),
        b" characters, past the child-start limit of 259: a child started in a folder past 259 cannot start, since its current folder is a MAX_PATH field; move the workspace up, or enable long paths for the tools that honor them",
    ]))
}

/// A path's bytes as a host path, unix's own encoding.
#[cfg(unix)]
pub fn path_of(b: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    PathBuf::from(OsStr::from_bytes(b))
}

/// The Windows twin of the path conversion: the bytes the runtime writes, the unchecked OsStr
/// conversion std documents as sound for them.
#[cfg(windows)]
pub fn path_of(b: &[u8]) -> PathBuf {
    // SAFETY: the bytes are os_bytes output, decode_path output (valid UTF-8), or ASCII, the
    // documented sound input of from_encoded_bytes_unchecked; std accepts the slashes and adds
    // the long path prefix itself
    PathBuf::from(unsafe { OsStr::from_encoded_bytes_unchecked(b) })
}

/// The suffix a placed native entry carries on this host.
pub const EXE_SUFFIX: &str = if cfg!(windows) { ".exe" } else { "" };

/// The path a placed native entry is stored at: its bare name plus the host's suffix.
pub fn placed(p: &[u8]) -> Vec<u8> {
    cat(p, EXE_SUFFIX.as_bytes())
}

/// The raw error a rename across file systems answers: EXDEV on unix, ERROR_NOT_SAME_DEVICE on
/// Windows.
pub const CROSS_VOLUME: i32 = if cfg!(windows) { 17 } else { 18 };

/// The environment variable's value, empty when unset.
pub fn env_bytes(name: &str) -> Vec<u8> {
    std::env::var_os(name)
        .map(|v| os_bytes(&v))
        .unwrap_or_default()
}

/// Sleep in slices of at most the time left until hold has passed on the clock now reads:
/// a sleep that stretches cannot stretch the hold past its wall time. The product passes
/// the monotonic clock and the thread sleep; tests pass a slow clock and a recording sleep.
pub fn hold_by_clock(
    hold: std::time::Duration,
    mut now: impl FnMut() -> std::time::Instant,
    mut sleep: impl FnMut(std::time::Duration),
) {
    let start = now();
    loop {
        let elapsed = now().saturating_duration_since(start);
        if elapsed >= hold {
            return;
        }
        sleep((hold - elapsed).min(std::time::Duration::from_millis(10)));
    }
}

/// The pieces joined as the shell joins "$a$b$c".
pub fn q(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// `a` then `b` joined as the shell joins "$a$b".
pub fn cat(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(a.len() + b.len());
    v.extend_from_slice(a);
    v.extend_from_slice(b);
    v
}

/// test -e: the path exists, a symbolic link followed.
pub fn exists(p: &[u8]) -> bool {
    fs::metadata(path_of(p)).is_ok()
}

/// test -f: a regular file, a symbolic link followed.
pub fn is_file(p: &[u8]) -> bool {
    fs::metadata(path_of(p))
        .map(|m| m.is_file())
        .unwrap_or(false)
}

/// test -d: a folder, a symbolic link followed.
pub fn is_dir(p: &[u8]) -> bool {
    fs::metadata(path_of(p))
        .map(|m| m.is_dir())
        .unwrap_or(false)
}

#[cfg(unix)]
fn access(p: &[u8], mode: i32) -> bool {
    use std::os::unix::ffi::OsStrExt;
    extern "C" {
        fn access(
            path: *const std::os::raw::c_char,
            mode: std::os::raw::c_int,
        ) -> std::os::raw::c_int;
    }
    let Ok(c) = std::ffi::CString::new(OsStr::from_bytes(p).as_bytes()) else {
        return false;
    };
    // SAFETY: c is a NUL terminated path that outlives the call
    unsafe { access(c.as_ptr(), mode) == 0 }
}

#[cfg(windows)]
const FILE_ADD_FILE: u32 = 0x0000_0002;
#[cfg(windows)]
const GENERIC_WRITE: u32 = 0x4000_0000;
#[cfg(windows)]
const FILE_SHARE_ALL: u32 = 0x0000_0007;
#[cfg(windows)]
const OPEN_EXISTING: u32 = 3;
#[cfg(windows)]
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
#[cfg(windows)]
const INVALID_HANDLE_VALUE: *mut std::ffi::c_void = -1isize as *mut std::ffi::c_void;

#[cfg(windows)]
extern "system" {
    fn CreateFileW(
        file_name: *const u16,
        desired_access: u32,
        share_mode: u32,
        security_attributes: *mut std::ffi::c_void,
        creation_disposition: u32,
        flags_and_attributes: u32,
        template_file: *mut std::ffi::c_void,
    ) -> *mut std::ffi::c_void;
    fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
}

/// Whether a folder grants a write without writing one: the folder is opened asking the add-file
/// right, which only a writable folder grants, and the handle is closed at once.
#[cfg(windows)]
fn writable_dir(p: &[u8]) -> bool {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path_of(p)
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: wide is a NUL terminated path that outlives the call; a null or invalid handle is
    // checked before CloseHandle runs
    let h = unsafe {
        CreateFileW(
            wide.as_ptr(),
            FILE_ADD_FILE,
            FILE_SHARE_ALL,
            std::ptr::null_mut(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            std::ptr::null_mut(),
        )
    };
    if h.is_null() || h == INVALID_HANDLE_VALUE {
        return false;
    }
    // SAFETY: h is the valid handle just opened and is closed once here
    unsafe {
        CloseHandle(h);
    }
    true
}

/// Whether a file grants a write without writing it: opened asking for write access, then closed.
#[cfg(windows)]
fn writable_file(p: &[u8]) -> bool {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path_of(p)
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: wide is a NUL terminated path that outlives the call; a null or invalid handle is
    // checked before CloseHandle runs
    let h = unsafe {
        CreateFileW(
            wide.as_ptr(),
            GENERIC_WRITE,
            FILE_SHARE_ALL,
            std::ptr::null_mut(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if h.is_null() || h == INVALID_HANDLE_VALUE {
        return false;
    }
    // SAFETY: h is the valid handle just opened and is closed once here
    unsafe {
        CloseHandle(h);
    }
    true
}

/// test -w off unix: a folder asked for the add-file right, a file opened for write and closed,
/// so a read-only folder reads unwritable instead of merely existing.
#[cfg(windows)]
fn access(p: &[u8], mode: i32) -> bool {
    if mode != 2 {
        return exists(p);
    }
    if is_dir(p) {
        return writable_dir(p);
    }
    if is_file(p) {
        return writable_file(p);
    }
    false
}

/// test -w on a host with neither unix permissions nor Windows ACLs: the entry exists.
#[cfg(not(any(unix, windows)))]
fn access(p: &[u8], _mode: i32) -> bool {
    exists(p)
}

/// test -r
pub fn readable(p: &[u8]) -> bool {
    access(p, 4)
}

/// test -x
pub fn searchable(p: &[u8]) -> bool {
    access(p, 1)
}

/// test -w
pub fn writable(p: &[u8]) -> bool {
    access(p, 2)
}

/// The entry's own metadata, a symbolic link not followed.
pub fn lstat(p: &[u8]) -> Option<fs::Metadata> {
    fs::symlink_metadata(path_of(p)).ok()
}

/// test -h: a symbolic link.
pub fn is_link(p: &[u8]) -> bool {
    lstat(p)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

/// Whether the entry is a reparse point: a symbolic link on either host, and off unix any
/// junction or other reparse point a write would follow. The init guards read this, not
/// [`is_link`], so a Windows junction cannot pass as a plain folder.
pub fn is_reparse(p: &[u8]) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        lstat(p)
            .map(|m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        is_link(p)
    }
}

/// mkdir -p: the folder and its parents made, an existing folder (or a link to one) kept.
pub fn mkdir_p(p: &[u8]) -> bool {
    fs::create_dir_all(path_of(p)).is_ok()
}

/// The names one folder holds, in its read order (the order find and a walk of it meet them);
/// none when it cannot be read.
pub fn names(dir: &[u8]) -> Option<Vec<Vec<u8>>> {
    let rd = fs::read_dir(path_of(dir)).ok()?;
    Some(
        rd.filter_map(|e| e.ok())
            .map(|e| os_bytes(&e.file_name()))
            .collect(),
    )
}

/// `kill -0 <pid>`: the digits name a live process this user may signal (the shell's builtin
/// takes a number past the pid range as no process).
#[cfg(unix)]
pub fn alive(pid: &[u8]) -> bool {
    extern "C" {
        fn kill(pid: i32, sig: std::os::raw::c_int) -> std::os::raw::c_int;
    }
    let Some(n) = std::str::from_utf8(pid)
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
    else {
        return false;
    };
    if n > i32::MAX as u64 {
        return false;
    }
    // SAFETY: signal 0 only probes the pid, it delivers nothing
    unsafe { kill(n as i32, 0) == 0 }
}

#[cfg(windows)]
const SYNCHRONIZE: u32 = 0x0010_0000;

/// `kill -0 <pid>` on Windows: the pid names a live process this user may query, a handle
/// opened and waited on; a pid that is not a number reads dead.
#[cfg(windows)]
pub fn alive(pid: &[u8]) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    let Some(n) = std::str::from_utf8(pid)
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
    else {
        return false;
    };
    // SAFETY: OpenProcess reads the process table; a null handle is checked before use
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, n) };
    if h.is_null() {
        return false;
    }
    // SAFETY: the handle is live and was checked above
    let live = unsafe { WaitForSingleObject(h, 0) == WAIT_TIMEOUT };
    // SAFETY: the handle is live and closed once here
    unsafe {
        CloseHandle(h);
    }
    live
}

/// The slack the Windows reuse rule gives a process that started after the file that names it,
/// in FILETIME units.
#[cfg(any(windows, test))]
const REUSE_SLACK_100NS: u64 = 50_000_000;

/// Whether the pid names a live process that could be the writer whose file this is: the plain
/// liveness above, and off unix the process's creation time against the file's modified time,
/// so a pid another process took more than five seconds after the file was written reads dead.
#[cfg(unix)]
pub fn alive_since(pid: &[u8], _file: &[u8]) -> bool {
    alive(pid)
}

/// The Windows liveness above with the process's creation time: a pid another process took
/// more than five seconds after the file was written reads dead.
#[cfg(windows)]
pub fn alive_since(pid: &[u8], file: &[u8]) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    let Some(n) = std::str::from_utf8(pid)
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
    else {
        return false;
    };
    // SAFETY: OpenProcess reads the process table; a null handle is checked before use
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, n) };
    if h.is_null() {
        // SAFETY: GetLastError reads the calling thread's last error, with no preconditions
        let err = unsafe { windows_sys::Win32::Foundation::GetLastError() };
        return err == windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED;
    }
    let mut created = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut exited = created;
    let mut kernel = created;
    let mut user = created;
    // SAFETY: the handle is live and the four records are writable
    let read =
        unsafe { GetProcessTimes(h, &mut created, &mut exited, &mut kernel, &mut user) != 0 };
    // SAFETY: the handle is live and was checked above
    let live = unsafe { WaitForSingleObject(h, 0) == WAIT_TIMEOUT };
    // SAFETY: the handle is live and closed once here
    unsafe {
        CloseHandle(h);
    }
    if !live {
        return false;
    }
    if !read {
        return true;
    }
    let Some(f) = file_time(file) else {
        return true;
    };
    let Some(p) = filetime_us(created) else {
        return true;
    };
    p <= f + REUSE_SLACK_100NS
}

/// A lock holder's process start time in FILETIME units, none when the pid names no process
/// this user may query.
#[cfg(windows)]
pub fn start_token(pid: &[u8]) -> Option<u64> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    let n = std::str::from_utf8(pid).ok()?.parse::<u32>().ok()?;
    // SAFETY: OpenProcess reads the process table; a null handle is checked before use
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, n) };
    if h.is_null() {
        return None;
    }
    let mut created = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut exited = created;
    let mut kernel = created;
    let mut user = created;
    // SAFETY: the handle is live and the four records are writable
    let read =
        unsafe { GetProcessTimes(h, &mut created, &mut exited, &mut kernel, &mut user) != 0 };
    // SAFETY: the handle is live and was checked above
    unsafe {
        CloseHandle(h);
    }
    read.then_some(((created.dwHighDateTime as u64) << 32) | created.dwLowDateTime as u64)
}

/// This process's start time in FILETIME units, none when the host will not tell it.
#[cfg(windows)]
pub fn own_start_token() -> Option<u64> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let mut created = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut exited = created;
    let mut kernel = created;
    let mut user = created;
    // SAFETY: GetCurrentProcess returns the calling process's pseudo handle, with no failure
    let current = unsafe { GetCurrentProcess() };
    // SAFETY: the pseudo handle is always the calling process's; the four records are writable
    let read =
        unsafe { GetProcessTimes(current, &mut created, &mut exited, &mut kernel, &mut user) != 0 };
    read.then_some(((created.dwHighDateTime as u64) << 32) | created.dwLowDateTime as u64)
}

/// The start time a lock's file names, none when it names none or the write was torn.
#[cfg(windows)]
fn start_token_held(file: &[u8]) -> Option<u64> {
    let b = fs::read(path_of(file)).ok()?;
    std::str::from_utf8(b.strip_suffix(b"\n")?)
        .ok()?
        .parse::<u64>()
        .ok()
}

/// A lock holder's start time off Windows: the lock carries none, so there is none to read.
#[cfg(not(windows))]
pub fn start_token(_pid: &[u8]) -> Option<u64> {
    None
}

/// This process's start time off Windows: the lock carries none.
#[cfg(not(windows))]
pub fn own_start_token() -> Option<u64> {
    None
}

/// Whether the pid names the live process that holds the lock: the plain liveness, and on
/// Windows the holder's process start time against the lock's `start` file, so a pid another
/// process reused never holds the lock. A lock carrying no start file (an older writer's, or
/// one whose start write was torn) keeps the five second reuse rule of [`alive_since`].
pub fn alive_lock(pid: &[u8], lock: &[u8]) -> bool {
    #[cfg(windows)]
    {
        if let Some(token) = start_token_held(&q(&[lock, b"/start"])) {
            return match start_token(pid) {
                Some(live) => live == token,
                None => alive_since(pid, &q(&[lock, b"/pid"])),
            };
        }
    }
    alive_since(pid, &q(&[lock, b"/pid"]))
}

/// A file's modified time in FILETIME units (100 ns since 1601), none when it cannot be read.
#[cfg(windows)]
fn file_time(file: &[u8]) -> Option<u64> {
    let m = fs::metadata(path_of(file)).ok()?;
    let t = m.modified().ok()?;
    let d = t.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some((d.as_secs() + 11_644_473_600) * 10_000_000 + d.subsec_nanos() as u64 / 100)
}

/// One FILETIME as the 100 ns count since 1601.
#[cfg(windows)]
fn filetime_us(t: windows_sys::Win32::Foundation::FILETIME) -> Option<u64> {
    Some(((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64)
}

/// `kill -0 <pid>` on a host with neither unix signals nor the Windows process API: no process
/// is proved live.
#[cfg(not(any(unix, windows)))]
pub fn alive(_pid: &[u8]) -> bool {
    false
}

/// The file mode bits a new file takes under the process umask (0666 less the umask), as a
/// shell's chmod "$(umask -S | tr -d x)" sets them.
///
/// # Errors
///
/// Returns the operating system's error when the file exists or cannot be created.
#[cfg(unix)]
pub fn create_new(p: &[u8]) -> std::io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o666)
        .open(path_of(p))
}

/// A new file that must not exist yet.
///
/// # Errors
///
/// Returns the operating system's error when the file exists or cannot be created.
#[cfg(not(unix))]
pub fn create_new(p: &[u8]) -> std::io::Result<fs::File> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path_of(p))
}

/// fsync of a folder, so the entries just made in it reach the disk, its answer left to the
/// caller (some file systems refuse a folder's sync). A plain fsync, never the full flush
/// File::sync_all issues on macOS, which the caller's later full sync of a file brings.
#[cfg(unix)]
pub fn sync_dir(p: &[u8]) -> bool {
    use std::os::unix::io::AsRawFd;
    extern "C" {
        fn fsync(fd: std::os::raw::c_int) -> std::os::raw::c_int;
    }
    let Ok(f) = fs::File::open(path_of(p)) else {
        return false;
    };
    // SAFETY: the descriptor is the open folder's, alive until f drops after the call
    unsafe { fsync(f.as_raw_fd()) == 0 }
}

/// A folder's entries synced off unix: Windows has no folder sync, so the answer is true and
/// the file's own sync carries the durability.
#[cfg(not(unix))]
pub fn sync_dir(_p: &[u8]) -> bool {
    true
}

/// The two paths name one folder: the same bytes, or (through a link, or another case of a
/// case insensitive volume) the same device and inode.
#[cfg(unix)]
pub fn same_dir(a: &[u8], b: &[u8]) -> bool {
    use std::os::unix::fs::MetadataExt;
    if a == b {
        return true;
    }
    match (fs::metadata(path_of(a)), fs::metadata(path_of(b))) {
        (Ok(x), Ok(y)) => x.is_dir() && y.is_dir() && x.dev() == y.dev() && x.ino() == y.ino(),
        _ => false,
    }
}

/// The two paths name one folder off unix: the same bytes, or the same file identity through
/// the host's own call.
#[cfg(not(unix))]
pub fn same_dir(a: &[u8], b: &[u8]) -> bool {
    if a == b {
        return true;
    }
    if a.is_empty() || b.is_empty() {
        return false;
    }
    matches!((fs::canonicalize(path_of(a)), fs::canonicalize(path_of(b))), (Ok(x), Ok(y)) if x == y)
        || same_path_spelling(a, b)
}

/// Whether two Windows path spellings name one folder once the drive case, the separators and
/// a trailing separator are set aside: the fallback when a side cannot be canonicalized, since
/// a folder that does not exist still has one spelling.
#[cfg(not(unix))]
fn same_path_spelling(a: &[u8], b: &[u8]) -> bool {
    #[cfg(windows)]
    {
        eq_ci(&normalized_path(a), &normalized_path(b))
    }
    #[cfg(not(any(unix, windows)))]
    {
        normalized_path(a) == normalized_path(b)
    }
}

#[cfg(not(unix))]
fn normalized_path(p: &[u8]) -> Vec<u8> {
    let slashed: Vec<u8> = p
        .iter()
        .map(|&c| if c == b'\\' { b'/' } else { c })
        .collect();
    let mut v = logical(&slashed);
    if v.len() > 1 && v[1] == b':' && v[0].is_ascii_lowercase() {
        v[0] = v[0].to_ascii_uppercase();
    }
    if v.last() == Some(&b'/') && !is_root(&v) {
        v.pop();
    }
    v
}

/// A folder only this user reaches, as mktemp -d makes one.
///
/// # Errors
///
/// Returns the operating system's error when the folder exists or cannot be made.
#[cfg(unix)]
pub fn mkdir_private(p: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(path_of(p))
}

/// A private folder beside the caller's files.
///
/// # Errors
///
/// Returns the operating system's error when the folder exists or cannot be made.
#[cfg(not(unix))]
pub fn mkdir_private(p: &[u8]) -> std::io::Result<()> {
    fs::create_dir(path_of(p))
}

/// The six letters and digits a mktemp template's tail takes.
pub fn temp_tail() -> Vec<u8> {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};
    static SEED: AtomicU64 = AtomicU64::new(0);
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut x = SEED.fetch_add(0x9e37_79b9_7f4a_7c15, Ordering::Relaxed)
        ^ nanos
        ^ ((std::process::id() as u64) << 32);
    let mut out = Vec::with_capacity(6);
    for _ in 0..6 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        out.push(ABC[(x % ABC.len() as u64) as usize]);
    }
    out
}

/// A rename, or off unix a rename whose destination a sharing process holds retried with a
/// doubling wait from 1 ms within 2 s (errors 5, 32, and 33); the error answers as it stands
/// once the budget is spent, so a refusal never leaves a torn file.
///
/// # Errors
///
/// Returns the operating system's error when the rename cannot be made, off unix after the
/// sharing-violation retries are spent.
pub fn replace(from: &[u8], to: &[u8]) -> std::io::Result<()> {
    replace_with(
        from,
        to,
        std::time::Duration::from_secs(2),
        std::time::Duration::from_millis(250),
    )
}

/// A rename with the sharing retry's budget and backoff cap handed in as values.
///
/// # Errors
///
/// Returns the operating system's error when the rename cannot be made, off unix after the
/// sharing-violation retries are spent.
pub fn replace_with(
    from: &[u8],
    to: &[u8],
    budget: std::time::Duration,
    cap: std::time::Duration,
) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        let _ = (budget, cap);
        fs::rename(path_of(from), path_of(to))
    }
    #[cfg(windows)]
    {
        let start = std::time::Instant::now();
        let mut wait = std::time::Duration::from_millis(1);
        loop {
            match fs::rename(path_of(from), path_of(to)) {
                Ok(()) => return Ok(()),
                Err(e)
                    if matches!(e.raw_os_error(), Some(5) | Some(32) | Some(33))
                        && start.elapsed() < budget =>
                {
                    std::thread::sleep(wait);
                    wait = (wait * 2).min(cap);
                }
                Err(e) => return Err(e),
            }
        }
    }
}

/// mv: a rename, or across file systems a copy of the entry (its mode and times kept) and the
/// removal of the source.
pub fn move_entry(from: &[u8], to: &[u8]) -> bool {
    move_entry_with(
        from,
        to,
        std::time::Duration::from_secs(2),
        std::time::Duration::from_millis(250),
    )
}

/// mv with the sharing retry's budget and backoff cap handed in as values: a rename, or across
/// file systems a copy of the entry and the removal of the source under the same values.
pub fn move_entry_with(
    from: &[u8],
    to: &[u8],
    budget: std::time::Duration,
    cap: std::time::Duration,
) -> bool {
    match replace_with(from, to, budget, cap) {
        Ok(()) => true,
        Err(e) if e.raw_os_error() == Some(CROSS_VOLUME) => {
            copy_tree(from, to) && remove_tree_with(from, budget, cap)
        }
        Err(_) => false,
    }
}

/// rm -f of one file, off unix under the same retry as a replace.
pub fn remove_file(p: &[u8]) -> bool {
    remove_file_with(
        p,
        std::time::Duration::from_secs(2),
        std::time::Duration::from_millis(250),
    )
}

/// rm -f of one file with the sharing retry's budget and backoff cap handed in as values.
pub fn remove_file_with(p: &[u8], budget: std::time::Duration, cap: std::time::Duration) -> bool {
    #[cfg(unix)]
    {
        let _ = (budget, cap);
        match fs::remove_file(path_of(p)) {
            Ok(()) => true,
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        }
    }
    #[cfg(windows)]
    {
        let start = std::time::Instant::now();
        let mut wait = std::time::Duration::from_millis(1);
        loop {
            match fs::remove_file(path_of(p)) {
                Ok(()) => return true,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
                Err(e)
                    if matches!(e.raw_os_error(), Some(5) | Some(32) | Some(33))
                        && start.elapsed() < budget =>
                {
                    std::thread::sleep(wait);
                    wait = (wait * 2).min(cap);
                }
                Err(_) => return false,
            }
        }
    }
}

/// cp -pR of one entry: a folder with its entries, a file with its mode and times, a link as a
/// link.
pub fn copy_tree(from: &[u8], to: &[u8]) -> bool {
    let Some(m) = lstat(from) else { return false };
    let ft = m.file_type();
    if ft.is_symlink() {
        #[cfg(unix)]
        {
            let Ok(t) = fs::read_link(path_of(from)) else {
                return false;
            };
            return std::os::unix::fs::symlink(t, path_of(to)).is_ok();
        }
        #[cfg(not(unix))]
        return false;
    }
    if ft.is_dir() {
        if fs::create_dir(path_of(to)).is_err() {
            return false;
        }
        for n in names(from).unwrap_or_default() {
            if !copy_tree(&[from, b"/", &n].concat(), &[to, b"/", &n].concat()) {
                return false;
            }
        }
        return fs::set_permissions(path_of(to), m.permissions()).is_ok();
    }
    copy_file(from, to)
}

/// cp -p of one file: its bytes, its mode, and its times.
pub fn copy_file(from: &[u8], to: &[u8]) -> bool {
    let Ok(m) = fs::metadata(path_of(from)) else {
        return false;
    };
    if fs::copy(path_of(from), path_of(to)).is_err() {
        return false;
    }
    if let (Ok(a), Ok(md)) = (m.accessed(), m.modified()) {
        if let Ok(f) = fs::File::options().write(true).open(path_of(to)) {
            let _ = f.set_times(fs::FileTimes::new().set_accessed(a).set_modified(md));
        }
    }
    true
}

/// The first place a needle stands in hay at or after from; none for an empty needle.
pub fn find_from(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || from > hay.len() {
        return None;
    }
    hay[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|i| i + from)
}

/// The first place a needle stands in hay; none for an empty needle.
pub fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    find_from(hay, needle, 0)
}

/// The last place a needle stands in hay; none for an empty needle.
pub fn rfind(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return None;
    }
    hay.windows(needle.len()).rposition(|w| w == needle)
}

/// rm -rf of one entry: a folder with everything below it, a link as a link.
pub fn remove_tree(p: &[u8]) -> bool {
    remove_tree_with(
        p,
        std::time::Duration::from_secs(2),
        std::time::Duration::from_millis(250),
    )
}

/// rm -rf of one entry with the sharing retry's budget and backoff cap handed in as values.
pub fn remove_tree_with(p: &[u8], budget: std::time::Duration, cap: std::time::Duration) -> bool {
    match lstat(p) {
        None => true,
        Some(m) if m.file_type().is_dir() => remove_dir_all_retry(p, budget, cap),
        Some(_) => remove_file_with(p, budget, cap),
    }
}

#[cfg(windows)]
fn remove_dir_all_retry(p: &[u8], budget: std::time::Duration, cap: std::time::Duration) -> bool {
    let start = std::time::Instant::now();
    let mut wait = std::time::Duration::from_millis(1);
    loop {
        match fs::remove_dir_all(path_of(p)) {
            Ok(()) => return true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
            Err(e)
                if matches!(e.raw_os_error(), Some(5) | Some(32) | Some(33))
                    && start.elapsed() < budget =>
            {
                std::thread::sleep(wait);
                wait = (wait * 2).min(cap);
            }
            Err(_) => return false,
        }
    }
}

#[cfg(not(windows))]
fn remove_dir_all_retry(p: &[u8], _budget: std::time::Duration, _cap: std::time::Duration) -> bool {
    fs::remove_dir_all(path_of(p)).is_ok()
}

/// rm -rf of a scratch tree the run made, its folders made owner listable and writable when the
/// first removal fails, so a read only folder copied into it never leaves the tree behind (where
/// the shell tools' rm -rf stopped).
pub fn remove_scratch(p: &[u8]) -> bool {
    remove_tree(p) || {
        open_up(p);
        remove_tree(p)
    }
}

#[cfg(unix)]
fn open_up(p: &[u8]) {
    use std::os::unix::fs::PermissionsExt;
    let Some(m) = lstat(p) else { return };
    if !m.file_type().is_dir() {
        return;
    }
    let _ = fs::set_permissions(
        path_of(p),
        fs::Permissions::from_mode(m.permissions().mode() | 0o700),
    );
    for n in names(p).unwrap_or_default() {
        open_up(&q(&[p, b"/", &n]));
    }
}

#[cfg(not(unix))]
fn open_up(_p: &[u8]) {}

/// The UTC civil date of a day count from 1970-01-01, the usual proleptic Gregorian count.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// One duration since the unix epoch as the universal reading: the RFC 3339 UTC stamp with six
/// fractional digits, the universal seconds, and the nanoseconds since the epoch, all from it.
fn universal_parts(d: std::time::Duration) -> (Vec<u8>, Vec<u8>, u64) {
    let secs = d.as_secs();
    let micros = d.subsec_micros();
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (y, m, day) = civil_from_days(days);
    let hh = rem / 3_600;
    let mm = (rem % 3_600) / 60;
    let ss = rem % 60;
    let stamp = format!("{y:04}-{m:02}-{day:02}T{hh:02}:{mm:02}:{ss:02}.{micros:06}Z").into_bytes();
    let epoch = secs.to_string().into_bytes();
    (stamp, epoch, d.as_nanos() as u64)
}

/// The universal reading of one duration since the unix epoch, RFC 3339 UTC with six fractional
/// digits (`YYYY-MM-DDTHH:MM:SS.ffffffZ`).
pub fn universal_at(d: std::time::Duration) -> Vec<u8> {
    universal_parts(d).0
}

/// The universal reading of the clock now, one `SystemTime` read: RFC 3339 UTC with six
/// fractional digits.
pub fn universal_now() -> Vec<u8> {
    universal_parts(now_duration()).0
}

/// The one universal reading the edge hands in: the RFC 3339 stamp, the universal seconds, and
/// the nanoseconds since the epoch, all from one `SystemTime` read.
pub fn universal_clock() -> (Vec<u8>, Vec<u8>, u64) {
    universal_parts(now_duration())
}

fn now_duration() -> std::time::Duration {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
}

/// `date +<format>` in local time.
#[cfg(unix)]
pub fn local_time(format: &str) -> Vec<u8> {
    use std::os::raw::{c_char, c_void};
    extern "C" {
        fn time(t: *mut i64) -> i64;
        fn localtime_r(t: *const i64, tm: *mut c_void) -> *mut c_void;
        fn strftime(s: *mut c_char, max: usize, format: *const c_char, tm: *const c_void) -> usize;
    }
    let mut tm = [0u64; 16];
    let mut buf = [0u8; 64];
    let Ok(f) = std::ffi::CString::new(format) else {
        return Vec::new();
    };
    // SAFETY: tm is larger than any platform's struct tm and only libc reads or writes it
    let t = unsafe { time(std::ptr::null_mut()) };
    // SAFETY: tm points at 16 u64 words, larger than any platform's struct tm
    if unsafe { localtime_r(&t, tm.as_mut_ptr() as *mut c_void) }.is_null() {
        return Vec::new();
    }
    // SAFETY: buf bounds the formatted text and tm was filled just above; strftime returns its length
    let n = unsafe {
        strftime(
            buf.as_mut_ptr() as *mut c_char,
            buf.len(),
            f.as_ptr(),
            tm.as_ptr() as *const c_void,
        )
    };
    buf[..n].to_vec()
}

/// `date +<format>` in local time: the Windows clock's fields rendered for the formats the
/// runtime asks.
#[cfg(windows)]
pub fn local_time(format: &str) -> Vec<u8> {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut t = SYSTEMTIME {
        wYear: 0,
        wMonth: 0,
        wDayOfWeek: 0,
        wDay: 0,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    // SAFETY: GetLocalTime fills the one SYSTEMTIME record it is given
    unsafe { GetLocalTime(&mut t) };
    let pad = |n: u16| format!("{n:02}").into_bytes();
    match format {
        "%Y%m%d-%H%M%S" => q(&[
            &t.wYear.to_string().into_bytes(),
            &pad(t.wMonth),
            &pad(t.wDay),
            b"-",
            &pad(t.wHour),
            &pad(t.wMinute),
            &pad(t.wSecond),
        ]),
        "%Y-%m-%d" => q(&[
            &t.wYear.to_string().into_bytes(),
            b"-",
            &pad(t.wMonth),
            b"-",
            &pad(t.wDay),
        ]),
        "%s" => {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            secs.to_string().into_bytes()
        }
        _ => Vec::new(),
    }
}

/// `date +<format>` on a host with no local clock the runtime can read: empty.
#[cfg(not(any(unix, windows)))]
pub fn local_time(_format: &str) -> Vec<u8> {
    Vec::new()
}

/// HUP, INT, and TERM handed to one handler on a thread of their own: the calling thread
/// blocks them first (a thread started after it inherits the mask), so the handler runs whole,
/// whatever the calling thread was doing, and ends the process itself. The handler takes the
/// exit code the shell's trap gives (129, 130, 143).
#[cfg(unix)]
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct SigSet(pub(crate) [u64; 16]);

#[cfg(unix)]
extern "C" {
    fn sigemptyset(set: *mut SigSet) -> std::os::raw::c_int;
    fn sigaddset(set: *mut SigSet, signum: std::os::raw::c_int) -> std::os::raw::c_int;
    pub(crate) fn sigismember(
        set: *const SigSet,
        signum: std::os::raw::c_int,
    ) -> std::os::raw::c_int;
    pub(crate) fn pthread_sigmask(
        how: std::os::raw::c_int,
        set: *const SigSet,
        old: *mut SigSet,
    ) -> std::os::raw::c_int;
    fn sigwait(set: *const SigSet, sig: *mut std::os::raw::c_int) -> std::os::raw::c_int;
}

#[cfg(all(unix, target_os = "linux"))]
pub(crate) const SIG_BLOCK: std::os::raw::c_int = 0;
#[cfg(all(unix, not(target_os = "linux")))]
pub(crate) const SIG_BLOCK: std::os::raw::c_int = 1;
#[cfg(all(unix, target_os = "linux"))]
const SIG_UNBLOCK: std::os::raw::c_int = 1;
#[cfg(all(unix, not(target_os = "linux")))]
const SIG_UNBLOCK: std::os::raw::c_int = 2;
#[cfg(all(unix, target_os = "linux"))]
pub(crate) const SIG_SETMASK: std::os::raw::c_int = 2;
#[cfg(all(unix, not(target_os = "linux")))]
pub(crate) const SIG_SETMASK: std::os::raw::c_int = 3;

/// A signal set of the given signals.
#[cfg(unix)]
pub(crate) fn sig_set(sigs: &[i32]) -> SigSet {
    let mut s = SigSet([0; 16]);
    // SAFETY: s is a zeroed buffer larger than any platform's sigset_t
    unsafe {
        sigemptyset(&mut s);
    }
    // SAFETY: s is the set just emptied and each sig is a signal number the caller chose
    unsafe {
        for &sig in sigs {
            sigaddset(&mut s, sig);
        }
    }
    s
}

/// HUP, INT, and TERM handed to one handler on a thread of its own: the calling thread blocks
/// them first, a signal ignored or blocked on entry stays so, and the handler ends the process
/// with the shell trap's 129, 130, or 143. A thread the system cannot start leaves them
/// unblocked, their default action ending the process.
#[cfg(unix)]
pub fn on_signals(handler: fn(i32) -> !) {
    use std::os::raw::c_int;
    extern "C" {
        fn signal(signum: c_int, handler: usize) -> usize;
    }
    // a signal ignored on entry stays ignored, as a shell can neither trap nor reset one: Linux
    // queues a blocked signal even while its action is to ignore it, so sigwait would take it;
    // a signal blocked on entry stays blocked, as the shell's trap never ran for one
    let ignored = |sig: c_int| {
        // SAFETY: the action is read by setting it to ignore
        let prev = unsafe { signal(sig, 1) };
        // SAFETY: the action just returned is restored
        unsafe { signal(sig, prev) };
        prev == 1
    };
    let sigs: Vec<c_int> = [1, 2, 15]
        .into_iter()
        .filter(|&s| !ignored(s) && !crate::entry::blocked(s))
        .collect();
    if sigs.is_empty() {
        return;
    }
    let set = move || sig_set(&sigs);
    let s = set();
    // SAFETY: the mask applies to the calling thread; the old mask is not wanted
    unsafe {
        pthread_sigmask(SIG_BLOCK, &s, std::ptr::null_mut());
    }
    // the stack size named, so RUST_MIN_STACK cannot fail the start; a thread the system cannot
    // start leaves the signals unblocked, their default action ending the process
    let started = std::thread::Builder::new()
        .stack_size(THREAD_STACK)
        .spawn(move || loop {
            let s = set();
            let mut sig: c_int = 0;
            // SAFETY: sigwait fills sig with one of the blocked signals of the set
            if unsafe { sigwait(&s, &mut sig) } == 0 {
                handler(128 + sig);
            }
        });
    if started.is_err() {
        // SAFETY: the mask applies to the calling thread alone
        unsafe {
            pthread_sigmask(SIG_UNBLOCK, &s, std::ptr::null_mut());
        }
    }
}

/// The stack of a thread the storage core starts: std's default, named so the environment's
/// RUST_MIN_STACK never reaches it.
pub const THREAD_STACK: usize = 2 << 20;

/// Signal handling off unix: Windows console events take the place of signals, so no handler
/// is installed here.
#[cfg(not(unix))]
pub fn on_signals(_handler: fn(i32) -> !) {}

/// HUP, INT, and TERM handed to a handler that returns, on a thread of their own that waits for
/// the next one after it: the calling thread blocks them first, as on_signals does, so the
/// process decides when it acts on one. A signal ignored or blocked on entry stays so.
#[cfg(unix)]
pub fn signal_loop(handler: fn(i32)) {
    use std::os::raw::c_int;
    extern "C" {
        fn signal(signum: c_int, handler: usize) -> usize;
    }
    let ignored = |sig: c_int| {
        // SAFETY: the action is read by setting it to ignore
        let prev = unsafe { signal(sig, 1) };
        // SAFETY: the action just returned is restored
        unsafe { signal(sig, prev) };
        prev == 1
    };
    let sigs: Vec<c_int> = [1, 2, 15]
        .into_iter()
        .filter(|&s| !ignored(s) && !crate::entry::blocked(s))
        .collect();
    if sigs.is_empty() {
        return;
    }
    let s = sig_set(&sigs);
    // SAFETY: the mask applies to the calling thread; the old mask is not wanted
    unsafe {
        pthread_sigmask(SIG_BLOCK, &s, std::ptr::null_mut());
    }
    let started = std::thread::Builder::new()
        .stack_size(THREAD_STACK)
        .spawn(move || loop {
            let s = sig_set(&sigs);
            let mut sig: c_int = 0;
            // SAFETY: sigwait fills sig with one of the blocked signals of the set
            if unsafe { sigwait(&s, &mut sig) } == 0 {
                handler(128 + sig);
            }
        });
    if started.is_err() {
        // SAFETY: the mask applies to the calling thread alone
        unsafe {
            pthread_sigmask(SIG_UNBLOCK, &s, std::ptr::null_mut());
        }
    }
}

/// The returning signal loop off unix: there are no signals, so nothing is installed.
#[cfg(not(unix))]
pub fn signal_loop(_handler: fn(i32)) {}

/// SIGPIPE ignored in this process, so a write into a broken pipe fails with EPIPE and the
/// writer cleans up before it dies; a child still starts in the caller's entry state.
#[cfg(unix)]
pub fn ignore_sigpipe() {
    let _ = sigpipe_ignore();
}

/// SIGPIPE set aside off unix: Windows has none, so nothing is changed.
#[cfg(not(unix))]
pub fn ignore_sigpipe() {}

#[cfg(unix)]
fn sigpipe_action(handler: usize) -> usize {
    extern "C" {
        fn signal(signum: std::os::raw::c_int, handler: usize) -> usize;
    }
    // SAFETY: sets one signal's action to the given handler or reads it by setting and restoring
    unsafe { signal(13, handler) }
}

/// SIGPIPE set to ignore: the action in force before it returns.
#[cfg(unix)]
pub(crate) fn sigpipe_ignore() -> usize {
    sigpipe_action(1)
}

/// The process's SIGPIPE action restored to the one read before the ignore was set.
#[cfg(unix)]
pub(crate) fn sigpipe_restore(prev: usize) {
    let _ = sigpipe_action(prev);
}

/// SIGPIPE set aside off unix: Windows has none, so nothing is changed.
#[cfg(not(unix))]
pub(crate) fn sigpipe_ignore() -> usize {
    0
}

/// SIGPIPE restored off unix: Windows has none, so nothing is changed.
#[cfg(not(unix))]
pub(crate) fn sigpipe_restore(_prev: usize) {}

/// The process's SIGPIPE disposition held for a scoped write: counted for the process through
/// the registry, so nested and parallel guards restore the prior action only when the last
/// guard drops.
pub struct SigpipeGuard {
    _private: (),
}

/// SIGPIPE ignored until the returned guard drops: the first guard sets ignore and records the
/// prior action, and the prior action returns only when the last guard drops, so the caller's
/// policy survives every path including a panic; off unix nothing is changed.
pub fn ignore_sigpipe_guarded() -> SigpipeGuard {
    crate::registry::acquire_sigpipe_guard();
    SigpipeGuard { _private: () }
}

impl Drop for SigpipeGuard {
    fn drop(&mut self) {
        crate::registry::release_sigpipe_guard();
    }
}

/// `kill -<sig> -<group>`: every process of the group sent the signal.
#[cfg(unix)]
pub fn kill_group(group: i32, sig: i32) {
    extern "C" {
        fn kill(pid: i32, sig: std::os::raw::c_int) -> std::os::raw::c_int;
    }
    if group > 1 {
        // SAFETY: a negative pid names the process group; nothing else is touched
        unsafe {
            kill(-group, sig);
        }
    }
}

/// A process group signalled off unix: Windows has no process groups, so the job's own
/// termination carries it.
#[cfg(not(unix))]
pub fn kill_group(_group: i32, _sig: i32) {}

/// The exit code a waited child answered: its code, else 128 plus its signal on unix, else 1.
/// The one platform definition; every crate's `status_rc` delegates here.
pub fn status_rc(s: std::process::ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0))
    }
    #[cfg(not(unix))]
    {
        s.code().unwrap_or(1)
    }
}

/// _exit: the process ends at once, no handler or buffer of this process run.
pub fn exit_now(code: i32) -> ! {
    extern "C" {
        fn _exit(code: std::os::raw::c_int) -> !;
    }
    // SAFETY: ends the process; nothing after the call runs
    unsafe { _exit(code) }
}

/// The process ends by the signal's default action, as a shell with no trap for it ends: the
/// signal unblocked on the calling thread and raised there.
#[cfg(unix)]
pub fn die_by(sig: i32) -> ! {
    use std::os::raw::c_int;
    extern "C" {
        fn signal(signum: c_int, handler: usize) -> usize;
        fn raise(sig: c_int) -> c_int;
    }
    let s = sig_set(&[sig]);
    // SAFETY: restores the default action for the signal
    unsafe { signal(sig, 0) };
    // SAFETY: s holds only sig, made above; unblocking lets the raise below deliver
    unsafe { pthread_sigmask(SIG_UNBLOCK, &s, std::ptr::null_mut()) };
    // SAFETY: the action is the default and the signal is unblocked; raise targets this thread
    unsafe { raise(sig) };
    exit_now(128 + sig)
}

/// A child ended the way a signal ends it off unix: Windows has no signal to raise, so the
/// exit code carries the signal's number.
#[cfg(not(unix))]
pub fn die_by(sig: i32) -> ! {
    exit_now(128 + sig)
}

/// `kill <pid>; wait <pid>`: a child sent the termination signal and reaped.
#[cfg(unix)]
pub fn stop_child(pid: i32) {
    use std::os::raw::c_int;
    extern "C" {
        fn kill(pid: i32, sig: c_int) -> c_int;
        fn waitpid(pid: i32, status: *mut c_int, options: c_int) -> i32;
    }
    let mut status: c_int = 0;
    // SAFETY: the pid is a child this process started and has not reaped
    unsafe { kill(pid, 15) };
    // SAFETY: the same child; waitpid reaps it and writes status
    unsafe { waitpid(pid, &mut status, 0) };
}

#[cfg(not(unix))]
pub fn stop_child(_pid: i32) {}

/// `exec < <file>`: the open file becomes the standard input.
#[cfg(unix)]
pub fn stdin_from(f: &fs::File) -> bool {
    use std::os::fd::AsRawFd;
    extern "C" {
        fn dup2(old: std::os::raw::c_int, new: std::os::raw::c_int) -> std::os::raw::c_int;
    }
    // SAFETY: f's descriptor is open for the call; descriptor 0 is replaced
    unsafe { dup2(f.as_raw_fd(), 0) == 0 }
}

/// exec < <file>: the open file becomes the process's standard input handle; the handle is a
/// duplicate left open for the child the resolver starts, the file itself closable after.
#[cfg(windows)]
pub fn stdin_from(f: &fs::File) -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{CloseHandle, DuplicateHandle, DUPLICATE_SAME_ACCESS};
    use windows_sys::Win32::System::Console::{SetStdHandle, STD_INPUT_HANDLE};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: GetCurrentProcess returns the current process's pseudo handle, with no failure
    let p = unsafe { GetCurrentProcess() };
    let mut dup = std::ptr::null_mut();
    // SAFETY: the file's handle is open; the duplicate is made inheritable into this process
    let dup_ok = unsafe {
        DuplicateHandle(
            p,
            f.as_raw_handle() as _,
            p,
            &mut dup,
            0,
            1,
            DUPLICATE_SAME_ACCESS,
        )
    };
    if dup_ok == 0 {
        return false;
    }
    // SAFETY: dup is the duplicate just made and is recorded as the standard input
    if unsafe { SetStdHandle(STD_INPUT_HANDLE, dup) } == 0 {
        // SAFETY: dup is live and closed once here
        unsafe {
            CloseHandle(dup);
        }
        return false;
    }
    true
}

#[cfg(not(any(unix, windows)))]
pub fn stdin_from(_f: &fs::File) -> bool {
    false
}

/// `mktemp <prefix>XXXXXX`: a new file only this user reads, its path and its handle.
pub fn mktemp(prefix: &[u8]) -> Option<(Vec<u8>, fs::File)> {
    for _ in 0..100 {
        let p = cat(prefix, &temp_tail());
        let mut o = fs::OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600);
        }
        match o.open(path_of(&p)) {
            Ok(f) => return Some((p, f)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return None,
        }
    }
    None
}

/// `mktemp -d <prefix>XXXXXX`: a new folder only this user reaches, its path.
pub fn mktemp_dir(prefix: &[u8]) -> Option<Vec<u8>> {
    for _ in 0..100 {
        let p = cat(prefix, &temp_tail());
        match mkdir_private(&p) {
            Ok(()) => return Some(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return None,
        }
    }
    None
}

/// The shell's working folder: PWD when it is absolute and names the working folder, else
/// the physical one, as sh sets $PWD at its start; Windows always takes the physical folder.
#[cfg(unix)]
pub fn shell_pwd() -> Vec<u8> {
    let physical = || {
        std::env::current_dir()
            .map(|p| os_bytes(p.as_os_str()))
            .unwrap_or_default()
    };
    let Some(pwd) = std::env::var_os("PWD") else {
        return physical();
    };
    let b = os_bytes(&pwd);
    if root_len(&b) == 0 || !same_file(&b, b".") {
        return physical();
    }
    b
}

/// The shell's working folder for the drawer lookup off unix: the process's physical folder,
/// since Windows keeps no PWD agreement.
#[cfg(windows)]
pub fn shell_pwd() -> Vec<u8> {
    std::env::current_dir()
        .map(|p| os_bytes(p.as_os_str()))
        .unwrap_or_default()
}

#[cfg(unix)]
fn same_file(a: &[u8], b: &[u8]) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (fs::metadata(path_of(a)), fs::metadata(path_of(b))) {
        (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
        _ => false,
    }
}

/// POSIX dirname over bytes, root aware: the parent of `X:/a` is `X:/`, a root answers itself.
pub fn dirname(p: &[u8]) -> Vec<u8> {
    if p.is_empty() {
        return b".".to_vec();
    }
    let rl = root_len(p);
    if rl > 0 && p.len() <= rl {
        return p.to_vec();
    }
    let mut end = p.len();
    while end > rl && p[end - 1] == b'/' {
        end -= 1;
    }
    let s = &p[..end];
    if rl > 0 && s.len() <= rl {
        return s.to_vec();
    }
    match s.iter().rposition(|&c| c == b'/') {
        None => b".".to_vec(),
        Some(i) => {
            let mut e = i;
            while e > rl && s[e - 1] == b'/' {
                e -= 1;
            }
            if e < rl {
                e = rl;
            }
            if e == 0 {
                b"/".to_vec()
            } else {
                s[..e].to_vec()
            }
        }
    }
}

/// The names a shell glob `<dir>/*/<leaf>` walks, in its order: the entries not opening with
/// a dot, sorted as the full matched paths sort bytewise; a folder that cannot be read
/// matches nothing.
pub fn glob_names(dir: &[u8], leaf: &[u8]) -> Vec<Vec<u8>> {
    let Ok(rd) = fs::read_dir(path_of(dir)) else {
        return Vec::new();
    };
    let mut names: Vec<Vec<u8>> = rd
        .filter_map(|e| e.ok())
        .map(|e| os_bytes(&e.file_name()))
        .filter(|n| n.first() != Some(&b'.'))
        .collect();
    names.sort_by_cached_key(|n| q(&[n, b"/", leaf]));
    names
}

/// The standard output as a writer reporting every refused write: the std handle counts a
/// write refused as a bad descriptor as done, which would lose an answer at rc 0.
///
/// # Errors
///
/// Returns the operating system's error when the standard output's descriptor cannot be taken.
#[cfg(unix)]
pub fn stdout_writer() -> std::io::Result<Box<dyn std::io::Write>> {
    use std::os::fd::AsFd;
    Ok(Box::new(fs::File::from(
        std::io::stdout().as_fd().try_clone_to_owned()?,
    )))
}

/// The standard output as a writer.
///
/// # Errors
///
/// This arm builds the handle and never fails.
#[cfg(not(unix))]
pub fn stdout_writer() -> std::io::Result<Box<dyn std::io::Write>> {
    Ok(Box::new(std::io::stdout()))
}

/// The standard output as a sendable writer for the shell's live answer sink.
///
/// # Errors
///
/// Returns the operating system's error when the standard output's descriptor cannot be taken.
#[cfg(unix)]
pub fn stdout_writer_send() -> std::io::Result<Box<dyn std::io::Write + Send>> {
    use std::os::fd::AsFd;
    Ok(Box::new(fs::File::from(
        std::io::stdout().as_fd().try_clone_to_owned()?,
    )))
}

/// The standard output as a sendable writer on a host without unix descriptors.
///
/// # Errors
///
/// This arm builds the handle and never fails.
#[cfg(not(unix))]
pub fn stdout_writer_send() -> std::io::Result<Box<dyn std::io::Write + Send>> {
    Ok(Box::new(std::io::stdout()))
}

/// The standard input as a reader reporting every refused read: the std handle reads a bad
/// descriptor as an empty input, which would stage a closed input as an empty value.
///
/// # Errors
///
/// Returns the operating system's error when the standard input's descriptor cannot be taken.
#[cfg(unix)]
pub fn stdin_reader() -> std::io::Result<Box<dyn std::io::Read>> {
    use std::os::fd::AsFd;
    Ok(Box::new(fs::File::from(
        std::io::stdin().as_fd().try_clone_to_owned()?,
    )))
}

/// The standard input as a reader.
///
/// # Errors
///
/// This arm builds the handle and never fails.
#[cfg(not(unix))]
pub fn stdin_reader() -> std::io::Result<Box<dyn std::io::Read>> {
    Ok(Box::new(std::io::stdin()))
}

/// The length of the path's root: 0 for a relative path; 1 for a leading slash. Windows adds
/// `X:/` and `//server/share/`.
#[cfg(unix)]
pub fn root_len(p: &[u8]) -> usize {
    if p.first() == Some(&b'/') {
        1
    } else {
        0
    }
}

/// The length of the path's root: `X:/` and a UNC share's `//server/share/`, the unix twin's
/// one leading slash, and 0 for a relative path.
#[cfg(windows)]
pub fn root_len(p: &[u8]) -> usize {
    if p.first() != Some(&b'/') {
        if p.len() >= 3 && p[1] == b':' && p[2] == b'/' && p[0].is_ascii_alphabetic() {
            return 3;
        }
        return 0;
    }
    if p.starts_with(b"//") {
        let rest = &p[2..];
        let mut it = rest.split(|&c| c == b'/');
        let server = it.next().unwrap_or_default();
        let share = it.next().unwrap_or_default();
        if !server.is_empty() && !share.is_empty() {
            return (2 + server.len() + 1 + share.len() + 1).min(p.len());
        }
        return 1;
    }
    if p.len() >= 3 && p[1] == b':' && p[2] == b'/' && p[0].is_ascii_alphabetic() {
        return 3;
    }
    1
}

/// Whether the path is its own root: `/`, `X:/`, or `//server/share/`.
pub fn is_root(p: &[u8]) -> bool {
    !p.is_empty() && root_len(p) == p.len()
}

/// A path canonicalized as the shell's logical cd reads it: . and empty segments dropped, ..
/// taking the segment before it, the root kept.
pub fn logical(p: &[u8]) -> Vec<u8> {
    let rl = root_len(p);
    let (root, rest) = p.split_at(rl);
    let mut segs: Vec<&[u8]> = Vec::new();
    for s in rest.split(|&c| c == b'/') {
        match s {
            b"" | b"." => {}
            b".." => {
                segs.pop();
            }
            _ => segs.push(s),
        }
    }
    let mut o = root.to_vec();
    if o.is_empty() {
        o.push(b'/');
    }
    for s in segs {
        if o.last() != Some(&b'/') {
            o.push(b'/');
        }
        o.extend_from_slice(s);
    }
    o
}

/// `CDPATH= cd -- <p> && pwd`: the folder as a logical cd reads it, when it can be entered.
pub fn enter(p: &[u8]) -> Option<Vec<u8>> {
    if p.is_empty() {
        return None;
    }
    #[cfg(windows)]
    if bad_path(p).is_some() {
        return None;
    }
    let base = if root_len(p) > 0 {
        p.to_vec()
    } else {
        q(&[&shell_pwd(), b"/", p])
    };
    let l = logical(&base);
    (is_dir(&l) && searchable(&l)).then_some(l)
}

/// The program's own file as the shell names it in $0 (the running binary's when it was found
/// by PATH; Windows always takes the running binary's).
#[cfg(unix)]
pub fn self_path(argv0: &OsString) -> Vec<u8> {
    let b = os_bytes(argv0);
    if b.contains(&b'/') {
        return b;
    }
    std::env::current_exe()
        .map(|p| os_bytes(p.as_os_str()))
        .unwrap_or(b)
}

/// The running program's own path off unix: the process image's path, since an invoked name
/// is resolved by PATH rather than kept in $0.
#[cfg(windows)]
pub fn self_path(_argv0: &OsString) -> Vec<u8> {
    std::env::current_exe()
        .map(|p| os_bytes(p.as_os_str()))
        .unwrap_or_default()
}

/// The base name of an invoked program, as the shell's ${0##*/}; Windows strips either
/// separator and a trailing .exe in any case.
pub fn base_name(argv0: &OsString) -> Vec<u8> {
    let b = os_bytes(argv0);
    #[cfg(windows)]
    {
        let at = b.iter().rposition(|&c| c == b'/' || c == b'\\');
        let mut n = at.map(|i| b[i + 1..].to_vec()).unwrap_or(b);
        if n.len() > 4 && n[n.len() - 4..].eq_ignore_ascii_case(b".exe") {
            n.truncate(n.len() - 4);
        }
        n
    }
    #[cfg(not(windows))]
    {
        match b.iter().rposition(|&c| c == b'/') {
            Some(i) => b[i + 1..].to_vec(),
            None => b,
        }
    }
}

/// The name a program is known by: after the last separator, and on Windows without a trailing
/// .exe, .cmd or .bat in any case, so one filter claim matches npm and npm.cmd alike.
pub fn program_name(b: &[u8]) -> Vec<u8> {
    #[cfg(windows)]
    {
        let at = b.iter().rposition(|&c| c == b'/' || c == b'\\');
        let n = at
            .map(|i| b[i + 1..].to_vec())
            .unwrap_or_else(|| b.to_vec());
        for ext in [&b".exe"[..], b".cmd", b".bat"] {
            if n.len() > ext.len() && n[n.len() - ext.len()..].eq_ignore_ascii_case(ext) {
                return n[..n.len() - ext.len()].to_vec();
            }
        }
        n
    }
    #[cfg(not(windows))]
    {
        match b.iter().rposition(|&c| c == b'/') {
            Some(i) => b[i + 1..].to_vec(),
            None => b.to_vec(),
        }
    }
}

fn trim_blanks(b: &[u8]) -> &[u8] {
    let s = b
        .iter()
        .position(|&c| c != b' ' && c != b'\t')
        .unwrap_or(b.len());
    let e = b
        .iter()
        .rposition(|&c| c != b' ' && c != b'\t')
        .map(|i| i + 1)
        .unwrap_or(s);
    &b[s..e]
}

/// The interpreter and its at most one argument a script's first line names: after '#!', one
/// trailing CR stripped (a CRLF checkout), the path up to the first blank, the rest trimmed
/// whole as the one argument, as the kernel splits it.
pub fn shebang(line: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let rest = line.strip_prefix(b"#!")?;
    let rest = rest.strip_suffix(b"\n").unwrap_or(rest);
    let rest = rest.strip_suffix(b"\r").unwrap_or(rest);
    let body = trim_blanks(rest);
    let cut = body
        .iter()
        .position(|&c| c == b' ' || c == b'\t')
        .unwrap_or(body.len());
    if cut == 0 {
        return None;
    }
    Some((body[..cut].to_vec(), trim_blanks(&body[cut..]).to_vec()))
}

/// The program `/usr/bin/env <prog>` names: the first word that is not a NAME=VALUE assignment.
pub fn env_program(arg: &[u8]) -> Option<Vec<u8>> {
    for w in arg
        .split(|&c| c == b' ' || c == b'\t')
        .filter(|w| !w.is_empty())
    {
        let assignment = w
            .iter()
            .position(|&c| c == b'=')
            .is_some_and(|eq| !w[..eq].contains(&b'/'));
        if !assignment {
            return Some(w.to_vec());
        }
    }
    None
}

/// A program found on this host: its path, and the Git for Windows root whose usr/bin holds it
/// when one does, so a child started there can put that usr/bin first on its PATH.
pub struct Found {
    pub path: Vec<u8>,
    pub root: Option<Vec<u8>>,
}

/// The POSIX tools a script part may name: these come from Git for Windows first, never from
/// System32, whose bash.exe is the WSL launcher.
#[cfg(windows)]
const POSIX_TOOLS: &[&[u8]] = &[b"sh", b"bash", b"awk", b"gawk", b"sed", b"env"];

/// The shell's program name for a script with no `#!` line.
#[cfg(windows)]
pub fn shell_name() -> &'static [u8] {
    POSIX_TOOLS[0]
}

#[cfg(any(windows, test))]
fn eq_ci(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.eq_ignore_ascii_case(y))
}
/// The program a bare name finds on unix: the name itself, since the shell's exec resolves a
/// bare name on PATH.
#[cfg(unix)]
pub fn which(name: &[u8]) -> Option<Found> {
    which_with(&crate::front::EnvPaths::default(), name)
}

/// The unix twin of the value-taking Windows program lookup: the name itself, no environment
/// value read.
#[cfg(unix)]
pub fn which_with(env: &crate::front::EnvPaths, name: &[u8]) -> Option<Found> {
    let _ = env;
    (!name.is_empty()).then(|| Found {
        path: name.to_vec(),
        root: None,
    })
}

/// The Windows twin of the program lookup: Git for Windows' usr/bin for a POSIX tool, then
/// PATH split on the Windows separator with each name tried against PATHEXT, never System32's
/// WSL launchers.
#[cfg(windows)]
pub fn which(name: &[u8]) -> Option<Found> {
    which_with(&edge_env_paths(), name)
}

/// The value-taking Windows program lookup over the edge paths handed in.
#[cfg(windows)]
pub fn which_with(env: &crate::front::EnvPaths, name: &[u8]) -> Option<Found> {
    if name.is_empty() {
        return None;
    }
    if POSIX_TOOLS.contains(&name) {
        if let Some(root) = git_root(env) {
            let p = q(&[&root, b"/usr/bin/", name, b".exe"]);
            if is_file(&p) {
                return Some(Found {
                    path: p,
                    root: Some(root),
                });
            }
        }
    }
    let exts = pathext(env.pathext.as_deref());
    for dir in env.path.as_deref().unwrap_or(&[]).split(|&c| c == b';') {
        let dir = strip_quotes(dir);
        if dir.is_empty()
            || (POSIX_TOOLS.contains(&name) && is_system32_with(dir, env.system_root.as_deref()))
        {
            continue;
        }
        if let Some(p) = find_in(dir, name, &exts) {
            return Some(Found {
                path: p,
                root: None,
            });
        }
    }
    None
}

/// The program lookup on a host with neither unix nor Windows conventions: no bare name is
/// resolved.
#[cfg(not(any(unix, windows)))]
pub fn which(_name: &[u8]) -> Option<Found> {
    None
}

#[cfg(not(any(unix, windows)))]
pub fn which_with(env: &crate::front::EnvPaths, name: &[u8]) -> Option<Found> {
    let _ = (env, name);
    None
}

#[cfg(windows)]
fn edge_env_paths() -> crate::front::EnvPaths {
    let opt = |name: &str| {
        let v = env_bytes(name);
        (!v.is_empty()).then_some(v)
    };
    crate::front::EnvPaths {
        path: opt("PATH"),
        pathext: opt("PATHEXT"),
        system_root: opt("SystemRoot"),
    }
}

#[cfg(windows)]
fn strip_quotes(d: &[u8]) -> &[u8] {
    let d = d.strip_prefix(b"\"").unwrap_or(d);
    d.strip_suffix(b"\"").unwrap_or(d)
}

#[cfg(windows)]
fn pathext(raw: Option<&[u8]>) -> Vec<Vec<u8>> {
    let v: Vec<Vec<u8>> = raw
        .unwrap_or(&[])
        .split(|&c| c == b';')
        .filter(|e| !e.is_empty())
        .map(|e| e.to_vec())
        .collect();
    if v.is_empty() {
        return [&b".COM"[..], b".EXE", b".BAT", b".CMD"]
            .into_iter()
            .map(|e| e.to_vec())
            .collect();
    }
    v
}

#[cfg(windows)]
fn has_ext(name: &[u8], exts: &[Vec<u8>]) -> bool {
    exts.iter()
        .any(|e| name.len() > e.len() && name[name.len() - e.len()..].eq_ignore_ascii_case(e))
}

/// A name in a PATH folder: as given, then under each PATHEXT extension while it carries none.
#[cfg(windows)]
fn find_in(dir: &[u8], name: &[u8], exts: &[Vec<u8>]) -> Option<Vec<u8>> {
    let p = q(&[dir, b"/", name]);
    if is_file(&p) {
        return Some(p);
    }
    if has_ext(name, exts) {
        return None;
    }
    exts.iter()
        .map(|e| q(&[dir, b"/", name, e]))
        .find(|c| is_file(c))
}

/// A path in the one separator form comparisons read: backslashes as slashes, a trailing slash
/// dropped, so a PATH entry and SystemRoot compare alike whichever form each arrived in.
#[cfg(any(windows, test))]
fn slashed(b: &[u8]) -> Vec<u8> {
    let mut v: Vec<u8> = b
        .iter()
        .map(|&c| if c == b'\\' { b'/' } else { c })
        .collect();
    if v.last() == Some(&b'/') {
        v.pop();
    }
    v
}

/// One folder path or one of its children, read in the separator form PATH and SystemRoot use.
#[cfg(any(windows, test))]
fn same_folder_path(dir: &[u8], want: &[u8]) -> bool {
    let dir = slashed(dir);
    let want = slashed(want);
    eq_ci(&dir, &want)
        || (dir.len() > want.len() && eq_ci(&dir[..want.len()], &want) && dir[want.len()] == b'/')
}

/// The folder Windows keeps its own tools in, whose bash.exe is the WSL launcher.
#[cfg(all(windows, test))]
fn is_system32(dir: &[u8]) -> bool {
    let root = env_bytes("SystemRoot");
    is_system32_with(dir, Some(&root))
}

#[cfg(windows)]
fn is_system32_with(dir: &[u8], root: Option<&[u8]>) -> bool {
    let root = slashed(root.unwrap_or(&[]));
    if root.is_empty() {
        return false;
    }
    same_folder_path(dir, &q(&[&root, b"/system32"]))
}

/// The Git for Windows root: the folder whose usr/bin holds the POSIX tools, found from a
/// git.exe on PATH under cmd, bin, usr/bin or mingw64/bin; a git elsewhere (a shim) is passed
/// over so the next PATH entry is tried.
#[cfg(windows)]
fn git_root(env: &crate::front::EnvPaths) -> Option<Vec<u8>> {
    let exts = pathext(env.pathext.as_deref());
    let base = |p: &[u8]| p.rsplit(|&c| c == b'/').next().unwrap_or(p).to_vec();
    for dir in env
        .path
        .as_deref()
        .unwrap_or(&[])
        .split(|&c| c == b';')
        .map(strip_quotes)
        .filter(|d| !d.is_empty())
    {
        let Some(git) = find_in(dir, b"git", &exts) else {
            continue;
        };
        let d = dirname(&git);
        let parent = base(&dirname(&d));
        let root = if base(&d).as_slice() == b"bin"
            && (parent.as_slice() == b"mingw64" || parent.as_slice() == b"usr")
        {
            dirname(&dirname(&d))
        } else if base(&d).as_slice() == b"cmd" || base(&d).as_slice() == b"bin" {
            dirname(&d)
        } else {
            continue;
        };
        if is_dir(&q(&[&root, b"/usr/bin"])) {
            return Some(root);
        }
    }
    None
}

/// The child's PATH with the Git for Windows root's usr/bin first, the caller's form kept; a
/// PATH already opening there stays as it is.
#[cfg(windows)]
pub fn child_path(c: &mut Command, root: &[u8]) {
    let path = env_bytes("PATH");
    child_path_with(c, root, Some(&path));
}

/// The value-taking child_path over the PATH handed in.
#[cfg(windows)]
pub fn child_path_with(c: &mut Command, root: &[u8], path: Option<&[u8]>) {
    let old = path.unwrap_or(&[]);
    let want = q(&[root, b"/usr/bin"]);
    let first = slashed(
        old.split(|&b| b == b';' || b == b':')
            .next()
            .unwrap_or_default(),
    );
    if eq_ci(&first, &slashed(&want)) || eq_ci(&first, b"/usr/bin") {
        return;
    }
    let win: Vec<u8> = want
        .iter()
        .map(|&b| if b == b'/' { b'\\' } else { b })
        .collect();
    let sep = if old.contains(&b';') || !old.starts_with(b"/") {
        b';'
    } else {
        b':'
    };
    let mut v = win;
    if !old.is_empty() {
        v.push(sep);
        v.extend_from_slice(old);
    }
    c.env("PATH", path_of(&v));
}

#[cfg(not(windows))]
pub fn child_path(c: &mut Command, root: &[u8]) {
    let _ = (c, root);
}

#[cfg(not(windows))]
pub fn child_path_with(c: &mut Command, root: &[u8], path: Option<&[u8]>) {
    let _ = (c, root, path);
}

/// The first line of a file, at most 512 bytes, empty when it cannot be read.
#[cfg(windows)]
fn first_line(file: &[u8]) -> Vec<u8> {
    use std::io::Read;
    let Ok(mut f) = fs::File::open(path_of(file)) else {
        return Vec::new();
    };
    let mut b = Vec::new();
    let mut buf = [0u8; 512];
    while b.len() < 512 {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                b.extend_from_slice(&buf[..n]);
                if let Some(i) = b.iter().position(|&c| c == b'\n') {
                    b.truncate(i);
                    break;
                }
            }
            Err(_) => break,
        }
    }
    b.truncate(512);
    b
}

/// The command that runs a file as the host runs it: on unix the file itself (the caller's
/// ENOEXEC sh fallback stays); on Windows by the file's own rules: an MZ file and a .exe, .com,
/// .cmd or .bat directly, a '#!' line through its interpreter (env's program taken, one CR
/// stripped), and no '#!' through sh. An interpreter found nowhere answers its name.
///
/// # Errors
///
/// Off unix, returns the missing interpreter's name bytes when a shebang names a program that
/// is nowhere; on unix the command is always built and the error is never returned.
pub fn program(file: &[u8]) -> Result<Command, Vec<u8>> {
    #[cfg(windows)]
    {
        program_with(&edge_env_paths(), file)
    }
    #[cfg(not(windows))]
    {
        program_with(&crate::front::EnvPaths::default(), file)
    }
}

/// The value-taking program resolution over the edge paths handed in.
///
/// # Errors
///
/// Off unix, returns the missing interpreter's name bytes when a shebang names a program that
/// is nowhere; on unix the command is always built and the error is never returned.
pub fn program_with(env: &crate::front::EnvPaths, file: &[u8]) -> Result<Command, Vec<u8>> {
    #[cfg(unix)]
    {
        let _ = env;
        Ok(Command::new(path_of(file)))
    }
    #[cfg(windows)]
    {
        let head = first_line(file);
        let bare = file
            .rsplit(|&c| c == b'/' || c == b'\\')
            .next()
            .unwrap_or(file);
        let mut direct = head.starts_with(b"MZ");
        for ext in [&b".exe"[..], b".com", b".cmd", b".bat"] {
            if bare.len() > ext.len() && bare[bare.len() - ext.len()..].eq_ignore_ascii_case(ext) {
                direct = true;
            }
        }
        if direct {
            return Ok(Command::new(path_of(file)));
        }
        if let Some((interp, arg)) = shebang(&head) {
            if program_name(&interp) == b"env" {
                return match env_program(&arg) {
                    Some(p) => run_with(env, &p, &[], file),
                    None => run_through_sh(env, file),
                };
            }
            return if arg.is_empty() {
                run_with(env, &interp, &[], file)
            } else {
                run_with(env, &interp, &[arg], file)
            };
        }
        run_through_sh(env, file)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (env, file);
        Err(b"sh".to_vec())
    }
}

/// The interpreter run with its one argument and the file, through `which`; a path of its own
/// when the PATH lacks it and the file stands there.
#[cfg(windows)]
fn run_with(
    env: &crate::front::EnvPaths,
    interp: &[u8],
    extra: &[Vec<u8>],
    file: &[u8],
) -> Result<Command, Vec<u8>> {
    let name = program_name(interp);
    let found = which_with(env, &name).or_else(|| {
        let p = interp.to_vec();
        is_file(&p).then_some(Found {
            path: p,
            root: None,
        })
    });
    let Some(f) = found else { return Err(name) };
    let mut c = Command::new(path_of(&f.path));
    if let Some(root) = &f.root {
        child_path_with(&mut c, root, env.path.as_deref());
    }
    for a in extra {
        c.arg(path_of(a));
    }
    c.arg(path_of(file));
    Ok(c)
}

/// The file read by sh, from the Git for Windows root first.
#[cfg(windows)]
fn run_through_sh(env: &crate::front::EnvPaths, file: &[u8]) -> Result<Command, Vec<u8>> {
    let Some(f) = which_with(env, POSIX_TOOLS[0]) else {
        return Err(b"sh".to_vec());
    };
    let mut c = Command::new(path_of(&f.path));
    if let Some(root) = &f.root {
        child_path_with(&mut c, root, env.path.as_deref());
    }
    c.arg(path_of(file));
    Ok(c)
}

/// The line a part whose interpreter is found nowhere answers, after the 'ctx: ' prefix.
pub fn missing_interpreter(file: &[u8], name: &[u8]) -> Vec<u8> {
    q(&[
        file,
        b": interpreter ",
        name,
        b" not found (Git for Windows provides sh, bash, and awk)",
    ])
}

#[cfg(test)]
mod tests {
    use super::{
        dirname, env_program, find, find_from, program_name, rfind, same_folder_path, shebang,
    };

    #[test]
    fn finds_a_needle_and_never_an_empty_one() {
        assert_eq!(find(b"a: error: b: error: c", b": error: "), Some(1));
        assert_eq!(
            find_from(b"a: error: b: error: c", b": error: ", 2),
            Some(11)
        );
        assert_eq!(rfind(b"a (b) (c)", b" ("), Some(5));
        assert_eq!(find(b"ab", b"abc"), None);
        assert_eq!(find_from(b"ab", b"b", 3), None);
        assert_eq!(
            (find(b"ab", b""), rfind(b"ab", b""), find(b"", b"")),
            (None, None, None)
        );
    }

    #[test]
    fn dirname_follows_posix() {
        assert_eq!(dirname(b"/a/b"), b"/a");
        assert_eq!(dirname(b"/a/b/"), b"/a");
        assert_eq!(dirname(b"/a"), b"/");
        assert_eq!(dirname(b"/"), b"/");
        assert_eq!(dirname(b"a"), b".");
        assert_eq!(dirname(b"a//b"), b"a");
        assert_eq!(dirname(b""), b".");
    }

    #[test]
    fn the_universal_reading_is_rfc3339_utc_with_six_fractional_digits() {
        use std::time::Duration;
        assert_eq!(
            super::universal_at(Duration::from_secs(0)),
            b"1970-01-01T00:00:00.000000Z".to_vec()
        );
        assert_eq!(
            super::universal_at(Duration::from_micros(1_700_000_000_123_456)),
            b"2023-11-14T22:13:20.123456Z".to_vec()
        );
        assert_eq!(
            super::universal_at(Duration::from_micros(951_782_400_000_001)),
            b"2000-02-29T00:00:00.000001Z".to_vec()
        );
        let (stamp, epoch, seed) =
            super::universal_parts(Duration::from_micros(1_700_000_000_123_456));
        assert_eq!(stamp, b"2023-11-14T22:13:20.123456Z".to_vec());
        assert_eq!(epoch, b"1700000000".to_vec());
        assert_eq!(seed, 1_700_000_000_123_456_000);
    }

    #[test]
    fn a_drive_relative_path_and_a_device_path_are_refused() {
        use super::BadPath;
        assert_eq!(super::bad_path(b"C:work"), Some(BadPath::DriveRelative));
        assert_eq!(super::bad_path(b"c:"), Some(BadPath::DriveRelative));
        assert_eq!(super::bad_path(b"C:/work"), None);
        assert_eq!(super::bad_path(b"C:/"), None);
        assert_eq!(super::bad_path(b"//server/share/x"), None);
        assert_eq!(super::bad_path(b"//./C:/x"), Some(BadPath::Device));
        assert_eq!(
            super::bad_path(b"GLOBALROOT/Device/HarddiskVolume1"),
            Some(BadPath::Device)
        );
        assert_eq!(
            super::bad_path(b"GlobalRoot/Device/HarddiskVolume1"),
            Some(BadPath::Device)
        );
        assert_eq!(
            super::bad_path(b"//?/GLOBALROOT/Device/HarddiskVolume1"),
            Some(BadPath::Device)
        );
        assert_eq!(super::bad_path(b"//??/C:/x"), Some(BadPath::Device));
        assert_eq!(
            super::bad_path(b"/??/GLOBALROOT/Device/HarddiskVolume1"),
            Some(BadPath::Device)
        );
        assert_eq!(super::bad_path(b"GLOBALROOTX"), None);
        let line = String::from_utf8_lossy(&BadPath::DriveRelative.refusal(b"c:work")).into_owned();
        assert!(line.contains("c:work"), "{line}");
        assert!(line.contains("C:/work"), "{line}");
        assert!(line.contains("absolute form"), "{line}");
        let device = String::from_utf8_lossy(&BadPath::Device.refusal(b"//./C:/x")).into_owned();
        assert!(device.contains("device"), "{device}");
        assert!(device.contains("GLOBALROOT"), "{device}");
    }

    #[test]
    fn a_workspace_past_the_child_start_limit_is_refused() {
        let at_limit = vec![b'a'; super::MAX_WORKSPACE];
        assert_eq!(super::long_path_refusal(b"the target", &at_limit), None);
        let over = vec![b'a'; super::MAX_WORKSPACE + 1];
        let line = String::from_utf8_lossy(
            &super::long_path_refusal(b"the target", &over).unwrap_or_default(),
        )
        .into_owned();
        assert!(line.contains("the target"), "{line}");
        assert!(line.contains("260"), "{line}");
        assert!(line.contains("259"), "{line}");
        assert!(line.contains("child-start"), "{line}");
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_reads_as_a_reparse_point_and_a_file_does_not() {
        let dir = std::env::temp_dir().join(format!("ctx-reparse-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the scratch folder is creatable");
        let file = dir.join("file");
        std::fs::write(&file, b"x").expect("the file is writable");
        let link = dir.join("link");
        std::os::unix::fs::symlink(&file, &link).expect("the link is writable");
        assert!(!super::is_reparse(&super::os_bytes(file.as_os_str())));
        assert!(super::is_reparse(&super::os_bytes(link.as_os_str())));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_configuration_path_decodes_by_the_hosts_spelling() {
        #[cfg(unix)]
        {
            assert_eq!(super::decode_path(b"./a\\b"), b"./a\\b".to_vec());
        }
        #[cfg(windows)]
        {
            assert_eq!(super::decode_path(b"C:\\ws\\ext"), b"C:/ws/ext".to_vec());
            assert_eq!(super::decode_path(b"c:/ws"), b"C:/ws".to_vec());
            // a malformed byte is replaced, so the result is valid encoded text
            let decoded = super::decode_path(b"\xff\\x");
            assert_eq!(decoded, vec![0xef, 0xbf, 0xbd, b'/', b'x']);
            assert!(std::str::from_utf8(&decoded).is_ok());
        }
    }

    #[test]
    fn the_windows_reuse_slack_is_five_seconds() {
        assert_eq!(super::REUSE_SLACK_100NS, 5 * 10_000_000);
    }

    #[test]
    fn a_folder_path_reads_the_same_in_either_separator() {
        assert!(same_folder_path(
            b"C:\\Windows\\System32",
            b"C:\\Windows/system32"
        ));
        assert!(same_folder_path(
            b"C:/Windows/System32/",
            b"C:\\Windows\\system32"
        ));
        assert!(same_folder_path(
            b"C:\\Windows\\System32\\OpenSSH",
            b"C:/Windows/System32"
        ));
        assert!(!same_folder_path(
            b"C:\\Windows\\System32x",
            b"C:/Windows/System32"
        ));
        assert!(!same_folder_path(b"C:\\Windows", b"C:/Windows/System32"));
    }

    #[test]
    fn a_shebang_splits_as_the_kernel_does() {
        assert_eq!(
            shebang(b"#!/bin/sh"),
            Some((b"/bin/sh".to_vec(), Vec::new()))
        );
        assert_eq!(
            shebang(b"#! /usr/bin/env bash \r"),
            Some((b"/usr/bin/env".to_vec(), b"bash".to_vec()))
        );
        assert_eq!(
            shebang(b"#!/usr/bin/awk -f\t\n"),
            Some((b"/usr/bin/awk".to_vec(), b"-f".to_vec()))
        );
        assert_eq!(
            shebang(b"#!/usr/bin/env -S sh -e"),
            Some((b"/usr/bin/env".to_vec(), b"-S sh -e".to_vec()))
        );
        assert_eq!(
            shebang(b"#!C:/Program Files/Git/bin/sh"),
            Some((b"C:/Program".to_vec(), b"Files/Git/bin/sh".to_vec()))
        );
        assert_eq!(
            shebang(b"#!/bin/sh\r\n"),
            Some((b"/bin/sh".to_vec(), Vec::new()))
        );
        assert_eq!(shebang(b"# !/bin/sh"), None);
        assert_eq!(shebang(b"#!"), None);
        assert_eq!(shebang(b"#!  "), None);
        assert_eq!(shebang(b"MZ"), None);
    }

    #[test]
    fn env_takes_the_first_word_that_is_not_an_assignment() {
        assert_eq!(env_program(b"bash"), Some(b"bash".to_vec()));
        assert_eq!(env_program(b"FOO=1 bash -e"), Some(b"bash".to_vec()));
        assert_eq!(env_program(b"FOO=/a=b prog"), Some(b"prog".to_vec()));
        assert_eq!(env_program(b"FOO=1"), None);
        assert_eq!(env_program(b""), None);
    }

    #[test]
    fn a_program_name_keeps_the_hosts_stripping() {
        assert_eq!(program_name(b"a/b/c"), b"c");
        #[cfg(unix)]
        {
            assert_eq!(program_name(b"a/b.cmd"), b"b.cmd");
            assert_eq!(program_name(b"x"), b"x");
        }
        #[cfg(windows)]
        {
            assert_eq!(program_name(b"C:\\tools\\npm.CMD"), b"npm");
            assert_eq!(program_name(b"C:/tools/x.bat"), b"x");
            assert_eq!(program_name(b"C:/tools/PY.EXE"), b"PY");
            assert_eq!(program_name(b"C:/tools/x.com"), b"x.com");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_folder_spelling_survives_a_missing_path() {
        assert!(super::same_dir(
            b"C:\\ctx-drawer-no-such-folder\\a\\",
            b"c:/ctx-drawer-no-such-folder/a"
        ));
        assert!(!super::same_dir(
            b"C:\\ctx-drawer-no-such-folder\\a",
            b"c:/ctx-drawer-no-such-folder/b"
        ));
        assert!(super::same_dir(
            b"C:\\ctx-drawer-no-such-folder\\A",
            b"c:/ctx-drawer-no-such-folder/a"
        ));
    }

    #[cfg(unix)]
    #[test]
    fn a_programs_unix_answer_is_the_file_itself() {
        let c = super::program(b"/bin/sh").unwrap();
        assert_eq!(c.get_program().as_encoded_bytes(), b"/bin/sh");
    }

    #[cfg(windows)]
    #[test]
    fn system32_is_recognized_in_either_separator() {
        let root = super::env_bytes("SystemRoot");
        assert!(!root.is_empty(), "SystemRoot is set on Windows");
        let b = String::from_utf8_lossy(&root).replace('/', "\\");
        let b = b.trim_end_matches('\\');
        assert!(super::is_system32(format!("{b}\\System32").as_bytes()));
        assert!(super::is_system32(format!("{b}/System32/").as_bytes()));
        assert!(super::is_system32(
            format!("{b}\\System32\\OpenSSH").as_bytes()
        ));
        assert!(!super::is_system32(format!("{b}\\System32x").as_bytes()));
    }

    #[cfg(windows)]
    #[test]
    fn the_child_path_opens_with_the_root_usr_bin() {
        let mut c = std::process::Command::new("sh");
        super::child_path(&mut c, b"C:\\review-win-b\\git");
        let path = c
            .get_envs()
            .find(|(k, _)| k.to_string_lossy().as_ref() == "PATH")
            .and_then(|(_, v)| v)
            .map(|v| v.as_encoded_bytes().to_vec())
            .expect("child_path sets PATH");
        assert!(
            path.starts_with(b"C:\\review-win-b\\git\\usr\\bin"),
            "{}",
            String::from_utf8_lossy(&path)
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_sigpipe_guard_is_counted_and_restores_only_when_the_last_guard_drops() {
        use std::sync::mpsc;
        extern "C" {
            fn signal(signum: i32, handler: usize) -> usize;
        }
        let read_default = || {
            // SAFETY: setting the ignore action returns the action in force before it
            let prev = unsafe { signal(13, 1) };
            // SAFETY: restore the action read
            unsafe { signal(13, prev) };
            prev
        };
        // SAFETY: reads and saves the process's SIGPIPE action for restore at the test's end
        let saved = unsafe { signal(13, 1) };
        // SAFETY: sets the default action so an early restore is visible
        unsafe { signal(13, 0) };

        let outer = super::ignore_sigpipe_guarded();
        let inner = super::ignore_sigpipe_guarded();
        assert_eq!(read_default(), 1, "both guards set the ignore action");
        drop(outer);
        assert_eq!(
            read_default(),
            1,
            "the action stays ignored while one guard remains"
        );
        drop(inner);
        assert_eq!(
            read_default(),
            0,
            "the prior action returns only when the last guard drops"
        );

        let (acquired_tx, acquired_rx) = mpsc::channel();
        let mut releases = Vec::new();
        let mut handles = Vec::new();
        for _ in 0..3 {
            let acquired = acquired_tx.clone();
            let (release_tx, release_rx) = mpsc::channel::<()>();
            let (done_tx, done_rx) = mpsc::channel::<()>();
            handles.push((
                std::thread::spawn(move || {
                    let guard = super::ignore_sigpipe_guarded();
                    let _ = acquired.send(());
                    let _ = release_rx.recv();
                    drop(guard);
                    let _ = done_tx.send(());
                }),
                done_rx,
            ));
            releases.push(release_tx);
        }
        for _ in 0..3 {
            acquired_rx
                .recv_timeout(std::time::Duration::from_secs(2))
                .expect("a guard acquired");
        }
        assert_eq!(read_default(), 1, "parallel guards set the ignore action");
        for (index, release) in releases.into_iter().enumerate() {
            let _ = release.send(());
            handles[index]
                .1
                .recv_timeout(std::time::Duration::from_secs(2))
                .expect("a guard dropped");
            let want = if index == 2 { 0 } else { 1 };
            assert_eq!(
                read_default(),
                want,
                "the restore waits for the last parallel guard"
            );
        }
        for (handle, _) in handles {
            handle.join().expect("the guard thread");
        }
        // SAFETY: restores the process's saved SIGPIPE action
        unsafe { signal(13, saved) };
    }

    #[cfg(windows)]
    #[test]
    fn a_drive_rooted_shape_uppercases_its_letter_and_a_colon_value_outside_it_keeps_its_bytes() {
        use std::ffi::OsStr;
        assert_eq!(super::os_bytes(OsStr::new(r"c:\a\b")), b"C:/a/b".to_vec());
        assert_eq!(super::os_bytes(OsStr::new("a:b#x")), b"a:b#x".to_vec());
        // the one ambiguous shape: the CLI cannot tell a value shaped like a drive root from a
        // path, so it reads it as a path; the ref token a:b#x is outside that shape
        assert_eq!(super::os_bytes(OsStr::new("a:/b")), b"A:/b".to_vec());
    }
}
