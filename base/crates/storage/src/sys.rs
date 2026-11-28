//! Host helpers: paths as bytes, the shell's file tests, its working folder, and the
//! listing order of a shell glob.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::PathBuf;

#[cfg(unix)]
pub fn os_bytes(s: &OsStr) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    s.as_bytes().to_vec()
}

#[cfg(not(unix))]
pub fn os_bytes(s: &OsStr) -> Vec<u8> {
    s.to_string_lossy().into_owned().into_bytes()
}

#[cfg(unix)]
pub fn path_of(b: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    PathBuf::from(OsStr::from_bytes(b))
}

#[cfg(not(unix))]
pub fn path_of(b: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(b).into_owned())
}

/// The environment variable's value, empty when unset.
pub fn env_bytes(name: &str) -> Vec<u8> {
    std::env::var_os(name).map(|v| os_bytes(&v)).unwrap_or_default()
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
    fs::metadata(path_of(p)).map(|m| m.is_file()).unwrap_or(false)
}

/// test -d: a folder, a symbolic link followed.
pub fn is_dir(p: &[u8]) -> bool {
    fs::metadata(path_of(p)).map(|m| m.is_dir()).unwrap_or(false)
}

#[cfg(unix)]
fn access(p: &[u8], mode: i32) -> bool {
    use std::os::unix::ffi::OsStrExt;
    extern "C" {
        fn access(path: *const std::os::raw::c_char, mode: std::os::raw::c_int) -> std::os::raw::c_int;
    }
    let Ok(c) = std::ffi::CString::new(OsStr::from_bytes(p).as_bytes()) else { return false };
    // SAFETY: c is a NUL terminated path that outlives the call
    unsafe { access(c.as_ptr(), mode) == 0 }
}

#[cfg(not(unix))]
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

/// The shell's working folder: PWD when it is absolute and names the working folder, else
/// the physical one, as sh sets $PWD at its start.
pub fn shell_pwd() -> Vec<u8> {
    let physical = || std::env::current_dir().map(|p| os_bytes(p.as_os_str())).unwrap_or_default();
    let Some(pwd) = std::env::var_os("PWD") else { return physical() };
    let b = os_bytes(&pwd);
    if b.first() != Some(&b'/') || !same_file(&b, b".") {
        return physical();
    }
    b
}

#[cfg(unix)]
fn same_file(a: &[u8], b: &[u8]) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (fs::metadata(path_of(a)), fs::metadata(path_of(b))) {
        (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
        _ => false,
    }
}

#[cfg(not(unix))]
fn same_file(_a: &[u8], _b: &[u8]) -> bool {
    false
}

/// POSIX dirname over bytes.
pub fn dirname(p: &[u8]) -> Vec<u8> {
    if p.is_empty() {
        return b".".to_vec();
    }
    let mut end = p.len();
    while end > 1 && p[end - 1] == b'/' {
        end -= 1;
    }
    let s = &p[..end];
    if s == b"/" {
        return b"/".to_vec();
    }
    match s.iter().rposition(|&c| c == b'/') {
        None => b".".to_vec(),
        Some(i) => {
            let mut e = i;
            while e > 0 && s[e - 1] == b'/' {
                e -= 1;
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
    let Ok(rd) = fs::read_dir(path_of(dir)) else { return Vec::new() };
    let mut names: Vec<Vec<u8>> = rd
        .filter_map(|e| e.ok())
        .map(|e| os_bytes(&e.file_name()))
        .filter(|n| n.first() != Some(&b'.'))
        .collect();
    let key = |n: &Vec<u8>| {
        let mut k = n.clone();
        k.push(b'/');
        k.extend_from_slice(leaf);
        k
    };
    names.sort_by_key(key);
    names
}

/// The standard output as a writer reporting every refused write: the std handle counts a
/// write refused as a bad descriptor as done, which would lose an answer at rc 0.
#[cfg(unix)]
pub fn stdout_writer() -> std::io::Result<Box<dyn std::io::Write>> {
    use std::os::fd::AsFd;
    Ok(Box::new(fs::File::from(std::io::stdout().as_fd().try_clone_to_owned()?)))
}

#[cfg(not(unix))]
pub fn stdout_writer() -> std::io::Result<Box<dyn std::io::Write>> {
    Ok(Box::new(std::io::stdout()))
}

/// A broken pipe ends the process by SIGPIPE, as it ends the shell file each entry replaces;
/// the Rust runtime ignores the signal, which would turn the write into a failed one.
#[cfg(unix)]
pub fn default_sigpipe() {
    extern "C" {
        fn signal(signum: std::os::raw::c_int, handler: usize) -> usize;
    }
    const SIGPIPE: std::os::raw::c_int = 13;
    const SIG_DFL: usize = 0;
    // SAFETY: restores one signal's default disposition before any thread or child starts
    unsafe {
        signal(SIGPIPE, SIG_DFL);
    }
}

#[cfg(not(unix))]
pub fn default_sigpipe() {}

/// The base name of an invoked program, as the shell's ${0##*/}.
pub fn base_name(argv0: &OsString) -> Vec<u8> {
    let b = os_bytes(argv0);
    match b.iter().rposition(|&c| c == b'/') {
        Some(i) => b[i + 1..].to_vec(),
        None => b,
    }
}

#[cfg(test)]
mod tests {
    use super::dirname;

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
}
